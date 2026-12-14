use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QualityMode {
    Fluide,
    Detaille,
}

impl QualityMode {
    #[inline]
    pub fn as_uniform(self) -> f32 {
        match self {
            QualityMode::Fluide => 0.0,
            QualityMode::Detaille => 1.0,
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            QualityMode::Fluide => "FLUIDE",
            QualityMode::Detaille => "DETAILLE",
        }
    }
}

pub struct GaiaPhasesController {
    pub quality: QualityMode,
    pub night_mode: bool,
    pub paused: bool,
    pub hub_open: bool,
    pub hub_index: usize,
    pub last_game_index: Option<usize>,
    pub current_fps: u32,
    pub last_frame_ms: f32,
    pub soc_temp_c: f32,
    pub free_ram_mb: u32,
    pub available_wads: Vec<String>,
    pub ext: crate::salon_scenes::GaiaPhases21to30Controller,

    fps_frames: u32,
    fps_window_start: Instant,
    last_telemetry_poll: Instant,
    last_stick_move: Option<Instant>,
}

impl Default for GaiaPhasesController {
    fn default() -> Self {
        let now = Instant::now();
        let mut ctrl = Self {
            quality: QualityMode::Fluide,
            night_mode: false,
            paused: false,
            hub_open: false,
            hub_index: 0,
            last_game_index: None,
            current_fps: 60,
            last_frame_ms: 16.6,
            soc_temp_c: 45.0,
            free_ram_mb: 512,
            available_wads: Vec::new(),
            ext: crate::salon_scenes::GaiaPhases21to30Controller::default(),
            fps_frames: 0,
            fps_window_start: now,
            last_telemetry_poll: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            last_stick_move: None,
        };
        ctrl.load_persistent_profile();
        ctrl.scan_available_wads();
        ctrl.refresh_telemetry_and_circadian();
        ctrl
    }
}

impl GaiaPhasesController {
    pub const CONFIG_PATH: &'static str = crate::paths::CONFIG_PHASES_PATH;

    pub fn toggle_quality(&mut self) -> f32 {
        self.quality = match self.quality {
            QualityMode::Fluide => QualityMode::Detaille,
            QualityMode::Detaille => QualityMode::Fluide,
        };
        self.save_persistent_profile();
        log::info!("GAIA-PHASES [QOS] -> Mode {}", self.quality.label());
        self.quality.as_uniform()
    }

    pub fn toggle_night_mode(&mut self) {
        self.night_mode = !self.night_mode;
        self.save_persistent_profile();
        log::info!("GAIA-PHASES [AMBIANCE] -> night_mode={}", self.night_mode);
    }

    pub fn on_pause(&mut self) {
        self.paused = true;
        self.ext.saves.flush_before_exit();
        self.save_persistent_profile();
        log::info!("GAIA-PHASES [LIFECYCLE] -> Veille / Pause enregistrée");
    }

    pub fn on_resume(&mut self) {
        self.paused = false;
        self.fps_frames = 0;
        self.fps_window_start = Instant::now();
        self.scan_available_wads();
        self.refresh_telemetry_and_circadian();
        log::info!("GAIA-PHASES [LIFECYCLE] -> Reprise active");
    }

    pub fn open_game_hub(&mut self) {
        self.hub_open = true;
        if let Some(last) = self.last_game_index {
            self.hub_index = last.min(crate::app_grid::GAME_HUB_ITEMS.len().saturating_sub(1));
        }
        log::info!("GAIA-PHASES [HUB] -> Ouverture catalogue ({} jeux)", crate::app_grid::GAME_HUB_ITEMS.len());
    }

    pub fn close_game_hub_to_grid(&mut self) {
        self.hub_open = false;
        self.last_stick_move = None;
        log::info!("GAIA-PHASES [HUB] -> Fermeture et retour grille 5x4");
    }

    pub fn apply_salon_scene(&mut self, scene: crate::salon_scenes::SalonScene) {
        self.ext.current_scene = scene;
        match scene {
            crate::salon_scenes::SalonScene::RetroGaming => {
                self.quality = QualityMode::Fluide;
                self.hub_open = true;
                self.ext.current_filter = crate::salon_scenes::GameCategoryFilter::FpsWad;
            }
            crate::salon_scenes::SalonScene::CinemaStreaming => {
                self.quality = QualityMode::Detaille;
                self.night_mode = true;
                self.hub_open = false;
            }
            crate::salon_scenes::SalonScene::NightRelax => {
                self.quality = QualityMode::Fluide;
                self.night_mode = true;
            }
            crate::salon_scenes::SalonScene::Standard => {
                self.quality = QualityMode::Detaille;
            }
        }
        self.save_persistent_profile();
        log::info!("GAIA-SCENE [PHASE 28] -> Scène activée : {}", scene.name());
    }

    pub fn move_hub_selection(&mut self, delta: i32) {
        let count = crate::app_grid::GAME_HUB_ITEMS.len() as i32;
        if count <= 0 { return; }
        let next = (self.hub_index as i32 + delta).rem_euclid(count);
        self.hub_index = next as usize;
    }

    pub fn poll_stick_grid_step(&mut self, lx: f32, ly: f32, now: Instant) -> Option<(i32, i32)> {
        const DEADZONE: f32 = 0.22;
        const COOLDOWN: Duration = Duration::from_millis(200);

        if let Some(prev) = self.last_stick_move {
            if now.duration_since(prev) < COOLDOWN {
                return None;
            }
        }

        let sx = if lx.abs() >= DEADZONE { lx } else { 0.0 };
        let sy = if ly.abs() >= DEADZONE { ly } else { 0.0 };
        if sx == 0.0 && sy == 0.0 {
            return None;
        }

        let step = if sx.abs() >= sy.abs() {
            (if sx > 0.0 { 1 } else { -1 }, 0)
        } else {
            (0, if sy > 0.0 { 1 } else { -1 })
        };

        self.last_stick_move = Some(now);
        Some(step)
    }

    pub fn launch_selected_hub_game(&mut self) -> Option<crate::app_grid::GameHubItem> {
        let item = *crate::app_grid::GAME_HUB_ITEMS.get(self.hub_index)?;
        self.last_game_index = Some(self.hub_index);
        self.hub_open = false;
        self.save_persistent_profile();

        if item.is_wad {
            let exists = Path::new(item.target).exists();
            log::info!("GAIA-PHASES [LAUNCH-WAD] -> '{}' ({}, exists={})", item.title, item.target, exists);
            return Some(item);
        }

        if item.core == "cloud" || item.target.starts_with("CLOUD_GAME:") {
            log::info!("GAIA-PHASES [LAUNCH-CLOUD] -> '{}' ({})", item.title, item.target);
            return Some(item);
        }

        if item.target == "gaia_chip8" {
            log::info!("GAIA-PHASES [LAUNCH-CHIP8] -> '{}'", item.title);
            return Some(item);
        }

        let target_owned = item.target.to_string();
        let title_owned = item.title.to_string();
        std::thread::spawn(move || {
            let parts: Vec<&str> = target_owned.split(',').collect();
            for &pkg in parts.iter().take(parts.len().saturating_sub(1)) {
                let cmd = format!(
                    "monkey -p {} -c android.intent.category.LEANBACK_LAUNCHER 1 || monkey -p {} 1",
                    pkg, pkg
                );
                if let Ok(st) = Command::new("sh").arg("-c").arg(&cmd).status() {
                    if st.success() {
                        log::info!("GAIA-PHASES [LAUNCH-EXT] -> '{}' lancé via {}", title_owned, pkg);
                        break;
                    }
                }
            }
        });

        Some(item)
    }

    pub fn on_frame_tick(&mut self, now: Instant, dt_secs: f32) -> bool {
        if self.paused {
            return false;
        }
        self.last_frame_ms = dt_secs * 1000.0;
        self.fps_frames = self.fps_frames.wrapping_add(1);
        let elapsed = now.duration_since(self.fps_window_start).as_secs_f32();
        let mut updated_hud = false;

        if elapsed >= 1.0 {
            self.current_fps = ((self.fps_frames as f32) / elapsed).round().max(1.0) as u32;
            self.fps_frames = 0;
            self.fps_window_start = now;
            updated_hud = true;
        }

        self.ext.on_tick_metrics(now, self.current_fps, self.last_frame_ms, self.soc_temp_c, self.free_ram_mb);
        if let Some(alert) = self.ext.telemetry_ring.check_thermal_alert() {
            log::warn!("GAIA-THERMAL [PHASE 26] -> {}", alert);
            if self.soc_temp_c >= 72.0 && self.quality == QualityMode::Detaille {
                self.quality = QualityMode::Fluide;
                log::info!("GAIA-THERMAL [PHASE 26] -> Bascule automatique en mode FLUIDE");
                updated_hud = true;
            }
        }

        if now.duration_since(self.last_telemetry_poll) >= Duration::from_secs(3) {
            self.last_telemetry_poll = now;
            self.refresh_telemetry_and_circadian();
            updated_hud = true;
        }

        updated_hud
    }

    pub fn refresh_telemetry_and_circadian(&mut self) {
        self.soc_temp_c = crate::hardware::read_soc_temp_celsius();

        if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
            for line in mem.lines() {
                if line.starts_with("MemAvailable:") || line.starts_with("MemFree:") {
                    if let Some(kb_str) = line.split_whitespace().nth(1) {
                        if let Ok(kb) = kb_str.parse::<u32>() {
                            self.free_ram_mb = kb / 1024;
                            break;
                        }
                    }
                }
            }
        }

        // Adaptation circadienne (Québec UTC-5)
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let utc_hour = ((secs % 86_400) as f32) / 3600.0;
        let qc_hour = (utc_hour + 24.0 - 5.0) % 24.0;
        if qc_hour >= 20.0 || qc_hour < 6.5 {
            self.night_mode = true;
        }
    }

    pub fn scan_available_wads(&mut self) {
        self.available_wads.clear();
        let dirs = [
            crate::paths::ANDROID_WADS_DIR,
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads",
        ];
        for dir in dirs {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("wad")).unwrap_or(false) {
                        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                            if !self.available_wads.iter().any(|x| x == name) {
                                self.available_wads.push(name.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn save_persistent_profile(&self) {
        if let Some(parent) = Path::new(Self::CONFIG_PATH).parent() {
            let _ = fs::create_dir_all(parent);
        }
        let content = format!(
            "quality={}\nnight={}\nlast_game={}\n",
            self.quality.label(),
            if self.night_mode { 1 } else { 0 },
            self.last_game_index.map(|i| i.to_string()).unwrap_or_else(|| "none".to_string())
        );
        let _ = fs::write(Self::CONFIG_PATH, content);
    }

    pub fn load_persistent_profile(&mut self) {
        let Ok(raw) = fs::read_to_string(Self::CONFIG_PATH) else { return; };
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "quality" => {
                        self.quality = if v.trim() == "DETAILLE" {
                            QualityMode::Detaille
                        } else {
                            QualityMode::Fluide
                        };
                    }
                    "night" => {
                        self.night_mode = v.trim() == "1";
                    }
                    "last_game" => {
                        if let Ok(idx) = v.trim().parse::<usize>() {
                            if idx < crate::app_grid::GAME_HUB_ITEMS.len() {
                                self.last_game_index = Some(idx);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn tick_and_upload_quality(
        &mut self,
        gl: &glow::Context,
        quality_loc: Option<&glow::UniformLocation>,
        now: std::time::Instant,
        dt_secs: f32,
    ) -> bool {
        let hud_dirty = self.on_frame_tick(now, dt_secs);
        // SAFETY: contexte GLES courant et UniformLocation issu du programme lié.
        unsafe {
            use glow::HasContext;
            gl.uniform_1_f32(quality_loc, self.quality.as_uniform());
        }
        hud_dirty
    }

    pub fn handle_key_with_grid(
        &mut self,
        key_code: u32,
        pressed: bool,
        in_game: bool,
        grid_state: &mut crate::app_grid::AppGridState,
    ) -> Option<crate::app_grid::GameHubItem> {
        if !pressed {
            return None;
        }

        // Bouton B (97), Retour Android (4), Échap (111), Back/Select (109)
        if matches!(key_code, 97 | 4 | 111 | 109) {
            if self.hub_open {
                self.close_game_hub_to_grid();
                return None;
            }
            if !in_game {
                let _ = grid_state.move_selection(0, 0);
            }
            return None;
        }

        if self.hub_open {
            match key_code {
                19 => { self.move_hub_selection(-1); None }
                20 => { self.move_hub_selection(1); None }
                21 => { self.move_hub_selection(-6); None }
                22 => { self.move_hub_selection(6); None }
                // X (99 manette / 45 clavier) -> Cycle Catégories/Filtres (Phase 21)
                99 | 45 => {
                    self.ext.cycle_filter(true);
                    None
                }
                // Y (100 manette / 53 clavier) -> Bascule Favori (Phase 21)
                100 | 53 => {
                    self.ext.toggle_favorite(self.hub_index);
                    None
                }
                96 | 23 | 66 => self.launch_selected_hub_game(),
                _ => None,
            }
        } else {
            None
        }
    }

    pub fn hud_status_line(&self, title: &str, category: &str) -> String {
        if self.hub_open {
            if let Some(item) = crate::app_grid::GAME_HUB_ITEMS.get(self.hub_index) {
                let info = self.ext.get_inspected_game_info(item);
                let fav_star = if self.ext.is_favorite(self.hub_index) { "⭐" } else { "" };
                return format!(
                    "JEUX [{:02}/{}] {}{} [{}] | {} [{}] | {:.1}C {}MB | {}FPS ({:.1}ms)",
                    self.hub_index + 1,
                    crate::app_grid::GAME_HUB_ITEMS.len(),
                    item.title.to_ascii_uppercase(),
                    fav_star,
                    info.badge,
                    self.quality.label(),
                    self.ext.current_filter.label(),
                    self.soc_temp_c,
                    self.free_ram_mb,
                    self.current_fps,
                    self.last_frame_ms
                );
            }
        }
        format!(
            "{} - {} | {} | {:.1}C {}MB | {}FPS ({:.1}ms)",
            title.to_ascii_uppercase(),
            category,
            self.quality.label(),
            self.soc_temp_c,
            self.free_ram_mb,
            self.current_fps,
            self.last_frame_ms
        )
    }
}

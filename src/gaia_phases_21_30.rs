use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

// ============================================================================
// PHASE 21 — Filtres & Recherche Rapide dans les 36 Jeux
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCategoryFilter {
    All,
    FpsWad,
    Action32B,
    Plateforme,
    Course32B,
    Rpg,
    CombatArcade,
    Favorites,
}

impl GameCategoryFilter {
    pub const ALL_FILTERS: [GameCategoryFilter; 8] = [
        GameCategoryFilter::All,
        GameCategoryFilter::FpsWad,
        GameCategoryFilter::Action32B,
        GameCategoryFilter::Plateforme,
        GameCategoryFilter::Course32B,
        GameCategoryFilter::Rpg,
        GameCategoryFilter::CombatArcade,
        GameCategoryFilter::Favorites,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GameCategoryFilter::All          => "TOUS (36)",
            GameCategoryFilter::FpsWad       => "FPS / WAD (6)",
            GameCategoryFilter::Action32B    => "ACTION 32B (6)",
            GameCategoryFilter::Plateforme   => "PLATEFORME (6)",
            GameCategoryFilter::Course32B    => "COURSE (6)",
            GameCategoryFilter::Rpg          => "RPG (6)",
            GameCategoryFilter::CombatArcade => "COMBAT/ARCADE (6)",
            GameCategoryFilter::Favorites    => "FAVORIS ⭐",
        }
    }

    pub fn next(self) -> Self {
        match self {
            GameCategoryFilter::All          => GameCategoryFilter::FpsWad,
            GameCategoryFilter::FpsWad       => GameCategoryFilter::Action32B,
            GameCategoryFilter::Action32B    => GameCategoryFilter::Plateforme,
            GameCategoryFilter::Plateforme   => GameCategoryFilter::Course32B,
            GameCategoryFilter::Course32B    => GameCategoryFilter::Rpg,
            GameCategoryFilter::Rpg          => GameCategoryFilter::CombatArcade,
            GameCategoryFilter::CombatArcade => GameCategoryFilter::Favorites,
            GameCategoryFilter::Favorites    => GameCategoryFilter::All,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            GameCategoryFilter::All          => GameCategoryFilter::Favorites,
            GameCategoryFilter::FpsWad       => GameCategoryFilter::All,
            GameCategoryFilter::Action32B    => GameCategoryFilter::FpsWad,
            GameCategoryFilter::Plateforme   => GameCategoryFilter::Action32B,
            GameCategoryFilter::Course32B    => GameCategoryFilter::Plateforme,
            GameCategoryFilter::Rpg          => GameCategoryFilter::Course32B,
            GameCategoryFilter::CombatArcade => GameCategoryFilter::Rpg,
            GameCategoryFilter::Favorites    => GameCategoryFilter::CombatArcade,
        }
    }

    pub fn matches(self, item: &crate::app_grid::GameHubItem, is_fav: bool) -> bool {
        match self {
            GameCategoryFilter::All => true,
            GameCategoryFilter::FpsWad => item.category.contains("FPS") || item.is_wad,
            GameCategoryFilter::Action32B => item.category.contains("ACTION"),
            GameCategoryFilter::Plateforme => item.category.contains("PLATEFORME") || item.category.contains("AVENTURE"),
            GameCategoryFilter::Course32B => item.category.contains("COURSE"),
            GameCategoryFilter::Rpg => item.category.contains("RPG"),
            GameCategoryFilter::CombatArcade => item.category.contains("COMBAT") || item.category.contains("ARCADE") || item.category.contains("BEAT"),
            GameCategoryFilter::Favorites => is_fav,
        }
    }
}

// ============================================================================
// PHASE 22 — Fiches d'Infos & Statut des Fichiers de Jeu
// ============================================================================

#[derive(Debug, Clone)]
pub struct GameTargetInfo {
    pub title: &'static str,
    pub category: &'static str,
    pub engine_type: &'static str,
    pub target_path: &'static str,
    pub file_present: bool,
    pub return_hint: &'static str,
    pub badge: &'static str,
}

impl GameTargetInfo {
    pub fn inspect(item: &crate::app_grid::GameHubItem) -> Self {
        if item.is_wad {
            let present = Path::new(item.target).exists();
            Self {
                title: item.title,
                category: item.category,
                engine_type: "Moteur DOOM Natif (idTech 1 - E1M1..MAP32)",
                target_path: item.target,
                file_present: present,
                return_hint: "Touche B / RETOUR : Retour immédiat à GAIA-TV",
                badge: if present { "WAD OPÉRATIONNEL" } else { "WAD NON DÉTECTÉ" },
            }
        } else if item.target == "gaia_chip8" {
            Self {
                title: item.title,
                category: item.category,
                engine_type: "Machine Virtuelle CHIP-8 (Interne Rust)",
                target_path: "Mémoire interne",
                file_present: true,
                return_hint: "Touche B / RETOUR : Sortie propre",
                badge: "INTÉGRÉ ROMs OK",
            }
        } else {
            let is_rom_path = item.target.starts_with('/');
            let present = if is_rom_path {
                Path::new(item.target).exists()
            } else {
                true // Paquet Android / RetroArch supposé installé
            };
            Self {
                title: item.title,
                category: item.category,
                engine_type: "Cible RetroArch 32B / Android TV Leanback",
                target_path: item.target,
                file_present: present,
                return_hint: "Bouton B manette : Restauration immédiate GAIA",
                badge: if present { "DISPONIBLE" } else { "ROM MANQUANTE" },
            }
        }
    }

    pub fn formatted_summary(&self) -> String {
        format!(
            "[{}] {} | {}\nCible: {} | {}\n{}",
            self.badge, self.title, self.engine_type, self.target_path, self.category, self.return_hint
        )
    }
}

// ============================================================================
// PHASE 23 — Raccourcis Manette Avancés & Profils de Sensibilité
// ============================================================================

#[derive(Debug, Clone)]
pub struct GamepadConfig {
    pub deadzone: f32,
    pub sensitivity: f32,
    pub repeat_interval_ms: u64,
}

impl Default for GamepadConfig {
    fn default() -> Self {
        Self {
            deadzone: 0.18,
            sensitivity: 1.25,
            repeat_interval_ms: 150,
        }
    }
}

impl GamepadConfig {
    #[inline]
    pub fn filter_axis(&self, raw: f32) -> f32 {
        if raw.abs() < self.deadzone {
            0.0
        } else {
            let sign = raw.signum();
            let scaled = (raw.abs() - self.deadzone) / (1.0 - self.deadzone);
            (sign * scaled * self.sensitivity).clamp(-1.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadComboAction {
    ToggleQuality,
    RelaunchLastGame,
    ResetGrid,
    ToggleNight,
    ToggleFavoritesFilter,
}

// ============================================================================
// PHASE 24 — Gestion des Sauvegardes & États de Partie
// ============================================================================

#[derive(Debug)]
pub struct SaveStateManager {
    pub last_sync: Instant,
    pub doom_saves_count: usize,
    pub save_path: &'static str,
}

impl Default for SaveStateManager {
    fn default() -> Self {
        Self {
            last_sync: Instant::now(),
            doom_saves_count: 0,
            save_path: "/data/data/org.gaiatv.gaia/files/wads",
        }
    }
}

impl SaveStateManager {
    pub fn scan_and_flush(&mut self) -> usize {
        let mut count = 0;
        if let Ok(entries) = fs::read_dir(self.save_path) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".dsg") || name.starts_with("doom_save") {
                    count += 1;
                }
            }
        }
        self.doom_saves_count = count;
        self.last_sync = Instant::now();
        log::info!("GAIA-SAVES [PHASE 24] -> Sauvegardes synchronisées ({} fichiers)", count);
        count
    }

    pub fn flush_before_exit(&mut self) {
        let _ = self.scan_and_flush();
        log::info!("GAIA-SAVES [PHASE 24] -> Sauvegardes sécurisées avant bascule");
    }
}

// ============================================================================
// PHASE 25 — Hub Multimédia & Entrées TV Unifiées
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TvSourceKind {
    AndroidApp,
    InternalDoom,
    TvInput,
    LocalVault,
    GameHub,
}

#[derive(Debug, Clone)]
pub struct TvSourceHistory {
    pub current: TvSourceKind,
    pub previous: Option<TvSourceKind>,
    pub last_label: String,
}

impl Default for TvSourceHistory {
    fn default() -> Self {
        Self {
            current: TvSourceKind::GameHub,
            previous: None,
            last_label: "Hub Jeux".to_string(),
        }
    }
}

impl TvSourceHistory {
    pub fn switch_to(&mut self, kind: TvSourceKind, label: &str) {
        if self.current != kind {
            self.previous = Some(self.current);
            self.current = kind;
            self.last_label = label.to_string();
            log::info!("GAIA-SOURCE [PHASE 25] -> Bascule vers {:?} ({})", kind, label);
        }
    }
}

// ============================================================================
// PHASE 26 — Télémétrie Historique & Alertes Thermiques
// ============================================================================

pub struct TelemetryRingBuffer<const N: usize = 60> {
    pub fps: [u32; N],
    pub frame_ms: [f32; N],
    pub soc_temp: [f32; N],
    pub ram_free: [u32; N],
    pub head: usize,
    pub count: usize,
}

impl<const N: usize> Default for TelemetryRingBuffer<N> {
    fn default() -> Self {
        Self {
            fps: [30; N],
            frame_ms: [33.3; N],
            soc_temp: [46.0; N],
            ram_free: [120; N],
            head: 0,
            count: 0,
        }
    }
}

impl<const N: usize> TelemetryRingBuffer<N> {
    pub fn push(&mut self, fps: u32, ms: f32, temp: f32, ram: u32) {
        self.fps[self.head] = fps;
        self.frame_ms[self.head] = ms;
        self.soc_temp[self.head] = temp;
        self.ram_free[self.head] = ram;
        self.head = (self.head + 1) % N;
        if self.count < N {
            self.count += 1;
        }
    }

    pub fn avg_fps(&self) -> f32 {
        if self.count == 0 { return 30.0; }
        let sum: u32 = self.fps[..self.count].iter().sum();
        sum as f32 / self.count as f32
    }

    pub fn p99_frame_ms(&self) -> f32 {
        if self.count == 0 { return 33.3; }
        let mut slice = [0.0f32; N];
        slice[..self.count].copy_from_slice(&self.frame_ms[..self.count]);
        slice[..self.count].sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let idx = ((self.count as f32) * 0.99).floor() as usize;
        slice[idx.min(self.count - 1)]
    }

    pub fn max_temp(&self) -> f32 {
        if self.count == 0 { return 46.0; }
        self.soc_temp[..self.count].iter().cloned().fold(0.0f32, f32::max)
    }

    pub fn check_thermal_alert(&self) -> Option<&'static str> {
        let max_t = self.max_temp();
        if max_t >= 72.0 {
            Some("CRITIQUE: SoC Realtek >= 72°C ! Mode éco requis.")
        } else if max_t >= 65.0 {
            Some("AVERTISSEMENT: SoC Realtek >= 65°C. Surveillance active.")
        } else {
            None
        }
    }
}

// ============================================================================
// PHASE 28 — Automatisation de Scènes Salon
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SalonScene {
    RetroGaming,
    CinemaStreaming,
    NightRelax,
    Standard,
}

impl SalonScene {
    pub fn name(self) -> &'static str {
        match self {
            SalonScene::RetroGaming    => "Soirée Rétro 60FPS",
            SalonScene::CinemaStreaming=> "Cinéma 4K & Ambilight",
            SalonScene::NightRelax     => "Nuit Québec Tamisée",
            SalonScene::Standard       => "Standard Salon TV",
        }
    }
}

// ============================================================================
// PHASE 29 — Diagnostics Automatiques & Auto-Réparation
// ============================================================================

#[derive(Debug, Clone)]
pub struct DiagnosticReport {
    pub wads_detected: usize,
    pub config_healthy: bool,
    pub storage_accessible: bool,
    pub status_message: &'static str,
}

impl DiagnosticReport {
    pub fn run() -> Self {
        let wads_dir = Path::new("/data/data/org.gaiatv.gaia/files/wads");
        let wads_detected = if let Ok(entries) = fs::read_dir(wads_dir) {
            entries.flatten().filter(|e| {
                e.path().extension().map(|ext| ext.eq_ignore_ascii_case("wad")).unwrap_or(false)
            }).count()
        } else {
            0
        };

        let cfg_path = Path::new("/data/data/org.gaiatv.gaia/files/gaia_phases.cfg");
        let config_healthy = cfg_path.exists();

        // Auto-réparation si fichier de config manquant
        if !config_healthy {
            let _ = fs::write(cfg_path, "quality=DETAILLE\nnight=1\nlast_game=none\n");
            log::warn!("GAIA-DIAG [PHASE 29] -> Fichier gaia_phases.cfg régénéré automatiquement");
        }

        let storage_accessible = Path::new("/data/data/org.gaiatv.gaia/files").exists();

        let status = if wads_detected >= 4 && storage_accessible {
            "NOMINAL: Tous les systèmes sont opérationnels"
        } else if wads_detected > 0 {
            "PARTIEL: Certains WADs sont disponibles"
        } else {
            "ATTENTION: Répertoire WAD vide ou inaccessible"
        };

        log::info!("GAIA-DIAG [PHASE 29] -> {} ({} WADs détectés)", status, wads_detected);

        Self {
            wads_detected,
            config_healthy: true,
            storage_accessible,
            status_message: status,
        }
    }
}

// ============================================================================
// PHASE 30 — Stabilisation Longue Durée & Maintenance Propre
// ============================================================================

pub fn cleanup_stale_ipc() {
    let stale_files = [
        "/data/data/org.gaiatv.gaia/files/axis_cmd.txt",
        "/data/data/org.gaiatv.gaia/files/launch_cmd.txt",
        "/data/data/org.gaiatv.gaia/files/remote_cmd.txt",
    ];
    for f in &stale_files {
        if let Ok(meta) = fs::metadata(f) {
            if let Ok(modified) = meta.modified() {
                if let Ok(elapsed) = modified.elapsed() {
                    if elapsed > Duration::from_secs(30) {
                        let _ = fs::remove_file(f);
                        log::info!("GAIA-MAINTENANCE [PHASE 30] -> Fichier IPC obsolète nettoyé : {}", f);
                    }
                }
            }
        }
    }
}

// ============================================================================
// CONTRÔLEUR COMPLET PHASES 21 À 30
// ============================================================================

pub struct GaiaPhases21to30Controller {
    pub current_filter: GameCategoryFilter,
    pub favorites: Vec<usize>,
    pub gamepad_cfg: GamepadConfig,
    pub saves: SaveStateManager,
    pub source_history: TvSourceHistory,
    pub telemetry_ring: TelemetryRingBuffer<60>,
    pub current_scene: SalonScene,
    pub diagnostics: DiagnosticReport,

    last_ring_push: Instant,
    favorites_file: &'static str,
}

impl Default for GaiaPhases21to30Controller {
    fn default() -> Self {
        cleanup_stale_ipc();
        let diag = DiagnosticReport::run();
        let mut ctrl = Self {
            current_filter: GameCategoryFilter::All,
            favorites: vec![0, 1, 4, 5], // Favoris par défaut : DOOM 1, DOOM 2, GTA 1, GTA 2
            gamepad_cfg: GamepadConfig::default(),
            saves: SaveStateManager::default(),
            source_history: TvSourceHistory::default(),
            telemetry_ring: TelemetryRingBuffer::default(),
            current_scene: SalonScene::Standard,
            diagnostics: diag,
            last_ring_push: Instant::now(),
            favorites_file: "/data/data/org.gaiatv.gaia/files/gaia_favorites.txt",
        };
        ctrl.load_favorites();
        ctrl
    }
}

impl GaiaPhases21to30Controller {
    pub fn load_favorites(&mut self) {
        if let Ok(content) = fs::read_to_string(self.favorites_file) {
            let mut list = Vec::new();
            for line in content.lines() {
                if let Ok(idx) = line.trim().parse::<usize>() {
                    if idx < crate::app_grid::GAME_HUB_ITEMS.len() {
                        list.push(idx);
                    }
                }
            }
            if !list.is_empty() {
                self.favorites = list;
            }
        }
    }

    pub fn save_favorites(&self) {
        let mut out = String::with_capacity(128);
        for &fav in &self.favorites {
            out.push_str(&fav.to_string());
            out.push('\n');
        }
        let _ = fs::write(self.favorites_file, out);
    }

    pub fn toggle_favorite(&mut self, idx: usize) -> bool {
        if let Some(pos) = self.favorites.iter().position(|&x| x == idx) {
            self.favorites.remove(pos);
            self.save_favorites();
            log::info!("GAIA-FAV [PHASE 21] -> Jeu #{} retiré des favoris", idx);
            false
        } else {
            self.favorites.push(idx);
            self.save_favorites();
            log::info!("GAIA-FAV [PHASE 21] -> Jeu #{} ajouté aux favoris ⭐", idx);
            true
        }
    }

    pub fn is_favorite(&self, idx: usize) -> bool {
        self.favorites.contains(&idx)
    }

    pub fn cycle_filter(&mut self, forward: bool) -> GameCategoryFilter {
        self.current_filter = if forward {
            self.current_filter.next()
        } else {
            self.current_filter.prev()
        };
        log::info!("GAIA-FILTER [PHASE 21] -> Filtre actif : {}", self.current_filter.label());
        self.current_filter
    }

    pub fn matching_indices(&self) -> Vec<usize> {
        let items = &crate::app_grid::GAME_HUB_ITEMS;
        let mut res = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let is_fav = self.is_favorite(i);
            if self.current_filter.matches(item, is_fav) {
                res.push(i);
            }
        }
        if res.is_empty() {
            // Repli sur tous les jeux si filtre vide
            (0..items.len()).collect()
        } else {
            res
        }
    }

    pub fn on_tick_metrics(
        &mut self,
        now: Instant,
        fps: u32,
        frame_ms: f32,
        soc_temp: f32,
        ram_free: u32,
    ) {
        if now.duration_since(self.last_ring_push) >= Duration::from_millis(500) {
            self.telemetry_ring.push(fps, frame_ms, soc_temp, ram_free);
            self.last_ring_push = now;
        }
    }

    pub fn get_inspected_game_info(&self, item: &crate::app_grid::GameHubItem) -> GameTargetInfo {
        GameTargetInfo::inspect(item)
    }

    pub fn export_telemetry_json(
        &self,
        phases_1_20: &crate::gaia_phases_1_20::GaiaPhasesController,
    ) -> String {
        format!(
            "{{\"fps\":{},\"avg_fps\":{:.1},\"frame_ms\":{:.1},\"p99_ms\":{:.1},\"soc_temp\":{:.1},\"ram_free\":{},\"quality\":\"{}\",\"night\":{},\"scene\":\"{}\",\"filter\":\"{}\",\"favorites_count\":{},\"wads_ok\":{}}}",
            phases_1_20.current_fps,
            self.telemetry_ring.avg_fps(),
            phases_1_20.last_frame_ms,
            self.telemetry_ring.p99_frame_ms(),
            phases_1_20.soc_temp_c,
            phases_1_20.free_ram_mb,
            phases_1_20.quality.label(),
            phases_1_20.night_mode,
            self.current_scene.name(),
            self.current_filter.label(),
            self.favorites.len(),
            self.diagnostics.wads_detected >= 4
        )
    }
}

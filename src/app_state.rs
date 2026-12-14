//! GAIA-TV OS — État Applicatif, Atomiques Partagées & Télémétrie (`src/app_state.rs`, Lot 10.2)
//! Regroupe `GaiaApp`, `GaiaState`, `GameHubState`, `GaiaModesState`, les files IPC
//! et les capteurs système extraits de `src/lib.rs`.

use crate::app_grid::GAME_HUB_ITEMS;
use std::io::Read;

#[cfg(target_os = "android")]
use crate::app_grid::AppGridState;
#[cfg(target_os = "android")]
use crate::audio::HotelAudioEngine;
#[cfg(target_os = "android")]
use crate::doom_fps;
#[cfg(target_os = "android")]
use crate::font_renderer;
#[cfg(target_os = "android")]
use crate::gaia_phases_1_20;
#[cfg(target_os = "android")]
use std::net::UdpSocket;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
#[cfg(target_os = "android")]
use std::sync::Arc;
#[cfg(target_os = "android")]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(target_os = "android")]
use winit::window::Window;

/// Façade structurée d'accès à l'état global inter-threads (`10.2`).
pub struct AppState;

impl AppState {
    #[inline]
    pub fn last_measured_fps() -> u32 {
        read_last_measured_fps()
    }

    pub fn enqueue_java_cmd(cmd: String) {
        if let Ok(mut q) = PENDING_JAVA_CMDS.lock() {
            q.push_back(cmd);
        }
    }
}

// --- Hub Jeux (36 Titres 32 bits : DOOM, GTA & Classiques Rétro) ---
#[derive(Default, Clone, Copy)]
pub struct GameHubState {
    pub open: bool,
    pub selected: usize,
}

impl GameHubState {
    pub fn move_item(&mut self, delta: i32) {
        let len = GAME_HUB_ITEMS.len() as i32;
        if len <= 0 { return; }
        self.selected = (self.selected as i32 + delta).rem_euclid(len) as usize;
    }

    pub fn move_category(&mut self, delta: i32) {
        let len = GAME_HUB_ITEMS.len() as i32;
        if len <= 0 { return; }
        self.selected = (self.selected as i32 + delta * 6).rem_euclid(len) as usize;
    }

    pub fn current_item(&self) -> crate::app_grid::GameHubItem {
        let len = GAME_HUB_ITEMS.len();
        GAME_HUB_ITEMS[self.selected.min(len.saturating_sub(1))]
    }
}

#[cfg(target_os = "android")]
pub(crate) const CONFIG_GAIA_PATH: &str = crate::paths::CONFIG_GAIA_PATH;

#[cfg(target_os = "android")]
pub(crate) static REMOTE_PENDING_CMD: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
pub(crate) static REMOTE_GAME_LAUNCH_IDX: AtomicU32 = AtomicU32::new(999);
#[cfg(target_os = "android")]
pub(crate) static REMOTE_CUSTOM_ROM_PATH: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
#[cfg(target_os = "android")]
pub(crate) static LAN_CLIENT_HITS: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
pub(crate) static REAL_AUDIO_RMS_MILLI: AtomicU32 = AtomicU32::new(80);
#[cfg(target_os = "android")]
pub(crate) static GLOBE_ACTIVE_ATOMIC: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "android")]
pub(crate) static GLOBE_COUNTRY_ATOMIC: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
pub(crate) static GLOBE_ISS_ATOMIC: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "android")]
pub fn store_real_audio_rms(val: u32) {
    REAL_AUDIO_RMS_MILLI.store(val, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
pub fn audio_rms_norm() -> f32 {
    (REAL_AUDIO_RMS_MILLI.load(Ordering::Relaxed) as f32 * 0.001).clamp(0.0, 1.0)
}

#[cfg(not(target_os = "android"))]
pub fn audio_rms_norm() -> f32 {
    0.08
}

#[cfg(target_os = "android")]
pub(crate) static TOUCH_DX_ACCUM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
#[cfg(target_os = "android")]
pub(crate) static TOUCH_DY_ACCUM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);



static THERMAL_DENIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_os = "android")]
static PROC_NET_DENIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn read_realtek_soc_temp_celsius() -> f32 {
    if THERMAL_DENIED.load(std::sync::atomic::Ordering::Relaxed) {
        return 46.0;
    }
    let mut buf = [0u8; 16];
    match std::fs::File::open("/sys/class/thermal/thermal_zone0/temp") {
        Ok(mut f) => {
            if let Ok(n) = f.read(&mut buf) {
                if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                    if let Ok(val) = s.trim().parse::<f32>() {
                        return if val > 200.0 { val * 0.001 } else { val };
                    }
                }
            }
        }
        Err(_) => {
            THERMAL_DENIED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    46.0
}

/// Met à jour la température SoC toutes les 120 frames (~2s à 60 FPS) sans allocation
pub fn poll_soc_temp_throttled(frame_counter: u64, cached_temp_c: &mut f32) -> f32 {
    if frame_counter.is_multiple_of(120) {
        *cached_temp_c = read_realtek_soc_temp_celsius();
    }
    *cached_temp_c
}

#[cfg(target_os = "android")]
pub(crate) fn read_real_free_ram_mb() -> u32 {
    let mut buf = [0u8; 384];
    if let Ok(mut f) = std::fs::File::open("/proc/meminfo") {
        if let Ok(n) = f.read(&mut buf) {
            if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                for line in s.lines() {
                    if line.starts_with("MemAvailable:") || line.starts_with("MemFree:") {
                        let kb: u32 = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(512_000);
                        return kb / 1024;
                    }
                }
            }
        }
    }
    512
}

#[cfg(target_os = "android")]
pub(crate) fn get_quebec_hm_and_solar() -> (u32, u32, (usize, usize), f32, f32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_763_480_000);

    let city = crate::city_config::get();
    let utc_off = city.utc_offset_hours();
    let qc_secs = ((secs as i64 + utc_off * 3600).rem_euclid(86_400)) as u64;
    let h = (qc_secs / 3600) as u32;
    let m = ((qc_secs % 3600) / 60) as u32;

    let day_of_year = (((secs / 86_400) + 317) % 365) as f32 + 1.0;
    let qc_hour = (qc_secs as f32) / 3600.0;
    let gamma = 2.0 * std::f32::consts::PI * (day_of_year - 1.0 + (qc_hour - 12.0) / 24.0) / 365.0;
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
             - 0.006758 * (2.0 * gamma).cos() + 0.000907 * (2.0 * gamma).sin();
    let solar_time = qc_hour + (city.lon - (utc_off as f32) * 15.0) * 4.0 / 60.0;
    let ha = (solar_time - 12.0) * 15.0_f32.to_radians();
    let lat = city.lat.to_radians();

    let elevation_deg = (lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos())
        .clamp(-1.0, 1.0).asin().to_degrees();
    let tide = (-elevation_deg * 0.0020).clamp(-0.045, 0.065);

    let target_cell = match h {
        7..=11  => (2, 3),
        12..=18 => (0, 1),
        19..=20 => (0, 0),
        _       => (1, 0),
    };
    (h, m, target_cell, tide, elevation_deg)
}


#[cfg(target_os = "android")]
pub(crate) fn scan_proc_net_tcp_status() -> (f32, f32) {
    let mut local_conns = LAN_CLIENT_HITS.load(Ordering::Relaxed) as f32;
    if PROC_NET_DENIED.load(Ordering::Relaxed) {
        return (local_conns.min(8.0), 0.0);
    }
    let mut buf = [0u8; 2048];
    let mut ext_established = 0.0f32;
    match std::fs::File::open("/proc/net/tcp") {
        Ok(mut f) => {
            if let Ok(n) = f.read(&mut buf) {
                if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                    for line in s.lines().skip(1) {
                        if line.contains(" 01 ") {
                            if line.contains(":1F90") || line.contains(":15B3") || line.contains("C0A8") {
                                local_conns += 1.0;
                            } else {
                                ext_established += 1.0;
                            }
                        }
                    }
                }
            }
        }
        Err(_) => {
            PROC_NET_DENIED.store(true, Ordering::Relaxed);
        }
    }
    (local_conns.min(8.0), if ext_established > 2.0 { 1.0 } else { 0.0 })
}

#[cfg(target_os = "android")]
pub(crate) fn ha_http_call(base_url: &str, token: &str, method: &str, path: &str, body: &str) -> Result<String, &'static str> {
    use std::io::{Read, Write};
    let host_port = base_url.trim_start_matches("http://").trim_start_matches("https://").split('/').next().unwrap_or("");
    let addr = if host_port.contains(':') { host_port.to_string() } else { format!("{}:8123", host_port) };
    let sa: std::net::SocketAddr = addr.parse().map_err(|_| "Adresse HA invalide (IP:8123)")?;
    let mut sock = std::net::TcpStream::connect_timeout(&sa, Duration::from_millis(1200)).map_err(|_| "HA injoignable")?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(1500)));
    let req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        method, path, addr, token, body.len(), body
    );
    sock.write_all(req.as_bytes()).map_err(|_| "Erreur envoi HA")?;
    let mut resp = String::new();
    let _ = sock.read_to_string(&mut resp);
    Ok(resp.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
}

#[cfg(target_os = "android")]
#[derive(Clone, Copy, Default)]
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
pub(crate) struct CriticallyDampedSpring2D {
    pub(crate) pos: [f32; 2],
    pub(crate) vel: [f32; 2],
}

#[cfg(target_os = "android")]
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
impl CriticallyDampedSpring2D {
    pub(crate) fn new(x: f32, z: f32) -> Self {
        Self { pos: [x, z], vel: [0.0, 0.0] }
    }

    #[inline]
    pub(crate) fn update(&mut self, target: [f32; 2], omega: f32, dt: f32) -> ([f32; 2], [f32; 2]) {
        let dt = dt.clamp(0.001, 0.050);
        let u = omega * dt;
        let exp_neg_u = 1.0 / (1.0 + u + 0.48 * u * u + 0.235 * u * u * u);
        for i in 0..2 {
            let x0 = self.pos[i] - target[i];
            let v0 = self.vel[i];
            let temp = (v0 + omega * x0) * dt;
            self.pos[i] = target[i] + (x0 + temp) * exp_neg_u;
            self.vel[i] = (v0 - omega * temp) * exp_neg_u;
        }
        (self.pos, self.vel)
    }
}

#[cfg(target_os = "android")]
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
pub(crate) struct GaiaApp {
    pub(crate) state: Option<GaiaState>,
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) grid_state: AppGridState,
    pub(crate) cursor_spring: CriticallyDampedSpring2D,
    pub(crate) shockwave: [f32; 3],
    pub(crate) sys_telemetry: [f32; 4],
    pub(crate) meathook: [f32; 4],
    pub(crate) net_seal: [f32; 4],
    pub(crate) impact_flash: f32,
    pub(crate) night_mode: bool,
    pub(crate) music_active: bool,
    pub(crate) watch_next_title: String,
    pub(crate) hud_top: [i32; 48],
    pub(crate) hud_bot: [i32; 48],
    pub(crate) hud_mid: [[i32; 48]; 6],
    pub(crate) hud_dirty: bool,
    pub(crate) qr_matrix: [i32; 21],
    pub(crate) ambilight_sock: Option<UdpSocket>,
    pub(crate) lt_held: bool,
    pub(crate) frame_counter: u32,
    pub(crate) fps_frames: u32,
    pub(crate) fps_last_tick: Instant,
    pub(crate) current_fps: u32,
    pub(crate) audio: HotelAudioEngine,
    pub(crate) cam_x: f32,
    pub(crate) cam_z: f32,
    pub(crate) wad_orbit: f32,
    pub(crate) in_wad_mode: bool,
    pub(crate) in_doom_fps: bool,
    pub(crate) active_wad_path: Option<&'static str>,
    pub(crate) pending_autorun_wad: Option<String>,
    pub(crate) pending_boot_target: Option<String>,
    pub(crate) game_hub: GameHubState,
    pub(crate) radial_state: crate::radial_ui::RadialInterfaceState,
    pub(crate) idle_watcher: crate::chalkboard_news::RemoteIdleWatcher,
    pub(crate) chalkboard_state: crate::chalkboard_news::ChalkboardScreensaverState,
    pub(crate) chalk_hud: crate::chalkboard_news::ChalkboardHudOverlay,
    pub(crate) lib_menu: crate::radial_ui::FreeLibraryMenu,
    pub(crate) pending_launch_path: Option<String>,
    pub shell: crate::app_shell::AppShellState,
    pub automation: crate::usb_scanner::SalonAutomationState,
    pub world_bridge: crate::world_news_bridge::WorldNewsBridge,
    pub(crate) quality_mode: bool,
    pub(crate) phases_ctrl: gaia_phases_1_20::GaiaPhasesController,
    pub(crate) start_time: Instant,
    pub(crate) last_frame: Instant,
    pub(crate) last_move_time: Instant,
}

pub struct GaiaModesState {
    pub idle: crate::chalkboard_news::RemoteIdleWatcher,
    pub chalkboard: crate::chalkboard_news::ChalkboardScreensaverState,
    pub chalk_hud: crate::chalkboard_news::ChalkboardHudOverlay,
    pub radial: crate::radial_ui::RadialInterfaceState,
    pub free_lib: crate::radial_ui::FreeLibraryMenuState,
}

impl GaiaModesState {
    pub fn new(idle_timeout_secs: f32) -> Self {
        Self {
            idle: crate::chalkboard_news::RemoteIdleWatcher::new(idle_timeout_secs),
            chalkboard: crate::chalkboard_news::ChalkboardScreensaverState::default(),
            chalk_hud: crate::chalkboard_news::ChalkboardHudOverlay::default(),
            radial: crate::radial_ui::RadialInterfaceState::default(),
            free_lib: crate::radial_ui::FreeLibraryMenuState::default(),
        }
    }

    pub fn tick_frame(&mut self, now: std::time::Instant, dt_secs: f32, in_game: bool) {
        self.idle.tick_auto_screensaver(now, in_game, &mut self.chalkboard);
        self.chalkboard.tick(dt_secs);
        self.chalk_hud.sync_from_state(&self.chalkboard);
        self.radial.tick(dt_secs);
    }

    pub fn route_key_code<F>(
        &mut self,
        key_code: i32,
        pressed: bool,
        in_game: bool,
        phases: &mut crate::gaia_phases_1_20::GaiaPhasesController,
        on_launch_file: F,
    ) -> bool
    where
        F: FnOnce(&str),
    {
        if pressed {
            self.idle.notify_remote_input();
        } else {
            return false;
        }

        if self.chalkboard.active {
            return crate::chalkboard_news::handle_chalkboard_key_code(&mut self.chalkboard, key_code, pressed);
        }

        if self.free_lib.open {
            return crate::radial_ui::handle_free_library_key(&mut self.free_lib, key_code, pressed, on_launch_file);
        }

        if self.radial.active {
            match key_code {
                21 => { self.radial.step_selection(-1); return true; }
                22 => { self.radial.step_selection(1); return true; }
                19 => { self.radial.step_selection(-2); return true; }
                20 => { self.radial.step_selection(2); return true; }
                23 | 66 | 96 => {
                    let action = self.radial.confirm_selected();
                    if matches!(action, crate::radial_ui::RadialActionKind::OpenFreeLibrary) {
                        self.radial.close_and_reset_inputs();
                        self.free_lib.open_and_scan();
                        log::info!("GAIA-LIB -> Ouverte ({} fichiers)", self.free_lib.items.len());
                    } else {
                        crate::radial_ui::dispatch_radial_action_with_gaia(action, &mut self.radial, phases, on_launch_file);
                    }
                    return true;
                }
                4 | 97 | 111 => {
                    self.radial.handle_back_button();
                    return true;
                }
                _ => return false,
            }
        }

        if matches!(key_code, 4 | 97 | 111) && !in_game {
            self.radial.reset_all_inputs();
        }

        false
    }
}

pub fn render_active_modes_hud<F>(
    chalk: &crate::chalkboard_news::ChalkboardScreensaverState,
    chalk_hud: &crate::chalkboard_news::ChalkboardHudOverlay,
    free_lib: &crate::radial_ui::FreeLibraryMenuState,
    mut draw_text_line: F,
) where
    F: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    if chalk.active && chalk.detail_open {
        let lines = chalk_hud.detail_lines();
        let start_y = 0.24_f32;
        let step_y = 0.085_f32;
        let x_pos = 0.08_f32;
        let scale = 1.0_f32;
        let chalk_rgba = [0.92_f32, 0.93_f32, 0.95_f32, 1.0_f32];
        for (idx, line) in lines.iter().enumerate() {
            if !line.is_empty() {
                let y_pos = start_y + (idx as f32) * step_y;
                draw_text_line(line, x_pos, y_pos, scale, chalk_rgba);
            }
        }
    }

    if free_lib.open {
        let summary = free_lib.hud_summary();
        if !summary.is_empty() {
            let hud_rgba = [0.88_f32, 0.92_f32, 0.98_f32, 1.0_f32];
            draw_text_line(&summary, 0.05_f32, 0.90_f32, 0.95_f32, hud_rgba);
        }
    }
}

pub struct WoodBorderUniforms {
    pub thickness: Option<glow::UniformLocation>,
    pub tint: Option<glow::UniformLocation>,
}

impl WoodBorderUniforms {
    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        use glow::HasContext;
        Self {
            thickness: gl.get_uniform_location(program, "u_wood_thickness"),
            tint: gl.get_uniform_location(program, "u_wood_tint"),
        }
    }

    pub unsafe fn upload_for_period(
        &self,
        gl: &glow::Context,
        hour: u8,
        night_mode: bool,
        detailed_quality: bool,
        is_chalkboard: bool,
        chalk_wipe: f32,
    ) {
        use glow::HasContext;
        let period = crate::chalkboard_news::DayPeriod::from_hour(hour);
        let base_thickness: f32 = if detailed_quality { 0.14 } else { 0.11 };
        let thickness: f32 = if is_chalkboard {
            chalk_wipe.clamp(0.0, 1.0)
        } else if night_mode || matches!(period, crate::chalkboard_news::DayPeriod::Night) {
            (base_thickness * 0.85f32).max(0.06f32)
        } else {
            base_thickness
        };

        let tint: [f32; 3] = if night_mode || matches!(period, crate::chalkboard_news::DayPeriod::Night) {
            [0.25, 0.14, 0.07]
        } else if matches!(period, crate::chalkboard_news::DayPeriod::Evening) {
            [0.33, 0.19, 0.09]
        } else {
            [0.42, 0.24, 0.11]
        };

        if let Some(loc) = self.thickness.as_ref() {
            gl.uniform_1_f32(Some(loc), thickness);
        }
        if let Some(loc) = self.tint.as_ref() {
            gl.uniform_3_f32(Some(loc), tint[0], tint[1], tint[2]);
        }
    }
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
#[cfg(target_os = "android")]
pub(crate) struct GaiaState {
    pub(crate) gl: Arc<glow::Context>,
    pub(crate) egl: khronos_egl::DynamicInstance<khronos_egl::EGL1_5>,
    pub(crate) egl_display: khronos_egl::Display,
    pub(crate) egl_surface: khronos_egl::Surface,
    pub(crate) egl_context: khronos_egl::Context,
    pub current_swap_interval: i32,
    pub(crate) program: glow::Program,
    pub(crate) vao: glow::VertexArray,
    pub(crate) vbo: glow::Buffer,
    pub(crate) vertex_count: i32,
    pub(crate) hd_tex: glow::Texture,
    pub(crate) wad_tex: glow::Texture,
    pub(crate) doom_fps: doom_fps::DoomFpsRenderer,
    pub(crate) ui_tex: crate::ui_textures::GaiaUiTextures,
    pub(crate) tex_salon_loc: Option<glow::UniformLocation>,
    pub(crate) tex_zen_loc: Option<glow::UniformLocation>,
    pub(crate) ui_batcher: crate::renderer::ZeroAllocUiBatcher,
    pub(crate) fonts: font_renderer::FontRenderer,
    pub(crate) live_pipe: crate::renderer::LiveHomePipeline,
    pub(crate) wood_uniforms: WoodBorderUniforms,
    pub(crate) view_proj_loc: Option<glow::UniformLocation>,
    pub(crate) time_loc: Option<glow::UniformLocation>,
    pub(crate) res_loc: Option<glow::UniformLocation>,
    pub(crate) selected_loc: Option<glow::UniformLocation>,
    pub(crate) vel_loc: Option<glow::UniformLocation>,
    pub(crate) shock_loc: Option<glow::UniformLocation>,
    pub(crate) telemetry_loc: Option<glow::UniformLocation>,
    pub(crate) meathook_loc: Option<glow::UniformLocation>,
    pub(crate) net_seal_loc: Option<glow::UniformLocation>,
    pub(crate) fx_loc: Option<glow::UniformLocation>,
    pub(crate) cursor_loc: Option<glow::UniformLocation>,
    pub(crate) hud_top_loc: Option<glow::UniformLocation>,
    pub(crate) hud_bot_loc: Option<glow::UniformLocation>,
    pub(crate) hud_mid_locs: [Option<glow::UniformLocation>; 6],
    pub(crate) quality_mode_loc: Option<glow::UniformLocation>,
    pub(crate) screensaver_loc: Option<glow::UniformLocation>,
    pub(crate) focus_uv_loc: Option<glow::UniformLocation>,
    pub(crate) focus_energy_loc: Option<glow::UniformLocation>,
    pub(crate) selected_tile_loc: Option<glow::UniformLocation>,
    pub(crate) selected_note_loc: Option<glow::UniformLocation>,
    pub(crate) detail_open_loc: Option<glow::UniformLocation>,
    pub(crate) folder_open_loc: Option<glow::UniformLocation>,
    pub(crate) sun_elevation_loc: Option<glow::UniformLocation>,
    pub(crate) hour_f_loc: Option<glow::UniformLocation>,
    pub(crate) season_loc: Option<glow::UniformLocation>,
    pub(crate) night_mode_loc: Option<glow::UniformLocation>,
}

#[cfg(target_os = "android")]
pub(crate) mod vsync_choreographer {
    use core::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};

    static VSYNC_READY: AtomicBool = AtomicBool::new(true);
    static VSYNC_POSTED: AtomicBool = AtomicBool::new(false);

    #[link(name = "android")]
    extern "C" {
        fn AChoreographer_getInstance() -> *mut c_void;
        fn AChoreographer_postFrameCallback(
            choreographer: *mut c_void,
            callback: extern "C" fn(frame_time_nanos: libc::c_long, data: *mut c_void),
            data: *mut c_void,
        );
    }

    extern "C" fn on_vsync_frame(_frame_time_nanos: libc::c_long, _data: *mut c_void) {
        VSYNC_POSTED.store(false, Ordering::Release);
        VSYNC_READY.store(true, Ordering::Release);
    }

    pub fn post_next_frame() {
        if VSYNC_POSTED.swap(true, Ordering::AcqRel) {
            return;
        }
        // SAFETY: AChoreographer_getInstance vérifié non-nul ; callback extern "C" manipulant des atomiques.
        unsafe {
            let ch = AChoreographer_getInstance();
            if !ch.is_null() {
                AChoreographer_postFrameCallback(ch, on_vsync_frame, core::ptr::null_mut());
            } else {
                VSYNC_POSTED.store(false, Ordering::Release);
                VSYNC_READY.store(true, Ordering::Release);
            }
        }
    }

    #[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
    pub fn take_ready() -> bool {
        VSYNC_READY.swap(false, Ordering::AcqRel)
    }
}

#[cfg(target_os = "android")]
impl GaiaState {
    pub fn set_target_fps_hw(&mut self, fps: u32) {
        let desired = if fps <= 30 { 2 } else { 1 };
        if self.current_swap_interval != desired
            && self.egl.swap_interval(self.egl_display, desired).is_ok()
        {
            self.current_swap_interval = desired;
            log::info!("GAIA-VSYNC -> eglSwapInterval({}) ({} FPS)", desired, if desired == 2 { 30 } else { 60 });
        }
    }
}

use std::sync::Mutex;
pub static LAST_MEASURED_FPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(60);

#[inline]
pub fn read_last_measured_fps() -> u32 {
    LAST_MEASURED_FPS.load(std::sync::atomic::Ordering::Relaxed)
}

pub static BOOT_WATCHDOG: Mutex<Option<crate::fail_safe::BootWatchdog>> = Mutex::new(None);
pub static PENDING_JAVA_CMDS: Mutex<std::collections::VecDeque<String>> = Mutex::new(std::collections::VecDeque::new());
pub static PANIC_COMBO: Mutex<crate::fail_safe::PanicKeyCombo> = Mutex::new(crate::fail_safe::PanicKeyCombo::new());
pub static RAM_IPC: Mutex<Option<crate::fail_safe::RamOnlyIpc>> = Mutex::new(None);

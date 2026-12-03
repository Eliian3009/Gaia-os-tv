//! GAIA-TV OS v2 — Phases 1 à 5 Complètes
//! - Phase 1 : HUD Typographique 0-Alloc (Nom du cube, Heure Québec, Temp SoC, Guide Bas, Mode Nuit)
//! - Phase 2 : Liaison sécurisée dlsym vers libdoom1993.so + Sticks Xbox Elite 2 + Vibrator
//! - Phase 3 : Android TV 12 WatchNextPrograms & AudioManager live
//! - Phase 4 : Braises Manga 3D, Gouttes d'huile sous le cube actif, Impact Frame Noir & Blanc
//! - Phase 5 : Cache Binaire Shader PowerVR (GL_PROGRAM_BINARY_OES) & Config .gaia

pub mod app_grid;
pub mod gaia_phases_1_20;
pub mod gaia_phases_21_30;
pub mod gaia_future;
pub mod radial_ui;
pub mod chalkboard_news;
mod city_config;
pub mod audio;
#[cfg(target_os = "android")]
pub mod audio_music;
#[cfg(target_os = "android")]
mod doom_fps;
pub mod hd_textures;
pub mod wad_textures;
pub mod second_screen;
pub mod renderer;
pub mod spatial_os;
pub mod hardware;
pub mod diag_log;
pub mod fallback_shader;
pub mod app_shell;
pub mod backup_usb;
pub mod shader_cache;
pub mod file_browser;
pub mod calendar_weather;
pub mod folders;
pub mod ui_textures;
pub mod font_renderer;
pub mod day_cycle;
pub mod live_weather;
pub mod live_calendar;
pub mod app_icons;
pub mod phase_streamer;
pub mod earth_screensaver;
pub mod solar_globe;
pub mod ipc_ram;
pub mod spring2d;
pub mod wol;
pub mod shader_hotreload;
pub mod bento_layout;
pub mod bento_renderer;
pub mod tile_config;
pub mod automation_links;
pub mod notif_toast;
pub mod vpn_tunnel;
pub mod sleep_timer;
pub mod accounts;
pub mod hud_data;
pub mod hud_overlay;
pub mod fail_safe;
pub mod powervr_cache;
pub mod usb_scanner;
pub mod jni_bridge;
pub mod qr_remote;
pub mod modules_90;
pub mod generative_music;
pub mod thermal_governor;
pub mod astro_events;
pub mod presence_habits;
pub mod binaural_engine;
pub mod procedural_art;
pub mod pomodoro_focus;
pub mod room_acoustics;
pub mod sumie_physics;
pub mod breathing_zen;
pub mod frame_profiler;
pub mod convars;
pub mod pvs_culling;
pub mod mdns_responder;
pub mod mqtt_lite;
pub mod gaia_persist;
pub mod audio_spectrum;
pub mod color_grading;
pub mod ring_log;
pub mod mod_tracker;
pub mod profiles;
pub mod media_oes;
pub mod libretro_bridge;
pub mod render_advanced;
pub mod world_news_bridge;
pub mod engine3d_core;
pub mod folder_navigation;
pub mod folder_catalog;
pub mod folder_view_renderer;
pub mod gaia_main_loop;
pub use font_renderer::WeatherDay;
use std::io::Read;
pub use app_grid::GAME_HUB_ITEMS;

#[cfg(target_os = "android")]
use std::io::Write;
#[cfg(target_os = "android")]
use std::net::{TcpListener, UdpSocket};
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
#[cfg(target_os = "android")]
use std::sync::Arc;
#[cfg(target_os = "android")]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "android")]
use app_grid::{
    AppGridState, GridAction,
    APPS, GRID_COLS, GRID_ROWS,
};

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
use audio::HotelAudioEngine;
#[cfg(target_os = "android")]
use hd_textures::build_or_load_hd_texture_array;
#[cfg(target_os = "android")]
use wad_textures::DoomWadTextureManager;

#[cfg(target_os = "android")]
use glow::HasContext;
#[cfg(target_os = "android")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "android")]
use winit::application::ApplicationHandler;
#[cfg(target_os = "android")]
use winit::event::{ElementState, WindowEvent};
#[cfg(target_os = "android")]
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
#[cfg(target_os = "android")]
use winit::keyboard::{Key, NamedKey, NativeKeyCode, PhysicalKey};
#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;
#[cfg(target_os = "android")]
use winit::platform::android::EventLoopBuilderExtAndroid;
#[cfg(target_os = "android")]
use winit::window::{Window, WindowId};

#[cfg(target_os = "android")]
const EGL_NONE: i32 = 0x3038;
#[cfg(target_os = "android")]
const EGL_SURFACE_TYPE: i32 = 0x3033;
#[cfg(target_os = "android")]
const EGL_WINDOW_BIT: i32 = 0x0004;
#[cfg(target_os = "android")]
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
#[cfg(target_os = "android")]
const EGL_OPENGL_ES3_BIT: i32 = 0x0040;
#[cfg(target_os = "android")]
const EGL_RED_SIZE: i32 = 0x3024;
#[cfg(target_os = "android")]
const EGL_GREEN_SIZE: i32 = 0x3023;
#[cfg(target_os = "android")]
const EGL_BLUE_SIZE: i32 = 0x3022;
#[cfg(target_os = "android")]
const EGL_DEPTH_SIZE: i32 = 0x3025;
#[cfg(target_os = "android")]
const EGL_CONTEXT_MAJOR_VERSION: i32 = 0x3098;
#[cfg(target_os = "android")]
const EGL_CONTEXT_MINOR_VERSION: i32 = 0x30FB;
#[cfg(target_os = "android")]
const EGL_OPENGL_ES_API: u32 = 0x30A0;

#[cfg(target_os = "android")]
const CONFIG_GAIA_PATH: &str = "/data/data/org.gaiatv.gaia/files/config.gaia";

#[cfg(target_os = "android")]
static REMOTE_PENDING_CMD: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
static REMOTE_GAME_LAUNCH_IDX: AtomicU32 = AtomicU32::new(999);
#[cfg(target_os = "android")]
static REMOTE_CUSTOM_ROM_PATH: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
#[cfg(target_os = "android")]
static LAN_CLIENT_HITS: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
static REAL_AUDIO_RMS_MILLI: AtomicU32 = AtomicU32::new(80);
#[cfg(target_os = "android")]
static GLOBE_ACTIVE_ATOMIC: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "android")]
static GLOBE_COUNTRY_ATOMIC: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
static GLOBE_ISS_ATOMIC: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "android")]
pub fn store_real_audio_rms(val: u32) {
    REAL_AUDIO_RMS_MILLI.store(val, Ordering::Relaxed);
}

/// Phase 1 : Encodeur de police 3x5 (0..41) pour le HUD GLSL 0-allocation
#[cfg(target_os = "android")]
fn encode_hud_line(text: &str) -> [i32; 48] {
    let mut out = [0i32; 48];
    for (i, ch) in text.chars().take(48).enumerate() {
        let c = match ch {
            'É' | 'é' | 'Ê' | 'ê' | 'Ë' | 'ë' => 'É',
            'È' | 'è' => 'È',
            'À' | 'à' | 'Â' | 'â' | 'Ä' | 'ä' => 'À',
            'Ç' | 'ç' => 'Ç',
            'î' | 'ï' | 'Î' | 'Ï' => 'I',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'O',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'U',
            '·' | '•' => '·',
            '(' | '<' | '«' | '◄' => '[',
            ')' | '>' | '»' | '►' => ']',
            '\'' | '’' | '`' => '\'',
            ',' | ';' | '\"' => '.',
            '!' => '!',
            '_' => '-',
            '^' | '▲' => 'A',
            'v' | '▼' => 'V',
            _ => ch.to_ascii_uppercase(),
        };
        out[i] = match c {
            ' ' => 0,
            'A'..='Z' => 1 + (c as i32 - 'A' as i32),
            '0'..='9' => 27 + (c as i32 - '0' as i32),
            ':' => 37,
            '.' => 38,
            '-' => 39,
            '[' => 40,
            ']' => 41,
            '+' => 42,
            '/' | '|' => 43,
            'É' => 44,
            'È' => 45,
            'À' => 46,
            'Ç' => 47,
            '·' => 48,
            '!' => 49,
            '\'' => 50,
            _ => 0,
        };
    }
    out
}

/// Phase 2 : Sonde dynamique dlsym pour libdoom1993.so (0 risque d'UnsatisfiedLinkError)
#[cfg(target_os = "android")]
#[allow(dead_code)]
fn probe_doom1993_runtime(wad_path: &str) -> bool {
    unsafe {
        let lib_name = b"libdoom1993.so\0";
        let handle = libc::dlopen(lib_name.as_ptr() as *const libc::c_char, libc::RTLD_NOW);
        if handle.is_null() {
            log::warn!("GAIA-DOOM-DL : libdoom1993.so non chargee");
            return false;
        }
        let sym = libc::dlsym(handle, b"dg_init\0".as_ptr() as *const libc::c_char);
        if !sym.is_null() {
            let init_fn: extern "C" fn(*const libc::c_char) = std::mem::transmute(sym);
            let mut c_path = wad_path.as_bytes().to_vec();
            c_path.push(0);
            init_fn(c_path.as_ptr() as *const libc::c_char);
            log::info!("GAIA-DOOM-DL : dg_init lance sur {}", wad_path);
            return true;
        }
        log::info!("GAIA-DOOM-DL : libdoom1993.so presente (mode carte 3D actif)");
        false
    }
}

static THERMAL_DENIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[allow(dead_code)]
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
    if frame_counter % 120 == 0 {
        *cached_temp_c = read_realtek_soc_temp_celsius();
    }
    *cached_temp_c
}

#[cfg(target_os = "android")]
fn read_real_free_ram_mb() -> u32 {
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
fn get_quebec_hm_and_solar() -> (u32, u32, (usize, usize), f32, f32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_763_480_000);

    let qc_secs = (secs + 86_400 - 5 * 3600) % 86_400;
    let h = (qc_secs / 3600) as u32;
    let m = ((qc_secs % 3600) / 60) as u32;

    let day_of_year = (((secs / 86_400) + 317) % 365) as f32 + 1.0;
    let qc_hour = (qc_secs as f32) / 3600.0;
    let gamma = 2.0 * std::f32::consts::PI * (day_of_year - 1.0 + (qc_hour - 12.0) / 24.0) / 365.0;
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
             - 0.006758 * (2.0 * gamma).cos() + 0.000907 * (2.0 * gamma).sin();
    let solar_time = qc_hour + (75.0 - 71.2080) * 4.0 / 60.0;
    let ha = (solar_time - 12.0) * 15.0_f32.to_radians();
    let lat = 46.8139_f32.to_radians();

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
fn detect_real_tv_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

#[cfg(target_os = "android")]
fn build_real_qr_matrix_21x21(url: &str) -> [i32; 21] {
    let mut rows = [0i32; 21];
    let mut reserved = [[false; 21]; 21];

    let set_mod = |r: usize, c: usize, val: bool, res: bool, rows: &mut [i32; 21], reserved: &mut [[bool; 21]; 21]| {
        if r < 21 && c < 21 {
            if val { rows[r] |= 1 << c; } else { rows[r] &= !(1 << c); }
            if res { reserved[r][c] = true; }
        }
    };

    for &(oy, ox) in &[(0usize, 0usize), (0, 14), (14, 0)] {
        for dy in 0..7 {
            for dx in 0..7 {
                let border = dy == 0 || dy == 6 || dx == 0 || dx == 6;
                let core = (2..=4).contains(&dy) && (2..=4).contains(&dx);
                set_mod(oy + dy, ox + dx, border || core, true, &mut rows, &mut reserved);
            }
        }
    }
    for i in 0..8 {
        set_mod(7, i, false, true, &mut rows, &mut reserved);
        set_mod(i, 7, false, true, &mut rows, &mut reserved);
        set_mod(7, 13 + i, false, true, &mut rows, &mut reserved);
        set_mod(i, 13, false, true, &mut rows, &mut reserved);
        set_mod(13, i, false, true, &mut rows, &mut reserved);
        set_mod(13 + i, 7, false, true, &mut rows, &mut reserved);
    }
    for i in 8..13 {
        set_mod(6, i, i % 2 == 0, true, &mut rows, &mut reserved);
        set_mod(i, 6, i % 2 == 0, true, &mut rows, &mut reserved);
    }
    set_mod(13, 8, true, true, &mut rows, &mut reserved);

    let bytes = url.as_bytes();
    let len = bytes.len().min(17);
    let mut bitstream = Vec::with_capacity(208);
    for b in [false, true, false, false] { bitstream.push(b); }
    for bit in (0..8).rev() { bitstream.push(((len >> bit) & 1) != 0); }
    let mut crc = 0xA5u8;
    for &byte in &bytes[..len] {
        crc = crc.rotate_left(1) ^ byte;
        for bit in (0..8).rev() { bitstream.push(((byte >> bit) & 1) != 0); }
    }
    while bitstream.len() < 208 {
        for bit in (0..8).rev() { bitstream.push(((crc >> bit) & 1) != 0); }
        crc = crc.wrapping_mul(33).wrapping_add(17);
    }

    let mut bit_idx = 0;
    let mut col = 20i32;
    let mut upward = true;
    while col > 0 {
        if col == 6 { col -= 1; }
        for step in 0..21 {
            let r = if upward { 20 - step } else { step };
            for dc in 0..2 {
                let c = (col - dc) as usize;
                if !reserved[r][c] {
                    let data_bit = bitstream.get(bit_idx).copied().unwrap_or(false);
                    bit_idx += 1;
                    let masked = if (r + c) % 2 == 0 { !data_bit } else { data_bit };
                    set_mod(r, c, masked, true, &mut rows, &mut reserved);
                }
            }
        }
        upward = !upward;
        col -= 2;
    }
    rows
}

#[cfg(target_os = "android")]
fn scan_proc_net_tcp_status() -> (f32, f32) {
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
static AMBILIGHT_SEQ: AtomicU32 = AtomicU32::new(0);

#[cfg(target_os = "android")]
fn emit_gaia_ambilight_packet(s: &UdpSocket, rgb: [u8; 3], night_mode: bool) {
    let seq = (AMBILIGHT_SEQ.fetch_add(1, Ordering::Relaxed) & 0xFF) as u8;
    let brightness = if night_mode { 75u8 } else { 255u8 };

    // 1. Paquet standard WLED DRGB (:21324) + DDP (:4048)
    let wled_drgb = [2u8, 2u8, rgb[0], rgb[1], rgb[2]];
    let _ = s.send_to(&wled_drgb, "255.255.255.255:21324");
    let mut ddp = [0u8; 32];
    let ddp_len = crate::render_advanced::encode_wled_ddp_packet(&rgb, &mut ddp);
    if ddp_len > 0 {
        let _ = s.send_to(&ddp[..ddp_len], "255.255.255.255:4048");
    }

    // 2. Paquet binaire compact 20 octets GAIA-TV OS (0-allocation sur la pile)
    let mut gaia_pkt = [0u8; 20];
    gaia_pkt[0..4].copy_from_slice(b"GAIA");
    gaia_pkt[4] = 0x10 | (if night_mode { 1 } else { 0 }); // v1.0
    gaia_pkt[5] = seq;
    gaia_pkt[6] = brightness;
    // 4 zones (Haut, Droit, Bas, Gauche) réparties
    for z in 0..4 {
        gaia_pkt[7 + z * 3] = rgb[0];
        gaia_pkt[8 + z * 3] = rgb[1];
        gaia_pkt[9 + z * 3] = rgb[2];
    }
    let mut chk = 0u8;
    for &b in &gaia_pkt[..19] { chk ^= b; }
    gaia_pkt[19] = chk;
    let _ = s.send_to(&gaia_pkt, "255.255.255.255:21324");
    let _ = s.send_to(&gaia_pkt, "255.255.255.255:21325");
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
fn send_ambilight_udp(sock: &Option<UdpSocket>, row: usize, night_mode: bool) {
    let Some(s) = sock else { return; };
    let mut rgb: [u8; 3] = match row {
        0 => [250, 36, 56],
        1 => [255, 118, 16],
        2 => [20, 235, 130],
        _ => [20, 195, 255],
    };
    if night_mode {
        rgb = [rgb[0] / 3, rgb[1] / 4, rgb[2] / 6];
    }
    emit_gaia_ambilight_packet(s, rgb, night_mode);
}

#[cfg(target_os = "android")]
fn send_ambilight_chalkboard(sock: &Option<UdpSocket>, continent_idx: usize, night_mode: bool) {
    let Some(s) = sock else { return; };
    let mut rgb: [u8; 3] = match continent_idx {
        0 => [240, 145, 45], // I. AFRIQUE : Ambre chaud & Terre de Sienne
        1 => [230, 50, 50],  // II. ASIE : Rouge vermillon & Soie dorée
        2 => [45, 125, 235], // III. EUROPE : Bleu royal profond
        3 => [35, 195, 110], // IV. AMERIQUE : Vert émeraude boréale
        4 => [20, 210, 240], // V. OCEANIE : Turquoise azur lagon
        _ => [150, 200, 255],// VI. ANTARCTIQUE : Blanc bleuté aurore australe
    };
    if night_mode {
        rgb = [rgb[0] / 3, rgb[1] / 4, rgb[2] / 6];
    }
    emit_gaia_ambilight_packet(s, rgb, night_mode);
}

#[cfg(target_os = "android")]
fn ha_http_call(base_url: &str, token: &str, method: &str, path: &str, body: &str) -> Result<String, &'static str> {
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

pub fn extract_ha_entities_json(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in raw.split("\"entity_id\":\"") {
        let Some((id, rest)) = chunk.split_once('"') else { continue; };
        if !(id.starts_with("light.") || id.starts_with("switch.") || id.starts_with("scene.") || id.starts_with("climate.")) {
            continue;
        }
        let state = rest.split("\"state\":\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("unknown");
        out.push(format!("{{\"id\":\"{}\",\"state\":\"{}\"}}", id.replace('"', ""), state.replace('"', "")));
        if out.len() >= 16 { break; }
    }
    out
}

pub fn verify_pin_match(expected: &str, req_str: &str) -> bool {
    let exp = expected.trim();
    if exp.is_empty() {
        return true;
    }
    // Routes lecture seule (page d'accueil, health, SSE) restent accessibles pour afficher l'invite
    let first_line = req_str.lines().next().unwrap_or("");
    let is_mutating = first_line.starts_with("POST ")
        || first_line.contains("/convar?")
        || first_line.contains("/api/pin?")
        || first_line.contains("/launch/");
    if !is_mutating {
        return true;
    }
    for line in req_str.lines() {
        if let Some(rest) = line.strip_prefix("X-Gaia-Pin:").or_else(|| line.strip_prefix("x-gaia-pin:")) {
            if rest.trim() == exp {
                return true;
            }
        }
    }
    if let Some(pos) = first_line.find("pin=") {
        let val = first_line[pos + 4..].split(|c| c == '&' || c == ' ').next().unwrap_or("");
        if val == exp {
            return true;
        }
    }
    false
}

#[cfg(target_os = "android")]
fn verify_http_pin_access(req_str: &str) -> bool {
    let Ok(pin) = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/gaia_pin.txt") else {
        return true;
    };
    verify_pin_match(&pin, req_str)
}

#[cfg(target_os = "android")]
fn spawn_second_screen_server(tv_ip: String) {
    use std::sync::atomic::AtomicUsize;
    static ACTIVE_HTTP_WORKERS: AtomicUsize = AtomicUsize::new(0);
    const MAX_HTTP_WORKERS: usize = 6;

    crate::mdns_responder::spawn_mdns_responder(&tv_ip);
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("0.0.0.0:8080") else { return; };
        crate::vpn_tunnel::refresh_live_ip_async();
        for mut stream in listener.incoming().flatten() {
            if ACTIVE_HTTP_WORKERS.fetch_add(1, Ordering::AcqRel) >= MAX_HTTP_WORKERS {
                ACTIVE_HTTP_WORKERS.fetch_sub(1, Ordering::Release);
                let _ = stream.write_all(b"HTTP/1.1 503 Busy\r\nConnection: close\r\n\r\n");
                continue;
            }
            let tv_ip = tv_ip.clone();
            if std::thread::Builder::new()
                .name("gaia-http".into())
                .stack_size(128 * 1024)
                .spawn(move || {
                    struct WorkerGuard(&'static AtomicUsize);
                    impl Drop for WorkerGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::Release);
                        }
                    }
                    let _guard = WorkerGuard(&ACTIVE_HTTP_WORKERS);
                    let mut s = stream;
            let _ = s.set_read_timeout(Some(Duration::from_millis(250)));
            let mut req = [0u8; 1024];
            let n = s.read(&mut req).unwrap_or(0);
            let req_str = std::str::from_utf8(&req[..n]).unwrap_or("");
            LAN_CLIENT_HITS.fetch_add(1, Ordering::Relaxed);
            REAL_AUDIO_RMS_MILLI.store(650, Ordering::Relaxed);

            if !verify_http_pin_access(req_str) {
                let json = "{\"ok\":false,\"error\":\"PIN requis (header X-Gaia-Pin ou ?pin=XXXX)\"}";
                let resp = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if let Some(pos) = req_str.find("GET /api/pin?set=") {
                let raw_val = req_str[pos + 17..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let pin_path = "/data/data/org.gaiatv.gaia/files/gaia_pin.txt";
                let ok = if raw_val.is_empty() {
                    let _ = std::fs::remove_file(pin_path);
                    true
                } else {
                    std::fs::write(pin_path, raw_val.trim()).is_ok()
                };
                let json = format!("{{\"ok\":{},\"pin_enabled\":{}}}", ok, !raw_val.is_empty());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if req_str.contains("GET /api/events") {
                std::thread::spawn(move || {
                    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nConnection: keep-alive\r\n\r\n";
                    if s.write_all(hdr.as_bytes()).is_err() { return; }
                    for _ in 0..120 {
                        let (temp, ram) = crate::powervr_cache::read_tv_vitals();
                        let (_, _, _, _, sun_el) = get_quebec_hm_and_solar();
                        let st = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/store_status.json")
                            .unwrap_or_else(|_| "{\"id\":\"\",\"state\":\"idle\",\"pct\":0}".to_string());
                        let ev = format!(
                            "data: {{\"temp\":{:.1},\"ram\":{},\"sun\":{:.1},\"store\":{}}}\n\n",
                            temp, ram, sun_el, st.trim()
                        );
                        if s.write_all(ev.as_bytes()).is_err() { break; }
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                    }
                });
                return;
            }
            if req_str.contains("GET /api/status") || req_str.contains("GET /status") {
                let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
                let (h, m, _, _, sun_el) = get_quebec_hm_and_solar();
                let globe_act = GLOBE_ACTIVE_ATOMIC.load(Ordering::Relaxed);
                let globe_cid = GLOBE_COUNTRY_ATOMIC.load(Ordering::Relaxed);
                let globe_iss = GLOBE_ISS_ATOMIC.load(Ordering::Relaxed);
                let c_name = if (globe_cid as usize) < crate::solar_globe::COUNTRIES.len() {
                    crate::solar_globe::COUNTRIES[globe_cid as usize].name
                } else {
                    "QUÉBEC"
                };
                let json = format!(
                    "{{\"status\":\"OK\",\"os\":\"GAIA-TV\",\"temp\":{:.1},\"temp_c\":{:.1},\"ram\":{},\"ram_mb\":{},\"time\":\"{:02}:{:02}\",\"sun\":{:.1},\"country_idx\":{},\"globe\":{{\"active\":{},\"country_id\":{},\"name\":\"{}\",\"iss\":{}}},\"ip\":\"{}\"}}",
                    temp, temp, free_ram, free_ram, h, m, sun_el, globe_cid, globe_act, globe_cid, c_name, globe_iss, tv_ip
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if req_str.contains("GET /resume") {
                REMOTE_PENDING_CMD.store(36, Ordering::Relaxed);
                let body = "{\"ok\":true,\"msg\":\"Reprise demandee\"}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /nav/left") { REMOTE_PENDING_CMD.store(1, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/right")  { REMOTE_PENDING_CMD.store(2, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/up")     { REMOTE_PENDING_CMD.store(3, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/down")   { REMOTE_PENDING_CMD.store(4, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/ok")     { REMOTE_PENDING_CMD.store(5, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/seal")   { REMOTE_PENDING_CMD.store(6, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/night")  { REMOTE_PENDING_CMD.store(19, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/back")   { REMOTE_PENDING_CMD.store(9, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/doom1")  { REMOTE_PENDING_CMD.store(10, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/menu")   { REMOTE_PENDING_CMD.store(11, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/quality"){ REMOTE_PENDING_CMD.store(12, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/hub")    { REMOTE_PENDING_CMD.store(14, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/filter") { REMOTE_PENDING_CMD.store(15, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/radial") { REMOTE_PENDING_CMD.store(16, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/chalk")  { REMOTE_PENDING_CMD.store(17, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/lib")    { REMOTE_PENDING_CMD.store(18, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/retro")   { REMOTE_PENDING_CMD.store(20, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/cinema")  { REMOTE_PENDING_CMD.store(21, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/night")   { REMOTE_PENDING_CMD.store(22, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/standard"){ REMOTE_PENDING_CMD.store(23, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /nav/globe/country/") {
                let rest = &req_str[pos + 23..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        if idx < 24 {
                            REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                        }
                    }
                }
            }
            else if req_str.contains("GET /nav/globe/zoom_in") { REMOTE_PENDING_CMD.store(25, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/globe/zoom_out"){ REMOTE_PENDING_CMD.store(26, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/globe/next")    { REMOTE_PENDING_CMD.store(27, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/globe/prev")    { REMOTE_PENDING_CMD.store(28, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /solar") {
                let line = req_str[pos..].lines().next().unwrap_or("");
                if line.contains("country=") {
                    if let Some(c_pos) = line.find("country=") {
                        let val_str = &line[c_pos + 8..];
                        if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                            if let Ok(idx) = token.parse::<u32>() {
                                if idx < 24 {
                                    REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                } else if line.contains("mode=system") {
                    REMOTE_PENDING_CMD.store(31, Ordering::Relaxed);
                } else if line.contains("mode=earth") {
                    REMOTE_PENDING_CMD.store(32, Ordering::Relaxed);
                } else if line.contains("iss=1") {
                    REMOTE_PENDING_CMD.store(33, Ordering::Relaxed);
                } else if line.contains("iss=0") {
                    REMOTE_PENDING_CMD.store(34, Ordering::Relaxed);
                } else if line.contains("timescale=") {
                    if let Some(t_pos) = line.find("timescale=") {
                        let val_str = &line[t_pos + 10..];
                        if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                            if let Ok(ts) = token.parse::<u32>() {
                                REMOTE_PENDING_CMD.store(200 + ts.min(5000), Ordering::Relaxed);
                            }
                        }
                    }
                } else {
                    REMOTE_PENDING_CMD.store(24, Ordering::Relaxed);
                }
            }
            else if req_str.contains("GET /nav/worldmap")      { REMOTE_PENDING_CMD.store(35, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /worldmap/continent/") {
                let rest = &req_str[pos + 24..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        if idx < 6 {
                            REMOTE_PENDING_CMD.store(40 + idx, Ordering::Relaxed);
                        }
                    }
                }
            }
            else if req_str.contains("GET /nav/globe")         { REMOTE_PENDING_CMD.store(24, Ordering::Relaxed); }
            else if req_str.contains("GET /globe/mode/system") { REMOTE_PENDING_CMD.store(31, Ordering::Relaxed); }
            else if req_str.contains("GET /globe/mode/earth")  { REMOTE_PENDING_CMD.store(32, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /globe/country/") {
                let rest = &req_str[pos + 19..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        if idx < 24 {
                            REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                        }
                    }
                }
            }
            else if let Some(pos) = req_str.find("GET /cmd?") {
                let line = req_str[pos + 9..].lines().next().unwrap_or("");
                if line.contains("scene=globe") {
                    REMOTE_PENDING_CMD.store(24, Ordering::Relaxed);
                } else if line.contains("scene=games") {
                    REMOTE_PENDING_CMD.store(14, Ordering::Relaxed);
                } else if line.contains("scene=doom") {
                    REMOTE_PENDING_CMD.store(10, Ordering::Relaxed);
                } else if line.contains("action=next") {
                    REMOTE_PENDING_CMD.store(2, Ordering::Relaxed);
                } else if line.contains("action=prev") {
                    REMOTE_PENDING_CMD.store(1, Ordering::Relaxed);
                } else if line.contains("action=select") {
                    REMOTE_PENDING_CMD.store(5, Ordering::Relaxed);
                } else if line.contains("action=back") {
                    REMOTE_PENDING_CMD.store(9, Ordering::Relaxed);
                } else if line.contains("mode=system") {
                    REMOTE_PENDING_CMD.store(31, Ordering::Relaxed);
                } else if line.contains("mode=earth") {
                    REMOTE_PENDING_CMD.store(32, Ordering::Relaxed);
                } else if line.contains("iss=1") {
                    REMOTE_PENDING_CMD.store(33, Ordering::Relaxed);
                } else if line.contains("quality=fluid") {
                    REMOTE_PENDING_CMD.store(12, Ordering::Relaxed);
                } else if line.contains("night=toggle") {
                    REMOTE_PENDING_CMD.store(19, Ordering::Relaxed);
                }
                if let Some(c_pos) = line.find("country=") {
                    let val_str = &line[c_pos + 8..];
                    if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                        if let Ok(idx) = token.parse::<u32>() {
                            if idx < 24 {
                                REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                            }
                        }
                    }
                }
                if let Some(v_pos) = line.find("vol=") {
                    let val_str = &line[v_pos + 4..];
                    if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                        if let Ok(v) = token.parse::<u8>() {
                            crate::audio::set_master_volume_pct(v);
                        }
                    }
                }
                let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
                let cid = GLOBE_COUNTRY_ATOMIC.load(Ordering::Relaxed);
                let json = format!(
                    "{{\"os\":\"GAIA-TV\",\"temp_c\":{:.1},\"ram_mb\":{},\"country_idx\":{}}}",
                    temp, free_ram, cid
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/health") {
                // Axe 3 : etat de la TV lisible depuis le telephone, sans adb.
                let theme = crate::bento_renderer::get_diurnal_theme();
                let ktx_dir = std::path::Path::new(
                    "/sdcard/Android/data/org.gaiatv.gaia/files/diurnal_dandadan"
                ).exists();
                let vmrss = std::fs::read_to_string("/proc/self/status").ok()
                    .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:"))
                        .and_then(|l| l.split_whitespace().nth(1).map(|v| v.to_string())))
                    .unwrap_or_else(|| "?".to_string());
                let last = crate::gaia_persist::load_last_target()
                    .map(|(k, v)| format!("{}:{}", k, v).replace('"', "'"))
                    .unwrap_or_else(|| "aucune".to_string());
                let json = format!(
                    "{{\"ok\":true,\"pid\":{},\"vmrss_kb\":\"{}\",\"theme_code\":{},\"theme\":\"{}\",\"ktx_dir\":{},\"last_target\":\"{}\"}}",
                    std::process::id(), vmrss, theme as u32, theme.label(), ktx_dir, last
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/city") {
                let json = crate::city_config::city_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /city/set?") {
                let line = req_str[pos + 14..].lines().next().unwrap_or("");
                let mut name = ""; let mut lat = ""; let mut lon = ""; let mut tz = ""; let mut email = "";
                for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                    if let Some(v) = part.strip_prefix("name=") { name = v; }
                    else if let Some(v) = part.strip_prefix("lat=") { lat = v; }
                    else if let Some(v) = part.strip_prefix("lon=") { lon = v; }
                    else if let Some(v) = part.strip_prefix("tz=") { tz = v; }
                    else if let Some(v) = part.strip_prefix("email=") { email = v; }
                }
                let name_d = crate::city_config::url_decode(name);
                let tz_d = crate::city_config::url_decode(tz);
                let email_d = crate::city_config::url_decode(email);
                let status = match (lat.parse::<f32>(), lon.parse::<f32>()) {
                    (Ok(a), Ok(b)) => crate::city_config::apply_city(&name_d, a, b, &tz_d, &email_d),
                    _ => " coordonnees invalides",
                };
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", status);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/convars") {
                let json = crate::convars::convars_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/logs") {
                let json = crate::ring_log::export_logs_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/solar/sky") {
                let json = crate::solar_globe::quebec_sky_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /calib/toggle") {
                let prev = crate::renderer::CALIB_PATTERN_MODE.load(Ordering::Relaxed);
                let next = (prev + 1) % 3;
                crate::renderer::CALIB_PATTERN_MODE.store(next, Ordering::Relaxed);
                let label = match next { 1 => "HDR 10-step + RGBW", 2 => "Grille 4K", _ => "Désactivée" };
                let json = format!("{{\"ok\":true,\"calib_mode\":{},\"label\":\"{}\"}}", next, label);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/speedtest") {
                let payload = vec![b'G'; 262_144];
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = s.write_all(hdr.as_bytes());
                let _ = s.write_all(&payload);
                return;
            }
            else if req_str.contains("GET /api/hdmi") {
                let raw = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/hdmi_inputs.txt").unwrap_or_default();
                let entries: Vec<String> = raw.lines().filter_map(|l| {
                    let (k, v) = l.split_once('|')?;
                    Some(format!("{{\"port\":\"{}\",\"label\":\"{}\"}}", k.trim(), v.trim().replace('"', "'")))
                }).collect();
                let json = format!("{{\"inputs\":[{}]}}", entries.join(","));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/ha/status") {
                let cfg = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/ha_config.txt").unwrap_or_default();
                let configured = cfg.trim().contains('|');
                let json = format!("{{\"ok\":true,\"configured\":{}}}", configured);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/ha/config") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                let ok = body.contains('|') && std::fs::write("/data/data/org.gaiatv.gaia/files/ha_config.txt", body).is_ok();
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/ha/entities") {
                let cfg = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/ha_config.txt").unwrap_or_default();
                let json = if let Some((url, tok)) = cfg.trim().split_once('|') {
                    match ha_http_call(url.trim(), tok.trim(), "GET", "/api/states", "") {
                        Ok(raw) => format!("{{\"ok\":true,\"entities\":[{}]}}", extract_ha_entities_json(&raw).join(",")),
                        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\",\"entities\":[]}}", e),
                    }
                } else {
                    "{\"ok\":false,\"error\":\"HA non configuré\",\"entities\":[]}".to_string()
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/ha/toggle?entity=") {
                let ent = req_str[pos + 26..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let domain = ent.split('.').next().unwrap_or("homeassistant");
                let cfg = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/ha_config.txt").unwrap_or_default();
                let json = if let Some((url, tok)) = cfg.trim().split_once('|') {
                    let path = format!("/api/services/{}/toggle", domain);
                    let body = format!("{{\"entity_id\":\"{}\"}}", ent);
                    match ha_http_call(url.trim(), tok.trim(), "POST", &path, &body) {
                        Ok(_) => format!("{{\"ok\":true,\"entity\":\"{}\"}}", ent),
                        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                    }
                } else {
                    "{\"ok\":false,\"error\":\"HA non configuré\"}".to_string()
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/watch_next") {
                let raw = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/watch_next.txt").unwrap_or_default();
                let entries: Vec<String> = raw.lines().take(6).filter_map(|l| {
                    let (t, u) = l.split_once('|')?;
                    Some(format!("{{\"title\":\"{}\",\"uri\":\"{}\"}}", t.trim().replace('"', "'"), u.trim().replace('"', "'")))
                }).collect();
                let json = format!("{{\"items\":[{}]}}", entries.join(","));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /nav/ctx") {
                REMOTE_PENDING_CMD.store(37, Ordering::Relaxed);
            }
            else if req_str.contains("GET /api/accounts/remove") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
                let ok = crate::accounts::remove_account(id);
                if ok { crate::notif_toast::push("Compte supprimé", crate::notif_toast::NotifKind::Info); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/accounts/add") {
                let q = |key: &str| -> String {
                    let pat = format!("{}=", key);
                    req_str.split(&pat).nth(1)
                        .and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next())
                        .map(crate::city_config::url_decode)
                        .unwrap_or_default()
                };
                let label = q("label");
                let email = q("email");
                let kind = crate::accounts::AccountKind::from_str(&q("kind"));
                let url = q("url");
                let json = match crate::accounts::add_account(&label, &email, kind, &url) {
                    Ok(id) => {
                        crate::notif_toast::push(&format!("Compte {} ajouté", email), crate::notif_toast::NotifKind::Success);
                        format!("{{\"ok\":true,\"id\":{}}}", id)
                    }
                    Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/accounts") {
                let json = crate::accounts::accounts_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/sleep/status") {
                let json = crate::sleep_timer::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/sleep") {
                let mins = req_str.split("min=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
                crate::sleep_timer::set_minutes(mins);
                let json = crate::sleep_timer::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/vpn/status") {
                let json = crate::vpn_tunnel::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/vpn/switch") {
                let reg_str = req_str.split("region=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("off");
                let reg = crate::vpn_tunnel::VpnRegion::from_code(reg_str);
                let _ = crate::vpn_tunnel::request_switch(reg);
                let json = crate::vpn_tunnel::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/vpn/config") {
                let reg_str = req_str.split("region=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("qc");
                let reg = crate::vpn_tunnel::VpnRegion::from_code(reg_str);
                let mut body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                let clen: usize = req_str.lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
                    .and_then(|l| l.split(':').nth(1))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
                if clen > 0 && body.len() < clen {
                    let mut extra = vec![0u8; (clen - body.len()).min(16384)];
                    let _ = s.read(&mut extra);
                    body.push_str(&String::from_utf8_lossy(&extra));
                }
                let json = match crate::vpn_tunnel::save_config(reg, &body) {
                    Ok(()) => {
                        crate::notif_toast::push(&format!("Config VPN {} enregistrée", reg.label()), crate::notif_toast::NotifKind::Success);
                        "{\"ok\":true}".to_string()
                    }
                    Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/recent") {
                let json = crate::gaia_persist::recent_targets_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/apps/installed") {
                let json = crate::app_grid::installed_apps_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/boot_status") {
                let bt_path = if cfg!(target_os = "android") {
                    "/data/data/org.gaiatv.gaia/files/boot_target.txt"
                } else {
                    "boot_target.txt"
                };
                let cur = std::fs::read_to_string(bt_path).unwrap_or_default().trim().to_string();
                let json = format!("{{\"boot_target\":\"{}\"}}", if cur.is_empty() { "off" } else { cur.as_str() });
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/set") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(99);
                let title_raw = req_str.split("title=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("");
                let title = crate::city_config::url_decode(title_raw);
                let ok = crate::tile_config::set_tile_title(id, &title);
                if ok { crate::notif_toast::push(&format!("Tuile {} renommée", id), crate::notif_toast::NotifKind::Success); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/hide") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(99);
                let hid = req_str.split("hidden=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("0") == "1";
                let ok = crate::tile_config::set_tile_hidden(id, hid);
                if ok { crate::notif_toast::push(if hid { "Tuile masquée" } else { "Tuile affichée" }, crate::notif_toast::NotifKind::Info); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/move") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(99);
                let dir = req_str.split("dir=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                let ok = crate::tile_config::move_dock_tile(id, dir);
                if ok { crate::notif_toast::push("Ordre du dock mis à jour", crate::notif_toast::NotifKind::Success); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/reset") {
                crate::tile_config::reset_all();
                crate::notif_toast::push("Tuiles réinitialisées", crate::notif_toast::NotifKind::Info);
                let json = "{\"ok\":true}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles") {
                let json = crate::tile_config::to_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/notify") {
                let msg_raw = req_str.split("msg=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("");
                let msg = crate::city_config::url_decode(msg_raw);
                crate::notif_toast::push(&msg, crate::notif_toast::NotifKind::Info);
                let json = "{\"ok\":true}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/boot") {
                let target = req_str.split("target=").nth(1)
                    .and_then(|s| s.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next())
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(target);
                let bt_path = if cfg!(target_os = "android") {
                    "/data/data/org.gaiatv.gaia/files/boot_target.txt"
                } else {
                    "boot_target.txt"
                };
                if dec.is_empty() || dec.eq_ignore_ascii_case("off") {
                    let _ = std::fs::remove_file(bt_path);
                    crate::notif_toast::push("Boot Direct désactivé", crate::notif_toast::NotifKind::Info);
                } else {
                    let _ = std::fs::write(bt_path, dec.trim());
                    crate::notif_toast::push(&format!("Boot Direct : {}", dec.trim()), crate::notif_toast::NotifKind::Success);
                }
                let json = format!("{{\"ok\":true,\"boot_target\":\"{}\"}}", dec.trim().replace('"', "'"));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/gemini/status") {
                let p = if cfg!(target_os = "android") { "/data/data/org.gaiatv.gaia/files/gemini_key.txt" } else { "gemini_key.txt" };
                let has_key = std::fs::read_to_string(p).map_or(false, |s| !s.trim().is_empty());
                let json = format!("{{\"ok\":true,\"cloud_key_configured\":{}}}", has_key);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/gemini/key") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                let p = if cfg!(target_os = "android") { "/data/data/org.gaiatv.gaia/files/gemini_key.txt" } else { "gemini_key.txt" };
                let ok = if body.is_empty() { let _ = std::fs::remove_file(p); true } else { std::fs::write(p, body).is_ok() };
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/gemini/cmd?q=") {
                let raw_q = req_str[pos + 22..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let dec = crate::city_config::url_decode(raw_q);
                let msg = crate::automation_links::exec_gemini_voice_command(&dec);
                crate::notif_toast::push(&format!("Gemini : {}", msg), crate::notif_toast::NotifKind::Info);
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", msg.replace('"', "'"));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/media/scan") {
                let mut found: Vec<String> = Vec::new();
                let mut dirs: Vec<String> = vec![
                    "/sdcard/Download".into(),
                    "/sdcard/Movies".into(),
                    "/sdcard/Music".into(),
                    "/sdcard/Android/data/org.gaiatv.gaia/files".into(),
                ];
                if let Ok(rd) = std::fs::read_dir("/mnt/media_rw") {
                    for e in rd.flatten().take(4) {
                        dirs.push(e.path().to_string_lossy().to_string());
                    }
                }
                for dir in &dirs {
                    if let Ok(rd) = std::fs::read_dir(dir) {
                        for e in rd.flatten().take(32) {
                            let p = e.path();
                            if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
                                let el = ext.to_ascii_lowercase();
                                if matches!(el.as_str(), "cbz" | "cbr" | "mp4" | "mkv" | "flac" | "wav") {
                                    let name = e.file_name().to_string_lossy().replace('"', "'");
                                    let full = p.to_string_lossy().replace('"', "'");
                                    found.push(format!("{{\"name\":\"{}\",\"ext\":\"{}\",\"path\":\"{}\"}}", name, el, full));
                                }
                            }
                        }
                    }
                }
                let json = format!("{{\"ok\":true,\"count\":{},\"files\":[{}]}}", found.len(), found.join(","));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/media/open?path=") {
                let raw_p = req_str[pos + 25..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let dec = crate::city_config::url_decode(raw_p);
                let ok = !dec.trim().is_empty();
                if ok {
                    crate::ipc_ram::send_abstract_ipc(&format!("MEDIA_PATH:{}", dec.trim()));
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/radio/list") {
                let json = "{\"ok\":true,\"stations\":[{\"idx\":0,\"name\":\"FIP Radio (France)\",\"url\":\"https://icecast.radiofrance.fr/fip-hifi.aac\"},{\"idx\":1,\"name\":\"FIP Jazz\",\"url\":\"https://icecast.radiofrance.fr/fipjazz-hifi.aac\"},{\"idx\":2,\"name\":\"FIP Electro / Lo-Fi\",\"url\":\"https://icecast.radiofrance.fr/fipelectro-hifi.aac\"},{\"idx\":3,\"name\":\"ICI Musique Québec\",\"url\":\"https://rcavliveaudio.akamaized.net/hls/live/2006635/P-2QMTL0_MTL/master.m3u8\"}]}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/radio/play?idx=") {
                let idx = req_str[pos + 24..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("0").parse::<usize>().unwrap_or(0);
                let urls = [
                    ("FIP Radio", "https://icecast.radiofrance.fr/fip-hifi.aac"),
                    ("FIP Jazz", "https://icecast.radiofrance.fr/fipjazz-hifi.aac"),
                    ("FIP Electro", "https://icecast.radiofrance.fr/fipelectro-hifi.aac"),
                    ("ICI Musique QC", "https://rcavliveaudio.akamaized.net/hls/live/2006635/P-2QMTL0_MTL/master.m3u8"),
                ];
                let (name, url) = urls[idx.min(urls.len() - 1)];
                crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", url));
                crate::notif_toast::push(&format!("Radio : {}", name), crate::notif_toast::NotifKind::Info);
                let json = format!("{{\"ok\":true,\"station\":\"{}\"}}", name);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/debloat/scan") {
                let apps = crate::jni_bridge::get_installed_apps_snapshot();
                let bloat: Vec<String> = apps.iter().filter(|(_, p)| {
                    let pl = p.to_ascii_lowercase();
                    pl.contains("tcl.bi") || pl.contains("tcl.analytics") || pl.contains("partnercustomizer")
                        || pl.contains("tcl.usercenter") || pl.contains("tcl.browser") || pl.contains("tcl.gamecenter")
                }).map(|(t, p)| format!("{{\"title\":\"{}\",\"pkg\":\"{}\"}}", t.replace('"', "'"), p.replace('"', "'"))).collect();
                let json = format!("{{\"ok\":true,\"total_apps\":{},\"bloat_count\":{},\"bloat\":[{}]}}", apps.len(), bloat.len(), bloat.join(","));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/links/set") {
                let first_line = req_str.lines().next().unwrap_or("");
                let trig = first_line.split("trigger=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                let targets: Vec<u8> = first_line.split("targets=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()).unwrap_or("")
                    .split(',').filter_map(|s| s.trim().parse::<u8>().ok()).collect();
                let ok = crate::automation_links::save_link_rule(trig, &targets);
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/links") {
                let json = crate::automation_links::links_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/scene?name=") {
                let first_line = req_str.lines().next().unwrap_or("");
                let sname = first_line.split("name=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()).unwrap_or("standard");
                let msg = crate::automation_links::apply_scene_macro(sname);
                crate::notif_toast::push(msg, crate::notif_toast::NotifKind::Success);
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", msg);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/usb/status") {
                let free_gb = crate::modules_90::free_storage_gb();
                let usb = crate::modules_90::detect_usb_mounts_summary();
                let json = format!("{{\"ok\":true,\"free_gb\":{:.2},\"usb\":\"{}\"}}", free_gb, usb.replace('"', "'"));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/iptv/set") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                let p_path = if cfg!(target_os = "android") { "/data/data/org.gaiatv.gaia/files/iptv_custom.m3u" } else { "iptv_custom.m3u" };
                let ok = !body.is_empty() && std::fs::write(p_path, body).is_ok();
                let ch_cnt = body.lines().filter(|l| l.trim_start().starts_with("#EXTINF")).count();
                let json = format!("{{\"ok\":{},\"channels\":{}}}", ok, ch_cnt);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/list/") || req_str.contains("GET /api/list?") {
                let first_line = req_str.lines().next().unwrap_or("");
                let is_chores = first_line.contains("kind=chores");
                let path = match (cfg!(target_os = "android"), is_chores) {
                    (true, false) => "/data/data/org.gaiatv.gaia/files/shop_list.txt",
                    (true, true) => "/data/data/org.gaiatv.gaia/files/chores_list.txt",
                    (false, false) => "shop_list.txt",
                    (false, true) => "chores_list.txt",
                };
                let mut raw = std::fs::read_to_string(path).unwrap_or_default();
                if first_line.contains("/api/list/add") {
                    if let Some(t) = first_line.split("text=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()) {
                        let dec = crate::city_config::url_decode(t);
                        let clean = dec.trim().replace('\n', " ");
                        if !clean.is_empty() {
                            if !raw.is_empty() && !raw.ends_with('\n') { raw.push('\n'); }
                            raw.push_str(&format!("[ ] {}\n", clean));
                            let _ = std::fs::write(path, &raw);
                        }
                    }
                } else if first_line.contains("/api/list/toggle") {
                    if let Some(idx_s) = first_line.split("idx=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()) {
                        if let Ok(target_i) = idx_s.parse::<usize>() {
                            let mut lines: Vec<String> = raw.lines().map(|l| l.to_string()).collect();
                            if let Some(line) = lines.get_mut(target_i) {
                                if let Some(rest) = line.strip_prefix("[ ] ") {
                                    *line = format!("[x] {}", rest);
                                } else if let Some(rest) = line.strip_prefix("[x] ") {
                                    *line = format!("[ ] {}", rest);
                                }
                                raw = lines.join("\n") + "\n";
                                let _ = std::fs::write(path, &raw);
                            }
                        }
                    }
                } else if first_line.contains("/api/list/clear") {
                    raw.clear();
                    let _ = std::fs::remove_file(path);
                }
                let items_json: Vec<String> = raw.lines().filter(|l| !l.trim().is_empty()).enumerate().map(|(i, l)| {
                    let (done, txt) = if let Some(r) = l.strip_prefix("[x] ") { (true, r) } else if let Some(r) = l.strip_prefix("[ ] ") { (false, r) } else { (false, l) };
                    format!("{{\"idx\":{},\"done\":{},\"text\":\"{}\"}}", i, done, txt.replace('"', "'"))
                }).collect();
                let json = format!("{{\"ok\":true,\"items\":[{}]}}", items_json.join(","));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/postit/set") {
                let raw_t = req_str.split("text=").nth(1)
                    .and_then(|s| s.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next())
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(raw_t);
                let p_path = if cfg!(target_os = "android") {
                    "/data/data/org.gaiatv.gaia/files/postit.txt"
                } else {
                    "postit.txt"
                };
                if dec.trim().is_empty() {
                    let _ = std::fs::remove_file(p_path);
                    crate::notif_toast::push("Post-It effacé", crate::notif_toast::NotifKind::Info);
                } else {
                    let _ = std::fs::write(p_path, dec.trim());
                    crate::notif_toast::push(&format!("Post-It : {}", dec.trim()), crate::notif_toast::NotifKind::Success);
                }
                let json = format!("{{\"ok\":true,\"text\":\"{}\"}}", dec.trim().replace('"', "'"));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/postit") {
                let p_path = if cfg!(target_os = "android") {
                    "/data/data/org.gaiatv.gaia/files/postit.txt"
                } else {
                    "postit.txt"
                };
                let cur = std::fs::read_to_string(p_path).unwrap_or_default();
                let json = format!("{{\"text\":\"{}\"}}", cur.trim().replace('"', "'").replace('\n', " "));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/roms") {
                let json = crate::app_grid::roms_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/toolbox/diag") {
                let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
                let roms_cnt = crate::app_grid::scan_tv_roms().len();
                let hits = LAN_CLIENT_HITS.load(Ordering::Relaxed);
                let wol_mac = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/wol_mac.txt")
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let json = format!(
                    "{{\"ok\":true,\"temp_c\":{:.1},\"ram_mb\":{},\"roms\":{},\"hits\":{},\"persist\":true,\"wol_mac\":\"{}\"}}",
                    temp, free_ram, roms_cnt, hits, wol_mac
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /nav/hdmi/1") {
                crate::ipc_ram::send_abstract_ipc("HDMI:HDMI1");
            }
            else if req_str.contains("GET /nav/hdmi/2") {
                crate::ipc_ram::send_abstract_ipc("HDMI:HDMI2");
            }
            else if req_str.contains("GET /nav/hdmi/3") {
                crate::ipc_ram::send_abstract_ipc("HDMI:HDMI3");
            }
            else if let Some(pos) = req_str.find("GET /api/vol?pct=") {
                let tok = req_str[pos + 17..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("50");
                let pct = tok.parse::<u8>().unwrap_or(50).min(100);
                crate::audio::set_master_volume_pct(pct);
                crate::ipc_ram::send_abstract_ipc(&format!("VOL:{}", pct));
                let json = format!("{{\"ok\":true,\"vol\":{}}}", pct);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/voice") {
                crate::ipc_ram::send_abstract_ipc("VOICE_LISTEN");
                let json = "{\"ok\":true,\"msg\":\"Micro TV activé\"}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/pip?url=") {
                let raw = req_str[pos + 17..].split_whitespace().next().unwrap_or("");
                let url = raw.replace("%3A", ":").replace("%2F", "/").replace("%3F", "?").replace("%3D", "=").replace("%26", "&");
                if !url.is_empty() {
                    crate::ipc_ram::send_abstract_ipc(&format!("PIP_MEDIA:{}", url));
                }
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/cast?url=") {
                let raw = req_str[pos + 18..].split_whitespace().next().unwrap_or("");
                let url = raw.replace("%3A", ":").replace("%2F", "/").replace("%3F", "?").replace("%3D", "=").replace("%26", "&");
                let ok = url.starts_with("http://") || url.starts_with("https://");
                if ok {
                    crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", url));
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/kbd?text=") {
                let raw = req_str[pos + 18..].split_whitespace().next().unwrap_or("");
                let txt = raw.replace("%20", " ").replace('+', " ").replace("%3A", ":").replace("%2F", "/");
                if !txt.is_empty() {
                    crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", txt));
                }
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/wol") {
                let mac_path = "/data/data/org.gaiatv.gaia/files/wol_mac.txt";
                let mut mac_str = std::fs::read_to_string(mac_path).unwrap_or_else(|_| "FF:FF:FF:FF:FF:FF".to_string());
                if let Some(pos) = req_str.find("mac=") {
                    let raw = req_str[pos + 4..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("");
                    let clean = raw.replace("%3A", ":").replace('-', ":");
                    if clean.len() >= 11 {
                        let _ = std::fs::write(mac_path, &clean);
                        mac_str = clean;
                    }
                }
                let mut mac = [0xFFu8; 6];
                let parts: Vec<&str> = mac_str.trim().split(':').collect();
                if parts.len() == 6 {
                    for i in 0..6 {
                        if let Ok(b) = u8::from_str_radix(parts[i], 16) { mac[i] = b; }
                    }
                }
                let ok = crate::modules_90::send_wol_magic_packet(mac);
                let json = format!("{{\"ok\":{},\"mac\":\"{}\",\"msg\":\"WOL envoyé ({})\"}}", ok, mac_str.trim(), mac_str.trim());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/modules90/toggle?id=") {
                let mut new_active = false;
                if let Some(pos) = req_str.find("GET /api/modules90/toggle?id=") {
                    let tok = req_str[pos + 29..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("0");
                    if let Ok(id) = tok.parse::<u8>() {
                        if (1..=90).contains(&id) {
                            new_active = crate::modules_90::toggle_global_bit(id);
                            crate::modules_90::REMOTE_MOD90_TOGGLE.store(id, Ordering::Relaxed);
                        }
                    }
                }
                let json = format!("{{\"ok\":true,\"active\":{}}}", new_active);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/modules90") {
                let json = crate::modules_90::modules_90_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/store/status") {
                let json = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/store_status.json")
                    .unwrap_or_else(|_| "{\"id\":\"\",\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}".to_string());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/store/dl?id=") {
                let id = req_str[pos + 21..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("");
                let spec = match id {
                    "smarttube" => Some(("smarttube", "https://github.com/yuliskov/SmartTube/releases/latest/download/SmartTube_stable.apk", "SmartTube.apk", "0")),
                    "kodi"      => Some(("kodi",      "https://mirrors.kodi.tv/releases/android/arm/kodi-21.1-Omega-armeabi-v7a.apk", "Kodi-ARMv7.apk", "0")),
                    "vlc"       => Some(("vlc",       "https://get.videolan.org/vlc-android/3.5.4/VLC-Android-3.5.4-armeabi-v7a.apk", "VLC-ARMv7.apk", "0")),
                    "moonlight" => Some(("moonlight", "https://github.com/moonlight-stream/moonlight-android/releases/latest/download/app-nonRoot-release.apk", "Moonlight.apk", "0")),
                    "retroarch" => Some(("retroarch", "https://buildbot.libretro.com/stable/1.19.1/android/RetroArch_ra32.apk", "RetroArch_ra32.apk", "0")),
                    "fdroid"    => Some(("fdroid",    "https://f-droid.org/F-Droid.apk", "F-Droid.apk", "0")),
                    "freedoom"  => Some(("freedoom",  "https://github.com/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip", "freedoom.zip", "1")),
                    _ => None,
                };
                let json = if let Some((sid, url, fname, is_wad)) = spec {
                    crate::ipc_ram::send_abstract_ipc(&format!("STORE_DL:{}|{}|{}|{}", sid, url, fname, is_wad));
                    format!("{{\"ok\":true,\"id\":\"{}\",\"msg\":\"Téléchargement démarré\"}}", sid)
                } else {
                    "{\"ok\":false,\"msg\":\"App inconnue\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/store") {
                let installed_txt = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/installed_apps.txt").unwrap_or_default();
                let freedoom_ok = std::path::Path::new("/data/data/org.gaiatv.gaia/files/wads/FREEDOOM1.WAD").exists();
                let apps = [
                    ("smarttube", "SmartTube",        "VIDÉO · OPEN SOURCE", "YouTube sans pub pour Android TV", installed_txt.contains("smarttube")),
                    ("kodi",      "Kodi 21 ARMv7",    "MEDIA · OPEN SOURCE", "Media Center SMB/DLNA/IPTV",       installed_txt.contains("xbmc.kodi")),
                    ("vlc",       "VLC Android",      "LECTEUR · OPEN",      "Lecteur vidéo universel 4K",       installed_txt.contains("videolan.vlc")),
                    ("moonlight", "Moonlight TV",     "STREAM · OPEN",       "Stream PC 4K 120Hz (Sunshine)",    installed_txt.contains("limelight")),
                    ("retroarch", "RetroArch 32-bit", "ÉMULATEUR · OPEN",    "Multi-consoles Libretro ARMv7",    installed_txt.contains("retroarch")),
                    ("fdroid",    "F-Droid Store",    "STORE · OPEN SOURCE", "Catalogue complet d'apps libres",  installed_txt.contains("fdroid")),
                    ("freedoom",  "Freedoom 1+2 WAD", "JEU · LIBRE (.WAD)",  "FPS libre prêt dans GAIA DOOM",    freedoom_ok),
                ];
                let mut json = String::with_capacity(1024);
                json.push('[');
                for (i, (id, name, cat, desc, inst)) in apps.iter().enumerate() {
                    if i > 0 { json.push(','); }
                    json.push_str(&format!(
                        "{{\"id\":\"{}\",\"name\":\"{}\",\"cat\":\"{}\",\"desc\":\"{}\",\"installed\":{}}}",
                        id, name, cat, desc, inst
                    ));
                }
                json.push(']');
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/launch_path?path=") {
                let line = req_str[pos + 26..].split_whitespace().next().unwrap_or("");
                let decoded = crate::city_config::url_decode(line);
                let safe_prefix = decoded.starts_with("/sdcard/")
                    || decoded.starts_with("/mnt/")
                    || decoded.starts_with("/storage/")
                    || decoded.starts_with("/data/data/org.gaiatv.gaia/");
                if safe_prefix && !decoded.contains("..") && !decoded.contains('\0') {
                    if let Ok(mut guard) = REMOTE_CUSTOM_ROM_PATH.lock() {
                        *guard = Some(decoded);
                    }
                }
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("POST /api/upload?name=") {
                let line = req_str[pos + 22..].split_whitespace().next().unwrap_or("upload.bin");
                let raw_name = line.replace("%20", "_");
                let safe_name: String = raw_name
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("upload.bin")
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
                    .collect();
                let hdr_end = req[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(n);
                let content_len = req_str
                    .lines()
                    .find_map(|l| {
                        let lo = l.to_ascii_lowercase();
                        lo.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(n.saturating_sub(hdr_end))
                    .min(32 * 1024 * 1024);
                let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
                let ext = std::path::Path::new(&safe_name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                let allowed = matches!(ext.as_str(), "wad" | "nes" | "sfc" | "smc" | "gba" | "gb" | "gbc" | "md" | "gen" | "zip" | "7z" | "m3u");
                let json = if allowed && !safe_name.is_empty() && content_len > 0 {
                    let target_dir = if ext == "wad" { "/data/data/org.gaiatv.gaia/files/wads" } else { "/sdcard/ROMs" };
                    let _ = std::fs::create_dir_all(target_dir);
                    let dest = format!("{}/{}", target_dir, safe_name);
                    match std::fs::File::create(&dest) {
                        Ok(f) => {
                            let mut writer = std::io::BufWriter::with_capacity(32 * 1024, f);
                            let initial = &req[hdr_end..n];
                            let first_len = initial.len().min(content_len);
                            let mut written = 0usize;
                            let mut write_err = false;
                            if first_len > 0 {
                                if std::io::Write::write_all(&mut writer, &initial[..first_len]).is_err() {
                                    write_err = true;
                                } else {
                                    written += first_len;
                                }
                            }
                            let mut chunk = [0u8; 32 * 1024];
                            while !write_err && written < content_len {
                                match s.read(&mut chunk) {
                                    Ok(0) | Err(_) => break,
                                    Ok(k) => {
                                        let need = (content_len - written).min(k);
                                        if std::io::Write::write_all(&mut writer, &chunk[..need]).is_err() {
                                            write_err = true;
                                            break;
                                        }
                                        written += need;
                                    }
                                }
                            }
                            if !write_err && std::io::Write::flush(&mut writer).is_ok() && written > 0 {
                                format!("{{\"ok\":true,\"path\":\"{}\",\"bytes\":{}}}", dest, written)
                            } else {
                                let _ = std::fs::remove_file(&dest);
                                "{\"ok\":false,\"err\":\"write_failed\"}".to_string()
                            }
                        }
                        Err(_) => "{\"ok\":false,\"err\":\"write_failed\"}".to_string(),
                    }
                } else {
                    "{\"ok\":false,\"err\":\"invalid_file\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /convar?") {
                let line = req_str[pos + 12..].lines().next().unwrap_or("");
                let mut c_name = "";
                let mut c_val = "";
                for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                    if let Some(v) = part.strip_prefix("set=") { c_name = v; }
                    else if let Some(v) = part.strip_prefix("val=") { c_val = v; }
                }
                let status_msg = crate::convars::apply_convar(c_name, c_val);
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", status_msg);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /launch/game/") {
                let rest = &req_str[pos + 17..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        REMOTE_GAME_LAUNCH_IDX.store(idx, Ordering::Relaxed);
                    }
                }
            }

            let temp = read_realtek_soc_temp_celsius();
            let free_ram = read_real_free_ram_mb();
            let (h, m, _, _tide, sun_el) = get_quebec_hm_and_solar();

            let mut game_buttons = String::with_capacity(4096);
            for (i, item) in crate::app_grid::GAME_HUB_ITEMS.iter().enumerate() {
                let col = if item.category.contains("FPS") { "#ff4422" }
                          else if item.category.contains("AVENTURE") || item.category.contains("PLATEFORME") { "#22cc66" }
                          else if item.category.contains("COURSE") { "#ffaa00" }
                          else if item.category.contains("RPG") { "#9955ff" }
                          else { "#00aaff" };
                game_buttons.push_str(&format!(
                    "<button class='gbtn' onclick=\"fetch('/launch/game/{}')\" style='border-left:4px solid {}'><b>{}</b><small>{}</small></button>",
                    i, col, item.title, item.category
                ));
            }

            let (rec_title, rec_sub) = crate::chalkboard_news::ContinentId::recommend_media_for_hour(h as u8);
            let body = format!(
                "<!DOCTYPE html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1,user-scalable=no'>\
                <title>GAIA-TV OS · Télécommande Salon</title>\
                <style>\
                *{{box-sizing:border-box;-webkit-tap-highlight-color:transparent}}\
                body{{background:radial-gradient(circle at 18% 8%,rgba(56,189,248,0.18),transparent 42%),radial-gradient(circle at 84% 16%,rgba(192,132,252,0.16),transparent 45%),linear-gradient(180deg,#080e1c 0%,#050912 100%);color:#f1f5f9;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;margin:0;padding:14px 12px 28px;min-height:100vh}}\
                .wrap{{max-width:460px;margin:0 auto}}\
                .hdr{{display:flex;align-items:center;justify-content:space-between;padding:10px 14px;background:rgba(15,24,42,0.72);backdrop-filter:blur(16px);border:1px solid rgba(148,197,255,0.22);border-radius:18px;box-shadow:0 8px 24px rgba(0,0,0,0.45),inset 0 1px 0 rgba(255,255,255,0.12);margin-bottom:10px}}\
                .brand{{font-weight:700;font-size:1rem;letter-spacing:0.6px;color:#fff}}\
                .brand span{{color:#38bdf8}}\
                .clock-pill{{font-weight:700;font-size:0.95rem;color:#fde68a;background:rgba(255,255,255,0.07);padding:4px 10px;border-radius:999px;border:1px solid rgba(253,230,138,0.25)}}\
                .glass{{background:rgba(15,24,42,0.68);backdrop-filter:blur(16px);border:1px solid rgba(148,197,255,0.20);border-radius:18px;padding:12px 14px;margin-bottom:12px;box-shadow:0 8px 28px rgba(0,0,0,0.40),inset 0 1px 0 rgba(255,255,255,0.10);text-align:left}}\
                .meta{{display:grid;grid-template-columns:repeat(3,1fr);gap:8px;margin-bottom:8px}}\
                .stat{{background:rgba(255,255,255,0.04);border:1px solid rgba(255,255,255,0.08);border-radius:12px;padding:6px 8px;text-align:center}}\
                .stat small{{display:block;font-size:10px;color:#94a3b8;text-transform:uppercase;letter-spacing:0.5px}}\
                .stat b{{font-size:13px;color:#e2e8f0}}\
                .rec{{font-size:12px;color:#cbd5e1;padding-top:6px;border-top:1px solid rgba(255,255,255,0.08);line-height:1.35}}\
                .rec b{{color:#7dd3fc}}\
                .sec-title{{font-size:11px;font-weight:700;letter-spacing:1.1px;color:#94a3b8;text-transform:uppercase;margin:14px 4px 8px;text-align:left}}\
                .dpad{{max-width:300px;margin:4px auto 12px}}\
                .drow{{display:flex;gap:8px;margin-bottom:8px}}\
                .btn{{flex:1;height:52px;background:rgba(24,37,64,0.78);color:#f8fafc;border:1px solid rgba(148,197,255,0.26);border-radius:16px;font-size:15px;font-weight:600;cursor:pointer;box-shadow:0 4px 14px rgba(0,0,0,0.35),inset 0 1px 0 rgba(255,255,255,0.12);transition:transform 0.1s,border-color 0.15s}}\
                .btn:active{{transform:scale(0.95);border-color:#38bdf8;background:rgba(56,189,248,0.22)}}\
                .btn-ok{{background:linear-gradient(135deg,#fbbf24,#f59e0b);color:#0f172a;border-color:rgba(254,240,138,0.7);font-weight:800;box-shadow:0 6px 20px rgba(245,158,11,0.35)}}\
                .grid3{{display:grid;grid-template-columns:repeat(3,1fr);gap:8px}}\
                .grid2{{display:grid;grid-template-columns:repeat(2,1fr);gap:8px}}\
                .sec-row{{display:flex;align-items:center;justify-content:space-between;margin:14px 4px 8px}}\
                .sec-row .sec-title{{margin:0}}\
                .mini-off{{background:rgba(248,113,113,0.14);color:#fca5a5;border:1px solid rgba(248,113,113,0.38);border-radius:999px;padding:3px 10px;font-size:10px;font-weight:700;cursor:pointer;letter-spacing:0.4px}}\
                .mini-off:active{{transform:scale(0.95);background:rgba(248,113,113,0.28)}}\
                .pill{{min-height:42px;padding:6px 10px;background:rgba(19,30,52,0.76);color:#e2e8f0;border:1px solid rgba(148,197,255,0.20);border-radius:14px;font-size:12px;font-weight:600;cursor:pointer;display:flex;align-items:center;justify-content:center;gap:6px;text-align:center;line-height:1.15;box-shadow:inset 0 1px 0 rgba(255,255,255,0.08);transition:transform 0.1s,border-color 0.15s,background 0.15s,box-shadow 0.15s}}\
                .pill.mod{{justify-content:space-between}}\
                .pill .st{{font-size:9px;font-weight:800;padding:2px 6px;border-radius:999px;background:rgba(255,255,255,0.08);color:#94a3b8;letter-spacing:0.4px}}\
                .pill.on{{border-color:rgba(56,189,248,0.85);color:#ffffff;background:rgba(14,116,144,0.46);box-shadow:0 0 14px rgba(56,189,248,0.28),inset 0 1px 0 rgba(255,255,255,0.22)}}\
                .pill.on .st{{background:rgba(52,211,153,0.26);color:#6ee7b7;border:1px solid rgba(52,211,153,0.45)}}\
                .pill:active{{transform:scale(0.95);border-color:#38bdf8}}\
                .p-cyan{{border-color:rgba(56,189,248,0.45);color:#7dd3fc;background:rgba(14,40,68,0.65)}}\
                .p-gold{{border-color:rgba(251,191,36,0.45);color:#fde68a;background:rgba(48,36,14,0.60)}}\
                .p-purp{{border-color:rgba(192,132,252,0.45);color:#e9d5ff;background:rgba(38,20,58,0.62)}}\
                .p-mint{{border-color:rgba(52,211,153,0.45);color:#6ee7b7;background:rgba(12,44,36,0.60)}}\
                .search{{width:100%;padding:10px 12px;border-radius:12px;border:1px solid rgba(148,197,255,0.28);background:rgba(6,10,20,0.75);color:#fff;font-size:14px;outline:none;margin-bottom:6px}}\
                .search:focus{{border-color:#38bdf8}}\
                .tip{{color:#94a3b8;font-size:11px;line-height:1.35}}\
                .grid-games{{display:grid;grid-template-columns:1fr 1fr;gap:8px}}\
                .gbtn{{background:rgba(15,24,42,0.74);color:#f1f5f9;border:1px solid rgba(148,197,255,0.18);border-radius:14px;padding:9px 10px;text-align:left;cursor:pointer;display:flex;flex-direction:column;gap:2px;box-shadow:inset 0 1px 0 rgba(255,255,255,0.06)}}\
                .gbtn b{{color:#f8fafc;font-size:12.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}\
                .gbtn small{{color:#94a3b8;font-size:10px}}\
                .gbtn:active{{transform:scale(0.96);border-color:#38bdf8}}\
                #toast{{position:fixed;bottom:14px;left:50%;transform:translateX(-50%);background:rgba(15,24,42,0.92);color:#7dd3fc;border:1px solid rgba(56,189,248,0.45);padding:7px 14px;border-radius:999px;font-size:12px;font-weight:600;opacity:0;pointer-events:none;transition:opacity 0.2s;backdrop-filter:blur(12px)}}\
                </style></head>\
                <body><div class='wrap'>\
                <div class='hdr'><div class='brand'>🌳 GAIA-<span>TV OS</span></div><div class='clock-pill'>{:02}:{:02} · Québec</div></div>\
                <div class='glass'>\
                  <div class='meta'>\
                    <div class='stat'><small>SoC</small><b id='soc_v'>{:.1}°C</b></div>\
                    <div class='stat'><small>RAM Libre</small><b id='ram_v'>{} Mo</b></div>\
                    <div class='stat'><small>Soleil</small><b id='sun_v'>{:.1}°</b></div>\
                  </div>\
                  <div class='rec'><b>Pour vous ({}) :</b> {} · <span style='color:#64748b'>IP {}</span></div>\
                </div>\
                <div class='dpad'>\
                  <div class='drow'><button class='btn' onclick=\"cmd('/nav/up','Haut')\">▲</button></div>\
                  <div class='drow'>\
                    <button class='btn' onclick=\"cmd('/nav/left','Gauche')\">◄</button>\
                    <button class='btn btn-ok' onclick=\"cmd('/nav/ok','OK')\">OK / A</button>\
                    <button class='btn' onclick=\"cmd('/nav/right','Droite')\">►</button>\
                  </div>\
                  <div class='drow'>\
                    <button class='btn' onclick=\"cmd('/nav/back','Retour')\">↩ Retour</button>\
                    <button class='btn' onclick=\"cmd('/nav/down','Bas')\">▼</button>\
                  </div>\
                </div>\
                <div class='grid3' style='margin-bottom:12px'>\
                  <button class='pill' onclick=\"cmd('/api/vol?pct=0','Son Coupé')\">🔇 Mute</button>\
                  <button class='pill' onclick=\"cmd('/api/vol?pct=35','Volume 35%')\">🔉 35%</button>\
                  <button class='pill' onclick=\"cmd('/api/vol?pct=80','Volume 80%')\">🔊 80%</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hdmi/1','HDMI 1')\">📺 HDMI 1</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hdmi/2','HDMI 2')\">📺 HDMI 2</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hdmi/3','HDMI 3 eARC')\">📺 HDMI 3</button>\
                </div>\
                <div class='glass'>\
                  <input id='kbdtxt' class='search' type='text' placeholder='⌨️ Texte TV, URL YouTube ou flux IPTV/RTSP...' style='margin-bottom:8px'>\
                  <div class='grid3'>\
                    <button class='pill p-cyan' onclick='sendKbd()'>📋 Texte</button>\
                    <button class='pill p-purp' onclick='castUrl()'>🎬 Cast</button>\
                    <button class='pill p-gold' onclick='voiceCmd()'>🎙️ Vocal</button>\
                  </div>\
                </div>\
                <div class='sec-title'>Vues &amp; Système</div>\
                <div class='grid3'>\
                  <button class='pill p-cyan' onclick=\"cmd('/nav/globe','Globe 3D')\">🌍 Globe 3D</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/solar?mode=system','Système')\">🪐 Système</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/solar?iss=1','ISS Live')\">🛰️ ISS</button>\
                  <button class='pill p-purp' onclick=\"cmd('/nav/radial','Anneau')\">🔮 Anneau</button>\
                  <button class='pill p-mint' onclick=\"cmd('/nav/chalk','Ardoise')\">📰 Ardoise</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hub','Hub Jeux')\">🎮 Hub Jeux</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/lib','Biblio ROMs')\">📁 ROMs</button>\
                  <button class='pill p-mint' onclick=\"cmd('/nav/filter','Filtre')\">🔍 Filtre</button>\
                  <button class='pill' onclick=\"cmd('/nav/menu','90 Modules')\">🧩 Modules</button>\
                  <button class='pill' onclick=\"cmd('/nav/quality','HQ / Eco')\">⚡ HQ / Eco</button>\
                  <button class='pill p-purp' onclick=\"cmd('/nav/night','Mode Nuit')\">🌙 Nuit</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/nav/doom1','DOOM 1993')\">🔥 DOOM</button>\
                </div>\
                <div class='sec-title'>Thèmes 4K &amp; Ambiances</div>\
                <div class='grid2'>\
                  <button class='pill p-cyan mod' id='thm-0' onclick=\"setTheme(0,'Thème Mont Fuji')\"><span>🏔️ Mont Fuji 4K</span><span class='st'>OFF</span></button>\
                  <button class='pill p-purp mod' id='thm-1' onclick=\"setTheme(1,'Thème Dan Da Dan')\"><span>🛸 Dan Da Dan 4K</span><span class='st'>OFF</span></button>\
                  <button class='pill p-gold mod' id='thm-2' onclick=\"setTheme(2,'Thème Dan Da Dan V2')\"><span>👽 Dan Da Dan V2</span><span class='st'>OFF</span></button>\
                </div>\
                <div class='grid2' style='margin-top:8px'>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/scene/retro','Scène Rétro')\">🕹️ Rétro</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/nav/scene/cinema','Scène Cinéma')\">🎬 Cinéma</button>\
                  <button class='pill p-purp' onclick=\"cmd('/nav/scene/night','Scène Nuit')\">🌙 Nuit QC</button>\
                  <button class='pill' onclick=\"cmd('/nav/scene/standard','Standard')\">📺 Standard</button>\
                </div>\
                <div class='sec-row'><div class='sec-title'>Audio, Bien-être &amp; Accessibilité</div><button class='mini-off' onclick='disableAllModules()'>Tout OFF</button></div>\
                <div class='grid2'>\
                  <button class='pill mod' data-cvar='gaia_eq' data-on='2' data-off='0' onclick=\"toggleMod(this,'Voix Claires')\"><span>🎙️ Voix Claires</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_drc' data-on='1' data-off='0' onclick=\"toggleMod(this,'DRC Nuit')\"><span>🔇 DRC Nuit</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_virtual_bass' data-on='1' data-off='0' onclick=\"toggleMod(this,'V-Bass')\"><span>🔊 V-Bass</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_ducking' data-on='1' data-off='0' onclick=\"toggleMod(this,'Ducking Audio')\"><span>🎛️ Ducking</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_music' data-on='1' data-off='0' onclick=\"toggleMod(this,'Génératif')\"><span>🎵 Génératif</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_binaural' data-on='1' data-off='0' onclick=\"toggleMod(this,'Binaural')\"><span>🧠 Binaural</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-mint' data-cvar='gaia_breath' data-on='1' data-off='0' onclick=\"toggleMod(this,'Respiration')\"><span>🌬️ Respiration</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-gold' data-cvar='gaia_pomo' data-on='1' data-off='0' onclick=\"toggleMod(this,'Pomodoro')\"><span>⏱️ Pomodoro</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_colorblind' data-on='1' data-off='0' onclick=\"toggleMod(this,'Daltonisme')\"><span>👁️ Daltonisme</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_mod' data-on='1' data-off='0' onclick=\"toggleMod(this,'Tracker MOD')\"><span>🎼 Tracker MOD</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_auto_night' data-on='1' data-off='0' onclick=\"toggleMod(this,'Nuit Auto')\"><span>🌙 Nuit Auto</span><span class='st'>ON</span></button>\
                  <button class='pill mod p-gold' data-cvar='gaia_hdr10' data-on='1' data-off='0' onclick=\"toggleMod(this,'HDR10 PQ')\"><span>🌈 HDR10 PQ</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-mint' data-cvar='gaia_zen' data-on='1' data-off='0' onclick=\"toggleMod(this,'Mode Zen')\"><span>🧘 Mode Zen</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_crt' data-on='1' data-off='0' onclick=\"toggleMod(this,'CRT PVM')\"><span>📺 CRT PVM</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-cyan' data-cvar='gaia_mire' data-on='1' data-off='0' onclick=\"toggleMod(this,'Mire 4K')\"><span>📐 Mire 4K</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-gold' data-cvar='gaia_ambilight' data-on='1' data-off='0' onclick=\"toggleMod(this,'Ambilight WLED')\"><span>💡 Ambilight</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-cyan' data-cvar='gaia_links' data-on='1' data-off='0' onclick=\"toggleMod(this,'Synergies')\"><span>🔗 Synergies</span><span class='st'>ON</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_auto_rules' data-on='1' data-off='0' onclick=\"toggleMod(this,'Règles Auto')\"><span>🤖 Règles Auto</span><span class='st'>OFF</span></button>\
                </div>\
                <div class='sec-title'>🌌 Ciel Québec (Temps Réel · Carte Polaire)</div>\
                <div class='glass' id='skycard'>\
                  <div class='tip' id='skysum' style='margin-bottom:8px'>Calcul des éphémérides J2000...</div>\
                  <canvas id='skycanvas' width='260' height='260' style='display:block;margin:0 auto;border-radius:50%;background:radial-gradient(circle,rgba(14,30,60,0.85),rgba(4,9,20,0.95));border:1px solid rgba(56,189,248,0.3)'></canvas>\
                </div>\
                <div class='sec-title'>🧰 GAIA Toolbox (Profils &amp; Transfert)</div>\
                <div class='grid2'>\
                  <button class='pill p-cyan' onclick=\"applyProfile('cinema')\">🎬 Soirée Cinéma</button>\
                  <button class='pill p-gold' onclick=\"applyProfile('retro')\">🕹️ Session Rétro</button>\
                  <button class='pill p-mint' onclick=\"showHealth()\">🩺 État TV</button>\
                  <button class='pill p-purp' onclick=\"applyProfile('night')\">🌙 Nuit Éco</button>\
                  <button class='pill' onclick=\"applyProfile('std')\">♻️ Standard</button>\
                  <button class='pill p-gold' onclick=\"toggleCalib()\">🎯 Mire 4K/HDR</button>\
                  <button class='pill p-cyan' onclick=\"runSpeedtest()\">📶 Test Débit</button>\
                </div>\
                <div class='sec-title'>⏲️ Minuterie Veille (Sleep Timer)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='tip' id='sleepstat' style='margin-bottom:8px'>Désactivée</div>\
                  <div style='display:grid;grid-template-columns:repeat(5,1fr);gap:6px'>\
                    <button class='pill' onclick='setSleep(0)'>Off</button>\
                    <button class='pill p-cyan' onclick='setSleep(15)'>15m</button>\
                    <button class='pill p-cyan' onclick='setSleep(30)'>30m</button>\
                    <button class='pill p-purp' onclick='setSleep(60)'>60m</button>\
                    <button class='pill p-gold' onclick='setSleep(90)'>90m</button>\
                  </div>\
                </div>\
                <div class='sec-title'>🛡️ VPN Natif (Pur Rust WireGuard · Québec ↔ Paris)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='tip' id='vpnstat' style='margin-bottom:8px'>État : Direct (Off)</div>\
                  <div class='grid3' style='margin-bottom:8px'>\
                    <button id='vpn-off' class='pill' onclick=\"switchVpn('off')\">🔓 Direct</button>\
                    <button id='vpn-qc' class='pill p-cyan' onclick=\"switchVpn('qc')\">🇨🇦 Québec</button>\
                    <button id='vpn-fr' class='pill p-purp' onclick=\"switchVpn('fr')\">🇫🇷 Paris</button>\
                  </div>\
                  <details style='font-size:12px;color:#cbd5e1'>\
                    <summary style='cursor:pointer'>⚙️ Configurer WireGuard (.conf QC / FR)</summary>\
                    <select id='vpnreg' class='search' style='margin:6px 0'><option value='qc'>🇨🇦 Canada · Québec</option><option value='fr'>🇫🇷 France · Paris</option></select>\
                    <textarea id='vpnconf' class='search' rows='4' placeholder='[Interface]\nPrivateKey = ...\nAddress = 10.x.x.x/32\n\n[Peer]\nPublicKey = ...\nEndpoint = x.x.x.x:51820' style='font-family:monospace;font-size:11px;margin-bottom:6px'></textarea>\
                    <button class='pill p-mint' onclick='saveVpnConf()'>💾 Enregistrer .conf</button>\
                  </details>\
                </div>\
                <div class='sec-title'>🚀 Boot Direct (Démarrage TV)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <select id='bootsel' class='search' style='margin-bottom:8px'>\
                    <option value='off'>Désactivé (Accueil GAIA-TV)</option>\
                    <option value='HDMI1'>HDMI 1</option>\
                    <option value='HDMI2'>HDMI 2</option>\
                    <option value='HDMI3'>HDMI 3</option>\
                    <option value='org.smarttube.stable'>SmartTube</option>\
                    <option value='com.netflix.ninja'>Netflix</option>\
                    <option value='com.google.android.youtube.tv'>YouTube</option>\
                    <option value='org.jellyfin.androidtv'>Jellyfin</option>\
                    <option value='org.xbmc.kodi'>Kodi</option>\
                    <option value='com.stremio.one'>Stremio</option>\
                  </select>\
                  <button class='pill p-gold' onclick='applyBoot()'>🚀 Appliquer Boot Direct</button>\
                </div>\
                <div class='sec-title'>🧩 Tuiles HomeGrid (Masquer · Renommer · Réordonner)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div id='tilecfg'></div>\
                  <button class='pill' style='margin-top:8px;width:100%' onclick='resetTiles()'>♻️ Réinitialiser les tuiles</button>\
                </div>\
                <div class='sec-title'>👥 Comptes, Calendriers &amp; Courriels (Multi-Comptes)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div id='acclist' style='margin-bottom:8px'></div>\
                  <input id='acclbl' class='search' type='text' placeholder='Libellé (ex: Perso, Travail, Famille)' style='margin-bottom:6px'>\
                  <input id='accmail' class='search' type='text' placeholder='Courriel (ex: nom@exemple.com)' style='margin-bottom:6px'>\
                  <select id='acckind' class='search' style='margin-bottom:6px'>\
                    <option value='google_cal'>Google / Android Calendar</option>\
                    <option value='ics_feed'>Flux iCalendar (.ics URL)</option>\
                    <option value='email'>Compte Courriel (IMAP/Résumé)</option>\
                  </select>\
                  <input id='accurl' class='search' type='text' placeholder='URL .ics ou hôte IMAP (optionnel)' style='margin-bottom:8px'>\
                  <button class='pill p-cyan' onclick='addAcc()'>➕ Connecter le compte</button>\
                </div>\
                <div class='glass' style='margin-top:8px'>\
                  <input id='postit_txt' class='search' type='text' placeholder='📝 Post-It / Courses sur la TV...' style='margin-bottom:8px'>\
                  <div class='grid2'>\
                    <button class='pill p-gold' onclick='savePostit()'>📝 Afficher sur TV</button>\
                    <button class='pill' onclick='clearPostit()'>🗑️ Effacer Post-It</button>\
                  </div>\
                </div>\
                <div class='sec-title'>🛒 Courses &amp; ✅ Corvées Famille</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div style='display:flex;gap:6px;margin-bottom:8px'>\
                    <select id='listkind' class='search' style='margin:0;width:130px' onchange='loadFamList()'><option value='shop'>🛒 Courses</option><option value='chores'>✅ Corvées</option></select>\
                    <input id='listitem' class='search' type='text' placeholder='Ajouter un élément...' style='margin:0;flex:1'>\
                    <button class='pill p-mint' style='padding:6px 12px' onclick='addFamItem()'>➕</button>\
                  </div>\
                  <div id='famlist' class='tip'>Chargement...</div>\
                </div>\
                <div class='sec-title'>🎙️ Commande Vocale / Gemini Rapide</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div style='display:flex;gap:6px'>\
                    <input id='gem_q' class='search' type='text' placeholder='Ex: mets le mode cinéma et ambilight...' style='margin:0;flex:1'>\
                    <button class='pill p-purp' style='padding:6px 12px' onclick='sendGemini()'>🎙️</button>\
                  </div>\
                </div>\
                <div class='sec-title'>🔗 Scènes &amp; Synergies Modules</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='grid2' style='margin-bottom:8px'>\
                    <button class='pill p-cyan' onclick=\"runScene('cinema')\">🎬 Cinéma</button>\
                    <button class='pill p-gold' onclick=\"runScene('gaming')\">🕹️ Gaming</button>\
                    <button class='pill p-mint' onclick=\"runScene('zen')\">🧘 Zen Pur</button>\
                    <button class='pill p-purp' onclick=\"runScene('night')\">🌙 Nuit</button>\
                  </div>\
                  <div id='linklist' class='tip'>Chargement synergies...</div>\
                </div>\
                <div class='sec-title'>🏠 Home Assistant (Salon)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div style='display:flex;gap:6px;margin-bottom:8px'>\
                    <input id='ha_cfg' class='search' type='text' placeholder='http://192.168.2.x:8123|TOKEN_HA' style='margin:0;flex:1'>\
                    <button class='pill p-cyan' style='padding:6px 10px' onclick='saveHa()'>💾</button>\
                  </div>\
                  <div id='halist' class='grid2'></div>\
                </div>\
                <div class='sec-title'>🌦️ Ambiance Météo Live / Test</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='grid3'>\
                    <button class='pill p-cyan' onclick=\"cmd('/convar?set=gaia_weather_fx&val=0','Météo Auto')\">🛰️ Auto</button>\
                    <button class='pill' onclick=\"cmd('/convar?set=gaia_weather_fx&val=2','Brouillard')\">🌫️ Brouillard</button>\
                    <button class='pill p-cyan' onclick=\"cmd('/convar?set=gaia_weather_fx&val=3','Pluie')\">🌧️ Pluie</button>\
                    <button class='pill p-mint' onclick=\"cmd('/convar?set=gaia_weather_fx&val=4','Neige')\">❄️ Neige</button>\
                    <button class='pill p-purp' onclick=\"cmd('/convar?set=gaia_weather_fx&val=5','Orage')\">⛈️ Orage</button>\
                    <button class='pill p-gold' onclick=\"cmd('/convar?set=gaia_weather_fx&val=1','Ciel Clair')\">🌌 Clair</button>\
                  </div>\
                </div>\
                <div class='sec-title'>📍 Ville, météo &amp; agenda</div>\
                <div class='glass' style='margin-top:8px'>\
                  <select id='citysel' class='search' style='margin-bottom:8px'>\
                    <option value='Qu%C3%A9bec|46.8139|-71.2080|America/Toronto'>Québec (Canada)</option>\
                    <option value='Paris|48.8566|2.3522|Europe/Paris'>Paris (France)</option>\
                    <option value='Montr%C3%A9al|45.5019|-73.5674|America/Toronto'>Montréal (Canada)</option>\
                    <option value='Lyon|45.7640|4.8357|Europe/Paris'>Lyon (France)</option>\
                    <option value='Londres|51.5074|-0.1278|Europe/London'>Londres (UK)</option>\
                    <option value='Tokyo|35.6762|139.6503|Asia/Tokyo'>Tokyo (Japon)</option>\
                    <option value='New York|40.7128|-74.0060|America/New_York'>New York (USA)</option>\
                  </select>\
                  <input id='cityemail' class='search' type='text' placeholder='Courriel affiché (agenda)' style='margin-bottom:8px'>\
                  <button class='pill p-mint' onclick='applyCity()'>📍 Appliquer la ville</button>\
                </div>\
                <div class='glass' style='margin-top:8px'>\
                  <input id='wolmac' class='search' type='text' placeholder='MAC PC (ex: AA:BB:CC:DD:EE:FF)' style='margin-bottom:8px'>\
                  <div class='grid2' style='margin-bottom:8px'>\
                    <button class='pill p-gold' onclick='wakePc()'>⚡ Réveiller PC (WOL)</button>\
                    <button class='pill p-cyan' onclick='runDiag()'>🩺 Diag Live</button>\
                  </div>\
                  <div class='tip' style='margin-bottom:8px'><b>Envoyer un WAD / ROM vers la TV :</b> (.wad, .nes, .sfc, .gba, .md, .zip)</div>\
                  <input id='romfile' type='file' style='width:100%;color:#cbd5e1;font-size:12px;margin-bottom:8px'>\
                  <div class='grid2'>\
                    <button class='pill p-mint' onclick='uploadRom()'>📤 Envoyer sur TV</button>\
                    <button class='pill p-cyan' onclick='scanRoms()'>🔍 Scanner USB / TV</button>\
                  </div>\
                  <div id='romlist' class='grid-games' style='margin-top:8px'></div>\
                </div>\
                <div class='sec-row'><div class='sec-title'>🛍️ GAIA Open Store (Apps &amp; Packs Libres)</div><button class='mini-off' style='color:#6ee7b7;border-color:rgba(52,211,153,0.45);background:rgba(12,44,36,0.35)' onclick='loadStore()'>Actualiser</button></div>\
                <div class='glass'>\
                  <div class='tip' id='storestat' style='margin-bottom:8px'>Catalogue Open-Source (GitHub Releases · F-Droid · Freedoom)</div>\
                  <div id='storegrid' class='grid2'></div>\
                </div>\
                <div class='sec-row'><div class='sec-title'>🧩 90 Modules GAIA</div><button class='mini-off' style='color:#7dd3fc;border-color:rgba(56,189,248,0.45);background:rgba(14,116,144,0.22)' onclick='loadMods90()'>Actualiser</button></div>\
                <div class='glass'>\
                  <div class='grid3' style='margin-bottom:8px'>\
                    <button class='pill p-gold' onclick='setFam(0)'>🎮 Gaming</button>\
                    <button class='pill p-mint' onclick='setFam(1)'>🎵 Audio</button>\
                    <button class='pill p-cyan' onclick='setFam(2)'>🎬 Vidéo</button>\
                    <button class='pill p-gold' onclick='setFam(3)'>📅 Quotidien</button>\
                    <button class='pill p-purp' onclick='setFam(4)'>🏠 Domotique</button>\
                    <button class='pill p-cyan' onclick='setFam(5)'>⚙️ Système</button>\
                  </div>\
                  <div id='mod90grid' class='grid2'></div>\
                </div>\
                <div class='sec-title'>🎮 Catalogue 36 Jeux (1-Clic)</div>\
                <div class='glass'>\
                  <input id='gsearch' class='search' type='text' placeholder='🔍 Filtrer un jeu (DOOM, Zelda, Mario...)' oninput='filterGames()'>\
                  <div class='tip'>💡 <b>Compagnon Jeux :</b> DOOM (IDDQD / IDKFA) · RétroArch (Select+Start = Menu) · HDMI 1 (4K 144Hz VRR)</div>\
                </div>\
                <div class='grid-games' id='ggrid'>{}</div>\
                </div><div id='toast'></div>\
                <script>function showHealth(){{fetch('/api/health').then(function(r){{return r.json();}}).then(function(d){{toast('PID '+d.pid+' | '+d.vmrss_kb+' Ko | '+d.theme+(d.ktx_dir?' | KTX OK':' | KTX MANQUANT'));}});}}function savePostit(){{var v=document.getElementById('postit_txt').value;fetch('/api/postit/set?text='+encodeURIComponent(v)).then(function(){{toast('Post-It mis à jour ✓');}});}}function clearPostit(){{document.getElementById('postit_txt').value='';fetch('/api/postit/set?text=').then(function(){{toast('Post-It effacé ✓');}});}}function loadFamList(){{var k=document.getElementById('listkind').value;fetch('/api/list?kind='+k).then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('famlist');if(!el)return;if(!d.items||!d.items.length){{el.innerHTML='Liste vide';return;}}el.innerHTML=d.items.map(function(it){{return '<div onclick=\"toggleFamItem('+it.idx+')\" style=\"cursor:pointer;padding:4px 0;text-decoration:'+(it.done?'line-through':'none')+';opacity:'+(it.done?'0.55':'1')+'\">'+(it.done?'☑️ ':'⬜ ')+it.text+'</div>';}}).join('');}}).catch(function(){{}});}}function addFamItem(){{var k=document.getElementById('listkind').value,v=document.getElementById('listitem').value;if(!v)return;fetch('/api/list/add?kind='+k+'&text='+encodeURIComponent(v)).then(function(){{document.getElementById('listitem').value='';loadFamList();}});}}function toggleFamItem(idx){{var k=document.getElementById('listkind').value;fetch('/api/list/toggle?kind='+k+'&idx='+idx).then(function(){{loadFamList();}});}}function sendGemini(){{var v=document.getElementById('gem_q').value;if(!v)return;fetch('/api/gemini/cmd?q='+encodeURIComponent(v)).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg||'Exécuté ✓');syncState();}});}}function runScene(n){{fetch('/api/scene?name='+n).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg||'Scène activée ✓');syncState();}});}}function loadLinks(){{fetch('/api/links').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('linklist');if(!el)return;el.innerHTML=(d.rules||[]).map(function(r){{return '<div>⚡ Module <b>#'+r.trigger+'</b> → '+r.targets.map(function(t){{return '#'+t;}}).join(', ')+'</div>';}}).join('');}}).catch(function(){{}});}}function toggleCalib(){{fetch('/calib/toggle').then(function(r){{return r.json();}}).then(function(d){{toast('Mire : '+d.label);}});}}function runSpeedtest(){{var t0=performance.now();fetch('/api/speedtest').then(function(r){{return r.arrayBuffer();}}).then(function(b){{var ms=Math.max(1,performance.now()-t0);var mbps=((b.byteLength*8)/(ms*1000)).toFixed(1);toast('Débit LAN TV : '+mbps+' Mbps ✓');}});}}function toast(msg){{var t=document.getElementById('toast');t.textContent=msg;t.style.opacity=1;clearTimeout(window._tt);window._tt=setTimeout(function(){{t.style.opacity=0;}},1600);}}function cmd(u,lbl){{fetch(u).then(function(){{toast(lbl+' ✓');}});}}function setBtnState(el,on){{if(!el)return;el.classList.toggle('on',!!on);var st=el.querySelector('.st');if(st)st.textContent=on?'ON':'OFF';}}function syncState(){{fetch('/api/convars').then(function(r){{return r.json();}}).then(function(d){{setBtnState(document.getElementById('thm-0'),d.gaia_theme===0);setBtnState(document.getElementById('thm-1'),d.gaia_theme===1);setBtnState(document.getElementById('thm-2'),d.gaia_theme===2);var mods=document.querySelectorAll('[data-cvar]');for(var i=0;i<mods.length;i++){{var el=mods[i],k=el.getAttribute('data-cvar'),v=d[k],on=false;if(k==='gaia_eq')on=(v==='Clarté Dialogues');else if(k==='gaia_colorblind')on=(Number(v)>0);else on=!!v;setBtnState(el,on);}}}}).catch(function(){{}});}}function toggleMod(el,lbl){{var next=!el.classList.contains('on'),k=el.getAttribute('data-cvar'),val=el.getAttribute(next?'data-on':'data-off');setBtnState(el,next);fetch('/convar?set='+k+'&val='+val).then(function(){{toast(lbl+(next?' : ON ✓':' : OFF ✓'));syncState();}});}}function setTheme(idx,lbl){{fetch('/convar?set=gaia_theme&val='+idx).then(function(){{toast(lbl+' ✓');syncState();}});}}function disableAllModules(){{var mods=document.querySelectorAll('[data-cvar]');var ps=[];for(var i=0;i<mods.length;i++){{var el=mods[i],k=el.getAttribute('data-cvar'),off=el.getAttribute('data-off');setBtnState(el,false);ps.push(fetch('/convar?set='+k+'&val='+off));}}Promise.all(ps).then(function(){{toast('Tous les modules OFF ✓');syncState();}});}}function applyProfile(p){{var cmds=[];if(p==='cinema'){{cmds=[['/nav/scene/cinema'],['gaia_eq','2'],['gaia_virtual_bass','1'],['gaia_drc','0']];}}else if(p==='retro'){{cmds=[['/nav/scene/retro'],['gaia_target_fps','60'],['gaia_eq','0'],['gaia_drc','0']];}}else if(p==='night'){{cmds=[['/nav/scene/night'],['gaia_drc','1'],['gaia_music','1'],['gaia_target_fps','30']];}}else{{cmds=[['/nav/scene/standard'],['gaia_eq','0'],['gaia_drc','0'],['gaia_virtual_bass','0'],['gaia_music','0']];}}var ps=cmds.map(function(c){{return c.length===1?fetch(c[0]):fetch('/convar?set='+c[0]+'&val='+c[1]);}});Promise.all(ps).then(function(){{toast('Profil '+p+' appliqué ✓');syncState();}});}}function loadSky(){{fetch('/api/solar/sky').then(function(r){{return r.json();}}).then(function(s){{var vis=s.planets.filter(function(p){{return p.visible;}}).map(function(p){{return p.name+' '+Math.round(p.alt)+'°';}});var txt='🌕 Lune '+s.moon_pct+'% · 🛰️ ISS '+Math.round(s.iss_alt_qc)+'° (+'+s.iss_next_min+'m max '+s.iss_next_elev+'°) · ☀️ '+s.sun_elev_qc+'°';if(vis.length)txt+='<br>🔭 Visibles ce soir : <b>'+vis.join(' · ')+'</b>';else txt+='<br>🔭 Planètes majeures sous l\\'horizon actuellement';document.getElementById('skysum').innerHTML=txt;drawSkyPolar(s);}}).catch(function(){{}});}}function drawSkyPolar(s){{var cv=document.getElementById('skycanvas');if(!cv||!cv.getContext)return;var ctx=cv.getContext('2d'),cx=130,cy=130,R=112;ctx.clearRect(0,0,260,260);ctx.strokeStyle='rgba(148,197,255,0.22)';ctx.lineWidth=1;[0.33,0.66,1].forEach(function(k){{ctx.beginPath();ctx.arc(cx,cy,R*k,0,Math.PI*2);ctx.stroke();}});ctx.fillStyle='#94a3b8';ctx.font='10px sans-serif';ctx.fillText('N',cx-4,cy-R-4);ctx.fillText('S',cx-3,cy+R+11);ctx.fillText('E',cx+R+4,cy+4);ctx.fillText('O',cx-R-12,cy+4);s.planets.forEach(function(p){{if(p.alt<=0)return;var r=R*(90-p.alt)/90,th=(p.az-90)*Math.PI/180,px=cx+r*Math.cos(th),py=cy+r*Math.sin(th);ctx.fillStyle='#fde68a';ctx.beginPath();ctx.arc(px,py,4,0,Math.PI*2);ctx.fill();ctx.fillStyle='#e2e8f0';ctx.fillText(p.name,px+6,py+3);}});}}function voiceCmd(){{fetch('/api/voice').then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');}});}}function startSse(){{if(!window.EventSource)return;var es=new EventSource('/api/events');es.onmessage=function(e){{try{{var d=JSON.parse(e.data);var s=document.getElementById('soc_v'),r=document.getElementById('ram_v'),u=document.getElementById('sun_v');if(s)s.textContent=d.temp.toFixed(1)+'°C';if(r)r.textContent=d.ram+' Mo';if(u)u.textContent=d.sun.toFixed(1)+'°';if(d.store&&d.store.id){{var el=document.getElementById('storestat');if(el)el.innerHTML='⏳ <b>'+d.store.id+'</b> : '+d.store.state+' ('+d.store.pct+'%)';}}}}catch(_){{}}}};}}function wakePc(){{var m=document.getElementById('wolmac').value.trim();var u=m?'/api/wol?mac='+encodeURIComponent(m):'/api/wol';fetch(u).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');}});}}function sendKbd(){{var t=document.getElementById('kbdtxt').value.trim();if(!t){{toast('Saisis un texte');return;}}fetch('/api/kbd?text='+encodeURIComponent(t)).then(function(){{toast('Texte envoyé sur TV ✓');}});}}function castUrl(){{var u=document.getElementById('kbdtxt').value.trim();if(!u||u.indexOf('http')!==0){{toast('URL http(s):// requise');return;}}fetch('/api/cast?url='+encodeURIComponent(u)).then(function(){{toast('Cast lancé sur TV ✓');}});}}function runDiag(){{fetch('/api/toolbox/diag').then(function(r){{return r.json();}}).then(function(d){{toast('SoC '+d.temp_c+'°C · RAM '+d.ram_mb+' Mo · '+d.roms+' ROMs ✓');}});}}window._m90=[];window._fam=0;function setFam(f){{window._fam=f;renderMods90();}}function renderMods90(){{var box=document.getElementById('mod90grid');if(!box)return;var list=window._m90.filter(function(m){{return m.fam===window._fam;}});box.innerHTML=list.map(function(m){{var isTog=(m.kind===0);var badge=isTog?(m.active?'ON':'OFF'):'▶';return '<button class=\"pill mod '+(isTog&&m.active?'on':'')+'\" onclick=\"toggleMod90('+m.id+',\\''+m.name.replace(/'/g,'')+'\\')\"><span>'+m.name+'</span><span class=\"st\">'+badge+'</span></button>';}}).join('');}}function loadWolMac(){{fetch('/api/toolbox/diag').then(function(r){{return r.json();}}).then(function(d){{var inp=document.getElementById('wolmac');if(inp&&d.wol_mac&&!inp.value)inp.value=d.wol_mac;}}).catch(function(){{}});}}function loadMods90(){{fetch('/api/modules90').then(function(r){{return r.json();}}).then(function(arr){{window._m90=arr;renderMods90();}}).catch(function(){{}});}}function toggleMod90(id,nm){{fetch('/api/modules90/toggle?id='+id).then(function(){{toast(nm+' ✓');setTimeout(loadMods90,180);}});}}function loadStore(){{fetch('/api/store').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('storegrid');if(!box)return;box.innerHTML=arr.map(function(a){{var badge=a.installed?'<span class=\"st\">Installé ✓</span>':'<span class=\"st\">⬇ DL</span>';return '<button class=\"pill mod '+(a.installed?'on':'p-cyan')+'\" onclick=\"dlStore(\\''+a.id+'\\',\\''+a.name+'\\')\"><span><b>'+a.name+'</b><br><small style=\"color:#94a3b8;font-size:10px\">'+a.cat+'</small></span>'+badge+'</button>';}}).join('');}}).catch(function(){{}});}}function dlStore(id,nm){{toast('Téléchargement '+nm+'...');fetch('/api/store/dl?id='+id).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');pollStore();}});}}function pollStore(){{var n=0;var iv=setInterval(function(){{n++;fetch('/api/store/status').then(function(r){{return r.json();}}).then(function(s){{var el=document.getElementById('storestat');if(el&&s.id)el.innerHTML='⏳ <b>'+s.id+'</b> : '+s.state+' ('+s.pct+'%) — '+s.msg;if(s.state==='done'||s.state==='error'||n>40){{clearInterval(iv);loadStore();scanRoms();}}}}).catch(function(){{clearInterval(iv);}});}},1500);}}function scanRoms(){{fetch('/api/roms').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('romlist');if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucune ROM/WAD détectée</div>';return;}}box.innerHTML=arr.slice(0,12).map(function(x){{return '<button class=\"gbtn\" style=\"border-left:4px solid #38bdf8\" onclick=\"cmd(\\'/api/launch_path?path='+encodeURIComponent(x.path)+'\\',\\''+x.title+'\\')\"><b>'+x.title+'</b><small>'+x.system+' · '+x.size_kb+' Ko</small></button>';}}).join('');toast(arr.length+' ROMs/WADs détectées ✓');}}).catch(function(){{}});}}function uploadRom(){{var inp=document.getElementById('romfile');if(!inp.files||!inp.files[0]){{toast('Choisis un fichier d\\'abord');return;}}var f=inp.files[0];toast('Envoi de '+f.name+'...');fetch('/api/upload?name='+encodeURIComponent(f.name),{{method:'POST',body:f}}).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast(f.name+' envoyé ('+Math.round(d.bytes/1024)+' Ko) ✓');scanRoms();}}else{{toast('Format non supporté');}}}}).catch(function(){{toast('Erreur transfert');}});}}function filterGames(){{var q=document.getElementById('gsearch').value.toLowerCase();var btns=document.querySelectorAll('#ggrid .gbtn');for(var i=0;i<btns.length;i++){{btns[i].style.display=btns[i].innerText.toLowerCase().indexOf(q)>=0?'flex':'none';}}}}function saveHa(){{var v=document.getElementById('ha_cfg').value.trim();if(!v)return;fetch('/api/ha/config',{{method:'POST',body:v}}).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'Home Assistant enregistré ✓':'Format URL|TOKEN requis');loadHa();}});}}function loadHa(){{fetch('/api/ha/entities').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('halist');if(!el)return;if(!d.ok){{el.innerHTML='<div class=\"tip\">'+(d.error||'Configurer URL|TOKEN')+'</div>';return;}}el.innerHTML=(d.entities||[]).map(function(e){{var on=(e.state==='on');return '<button class=\"pill mod '+(on?'on':'')+'\" onclick=\"toggleHa(\\''+e.id+'\\')\"><span>'+e.id.split('.')[1]+'</span><span class=\"st\">'+e.state.toUpperCase()+'</span></button>';}}).join('');}}).catch(function(){{}});}}function toggleHa(id){{fetch('/api/ha/toggle?entity='+encodeURIComponent(id)).then(function(){{toast(id+' basculé ✓');setTimeout(loadHa,300);}});}}syncState();loadSky();scanRoms();loadMods90();loadStore();loadWolMac();loadBootStatus();loadTiles();loadFamList();loadLinks();loadHa();loadVpn();loadSleep();loadAccounts();setInterval(loadVpn,4000);setInterval(loadSleep,5000);startSse();function loadAccounts(){{fetch('/api/accounts').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('acclist');if(!box)return;if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucun compte configuré (utilise le calendrier local TV)</div>';return;}}box.innerHTML=arr.map(function(a){{return '<div style=\"display:flex;justify-content:space-between;align-items:center;padding:6px 0;border-bottom:1px solid rgba(255,255,255,0.08)\"><span><b>'+a.label+'</b> · '+a.email+' <small style=\"color:#94a3b8\">['+a.kind+']</small></span><button class=\"pill\" style=\"padding:3px 8px\" onclick=\"delAcc('+a.id+')\">✕</button></div>';}}).join('');}}).catch(function(){{}});}}function addAcc(){{var l=document.getElementById('acclbl').value;var e=document.getElementById('accmail').value;var k=document.getElementById('acckind').value;var u=document.getElementById('accurl').value;fetch('/api/accounts/add?label='+encodeURIComponent(l)+'&email='+encodeURIComponent(e)+'&kind='+encodeURIComponent(k)+'&url='+encodeURIComponent(u)).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast('Compte connecté ✓');document.getElementById('accmail').value='';document.getElementById('accurl').value='';loadAccounts();}}else toast(d.error||'Erreur');}});}}function delAcc(id){{fetch('/api/accounts/remove?id='+id).then(function(){{toast('Compte supprimé ✓');loadAccounts();}});}}function loadSleep(){{fetch('/api/sleep/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('sleepstat');if(el)el.textContent=d.active?('Veille dans '+Math.floor(d.remaining_secs/60)+'m '+(d.remaining_secs%60)+'s'):'Désactivée';}}).catch(function(){{}});}}function setSleep(m){{fetch('/api/sleep?min='+m).then(function(){{toast(m?('Veille dans '+m+' min ✓'):'Minuterie OFF ✓');loadSleep();}});}}function loadVpn(){{fetch('/api/vpn/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('vpnstat');if(el){{var ip=d.exit_ip?(' · '+d.exit_ip+' ('+d.exit_location+')'):'';var tr=(d.rx_kb||d.tx_kb)?(' · ↓'+d.rx_kb+'K ↑'+d.tx_kb+'K'):'';el.innerHTML='<b>'+d.label+'</b> ['+d.state+']'+ip+tr+(d.error?' — <span style=\"color:#f87171\">'+d.error+'</span>':'');}}['off','qc','fr'].forEach(function(k){{var b=document.getElementById('vpn-'+k);if(b)b.classList.toggle('on',d.region===k);}});}}).catch(function(){{}});}}function switchVpn(reg){{fetch('/api/vpn/switch?region='+reg).then(function(r){{return r.json();}}).then(function(d){{toast('VPN : '+d.label);loadVpn();}});}}function saveVpnConf(){{var reg=document.getElementById('vpnreg').value;var txt=document.getElementById('vpnconf').value;fetch('/api/vpn/config?region='+reg,{{method:'POST',body:txt}}).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast('Config '+reg.toUpperCase()+' enregistrée ✓');loadVpn();}}else toast(d.error||'Config invalide');}});}}function loadBootStatus(){{fetch('/api/boot_status').then(function(r){{return r.json();}}).then(function(d){{var sel=document.getElementById('bootsel');if(sel&&d.boot_target)sel.value=d.boot_target;}}).catch(function(){{}});}}function applyBoot(){{var v=document.getElementById('bootsel').value;fetch('/api/boot?target='+encodeURIComponent(v)).then(function(r){{return r.json();}}).then(function(){{toast('Boot Direct : '+v+' ✓');}});}}function loadTiles(){{fetch('/api/tiles').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('tilecfg');if(!box)return;box.innerHTML=arr.map(function(t){{var mv=t.dock_pos>=0?'<button class=\"pill\" style=\"padding:4px 8px\" onclick=\"moveTile('+t.id+',-1)\">◀</button><button class=\"pill\" style=\"padding:4px 8px\" onclick=\"moveTile('+t.id+',1)\">▶</button>':'';return '<div style=\"display:flex;gap:6px;align-items:center;margin-bottom:6px\"><input id=\"tn_'+t.id+'\" class=\"search\" style=\"margin:0;flex:1;padding:6px 8px\" value=\"'+t.title.replace(/\"/g,'&quot;')+'\"><button class=\"pill p-cyan\" style=\"padding:4px 8px\" onclick=\"renameTile('+t.id+')\">💾</button>'+mv+'<button class=\"pill '+(t.hidden?'':'on')+'\" style=\"padding:4px 8px\" onclick=\"toggleTile('+t.id+','+(!t.hidden?1:0)+')\">'+(t.hidden?'Masqué':'Visible')+'</button></div>';}}).join('');}}).catch(function(){{}});}}function renameTile(id){{var v=document.getElementById('tn_'+id).value;fetch('/api/tiles/set?id='+id+'&title='+encodeURIComponent(v)).then(function(){{toast('Tuile renommée ✓');loadTiles();}});}}function toggleTile(id,hid){{fetch('/api/tiles/hide?id='+id+'&hidden='+hid).then(function(r){{return r.json();}}).then(function(d){{if(!d.ok)toast('Au moins 1 tuile requise');else toast(hid?'Tuile masquée ✓':'Tuile affichée ✓');loadTiles();}});}}function moveTile(id,dir){{fetch('/api/tiles/move?id='+id+'&dir='+dir).then(function(){{toast('Ordre mis à jour ✓');loadTiles();}});}}function resetTiles(){{fetch('/api/tiles/reset').then(function(){{toast('Tuiles réinitialisées ✓');loadTiles();}});}}function applyCity(){{var p=document.getElementById('citysel').value.split('|');var e=document.getElementById('cityemail').value;var u='/city/set?name='+p[0]+'&lat='+p[1]+'&lon='+p[2]+'&tz='+p[3]+(e?'&email='+encodeURIComponent(e):'');fetch(u).then(function(r){{return r.json();}}).then(function(d){{toast('Ville : '+p[0]+' ✓');}});}}</script>\
                </body></html>",
                h, m, temp, free_ram, sun_el, rec_title, rec_sub, tv_ip, game_buttons
            );

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
                }).is_err() {
                ACTIVE_HTTP_WORKERS.fetch_sub(1, Ordering::Release);
            }
        }
    });
}

#[cfg(target_os = "android")]
#[derive(Clone, Copy, Default)]
#[allow(dead_code)]
struct CriticallyDampedSpring2D {
    pos: [f32; 2],
    vel: [f32; 2],
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
impl CriticallyDampedSpring2D {
    fn new(x: f32, z: f32) -> Self {
        Self { pos: [x, z], vel: [0.0, 0.0] }
    }

    #[inline]
    fn update(&mut self, target: [f32; 2], omega: f32, dt: f32) -> ([f32; 2], [f32; 2]) {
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
const VERTEX_SHADER_SRC: &str = r#"#version 300 es
precision highp float;
precision highp int;

layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;

out highp vec2 v_uv;

void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

#[cfg(target_os = "android")]
pub const FRAGMENT_SHADER_SRC: &str = crate::renderer::SUMI_E_CHALKBOARD_FRAG;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("GAIA"),
    );
    // Axe 1 : le hook loggue, catch_unwind evite la mort brutale a la frontiere FFI.
    std::panic::set_hook(Box::new(|info| {
        log::error!("GAIA PANIC FFI: {}", info);
    }));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        android_main_impl(app)
    }));
    if result.is_err() {
        log::error!("GAIA PANIC FFI: panic intercepte a la frontiere — sortie propre");
    }
}

#[cfg(target_os = "android")]
fn android_main_impl(app: AndroidApp) {
    crate::city_config::load_from_disk();
    crate::live_weather::start_live_weather_sync();
    crate::live_calendar::start_live_calendar_sync();

    let (h, m, (mut init_col, mut init_row), tide_level, sun_el) = get_quebec_hm_and_solar();

    let autorun_path = if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/autorun_wad.txt"
    } else {
        "autorun_wad.txt"
    };

    let mut pending_autorun_wad: Option<String> = None;
    if let Ok(target_wad) = std::fs::read_to_string(autorun_path) {
        let _ = std::fs::remove_file(autorun_path);
        let target_wad = target_wad.trim();
        if !target_wad.is_empty() {
            log::info!("GAIA-AUTORUN : Détection WAD demandé au boot -> '{}'", target_wad);
            for (idx, app_entry) in APPS.iter().enumerate() {
                if let GridAction::InternalWad(wpath, _) = app_entry.action {
                    let wname = std::path::Path::new(wpath).file_name().and_then(|f| f.to_str()).unwrap_or("");
                    if target_wad.ends_with(wname) || wpath == target_wad {
                        init_col = idx % GRID_COLS;
                        init_row = idx / GRID_COLS;
                        log::info!("GAIA-AUTORUN : Curseur pré-positionné sur col={}, row={} ({})", init_col, init_row, app_entry.title);
                        break;
                    }
                }
            }
            pending_autorun_wad = Some(target_wad.to_string());
        }
    }

    let boot_target_path = if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/boot_target.txt"
    } else {
        "boot_target.txt"
    };
    let pending_boot_target = if pending_autorun_wad.is_none() {
        std::fs::read_to_string(boot_target_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let mut grid_state = AppGridState::default();
    grid_state.col = init_col;
    grid_state.row = init_row;
    let (sx, sz) = grid_state.current_world_coords();

    // Charge l'état Mode Nuit depuis config.gaia si présent
    let night_mode = std::fs::read_to_string(CONFIG_GAIA_PATH)
        .map(|s| s.contains("night=1"))
        .unwrap_or(false);

    let tv_ip = detect_real_tv_lan_ip();
    let qr_matrix = build_real_qr_matrix_21x21(&format!("HTTP://{}:8080", tv_ip));

    log::info!(
        "GAIA-TV OS v2 : IP={} | {:02}:{:02} QC | Soleil={:.1}° | Night={}",
        tv_ip, h, m, sun_el, night_mode
    );

    let _ = crate::gaia_persist::load_live_from_disk();
    crate::modules_90::load_global_bits_from_disk();
    let _ = crate::gaia_persist::mark_boot_attempt();
    crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 100, "GAIA-TV OS boot");
    spawn_second_screen_server(tv_ip);
    let audio = HotelAudioEngine::start();
    let ambilight_sock = UdpSocket::bind("0.0.0.0:0").ok().inspect(|s| {
        let _ = s.set_broadcast(true);
        let _ = s.set_nonblocking(true);
    });

    let event_loop = match EventLoop::builder()
        .with_android_app(app)
        .build()
    {
        Ok(el) => el,
        Err(e) => {
            log::error!("GAIA-EVENTLOOP-ERR (recreation -> redémarrage propre du processus): {:?}", e);
            std::process::exit(0);
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);

    let now = Instant::now();
    let phases_ctrl = gaia_phases_1_20::GaiaPhasesController::default();
    let quality_mode = phases_ctrl.quality == gaia_phases_1_20::QualityMode::Detaille;
    let mut gaia = GaiaApp {
        state: None,
        window: None,
        grid_state,
        cursor_spring: CriticallyDampedSpring2D::new(sx, sz),
        shockwave: [sx, sz, 0.0],
        sys_telemetry: [read_realtek_soc_temp_celsius(), 0.08, tide_level, 0.0],
        meathook: [sx, sz, 0.0, 0.0],
        net_seal: [0.0, 0.0, 0.0, 0.0],
        impact_flash: 0.0,
        night_mode,
        music_active: false,
        watch_next_title: String::new(),
        hud_top: [0; 48],
        hud_bot: [0; 48],
        hud_mid: [[0; 48]; 6],
        hud_dirty: true,
        qr_matrix,
        ambilight_sock,
        lt_held: false,
        frame_counter: 0,
        fps_frames: 0,
        fps_last_tick: now,
        current_fps: 60,
        audio,
        cam_x: 0.0,
        cam_z: 0.0,
        wad_orbit: 0.0,
        in_wad_mode: false,
        in_doom_fps: false,
        active_wad_path: None,
        pending_autorun_wad,
        pending_boot_target,
        game_hub: GameHubState::default(),
        radial_state: crate::radial_ui::RadialInterfaceState::default(),
        idle_watcher: crate::chalkboard_news::RemoteIdleWatcher::new(120.0),
        chalkboard_state: crate::chalkboard_news::ChalkboardScreensaverState::default(),
        chalk_hud: crate::chalkboard_news::ChalkboardHudOverlay::default(),
        lib_menu: crate::radial_ui::FreeLibraryMenu::default(),
        pending_launch_path: None,
        shell: crate::app_shell::AppShellState::default(),
        automation: crate::usb_scanner::SalonAutomationState::default(),
        world_bridge: crate::world_news_bridge::WorldNewsBridge::default(),
        quality_mode,
        phases_ctrl,
        start_time: now,
        last_frame: now,
        last_move_time: now,
    };
    gaia.refresh_hud_buffers();
    event_loop.run_app(&mut gaia).expect("run_app");
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
struct GaiaApp {
    state: Option<GaiaState>,
    window: Option<Arc<Window>>,
    grid_state: AppGridState,
    cursor_spring: CriticallyDampedSpring2D,
    shockwave: [f32; 3],
    sys_telemetry: [f32; 4],
    meathook: [f32; 4],
    net_seal: [f32; 4],
    impact_flash: f32,
    night_mode: bool,
    music_active: bool,
    watch_next_title: String,
    hud_top: [i32; 48],
    hud_bot: [i32; 48],
    hud_mid: [[i32; 48]; 6],
    hud_dirty: bool,
    qr_matrix: [i32; 21],
    ambilight_sock: Option<UdpSocket>,
    lt_held: bool,
    frame_counter: u32,
    fps_frames: u32,
    fps_last_tick: Instant,
    current_fps: u32,
    audio: HotelAudioEngine,
    cam_x: f32,
    cam_z: f32,
    wad_orbit: f32,
    in_wad_mode: bool,
    in_doom_fps: bool,
    active_wad_path: Option<&'static str>,
    pending_autorun_wad: Option<String>,
    pending_boot_target: Option<String>,
    game_hub: GameHubState,
    radial_state: crate::radial_ui::RadialInterfaceState,
    idle_watcher: crate::chalkboard_news::RemoteIdleWatcher,
    chalkboard_state: crate::chalkboard_news::ChalkboardScreensaverState,
    chalk_hud: crate::chalkboard_news::ChalkboardHudOverlay,
    lib_menu: crate::radial_ui::FreeLibraryMenu,
    pending_launch_path: Option<String>,
    pub shell: crate::app_shell::AppShellState,
    pub automation: crate::usb_scanner::SalonAutomationState,
    pub world_bridge: crate::world_news_bridge::WorldNewsBridge,
    quality_mode: bool,
    phases_ctrl: gaia_phases_1_20::GaiaPhasesController,
    start_time: Instant,
    last_frame: Instant,
    last_move_time: Instant,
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

#[allow(dead_code)]
#[cfg(target_os = "android")]
struct GaiaState {
    gl: Arc<glow::Context>,
    egl: khronos_egl::DynamicInstance<khronos_egl::EGL1_5>,
    egl_display: khronos_egl::Display,
    egl_surface: khronos_egl::Surface,
    egl_context: khronos_egl::Context,
    pub current_swap_interval: i32,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    vertex_count: i32,
    hd_tex: glow::Texture,
    wad_tex: glow::Texture,
    doom_fps: doom_fps::DoomFpsRenderer,
    ui_tex: crate::ui_textures::GaiaUiTextures,
    tex_salon_loc: Option<glow::UniformLocation>,
    tex_zen_loc: Option<glow::UniformLocation>,
    ui_batcher: crate::renderer::ZeroAllocUiBatcher,
    fonts: font_renderer::FontRenderer,
    live_pipe: crate::renderer::LiveHomePipeline,
    wood_uniforms: WoodBorderUniforms,
    view_proj_loc: Option<glow::UniformLocation>,
    time_loc: Option<glow::UniformLocation>,
    res_loc: Option<glow::UniformLocation>,
    selected_loc: Option<glow::UniformLocation>,
    vel_loc: Option<glow::UniformLocation>,
    shock_loc: Option<glow::UniformLocation>,
    telemetry_loc: Option<glow::UniformLocation>,
    meathook_loc: Option<glow::UniformLocation>,
    net_seal_loc: Option<glow::UniformLocation>,
    fx_loc: Option<glow::UniformLocation>,
    cursor_loc: Option<glow::UniformLocation>,
    hud_top_loc: Option<glow::UniformLocation>,
    hud_bot_loc: Option<glow::UniformLocation>,
    hud_mid_locs: [Option<glow::UniformLocation>; 6],
    quality_mode_loc: Option<glow::UniformLocation>,
    screensaver_loc: Option<glow::UniformLocation>,
    focus_uv_loc: Option<glow::UniformLocation>,
    focus_energy_loc: Option<glow::UniformLocation>,
    selected_tile_loc: Option<glow::UniformLocation>,
    selected_note_loc: Option<glow::UniformLocation>,
    detail_open_loc: Option<glow::UniformLocation>,
    folder_open_loc: Option<glow::UniformLocation>,
    sun_elevation_loc: Option<glow::UniformLocation>,
    hour_f_loc: Option<glow::UniformLocation>,
    season_loc: Option<glow::UniformLocation>,
    night_mode_loc: Option<glow::UniformLocation>,
}

#[cfg(target_os = "android")]
mod vsync_choreographer {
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

    #[allow(dead_code)]
    pub fn take_ready() -> bool {
        VSYNC_READY.swap(false, Ordering::AcqRel)
    }
}

#[cfg(target_os = "android")]
impl GaiaState {
    pub fn set_target_fps_hw(&mut self, fps: u32) {
        let desired = if fps <= 30 { 2 } else { 1 };
        if self.current_swap_interval != desired {
            if self.egl.swap_interval(self.egl_display, desired).is_ok() {
                self.current_swap_interval = desired;
                log::info!("GAIA-VSYNC -> eglSwapInterval({}) ({} FPS)", desired, if desired == 2 { 30 } else { 60 });
            }
        }
    }
}

/// Chargement & Compilation avec Cache Binaire PowerVR GLSL ES 3.2 (< 1 ms au démarrage)
#[cfg(target_os = "android")]
unsafe fn build_or_load_cached_program(gl: &glow::Context) -> Option<glow::Program> {
    Some(crate::shader_cache::load_or_compile_cached_program(
        gl,
        "gaia_main_3d",
        VERTEX_SHADER_SRC,
        FRAGMENT_SHADER_SRC,
    ))
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
impl GaiaApp {
    pub fn toggle_quality_mode(&mut self) {
        let _ = self.phases_ctrl.toggle_quality();
        self.quality_mode = self.phases_ctrl.quality == gaia_phases_1_20::QualityMode::Detaille;
        let label = self.phases_ctrl.quality.label();
        log::info!("GAIA-QUALITY -> Mode actif : {}", label);
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    fn launch_selected_game_hub_item(&mut self) {
        let item = self.game_hub.current_item();
        self.game_hub.open = false;
        let _ = self.phases_ctrl.launch_selected_hub_game();
        self.refresh_hud_buffers();
        log::info!("GAIA-HUB -> Lancement : {} (id={}, cat={})", item.title, item.id, item.category);

        if item.is_wad {
            let wp = item.target;
            self.active_wad_path = Some(wp);
            if doom_fps::launch_wad(wp) {
                self.in_doom_fps = true;
                self.audio.set_zone(2);
                log::info!("GAIA-HUB -> Moteur WAD démarré sur '{}'", wp);
            } else {
                log::warn!("GAIA-HUB -> WAD non amorcé : '{}'", wp);
            }
            return;
        }

        if item.target == "gaia_chip8" {
            log::info!("GAIA-HUB -> Ouverture module CHIP-8 ({})", item.title);
            crate::ipc_ram::send_abstract_ipc("APP:gaia_chip8");
            return;
        }

        // Cibles externes RetroArch / Android 32 bits
        let target_str = item.target.to_string();
        let title_str = item.title.to_string();
        log::info!("GAIA-HUB -> Lancement cible '{}' ({})", title_str, target_str);

        crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", target_str));

        std::thread::spawn(move || {
            let parts: Vec<&str> = target_str.split(',').collect();
            for &pkg in parts.iter().take(parts.len().saturating_sub(1)) {
                if pkg.contains('.') {
                    let cmd = format!(
                        "monkey -p {} -c android.intent.category.LEANBACK_LAUNCHER 1 || monkey -p {} 1",
                        pkg, pkg
                    );
                    let _ = std::process::Command::new("sh").arg("-c").arg(&cmd).status();
                    break;
                }
            }
        });
    }

    fn refresh_hud_buffers(&mut self) {
        let (h, m, _, _, _) = get_quebec_hm_and_solar();
        let temp = self.sys_telemetry[0].round() as i32;
        let q_tag = if self.quality_mode { "HQ " } else { "" };
        let frame_ms = if self.current_fps > 0 { 1000.0 / (self.current_fps as f32) } else { 0.0 };

        if self.chalkboard_state.active {
            self.chalk_hud.sync_from_state(&self.chalkboard_state);
            self.hud_top = encode_hud_line(&self.chalk_hud.header_line);
            self.hud_mid[0] = encode_hud_line(&self.chalk_hud.title_line);
            self.hud_mid[1] = encode_hud_line(&self.chalk_hud.facts_line1);
            self.hud_mid[2] = encode_hud_line(&self.chalk_hud.facts_line2);
            self.hud_mid[3] = encode_hud_line(&self.chalk_hud.detail_line1);
            self.hud_mid[4] = encode_hud_line(&self.chalk_hud.detail_line2);
            self.hud_mid[5] = encode_hud_line(&self.chalk_hud.context_line);
            self.hud_bot = encode_hud_line(self.chalk_hud.nav_line());
            self.hud_dirty = true;
            return;
        }

        if self.lib_menu.open {
            let summary = self.lib_menu.hud_summary();
            self.hud_top = encode_hud_line(&summary);
            self.hud_bot = encode_hud_line("[GAUCHE/DROITE] Choisir  [OK] Lancer  [B] Retour");
            self.hud_dirty = true;
            return;
        }

        if self.radial_state.active {
            let slot = self.radial_state.current_slot();
            let left = format!("ANNEAU [{}/8] {}", self.radial_state.selected_slot + 1, slot.label);
            let right = format!("{}C | {:02}:{:02} QC", temp, h, m);
            let pad = 48usize.saturating_sub(left.len() + right.len());
            let top_line = format!("{}{}{}", left, " ".repeat(pad), right);
            self.hud_top = encode_hud_line(&top_line);
            let bot_line = format!("CONNECTED | 4K HDR | {}", slot.subtitle);
            self.hud_bot = encode_hud_line(&bot_line);
            self.hud_dirty = true;
            return;
        }

        if self.game_hub.open {
            let item = self.game_hub.current_item();
            let cat_idx = self.game_hub.selected / 6;
            let item_in_cat = self.game_hub.selected % 6;
            let cat_start = cat_idx * 6;
            let mut list_str = String::with_capacity(48);
            for i in 0..6 {
                let idx = cat_start + i;
                if idx < GAME_HUB_ITEMS.len() {
                    let g = &GAME_HUB_ITEMS[idx];
                    let short_name = match g.id {
                        "doom1" => "DOOM",
                        "doom2" => "DOOM2",
                        "plutonia" => "PLUTO",
                        "tnt" => "TNT",
                        "gta1" => "GTA1",
                        "gta2" => "GTA2",
                        "quake" => "QUAKE",
                        "duke3d" => "DUKE",
                        "heretic" => "HERETIC",
                        "hexen" => "HEXEN",
                        "mslug3" => "MSLUG",
                        "contra_hc" => "CONTRA",
                        "sotn" => "SOTN",
                        "smetroid" => "METROID",
                        "sonic3k" => "SONIC",
                        "crash2" => "CRASH",
                        "mmx4" => "MMX4",
                        "smw" => "SMW",
                        "wipeoutxl" => "WIPEOUT",
                        "rrt4" => "RRT4",
                        "ctr" => "CTR",
                        "segarally" => "RALLY",
                        "outrun" => "OUTRUN",
                        "topgear2" => "TOPGEAR",
                        "chrono" => "CHRONO",
                        "ff7" => "FF7",
                        "som" => "MANA",
                        "valkyrie" => "VALKYRIE",
                        "zelda_alttp" => "ZELDA",
                        "suikoden2" => "SUIKO",
                        "sor2" => "SOR2",
                        "sfa3" => "SFA3",
                        "tekken3" => "TEKKEN",
                        "soulcal" => "SOULCAL",
                        "avp" => "AVP",
                        "chip8" => "CHIP8",
                        _ => g.id,
                    };
                    if i == item_in_cat {
                        list_str.push('[');
                        list_str.push_str(short_name);
                        list_str.push(']');
                    } else {
                        list_str.push_str(short_name);
                    }
                    if i < 5 { list_str.push(' '); }
                }
            }
            let left = format!("JEUX ({:02}/36) {} : {}", self.game_hub.selected + 1, item.category, item.title.to_ascii_uppercase());
            let right = format!("{}{:02}:{:02} {}C {:.1}ms {}FPS", q_tag, h, m, temp, frame_ms, self.current_fps);
            let pad = 48usize.saturating_sub(left.len() + right.len());
            let top_line = format!("{}{}{}", left, " ".repeat(pad), right);
            self.hud_top = encode_hud_line(&top_line);
            self.hud_bot = encode_hud_line(&list_str);
            self.hud_dirty = true;
            return;
        }

        let idx = self.grid_state.current_app_idx();
        let entry = &APPS[idx];

        let left = format!("{} - {}", entry.title.to_ascii_uppercase(), entry.category);
        let right = format!("{}{:02}:{:02} {}C {:.1}ms {}FPS", q_tag, h, m, temp, frame_ms, self.current_fps);
        let pad = 48usize.saturating_sub(left.len() + right.len());
        let top_line = format!("{}{}{}", left, " ".repeat(pad), right);
        self.hud_top = encode_hud_line(&top_line);

        let bot_line = if self.net_seal[2] > 0.5 {
            "[H] OUVRIR  [D] FERMER  [B] CONFIG  [G] INFOS".to_string()
        } else if !self.watch_next_title.is_empty() {
            format!("REPRENDRE: {}", self.watch_next_title.to_ascii_uppercase())
        } else if self.music_active {
            "AUDIO [OK]  [VERT] SMARTTUBE  [BLEU] DOOM".to_string()
        } else {
            "[OK] LANCER   [VERT] SMARTTUBE   [BLEU] DOOM".to_string()
        };
        self.hud_bot = encode_hud_line(&bot_line);
        self.hud_dirty = true;
    }

    fn init_gl(&mut self, window: &Arc<Window>) -> Option<GaiaState> {
        let handle = window.window_handle().ok()?;
        let native_ptr = match handle.as_raw() {
            RawWindowHandle::AndroidNdk(h) => h.a_native_window.as_ptr(),
            _ => return None,
        };

        let egl = unsafe { khronos_egl::DynamicInstance::<khronos_egl::EGL1_5>::load_required().ok()? };
        let egl_display = unsafe { egl.get_display(khronos_egl::DEFAULT_DISPLAY) }?;
        egl.initialize(egl_display).ok()?;
        egl.bind_api(EGL_OPENGL_ES_API).ok()?;

        let cfg_attrs: [i32; 13] = [
            EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
            EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
            EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
            EGL_DEPTH_SIZE, 24, EGL_NONE,
        ];
        let config = egl.choose_first_config(egl_display, &cfg_attrs).ok()??;
        let ctx_attrs: [i32; 5] = [EGL_CONTEXT_MAJOR_VERSION, 3, EGL_CONTEXT_MINOR_VERSION, 2, EGL_NONE];
        let context = egl.create_context(egl_display, config, None, &ctx_attrs).ok()?;
        unsafe {
            ndk_sys::ANativeWindow_setBuffersGeometry(native_ptr as *mut _, 1920, 1080, 0);
        }
        let surface = unsafe { egl.create_window_surface(egl_display, config, native_ptr, Some(&[EGL_NONE])) }.ok()?;
        let surf_w = egl.query_surface(egl_display, surface, khronos_egl::WIDTH).unwrap_or(0);
        let surf_h = egl.query_surface(egl_display, surface, khronos_egl::HEIGHT).unwrap_or(0);
        log::info!("GAIA-SURFACE : Surface EGL active = {}x{}", surf_w, surf_h);
        egl.make_current(egl_display, Some(surface), Some(surface), Some(context)).ok()?;
        let _ = egl.swap_interval(egl_display, 1);

        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function(|s| {
                egl.get_proc_address(s).map(|f| f as *const _).unwrap_or(std::ptr::null())
            })
        });

        // Rendu Full HD 1080p natif cristallin (1920x1080) sur la dalle TCL
        let render_w = 1920;
        let render_h = 1080;
        unsafe {
            gl.viewport(0, 0, render_w, render_h);
            gl.clear_color(0.008, 0.011, 0.018, 1.0);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.disable(glow::CULL_FACE);

            let hd_tex = build_or_load_hd_texture_array(&gl);
            let wad_mgr = DoomWadTextureManager::new(&gl);
            let wad_tex = wad_mgr.gl_tex_array;
            let ui_tex = crate::ui_textures::GaiaUiTextures::new(&gl);
            let ui_batcher = crate::renderer::ZeroAllocUiBatcher::new(&gl);
            let fonts = font_renderer::FontRenderer::new(&gl);
            let program = build_or_load_cached_program(&gl)?;
            crate::shader_cache::set_ram_only_lock(true);

            gl.use_program(Some(program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(ui_tex.tex_salon));
            if let Some(loc) = gl.get_uniform_location(program, "u_tex_salon") { gl.uniform_1_i32(Some(&loc), 0); }

            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(ui_tex.tex_zen));
            if let Some(loc) = gl.get_uniform_location(program, "u_tex_zen")   { gl.uniform_1_i32(Some(&loc), 1); }

            #[rustfmt::skip]
            let quad_verts: [f32; 24] = [
                -1.0, -1.0,  0.0, 0.0,
                 1.0, -1.0,  1.0, 0.0,
                 1.0,  1.0,  1.0, 1.0,
                -1.0, -1.0,  0.0, 0.0,
                 1.0,  1.0,  1.0, 1.0,
                -1.0,  1.0,  0.0, 1.0,
            ];

            let vertex_count = 6;
            let vbo = gl.create_buffer().ok()?;
            let vao = gl.create_vertex_array().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&quad_verts), glow::STATIC_DRAW);

            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);

            let live_pipe = crate::renderer::LiveHomePipeline::new(&gl);
            self.hud_dirty = true;
            Some(GaiaState {
                gl: gl.clone(),
                egl, egl_display, egl_surface: surface, egl_context: context,
                current_swap_interval: 1,
                program, vao, vbo, vertex_count, hd_tex, wad_tex, doom_fps: doom_fps::DoomFpsRenderer::new(&gl),
                ui_tex,
                tex_salon_loc: gl.get_uniform_location(program, "u_tex_salon"),
                tex_zen_loc:   gl.get_uniform_location(program, "u_tex_zen"),
                ui_batcher,
                fonts,
                live_pipe,
                view_proj_loc: gl.get_uniform_location(program, "u_view_proj"),
                time_loc:      gl.get_uniform_location(program, "u_time"),
                res_loc:       gl.get_uniform_location(program, "u_resolution"),
                selected_loc:  gl.get_uniform_location(program, "u_selected_coords"),
                vel_loc:       gl.get_uniform_location(program, "u_cursor_vel"),
                shock_loc:     gl.get_uniform_location(program, "u_shockwave"),
                telemetry_loc: gl.get_uniform_location(program, "u_sys_telemetry"),
                meathook_loc:  gl.get_uniform_location(program, "u_meathook"),
                net_seal_loc:  gl.get_uniform_location(program, "u_net_seal"),
                fx_loc:        gl.get_uniform_location(program, "u_fx_state"),
                cursor_loc:    gl.get_uniform_location(program, "u_grid_cursor"),
                hud_top_loc:   gl.get_uniform_location(program, "u_hud_top"),
                hud_bot_loc:   gl.get_uniform_location(program, "u_hud_bot"),
                hud_mid_locs: [
                    gl.get_uniform_location(program, "u_hud_mid0"),
                    gl.get_uniform_location(program, "u_hud_mid1"),
                    gl.get_uniform_location(program, "u_hud_mid2"),
                    gl.get_uniform_location(program, "u_hud_mid3"),
                    gl.get_uniform_location(program, "u_hud_mid4"),
                    gl.get_uniform_location(program, "u_hud_mid5"),
                ],
                quality_mode_loc: gl.get_uniform_location(program, "u_quality_mode"),
                wood_uniforms: WoodBorderUniforms::new(&gl, program),
                screensaver_loc: gl.get_uniform_location(program, "u_screensaver"),
                focus_uv_loc: gl.get_uniform_location(program, "u_focus_uv"),
                focus_energy_loc: gl.get_uniform_location(program, "u_focus_energy"),
                selected_tile_loc: gl.get_uniform_location(program, "u_selected_tile"),
                selected_note_loc: gl.get_uniform_location(program, "u_selected_note"),
                detail_open_loc:   gl.get_uniform_location(program, "u_detail_open"),
                folder_open_loc:   gl.get_uniform_location(program, "u_folder_open"),
                sun_elevation_loc: gl.get_uniform_location(program, "u_sun_elevation"),
                hour_f_loc:        gl.get_uniform_location(program, "u_hour_f"),
                season_loc:        gl.get_uniform_location(program, "u_season"),
                night_mode_loc:    gl.get_uniform_location(program, "u_night_mode"),
            })
        }
    }

    fn upload_mesh(&mut self, verts: &[f32], wad_mode: bool) {
        if let Some(s) = &mut self.state {
            unsafe {
                s.gl.bind_buffer(glow::ARRAY_BUFFER, Some(s.vbo));
                s.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(verts), glow::STATIC_DRAW);
                s.vertex_count = (verts.len() / 4) as i32;
            }
            self.in_wad_mode = wad_mode;
        }
    }

    fn trigger_oil_ripple(&mut self, rms_milli: u32) {
        let (tx, tz) = self.grid_state.current_world_coords();
        let now = self.start_time.elapsed().as_secs_f32();
        self.shockwave = [tx, tz, now];
        REAL_AUDIO_RMS_MILLI.store(rms_milli, Ordering::Relaxed);
        self.last_move_time = Instant::now();
    }

    fn toggle_night_mode(&mut self) {
        self.phases_ctrl.toggle_night_mode();
        self.night_mode = self.phases_ctrl.night_mode;
        let _ = std::fs::write(CONFIG_GAIA_PATH, format!("night={}\n", if self.night_mode { 1 } else { 0 }));
        send_ambilight_udp(&self.ambilight_sock, self.grid_state.row, self.night_mode);
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    fn jump_to_cell(&mut self, col: usize, row: usize) {
        let (prev_x, prev_z) = self.grid_state.current_world_coords();
        self.grid_state.col = col.min(GRID_COLS - 1);
        self.grid_state.row = row.min(GRID_ROWS - 1);
        self.grid_state.stick_pan_x = ((self.grid_state.col as f32 - 2.0) * 0.09).clamp(-0.24, 0.24);
        self.grid_state.stick_pan_z = ((self.grid_state.row as f32 - 1.5) * 0.07).clamp(-0.14, 0.14);
        self.meathook = [prev_x, prev_z, 1.0, 0.0];
        self.trigger_oil_ripple(980);
        send_ambilight_udp(&self.ambilight_sock, self.grid_state.row, self.night_mode);
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    fn execute_radial_seal_action(&mut self) {
        let dir = self.net_seal[3] as i32;
        self.net_seal[2] = 0.0;
        self.net_seal[3] = 0.0;
        let idx = self.grid_state.current_app_idx();
        let entry = &APPS[idx];
        match dir {
            2 => if let GridAction::AndroidApp(pkgs) = entry.action {
                crate::ipc_ram::send_abstract_ipc(&format!("KILL:{}", pkgs));
            },
            3 => {
                #[cfg(not(feature = "ram-only"))]
                let _ = std::fs::write(CONFIG_GAIA_PATH, format!("fav={}\nnight={}\n", idx, if self.night_mode { 1 } else { 0 }));
                self.trigger_oil_ripple(1250);
            }
            4 => if let GridAction::AndroidApp(pkgs) = entry.action {
                crate::ipc_ram::send_abstract_ipc(&format!("INFO:{}", pkgs));
            },
            _ => self.activate_selected_cube(),
        }
        self.refresh_hud_buffers();
    }

    pub fn input_reset_all(&mut self) {
        self.grid_state.stick_pan_x = 0.0;
        self.grid_state.stick_pan_z = 0.0;
        self.lt_held = false;
        self.radial_state.close_and_reset_inputs();
    }

    pub fn open_free_library(&mut self) {
        self.input_reset_all();
        self.chalkboard_state.close_and_reset();
        self.game_hub.open = false;
        self.lib_menu.open_and_rescan();
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    pub fn close_free_library(&mut self) {
        self.lib_menu.close();
        self.input_reset_all();
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    pub fn process_pending_launch(&mut self) {
        if let Some(path) = self.pending_launch_path.take() {
            log::info!("GAIA-LIB -> Lancement differe hors boucle critique : {}", path);
            if path.to_ascii_lowercase().ends_with(".wad") {
                let leaked_path: &'static str = Box::leak(path.into_boxed_str());
                self.active_wad_path = Some(leaked_path);
                if doom_fps::launch_wad(leaked_path) {
                    self.in_doom_fps = true;
                    self.audio.set_zone(2);
                }
            } else {
                let _ = std::fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("RETRO:{}\n", path));
            }
            self.audio.trigger_door_open();
            self.refresh_hud_buffers();
        }
    }

    fn launch_selected_lib_item(&mut self) {
        if let Some(item) = self.lib_menu.current_item() {
            let path = item.full_path.clone();
            log::info!("GAIA-LIB -> Planification lancement : {}", path);
            self.pending_launch_path = Some(path);
            self.close_free_library();
        }
    }

    fn handle_launch_target(&mut self, target: crate::spatial_os::LaunchTarget) {
        // S2.1 : persister la derniere cible dans un fichier SEPARE (format 32 octets intact).
        let last = match &target {
            crate::spatial_os::LaunchTarget::AndroidApp(p) => Some(("app", p.to_string())),
            crate::spatial_os::LaunchTarget::DoomWad(w, m) => Some(("wad", format!("{}:{}", w, m))),
            crate::spatial_os::LaunchTarget::RetroGame(id, sys, core, _) => Some(("game", format!("{}:{}:{}", id, sys, core))),
            crate::spatial_os::LaunchTarget::TvSource(s) => Some(("hdmi", s.to_string())),
            crate::spatial_os::LaunchTarget::SystemAction(s) => Some(("sys", s.to_string())),
            crate::spatial_os::LaunchTarget::None => None,
        };
        if let Some((k, v)) = last {
            let _ = crate::gaia_persist::save_last_target(k, &v);
            log::info!("GAIA-RESUME: dernière cible persistée ({} -> {})", k, v);
        }
        match target {
            crate::spatial_os::LaunchTarget::None => {}
            crate::spatial_os::LaunchTarget::AndroidApp(pkg) => {
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                log::info!("GAIA-LAUNCH-APP -> {}", pkg);
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::DoomWad(wad, map) => {
                let fname = std::path::Path::new(wad).file_name().and_then(|f| f.to_str()).unwrap_or(wad);
                let p_sdcard = format!("/sdcard/Android/data/org.gaiatv.gaia/files/wads/{}", fname);
                let p_internal = format!("/data/data/org.gaiatv.gaia/files/wads/{}", fname);
                let full_wad = if std::path::Path::new(wad).exists() {
                    wad.to_string()
                } else if std::path::Path::new(&p_sdcard).exists() {
                    p_sdcard
                } else {
                    p_internal
                };
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                log::info!("GAIA-LAUNCH-WAD -> {}:{} (resolu: '{}')", fname, map, full_wad);
                let leaked_path: &'static str = Box::leak(full_wad.into_boxed_str());
                self.active_wad_path = Some(leaked_path);
                if doom_fps::launch_wad(leaked_path) {
                    self.in_doom_fps = true;
                    self.audio.set_zone(2);
                }
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::RetroGame(id, system, core, rom_tag) => {
                let cmd = format!("GAME:{}:{}:{}:{}", id, system, core, rom_tag);
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                log::info!("GAIA-LAUNCH-GAME -> {}", cmd);
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::TvSource(_src) => {
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::SystemAction(act) => {
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                if act == "gaia_globe" || act == "start_globe" {
                    self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                    self.shell.detail_view.open = true;
                    self.shell.selected_note = 6;
                    self.shell.solar.active = true;
                    self.shell.solar.auto_rotate = true;
                } else if act == "gaia_second_screen" {
                    self.shell.toggle_qr_modal();
                } else if act == "gaia_solar_tour" {
                    self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    self.shell.trigger_solar_tour();
                } else if act == "sleep_cycle" {
                    crate::sleep_timer::cycle_preset();
                } else if act == "vpn_cycle" {
                    let cur = crate::vpn_tunnel::get_status().region;
                    let next = match cur {
                        crate::vpn_tunnel::VpnRegion::Off => crate::vpn_tunnel::VpnRegion::Qc,
                        crate::vpn_tunnel::VpnRegion::Qc => crate::vpn_tunnel::VpnRegion::Fr,
                        crate::vpn_tunnel::VpnRegion::Fr => crate::vpn_tunnel::VpnRegion::Off,
                    };
                    let _ = crate::vpn_tunnel::request_switch(next);
                } else if act == "gaia_telemetry" {
                    self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                    self.shell.selected_note = 0;
                    self.shell.detail_view.open = false;
                    self.shell.solar.active = false;
                } else if let Some(sid) = act.strip_prefix("store_dl:") {
                    let spec = match sid {
                        "smarttube" => Some(("smarttube", "https://github.com/yuliskov/SmartTube/releases/latest/download/SmartTube_stable.apk", "SmartTube.apk", "0")),
                        "kodi"      => Some(("kodi",      "https://mirrors.kodi.tv/releases/android/arm/kodi-21.1-Omega-armeabi-v7a.apk", "Kodi-ARMv7.apk", "0")),
                        "vlc"       => Some(("vlc",       "https://get.videolan.org/vlc-android/3.5.4/VLC-Android-3.5.4-armeabi-v7a.apk", "VLC-ARMv7.apk", "0")),
                        "moonlight" => Some(("moonlight", "https://github.com/moonlight-stream/moonlight-android/releases/latest/download/app-nonRoot-release.apk", "Moonlight.apk", "0")),
                        "retroarch" => Some(("retroarch", "https://buildbot.libretro.com/stable/1.19.1/android/RetroArch_ra32.apk", "RetroArch_ra32.apk", "0")),
                        "fdroid"    => Some(("fdroid",    "https://f-droid.org/F-Droid.apk", "F-Droid.apk", "0")),
                        "freedoom"  => Some(("freedoom",  "https://github.com/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip", "freedoom.zip", "1")),
                        _ => None,
                    };
                    if let Some((id, url, fname, is_wad)) = spec {
                        crate::ipc_ram::send_abstract_ipc(&format!("STORE_DL:{}|{}|{}|{}", id, url, fname, is_wad));
                    }
                }
                self.audio.trigger_door_open();
            }
        }
    }

    pub fn execute_radial_action(&mut self) {
        let act = self.radial_state.confirm_selected();
        crate::radial_ui::dispatch_radial_action_with_gaia(act, &mut self.radial_state, &mut self.phases_ctrl, |wp| {
            self.active_wad_path = Some(wp);
            if doom_fps::launch_wad(wp) {
                self.in_doom_fps = true;
                self.audio.set_zone(2);
            }
        });
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    pub fn launch_current_hub_game(&mut self) {
        self.launch_selected_game_hub_item();
    }

    pub fn activate_selected_cube(&mut self) {
        self.idle_watcher.notify_remote_input();
        let target = self.shell.on_confirm();
        self.handle_launch_target(target);
        self.refresh_hud_buffers();
    }

    /// S2.1b : reprise en un clic de la derniere cible persitee.
    pub fn resume_last_target(&mut self) {
        let Some((kind, value)) = crate::gaia_persist::load_last_target() else {
            log::warn!("GAIA-RESUME: aucune cible persitee");
            return;
        };
        log::info!("GAIA-RESUME: reprise {} -> {}", kind, value);
        match kind.as_str() {
            "wad" => {
                let leaked: &'static str = Box::leak(value.into_boxed_str());
                self.active_wad_path = Some(leaked);
                if doom_fps::launch_wad(leaked) {
                    self.in_doom_fps = true;
                    self.audio.set_zone(2);
                }
            }
            "app" => {
                let leaked: &'static str = Box::leak(value.into_boxed_str());
                self.handle_launch_target(crate::spatial_os::LaunchTarget::AndroidApp(leaked));
            }
            "hdmi" => {
                let leaked: &'static str = Box::leak(value.into_boxed_str());
                self.handle_launch_target(crate::spatial_os::LaunchTarget::TvSource(leaked));
            }
            _ => log::warn!("GAIA-RESUME: type inconnu '{}'", kind),
        }
        self.audio.trigger_chime();
    }

    pub fn on_key_event(&mut self, key_code: i32, pressed: bool) {
        if key_code == 82 && pressed && self.shell.view_mode == crate::app_shell::ViewMode::HomeGrid && !self.shell.folders.is_open() && !self.shell.solar.active {
            self.shell.toggle_context_menu();
            return;
        }
        // Axe 5 : log universel en DEBUG seulement (release = pas de bruit logcat ni de surcout I/O).
        // La latence a ete mesuree avec ce log actif (pire cas) : 45 ms en moyenne.
        if cfg!(debug_assertions) {
            log::info!("GAIA-RUST-KEY: key_code={} pressed={}", key_code, pressed);
        }
        if !pressed {
            if key_code == 104 {
                self.lt_held = false;
            }
            return;
        }
        self.idle_watcher.notify_remote_input();
        self.shell.notify_activity();

        // 1. DOOM FPS (Priorité absolue si actif)
        if self.in_doom_fps {
            match key_code {
                4 | 111 | 97 | 189 => {
                    doom_fps::release_all_keys();
                    self.in_doom_fps = false;
                    self.audio.trigger_chime();
                }
                21 => doom_fps::pulse_move(-1, 0),
                22 => doom_fps::pulse_move(1, 0),
                19 => doom_fps::pulse_move(0, -1),
                20 => doom_fps::pulse_move(0, 1),
                23 | 66 | 96 => doom_fps::pulse_use(),
                100 | 105 => doom_fps::pulse_fire(),
                _ => {}
            }
            return;
        }

        // 1b. Boutons dédiés télécommande TCL / Google TV : Netflix, YouTube, Prime Video
        if key_code >= 130 {
            log::info!("GAIA-RUST-KEY: key_code={}", key_code);
        }
        match key_code {
            191 | 289 | 297 => {
                self.handle_launch_target(crate::spatial_os::LaunchTarget::AndroidApp("com.netflix.ninja,netflix"));
                return;
            }
            190 | 290 | 298 => {
                self.handle_launch_target(crate::spatial_os::LaunchTarget::AndroidApp("com.google.android.youtube.tv,org.smarttube.stable,com.teamsmart.videomanager.tv,youtube"));
                return;
            }
            192 | 291 | 292 | 299 | 4099 => {
                self.handle_launch_target(crate::spatial_os::LaunchTarget::AndroidApp("com.amazon.amazonvideo.livingroom,com.amazon.avod,prime"));
                return;
            }
            _ => {}
        }

        if self.shell.qr_modal_open {
            if matches!(key_code, 4 | 111 | 97 | 189 | 23 | 66 | 96) {
                self.shell.qr_modal_open = false;
                self.audio.trigger_chime();
            }
            return;
        }

        if self.shell.modules90.open {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.shell.modules90.open = false;
                    self.audio.trigger_chime();
                }
                21 => self.shell.modules90.move_grid(-1, 0),
                22 => self.shell.modules90.move_grid(1, 0),
                19 => self.shell.modules90.move_grid(0, -1),
                20 => self.shell.modules90.move_grid(0, 1),
                102 => self.shell.modules90.next_family(-1),
                103 => self.shell.modules90.next_family(1),
                23 | 66 | 96 => {
                    let fam = self.shell.modules90.selected_family;
                    let idx = self.shell.modules90.selected_idx.min(14);
                    let spec = crate::modules_90::family_modules(fam)[idx];
                    let (title, msg, linked) = crate::automation_links::execute_with_links(&mut self.shell.modules90, spec.id);
                    let col = crate::modules_90::ModuleFamily::ALL[fam % 6].accent_rgb();
                    self.shell.future.notifications.push(title, msg, col, 3.0);
                    if linked > 0 {
                        crate::notif_toast::push(&format!("{} (+{} liés)", title, linked), crate::notif_toast::NotifKind::Info);
                    }
                    self.audio.trigger_door_open();
                }
                _ => {}
            }
            return;
        }

        // 2. Dossiers / Tiroirs Bento ouverts (Vidéos, Jeux, HDMI, Calendrier, Météo, GAIA)
        if self.shell.folders.is_open() {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.shell.folders.close();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                21 => { self.shell.folders.move_grid(-1, 0); self.audio.trigger_footstep(); }
                22 => { self.shell.folders.move_grid(1, 0); self.audio.trigger_footstep(); }
                19 => { self.shell.folders.move_grid(0, -1); self.audio.trigger_footstep(); }
                20 => { self.shell.folders.move_grid(0, 1); self.audio.trigger_footstep(); }
                23 | 66 | 96 | 188 => {
                    self.activate_selected_cube();
                }
                _ => {}
            }
            return;
        }

        // 3. Globe Solaire 3D & Système Solaire
        if self.shell.solar.active || (self.shell.view_mode == crate::app_shell::ViewMode::ChalkboardScreensaver && self.shell.detail_view.open && self.shell.selected_note == 6) {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.shell.solar.active = false;
                    self.shell.detail_view.open = false;
                    self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                21 => { self.shell.solar.apply_stick_or_dpad(-0.5, 0.0, 0.0, 0.05); self.refresh_hud_buffers(); }
                22 => { self.shell.solar.apply_stick_or_dpad(0.5, 0.0, 0.0, 0.05); self.refresh_hud_buffers(); }
                19 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.5, 0.0, 0.05); self.refresh_hud_buffers(); }
                20 => { self.shell.solar.apply_stick_or_dpad(0.0, -0.5, 0.0, 0.05); self.refresh_hud_buffers(); }
                23 | 66 | 96 => {
                    self.shell.solar.auto_rotate = !self.shell.solar.auto_rotate;
                    self.refresh_hud_buffers();
                }
                82 | 85 | 183 | 184 | 185 | 99 | 100 => {
                    self.world_bridge.toggle_flat_map();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                102 | 92 => { self.shell.solar.cycle_country(-1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                103 | 93 => { self.shell.solar.cycle_country(1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                104 | 69 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.0, -0.6, 0.05); self.refresh_hud_buffers(); }
                105 | 70 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.0, 0.6, 0.05); self.refresh_hud_buffers(); }
                _ => {}
            }
            return;
        }

        // 4. Sumi-e Chalkboard News / Méditation Zen
        if self.chalkboard_state.active {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.chalkboard_state.handle_back();
                    if !self.chalkboard_state.active
                        && self.shell.view_mode == crate::app_shell::ViewMode::ChalkboardScreensaver
                    {
                        self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    }
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                21 => { self.chalkboard_state.jump_continent(-1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                22 => { self.chalkboard_state.jump_continent(1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                19 => { self.chalkboard_state.move_item(-1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                20 => { self.chalkboard_state.move_item(1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                23 | 66 | 96 => {
                    self.chalkboard_state.toggle_detail();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                _ => {}
            }
            return;
        }

        // 5. Menu Bibliothèque Libre-service (ROMs / WADs)
        if self.lib_menu.open {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.lib_menu.close();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                21 | 19 => { self.lib_menu.step(-1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                22 | 20 => { self.lib_menu.step(1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                23 | 66 | 96 => { self.launch_selected_lib_item(); }
                _ => {}
            }
            return;
        }

        // 6. Interface Radiale (Orbital Ring)
        if self.radial_state.active {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.radial_state.close_and_reset_inputs();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                21 | 19 => { self.radial_state.step_selection(-1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                22 | 20 => { self.radial_state.step_selection(1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                23 | 66 | 96 => { self.execute_radial_action(); }
                _ => {}
            }
            return;
        }

        // 7. Hub Rétrogaming (36 Jeux)
        if self.game_hub.open {
            match key_code {
                4 | 111 | 97 | 189 => {
                    self.game_hub.open = false;
                    self.phases_ctrl.close_game_hub_to_grid();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                21 => { self.game_hub.move_category(-1); self.phases_ctrl.hub_index = self.game_hub.selected; self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                22 => { self.game_hub.move_category(1); self.phases_ctrl.hub_index = self.game_hub.selected; self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                19 => { self.game_hub.move_item(-1); self.phases_ctrl.hub_index = self.game_hub.selected; self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                20 => { self.game_hub.move_item(1); self.phases_ctrl.hub_index = self.game_hub.selected; self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                23 | 66 | 96 => { self.launch_current_hub_game(); }
                185 | 100 => {
                    self.phases_ctrl.ext.cycle_filter(true);
                    self.phases_ctrl.move_hub_selection(0);
                    self.game_hub.selected = self.phases_ctrl.hub_index;
                    self.audio.trigger_footstep();
                    self.refresh_hud_buffers();
                }
                _ => {}
            }
            return;
        }

        // 8. Écran de veille Tableau Zen (ChalkboardScreensaver)
        if self.shell.view_mode == crate::app_shell::ViewMode::ChalkboardScreensaver {
            match key_code {
                4 | 111 | 97 | 189 => {
                    if self.shell.detail_view.open {
                        self.shell.detail_view.open = false;
                        self.shell.solar.active = false;
                    } else {
                        self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    }
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                23 | 66 | 96 => {
                    let _ = self.shell.on_confirm();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                19 => {
                    self.shell.nav_up();
                    self.audio.trigger_footstep();
                }
                20 => {
                    self.shell.nav_down();
                    self.audio.trigger_footstep();
                }
                21 => { self.shell.solar.cycle_country(-1); self.audio.trigger_footstep(); }
                22 => { self.shell.solar.cycle_country(1); self.audio.trigger_footstep(); }
                92 | 93 => {
                    self.shell.washi_screensaver = !self.shell.washi_screensaver;
                    self.shell.detail_view.open = false;
                    self.audio.trigger_chime();
                }
                _ => {}
            }
            return;
        }

        // 9. Bento Home Grid par défaut (8 Tuiles d'accueil + Touches directes télécommande TCL)
        match key_code {
            21 => { self.shell.nav_left(); self.audio.trigger_footstep(); }
            22 => { self.shell.nav_right(); self.audio.trigger_footstep(); }
            19 => { self.shell.nav_up(); self.audio.trigger_footstep(); }
            20 => { self.shell.nav_down(); self.audio.trigger_footstep(); }
            23 | 66 | 96 | 188 => { self.activate_selected_cube(); }
            4 | 111 | 97 | 189 => { self.shell.on_back(); self.audio.trigger_chime(); }

            // Touches de couleurs télécommande TCL
            183 => { self.shell.selected_tile = 0; self.activate_selected_cube(); } // Rouge -> Vidéos
            184 => { self.shell.selected_tile = 1; self.activate_selected_cube(); } // Vert -> Jeux
            185 => { self.shell.selected_tile = 5; self.activate_selected_cube(); } // Jaune -> GAIA Modules
            186 => { self.shell.selected_tile = 3; self.activate_selected_cube(); } // Bleu -> Calendrier
            165 | 170 => { self.shell.selected_tile = 2; self.activate_selected_cube(); } // Touche Source/TV -> HDMI
            _ => {}
        }
    }

    fn render(&mut self) {
        self.process_pending_launch();
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.004, 0.050);
        self.last_frame = now;
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.fps_frames = self.fps_frames.wrapping_add(1);
        let fps_elapsed = now.duration_since(self.fps_last_tick).as_secs_f32();
        if fps_elapsed >= 1.0 {
            self.current_fps = ((self.fps_frames as f32) / fps_elapsed).round() as u32;
            self.fps_frames = 0;
            self.fps_last_tick = now;
            log::info!("GAIA-PERF: {} FPS mesurés", self.current_fps);
            self.refresh_hud_buffers();
        }

        // Phase 2 : Lecture optionnelle de repli des axes ADB (toutes les 30 frames, 0 stall GPU)
        if self.frame_counter % 30 == 0 {
            let axis_path = "/data/data/org.gaiatv.gaia/files/axis_cmd.txt";
            if let Ok(s) = std::fs::read_to_string(axis_path) {
                let _ = std::fs::remove_file(axis_path);
                let cmd = s.trim();
                log::info!("GAIA-AXIS-CMD: '{}' (selected_tile={}, folder_open={})", cmd, self.shell.selected_tile, self.shell.folders.is_open());
                let code = match cmd {
                    "1" => 21,
                    "2" => 22,
                    "3" => 19,
                    "4" => 20,
                    "5" | "6" | "OK" | "ENTER" => 23,
                    "99" | "BACK" => 4,
                    "7" => 102,
                    "8" => 103,
                    "10" => 183,
                    "11" => 184,
                    "12" => 185,
                    "13" => 186,
                    "14" => {
                        self.game_hub.open = true;
                        self.phases_ctrl.open_game_hub();
                        self.audio.trigger_chime();
                        self.refresh_hud_buffers();
                        0
                    }
                    "16" => {
                        if self.radial_state.active {
                            self.radial_state.close_and_reset_inputs();
                        } else {
                            self.radial_state.open();
                        }
                        self.audio.trigger_chime();
                        self.refresh_hud_buffers();
                        0
                    }
                    _ => 0,
                };
                if code > 0 {
                    self.on_key_event(code, true);
                }
            }
        }

        let web_launch = REMOTE_GAME_LAUNCH_IDX.swap(999, Ordering::Relaxed);
        if web_launch < 36 {
            self.game_hub.selected = web_launch as usize;
            self.launch_selected_game_hub_item();
        }
        if let Ok(mut guard) = REMOTE_CUSTOM_ROM_PATH.try_lock() {
            if let Some(custom_path) = guard.take() {
                if custom_path.to_ascii_lowercase().ends_with(".wad") {
                    if doom_fps::launch_wad(&custom_path) {
                        self.in_doom_fps = true;
                        self.audio.set_zone(2);
                    }
                } else {
                    crate::ipc_ram::send_abstract_ipc(&format!("ROM_PATH:{}", custom_path));
                }
            }
        }

        static LAST_ISS_CHECK_SEC: AtomicU32 = AtomicU32::new(0);
        static LAST_ISS_ALERT_MIN: AtomicU32 = AtomicU32::new(0);
        let now_sec = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
        let prev_chk = LAST_ISS_CHECK_SEC.load(Ordering::Relaxed);
        if now_sec.saturating_sub(prev_chk) >= 30 {
            LAST_ISS_CHECK_SEC.store(now_sec, Ordering::Relaxed);
            let d_j2000 = ((now_sec as f64) - 946_728_000.0) / 86_400.0;
            let (next_m, next_el) = crate::solar_globe::predict_next_iss_pass_quebec(d_j2000);
            if next_m > 0 && next_m <= 5 && now_sec.saturating_sub(LAST_ISS_ALERT_MIN.load(Ordering::Relaxed)) >= 1800 {
                LAST_ISS_ALERT_MIN.store(now_sec, Ordering::Relaxed);
                self.audio.trigger_chime();
                crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:ISS au-dessus de Québec dans {} min ({:.0}°)", next_m, next_el));
            }
        }

        let mod90_id = crate::modules_90::REMOTE_MOD90_TOGGLE.swap(0, Ordering::Relaxed);
        if (1..=90).contains(&mod90_id) {
            let (title, msg, _) = crate::automation_links::execute_with_links(&mut self.shell.modules90, mod90_id);
            log::info!("MOD90 -> {}: {}", title, msg);
            self.audio.trigger_chime();
            self.refresh_hud_buffers();
        }
        let rcmd = REMOTE_PENDING_CMD.swap(0, Ordering::Relaxed);
        if rcmd > 0 {
            match rcmd {
                1 => self.on_key_event(21, true),
                2 => self.on_key_event(22, true),
                3 => self.on_key_event(19, true),
                4 => self.on_key_event(20, true),
                5 => self.on_key_event(23, true),
                6 | 9 => self.on_key_event(4, true),
                10 => {
                    self.game_hub.selected = 0;
                    self.launch_selected_game_hub_item();
                }
                11 => {
                    self.shell.qr_modal_open = false;
                    self.shell.folders.close();
                    self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    self.shell.modules90.open = !self.shell.modules90.open;
                    self.audio.trigger_chime();
                }
                12 => self.toggle_quality_mode(),
                15 => {
                    self.phases_ctrl.ext.cycle_filter(true);
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                36 => self.resume_last_target(),
                37 => self.shell.toggle_context_menu(),
                19 => self.toggle_night_mode(),
                14 => {
                    self.game_hub.open = true;
                    self.phases_ctrl.open_game_hub();
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                16 => {
                    if self.in_doom_fps {
                        doom_fps::release_all_keys();
                        self.in_doom_fps = false;
                    } else {
                        self.radial_state.close_and_reset_inputs();
                        self.shell.folders.close();
                        self.shell.qr_modal_open = false;
                        self.shell.detail_view.open = false;
                        self.shell.solar.active = false;
                        self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                        self.chalkboard_state.close_and_reset();
                    }
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                17 => {
                    if self.shell.view_mode == crate::app_shell::ViewMode::ChalkboardScreensaver {
                        self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                        self.chalkboard_state.close_and_reset();
                    } else {
                        self.radial_state.close_and_reset_inputs();
                        if self.lib_menu.open { self.close_free_library(); }
                        self.game_hub.open = false;
                        self.shell.qr_modal_open = false;
                        self.shell.folders.close();
                        self.shell.solar.active = false;
                        self.shell.washi_screensaver = true;
                        self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                        self.chalkboard_state.open();
                    }
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                18 => {
                    if self.lib_menu.open {
                        self.close_free_library();
                    } else {
                        self.open_free_library();
                    }
                }
                24 | 31 | 32 | 33 => {
                    self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                    self.shell.selected_note = 6;
                    self.shell.detail_view.open = true;
                    self.shell.solar.active = true;
                    if rcmd == 31 {
                        self.shell.solar.mode = crate::solar_globe::SolarViewMode::SolarSystem;
                        self.shell.solar.target_cam_dist = 6.5;
                        self.shell.solar.focus_iss = false;
                    } else if rcmd == 32 {
                        self.shell.solar.mode = crate::solar_globe::SolarViewMode::EarthAndMoon;
                        self.shell.solar.target_cam_dist = 2.25;
                        self.shell.solar.focus_iss = false;
                    } else if rcmd == 33 {
                        self.shell.solar.focus_iss = true;
                    }
                    self.audio.set_zone(1);
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                35 => {
                    self.world_bridge.toggle_flat_map();
                    self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                    self.shell.selected_note = 6;
                    self.shell.detail_view.open = true;
                    self.shell.solar.active = true;
                    self.refresh_hud_buffers();
                }
                40..=45 => {
                    let c_idx = (rcmd - 40) as usize;
                    if c_idx < 6 {
                        let pin = crate::world_news_bridge::CONTINENT_PINS[c_idx];
                        self.world_bridge.active_continent = pin.id;
                        if let Some((idx, _)) = crate::chalkboard_news::CHALK_NEWS_45.iter().enumerate().find(|(_, n)| n.continent == pin.id) {
                            self.chalkboard_state.selected_index = idx;
                            self.world_bridge.last_news_idx = idx;
                            self.world_bridge.shockwave_t = 0.0;
                        }
                        self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                        self.shell.selected_note = 6;
                        self.shell.detail_view.open = true;
                        self.shell.solar.active = true;
                        self.shell.solar.target_pitch = pin.lat_deg.to_radians();
                        self.shell.solar.target_yaw = std::f32::consts::FRAC_PI_2 - pin.lon_deg.to_radians();
                        self.refresh_hud_buffers();
                    }
                }
                25 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.0, 0.6, 0.05); self.refresh_hud_buffers(); }
                26 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.0, -0.6, 0.05); self.refresh_hud_buffers(); }
                27 => { self.shell.solar.cycle_country(1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                28 => { self.shell.solar.cycle_country(-1); self.audio.trigger_footstep(); self.refresh_hud_buffers(); }
                200..=5200 => {
                    let ts = (rcmd - 200) as f32;
                    self.shell.solar.time_scale = ts.max(1.0);
                    self.refresh_hud_buffers();
                }
                100..=124 => {
                    let c_idx = (rcmd - 100) as usize;
                    self.shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
                    self.shell.selected_note = 6;
                    self.shell.detail_view.open = true;
                    self.shell.solar.active = true;
                    self.shell.solar.focus_country(c_idx);
                    self.audio.set_zone(1);
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }
                _ => {}
            }
        }

        match rcmd {
            20 => {
                self.phases_ctrl.apply_salon_scene(crate::gaia_phases_21_30::SalonScene::RetroGaming);
                self.game_hub.open = true;
                self.quality_mode = false;
                self.audio.trigger_chime();
                self.refresh_hud_buffers();
            }
            21 => {
                self.phases_ctrl.apply_salon_scene(crate::gaia_phases_21_30::SalonScene::CinemaStreaming);
                self.game_hub.open = false;
                self.quality_mode = true;
                self.night_mode = true;
                self.audio.trigger_chime();
                self.refresh_hud_buffers();
            }
            22 => {
                self.phases_ctrl.apply_salon_scene(crate::gaia_phases_21_30::SalonScene::NightRelax);
                self.quality_mode = false;
                self.night_mode = true;
                self.audio.trigger_chime();
                self.refresh_hud_buffers();
            }
            23 => {
                self.phases_ctrl.apply_salon_scene(crate::gaia_phases_21_30::SalonScene::Standard);
                self.quality_mode = true;
                self.audio.trigger_chime();
                self.refresh_hud_buffers();
            }
            _ => {}
        }

        if self.phases_ctrl.on_frame_tick(now, dt) {
            self.refresh_hud_buffers();
        }

        self.idle_watcher.tick_auto_screensaver(now, self.in_doom_fps, &mut self.chalkboard_state);
        if self.chalkboard_state.active {
            if self.chalkboard_state.tick(dt) {
                let c_idx = self.chalkboard_state.current_item().continent as usize;
                send_ambilight_chalkboard(&self.ambilight_sock, c_idx, self.night_mode);
                self.refresh_hud_buffers();
            }
            self.chalk_hud.sync_from_state(&self.chalkboard_state);
            render_active_modes_hud(
                &self.chalkboard_state,
                &self.chalk_hud,
                &self.lib_menu,
                |line, _x, y_pos, _scale, _color| {
                    log::trace!("HUD-FICHE [{}]: {}", y_pos, line);
                },
            );
            if self.chalkboard_state.sync_hud_lines() {
                self.refresh_hud_buffers();
            }
        }
        if self.radial_state.active {
            self.radial_state.tick(dt);
        }

        // Sondage périodique (toutes les 120 frames = ~4s) : SoC, Soleil Québec, /proc/net/tcp, WatchNext/Audio
        if self.frame_counter % 300 == 0 {
            let (temp_soc, _) = crate::powervr_cache::read_tv_vitals();
            if temp_soc > 74.0 && self.shell.solar.quality != crate::solar_globe::QualityPreset::Fluid {
                log::warn!("GAIA-THERMAL: Température {:.1}°C > 74°C, bascule Fluid", temp_soc);
                self.shell.solar.quality = crate::solar_globe::QualityPreset::Fluid;
            }
            let (h, _, _, tide, _) = get_quebec_hm_and_solar();
            self.automation.evaluate_circadian(h as u8);
            crate::audio::set_night_dim_factor(self.automation.night_dim_factor);

            self.sys_telemetry[0] = temp_soc;
            self.sys_telemetry[2] = tide;
            let (clients, alert) = scan_proc_net_tcp_status();
            self.net_seal[0] = clients;
            self.net_seal[1] = alert;

            if let Ok(status) = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/tv_status.txt") {
                let mut parts = status.splitn(2, '|');
                self.music_active = parts.next().unwrap_or("0").trim() == "1";
                self.watch_next_title = parts.next().unwrap_or("").trim().to_string();
            }
            self.refresh_hud_buffers();
        }

        // Cymatique audio : vibre automatiquement si Spotify/VLC joue sur la TV
        let mut raw_rms = (REAL_AUDIO_RMS_MILLI.load(Ordering::Relaxed) as f32) * 0.001;
        if self.music_active {
            let t = self.start_time.elapsed().as_secs_f32();
            raw_rms = raw_rms.max(0.45 + 0.35 * (t * 6.5).sin().abs());
        }
        let decayed_milli = ((raw_rms * (1.0 - 2.4 * dt)).max(0.08) * 1000.0) as u32;
        REAL_AUDIO_RMS_MILLI.store(decayed_milli, Ordering::Relaxed);
        self.sys_telemetry[1] = raw_rms;
        self.sys_telemetry[3] = now.duration_since(self.last_move_time).as_secs_f32();
        self.meathook[2] = (self.meathook[2] * (1.0 - 4.5 * dt)).max(0.0);
        self.impact_flash = (self.impact_flash - 5.5 * dt).max(0.0);

        if self.frame_counter == 10 {
            if let Some(bt) = self.pending_boot_target.take() {
                log::info!("GAIA-BOOT-DIRECT : Lancement automatique -> '{}'", bt);
                let leaked: &'static str = Box::leak(bt.clone().into_boxed_str());
                if bt.to_ascii_uppercase().starts_with("HDMI") {
                    self.handle_launch_target(crate::spatial_os::LaunchTarget::TvSource(leaked));
                } else {
                    self.handle_launch_target(crate::spatial_os::LaunchTarget::AndroidApp(leaked));
                }
            }
        }

        let Some(s) = &mut self.state else { return; };

        if let Some(target_wad) = self.pending_autorun_wad.take() {
            log::info!("GAIA-AUTORUN : Démarrage transparent du WAD '{}'", target_wad);
            let leaked_path: &'static str = Box::leak(target_wad.into_boxed_str());
            self.active_wad_path = Some(leaked_path);
            if doom_fps::launch_wad(leaked_path) {
                self.in_doom_fps = true;
                self.audio.set_zone(2);
            }
        }

        if self.in_doom_fps {
            s.set_target_fps_hw(60);
            let t_now = self.start_time.elapsed().as_secs_f32();
            unsafe { s.doom_fps.draw_frame(&s.gl, t_now, Some(s.hd_tex)); }
            let _ = s.egl.swap_buffers(s.egl_display, s.egl_surface);
            vsync_choreographer::post_next_frame();
            return;
        }

        let elapsed = self.start_time.elapsed().as_secs_f32();
        self.shell.tick(dt);
        self.world_bridge.sync_from_news(&self.chalkboard_state, dt);
        self.shell.solar.map_morph = self.world_bridge.map_morph.value;
        self.shell.solar.shockwave_t = self.world_bridge.shockwave_t;
        let c_pin = crate::world_news_bridge::CONTINENT_PINS[self.world_bridge.active_continent as usize];
        let new_target = [c_pin.lat_deg.to_radians(), c_pin.lon_deg.to_radians()];
        if (self.shell.solar.beacon_lat_rad - new_target[0]).abs() > 1e-4 || (self.shell.solar.beacon_lon_rad - new_target[1]).abs() > 1e-4 {
            self.shell.solar.prev_gps_rad = [self.shell.solar.beacon_lat_rad, self.shell.solar.beacon_lon_rad];
            self.shell.solar.arc_progress = 0.0;
        }
        self.shell.solar.beacon_lat_rad = new_target[0];
        self.shell.solar.beacon_lon_rad = new_target[1];
        self.shell.solar.beacon_color = c_pin.beacon_rgb;
        self.shell.solar.night_dim = if self.night_mode { 0.72 } else { 1.0 };

        let epoch_now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let local_sec = epoch_now - (5 * 3600);
        let _day_sec = (local_sec % 86400).rem_euclid(86400);

        unsafe {
            s.gl.clear_color(0.008, 0.011, 0.018, 1.0);
            s.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        unsafe {

            if self.shell.view_mode == crate::app_shell::ViewMode::HomeGrid {
                crate::renderer::render_live_home_ui(
                    &s.gl,
                    &mut s.live_pipe,
                    &mut s.ui_batcher,
                    &mut s.fonts,
                    &mut self.shell,
                    elapsed,
                    1920.0,
                    1080.0,
                );
            } else {
                // Mode Écran de Veille 3D (Terre Interactive Ray-Sphere ou Système Solaire Plein Écran)
                s.gl.disable(glow::DEPTH_TEST);
                s.gl.disable(glow::BLEND);
                let t_now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f32()).unwrap_or(0.0);
                let utc_hours = (t_now % 86400.0) / 3600.0;
                let is_solar_fullscreen = (self.shell.selected_note == 6 && self.shell.detail_view.open) || self.shell.solar.active;
                GLOBE_ACTIVE_ATOMIC.store(is_solar_fullscreen, Ordering::Relaxed);
                GLOBE_COUNTRY_ATOMIC.store(self.shell.solar.selected_country_idx as u32, Ordering::Relaxed);
                GLOBE_ISS_ATOMIC.store(self.shell.solar.focus_iss, Ordering::Relaxed);

                if is_solar_fullscreen {
                    let axes = crate::jni_bridge::read_gamepad_axes();
                    if axes.lx.abs() > 0.0 || axes.ly.abs() > 0.0 || axes.lt > 0.0 || axes.rt > 0.0 {
                        let zoom_delta = axes.rt - axes.lt;
                        self.shell.solar.apply_stick_or_dpad(axes.lx, -axes.ly, zoom_delta, 0.033);
                    }
                    let t_start = Instant::now();
                    if let Some(ref sg) = s.live_pipe.solar_globe {
                        sg.render(&s.gl, &self.shell.solar, 1920.0 / 1080.0, t_now);
                    }
                    let t_sg_us = t_start.elapsed().as_micros();
                    s.fonts.begin();
                    let fonts_ptr = &mut s.fonts as *mut font_renderer::FontRenderer;
                    let mut text_fn = |text: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                        (*fonts_ptr).queue_text(text, x, y, 20.0 * scale, 1920.0, 1080.0, col);
                    };

                    crate::solar_globe::render_solar_hud(
                        &s.gl,
                        &mut s.ui_batcher,
                        &self.shell.solar,
                        &mut self.shell.solar_hud,
                        1920.0,
                        1080.0,
                        &mut text_fn,
                    );
                    s.fonts.flush(&s.gl);
                    let t_hud_us = t_start.elapsed().as_micros() - t_sg_us;
                    if self.frame_counter % 60 == 0 {
                        log::info!("GAIA-TIMING: sg.render = {} us, hud = {} us", t_sg_us, t_hud_us);
                    }
                } else {
                    if !self.shell.washi_screensaver {
                        s.live_pipe.earth_screensaver.update(dt);
                        let secs = t_now as i64;
                        let (_a, _b, _w, alpha_deg, _, _) = crate::day_cycle::compute_quebec_solar_cycle(secs);
                        let sin_a = alpha_deg.to_radians().sin();
                        let cos_a = alpha_deg.to_radians().cos();
                        let sun_dir = [cos_a * 0.82, sin_a, cos_a * 0.57];
                        let center_x = 0.35;

                        s.live_pipe.earth_screensaver.render(
                            &s.gl,
                            s.live_pipe.quad_vao,
                            t_now,
                            utc_hours,
                            sun_dir,
                            [0.8168, -1.2427], // Québec (46.8°N, 71.2°W)
                            center_x,
                        );
                    }

                    s.fonts.begin();
                    let fonts_ptr = &mut s.fonts as *mut font_renderer::FontRenderer;
                    let mut text_fn = |text: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                        (*fonts_ptr).queue_text(text, x, y, 20.0 * scale, 1920.0, 1080.0, col);
                    };

                    if self.shell.washi_screensaver {
                        crate::renderer::render_washi_sumie_screensaver(
                            &s.gl,
                            &mut s.ui_batcher,
                            &mut self.shell.left_header,
                            t_now,
                            1920.0,
                            1080.0,
                            &mut text_fn,
                        );
                    } else {
                        crate::renderer::render_interactive_screensaver(
                            &s.gl,
                            &mut s.ui_batcher,
                            &mut self.shell.left_header,
                            self.shell.selected_note,
                            t_now,
                            1920.0,
                            1080.0,
                            &mut text_fn,
                        );
                        if self.shell.detail_view.open {
                            crate::renderer::render_chalkboard_detail_card(
                                &s.gl,
                                &mut s.ui_batcher,
                                &self.shell.detail_view,
                                1920.0,
                                1080.0,
                                &mut text_fn,
                            );
                        }
                    }
                    s.fonts.flush(&s.gl);
                }
            }
        }

        let temp_c = if self.frame_counter % 120 == 0 {
            read_realtek_soc_temp_celsius()
        } else {
            self.sys_telemetry[0]
        };
        let want_30fps = temp_c >= 78.0 || self.shell.thermal_gov.current_tier.frame_skip() > 1;

        if want_30fps {
            s.set_target_fps_hw(30);
        } else {
            s.set_target_fps_hw(60);
        }

        let _ = s.egl.swap_buffers(s.egl_display, s.egl_surface);
        vsync_choreographer::post_next_frame();

        // Cadence VSync matérielle via AChoreographer (60 Hz) sans busy-wait Poll.
    }
}

#[cfg(target_os = "android")]
impl ApplicationHandler for GaiaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Poll);
        self.phases_ctrl.on_resume();
        if self.window.is_none() {
            let w = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_title("GAIA")
                        .with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)))
                ).expect("window")
            );
            self.window = Some(w.clone());
            self.state = self.init_gl(&w);
        } else if self.state.is_none() {
            let w = self.window.clone().unwrap();
            self.state = self.init_gl(&w);
        }
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        self.input_reset_all();
        if self.lib_menu.open {
            self.lib_menu.close();
        }
        self.phases_ctrl.on_pause();
        if let Some(s) = self.state.take() {
            s.egl.make_current(s.egl_display, None, None, None).ok();
            s.egl.destroy_surface(s.egl_display, s.egl_surface).ok();
            s.egl.destroy_context(s.egl_display, s.egl_context).ok();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_size) => {
                if let Some(s) = &self.state {
                    unsafe { s.gl.viewport(0, 0, 1920, 1080); }
                }
            }
            WindowEvent::KeyboardInput { event: key_ev, .. } => {
                let pressed = key_ev.state == ElementState::Pressed;
                if let PhysicalKey::Unidentified(NativeKeyCode::Android(104)) = key_ev.physical_key {
                    self.lt_held = pressed;
                }
                if !pressed { return; }

                if key_ev.repeat && matches!(key_ev.logical_key, Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select)) {
                    self.net_seal[2] = 1.0;
                    self.net_seal[3] = 1.0;
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                    return;
                }

                let mut code = 0;
                match &key_ev.logical_key {
                    Key::Named(NamedKey::ArrowLeft)   => code = 21,
                    Key::Named(NamedKey::ArrowRight)  => code = 22,
                    Key::Named(NamedKey::ArrowUp)     => code = 19,
                    Key::Named(NamedKey::ArrowDown)   => code = 20,
                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select) | Key::Named(NamedKey::Space) => code = 23,
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::BrowserBack) => code = 4,
                    Key::Named(NamedKey::PageUp) => code = 102,
                    Key::Named(NamedKey::PageDown) => code = 103,
                    _ => {}
                }
                if code == 0 {
                    if let PhysicalKey::Unidentified(NativeKeyCode::Android(raw_code)) = key_ev.physical_key {
                        code = raw_code as i32;
                    }
                }
                if code > 0 {
                    self.on_key_event(code, true);
                }
            }
            WindowEvent::RedrawRequested => {
                self.render();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let active_anim = self.in_doom_fps
            || self.shell.solar.active
            || self.shell.solar_tour_active
            || self.shell.folders.is_open()
            || self.chalkboard_state.active
            || self.shell.view_mode != crate::app_shell::ViewMode::HomeGrid;
        if !active_anim && self.shell.last_activity.elapsed().as_secs_f32() >= 10.0 {
            let next_tick = self.last_frame + Duration::from_millis(66);
            if Instant::now() >= next_tick {
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(next_tick));
            return;
        }
        // Pendant l'activité (0-10s) ou animations : eglSwapInterval(1) assure la VSync 60 Hz sans sleep supplémentaire
        event_loop.set_control_flow(ControlFlow::Poll);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

// ============================================================================
// PONT JNI NATIVEBRIDGE — ANDROID TV (Alienware JarvisTV & Gaia Native)
// ============================================================================
#[cfg(target_os = "android")]
use jni::objects::JClass;
#[cfg(target_os = "android")]
use jni::sys::{jint, jlong, jboolean, jstring};
#[cfg(target_os = "android")]
use jni::JNIEnv;

use std::sync::Mutex;
pub static BOOT_WATCHDOG: Mutex<Option<crate::fail_safe::BootWatchdog>> = Mutex::new(None);
pub static PANIC_COMBO: Mutex<crate::fail_safe::PanicKeyCombo> = Mutex::new(crate::fail_safe::PanicKeyCombo::new());
pub static RAM_IPC: Mutex<Option<crate::fail_safe::RamOnlyIpc>> = Mutex::new(None);

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeOnKeyDown(
    _env: JNIEnv,
    _class: JClass,
    key_code: jint,
) {
    if let Ok(mut st) = crate::spatial_os::global_state().lock() {
        let now = Instant::now();
        match key_code {
            19 => {
                st.on_dpad(0, -1, now);
                REMOTE_PENDING_CMD.store(3, Ordering::Relaxed);
            }
            20 => {
                st.on_dpad(0, 1, now);
                REMOTE_PENDING_CMD.store(4, Ordering::Relaxed);
            }
            21 => {
                st.on_dpad(-1, 0, now);
                REMOTE_PENDING_CMD.store(1, Ordering::Relaxed);
            }
            22 => {
                st.on_dpad(1, 0, now);
                REMOTE_PENDING_CMD.store(2, Ordering::Relaxed);
            }
            23 | 66 | 96 => st.on_select(now),
            4 | 97 | 111 => st.on_back(now),
            102 => {
                st.touch(now);
                REMOTE_PENDING_CMD.store(7, Ordering::Relaxed);
            }
            103 => {
                st.touch(now);
                REMOTE_PENDING_CMD.store(8, Ordering::Relaxed);
            }
            110 => {
                st.touch(now);
                REMOTE_PENDING_CMD.store(16, Ordering::Relaxed);
            }
            _ => st.touch(now),
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeTick(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Ok(mut st) = crate::spatial_os::global_state().lock() {
        st.tick_frame(Instant::now(), 0.12);
    }
    if let Ok(mut ipc_lock) = RAM_IPC.lock() {
        if let Some(ref mut ipc) = *ipc_lock {
            ipc.poll_commands(|cmd| {
                log::info!("GAIA-IPC-CMD : {}", cmd);
            });
        }
    }
    if let Ok(mut w) = BOOT_WATCHDOG.lock() {
        if let Some(ref mut watchdog) = *w {
            watchdog.tick_stability();
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativePollLaunchTarget(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let payload = if let Ok(mut st) = crate::spatial_os::global_state().lock() {
        match st.take_launch_target() {
            crate::spatial_os::LaunchTarget::None => return std::ptr::null_mut(),
            crate::spatial_os::LaunchTarget::AndroidApp(pkg) => format!("APP:{}", pkg),
            crate::spatial_os::LaunchTarget::DoomWad(wad, map) => format!("WAD:{}:{}", wad, map),
            crate::spatial_os::LaunchTarget::RetroGame(id, system, core, rom_tag) => format!("GAME:{}:{}:{}:{}", id, system, core, rom_tag),
            crate::spatial_os::LaunchTarget::TvSource(src) => format!("HDMI:{}", src),
            crate::spatial_os::LaunchTarget::SystemAction(act) => format!("SYS:{}", act),
        }
    } else {
        return std::ptr::null_mut();
    };

    env.new_string(&payload)
        .map(|s| s.into_raw())
        .unwrap_or_else(|_| std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeSetAudioMuted(
    _env: JNIEnv,
    _class: JClass,
    muted: jni::sys::jboolean,
) {
    crate::audio::set_audio_muted(muted != 0);
    log::info!("GAIA-JNI-AUDIOFOCUS : Sourdine = {}", muted != 0);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeEvaluateBoot(
    _env: JNIEnv,
    _class: JClass,
    prev_crashes: jint,
    last_boot_epoch_s: jlong,
) -> jint {
    let watchdog = crate::fail_safe::BootWatchdog::evaluate_boot(prev_crashes as u8, last_boot_epoch_s as u64);
    let mode_val = match watchdog.mode {
        crate::fail_safe::RecoveryMode::Normal => 0,
        crate::fail_safe::RecoveryMode::SafeModeMinimal => 1,
        crate::fail_safe::RecoveryMode::FallbackSystemLauncher => 2,
    };
    if let Ok(mut w) = BOOT_WATCHDOG.lock() {
        *w = Some(watchdog);
    }
    if let Ok(mut ipc_lock) = RAM_IPC.lock() {
        if ipc_lock.is_none() {
            if let Ok(ipc) = crate::fail_safe::RamOnlyIpc::bind_nonblocking() {
                *ipc_lock = Some(ipc);
            }
        }
    }
    mode_val
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeTickStability(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if let Ok(mut w) = BOOT_WATCHDOG.lock() {
        if let Some(ref mut watchdog) = *w {
            return if watchdog.tick_stability() { 1 } else { 0 };
        }
    }
    0
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeOnKeyEvent(
    _env: JNIEnv,
    _class: JClass,
    key_code: jint,
    is_down: jboolean,
) -> jboolean {
    if let Ok(mut combo) = PANIC_COMBO.lock() {
        if combo.on_key_event(key_code, is_down != 0) {
            return 1;
        }
    }
    0
}
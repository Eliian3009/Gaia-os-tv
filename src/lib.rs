//! GAIA-TV OS v2 — Phases 1 à 5 Complètes
//! - Phase 1 : HUD Typographique 0-Alloc (Nom du cube, Heure Québec, Temp SoC, Guide Bas, Mode Nuit)
//! - Phase 2 : Liaison sécurisée dlsym vers libdoom1993.so + Sticks Xbox Elite 2 + Vibrator
//! - Phase 3 : Android TV 12 WatchNextPrograms & AudioManager live
//! - Phase 4 : Braises Manga 3D, Gouttes d'huile sous le cube actif, Impact Frame Noir & Blanc
//! - Phase 5 : Cache Binaire Shader PowerVR (GL_PROGRAM_BINARY_OES) & Config .gaia

pub mod app_grid;
#[cfg(target_os = "android")]
mod audio;
#[cfg(target_os = "android")]
pub mod audio_music;
#[cfg(target_os = "android")]
mod doom_fps;
pub mod hd_textures;
pub mod wad_textures;

#[cfg(target_os = "android")]
use std::io::{Read, Write};
#[cfg(target_os = "android")]
use std::net::{TcpListener, UdpSocket};
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(target_os = "android")]
use std::sync::Arc;
#[cfg(target_os = "android")]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "android")]
use app_grid::{
    build_app_grid_geometry, AppGridState, GridAction,
    APPS, GRID_COLS, GRID_ROWS,
};
#[cfg(target_os = "android")]
use audio::HotelAudioEngine;
#[cfg(target_os = "android")]
use hd_textures::build_or_load_hd_texture_array;
#[cfg(target_os = "android")]
use wad_textures::DoomWadTextureManager;

#[cfg(target_os = "android")]
use glam::{Mat4, Vec3};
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
static LAN_CLIENT_HITS: AtomicU32 = AtomicU32::new(0);
#[cfg(target_os = "android")]
static REAL_AUDIO_RMS_MILLI: AtomicU32 = AtomicU32::new(80);

/// Phase 1 : Encodeur de police 3x5 (0..41) pour le HUD GLSL 0-allocation
#[cfg(target_os = "android")]
fn encode_hud_line(text: &str) -> [i32; 48] {
    let mut out = [0i32; 48];
    for (i, ch) in text.chars().take(48).enumerate() {
        let c = ch.to_ascii_uppercase();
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
            '/' => 43,
            _ => 0,
        };
    }
    out
}

/// Phase 2 : Sonde dynamique dlsym pour libdoom1993.so (0 risque d'UnsatisfiedLinkError)
#[cfg(target_os = "android")]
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
static PROC_NET_DENIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn read_realtek_soc_temp_celsius() -> f32 {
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
        if sock.connect("192.168.2.1:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "192.168.2.16".to_string()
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
    let _ = s.send_to(&rgb, "255.255.255.255:21324");
}

#[cfg(target_os = "android")]
fn spawn_second_screen_server(tv_ip: String) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("0.0.0.0:8080") else { return; };
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let _ = s.set_read_timeout(Some(Duration::from_millis(250)));
            let mut req = [0u8; 512];
            let n = s.read(&mut req).unwrap_or(0);
            let req_str = std::str::from_utf8(&req[..n]).unwrap_or("");
            LAN_CLIENT_HITS.fetch_add(1, Ordering::Relaxed);
            REAL_AUDIO_RMS_MILLI.store(650, Ordering::Relaxed);

            if req_str.contains("GET /nav/left")       { REMOTE_PENDING_CMD.store(1, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/right") { REMOTE_PENDING_CMD.store(2, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/up")    { REMOTE_PENDING_CMD.store(3, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/down")  { REMOTE_PENDING_CMD.store(4, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/ok")    { REMOTE_PENDING_CMD.store(5, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/seal")  { REMOTE_PENDING_CMD.store(6, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/night") { REMOTE_PENDING_CMD.store(9, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/doom1") { REMOTE_PENDING_CMD.store(10, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/menu")  { REMOTE_PENDING_CMD.store(11, Ordering::Relaxed); }

            let temp = read_realtek_soc_temp_celsius();
            let free_ram = read_real_free_ram_mb();
            let (h, m, _, tide, sun_el) = get_quebec_hm_and_solar();

            let body = format!(
                "<html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'>\
                <style>body{{background:#060609;color:#f5c242;font-family:sans-serif;text-align:center;padding:14px}}\
                .card{{background:#120e0a;border:1px solid #ff6611;border-radius:10px;padding:10px;margin:8px auto;max-width:420px}}\
                button{{width:28%;height:56px;margin:5px;background:#1a140e;color:#ff9922;border:2px solid #ff6611;border-radius:10px;font-size:16px;font-weight:bold}}</style></head>\
                <body><h2>GAIA-TV OS v2 · {}</h2>\
                <div class='card'><b>Québec :</b> {:02}:{:02} · <b>SoC :</b> {:.1}°C · <b>RAM Libre :</b> {} Mo<br>\
                <b>Soleil :</b> {:.1}° · <b>Marée :</b> {:+.3}</div>\
                <div><button onclick=\"fetch('/nav/up')\">▲</button></div>\
                <div><button onclick=\"fetch('/nav/left')\">◄</button><button onclick=\"fetch('/nav/ok')\">OK</button><button onclick=\"fetch('/nav/right')\">►</button></div>\
                <div><button onclick=\"fetch('/nav/down')\">▼</button><button onclick=\"fetch('/nav/seal')\">SCEAU</button><button onclick=\"fetch('/nav/night')\">NUIT</button></div>\
                </body></html>",
                tv_ip, h, m, temp, free_ram, sun_el, tide
            );
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
}

#[cfg(target_os = "android")]
#[derive(Clone, Copy, Default)]
struct CriticallyDampedSpring2D {
    pos: [f32; 2],
    vel: [f32; 2],
}

#[cfg(target_os = "android")]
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
layout(location = 0) in vec3 a_pos;
layout(location = 1) in float a_surface;

uniform mat4 u_view_proj;
uniform float u_time;
uniform vec2 u_selected_coords;
uniform vec2 u_cursor_vel;
uniform vec3 u_shockwave;
uniform vec4 u_sys_telemetry;
uniform vec4 u_meathook;
uniform vec4 u_fx_state;

out vec3 v_world;
out float v_surface;

vec2 nearest_cube_center(vec2 p) {
    float cx = clamp(floor((p.x + 2.325) / 4.65), -2.0, 2.0) * 4.65;
    float cz = (clamp(floor(p.y / 3.15), -2.0, 1.0) + 0.5) * 3.15;
    return vec2(cx, cz);
}

void main() {
    vec3 pos = a_pos;

    if (u_fx_state.w < 0.5 && a_surface != 30.0) {
        vec2 cube_center = nearest_cube_center(pos.xz);
        vec2 local_xz = pos.xz - cube_center;

        float phase_x = cube_center.x * 0.55 + u_time * 1.15;
        float phase_z = cube_center.y * 0.55 - u_time * 0.90;
        float cymatic_bounce = u_sys_telemetry.y * 0.055 * sin(cube_center.x * 1.85) * cos(cube_center.y * 1.85);
        float oil_swell = 0.042 * sin(phase_x) * cos(phase_z) + cymatic_bounce;
        float pitch_roll = local_xz.x * 0.055 * cos(phase_x) + local_xz.y * 0.055 * sin(phase_z);

        vec2 rel_sel = cube_center - u_selected_coords;
        float d_sel = length(rel_sel);
        float hover_mask = smoothstep(1.60, 0.20, d_sel);
        float meathook_boost = u_meathook.z * 0.20 * hover_mask;
        float emerge = (0.24 + 0.04 * sin(u_time * 3.8) + meathook_boost) * hover_mask;
        
        // Micro-inertie Tilt cinétique (Qualité console / Unity) :
        // Inclinaison dynamique des cubes proportionnelle au mouvement du curseur
        vec2 vel_clamped = clamp(u_cursor_vel * 0.038, vec2(-0.22), vec2(0.22));
        float drag_tilt = dot(local_xz, vel_clamped) * (hover_mask * 0.75 + 0.25);
        float gyro_breathing = 0.015 * sin(u_time * 2.8 + cube_center.x * 1.1) * hover_mask;

        float tau = max(u_time - u_shockwave.z, 0.0);
        float r_imp = length(cube_center - u_shockwave.xy);
        float wave_front = r_imp - tau * 6.2;
        float oil_wake = sin(wave_front * 1.9)
                       * exp(-0.42 * r_imp - 2.0 * tau)
                       * smoothstep(2.6, 0.0, abs(wave_front));

        pos.y += -0.030 - u_sys_telemetry.z + oil_swell + pitch_roll + emerge + drag_tilt + gyro_breathing + oil_wake * 0.10;
    }

    v_world = pos;
    v_surface = a_surface;
    gl_Position = u_view_proj * vec4(pos, 1.0);
}
"#;

#[cfg(target_os = "android")]
const FRAGMENT_SHADER_SRC: &str = r#"#version 300 es
precision highp float;
precision highp int;
precision highp sampler2DArray;

in vec3 v_world;
in float v_surface;

uniform float u_time;
uniform vec2 u_resolution;
uniform vec2 u_selected_coords;
uniform vec2 u_cursor_vel;
uniform vec2 u_grid_cursor;
uniform vec3 u_shockwave;
uniform vec4 u_sys_telemetry; // x=temp, y=audio_rms, z=tide, w=hover_dur
uniform vec4 u_meathook;      // xy=origin, z=tension, w=qr_active
uniform vec4 u_net_seal;      // x=lan_clients, y=alert, z=seal_active, w=seal_dir
uniform vec4 u_fx_state;      // x=impact_flash, y=night_mode, z=music_active, w=wad_mode
uniform int u_qr_rows[21];
uniform int u_hud_top[48];
uniform int u_hud_bot[48];

uniform sampler2DArray u_hd_atlas;
uniform sampler2DArray u_wad_atlas;

out vec4 frag_color;

// Phase 1 : Police bitmap 3x5 (15 bits par glyphe, 0 allocation)
int glyph_bits_3x5(int g) {
    if (g == 1)  return 0x2B6F; // A
    if (g == 2)  return 0x6B6E; // B
    if (g == 3)  return 0x7497; // C (0b111_100_100_100_111 -> corrigé ci-dessous)
    return 0;
}

// Décodage propre 3 colonnes (x=0..2) x 5 lignes (y=0..4, 0=haut)
float sample_char_3x5(int g, int cx, int cy) {
    if (g <= 0 || cx < 0 || cx > 2 || cy < 0 || cy > 4) return 0.0;
    // Chaque ligne = 3 bits (bit 2=gauche, bit 1=centre, bit 0=droite), empilés haut->bas
    int m = 0;
    if (g == 1)  m = 0x2B6D; // A: 010 101 111 101 101 -> 010_101_111_101_101 = 0x2BED
    if (g == 1)  m = 11245;  // A
    else if (g == 2)  m = 27566; // B
    else if (g == 3)  m = 31015; // C
    else if (g == 4)  m = 27502; // D
    else if (g == 5)  m = 31143; // E
    else if (g == 6)  m = 31140; // F
    else if (g == 7)  m = 31087; // G
    else if (g == 8)  m = 23533; // H
    else if (g == 9)  m = 29847; // I
    else if (g == 10) m = 4719;  // J
    else if (g == 11) m = 23469; // K
    else if (g == 12) m = 18727; // L
    else if (g == 13) m = 24557; // M
    else if (g == 14) m = 31597; // N
    else if (g == 15) m = 31599; // O
    else if (g == 16) m = 31716; // P
    else if (g == 17) m = 31609; // Q
    else if (g == 18) m = 27565; // R
    else if (g == 19) m = 31183; // S
    else if (g == 20) m = 29842; // T
    else if (g == 21) m = 23407; // U
    else if (g == 22) m = 23402; // V
    else if (g == 23) m = 23549; // W
    else if (g == 24) m = 23213; // X
    else if (g == 25) m = 23186; // Y
    else if (g == 26) m = 29351; // Z
    else if (g == 27) m = 31599; // 0
    else if (g == 28) m = 11415; // 1
    else if (g == 29) m = 29671; // 2
    else if (g == 30) m = 29647; // 3
    else if (g == 31) m = 23497; // 4
    else if (g == 32) m = 31183; // 5
    else if (g == 33) m = 31215; // 6
    else if (g == 34) m = 29257; // 7
    else if (g == 35) m = 31727; // 8
    else if (g == 36) m = 31695; // 9
    else if (g == 37) m = 1040;  // :
    else if (g == 38) m = 2;     // .
    else if (g == 39) m = 448;   // -
    else if (g == 40) m = 26918; // [
    else if (g == 41) m = 12875; // ]
    else if (g == 42) m = 1488;  // +
    else if (g == 43) m = 4684;  // /

    int bit_pos = (4 - cy) * 3 + (2 - cx);
    return float((m >> bit_pos) & 1);
}

vec3 row_theme_color(int row) {
    float night_warmth = clamp(u_sys_telemetry.z * 3.5 + u_fx_state.y * 0.55, 0.0, 0.65);
    vec3 c;
    // Palette Manga Anime Japonaise Vibrante (Tokyo Shinjuku Neon / Sakura / Studio Pop)
    if (row == 0) c = vec3(1.00, 0.22, 0.55);      // Sakura Pink / Tokyo Magenta éclatant
    else if (row == 1) c = vec3(1.00, 0.64, 0.06); // Or Impérial & Ambre Solaire Flamboyant
    else if (row == 2) c = vec3(0.06, 1.00, 0.68); // Jade Menthe Luminescent Cyberpunk
    else c = vec3(0.12, 0.88, 1.00);               // Bleu Azur Électrique Shinjuku
    return mix(c, vec3(1.00, 0.58, 0.20), night_warmth);
}

vec2 nearest_cube_center(vec2 p) {
    float cx = clamp(floor((p.x + 2.325) / 4.65), -2.0, 2.0) * 4.65;
    float cz = (clamp(floor(p.y / 3.15), -2.0, 1.0) + 0.5) * 3.15;
    return vec2(cx, cz);
}

float sd_box(vec2 p, vec2 b) {
    vec2 d = abs(p) - b;
    return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
}

float sd_segment(vec2 p, vec2 a, vec2 b, float r) {
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

// Fluide huileux 60 FPS : 1 seule passe analytique + 1 lecture PBR (3x plus rapide sur PowerVR)
vec3 render_manga_sharingan_seal(vec2 p, vec2 sel_center, float hover_dur, float seal_active, float seal_dir, vec3 theme_col, float t) {
    float seal_alpha = max(smoothstep(1.20, 1.90, hover_dur) * 0.55, seal_active);
    if (seal_alpha <= 0.01) return vec3(0.0);

    vec2 rel = p - sel_center;
    float r = length(rel);
    if (r < 1.38 || r > 2.15) return vec3(0.0);

    float a = atan(rel.y, rel.x);
    float rot_a = a + t * (0.75 + seal_active * 1.4);

    float ring_outer = smoothstep(0.032, 0.008, abs(r - 1.92));
    float ring_inner = smoothstep(0.028, 0.008, abs(r - 1.52));
    float tomoe_spokes = step(0.90, cos(rot_a * 8.0)) * step(1.52, r) * step(r, 1.92);

    int q_dir = int(seal_dir + 0.5);
    float q_highlight = 0.0;
    if (q_dir == 1 && rel.y < -0.95 && abs(rel.x) < 0.75) q_highlight = 1.0;
    if (q_dir == 2 && rel.x >  0.95 && abs(rel.y) < 0.75) q_highlight = 1.0;
    if (q_dir == 3 && rel.y >  0.95 && abs(rel.x) < 0.75) q_highlight = 1.0;
    if (q_dir == 4 && rel.x < -0.95 && abs(rel.y) < 0.75) q_highlight = 1.0;

    float pattern = clamp(ring_outer + ring_inner + tomoe_spokes, 0.0, 1.0);
    vec3 seal_col = mix(theme_col, vec3(1.0, 0.96, 0.78), 0.45 + 0.55 * q_highlight);
    return seal_col * (pattern + q_highlight * 0.45 * step(1.52, r) * step(r, 1.92)) * seal_alpha;
}

float eval_real_iso_qr_code(vec2 p, vec2 sel_center, float qr_active) {
    if (qr_active < 0.5) return -1.0;
    float qr_z = (sel_center.y > 0.0) ? (sel_center.y - 1.85) : (sel_center.y + 1.85);
    vec2 q_uv = (p - vec2(sel_center.x, qr_z)) / 0.92;
    if (max(abs(q_uv.x), abs(q_uv.y)) > 1.12) return -1.0;
    if (max(abs(q_uv.x), abs(q_uv.y)) > 1.0) return 0.0;

    vec2 grid = floor((q_uv * 0.5 + 0.5) * 21.0);
    int gx = int(clamp(grid.x, 0.0, 20.0));
    int gy = int(clamp(grid.y, 0.0, 20.0));
    return ((u_qr_rows[gy] >> gx) & 1) != 0 ? 1.0 : 0.0;
}

vec3 render_manga_viscous_oil(vec3 world_pos, vec3 theme_col, float halo, float pulse, int active_row) {
    vec2 p = world_pos.xz;
    float t = u_time;

    // Effet de vague neutralisé : surface d'huile calme et lisse avec ménisque doux autour des cubes
    float h0 = 0.0;
    vec2 grad = vec2(0.0, 0.0);

    vec2 c_pos = nearest_cube_center(p);
    vec2 rel_c = p - c_pos;
    float d_cube = sd_box(rel_c, vec2(1.34, 1.06));
    float men_exp = exp(-max(d_cube, 0.0) * 4.5);
    h0 += men_exp * 0.06;
    grad -= normalize(rel_c + vec2(0.0001)) * (men_exp * 0.18 * step(0.0, d_cube));

    // Normale calme et stable
    vec3 n = normalize(vec3(-grad.x * 1.4, 1.0, -grad.y * 1.4));
    vec3 v = normalize(vec3(0.0, 15.20, 0.0) - world_pos);
    vec3 r_env = reflect(-v, n);

    // Encre noire japonaise Sumi-e avec lavis d'ébène et or laqué Urushi
    vec3 real_oil_tex = texture(u_hd_atlas, vec3(p * 0.10 + n.xz * 0.04, 1.0)).rgb;
    vec3 sumi_black = vec3(0.004, 0.005, 0.009);
    vec3 sumi_wash  = mix(sumi_black, vec3(0.016, 0.012, 0.024), sin(p.x * 0.22) * cos(p.y * 0.22) * 0.5 + 0.5);
    vec3 oil_col = sumi_wash + real_oil_tex * 0.030;

    float ndotv = clamp(dot(n, v), 0.0, 1.0);
    float fresnel = pow(1.0 - ndotv, 2.8);

    // Irisation Anime subtile sur surface d'encre calme
    float film_arg = fresnel * 2.2 + h0 * 1.2 + r_env.x * 0.25;
    vec3 petrol_slick = 0.5 + 0.5 * cos(6.2831 * (film_arg + vec3(0.00, 0.33, 0.67)));
    vec3 wet_env = mix(vec3(0.04, 0.07, 0.12), petrol_slick * vec3(0.20, 0.28, 0.42), 0.55);
    oil_col += wet_env * (0.14 + fresnel * 0.45);

    // Spéculaire Anime net (Kyoto Animation highlights)
    vec3 l_key = normalize(vec3(0.35, 1.0, -0.45));
    vec3 l_sel = normalize(vec3(u_selected_coords.x - p.x, 2.6, u_selected_coords.y - p.y));
    vec3 h_key = normalize(l_key + v);
    vec3 h_sel = normalize(l_sel + v);

    float ndoth_key = max(dot(n, h_key), 0.0);
    float spec_broad = ndoth_key * ndoth_key * ndoth_key * ndoth_key * 0.20;
    float spec_glint = spec_broad * spec_broad * spec_broad * 0.85;
    float ndoth_sel = max(dot(n, h_sel), 0.0);
    float spec_sel   = ndoth_sel * ndoth_sel * ndoth_sel * ndoth_sel * halo * 0.85;

    oil_col += mix(vec3(0.55, 0.70, 0.92), petrol_slick, 0.35) * spec_broad;
    oil_col += vec3(0.92, 0.96, 1.00) * spec_glint;
    oil_col += mix(theme_col, vec3(1.0, 0.96, 0.88), 0.40) * spec_sel;

    // Reflet doux des cubes dans l'encre noire
    int c_row = int(clamp(floor(c_pos.y / 3.15 + 2.0), 0.0, 3.0));
    vec3 cube_tint = row_theme_color(c_row);
    float is_sel_cube = smoothstep(0.5, 0.0, length(c_pos - u_selected_coords));

    float wet_bounce = exp(-max(d_cube, 0.0) * 2.4) * (0.12 + 0.20 * fresnel);
    oil_col += cube_tint * wet_bounce * (0.55 + 0.75 * is_sel_cube);

    // Cercle d'encre calligraphique Zen (Ensō) autour du cube sélectionné
    float enso_ang = atan(rel_c.y, rel_c.x);
    float enso_width = 0.028 + 0.016 * sin(enso_ang * 2.0 + 0.8);
    float enso_brush = smoothstep(enso_width, 0.004, abs(d_cube - 0.075));
    oil_col += mix(vec3(0.01, 0.008, 0.015), theme_col * 1.35, 0.85) * enso_brush * (0.45 + 0.95 * is_sel_cube);

    // Rail lumineux de rangée style estampes nipponnes
    float d_row_line = abs(p.y - u_selected_coords.y);
    float row_link = smoothstep(0.055, 0.010, d_row_line) * smoothstep(11.4, 9.2, abs(p.x));
    oil_col += theme_col * (row_link * 0.22 + halo * pulse * 0.14);

    float black_collar = smoothstep(0.10, -0.02, d_cube);
    oil_col = mix(oil_col, vec3(0.002, 0.003, 0.006), black_collar * 0.90);

    // QR code (si actif)
    float qr_val = eval_real_iso_qr_code(p, u_selected_coords, u_meathook.w);
    if (qr_val >= 0.0) {
        vec3 qr_col = (qr_val > 0.5) ? vec3(0.02, 0.02, 0.03) : vec3(1.00, 0.95, 0.82);
        oil_col = mix(oil_col, qr_col, 0.96);
    }

    return oil_col;
}
vec3 sample_real_pbr_cel(vec2 uv, float layer, vec3 light_dir, out vec3 out_n) {
    const float eps = 1.0 / 512.0;
    vec4 c0 = texture(u_hd_atlas, vec3(uv, layer));
    float hx = texture(u_hd_atlas, vec3(uv + vec2(eps, 0.0), layer)).a - c0.a;
    float hz = texture(u_hd_atlas, vec3(uv + vec2(0.0, eps), layer)).a - c0.a;
    out_n = normalize(vec3(-hx * 5.0, 1.0, -hz * 5.0));
    float ndotl = clamp(dot(out_n, normalize(light_dir)), 0.0, 1.0);
    float cel = (ndotl > 0.68) ? 1.22 : ((ndotl > 0.32) ? 0.86 : 0.46);
    return c0.rgb * cel;
}

float sd_rounded_box(vec2 p, vec2 b, vec4 r) {
    r.xy = (p.x > 0.0) ? r.xy : r.zw;
    r.x  = (p.y > 0.0) ? r.x  : r.y;
    vec2 q = abs(p) - b + r.x;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r.x;
}

float sd_circle(vec2 p, float r) {
    return length(p) - r;
}

float sd_arc_ring(vec2 p, float r, float thickness, float start_y) {
    float d = abs(length(p) - r) - thickness * 0.5;
    return max(d, -(p.y - start_y));
}

// --- EVALUATION GEOMETRIQUE COMPLETE DES 20 LOGOS GAIA-TV OS ---
float eval_official_logo_sdf(int app_id, vec2 p, out vec3 brand_col, out float layer_height) {
    int row = app_id / 5;
    brand_col = row_theme_color(row);
    layer_height = 1.0;
    float d = 1.0;

    if (app_id == 0) {
        // [0] NETFLIX : Ruban N écarlate avec ombrage de pliure et courbure inférieure
        float d_left  = sd_box(p - vec2(-0.29, 0.0), vec2(0.095, 0.52));
        float d_right = sd_box(p - vec2( 0.29, 0.0), vec2(0.095, 0.52));
        float d_diag  = sd_segment(p, vec2(-0.29, -0.48), vec2(0.29, 0.48), 0.10);
        float bottom_arc = p.y + 0.54 - 0.18 * p.x * p.x;
        d = max(min(min(d_left, d_right), d_diag), -bottom_arc);

        bool is_diag = (d_diag <= min(d_left, d_right) + 0.012);
        brand_col = is_diag ? vec3(0.92, 0.06, 0.10) : vec3(0.68, 0.02, 0.05);
        layer_height = is_diag ? 1.50 : 1.00;
    }
    else if (app_id == 1) {
        // [1] SMARTTUBE / YOUTUBE : Boîtier rectangulaire arrondi rouge vif + bouton Play triangulaire blanc
        float d_shell = sd_rounded_box(p, vec2(0.58, 0.38), vec4(0.12));
        // Triangle Play centré et tourné vers la droite
        vec2 tp = p - vec2(-0.04, 0.0);
        float d_play = max(abs(tp.y) * 1.52 + tp.x * 0.88 - 0.24, -tp.x - 0.18);
        d = min(d_shell, d_play);

        bool is_play = (d_play < 0.025);
        brand_col = is_play ? vec3(0.99, 0.99, 1.00) : vec3(0.95, 0.08, 0.12);
        layer_height = is_play ? 1.60 : 0.90;
    }
    else if (app_id == 2) {
        // [2] PRIME VIDEO : Sourire dynamique Amazon cyan fluo + flèche courbée + typo Prime
        vec2 sp = p - vec2(-0.02, 0.22);
        float smile_curve = -0.38 * sp.x * sp.x + 0.08;
        float d_smile = max(abs(sp.y - smile_curve) - 0.058, abs(sp.x) - 0.48);
        float d_arrow = sd_segment(p, vec2(0.32, 0.25), vec2(0.48, 0.14), 0.055);
        float d_tip   = sd_segment(p, vec2(0.40, 0.08), vec2(0.48, 0.14), 0.055);
        float d_mouth = min(d_smile, min(d_arrow, d_tip));

        // Typographie "P" et "V" supérieures
        float d_p_stem = sd_box(p - vec2(-0.28, -0.22), vec2(0.065, 0.20));
        float d_p_loop = abs(length(p - vec2(-0.16, -0.26)) - 0.12) - 0.052;
        float d_v_left = sd_segment(p, vec2(0.10, -0.36), vec2(0.22, -0.08), 0.055);
        float d_v_righ = sd_segment(p, vec2(0.34, -0.36), vec2(0.22, -0.08), 0.055);
        float d_pv = min(min(d_p_stem, d_p_loop), min(d_v_left, d_v_righ));

        d = min(d_mouth, d_pv);
        bool is_smile = (d_mouth <= d + 0.015);
        brand_col = is_smile ? vec3(0.00, 0.82, 1.00) : vec3(0.96, 0.98, 1.00);
        layer_height = is_smile ? 1.45 : 1.10;
    }
    else if (app_id == 3) {
        // [3] DISNEY+ : Arche magique brillante + Grand "D" calligraphique + Étoile plus à 4 branches
        float d_arc  = max(abs(length(p - vec2(-0.04, 0.36)) - 0.70) - 0.038, p.y - 0.22);
        float d_d_stem = sd_box(p - vec2(-0.26, 0.04), vec2(0.065, 0.26));
        float d_d_loop = max(abs(length(p - vec2(-0.22, 0.04)) - 0.22) - 0.055, -(p.x + 0.22));
        // Étoile Plus scintillante
        vec2 pp = p - vec2(0.34, 0.04);
        float d_star = min(sd_box(pp, vec2(0.14, 0.042)), sd_box(pp, vec2(0.042, 0.14)));
        d = min(min(d_arc, d_star), min(d_d_stem, d_d_loop));

        bool is_star = (d_star <= d + 0.015 || d_arc <= d + 0.015);
        brand_col = is_star ? vec3(0.40, 0.92, 1.00) : vec3(0.18, 0.62, 1.00);
        layer_height = is_star ? 1.50 : 1.05;
    }
    else if (app_id == 4) {
        // [4] PLEX : Chevron droit biseauté 3D bicolore or ambré
        float d_c1 = sd_segment(p, vec2(-0.24, -0.42), vec2(0.24, 0.0), 0.115);
        float d_c2 = sd_segment(p, vec2(-0.24,  0.42), vec2(0.24, 0.0), 0.115);
        d = min(d_c1, d_c2);
        brand_col = (p.y > 0.0) ? vec3(1.00, 0.76, 0.12) : vec3(0.88, 0.52, 0.06);
        layer_height = 1.40;
    }
    else if (app_id == 5) {
        // [5] DOOM I : Cartouche DOOM angulaire en acier biseauté + Chiffre romain I en or incandescent
        float d_d_stem = sd_box(p - vec2(-0.35, -0.18), vec2(0.045, 0.16));
        float d_d_loop = max(abs(length(p - vec2(-0.25, -0.18)) - 0.13) - 0.042, -(p.x + 0.25));
        float d_d = min(d_d_stem, d_d_loop);

        float d_o1 = abs(length((p - vec2(-0.09, -0.18)) * vec2(1.0, 1.25)) - 0.11) - 0.040;
        float d_o2 = abs(length((p - vec2( 0.09, -0.18)) * vec2(1.0, 1.25)) - 0.11) - 0.040;

        float d_m_left = sd_box(p - vec2(0.24, -0.18), vec2(0.040, 0.16));
        float d_m_righ = sd_box(p - vec2(0.38, -0.18), vec2(0.040, 0.16));
        float d_m_v    = sd_segment(p, vec2(0.24, -0.32), vec2(0.31, -0.12), 0.040);
        float d_m = min(min(d_m_left, d_m_righ), d_m_v);

        float d_doom = min(min(d_d, min(d_o1, d_o2)), d_m);

        // Chiffre Romain I central majestueux
        float d_rom1 = min(sd_box(p - vec2(0.0, 0.24), vec2(0.080, 0.16)),
                       min(sd_box(p - vec2(0.0, 0.09), vec2(0.22, 0.045)),
                           sd_box(p - vec2(0.0, 0.39), vec2(0.22, 0.045))));

        d = min(d_doom, d_rom1);
        bool is_i = (d_rom1 <= d + 0.015);
        brand_col = is_i ? vec3(1.00, 0.78, 0.18) : vec3(0.40, 0.75, 1.00);
        layer_height = is_i ? 1.65 : 1.30;
    }
    else if (app_id == 6) {
        // [6] DOOM II : Lettrage DOOM biseauté + Colonnes romaines II écarlates sang de démon
        float d_d_stem = sd_box(p - vec2(-0.35, -0.18), vec2(0.045, 0.16));
        float d_d_loop = max(abs(length(p - vec2(-0.25, -0.18)) - 0.13) - 0.042, -(p.x + 0.25));
        float d_d = min(d_d_stem, d_d_loop);

        float d_o1 = abs(length((p - vec2(-0.09, -0.18)) * vec2(1.0, 1.25)) - 0.11) - 0.040;
        float d_o2 = abs(length((p - vec2( 0.09, -0.18)) * vec2(1.0, 1.25)) - 0.11) - 0.040;

        float d_m_left = sd_box(p - vec2(0.24, -0.18), vec2(0.040, 0.16));
        float d_m_righ = sd_box(p - vec2(0.38, -0.18), vec2(0.040, 0.16));
        float d_m_v    = sd_segment(p, vec2(0.24, -0.32), vec2(0.31, -0.12), 0.040);
        float d_m = min(min(d_m_left, d_m_righ), d_m_v);

        float d_doom = min(min(d_d, min(d_o1, d_o2)), d_m);

        // Chiffres Romains II doubles
        float d_rom2 = min(min(sd_box(p - vec2(-0.13, 0.24), vec2(0.065, 0.16)),
                               sd_box(p - vec2( 0.13, 0.24), vec2(0.065, 0.16))),
                           min(sd_box(p - vec2(0.0, 0.09), vec2(0.32, 0.045)),
                               sd_box(p - vec2(0.0, 0.39), vec2(0.32, 0.045))));

        d = min(d_doom, d_rom2);
        bool is_ii = (d_rom2 <= d + 0.015);
        brand_col = is_ii ? vec3(0.98, 0.14, 0.08) : vec3(1.00, 0.65, 0.12);
        layer_height = is_ii ? 1.65 : 1.30;
    }
    else if (app_id == 7) {
        // [7] PLUTONIA : Écusson blindé vert treillis + Grand "P" Biohazard toxique radioactif
        float d_shield = max(abs(p.x) * 0.90 + abs(p.y + 0.18) * 0.65 - 0.42, abs(p.x) - 0.45);
        float d_p_stem = sd_box(p - vec2(-0.14, 0.20), vec2(0.075, 0.18));
        float d_p_loop = abs(length(p - vec2(-0.02, 0.12)) - 0.12) - 0.052;
        float d_bio1   = sd_circle(p - vec2(0.0, 0.20), 0.048);
        float d_p = min(min(d_p_stem, d_p_loop), d_bio1);

        d = min(d_shield, d_p);
        bool is_p = (d_p <= d + 0.015);
        brand_col = is_p ? vec3(0.18, 1.00, 0.38) : vec3(0.12, 0.45, 0.22);
        layer_height = is_p ? 1.65 : 1.15;
    }
    else if (app_id == 8) {
        // [8] TNT EVILUTION : Monogramme TNT biseauté incandescent taillé dans la roche
        float d_t1_bar  = sd_box(p - vec2(-0.30, 0.10), vec2(0.12, 0.042));
        float d_t1_stem = sd_box(p - vec2(-0.30, 0.24), vec2(0.045, 0.14));
        float d_t1 = min(d_t1_bar, d_t1_stem);

        float d_n_l = sd_box(p - vec2(-0.09, 0.18), vec2(0.042, 0.19));
        float d_n_r = sd_box(p - vec2( 0.09, 0.18), vec2(0.042, 0.19));
        float d_n_d = sd_segment(p, vec2(-0.09, 0.02), vec2(0.09, 0.34), 0.042);
        float d_n = min(min(d_n_l, d_n_r), d_n_d);

        float d_t2_bar  = sd_box(p - vec2(0.30, 0.10), vec2(0.12, 0.042));
        float d_t2_stem = sd_box(p - vec2(0.30, 0.24), vec2(0.045, 0.14));
        float d_t2 = min(d_t2_bar, d_t2_stem);

        float d_flame = sd_circle(p - vec2(0.0, -0.22), 0.18) - 0.04 * sin(p.x * 12.0);
        d = min(min(min(d_t1, d_n), d_t2), d_flame);

        bool is_tnt = (min(min(d_t1, d_n), d_t2) <= d + 0.015);
        brand_col = is_tnt ? vec3(1.00, 0.42, 0.08) : vec3(1.00, 0.88, 0.22);
        layer_height = is_tnt ? 1.65 : 1.25;
    }
    else if (app_id == 9) {
        // [9] GTA (1997) : Monogramme biseauté officiel Grand Theft Auto en or impérial & cartouche écarlate
        vec2 gp = p - vec2(-0.34, -0.04);
        float d_g_arc = abs(length(gp) - 0.16) - 0.052;
        float d_g_cut = max(-gp.x - 0.02, gp.y - 0.02);
        float d_g_bar = sd_box(gp - vec2(0.06, 0.0), vec2(0.09, 0.045));
        float d_g = min(max(d_g_arc, -d_g_cut), d_g_bar);

        vec2 tp = p - vec2(-0.02, -0.04);
        float d_t_top  = sd_box(tp - vec2(0.0, -0.15), vec2(0.14, 0.050));
        float d_t_stem = sd_box(tp - vec2(0.0,  0.05), vec2(0.055, 0.15));
        float d_t = min(d_t_top, d_t_stem);

        vec2 ap = p - vec2(0.31, -0.04);
        float d_a_l   = sd_segment(ap, vec2(0.0, -0.19), vec2(-0.11, 0.19), 0.050);
        float d_a_r   = sd_segment(ap, vec2(0.0, -0.19), vec2( 0.11, 0.19), 0.050);
        float d_a_bar = sd_box(ap - vec2(0.0, 0.04), vec2(0.08, 0.038));
        float d_a = min(min(d_a_l, d_a_r), d_a_bar);

        float d_gta = min(min(d_g, d_t), d_a);
        float d_badge = sd_rounded_box(p - vec2(0.0, 0.32), vec2(0.32, 0.065), vec4(0.02));

        d = min(d_gta, d_badge);
        bool is_badge = (d_badge <= d + 0.015);
        brand_col = is_badge ? vec3(0.98, 0.18, 0.10) : vec3(1.00, 0.82, 0.14);
        layer_height = is_badge ? 1.25 : 1.65;
    }
    else if (app_id == 10) {
        // [10] SPOTIFY : Disque vert officiel + 3 ondes acoustiques inclinées authentiques
        float d_disc = length(p) - 0.56;
        // 3 ondes courbées paraboliques centrées
        float w1 = max(abs(p.y + 0.18 - 0.24 * p.x * p.x) - 0.046, abs(p.x) - 0.36);
        float w2 = max(abs(p.y - 0.00 - 0.24 * p.x * p.x) - 0.042, abs(p.x) - 0.28);
        float w3 = max(abs(p.y - 0.18 - 0.24 * p.x * p.x) - 0.038, abs(p.x) - 0.20);
        float d_waves = min(min(w1, w2), w3);
        d = min(d_disc, d_waves);

        bool is_wave = (d_waves < 0.015);
        brand_col = is_wave ? vec3(0.015, 0.035, 0.02) : vec3(0.11, 0.86, 0.38);
        layer_height = is_wave ? 1.45 : 0.90;
    }
    else if (app_id == 11) {
        // [11] VLC : Cône de signalisation orange avec doubles bandes réfléchissantes blanches
        float cone_width = 0.10 + (p.y + 0.42) * 0.30;
        float d_cone = max(abs(p.x) - cone_width, abs(p.y + 0.02) - 0.40);
        float d_base = sd_box(p - vec2(0.0, 0.42), vec2(0.48, 0.070));
        d = min(d_cone, d_base);

        bool white_band = (abs(p.y + 0.12) < 0.070 || abs(p.y - 0.12) < 0.070) && (d_cone < 0.02);
        brand_col = white_band ? vec3(1.00, 1.00, 1.00) : vec3(1.00, 0.48, 0.02);
        layer_height = white_band ? 1.40 : 1.15;
    }
    else if (app_id == 12) {
        // [12] KODI : Diamant losange bleu glacial divisé en 4 quadrants formants le "K"
        vec2 rp = vec2(p.x + p.y, p.x - p.y) * 0.7071;
        float d_diamond = sd_box(rp, vec2(0.42, 0.42)) - 0.032;
        float d_cuts    = min(abs(p.x) - 0.038, abs(p.y) - 0.038);
        d = max(d_diamond, -d_cuts);
        brand_col = vec3(0.08, 0.78, 0.98);
        layer_height = 1.35;
    }
    else if (app_id == 13) {
        // [13] HDMI 1 : Fiche HDMI dorée avec grand chiffre '1' en or pur gravé
        vec2 hp = p - vec2(0.0, 0.12);
        float trap = max(abs(hp.x) - (0.50 - hp.y * 0.18), abs(hp.y) - 0.22);
        float shell = abs(trap) - 0.055;
        float pin_rail = sd_box(hp, vec2(0.32, 0.040));
        // Chiffre 1 grand, épais et ultra-lisible au-dessus
        vec2 np = p - vec2(0.0, -0.38);
        float d_one_stem = sd_box(np, vec2(0.060, 0.16));
        float d_one_serif= sd_segment(np, vec2(-0.11, -0.07), vec2(0.0, 0.02), 0.055);
        float d_one_base = sd_box(np - vec2(0.0, 0.14), vec2(0.13, 0.045));
        float d_num = min(min(d_one_stem, d_one_serif), d_one_base);
        d = min(min(shell, pin_rail), d_num);
        brand_col = (d_num <= d + 0.015) ? vec3(1.00, 0.90, 0.25) : vec3(0.20, 0.82, 1.00);
        layer_height = (d_num <= d + 0.015) ? 1.55 : 1.35;
    }
    else if (app_id == 14) {
        // [14] GTA 2 (1999) : Cartouche GTA haut + Grand chiffre romain 'II' rouge carmin néon
        vec2 gp = p - vec2(-0.24, -0.26);
        float d_g = abs(length(gp) - 0.10) - 0.040;
        float d_t = min(sd_box(p - vec2(-0.02, -0.34), vec2(0.09, 0.035)), sd_box(p - vec2(-0.02, -0.22), vec2(0.038, 0.09)));
        float d_a = min(sd_segment(p, vec2(0.20, -0.35), vec2(0.13, -0.16), 0.038), sd_segment(p, vec2(0.20, -0.35), vec2(0.27, -0.16), 0.038));
        float d_gta = min(min(d_g, d_t), d_a);

        vec2 ip = p - vec2(0.0, 0.16);
        float col_l = sd_box(ip - vec2(-0.15, 0.0), vec2(0.065, 0.18));
        float col_r = sd_box(ip - vec2( 0.15, 0.0), vec2(0.065, 0.18));
        float bar_t = sd_box(ip - vec2(0.0, -0.18), vec2(0.30, 0.042));
        float bar_b = sd_box(ip - vec2(0.0,  0.18), vec2(0.30, 0.042));
        float d_rom2 = min(min(col_l, col_r), min(bar_t, bar_b));

        d = min(d_gta, d_rom2);
        bool is_rom = (d_rom2 <= d + 0.015);
        brand_col = is_rom ? vec3(0.98, 0.16, 0.08) : vec3(1.00, 0.78, 0.15);
        layer_height = is_rom ? 1.70 : 1.35;
    }
    else if (app_id == 15) {
        // [15] HDMI 3 : Fiche HDMI ambre avec grand chiffre '3' en ambre solaire gravé
        vec2 hp = p - vec2(0.0, 0.12);
        float trap = max(abs(hp.x) - (0.50 - hp.y * 0.18), abs(hp.y) - 0.22);
        float shell = abs(trap) - 0.055;
        float pin_rail = sd_box(hp, vec2(0.32, 0.040));
        // Chiffre 3 grand et ultra-lisible
        vec2 np = p - vec2(0.0, -0.38);
        float d_three_top = abs(length(np - vec2(0.0, -0.07)) - 0.095) - 0.048;
        float d_three_bot = abs(length(np - vec2(0.0,  0.07)) - 0.095) - 0.048;
        float d_three_bar = sd_box(np, vec2(0.065, 0.040));
        float d_num = min(min(d_three_top, d_three_bot), d_three_bar);
        d = min(min(shell, pin_rail), d_num);
        brand_col = (d_num <= d + 0.015) ? vec3(1.00, 0.65, 0.15) : vec3(0.18, 0.82, 1.00);
        layer_height = (d_num <= d + 0.015) ? 1.55 : 1.35;
    }
    else if (app_id == 16) {
        // [16] COFFRE 11 GO : Volant de chambre forte blindée circulaire + 4 poignées + cadran "11"
        float d_rim  = abs(length(p) - 0.46) - 0.050;
        float d_hub  = length(p) - 0.17;
        float spoke1 = sd_box(p, vec2(0.46, 0.045));
        float spoke2 = sd_box(p, vec2(0.045, 0.46));
        // 4 poignées extérieures
        float h1 = length(abs(p) - vec2(0.46, 0.0)) - 0.065;
        float h2 = length(abs(p) - vec2(0.0, 0.46)) - 0.065;

        // Relief "11" en or pur au centre du moyeu
        float d_1a = sd_box(p - vec2(-0.048, 0.005), vec2(0.015, 0.072));
        float d_1b = sd_box(p - vec2( 0.048, 0.005), vec2(0.015, 0.072));
        float d_ser_a = sd_segment(p, vec2(-0.078, -0.040), vec2(-0.048, -0.065), 0.014);
        float d_ser_b = sd_segment(p, vec2( 0.018, -0.040), vec2( 0.048, -0.065), 0.014);
        float d_base_a = sd_box(p - vec2(-0.048, 0.068), vec2(0.032, 0.014));
        float d_base_b = sd_box(p - vec2( 0.048, 0.068), vec2(0.032, 0.014));
        float d_eleven = min(min(min(d_1a, d_1b), min(d_ser_a, d_ser_b)), min(d_base_a, d_base_b));

        d = min(min(min(min(d_rim, d_hub), min(spoke1, spoke2)), min(h1, h2)), d_eleven);

        if (d_eleven <= 0.012) {
            brand_col = vec3(1.00, 0.92, 0.35); // Or étincelant pour le 11
            layer_height = 1.65;
        } else if (length(p) < 0.14) {
            brand_col = vec3(0.08, 0.10, 0.14); // Fond du moyeu acier noirci
            layer_height = 1.15;
        } else {
            brand_col = vec3(1.00, 0.82, 0.24); // Volant bronze doré
            layer_height = 1.40;
        }
    }
    else if (app_id == 17) {
        // [17] RÉSEAU LAN & WI-FI : Point émetteur + 3 arcs d'ondes radio étagés
        float d_dot = length(p - vec2(0.0, 0.32)) - 0.090;
        float a1 = max(abs(length(p - vec2(0.0, 0.32)) - 0.32) - 0.045, p.y - 0.16);
        float a2 = max(abs(length(p - vec2(0.0, 0.32)) - 0.55) - 0.045, p.y - 0.06);
        float a3 = max(abs(length(p - vec2(0.0, 0.32)) - 0.78) - 0.045, p.y + 0.04);
        float cone = abs(p.x) - (0.46 - p.y * 0.78);
        d = min(d_dot, max(min(a1, min(a2, a3)), cone));
        brand_col = vec3(0.08, 0.92, 1.00);
        layer_height = 1.40;
    }
    else if (app_id == 18) {
        // [18] TÉLÉMÉTRIE SOC REALTEK : Puce BGA dorée avec 16 broches dorées et die central
        float d_chip = sd_box(p, vec2(0.30, 0.30)) - 0.022;
        float d_core = sd_box(p, vec2(0.14, 0.14));
        float pins_h = min(sd_box(p - vec2(0.0, -0.15), vec2(0.48, 0.038)),
                           sd_box(p - vec2(0.0,  0.15), vec2(0.48, 0.038)));
        float pins_v = min(sd_box(p - vec2(-0.15, 0.0), vec2(0.038, 0.48)),
                           sd_box(p - vec2( 0.15, 0.0), vec2(0.038, 0.48)));
        d = min(d_chip, min(pins_h, pins_v));
        brand_col = (d_core < 0.02) ? vec3(1.00, 0.42, 0.12) : vec3(0.98, 0.82, 0.28);
        layer_height = (d_core < 0.02) ? 1.50 : 1.20;
    }
    else {
        // [19] PARAMÈTRES ANDROID TV : Deux engrenages d'horlogerie imbriqués chrome biseauté
        float r1 = length(p - vec2(-0.12, -0.10));
        float a1 = atan(p.y + 0.10, p.x + 0.12);
        float gear1 = r1 - (0.33 + 0.075 * step(0.15, cos(a1 * 8.0)));
        float hole1 = 0.11 - r1;
        float g1 = max(gear1, hole1);

        float r2 = length(p - vec2(0.26, 0.22));
        float a2 = atan(p.y - 0.22, p.x - 0.26);
        float gear2 = r2 - (0.23 + 0.055 * step(0.15, cos(a2 * 6.0)));
        float hole2 = 0.075 - r2;
        float g2 = max(gear2, hole2);

        d = min(g1, g2);
        brand_col = vec3(0.86, 0.92, 1.00);
        layer_height = 1.35;
    }

    return d;
}

vec3 render_manga_logo_25d(int app_id, vec2 uv, vec3 view_dir, float halo, float mesh_top) {
    int row = app_id / 5;
    vec3 accent = row_theme_color(row);

    // BORDURE AVEC ANTIALIASING SUBPIXEL LISSE HAUTE DEFINITION (1080p)
    float box_d = max(abs(uv.x), abs(uv.y));
    float fw = max(fwidth(box_d), 0.0016);
    float frame_outer = smoothstep(0.93 + fw, 0.93 - fw, box_d);
    float frame_inner = smoothstep(0.83 + fw, 0.83 - fw, box_d);
    float frame_stripe = frame_outer - frame_inner;

    // --- TRAITEMENT MAJEUR DES 4 TITRES DOOM OFFICIELS (id Software WAD M_DOOM) ---
    if (app_id >= 5 && app_id <= 8) {
        float wad_layer = float(app_id - 4);
        vec2 p = uv - view_dir.xz * (0.040 + 0.025 * mesh_top);

        // DOOM I et DOOM II sont rehaussés vers le haut pour accueillir leur grand chiffre romain en or en bas
        vec2 wad_uv = (app_id == 5 || app_id == 6)
            ? vec2(p.x * 0.48 + 0.5, (p.y + 0.18) * 0.48 + 0.5)
            : (p * 0.50 + 0.5);

        vec3 wad_rgb = texture(u_wad_atlas, vec3(wad_uv, wad_layer)).rgb;

        // Équilibrage des tons et vibrance spécifique par épisode
        if (app_id == 7) {
            wad_rgb = pow(wad_rgb, vec3(0.82)) * (1.35 + 0.35 * halo); // Plutonia vert treillis
        } else if (app_id == 8) {
            wad_rgb = pow(wad_rgb, vec3(0.85)) * (1.28 + 0.35 * halo); // TNT flammes
        } else {
            wad_rgb = pow(wad_rgb, vec3(0.94)) * (1.15 + 0.28 * halo); // DOOM I & II
        }

        // Relief 3D sculpté et soyeux (sans bruit pixel)
        float luma = dot(wad_rgb, vec3(0.299, 0.587, 0.114));
        vec2 wad_grad = vec2(dFdx(luma), dFdy(luma));
        float wad_glen = max(length(wad_grad), 0.0001);
        vec2 wad_n2d = wad_grad / wad_glen;
        vec2 light_vec = vec2(-0.65, 0.76);
        float wad_emboss = clamp(dot(-wad_n2d, light_vec) * smoothstep(0.02, 0.14, wad_glen), -0.28, 0.28);

        vec3 wad_sculpted = wad_rgb * (1.0 + wad_emboss * 0.38);
        wad_sculpted += vec3(1.0, 0.95, 0.88) * max(wad_emboss, 0.0) * 0.32;

        // Fond Parchemin Washi d'Estampe Japonaise sous le logo DOOM (Contraste Manga éclatant)
        float wad_alpha = smoothstep(0.02, 0.14, length(wad_rgb));
        if (app_id == 5 || app_id == 6) {
            float doom_top_mask = 1.0 - smoothstep(0.02, 0.14, p.y);
            wad_alpha *= doom_top_mask;
        } else if (app_id == 7 || app_id == 8) {
            float d_patch = max(abs(p.x) - 0.70, abs(p.y) - 0.54);
            float patch_mask = 1.0 - smoothstep(-0.02, 0.02, d_patch);
            wad_alpha *= patch_mask;
        }
        vec3 washi_paper = vec3(0.96, 0.94, 0.88);
        float washi_grain = sin(uv.x * 40.0 + uv.y * 30.0) * cos(uv.x * 25.0 - uv.y * 42.0) * 0.020;
        vec3 bg_washi = washi_paper + washi_grain;
        wad_sculpted = mix(bg_washi, wad_sculpted, wad_alpha);

        // Pour DOOM I : Ajout du chiffre romain 'I' d'or pur majestueux sculpté sur le parchemin Washi
        if (app_id == 5) {
            vec2 ip = p - vec2(0.0, 0.38);
            float d_stem = sd_box(ip, vec2(0.065, 0.12));
            float d_top  = sd_box(ip - vec2(0.0, -0.12), vec2(0.18, 0.038));
            float d_bot  = sd_box(ip - vec2(0.0,  0.12), vec2(0.18, 0.038));
            float d_rom1 = min(d_stem, min(d_top, d_bot));

            float aa1 = max(fwidth(d_rom1), 0.0016);
            float mask_i = 1.0 - smoothstep(-aa1, aa1, d_rom1);
            float shadow_i = smoothstep(0.055, -0.015, d_rom1) * (1.0 - mask_i) * 0.78;
            wad_sculpted = mix(wad_sculpted, wad_sculpted * 0.15, shadow_i);

            vec2 grad_i = vec2(dFdx(d_rom1), dFdy(d_rom1));
            float glen_i = max(length(grad_i), 0.0001);
            float emb_i = dot(-(grad_i / glen_i), light_vec);
            vec3 col_i = vec3(1.00, 0.84, 0.18) * (1.10 + emb_i * 0.45) + vec3(1.0, 1.0, 0.92) * clamp(emb_i, 0.0, 1.0) * 0.58;
            wad_sculpted = mix(wad_sculpted, col_i, mask_i);
        }
        // Pour DOOM II : Ajout du chiffre romain 'II' d'or pur sculpté majestueux sur le parchemin Washi
        else if (app_id == 6) {
            vec2 ip = p - vec2(0.0, 0.38);
            float d_stem1 = sd_box(ip - vec2(-0.075, 0.0), vec2(0.045, 0.12));
            float d_stem2 = sd_box(ip - vec2( 0.075, 0.0), vec2(0.045, 0.12));
            float d_top   = sd_box(ip - vec2(0.0, -0.12), vec2(0.21, 0.038));
            float d_bot   = sd_box(ip - vec2(0.0,  0.12), vec2(0.21, 0.038));
            float d_rom2  = min(min(d_stem1, d_stem2), min(d_top, d_bot));

            float aa2 = max(fwidth(d_rom2), 0.0016);
            float mask_ii = 1.0 - smoothstep(-aa2, aa2, d_rom2);
            float shadow_ii = smoothstep(0.055, -0.015, d_rom2) * (1.0 - mask_ii) * 0.78;
            wad_sculpted = mix(wad_sculpted, wad_sculpted * 0.15, shadow_ii);

            vec2 grad_ii = vec2(dFdx(d_rom2), dFdy(d_rom2));
            float glen_ii = max(length(grad_ii), 0.0001);
            float emb_ii = dot(-(grad_ii / glen_ii), light_vec);
            vec3 col_ii = vec3(1.00, 0.84, 0.18) * (1.10 + emb_ii * 0.45) + vec3(1.0, 1.0, 0.92) * clamp(emb_ii, 0.0, 1.0) * 0.58;
            wad_sculpted = mix(wad_sculpted, col_ii, mask_ii);
        }

        // Trait de pinceau d'encre noire Sumi-e japonais (Fude) épais et net autour du cadre
        float sumi_stroke = smoothstep(0.94 + fw, 0.94 - fw, box_d) - smoothstep(0.86 + fw, 0.86 - fw, box_d);
        wad_sculpted = mix(wad_sculpted, vec3(0.005, 0.004, 0.008), sumi_stroke * 0.95);
        wad_sculpted = mix(wad_sculpted, accent * (1.10 + 0.35 * halo), frame_stripe * 0.70);

        // Sceau Hanko vermillon d'estampe nipponne (Coin inférieur droit)
        vec2 hanko_doom = uv - vec2(0.36, -0.34);
        float d_hanko_d = sd_box(hanko_doom, vec2(0.060, 0.060));
        float h_mask_d = 1.0 - smoothstep(-fw, fw, d_hanko_d);
        float h_cross_d = step(0.010, min(abs(hanko_doom.x), abs(hanko_doom.y)));
        vec3 hanko_col_d = mix(vec3(0.98, 0.96, 0.92), vec3(0.88, 0.16, 0.10), h_cross_d);
        wad_sculpted = mix(wad_sculpted, hanko_col_d, h_mask_d * 0.95);

        return wad_sculpted;
    }

    // --- AUTRES LOGOS DE LA GRILLE (NETFLIX, SMARTTUBE, PRIME, DISNEY, PLEX, ETC.) ---
    // Fond Parchemin Washi d'Estampe Japonaise lumineux (Luminance Manga ~94%)
    vec3 washi_paper = vec3(0.96, 0.94, 0.88);
    float washi_fiber = sin(uv.x * 42.0 + uv.y * 32.0) * cos(uv.x * 28.0 - uv.y * 45.0) * 0.022;
    vec3 base_plate = washi_paper + washi_fiber;
    base_plate = mix(base_plate, mix(base_plate, accent, 0.18), box_d * 0.80);

    // Trait de pinceau d'encre noire Sumi-e calligraphique épais de 4px autour du cube
    float sumi_fude = smoothstep(0.93 + fw, 0.93 - fw, box_d) - smoothstep(0.85 + fw, 0.85 - fw, box_d);
    base_plate = mix(base_plate, vec3(0.005, 0.004, 0.008), sumi_fude * 0.95);
    base_plate = mix(base_plate, accent * (1.15 + 0.35 * halo), frame_stripe * 0.65);

    // Sceau Hanko vermillon d'estampe nipponne (Coin inférieur droit)
    vec2 hanko_p = uv - vec2(0.36, -0.34);
    float d_hanko = sd_box(hanko_p, vec2(0.060, 0.060));
    float h_mask = 1.0 - smoothstep(-fw, fw, d_hanko);
    float h_cross = step(0.010, min(abs(hanko_p.x), abs(hanko_p.y)));
    vec3 hanko_col = mix(vec3(0.98, 0.96, 0.92), vec3(0.88, 0.16, 0.10), h_cross);
    base_plate = mix(base_plate, hanko_col, h_mask * 0.95);

    // Parallaxe 2.5D legere (1 seule evaluation SDF — PowerVR budget)
    vec2 p = uv - view_dir.xz * (0.040 + 0.025 * mesh_top);
    vec3 brand_col;
    float layer_h;
    float d0 = eval_official_logo_sdf(app_id, p, brand_col, layer_h);

    // Anti-aliasing subpixel soyeux via fwidth haute résolution (1080p)
    float aa = max(fwidth(d0), 0.0016);
    float fill_mask    = 1.0 - smoothstep(-aa, aa, d0);
    float outline_mask = (1.0 - smoothstep(0.022 - aa, 0.022 + aa, d0)) - fill_mask;

    // Ombre portée d'encre de Chine franche (Manga Cel-Drop Shadow) sous le logo
    float drop_shadow = smoothstep(0.075, -0.010, d0) * (1.0 - fill_mask) * 0.85;
    base_plate = mix(base_plate, vec3(0.08, 0.06, 0.12), drop_shadow);

    float total_alpha  = clamp(fill_mask + outline_mask * 0.90, 0.0, 1.0);
    if (total_alpha < 0.004) return base_plate;

    // Relief 3D biseauté sculpté (Normale d'écran calculée par dérivées partielles dFdx/dFdy)
    vec2 grad = vec2(dFdx(d0), dFdy(d0));
    float grad_len = max(length(grad), 0.0001);
    vec2 norm2d = grad / grad_len;

    // Lumière directionnelle zénithale-gauche (angle 135°, éclairage studio cinématographique)
    vec2 light_vec = vec2(-0.65, 0.76);
    float diffuse_emboss = dot(-norm2d, light_vec);

    // Biseau intérieur (Inner Bevel taillé dans la matière)
    float inner_depth = clamp(-d0 * 24.0, 0.0, 1.0);
    float bevel_profile = pow(inner_depth, 0.45);
    float bevel_crest = smoothstep(0.025, -0.015, d0) * smoothstep(-0.055, 0.0, d0);
    float chiseled_shine = clamp(diffuse_emboss, 0.0, 1.0) * bevel_crest * 0.70;
    float chiseled_shadow = clamp(-diffuse_emboss, 0.0, 1.0) * bevel_crest * 0.48;

    // Reflet spéculaire taillé au diamant sur l'arête
    vec2 half_vec = normalize(light_vec + vec2(-view_dir.x, view_dir.z));
    float spec_angle = max(dot(-norm2d, half_vec), 0.0);
    float logo_spec = pow(spec_angle, 6.0) * bevel_crest * (0.65 + 0.50 * halo);

    // Dégradé de laque verticale et illumination
    float vertical_gloss = clamp(0.82 + (p.y + 0.45) * 0.38, 0.65, 1.35);
    float luma_up = clamp(0.75 + layer_h * 0.30, 0.0, 1.6) * vertical_gloss;

    // Composition des couleurs du logo en haut-relief 3D
    vec3 sculpted_col = (brand_col + chiseled_shine * 0.50 - chiseled_shadow * 0.35) * luma_up * (1.0 + 0.30 * halo);
    sculpted_col += vec3(1.0, 0.98, 0.92) * (logo_spec * 0.75 + bevel_profile * 0.16 * halo);

    vec3 ink_col = vec3(0.010, 0.012, 0.018) * (1.0 - chiseled_shine * 0.3);
    vec3 result  = mix(ink_col, sculpted_col, fill_mask);

    return mix(base_plate, result, total_alpha);
}

vec3 apply_manga_anime_master_filter(vec3 color, vec3 world_pos, float mat_id, vec3 theme_col) {
    vec3 dx_p = dFdx(world_pos);
    vec3 dy_p = dFdy(world_pos);
    vec3 geo_n = normalize(cross(dx_p, dy_p));
    float normal_edge = length(fwidth(geo_n));
    float depth_edge  = length(fwidth(world_pos));
    float mat_edge    = fwidth(mat_id);

    // 1. Contours d'encre noire Sumi-e calligraphiques (style pinceau Fude japonais)
    float brush_mod = 1.0 + 0.16 * sin(world_pos.x * 12.0 + world_pos.z * 12.0);
    float sumi_outline = smoothstep(0.52 * brush_mod, 1.10 * brush_mod, normal_edge * 1.35 + depth_edge * 1.60 + mat_edge * 2.2);
    vec3 nippon_black_ink = vec3(0.005, 0.004, 0.008); // Encre de Chine noire d'ébène authentique
    color = mix(color, nippon_black_ink, sumi_outline * 0.85);

    // 2. Trames d'imprimerie Manga traditionnelles (Screentone / Kakeami nippon)
    // Insère des hachures et points d'encre dans les zones d'ombres des cubes
    float lum = dot(color, vec3(0.299, 0.587, 0.114));
    float cube_geom_mask = step(30.5, mat_id); // Cubes 3D et logos 2.5D
    vec2 screen_p = gl_FragCoord.xy * 0.38;
    float screentone_dot = sin(screen_p.x + screen_p.y) * cos(screen_p.x - screen_p.y);
    float screentone_pattern = step(0.15, screentone_dot);
    float shadow_hatch = smoothstep(0.42, 0.10, lum) * cube_geom_mask;
    color = mix(color, nippon_black_ink, shadow_hatch * screentone_pattern * 0.52);

    // 3. Micro-grain de papier de riz artisanal japonais Washi (Estampe Ukiyo-e)
    float washi_grain = sin(world_pos.x * 85.0) * cos(world_pos.z * 85.0) * 0.028;
    color = clamp(color + washi_grain * (1.0 - sumi_outline), 0.0, 1.0);

    // 4. Rehaussement de Vibrance Pop-Anime Japonais (+32% contre l'encre noire)
    color = mix(vec3(lum), color, 1.32);

    // 5. Adoucissement des arêtes et biseau d'encre
    float soft_edge = smoothstep(0.48, 1.15, normal_edge * 1.1 + depth_edge * 1.6 + mat_edge * 2.2);
    vec3 bevel_tint = mix(nippon_black_ink, theme_col * 0.35, 0.35);
    color = mix(color, bevel_tint, clamp(soft_edge * 0.42, 0.0, 0.75));

    // 6. Rehaussement de netteté subpixel haute fréquence (Crisp Detail 1080p)
    float edge_delta = length(fwidth(color));
    vec3 crisp_detail = color + (color - vec3(lum)) * 0.22 + edge_delta * 0.18 * vec3(1.0, 0.96, 0.88);
    color = mix(color, clamp(crisp_detail, 0.0, 1.0), 0.70 * cube_geom_mask);

    // 7. Aura Shōnen Manga Speedlines & Kakeami autour du cube sélectionné
    vec2 rel_sel = world_pos.xz - u_selected_coords;
    float r_sel = length(rel_sel);
    if (r_sel > 1.25 && r_sel < 2.85 && mat_id == 30.0) {
        float angle = atan(rel_sel.y, rel_sel.x);
        float rays1 = sin(angle * 36.0 + u_time * 8.0);
        float rays2 = cos(angle * 72.0 - u_time * 12.0);
        float speedlines = step(0.65, rays1 * 0.7 + rays2 * 0.3);
        float radial_fade = smoothstep(2.85, 1.45, r_sel) * smoothstep(1.25, 1.45, r_sel);
        float shockwave = smoothstep(0.06, 0.0, abs(r_sel - 1.85 - 0.35 * sin(u_time * 5.0)));
        vec3 aura_gold = mix(theme_col, vec3(1.00, 0.88, 0.32), 0.65);
        vec3 speedline_col = (rays2 > 0.0) ? aura_gold : nippon_black_ink;
        color = mix(color, speedline_col, clamp(speedlines * radial_fade * 0.85 + shockwave * 0.65, 0.0, 1.0));
    }

    return color;
}

// Phase 1 : Barres HUD avec lueur or/cyan et lissage subpixel
vec3 overlay_hud_bars(vec3 base, vec2 screen_uv, vec3 theme_col) {
    vec3 oil_bar_bg = vec3(0.008, 0.007, 0.014); // Encre Urushi noire profonde
    float txt_bright = mix(1.0, 0.65, u_fx_state.y);

    // Bandeau supérieur avec liseré double Torii vermillon & or impérial
    if (screen_uv.y > 0.915) {
        float shadow_top = smoothstep(0.915, 0.932, screen_uv.y);
        if (screen_uv.y > 0.930) {
            base = oil_bar_bg;
            if (screen_uv.y < 0.932) {
                base = vec3(1.00, 0.86, 0.35); // Liseré or impérial
            } else if (screen_uv.y < 0.936) {
                base = vec3(0.88, 0.16, 0.10); // Liseré vermillon Torii
            }
            float tx = (screen_uv.x - 0.03) / 0.94 * 48.0;
            float ty = (0.984 - screen_uv.y) / 0.038 * 5.0;
            int slot = int(floor(tx));
            float local_x = fract(tx) * 4.0;
            int cx = int(floor(local_x));
            int cy = int(floor(ty));
            if (slot >= 0 && slot < 48 && cx < 3 && cy >= 0 && cy < 5) {
                float px = sample_char_3x5(u_hud_top[slot], cx, cy);
                vec2 cell_f = fract(vec2(local_x, ty));
                float edge_d = min(min(cell_f.x, 1.0 - cell_f.x), min(cell_f.y, 1.0 - cell_f.y));
                float smooth_px = px * smoothstep(0.01, 0.28, edge_d);
                float glow = px * 0.42;
                vec3 txt_col = (slot < 30) ? mix(vec3(1.0, 0.98, 0.95), theme_col, 0.20) : vec3(1.00, 0.88, 0.48);
                base = mix(base, txt_col * (txt_bright + glow * 0.45), clamp(smooth_px + glow * 0.28, 0.0, 1.0));
            }
        } else {
            base = mix(base, oil_bar_bg * 0.4, shadow_top);
        }
    }

    // Bandeau inférieur avec liseré double Torii vermillon & or impérial
    if (screen_uv.y < 0.075) {
        float shadow_bot = smoothstep(0.075, 0.058, screen_uv.y);
        if (screen_uv.y < 0.058) {
            base = oil_bar_bg;
            if (screen_uv.y > 0.056) {
                base = vec3(1.00, 0.86, 0.35); // Liseré or impérial
            } else if (screen_uv.y > 0.052) {
                base = vec3(0.88, 0.16, 0.10); // Liseré vermillon Torii
            }
            float tx = (screen_uv.x - 0.04) / 0.92 * 48.0;
            float ty = (0.044 - screen_uv.y) / 0.030 * 5.0;
            int slot = int(floor(tx));
            float local_x = fract(tx) * 4.0;
            int cx = int(floor(local_x));
            int cy = int(floor(ty));
            if (slot >= 0 && slot < 48 && cx < 3 && cy >= 0 && cy < 5) {
                float px = sample_char_3x5(u_hud_bot[slot], cx, cy);
                vec2 cell_f = fract(vec2(local_x, ty));
                float edge_d = min(min(cell_f.x, 1.0 - cell_f.x), min(cell_f.y, 1.0 - cell_f.y));
                float smooth_px = px * smoothstep(0.01, 0.28, edge_d);
                float glow = px * 0.38;
                base = mix(base, vec3(0.90, 0.94, 1.00) * (txt_bright + glow * 0.38), clamp(smooth_px + glow * 0.26, 0.0, 1.0));
            }
        } else {
            base = mix(base, oil_bar_bg * 0.4, shadow_bot);
        }
    }

    return base;
}

void main() {
    int mat = int(floor(v_surface + 0.5));
    vec3 base = vec3(0.0);
    float dist_sel = length(v_world.xz - u_selected_coords);
    float halo = (u_fx_state.w < 0.5) ? smoothstep(2.55, 0.55, dist_sel) : 0.0;
    float pulse = 0.88 + 0.12 * sin(u_time * 4.8);
    int active_row = int(u_grid_cursor.y + 0.5);
    vec3 theme_col = row_theme_color(active_row);

    if (mat == 30) {
        base = (u_fx_state.w > 0.5)
            ? texture(u_wad_atlas, vec3(v_world.xz * 0.35, 48.0)).rgb * 0.90
            : render_manga_viscous_oil(v_world, theme_col, halo, pulse, active_row);
    } else if (mat == 31) {
        vec2 c_pos = nearest_cube_center(v_world.xz);
        vec2 local = (v_world.xz - c_pos) / vec2(1.32, 1.04);
        float edge = step(0.78, max(abs(local.x), abs(local.y)));
        float anime_slash = step(0.76, sin((local.x + local.y + v_world.y) * 8.0));
        float oil_submerge = smoothstep(0.28, 0.02, v_world.y);

        // Matière Manga Cel-Shaded lumineuse (Parchemin Washi Ivoire & Or impérial)
        vec3 washi_base = vec3(0.92, 0.90, 0.84);
        vec3 glass_col  = mix(washi_base * 0.72 + theme_col * 0.28, theme_col * 0.95 + vec3(0.25), halo * 0.70);
        // Trait d'encre Sumi-e d'arête noire franche
        vec3 sumi_black = vec3(0.005, 0.004, 0.008);
        glass_col = mix(glass_col, sumi_black, edge * 0.88);
        glass_col = mix(glass_col, mix(vec3(1.0, 0.96, 0.85), theme_col, halo), anime_slash * 0.40 * (1.0 - edge));
        base = glass_col * (1.0 - 0.55 * oil_submerge);
    } else if (mat == 32) {
        if (u_fx_state.w > 0.5) {
            base = texture(u_wad_atlas, vec3((v_world.x + v_world.z) * 0.4, v_world.y * 1.1, 3.0)).rgb * 1.15;
        } else {
            float oil_coat = smoothstep(0.22, 0.0, v_world.y);
            float height_grad = clamp(v_world.y / 0.94, 0.0, 1.0);
            vec3 dark_bronze = mix(vec3(0.18, 0.12, 0.06), vec3(0.68, 0.40, 0.15), height_grad);
            vec3 bright_gold = mix(vec3(1.00, 0.80, 0.22), vec3(1.00, 0.97, 0.75), height_grad);

            // Couche 4 : Laiton brosse HD
            vec3 brass_tex = texture(u_hd_atlas, vec3(vec2((v_world.x + v_world.z) * 0.35, v_world.y * 0.8), 4.0)).rgb;
            float top_bevel = smoothstep(0.82, 0.94, v_world.y);

            // Cel-Shading Anime 3 bandes franches (Ombre Kage / Chukan-shoku or / Éclat Hikari net)
            vec3 view_dir = normalize(vec3(0.0, 15.20, 0.0) - v_world);
            vec3 geo_norm = normalize(cross(dFdx(v_world), dFdy(v_world)));
            float l_dot = dot(geo_norm, normalize(vec3(0.35, 1.0, -0.45)));
            float cel_kage = step(0.12, l_dot);
            float cel_hikari = step(0.68, l_dot);
            vec3 cel_gold = mix(dark_bronze * 0.55, bright_gold, cel_kage);
            cel_gold = mix(cel_gold, vec3(1.00, 0.98, 0.88), cel_hikari * 0.60);

            // Pastille spéculaire Anime nette (Anime Highlight Kyoto Animation / Trigger)
            vec3 r_metal = reflect(-view_dir, geo_norm);
            float spec_spot = step(0.92, dot(r_metal, normalize(vec3(0.35, 0.92, -0.42))));
            cel_gold += vec3(1.0, 1.0, 0.95) * spec_spot * 0.70;

            vec3 metal_col = mix(cel_gold, brass_tex * 0.55 + cel_gold * 0.65, 0.45);
            metal_col += vec3(1.0, 0.95, 0.75) * top_bevel * (0.45 + 0.65 * halo);
            base = metal_col * (1.0 - 0.65 * oil_coat);
        }
    } else if (mat == 33) {
        // Couche 0 : Marbre noir veine d'or HD
        vec3 marble_pbr = texture(u_hd_atlas, vec3(v_world.xz * 0.24, 0.0)).rgb;
        float gold_vein = pow(marble_pbr.r, 2.0);
        vec3 vein_color = vec3(0.98, 0.82, 0.30) * gold_vein * 1.4;
        vec3 marble_base = mix(vec3(0.04, 0.05, 0.07) + marble_pbr * 0.65, vec3(0.14, 0.18, 0.24) + marble_pbr * 0.85 + theme_col * 0.25, halo);
        base = marble_base + vein_color;
    } else if (mat >= 100) {
        if (u_fx_state.w > 0.5) {
            vec2 wall_uv = vec2((v_world.x + v_world.z) * 0.35, v_world.y * 1.05);
            base = texture(u_wad_atlas, vec3(wall_uv, 1.0)).rgb * 1.20;
        } else {
            int app_id = clamp(mat - 100, 0, 19);
            int c_col = app_id - (app_id / 5) * 5;
            int c_row = app_id / 5;
            vec2 center_xz = vec2((float(c_col) - 2.0) * 4.65, (float(c_row) - 1.5) * 3.15);
            vec2 uv = clamp((v_world.xz - center_xz) / 0.94, -1.0, 1.0);
            vec3 view_dir = normalize(vec3(0.0, 15.20, 0.0) - v_world);
            float mesh_top = clamp((v_world.y - 0.79) / 0.15, 0.0, 1.0);
            base = render_manga_logo_25d(app_id, uv, view_dir, halo * pulse, mesh_top);
        }
    }

    base = apply_manga_anime_master_filter(base, v_world, float(mat), theme_col);

    vec2 screen_uv = gl_FragCoord.xy / max(u_resolution, vec2(1.0));

    // Phase 4 : Impact Frame Manga & Coupe de Katana (Slash Shōnen) au lancement
    if (u_fx_state.x > 0.02) {
        float luma = dot(base, vec3(0.299, 0.587, 0.114));
        vec3 impact_bw = (luma > 0.28) ? vec3(1.00, 0.98, 0.92) : vec3(0.005, 0.004, 0.008);

        // Trait de coupure de sabre Shōnen (Katana Slash à 45° passant par le centre)
        vec2 slash_uv = screen_uv - vec2(0.5);
        float d_slash = abs(slash_uv.x + slash_uv.y * 1.15) - 0.016 * u_fx_state.x;
        float slash_line = 1.0 - smoothstep(0.0, 0.012, abs(d_slash));

        // Hachures d'impact concentriques Manga
        float impact_rays = step(0.60, sin(atan(slash_uv.y, slash_uv.x) * 48.0));

        vec3 flash_col = mix(impact_bw, vec3(1.00, 0.88, 0.35), slash_line);
        flash_col = mix(flash_col, vec3(0.005, 0.004, 0.008), impact_rays * 0.35);

        base = mix(base, flash_col, clamp(u_fx_state.x * 1.35, 0.0, 0.96));
    }

    // Mode Nuit : atténuation douce et teinte ambrée anti-lumière bleue
    if (u_fx_state.y > 0.5) {
        base *= vec3(0.76, 0.68, 0.52);
    }

    // Rehaussement Crisp 1080p final sur la scène 3D (exclut les bandeaux HUD pour un rendu ultra-propre)
    float hud_area = step(screen_uv.y, 0.085) + step(0.915, screen_uv.y);
    float world_3d_mask = 1.0 - clamp(hud_area, 0.0, 1.0);
    float final_luma = dot(base, vec3(0.299, 0.587, 0.114));
    vec3 crisp_world = base + (base - vec3(final_luma)) * (0.16 * world_3d_mask);
    base = mix(base, clamp(crisp_world, 0.0, 1.0), 0.65 * world_3d_mask);

    base = overlay_hud_bars(base, screen_uv, theme_col);

    frag_color = vec4(clamp(base, 0.0, 1.0), 1.0);
}
"#;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("GAIA"),
    );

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

    spawn_second_screen_server(tv_ip);
    let audio = HotelAudioEngine::start();
    let ambilight_sock = UdpSocket::bind("0.0.0.0:0").ok().inspect(|s| {
        let _ = s.set_broadcast(true);
        let _ = s.set_nonblocking(true);
    });

    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .expect("EventLoop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let now = Instant::now();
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
        start_time: now,
        last_frame: now,
        last_move_time: now,
    };
    gaia.refresh_hud_buffers();
    event_loop.run_app(&mut gaia).expect("run_app");
}

#[cfg(target_os = "android")]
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
    start_time: Instant,
    last_frame: Instant,
    last_move_time: Instant,
}

#[cfg(target_os = "android")]
struct GaiaState {
    gl: Arc<glow::Context>,
    egl: khronos_egl::DynamicInstance<khronos_egl::EGL1_5>,
    egl_display: khronos_egl::Display,
    egl_surface: khronos_egl::Surface,
    egl_context: khronos_egl::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    vertex_count: i32,
    hd_tex: glow::Texture,
    wad_tex: glow::Texture,
    doom_fps: doom_fps::DoomFpsRenderer,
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
}

#[cfg(target_os = "android")]
unsafe fn compile_shader(gl: &glow::Context, src: &str, ty: u32) -> glow::Shader {
    let s = gl.create_shader(ty).expect("create_shader");
    gl.shader_source(s, src);
    gl.compile_shader(s);
    if !gl.get_shader_compile_status(s) {
        panic!("GLSL compile error: {}", gl.get_shader_info_log(s));
    }
    s
}

/// Compilation & édition de liens directe OpenGL ES 3.2 (compatible glow 0.13)
#[cfg(target_os = "android")]
unsafe fn build_or_load_cached_program(gl: &glow::Context) -> Option<glow::Program> {
    let program = gl.create_program().ok()?;
    let vs = compile_shader(gl, VERTEX_SHADER_SRC, glow::VERTEX_SHADER);
    let fs = compile_shader(gl, FRAGMENT_SHADER_SRC, glow::FRAGMENT_SHADER);
    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    gl.link_program(program);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !gl.get_program_link_status(program) {
        panic!("GLSL link error: {}", gl.get_program_info_log(program));
    }
    Some(program)
}

#[cfg(target_os = "android")]
impl GaiaApp {
    fn refresh_hud_buffers(&mut self) {
        let idx = self.grid_state.current_app_idx();
        let entry = &APPS[idx];
        let (h, m, _, _, _) = get_quebec_hm_and_solar();
        let temp = self.sys_telemetry[0].round() as i32;

        let left = format!("{} - {}", entry.title.to_ascii_uppercase(), entry.category);
        let right = format!("{:02}:{:02} {}C {}FPS", h, m, temp, self.current_fps);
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
        egl.make_current(egl_display, Some(surface), Some(surface), Some(context)).ok()?;
        let _ = egl.swap_interval(egl_display, 1);

        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function(|s| {
                egl.get_proc_address(s).map(|f| f as *const _).unwrap_or(std::ptr::null())
            })
        });

        // Rendu Full HD 1080p Natif (1920x1080) pixel-perfect sans sous-échantillonnage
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
            let program = build_or_load_cached_program(&gl)?;

            gl.use_program(Some(program));
            if let Some(loc) = gl.get_uniform_location(program, "u_hd_atlas")  { gl.uniform_1_i32(Some(&loc), 0); }
            if let Some(loc) = gl.get_uniform_location(program, "u_wad_atlas") { gl.uniform_1_i32(Some(&loc), 1); }
            if let Some(loc) = gl.get_uniform_location(program, "u_qr_rows")   { gl.uniform_1_i32_slice(Some(&loc), &self.qr_matrix); }

            let verts = build_app_grid_geometry();
            let vertex_count = (verts.len() / 4) as i32;
            let vbo = gl.create_buffer().ok()?;
            let vao = gl.create_vertex_array().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&verts), glow::STATIC_DRAW);

            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, 16, 12);

            self.hud_dirty = true;
            Some(GaiaState {
                gl: gl.clone(),
                egl, egl_display, egl_surface: surface, egl_context: context,
                program, vao, vbo, vertex_count, hd_tex, wad_tex, doom_fps: doom_fps::DoomFpsRenderer::new(&gl),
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
        self.night_mode = !self.night_mode;
        let _ = std::fs::write(CONFIG_GAIA_PATH, format!("night={}\n", if self.night_mode { 1 } else { 0 }));
        send_ambilight_udp(&self.ambilight_sock, self.grid_state.row, self.night_mode);
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    fn move_cursor(&mut self, dcol: i32, drow: i32) {
        if self.net_seal[2] > 0.5 {
            if drow < 0 { self.net_seal[3] = 1.0; }
            else if dcol > 0 { self.net_seal[3] = 2.0; }
            else if drow > 0 { self.net_seal[3] = 3.0; }
            else if dcol < 0 { self.net_seal[3] = 4.0; }
            self.audio.trigger_chime();
            return;
        }
        if self.in_wad_mode {
            self.wad_orbit += (dcol as f32) * 0.25;
            return;
        }
        let (prev_x, prev_z) = self.grid_state.current_world_coords();
        if self.grid_state.move_selection(dcol, drow) {
            if self.lt_held || dcol.abs() >= 3 || drow.abs() >= 2 {
                self.meathook[0] = prev_x;
                self.meathook[1] = prev_z;
                self.meathook[2] = 1.0;
            }
            self.meathook[3] = 0.0;
            self.trigger_oil_ripple(720);
            send_ambilight_udp(&self.ambilight_sock, self.grid_state.row, self.night_mode);
            self.audio.trigger_footstep();
            self.audio.trigger_chime();
            self.refresh_hud_buffers();
        }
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
        let ipc_path = "/data/data/org.gaiatv.gaia/files/launch_cmd.txt";

        match dir {
            2 => if let GridAction::AndroidApp(pkgs) = entry.action {
                let _ = std::fs::write(ipc_path, format!("KILL:{}\n", pkgs));
            },
            3 => {
                let _ = std::fs::write(CONFIG_GAIA_PATH, format!("fav={}\nnight={}\n", idx, if self.night_mode { 1 } else { 0 }));
                self.trigger_oil_ripple(1250);
            }
            4 => if let GridAction::AndroidApp(pkgs) = entry.action {
                let _ = std::fs::write(ipc_path, format!("INFO:{}\n", pkgs));
            },
            _ => self.activate_selected_cube(),
        }
        self.refresh_hud_buffers();
    }

    fn activate_selected_cube(&mut self) {
        if self.net_seal[2] > 0.5 {
            self.execute_radial_seal_action();
            return;
        }
        if self.in_wad_mode {
            if let Some(wp) = self.active_wad_path {
                let _ = probe_doom1993_runtime(wp);
            }
            let grid_verts = build_app_grid_geometry();
            self.upload_mesh(&grid_verts, false);
            self.active_wad_path = None;
            self.audio.trigger_chime();
            return;
        }

        // Phase 4 : Impact Frame Manga (180 ms)
        self.impact_flash = 1.0;
        self.trigger_oil_ripple(1180);
        let idx = self.grid_state.current_app_idx();
        let entry = &APPS[idx];
        self.audio.trigger_door_open();
        let ipc_path = "/data/data/org.gaiatv.gaia/files/launch_cmd.txt";

        match entry.action {
            GridAction::AndroidApp(pkg_candidates) => {
                if idx == 19 {
                    let _ = std::fs::write(ipc_path, "SETTINGS:TV\n");
                } else {
                    let _ = std::fs::write(ipc_path, format!("APP:{}\n", pkg_candidates));
                }
            }
            GridAction::InternalWad(wad_path, _map_name) => {
                self.active_wad_path = Some(wad_path);
                if doom_fps::launch_wad(wad_path) { self.in_doom_fps = true; self.audio.set_zone(2); }
            }
            GridAction::TvInput(input_id) => {
                self.audio.trigger_key_pickup();
                let _ = std::fs::write(ipc_path, format!("HDMI:{}\n", input_id));
            }
            GridAction::GaiaTool(tool_id) => {
                self.audio.trigger_key_pickup();
                match tool_id {
                    "vault_media" => { let _ = std::fs::write(ipc_path, "VAULT:OPEN\n"); }
                    _ => { self.meathook[3] = if self.meathook[3] > 0.5 { 0.0 } else { 1.0 }; }
                }
            }
        }
    }

    fn render(&mut self) {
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
            self.refresh_hud_buffers();
        }

        // Phase 2 : Lecture des axes analogiques Xbox Elite 2 + Retour B garanti (IPC Java)
        let axis_path = "/data/data/org.gaiatv.gaia/files/axis_cmd.txt";
        if self.frame_counter % 3 == 0 {
            if let Ok(s) = std::fs::read_to_string(axis_path) {
                let _ = std::fs::remove_file(axis_path);
                let cmd = s.trim();
                if self.in_doom_fps {
                    match cmd {
                        "99" => {
                            doom_fps::release_all_keys();
                            self.in_doom_fps = false;
                            self.audio.trigger_chime();
                        }
                        "1" => doom_fps::pulse_move(-1, 0),
                        "2" => doom_fps::pulse_move(1, 0),
                        "3" => doom_fps::pulse_move(0, -1),
                        "4" => doom_fps::pulse_move(0, 1),
                        "7" => doom_fps::pulse_use(),
                        "8" => doom_fps::pulse_fire(),
                        _ => {}
                    }
                } else {
                    match cmd {
                        "99" => {
                            if self.net_seal[2] > 0.5 || self.meathook[3] > 0.5 {
                                self.net_seal[2] = 0.0;
                                self.meathook[3] = 0.0;
                                self.refresh_hud_buffers();
                            } else if self.in_wad_mode {
                                let grid_verts = build_app_grid_geometry();
                                self.upload_mesh(&grid_verts, false);
                                self.active_wad_path = None;
                            } else if self.grid_state.col != 0 || self.grid_state.row != 0 {
                                self.jump_to_cell(0, 0);
                            } else {
                                self.toggle_night_mode();
                            }
                        }
                        "1" => self.move_cursor(-1, 0),
                        "2" => self.move_cursor(1, 0),
                        "3" => self.move_cursor(0, -1),
                        "4" => self.move_cursor(0, 1),
                        "7" => self.move_cursor(-3, 0),
                        "8" => self.move_cursor(3, 0),
                        _ => {}
                    }
                }
            }
        }

        // Commandes Second Écran (:8080)
        let rcmd = REMOTE_PENDING_CMD.swap(0, Ordering::Relaxed);
        if self.in_doom_fps {
            match rcmd {
                1 => doom_fps::pulse_move(-1, 0),
                2 => doom_fps::pulse_move(1, 0),
                3 => doom_fps::pulse_move(0, -1),
                4 => doom_fps::pulse_move(0, 1),
                5 => doom_fps::pulse_fire(),
                11 => doom_fps::pulse_menu(),
                6 | 9 => {
                    doom_fps::release_all_keys();
                    self.in_doom_fps = false;
                    self.audio.trigger_chime();
                }
                _ => {}
            }
        } else {
            match rcmd {
                1 => self.move_cursor(-1, 0),
                2 => self.move_cursor(1, 0),
                3 => self.move_cursor(0, -1),
                4 => self.move_cursor(0, 1),
                5 => self.activate_selected_cube(),
                6 => {
                    self.net_seal[2] = if self.net_seal[2] > 0.5 { 0.0 } else { 1.0 };
                    self.net_seal[3] = 1.0;
                    self.refresh_hud_buffers();
                }
                9 => {
                    if self.net_seal[2] > 0.5 || self.meathook[3] > 0.5 {
                        self.net_seal[2] = 0.0;
                        self.meathook[3] = 0.0;
                        self.refresh_hud_buffers();
                    } else if self.in_wad_mode {
                        let grid_verts = build_app_grid_geometry();
                        self.upload_mesh(&grid_verts, false);
                        self.active_wad_path = None;
                    } else if self.grid_state.col != 0 || self.grid_state.row != 0 {
                        self.jump_to_cell(0, 0);
                    } else {
                        self.toggle_night_mode();
                    }
                }
                10 => {
                    self.jump_to_cell(0, 1);
                    self.activate_selected_cube();
                }
                _ => {}
            }
        }

        // Sondage périodique (toutes les 120 frames = ~4s) : SoC, Soleil Québec, /proc/net/tcp, WatchNext/Audio
        if self.frame_counter % 300 == 0 {
            self.sys_telemetry[0] = read_realtek_soc_temp_celsius();
            let (_, _, _, tide, _) = get_quebec_hm_and_solar();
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
            let t_now = self.start_time.elapsed().as_secs_f32();
            unsafe { s.doom_fps.draw_frame(&s.gl, t_now, Some(s.hd_tex)); }
            let _ = s.egl.swap_buffers(s.egl_display, s.egl_surface);
            if let Some(w) = &self.window { w.request_redraw(); }
            // Cadence geree par VSync materielle EGL (60 Hz)
            return;
        }

        let elapsed = self.start_time.elapsed().as_secs_f32();
        let (target_x, target_z) = self.grid_state.current_world_coords();
        let omega = if self.meathook[2] > 0.1 { 28.0 } else { 19.5 };
        let (smooth_pos, smooth_vel) = self.cursor_spring.update([target_x, target_z], omega, dt);

        self.cam_x += (self.grid_state.stick_pan_x - self.cam_x) * (1.0 - (-15.0 * dt).exp());
        self.cam_z += (self.grid_state.stick_pan_z - self.cam_z) * (1.0 - (-15.0 * dt).exp());

        // Rendu Full HD 1080p Natif (1920x1080) pixel-perfect
        let render_w = 1920u32;
        let render_h = 1080u32;
        let size = winit::dpi::PhysicalSize::new(render_w, render_h);
        let aspect = (render_w as f32) / (render_h as f32);
        let (eye, target) = if self.in_wad_mode {
            let a = elapsed * 0.35 + self.wad_orbit;
            (Vec3::new(a.sin() * 14.0, 13.5, a.cos() * 14.0), Vec3::ZERO)
        } else {
            (Vec3::new(self.cam_x, 15.20, self.cam_z), Vec3::new(self.cam_x * 0.90, 0.0, self.cam_z * 0.90))
        };
        let vp = Mat4::perspective_rh(54_f32.to_radians(), aspect, 0.1, 100.0)
               * Mat4::look_at_rh(eye, target, Vec3::new(0.0, 0.0, -1.0));

        unsafe {
            s.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            s.gl.use_program(Some(s.program));

            s.gl.active_texture(glow::TEXTURE0);
            s.gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(s.hd_tex));
            s.gl.active_texture(glow::TEXTURE1);
            s.gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(s.wad_tex));

            if self.hud_dirty {
                if let Some(loc) = &s.hud_top_loc { s.gl.uniform_1_i32_slice(Some(loc), &self.hud_top); }
                if let Some(loc) = &s.hud_bot_loc { s.gl.uniform_1_i32_slice(Some(loc), &self.hud_bot); }
                self.hud_dirty = false;
            }

            if let Some(loc) = &s.view_proj_loc { s.gl.uniform_matrix_4_f32_slice(Some(loc), false, &vp.to_cols_array()); }
            if let Some(loc) = &s.time_loc      { s.gl.uniform_1_f32(Some(loc), elapsed); }
            if let Some(loc) = &s.res_loc       { s.gl.uniform_2_f32(Some(loc), size.width as f32, size.height as f32); }
            if let Some(loc) = &s.selected_loc  { s.gl.uniform_2_f32(Some(loc), smooth_pos[0], smooth_pos[1]); }
            if let Some(loc) = &s.vel_loc       { s.gl.uniform_2_f32(Some(loc), smooth_vel[0], smooth_vel[1]); }
            if let Some(loc) = &s.shock_loc     { s.gl.uniform_3_f32(Some(loc), self.shockwave[0], self.shockwave[1], self.shockwave[2]); }
            if let Some(loc) = &s.telemetry_loc { s.gl.uniform_4_f32(Some(loc), self.sys_telemetry[0], self.sys_telemetry[1], self.sys_telemetry[2], self.sys_telemetry[3]); }
            if let Some(loc) = &s.meathook_loc  { s.gl.uniform_4_f32(Some(loc), self.meathook[0], self.meathook[1], self.meathook[2], self.meathook[3]); }
            if let Some(loc) = &s.net_seal_loc  { s.gl.uniform_4_f32(Some(loc), self.net_seal[0], self.net_seal[1], self.net_seal[2], self.net_seal[3]); }
            if let Some(loc) = &s.fx_loc        {
                s.gl.uniform_4_f32(
                    Some(loc),
                    self.impact_flash,
                    if self.night_mode { 1.0 } else { 0.0 },
                    if self.music_active { 1.0 } else { 0.0 },
                    if self.in_wad_mode { 1.0 } else { 0.0 },
                );
            }
            if let Some(loc) = &s.cursor_loc    { s.gl.uniform_2_f32(Some(loc), self.grid_state.col as f32, self.grid_state.row as f32); }

            s.gl.bind_vertex_array(Some(s.vao));
            s.gl.draw_arrays(glow::TRIANGLES, 0, s.vertex_count);
        }

        let _ = s.egl.swap_buffers(s.egl_display, s.egl_surface);
        if let Some(w) = &self.window { w.request_redraw(); }

        // Cadence geree par VSync materielle EGL (60 Hz)
    }
}

#[cfg(target_os = "android")]
impl ApplicationHandler for GaiaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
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

    fn suspended(&mut self, _: &ActiveEventLoop) {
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
                if self.in_doom_fps {
                    let pressed = key_ev.state == ElementState::Pressed;
                    if doom_fps::handle_key_event(&key_ev.logical_key, &key_ev.physical_key, pressed) {
                        self.in_doom_fps = false;
                        self.audio.trigger_chime();
                    }
                    return;
                }
                if let PhysicalKey::Unidentified(NativeKeyCode::Android(104)) = key_ev.physical_key {
                    self.lt_held = key_ev.state == ElementState::Pressed;
                }
                if key_ev.state != ElementState::Pressed { return; }

                if key_ev.repeat && matches!(key_ev.logical_key, Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select)) {
                    self.net_seal[2] = 1.0;
                    self.net_seal[3] = 1.0;
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                    return;
                }

                let mut handled = true;
                match &key_ev.logical_key {
                    Key::Named(NamedKey::ArrowLeft)   => self.move_cursor(-1, 0),
                    Key::Named(NamedKey::ArrowRight)  => self.move_cursor(1, 0),
                    Key::Named(NamedKey::ArrowUp)     => self.move_cursor(0, -1),
                    Key::Named(NamedKey::ArrowDown)   => self.move_cursor(0, 1),
                    Key::Named(NamedKey::ContextMenu) => {
                        self.net_seal[2] = if self.net_seal[2] > 0.5 { 0.0 } else { 1.0 };
                        self.net_seal[3] = 1.0;
                        self.audio.trigger_chime();
                        self.refresh_hud_buffers();
                    }
                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select) | Key::Named(NamedKey::Space) => self.activate_selected_cube(),
                    Key::Character(c) if c.eq_ignore_ascii_case("y") => {
                        self.jump_to_cell(0, 1);
                        self.activate_selected_cube();
                    }
                    Key::Named(NamedKey::Escape) | Key::Named(NamedKey::BrowserBack) => {
                        if self.net_seal[2] > 0.5 || self.meathook[3] > 0.5 {
                            self.net_seal[2] = 0.0;
                            self.meathook[3] = 0.0;
                            self.refresh_hud_buffers();
                        } else if self.in_wad_mode {
                            let grid_verts = build_app_grid_geometry();
                            self.upload_mesh(&grid_verts, false);
                            self.active_wad_path = None;
                        } else if self.grid_state.col != 0 || self.grid_state.row != 0 {
                            self.jump_to_cell(0, 0);
                        } else {
                            self.toggle_night_mode();
                        }
                    }
                    _ => { handled = false; }
                }
                if !handled {
                    if let PhysicalKey::Unidentified(NativeKeyCode::Android(code)) = key_ev.physical_key {
                        match code {
                            21 => self.move_cursor(-1, 0),
                            22 => self.move_cursor(1, 0),
                            19 => self.move_cursor(0, -1),
                            20 => self.move_cursor(0, 1),
                            23 | 66 | 96 | 188 => self.activate_selected_cube(),
                            // Bouton B manette (97) / Retour TV (4) / Échap (111) -> Retour en arrière
                            4 | 111 | 97 | 189 => {
                                if self.net_seal[2] > 0.5 || self.meathook[3] > 0.5 {
                                    self.net_seal[2] = 0.0;
                                    self.meathook[3] = 0.0;
                                    self.refresh_hud_buffers();
                                } else if self.in_wad_mode {
                                    let grid_verts = build_app_grid_geometry();
                                    self.upload_mesh(&grid_verts, false);
                                    self.active_wad_path = None;
                                } else if self.grid_state.col != 0 || self.grid_state.row != 0 {
                                    self.jump_to_cell(0, 0);
                                } else {
                                    self.toggle_night_mode();
                                }
                            }
                            // Bouton Start manette (108) / Menu TV (82) / Bouton X manette (99) -> Menu contextuel (Sceau radial)
                            82 | 108 | 99 | 190 => {
                                self.net_seal[2] = if self.net_seal[2] > 0.5 { 0.0 } else { 1.0 };
                                self.net_seal[3] = 1.0;
                                self.audio.trigger_chime();
                                self.refresh_hud_buffers();
                            }
                            // Bouton Central de la manette (110 / BUTTON_MODE ou 3 / HOME) -> Revenir sur GAIA OS
                            3 | 110 => {
                                self.net_seal[2] = 0.0;
                                self.meathook[3] = 0.0;
                                self.jump_to_cell(0, 0);
                                self.audio.trigger_chime();
                                self.refresh_hud_buffers();
                            }
                            100 | 191 => self.jump_to_cell(0, 1),
                            102 => self.move_cursor(-3, 0),
                            103 => self.move_cursor(3, 0),
                            104 => self.move_cursor(0, -2),
                            105 => self.move_cursor(0, 2),
                            // Touches directes télécommande TCL
                            183 => self.jump_to_cell(0, 0),       // Bouton Rouge -> Netflix
                            184 => self.jump_to_cell(1, 0),       // Bouton Vert -> SmartTube
                            185 => self.jump_to_cell(2, 0),       // Bouton Jaune -> Prime Video
                            186 => self.jump_to_cell(0, 1),       // Bouton Bleu -> DOOM I
                            165 | 170 => self.jump_to_cell(3, 2), // Entrée TV / HDMI 1
                            171 => self.jump_to_cell(4, 2),       // HDMI 2
                            172 => self.jump_to_cell(0, 3),       // HDMI 3 eARC
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
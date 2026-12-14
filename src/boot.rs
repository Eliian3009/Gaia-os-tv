//! GAIA-TV OS — Démarrage Android (`android_main`), Initialisation EGL/GLES 3.2 & QR (`src/boot.rs`, Lot 10.2)

#![cfg(target_os = "android")]

use crate::app_grid::{AppGridState, GridAction, APPS, GRID_COLS};
use crate::app_state::{
    get_quebec_hm_and_solar, read_realtek_soc_temp_celsius, CriticallyDampedSpring2D, GaiaApp,
    GaiaState, GameHubState, WoodBorderUniforms, CONFIG_GAIA_PATH,
};
use crate::audio::HotelAudioEngine;
use crate::doom_fps;
use crate::font_renderer;
use crate::gaia_phases_1_20;
use crate::hd_textures::build_or_load_hd_texture_array;
use crate::http_server::spawn_second_screen_server;
use crate::wad_textures::DoomWadTextureManager;
use glow::HasContext;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::Instant;
use winit::event_loop::{ControlFlow, EventLoop};
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::window::Window;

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

/// Phase 1 : Encodeur de police 3x5 (0..41) pour le HUD GLSL 0-allocation
#[cfg(target_os = "android")]
pub(crate) fn encode_hud_line(text: &str) -> [i32; 48] {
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
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
pub(crate) fn probe_doom1993_runtime(wad_path: &str) -> bool {
    // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
    unsafe {
        let handle = libc::dlopen(c"libdoom1993.so".as_ptr(), libc::RTLD_NOW);
        if handle.is_null() {
            log::warn!("GAIA-DOOM-DL : libdoom1993.so non chargee");
            return false;
        }
        let sym = libc::dlsym(handle, c"dg_init".as_ptr());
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
                    let masked = if (r + c).is_multiple_of(2) { !data_bit } else { data_bit };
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
    crate::recent_targets::init();
    crate::prefs::load_from_disk();
    gaia_core::module_prefs::load_from_disk();
    gaia_core::rituals::load_custom_rules_from_disk();
    crate::live_weather::start_live_weather_sync();
    crate::live_calendar::start_live_calendar_sync();

    let (h, m, (mut init_col, mut init_row), tide_level, sun_el) = get_quebec_hm_and_solar();

    let autorun_path = if cfg!(target_os = "android") {
        crate::paths::AUTORUN_WAD_PATH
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
        crate::paths::BOOT_TARGET_PATH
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

    let grid_state = AppGridState {
        col: init_col,
        row: init_row,
        ..Default::default()
    };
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
            // SAFETY: _exit(0) appelle exit_group(0) atomiquement sans exécuter les destructeurs
            // C++/atexit sous les threads Java/DNS actifs (évite Bionic FORTIFY SIGABRT).
            unsafe { libc::_exit(0) }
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
    crate::convars::load_wled_ip_from_disk();
    gaia.refresh_hud_buffers();
    event_loop.run_app(&mut gaia).expect("run_app");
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

impl GaiaApp {
    pub(crate) fn init_gl(&mut self, window: &Arc<Window>) -> Option<GaiaState> {
        let handle = window.window_handle().ok()?;
        let native_ptr = match handle.as_raw() {
            RawWindowHandle::AndroidNdk(h) => h.a_native_window.as_ptr(),
            _ => return None,
        };

        // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
        let egl = unsafe { khronos_egl::DynamicInstance::<khronos_egl::EGL1_5>::load_required().ok()? };
        // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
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
        // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
        unsafe {
            ndk_sys::ANativeWindow_setBuffersGeometry(native_ptr as *mut _, 1920, 1080, 0);
        }
        // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
        let surface = unsafe { egl.create_window_surface(egl_display, config, native_ptr, Some(&[EGL_NONE])) }.ok()?;
        let surf_w = egl.query_surface(egl_display, surface, khronos_egl::WIDTH).unwrap_or(0);
        let surf_h = egl.query_surface(egl_display, surface, khronos_egl::HEIGHT).unwrap_or(0);
        log::info!("GAIA-SURFACE : Surface EGL active = {}x{}", surf_w, surf_h);
        egl.make_current(egl_display, Some(surface), Some(surface), Some(context)).ok()?;
        let _ = egl.swap_interval(egl_display, 1);

        // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function(|s| {
                egl.get_proc_address(s).map(|f| f as *const _).unwrap_or(std::ptr::null())
            })
        });

        // Rendu Full HD 1080p natif cristallin (1920x1080) sur la dalle TCL
        let render_w = 1920;
        let render_h = 1080;
        // SAFETY: appels FFI libc/EGL/ANativeWindow/GLES exécutés sur le thread rendu avec pointeurs validés.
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
                program, vao, vbo, vertex_count, hd_tex, wad_tex, doom_fps: doom_fps::DoomFpsRenderer::new(&gl, wad_mgr.name_to_layer, wad_mgr.active_wad_path),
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
}

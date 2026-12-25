//! GAIA-TV OS — Version Desktop PC (Windows / Linux / macOS)
//! Rendu Full HD 1920x1080 natif en 3 passes OpenGL (Zéro Discard, Zéro Allocation par frame) :
//! Passe 1 : Fond vivant 6 phases (Ciel dégradé, Mont Fuji, soleil/lune, étoiles, lac et reflets)
//! Passe 2 : 8 Cartes en verre dépoli réelles (Transparence alpha, SDF coins arrondis, animation ressort)
//! Passe 3 : Données réelles (Barre supérieure, Agenda Google, Météo Québec 3 jours, Titres/sous-titres)

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Instant;

use glow::HasContext;
use glutin::config::GlConfig;
use raw_window_handle::HasWindowHandle;
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, Version},
    display::{GetGlDisplay, GlDisplay},
    surface::{GlSurface, SwapInterval, SurfaceAttributesBuilder, WindowSurface},
};
use glutin_winit::DisplayBuilder;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, KeyEvent, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowAttributes, WindowId},
};

use gaia::app_shell::{AppShellState, ViewMode};
use gaia::bento_layout::BENTO_TILES;
use gaia::folders::ActiveFolderKind;
use gaia::font_renderer::FontRenderer;
use gaia::renderer::{render_chalkboard_detail_card, ZeroAllocUiBatcher};

struct AppDesktop {
    window: Option<Arc<Window>>,
    gl_context: Option<PossiblyCurrentContext>,
    gl_surface: Option<glutin::surface::Surface<WindowSurface>>,
    gl: Option<Arc<glow::Context>>,
    batcher: Option<ZeroAllocUiBatcher>,
    font_renderer: Option<FontRenderer>,
    live_pipe: Option<gaia::renderer::LiveHomePipeline>,
    state: AppShellState,
    cursor_px: [f32; 2],
    start_time: Instant,
    last_frame: Instant,
    screenshot_requested: bool,
    auto_test_mode: bool,
    golden_out_dir: Option<String>,
    frame_counter: u32,
}

impl Default for AppDesktop {
    fn default() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let auto_test = args.iter().any(|arg| arg == "--auto-test");
        let golden_out_dir = args
            .windows(2)
            .find(|w| w[0] == "--golden")
            .map(|w| w[1].clone());
        Self {
            window: None,
            gl_context: None,
            gl_surface: None,
            gl: None,
            batcher: None,
            font_renderer: None,
            live_pipe: None,
            state: AppShellState::default(),
            cursor_px: [0.0, 0.0],
            start_time: Instant::now(),
            last_frame: Instant::now(),
            screenshot_requested: false,
            auto_test_mode: auto_test,
            golden_out_dir,
            frame_counter: 0,
        }
    }
}

fn hit_test_modal_card(folder: ActiveFolderKind, selected: usize, lx: f32, ly: f32) -> Option<usize> {
    let panel_w = 1040.0;
    let panel_h = 480.0;
    let px0 = (1920.0 - panel_w) * 0.5;
    let py0 = (1080.0 - panel_h) * 0.5 + 16.0;
    if lx < px0 || lx > px0 + panel_w || ly < py0 || ly > py0 + panel_h {
        return None;
    }
    match folder {
        ActiveFolderKind::Video => {
            let (cw, ch, gx, gy, gy0) = (312.0, 166.0, 18.0, 16.0, py0 + 86.0);
            let gx0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            for i in 0..6 {
                let c = (i % 3) as f32;
                let r = (i / 3) as f32;
                let x = gx0 + c * (cw + gx);
                let y = gy0 + r * (ch + gy);
                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                    return Some(i);
                }
            }
        }
        ActiveFolderKind::Gaia => {
            let (cw, ch, gx, gy, gy0) = (300.0, 180.0, 20.0, 18.0, py0 + 88.0);
            let gx0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            for i in 0..6 {
                let c = (i % 3) as f32;
                let r = (i / 3) as f32;
                let x = gx0 + c * (cw + gx);
                let y = gy0 + r * (ch + gy);
                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                    return Some(i);
                }
            }
        }
        ActiveFolderKind::Games => {
            let page = (selected / 12).min(2);
            let (cw, ch, gx, gy, gy0) = (228.0, 124.0, 16.0, 14.0, py0 + 82.0);
            let gx0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            for idx_in_page in 0..12 {
                let c = (idx_in_page % 4) as f32;
                let r = (idx_in_page / 4) as f32;
                let x = gx0 + c * (cw + gx);
                let y = gy0 + r * (ch + gy);
                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                    return Some(page * 12 + idx_in_page);
                }
            }
        }
        ActiveFolderKind::TvInputs => {
            let (cw, ch, gx, gy0) = (300.0, 320.0, 20.0, py0 + 104.0);
            let gx0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            for i in 0..3 {
                let x = gx0 + (i as f32) * (cw + gx);
                if lx >= x && lx <= x + cw && ly >= gy0 && ly <= gy0 + ch {
                    return Some(i);
                }
            }
        }
        ActiveFolderKind::WeatherDetail => {
            let (cw, ch, gx, gy0) = (310.0, 240.0, 19.0, py0 + 216.0);
            let gx0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            for i in 0..3 {
                let x = gx0 + (i as f32) * (cw + gx);
                if lx >= x && lx <= x + cw && ly >= gy0 && ly <= gy0 + ch {
                    return Some(i);
                }
            }
        }
        ActiveFolderKind::CalendarDetail => {
            let (cw, ch, gx, gy, gy0) = (468.0, 112.0, 20.0, 14.0, py0 + 88.0);
            let gx0 = px0 + (panel_w - (cw * 2.0 + gx)) * 0.5;
            for i in 0..6 {
                let c = (i % 2) as f32;
                let r = (i / 2) as f32;
                let x = gx0 + c * (cw + gx);
                let y = gy0 + r * (ch + gy);
                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                    return Some(i);
                }
            }
        }
        ActiveFolderKind::Apps | ActiveFolderKind::Settings => {
            let page = selected / 12;
            let (cw, ch, gx, gy, gy0) = (228.0, 124.0, 16.0, 14.0, py0 + 82.0);
            let gx0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            for idx_in_page in 0..12 {
                let c = (idx_in_page % 4) as f32;
                let r = (idx_in_page / 4) as f32;
                let x = gx0 + c * (cw + gx);
                let y = gy0 + r * (ch + gy);
                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                    return Some(page * 12 + idx_in_page);
                }
            }
        }
        ActiveFolderKind::DlnaBrowser => {
            let page = selected / 8;
            let (cw, ch, gx, gy, gy0) = (468.0, 82.0, 20.0, 14.0, py0 + 92.0);
            let gx0 = px0 + (panel_w - (cw * 2.0 + gx)) * 0.5;
            for idx_in_page in 0..8 {
                let c = (idx_in_page % 2) as f32;
                let r = (idx_in_page / 2) as f32;
                let x = gx0 + c * (cw + gx);
                let y = gy0 + r * (ch + gy);
                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                    return Some(page * 8 + idx_in_page);
                }
            }
        }
        ActiveFolderKind::None => {}
    }
    None
}

impl AppDesktop {
    unsafe fn init_gl(&mut self, gl: Arc<glow::Context>, width: u32, height: u32) {
        log::info!("GAIA-TV PC : Initialisation OpenGL Desktop 3.3 ({}x{}) — Pipeline Bento", width, height);
        let is_golden = self.golden_out_dir.is_some();
        if !is_golden {
            gaia::live_weather::start_live_weather_sync();
        }

        let batcher = ZeroAllocUiBatcher::new(&gl);
        let font_renderer = FontRenderer::new(&gl);

        self.gl = Some(gl.clone());
        self.batcher = Some(batcher);
        self.font_renderer = Some(font_renderer);
        self.live_pipe = Some(gaia::renderer::LiveHomePipeline::new(&gl));
        if !is_golden {
            gaia::live_calendar::start_live_calendar_sync();
        }
    }

    fn handle_confirm(&mut self) {
        let target = self.state.on_confirm();
        match target {
            gaia::spatial_os::LaunchTarget::RetroGame(id, sys, core, rom) => {
                let _ = std::process::Command::new("retroarch")
                    .args(["-L", core, rom])
                    .spawn();
                println!("🎮 [PC GAMING] Lancement Jeu : {} ({}) | Core: {} | ROM: {}", id, sys, core, rom);
            }
            gaia::spatial_os::LaunchTarget::DoomWad(wad, map) => {
                let wad_path = format!(r"C:\GAIA-TV\gaia-native\wads\{}", wad);
                let _ = std::process::Command::new("prboom-plus")
                    .args(["-iwad", &wad_path])
                    .spawn();
                println!("🔫 [PC DOOM] Lancement WAD : {} (Map: {})", wad_path, map);
            }
            gaia::spatial_os::LaunchTarget::AndroidApp(pkg) => {
                let url = if pkg.contains("netflix") {
                    Some("https://www.netflix.com")
                } else if pkg.contains("smarttube") || pkg.contains("youtube") {
                    Some("https://www.youtube.com/tv")
                } else if pkg.contains("stremio") {
                    Some("stremio://")
                } else if pkg.contains("spotify") {
                    Some("https://open.spotify.com")
                } else if pkg.contains("jellyfin") {
                    Some("http://localhost:8096")
                } else if pkg.contains("kodi") {
                    let _ = std::process::Command::new("kodi").spawn();
                    None
                } else if pkg.contains("moonlight") {
                    gaia::wol::wake_target_pc();
                    let _ = std::process::Command::new("moonlight").spawn();
                    None
                } else if pkg.contains("settings") {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", "ms-settings:display"])
                        .spawn();
                    self.state.future.notifications.push(
                        "Paramètres Système",
                        "Affichage Windows ouvert",
                        [0.38, 0.78, 0.98],
                        2.8,
                    );
                    None
                } else {
                    None
                };
                if let Some(u) = url {
                    let _ = std::process::Command::new("cmd").args(["/C", "start", "", u]).spawn();
                }
                println!("📱 [PC APP] Application : {}", pkg);
            }
            gaia::spatial_os::LaunchTarget::TvSource(src) => {
                let code = match src {
                    "HDMI1" => "KEYCODE_TV_INPUT_HDMI_1",
                    "HDMI2" => "KEYCODE_TV_INPUT_HDMI_2",
                    _ => "KEYCODE_TV_INPUT_HDMI_3",
                };
                let tv_adb = std::env::var("GAIA_TV_ADB").unwrap_or_else(|_| "127.0.0.1:5555".to_string());
                let _ = std::process::Command::new("adb")
                    .args(["-s", &tv_adb, "shell", "input", "keyevent", code])
                    .spawn();
                println!("📺 [PC->TV HDMI] Bascule source envoyée : {} ({})", src, code);
            }
            gaia::spatial_os::LaunchTarget::SystemAction(act) => {
                if act.contains("moonlight") || act.contains("wake") {
                    gaia::wol::wake_target_pc();
                    println!("⚡ [PC WOL] Paquet magique Wake-on-LAN envoyé");
                } else if act == "gaia_second_screen" {
                    self.state.folders.close();
                    self.state.toggle_qr_modal();
                } else if act == "gaia_globe" {
                    self.state.folders.close();
                    self.state.view_mode = ViewMode::ChalkboardScreensaver;
                    self.state.selected_note = 6;
                    self.state.detail_view.open = true;
                    self.state.solar.active = true;
                } else if act == "gaia_solar_tour" {
                    self.state.folders.close();
                    self.state.view_mode = ViewMode::HomeGrid;
                    self.state.trigger_solar_tour();
                } else if act == "gaia_vault" {
                    let _ = std::process::Command::new("explorer")
                        .arg(r"C:\GAIA-TV\gaia-native\wads")
                        .spawn();
                } else if act == "gaia_telemetry" {
                    self.state.folders.close();
                    self.state.view_mode = ViewMode::ChalkboardScreensaver;
                    self.state.selected_note = 0;
                    self.state.detail_view.open = false;
                    self.state.solar.active = false;
                } else if act == "gaia_ambilight" {
                    static AMBI_IDX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                    const PRESETS: [(&str, [u8; 3]); 4] = [
                        ("Sakura Gold", [255, 168, 72]),
                        ("Cyber Cyan", [48, 212, 255]),
                        ("Aurora Emerald", [36, 232, 145]),
                        ("Cinema Warm", [255, 118, 42]),
                    ];
                    let idx = AMBI_IDX.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % PRESETS.len();
                    let (name, rgb) = PRESETS[idx];
                    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
                        let _ = sock.set_broadcast(true);
                        let wled = [2u8, 2u8, rgb[0], rgb[1], rgb[2]];
                        let _ = sock.send_to(&wled, "255.255.255.255:21324");
                        let tv_wled = std::env::var("GAIA_WLED_ADDR").unwrap_or_else(|_| "127.0.0.1:21324".to_string());
                        let _ = sock.send_to(&wled, &tv_wled);
                    }
                    println!("💡 [PC AMBILIGHT] Profil activé : {} (RGB {:?}) -> UDP 21324", name, rgb);
                    self.state.future.notifications.push(
                        "Ambilight (Phase 9)",
                        name,
                        [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0],
                        2.8,
                    );
                } else if act == "gaia_settings" {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", "ms-settings:display"])
                        .spawn();
                    self.state.future.notifications.push(
                        "Paramètres (Phase 7)",
                        "Affichage Windows ouvert",
                        [0.38, 0.78, 0.98],
                        2.8,
                    );
                } else {
                    println!("⚙️ [PC SYSTEM] Action : {}", act);
                }
            }
            other => {
                println!("Action Confirmée : {:?}", other);
            }
        }
    }

    unsafe fn save_screenshot_named(&self, gl: &glow::Context, width: u32, height: u32, name: &str) {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        gl.read_pixels(
            0,
            0,
            width as i32,
            height as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(&mut pixels),
        );

        let stride = (width * 4) as usize;
        let mut flipped = vec![0u8; pixels.len()];
        for y in 0..height as usize {
            let src_row = &pixels[y * stride..(y + 1) * stride];
            let dst_y = (height as usize - 1) - y;
            flipped[dst_y * stride..(dst_y + 1) * stride].copy_from_slice(src_row);
        }

        let out_dir = r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd";
        let raw_path = format!(r"{}\{}.raw", out_dir, name);
        let _ = std::fs::write(&raw_path, &flipped);
        println!("Capture sauvegardée : {}", raw_path);
    }

    unsafe fn render_scene_frame(&mut self, fb_w: u32, fb_h: u32, t: f32) {
        let (Some(gl), Some(batcher), Some(fonts)) = (
            self.gl.clone(),
            self.batcher.as_mut(),
            self.font_renderer.as_mut(),
        ) else {
            return;
        };

        gl.viewport(0, 0, fb_w as i32, fb_h as i32);
        gl.clear_color(0.01, 0.01, 0.02, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

        if self.state.view_mode == ViewMode::HomeGrid {
            if let Some(pipe) = &mut self.live_pipe {
                gaia::renderer::render_live_home_ui(
                    &gl,
                    pipe,
                    batcher,
                    fonts,
                    &mut self.state,
                    t,
                    fb_w as f32,
                    fb_h as f32,
                );
            }
        } else {
            let is_solar_fullscreen = (self.state.selected_note == 6 && self.state.detail_view.open) || self.state.solar.active;
            if is_solar_fullscreen {
                if let Some(pipe) = &mut self.live_pipe {
                    gl.disable(glow::DEPTH_TEST);
                    gl.disable(glow::BLEND);
                    let aspect = (fb_w as f32 / fb_h as f32).max(0.5);
                    if let Some(ref sg) = pipe.solar_globe {
                        sg.render(&gl, &self.state.solar, aspect, t);
                    }
                }
                fonts.begin();
                let mut solar_text_fn = |s: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                    fonts.queue_text(s, x, y, 20.0 * scale, fb_w as f32, fb_h as f32, col);
                };
                gaia::solar_globe::render_solar_hud(
                    &gl,
                    batcher,
                    &self.state.solar,
                    &mut self.state.solar_hud,
                    fb_w as f32,
                    fb_h as f32,
                    &mut solar_text_fn,
                );
                fonts.flush(&gl);
            } else if self.state.washi_screensaver {
                fonts.begin();
                let mut text_fn = |s: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                    fonts.queue_text(s, x, y, 20.0 * scale, fb_w as f32, fb_h as f32, col);
                };
                gaia::renderer::render_washi_sumie_screensaver(
                    &gl,
                    batcher,
                    &mut self.state.left_header,
                    t,
                    fb_w as f32,
                    fb_h as f32,
                    &mut text_fn,
                );
                fonts.flush(&gl);
            } else {
                let ss_mode = gaia_core::module_prefs::get().screensaver_mode;
                if ss_mode == gaia_core::module_prefs::ScreensaverMode::Slate {
                    // Carte NASA 2K réelle en fond du cadre central Chalkboard (554, 110, 750, 860)
                    if let Some(pipe) = &mut self.live_pipe {
                        if let Some(ref sg) = pipe.solar_globe {
                            let sx = fb_w as f32 / 1920.0;
                            let sy = fb_h as f32 / 1080.0;
                            let vx = (554.0 * sx) as i32;
                            let vw = (750.0 * sx) as i32;
                            let vh = (420.0 * sy) as i32;
                            let vy = (fb_h as i32 - ((110.0 + 420.0) * sy) as i32).max(0);
                            gl.disable(glow::DEPTH_TEST);
                            gl.disable(glow::BLEND);
                            gl.viewport(vx, vy, vw.max(1), vh.max(1));
                            let prev_morph = self.state.solar.map_morph;
                            self.state.solar.map_morph = 1.0;
                            sg.render(&gl, &self.state.solar, vw as f32 / vh.max(1) as f32, t);
                            self.state.solar.map_morph = prev_morph;
                            gl.viewport(0, 0, fb_w as i32, fb_h as i32);
                        }
                    }
                }

                fonts.begin();
                let mut text_fn = |s: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                    fonts.queue_text(s, x, y, 20.0 * scale, fb_w as f32, fb_h as f32, col);
                };

                gaia::renderer::render_interactive_screensaver(
                    &gl,
                    batcher,
                    &mut self.state.left_header,
                    self.state.selected_note,
                    t,
                    fb_w as f32,
                    fb_h as f32,
                    &mut text_fn,
                );
                fonts.flush(&gl);

                if ss_mode == gaia_core::module_prefs::ScreensaverMode::Slate && self.state.detail_view.open {
                    fonts.begin();
                    let mut detail_text_fn = |s: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                        fonts.queue_text(s, x, y, 20.0 * scale, fb_w as f32, fb_h as f32, col);
                    };
                    render_chalkboard_detail_card(
                        &gl,
                        batcher,
                        &self.state.detail_view,
                        fb_w as f32,
                        fb_h as f32,
                        &mut detail_text_fn,
                    );
                    fonts.flush(&gl);
                }
            }
        }
    }

    unsafe fn capture_golden_ppm(&self, out_dir: &str, scene: &str, fb_w: u32, fb_h: u32) {
        let Some(gl) = &self.gl else { return };
        gl.finish();
        let mut pixels = vec![0u8; (fb_w * fb_h * 4) as usize];
        gl.read_pixels(
            0,
            0,
            fb_w as i32,
            fb_h as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(&mut pixels),
        );
        let rgb = gaia_core::golden::rgba_gl_to_downsampled_rgb(
            &pixels,
            fb_w,
            fb_h,
            gaia_core::golden::GOLDEN_W,
            gaia_core::golden::GOLDEN_H,
        );
        let ppm = gaia_core::golden::encode_ppm_p6(
            gaia_core::golden::GOLDEN_W,
            gaia_core::golden::GOLDEN_H,
            &rgb,
        );
        let path = std::path::Path::new(out_dir).join(format!("{}.ppm", scene));
        std::fs::write(&path, &ppm).expect("write golden ppm");
        println!("GOLDEN_CAPTURED scene={} bytes={} path={}", scene, ppm.len(), path.display());
    }

    unsafe fn run_golden_suite(&mut self, out_dir: &str, fb_w: u32, fb_h: u32) {
        std::fs::create_dir_all(out_dir).expect("create golden out dir");
        // Injecte une photo synthétique déterministe pour le mode veille Diaporama
        let synth_rgba = gaia_core::golden::generate_synthetic_slideshow_rgba();
        gaia_core::slideshow_loader::set_override_slide(Some(
            gaia_core::slideshow_loader::LoadedSlide {
                display_name: "GAIA_GOLDEN_TWILIGHT".to_string(),
                idx_1: 1,
                total: 1,
                rgba: Some(("golden://twilight".to_string(), Arc::new(synth_rgba))),
            },
        ));

        let set_ss_mode = |mode: gaia_core::module_prefs::ScreensaverMode| {
            let _ = gaia_core::module_prefs::update(|p| p.screensaver_mode = mode);
        };

        // 1. Accueil (HomeGrid)
        self.state.view_mode = ViewMode::HomeGrid;
        self.state.folders.close();
        self.state.qr_modal_open = false;
        self.state.modules90.open = false;
        self.state.solar.active = false;
        for step in 0..3 {
            self.state.tick(1.0 / 60.0);
            self.render_scene_frame(fb_w, fb_h, 0.25 + step as f32 * (1.0 / 60.0));
        }
        self.capture_golden_ppm(out_dir, "home", fb_w, fb_h);

        // 2. Veille Slate
        set_ss_mode(gaia_core::module_prefs::ScreensaverMode::Slate);
        self.state.view_mode = ViewMode::ChalkboardScreensaver;
        self.state.washi_screensaver = false;
        self.state.detail_view.open = false;
        self.state.solar.active = false;
        self.state.selected_note = 0;
        for _ in 0..2 {
            self.state.tick(1.0 / 60.0);
            self.render_scene_frame(fb_w, fb_h, 1.0);
        }
        self.capture_golden_ppm(out_dir, "slate", fb_w, fb_h);

        // 3. Veille OLED anti-marquage
        set_ss_mode(gaia_core::module_prefs::ScreensaverMode::OledClock);
        for _ in 0..2 {
            self.state.tick(1.0 / 60.0);
            self.render_scene_frame(fb_w, fb_h, 2.0);
        }
        self.capture_golden_ppm(out_dir, "oled", fb_w, fb_h);

        // 4. Veille Diaporama Photos OpenGL
        set_ss_mode(gaia_core::module_prefs::ScreensaverMode::PhotoSlideshow);
        for _ in 0..2 {
            self.state.tick(1.0 / 60.0);
            self.render_scene_frame(fb_w, fb_h, 3.0);
        }
        self.capture_golden_ppm(out_dir, "slideshow", fb_w, fb_h);

        // 5. Globe Solaire 3D
        set_ss_mode(gaia_core::module_prefs::ScreensaverMode::Slate);
        self.state.selected_note = 6;
        self.state.detail_view.open = true;
        self.state.solar.active = true;
        for _ in 0..2 {
            self.state.tick(1.0 / 60.0);
            self.render_scene_frame(fb_w, fb_h, 4.0);
        }
        self.capture_golden_ppm(out_dir, "globe", fb_w, fb_h);

        gaia_core::slideshow_loader::set_override_slide(None);
        println!("GOLDEN_SUITE_OK scenes=5 out_dir={}", out_dir);
    }
}

impl ApplicationHandler for AppDesktop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let is_golden = self.golden_out_dir.is_some();
        let window_attributes = WindowAttributes::default()
            .with_title("GAIA-TV OS — Version Desktop (Full HD 1080p — Pipeline 3 Passes)")
            .with_inner_size(winit::dpi::PhysicalSize::new(1920, 1080))
            .with_decorations(!is_golden)
            .with_visible(!is_golden);

        let template = ConfigTemplateBuilder::new().with_alpha_size(8);
        let display_builder = DisplayBuilder::new().with_window_attributes(Some(window_attributes));

        let (window, gl_config) = display_builder
            .build(event_loop, template, |configs| {
                configs
                    .reduce(|accum, config| {
                        if is_golden {
                            if config.num_samples() < accum.num_samples() {
                                config
                            } else {
                                accum
                            }
                        } else if config.num_samples() > accum.num_samples() {
                            config
                        } else {
                            accum
                        }
                    })
                    .unwrap()
            })
            .expect("EGL/WGL Config");

        let window = Arc::new(window.expect("Window creation"));
        let raw_window_handle = window.window_handle().unwrap().as_raw();

        let gl_display = gl_config.display();
        let context_attributes = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .build(Some(raw_window_handle));

        // SAFETY: gl_display et config GL valides issus de glutin::Display.
        let not_current_gl_context = unsafe {
            gl_display
                .create_context(&gl_config, &context_attributes)
                .expect("OpenGL 3.3 Context creation")
        };

        let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            raw_window_handle,
            NonZeroU32::new(1920).unwrap(),
            NonZeroU32::new(1080).unwrap(),
        );

        // SAFETY: handle de fenêtre winit vivant pendant toute la durée de gl_surface.
        let gl_surface = unsafe {
            gl_display
                .create_window_surface(&gl_config, &attrs)
                .expect("GL Window Surface")
        };

        let gl_context = not_current_gl_context
            .make_current(&gl_surface)
            .expect("make_current");

        let _ = gl_surface.set_swap_interval(&gl_context, SwapInterval::Wait(NonZeroU32::new(1).unwrap()));

        // SAFETY: contexte OpenGL 3.3 courant sur le thread principal avant chargement des pointeurs GL.
        let gl = unsafe {
            Arc::new(glow::Context::from_loader_function(|s| {
                gl_display.get_proc_address(std::ffi::CString::new(s).unwrap().as_c_str())
            }))
        };

        // SAFETY: contexte OpenGL 3.3 courant sur le thread principal lors de l'appel glow.
        unsafe {
            self.init_gl(gl, 1920, 1080);
        }

        if let Some(out_dir) = self.golden_out_dir.clone() {
            let size = window.inner_size();
            let fb_w = size.width.max(1);
            let fb_h = size.height.max(1);
            self.window = Some(window);
            self.gl_context = Some(gl_context);
            self.gl_surface = Some(gl_surface);
            // SAFETY: contexte OpenGL 3.3 courant sur le thread principal lors de la capture golden.
            unsafe {
                self.run_golden_suite(&out_dir, fb_w, fb_h);
            }
            event_loop.exit();
            return;
        }

        window.set_visible(true);
        window.focus_window();
        self.window = Some(window);
        self.gl_context = Some(gl_context);
        self.gl_surface = Some(gl_surface);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let (Some(gl), Some(surface), Some(context)) = (&self.gl, &self.gl_surface, &self.gl_context) {
                    if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
                        surface.resize(context, w, h);
                        // SAFETY: contexte OpenGL 3.3 courant sur le thread principal lors de l'appel glow.
                        unsafe {
                            gl.viewport(0, 0, size.width as i32, size.height as i32);
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(win) = &self.window {
                    let size = win.inner_size();
                    if size.width > 0 && size.height > 0 {
                        let lx = (position.x as f32 / size.width as f32) * 1920.0;
                        let ly = (position.y as f32 / size.height as f32) * 1080.0;
                        self.cursor_px = [lx, ly];
                        if self.state.qr_modal_open {
                            // Ne pas modifier l'arrière-plan quand la modale QR est ouverte
                        } else if self.state.modules90.open {
                            let (gx0, gy0, cw, ch, gx, gy) = (336.0, 320.0, 404.0, 98.0, 18.0, 14.0);
                            for i in 0..15usize {
                                let x = gx0 + ((i % 3) as f32) * (cw + gx);
                                let y = gy0 + ((i / 3) as f32) * (ch + gy);
                                if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                                    self.state.modules90.selected_idx = i;
                                    break;
                                }
                            }
                        } else if self.state.view_mode == ViewMode::HomeGrid {
                            if self.state.folders.is_open() {
                                if let Some(idx) = hit_test_modal_card(self.state.folders.active_folder, self.state.folders.selected_idx, lx, ly) {
                                    self.state.folders.selected_idx = idx;
                                }
                            } else {
                                for (i, tile) in BENTO_TILES.iter().enumerate() {
                                    let r = tile.rect;
                                    if lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h {
                                        self.state.selected_tile = i;
                                        self.state.header_focus = None;
                                        break;
                                    }
                                }
                            }
                        } else if !self.state.detail_view.open && !self.state.washi_screensaver {
                            for idx in 0..4usize {
                                let cy = 110.0 + (idx as f32) * 214.0;
                                if lx >= 1340.0 && lx <= 1856.0 && ly >= cy && ly <= cy + 192.0 {
                                    self.state.selected_note = idx;
                                    self.state.detail_view.selected_note = idx;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / 30.0,
                };
                let is_solar_fullscreen = (self.state.selected_note == 6 && self.state.detail_view.open) || self.state.solar.active;
                if self.state.qr_modal_open || self.state.modules90.open {
                    // Bloquer le défilement de l'arrière-plan quand une modale est ouverte
                } else if is_solar_fullscreen {
                    self.state.solar.apply_stick_or_dpad(0.0, 0.0, dy * 2.0, 0.033);
                } else if dy > 0.1 {
                    self.state.nav_up();
                } else if dy < -0.1 {
                    self.state.nav_down();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                match button {
                    MouseButton::Left => {
                        let [lx, ly] = self.cursor_px;
                        if self.state.modules90.open {
                            let pw = 1320.0;
                            let ph = 700.0;
                            let px0 = (1920.0 - pw) * 0.5;
                            let py0 = (1080.0 - ph) * 0.5 + 14.0;
                            if lx < px0 || lx > px0 + pw || ly < py0 || ly > py0 + ph {
                                self.state.modules90.open = false;
                            } else {
                                let (tab_w, tab_h, tab_gx, tabs_x0, tabs_y) = (198.0, 36.0, 12.0, px0 + 36.0, py0 + 62.0);
                                let mut hit = false;
                                for f in 0..6 {
                                    let tx = tabs_x0 + (f as f32) * (tab_w + tab_gx);
                                    if lx >= tx && lx <= tx + tab_w && ly >= tabs_y && ly <= tabs_y + tab_h {
                                        self.state.modules90.selected_family = f;
                                        hit = true;
                                        break;
                                    }
                                }
                                if !hit {
                                    let (cw, ch, gx, gy) = (404.0, 98.0, 18.0, 14.0);
                                    let gx0 = px0 + (pw - (cw * 3.0 + gx * 2.0)) * 0.5;
                                    let gy0 = py0 + 116.0;
                                    for i in 0..15 {
                                        let x = gx0 + ((i % 3) as f32) * (cw + gx);
                                        let y = gy0 + ((i / 3) as f32) * (ch + gy);
                                        if lx >= x && lx <= x + cw && ly >= y && ly <= y + ch {
                                            self.state.modules90.selected_idx = i;
                                            let fam = self.state.modules90.selected_family;
                                            let spec = gaia::modules_90::family_modules(fam)[i];
                                            let (title, msg) = self.state.modules90.execute_module(spec.id);
                                            let col = gaia::modules_90::ModuleFamily::ALL[fam % 6].accent_rgb();
                                            self.state.future.notifications.push(title, msg, col, 3.0);
                                            break;
                                        }
                                    }
                                }
                            }
                        } else if self.state.qr_modal_open {
                            let mx = (1920.0 - 460.0) * 0.5;
                            let my = (1080.0 - 520.0) * 0.5;
                            if lx < mx || lx > mx + 460.0 || ly < my || ly > my + 520.0 {
                                self.state.qr_modal_open = false;
                            }
                        } else if self.state.view_mode == ViewMode::HomeGrid {
                            if self.state.folders.is_open() {
                                if let Some(idx) = hit_test_modal_card(self.state.folders.active_folder, self.state.folders.selected_idx, lx, ly) {
                                    self.state.folders.selected_idx = idx;
                                    self.handle_confirm();
                                } else {
                                    let px0 = (1920.0 - 1040.0) * 0.5;
                                    let py0 = (1080.0 - 480.0) * 0.5 + 16.0;
                                    if lx < px0 || lx > px0 + 1040.0 || ly < py0 || ly > py0 + 480.0 {
                                        self.state.on_back();
                                    }
                                }
                            } else if lx >= 1588.0 && lx <= 1660.0 && ly >= 17.0 && ly <= 67.0 {
                                self.state.toggle_qr_modal();
                            } else if lx >= 1672.0 && lx <= 1744.0 && ly >= 17.0 && ly <= 67.0 {
                                self.state.trigger_solar_tour();
                            } else if lx >= 1756.0 && lx <= 1828.0 && ly >= 17.0 && ly <= 67.0 {
                                self.state.view_mode = ViewMode::ChalkboardScreensaver;
                                self.state.selected_note = 6;
                                self.state.detail_view.open = true;
                                self.state.solar.active = true;
                            } else {
                                for (i, tile) in BENTO_TILES.iter().enumerate() {
                                    let r = tile.rect;
                                    if lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h {
                                        self.state.selected_tile = i;
                                        self.state.header_focus = None;
                                        self.handle_confirm();
                                        break;
                                    }
                                }
                            }
                        } else if self.state.solar.active || (self.state.selected_note == 6 && self.state.detail_view.open) {
                            self.state.solar.step_country(1);
                        } else if self.state.washi_screensaver {
                            self.state.view_mode = ViewMode::HomeGrid;
                        } else {
                            self.handle_confirm();
                        }
                    }
                    MouseButton::Right => {
                        self.state.on_back();
                    }
                    _ => {}
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key_code),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                if self.state.qr_modal_open {
                    match key_code {
                        KeyCode::Escape | KeyCode::Backspace | KeyCode::KeyQ | KeyCode::Enter | KeyCode::Space => {
                            self.state.qr_modal_open = false;
                        }
                        _ => {}
                    }
                    return;
                }
                if self.state.modules90.open {
                    match key_code {
                        KeyCode::Escape | KeyCode::Backspace | KeyCode::KeyM => self.state.modules90.open = false,
                        KeyCode::ArrowLeft => self.state.modules90.move_grid(-1, 0),
                        KeyCode::ArrowRight => self.state.modules90.move_grid(1, 0),
                        KeyCode::ArrowUp => self.state.modules90.move_grid(0, -1),
                        KeyCode::ArrowDown => self.state.modules90.move_grid(0, 1),
                        KeyCode::PageUp | KeyCode::BracketRight => self.state.modules90.next_family(1),
                        KeyCode::PageDown | KeyCode::BracketLeft => self.state.modules90.next_family(-1),
                        KeyCode::Enter | KeyCode::Space => {
                            let fam = self.state.modules90.selected_family;
                            let idx = self.state.modules90.selected_idx.min(14);
                            let spec = gaia::modules_90::family_modules(fam)[idx];
                            let (title, msg) = self.state.modules90.execute_module(spec.id);
                            let col = gaia::modules_90::ModuleFamily::ALL[fam % 6].accent_rgb();
                            self.state.future.notifications.push(title, msg, col, 3.0);
                        }
                        _ => {}
                    }
                    return;
                }
                match key_code {
                    KeyCode::ArrowLeft => {
                        self.state.nav_left();
                    }
                    KeyCode::ArrowRight => {
                        self.state.nav_right();
                    }
                    KeyCode::ArrowUp => {
                        self.state.nav_up();
                    }
                    KeyCode::ArrowDown => {
                        self.state.nav_down();
                    }
                    KeyCode::Enter | KeyCode::Space => {
                        self.handle_confirm();
                    }
                    KeyCode::Escape | KeyCode::Backspace => {
                        self.state.on_back();
                    }
                    KeyCode::F12 => {
                        self.state.future.toggle_diag();
                    }
                    KeyCode::F10 => {
                        self.state.future.cycle_profile();
                    }
                    KeyCode::F9 => {
                        self.state.future.cycle_color_profile();
                    }
                    KeyCode::F8 => {
                        let on = !self.state.future.smart_home[0].active;
                        self.state.future.smart_home[0].active = on;
                        let msg = if on { "Salon LED : ALLUMÉ (80%)" } else { "Salon LED : ÉTEINT" };
                        self.state.future.notifications.push("Domotique (Phase 12)", msg, [0.35, 0.92, 0.68], 2.8);
                    }
                    KeyCode::PageUp | KeyCode::BracketRight => {
                        self.state.future.cec_earc.adjust_volume(5);
                    }
                    KeyCode::PageDown | KeyCode::BracketLeft => {
                        self.state.future.cec_earc.adjust_volume(-5);
                    }
                    KeyCode::KeyC => {
                        self.state.trigger_solar_tour();
                    }
                    KeyCode::Tab | KeyCode::KeyT => {
                        self.state.view_mode = match self.state.view_mode {
                            ViewMode::HomeGrid => ViewMode::ChalkboardScreensaver,
                            ViewMode::ChalkboardScreensaver => {
                                self.state.detail_view.open = false;
                                self.state.solar.active = false;
                                ViewMode::HomeGrid
                            }
                        };
                    }
                    KeyCode::Equal | KeyCode::NumpadAdd => {
                        if self.state.solar.active || (self.state.selected_note == 6 && self.state.detail_view.open) {
                            self.state.solar.apply_stick_or_dpad(0.0, 0.0, 2.0, 0.033);
                        }
                    }
                    KeyCode::Minus | KeyCode::NumpadSubtract => {
                        if self.state.solar.active || (self.state.selected_note == 6 && self.state.detail_view.open) {
                            self.state.solar.apply_stick_or_dpad(0.0, 0.0, -2.0, 0.033);
                        }
                    }
                    KeyCode::KeyG => {
                        self.state.folders.close();
                        self.state.view_mode = ViewMode::ChalkboardScreensaver;
                        self.state.selected_note = 6;
                        self.state.detail_view.open = true;
                        self.state.solar.active = true;
                    }
                    KeyCode::KeyN => {
                        let prev = gaia::renderer::ASTRO_NIGHT_RED.load(std::sync::atomic::Ordering::Relaxed);
                        gaia::renderer::ASTRO_NIGHT_RED.store(!prev, std::sync::atomic::Ordering::Relaxed);
                    }
                    KeyCode::KeyQ => {
                        self.state.toggle_qr_modal();
                    }
                    KeyCode::KeyM => {
                        if self.state.view_mode != ViewMode::HomeGrid {
                            self.state.view_mode = ViewMode::HomeGrid;
                            self.state.detail_view.open = false;
                            self.state.solar.active = false;
                        }
                        self.state.modules90.toggle_open();
                    }
                    KeyCode::KeyV => {
                        self.state.washi_screensaver = !self.state.washi_screensaver;
                    }
                    KeyCode::KeyP => {
                        self.screenshot_requested = true;
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                let dt = self.last_frame.elapsed().as_secs_f32();
                self.last_frame = Instant::now();
                self.state.tick(dt);
                self.frame_counter += 1;

                let (fb_w, fb_h) = self
                    .window
                    .as_ref()
                    .map(|w| {
                        let s = w.inner_size();
                        (s.width.max(1), s.height.max(1))
                    })
                    .unwrap_or((1920, 1080));

                if self.gl.is_some() && self.gl_surface.is_some() && self.gl_context.is_some() {
                    let t = self.start_time.elapsed().as_secs_f32();
                    // SAFETY: contexte OpenGL 3.3 courant sur le thread principal lors de l'appel glow.
                    unsafe {
                        self.render_scene_frame(fb_w, fb_h, t);

                        // Séquence de test automatique espacée (évite le debounce 220ms)
                        if self.auto_test_mode {
                            if let Some(gl) = self.gl.clone() {
                                match self.frame_counter {
                                    10 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_01_home");
                                        self.state.toggle_qr_modal();
                                    }
                                    18 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_08_qr_remote");
                                        self.state.qr_modal_open = false;
                                        self.state.modules90.open = true;
                                    }
                                    24 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_09_modules90");
                                        self.state.modules90.open = false;
                                        self.state.folders.open(ActiveFolderKind::Video);
                                    }
                                    30 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_02_video_folder");
                                        self.state.folders.open(ActiveFolderKind::Games);
                                    }
                                    50 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_03_games_folder");
                                        self.state.folders.open(ActiveFolderKind::Gaia);
                                    }
                                    70 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_04_gaia_folder");
                                        self.state.folders.close();
                                        self.state.view_mode = ViewMode::ChalkboardScreensaver;
                                    }
                                    90 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_05_chalkboard_zen");
                                        self.state.detail_view.open = true;
                                    }
                                    110 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_06_chalkboard_detail");
                                        self.state.selected_note = 6;
                                        self.state.detail_view.open = true;
                                        self.state.solar.active = true;
                                    }
                                    130 => {
                                        self.save_screenshot_named(&gl, fb_w, fb_h, "screen_pc_07_solar_globe");
                                        println!("TOUTES LES CAPTURES DE VALIDATION DU NOUVEAU SYSTÈME SONT TERMINÉES AVEC SUCCÈS !");
                                        event_loop.exit();
                                    }
                                    _ => {}
                                }
                            }
                        }

                        if self.screenshot_requested {
                            self.screenshot_requested = false;
                            if let Some(gl) = self.gl.clone() {
                                self.save_screenshot_named(&gl, 1920, 1080, "screen_pc_manual");
                            }
                        }

                        if let (Some(surface), Some(context)) = (&self.gl_surface, &self.gl_context) {
                            let _ = surface.swap_buffers(context);
                        }
                    }
                }
            }
            _ => {}
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("gaia-pc {} (GAIA-TV OS Desktop/HTPC)", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Usage: gaia-pc [--golden <dir>] [--auto-test] [--version] [--help]");
        return;
    }
    env_logger::init();
    if args.iter().any(|a| a == "--golden") {
        if std::env::var("GAIA_FIXED_UNIX_SECS").is_err() {
            std::env::set_var(
                "GAIA_FIXED_UNIX_SECS",
                gaia_core::golden::GOLDEN_FIXED_UNIX_SECS.to_string(),
            );
        }
        if std::env::var("GAIA_FILES_DIR").is_err() {
            let tmp_files = std::env::temp_dir().join("gaia_golden_files_dir");
            let _ = std::fs::create_dir_all(&tmp_files);
            std::env::set_var("GAIA_FILES_DIR", tmp_files);
        }
        if std::env::var("GAIA_GOLDEN_PROCEDURAL_BG").is_err() {
            std::env::set_var("GAIA_GOLDEN_PROCEDURAL_BG", "1");
        }
    }
    println!("Démarrage GAIA-TV OS (Version PC Desktop Test — Pipeline 3 Passes)...");
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = AppDesktop::default();
    event_loop.run_app(&mut app).unwrap();
}

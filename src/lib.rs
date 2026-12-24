//! GAIA-TV OS v2 — Phases 1 à 5 Complètes
//! - Phase 1 : HUD Typographique 0-Alloc (Nom du cube, Heure Québec, Temp SoC, Guide Bas, Mode Nuit)
//! - Phase 2 : Liaison sécurisée dlsym vers libdoom1993.so + Sticks Xbox Elite 2 + Vibrator
//! - Phase 3 : Android TV 12 WatchNextPrograms & AudioManager live
//! - Phase 4 : Braises Manga 3D, Gouttes d'huile sous le cube actif, Impact Frame Noir & Blanc
//! - Phase 5 : Cache Binaire Shader PowerVR (GL_PROGRAM_BINARY_OES) & Config .gaia

#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)] // Justification: wrappers OpenGL glow internes ; chaque bloc unsafe porte un // SAFETY:

pub mod astro;
pub mod gaia_cmd;
pub mod render;
pub mod salon_hub;
pub mod salon_scenes;
pub mod cec;
pub mod allm;
pub mod gaia_phases_1_20 {
    pub use crate::salon_hub::*;
}
pub mod gaia_phases_21_30 {
    pub use crate::salon_scenes::*;
}
pub mod gaia_future {
    pub use crate::allm::*;
}
pub mod paths;
pub mod radial_ui;
pub mod chalkboard_news;
pub mod city_config;
pub mod dlna_tv;
#[cfg(target_os = "android")]
mod recent_targets;
pub mod prefs;
pub mod audio;
pub mod doom_3d;
pub mod doom_sfx;
#[cfg(target_os = "android")]
pub mod audio_music;
#[cfg(target_os = "android")]
mod doom_fps;
pub mod hd_textures;
pub mod wad_textures;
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
pub mod shader_hotreload;
pub mod bento_layout;
pub mod bento_renderer;
pub mod tile_config;
pub mod automation_links;
pub use gaia_core::{
    frame_profiler, notif_toast, pomodoro_focus, presence_habits, profiles, ring_log, sleep_timer,
    thermal_governor,
};
pub use gaia_audio::{
    audio_spectrum, binaural_engine, breathing_zen, generative_music, mod_tracker, room_acoustics,
};
pub use gaia_companion::{
    mdns_responder, mqtt_lite, qr_remote, second_screen, web_remote_html, wol,
};
pub use gaia_retro::{app_grid, libretro_bridge};
pub mod vpn_tunnel;
pub mod voice_local;
pub mod accounts;
pub mod hud_data;
pub mod hud_overlay;
pub mod fail_safe;
pub mod powervr_cache;
pub mod usb_scanner;
pub mod jni_bridge;
pub mod modules_90;
pub mod astro_events;
pub mod procedural_art;
pub mod sumie_physics;
pub mod convars;
pub mod pvs_culling;
pub mod gaia_persist;
pub mod color_grading;
pub mod media_oes;
pub mod render_advanced;
pub mod world_news_bridge;
pub mod engine3d_core;
pub mod folder_navigation;
pub mod folder_catalog;
pub mod ambilight_udp;
pub mod blackout_view;
pub mod http;
pub mod http_server;
pub mod panel_details;
pub mod folder_view_renderer;
pub mod gaia_main_loop;
pub use font_renderer::WeatherDay;
pub use app_grid::GAME_HUB_ITEMS;
pub mod app_state;
#[cfg(target_os = "android")]
pub mod boot;
#[cfg(target_os = "android")]
mod app_input;
#[cfg(target_os = "android")]
pub mod jni_exports;

pub use app_state::*;
#[cfg(target_os = "android")]
pub use boot::FRAGMENT_SHADER_SRC;
pub use http_server::{extract_ha_entities_json, verify_pin_match};

#[cfg(target_os = "android")]
use ambilight_udp::send_ambilight_chalkboard;
#[cfg(target_os = "android")]
use glow::HasContext;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(target_os = "android")]
use std::sync::Arc;
#[cfg(target_os = "android")]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(target_os = "android")]
use winit::application::ApplicationHandler;
#[cfg(target_os = "android")]
use winit::event::{ElementState, WindowEvent};
#[cfg(target_os = "android")]
use winit::event_loop::{ActiveEventLoop, ControlFlow};
#[cfg(target_os = "android")]
use winit::keyboard::{Key, NamedKey, NativeKeyCode, PhysicalKey};
#[cfg(target_os = "android")]
use winit::window::{Window, WindowId};

#[cfg(target_os = "android")]
impl GaiaApp {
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
            LAST_MEASURED_FPS.store(self.current_fps, std::sync::atomic::Ordering::Relaxed);
            self.fps_frames = 0;
            self.fps_last_tick = now;
            log::info!("GAIA-PERF: {} FPS mesurés", self.current_fps);
            self.refresh_hud_buffers();
        }

        // Phase 2 : Lecture optionnelle de repli des axes ADB (toutes les 30 frames, 0 stall GPU)
        if self.frame_counter.is_multiple_of(30) {
            let axis_path = crate::paths::AXIS_CMD_PATH;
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
        if (web_launch as usize) < GAME_HUB_ITEMS.len() {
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
                    if let Some(pos) = GAME_HUB_ITEMS.iter().position(|g| g.id == "doom1") {
                        self.game_hub.selected = pos;
                    }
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
                38 => {
                    self.shell.qr_modal_open = false;
                    self.shell.modules90.open = false;
                    self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    self.shell.folders.open(crate::folders::ActiveFolderKind::DlnaBrowser);
                    crate::dlna_tv::open_and_scan();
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
        if self.frame_counter.is_multiple_of(300) {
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

            if let Ok(status) = std::fs::read_to_string(crate::paths::TV_STATUS_PATH) {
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

        if doom_fps::take_pending_enter_3d() {
            gaia_retro::doom_config::set_render_mode(gaia_retro::doom_config::RENDER_MODE_3D_HARDWARE);
            self.in_doom_fps = true;
            self.audio.set_zone(2);
            log::info!("GAIA-DOOM-3D : Entrée directe en mode GZDoom 3D Hardware GLES3");
        }

        if self.in_doom_fps {
            s.set_target_fps_hw(60);
            let t_now = self.start_time.elapsed().as_secs_f32();
            // SAFETY: contexte GLES 3.2 courant sur le thread principal Android ; handles créés dans init_gl.
            unsafe {
                s.doom_fps.draw_frame(&s.gl, t_now, Some(s.hd_tex), s.wad_tex);
                if gaia_retro::doom_config::get_render_mode() == gaia_retro::doom_config::RENDER_MODE_3D_HARDWARE {
                    crate::doom_3d::draw_3d_hud(&s.gl, &mut s.ui_batcher, &mut s.fonts, 1920.0, 1080.0);
                }
            }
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

        // SAFETY: contexte GLES 3.2 courant sur le thread principal Android ; handles créés dans init_gl.
        unsafe {
            s.gl.clear_color(0.008, 0.011, 0.018, 1.0);
            s.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        // SAFETY: contexte GLES 3.2 courant sur le thread principal Android ; handles créés dans init_gl.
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
                    if self.frame_counter.is_multiple_of(60) {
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

        let temp_c = if self.frame_counter.is_multiple_of(120) {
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
        // Apres resume, suspended a detruit la surface EGL : sans RedrawRequested explicite,
        // la surface peut rester noire jusqu'a un evenement externe. On force un premier frame.
        if let Some(w) = &self.window {
            w.request_redraw();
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
                    // SAFETY: contexte GLES 3.2 courant sur le thread principal Android ; handles créés dans init_gl.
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
        if crate::convars::is_audio_blackout() || (!active_anim && self.shell.last_activity.elapsed().as_secs_f32() >= 10.0) {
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

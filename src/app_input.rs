//! GAIA-TV OS — Entrées Télécommande/Manette, Lancement & HUD Texte (`src/app_input.rs`, Lot 10.2)

#![cfg(target_os = "android")]

use crate::ambilight_udp::send_ambilight_udp;
use crate::app_grid::{GridAction, APPS, GAME_HUB_ITEMS, GRID_COLS, GRID_ROWS};
use crate::app_state::{
    get_quebec_hm_and_solar, GaiaApp, CONFIG_GAIA_PATH, REAL_AUDIO_RMS_MILLI,
};
use crate::boot::encode_hud_line;
use crate::doom_fps;
use crate::gaia_phases_1_20;
use glow::HasContext;
use std::sync::atomic::Ordering;
use std::time::Instant;

#[allow(dead_code)] // Méthodes de commandes télécommande / HUD exposées au loop principal
impl GaiaApp {
    pub fn toggle_quality_mode(&mut self) {
        let _ = self.phases_ctrl.toggle_quality();
        self.quality_mode = self.phases_ctrl.quality == gaia_phases_1_20::QualityMode::Detaille;
        let label = self.phases_ctrl.quality.label();
        log::info!("GAIA-QUALITY -> Mode actif : {}", label);
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    pub(crate) fn launch_selected_game_hub_item(&mut self) {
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

        if item.core == "cloud" || item.target.starts_with("CLOUD_GAME:") {
            log::info!("GAIA-HUB -> Lancement Cloud Gaming ({} -> {})", item.title, item.target);
            crate::ipc_ram::send_abstract_ipc(item.target);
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

    pub(crate) fn refresh_hud_buffers(&mut self) {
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
                        "gamepass" => "GAMEPASS",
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

    pub(crate) fn upload_mesh(&mut self, verts: &[f32], wad_mode: bool) {
        if let Some(s) = &mut self.state {
            // SAFETY: contexte GLES 3.2 courant sur le thread rendu et VBO créé lors de init_gl.
            unsafe {
                s.gl.bind_buffer(glow::ARRAY_BUFFER, Some(s.vbo));
                s.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(verts), glow::STATIC_DRAW);
                s.vertex_count = (verts.len() / 4) as i32;
            }
            self.in_wad_mode = wad_mode;
        }
    }

    pub(crate) fn trigger_oil_ripple(&mut self, rms_milli: u32) {
        let (tx, tz) = self.grid_state.current_world_coords();
        let now = self.start_time.elapsed().as_secs_f32();
        self.shockwave = [tx, tz, now];
        REAL_AUDIO_RMS_MILLI.store(rms_milli, Ordering::Relaxed);
        self.last_move_time = Instant::now();
    }

    pub(crate) fn toggle_night_mode(&mut self) {
        self.phases_ctrl.toggle_night_mode();
        self.night_mode = self.phases_ctrl.night_mode;
        let _ = std::fs::write(CONFIG_GAIA_PATH, format!("night={}\n", if self.night_mode { 1 } else { 0 }));
        send_ambilight_udp(&self.ambilight_sock, self.grid_state.row, self.night_mode);
        self.audio.trigger_chime();
        self.refresh_hud_buffers();
    }

    pub(crate) fn jump_to_cell(&mut self, col: usize, row: usize) {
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

    pub(crate) fn execute_radial_seal_action(&mut self) {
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
                let _ = std::fs::write(crate::paths::LAUNCH_CMD_PATH, format!("RETRO:{}\n", path));
            }
            self.audio.trigger_door_open();
            self.refresh_hud_buffers();
        }
    }

    pub(crate) fn launch_selected_lib_item(&mut self) {
        if let Some(item) = self.lib_menu.current_item() {
            let path = item.full_path.clone();
            log::info!("GAIA-LIB -> Planification lancement : {}", path);
            self.pending_launch_path = Some(path);
            self.close_free_library();
        }
    }

    pub(crate) fn handle_launch_target(&mut self, target: crate::spatial_os::LaunchTarget) {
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
                let p_internal = format!("{}/wads/{}", crate::paths::files_dir(), fname);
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
                } else if act == "netstream" {
                    self.shell.toggle_qr_modal();
                    crate::notif_toast::push(
                        "NetStream RTSP : ouvrez /netstream sur :8080",
                        crate::notif_toast::NotifKind::Info,
                    );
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
                        "betterxcloud" => Some(("betterxcloud", "https://github.com/redphx/better-xcloud-android/releases/latest/download/better-xcloud-android.apk", "BetterXCloud.apk", "0")),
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

        if (19..=22).contains(&key_code) {
            let off = crate::city_config::get().utc_offset_hours();
            let hf = crate::day_cycle::compute_real_day_atmosphere(off, 0.0).hour_f;
            crate::audio::trigger_karplus_dpad(hf, (key_code as usize) + self.shell.selected_tile);
        }

        if self.shell.dev_console.push_key(key_code) {
            let open = gaia_core::dev_console::is_open();
            crate::ring_log::push_log(
                crate::ring_log::LogLevel::Info,
                99,
                if open { "DevConsole OPEN (Konami)" } else { "DevConsole CLOSED" },
            );
            crate::notif_toast::push(
                if open { "🛠 Console Dev activée" } else { "Console Dev fermée" },
                crate::notif_toast::NotifKind::Info,
            );
        }

        if crate::prefs::get().is_active() {
            match key_code {
                21 | 22 => {
                    let _ = crate::prefs::handle_onboarding_action("cycle");
                    self.audio.trigger_chime();
                    return;
                }
                23 | 66 | 96 => {
                    let st = crate::prefs::handle_onboarding_action("next");
                    self.audio.trigger_chime();
                    if !st.is_active() {
                        crate::notif_toast::push("✅ Configuration GAIA-TV prête", crate::notif_toast::NotifKind::Success);
                    }
                    return;
                }
                4 | 97 | 111 => {
                    let _ = crate::prefs::handle_onboarding_action("skip");
                    self.audio.trigger_chime();
                    return;
                }
                _ => {}
            }
        }

        if crate::convars::is_audio_blackout() {
            crate::convars::set_audio_blackout(false);
            self.audio.trigger_chime();
            crate::notif_toast::push("☀️ Écran réactivé", crate::notif_toast::NotifKind::Info);
            return;
        }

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
                23 | 66 | 96 | 99 => {
                    crate::doom_3d::trigger_use_3d();
                    doom_fps::pulse_use();
                }
                100 | 105 => {
                    crate::doom_3d::trigger_fire_3d();
                    doom_fps::pulse_fire();
                }
                166 => crate::doom_3d::pulse_input_bit(crate::doom_3d::BIT_LOOK_UP, 10),
                167 => crate::doom_3d::pulse_input_bit(crate::doom_3d::BIT_LOOK_DOWN, 10),
                82 | 106 => {
                    let m = gaia_retro::doom_config::cycle_render_mode();
                    crate::notif_toast::push(
                        &format!("[GZDoom] Mode : {}", gaia_retro::doom_config::render_mode_label(m)),
                        crate::notif_toast::NotifKind::Info,
                    );
                }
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
                    if self.shell.folders.active_folder == crate::folders::ActiveFolderKind::DlnaBrowser
                        && crate::dlna_tv::navigate_back()
                    {
                        self.shell.folders.selected_idx = 0;
                        self.audio.trigger_footstep();
                        return;
                    }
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
}

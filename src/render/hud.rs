//! GAIA-TV OS — Rendu Principal de l'Accueil Bento & Bandeau Supérieur (`src/render/hud.rs`, Lot 10.1)

use crate::render::hud_cache::{
    collect_upcoming_cal_events, count_upcoming_cal_events, parse_fr_day_month,
    read_ha_indoor_temp_cached, read_hud_telemetry_cached, read_net_online_cached,
    read_postit_cached, render_dev_console_overlay, render_floating_toast, ASTRO_NIGHT_RED,
    CALIB_PATTERN_MODE,
};
use crate::render::hud_widgets::{
    render_ambient_hud_widgets, render_optical_and_diag_overlays, render_post_fx_world_clock_and_ctx,
};
use crate::render::modals::{
    render_large_glass_folder_modal, render_modules90_catalog_modal, render_onboarding_overlay,
    render_qr_remote_modal,
};
use crate::renderer::{fmt_stack_str, LiveHomePipeline, StackBuf, ZeroAllocUiBatcher};

pub(crate) fn format_recent_target_label(kind: &str, target: &str) -> String {
    let first_part = target.split(',').next().unwrap_or(target);
    let k = kind.trim().to_ascii_lowercase();
    if k == "wad" {
        let file = first_part.rsplit(['/', '\\', ':']).next().unwrap_or(first_part);
        let stem = file.split('.').next().unwrap_or(file).to_ascii_lowercase();
        let nice = match stem.as_str() {
            "freedoom1" | "freedoom2" | "freedoom" => "Freedoom".to_string(),
            "doom" | "doom1" | "doom2" => "DOOM".to_string(),
            other => {
                let mut cs = other.chars();
                match cs.next() {
                    Some(c) => format!("{}{}", c.to_ascii_uppercase(), cs.as_str()),
                    None => "DOOM".to_string(),
                }
            }
        };
        return format!("Jeu : {}", nice);
    }
    if k == "hdmi" {
        let port = first_part
            .trim()
            .to_ascii_uppercase()
            .replace("HDMI", "HDMI ");
        return format!("Source : {}", port.replace("  ", " ").trim());
    }
    let raw_lbl = first_part.rsplit(['/', ':']).next().unwrap_or(first_part);
    let lower = raw_lbl.to_ascii_lowercase();
    let nice = if lower.contains("smarttube") {
        "SmartTube"
    } else if lower.contains("netflix") {
        "Netflix"
    } else if lower.contains("youtube") {
        "YouTube"
    } else if lower.contains("vlc") {
        "VLC"
    } else if lower.contains("kodi") {
        "Kodi"
    } else if lower.contains("jellyfin") {
        "Jellyfin"
    } else if lower.contains("plex") {
        "Plex"
    } else if lower.contains("prime") {
        "Prime"
    } else if lower.contains("retroarch") {
        "RetroArch"
    } else {
        raw_lbl.split('.').nth(1).unwrap_or(raw_lbl)
    };
    format!("Reprendre : {}", nice)
}

pub unsafe fn render_live_home_ui(

    gl: &glow::Context,

    pipe: &mut LiveHomePipeline,

    batcher: &mut ZeroAllocUiBatcher,

    fonts: &mut crate::font_renderer::FontRenderer,

    shell: &mut crate::app_shell::AppShellState,

    t: f32,

    vp_w: f32,

    vp_h: f32,

) {

    use glow::HasContext;

    use crate::bento_layout::{BENTO_TILES, VIDEO_THUMBS};

    shell.left_header.sync_datetime_if_changed();

    pipe.poll_now_playing_if_needed();

    let now_inst = std::time::Instant::now();
    let dt = pipe
        .last_frame_inst
        .map(|prev| now_inst.duration_since(prev).as_secs_f32().clamp(0.001, 0.05))
        .unwrap_or(0.016);
    pipe.last_frame_inst = Some(now_inst);

    let tour_offset_secs = shell.tick_solar_tour(dt);
    let now_secs = gaia_core::clock::unix_secs_now() as i64;
    let w_snap = crate::live_weather::read_live_weather_snapshot();
    let (_, _, w_cloud_01) = if w_snap.ready { crate::renderer::wmo_to_weather_fx(w_snap.current_wmo) } else { (0.0, 0.0, 0.0) };
    let mut atmo = crate::day_cycle::compute_day_atmosphere_at(now_secs + tour_offset_secs, -5, w_cloud_01);
    let sleep_dim = if shell.modules90.sleep_timer_secs > 0.0 && shell.modules90.sleep_timer_secs < 60.0 {
        (shell.modules90.sleep_timer_secs / 60.0).clamp(0.18, 1.0)
    } else {
        1.0
    };
    atmo.exposure = (atmo.exposure * shell.future.settings.color_profile.exposure_bias() * shell.presence.dim_factor() * sleep_dim).clamp(0.15, 1.35);
    let auto_night_now = crate::convars::is_auto_night_enabled() && atmo.solar_elevation_deg < -2.0;
    crate::convars::set_auto_night_active(auto_night_now);
    if auto_night_now {
        atmo.exposure = (atmo.exposure * 0.84).clamp(0.25, 1.35);
    }
    atmo.exposure = (atmo.exposure * crate::sleep_timer::dim_factor()).clamp(0.25, 1.35);
    if crate::sleep_timer::poll_expired() {
        shell.view_mode = crate::app_shell::ViewMode::ChalkboardScreensaver;
        shell.detail_view.open = false;
        crate::ipc_ram::send_abstract_ipc("MEDIA:PLAY_PAUSE");
        crate::notif_toast::push("🌙 Minuterie veille activée", crate::notif_toast::NotifKind::Info);
    }
    let weather = crate::live_weather::read_live_weather_snapshot();
    let mprefs = gaia_core::module_prefs::get();
    let (weather_rain, weather_snow, weather_cloud) = if !mprefs.weather_fx_enabled {
        (0.0, 0.0, 0.15)
    } else {
        match crate::convars::get_weather_fx_override() {
            1 => (0.0, 0.0, 0.05),   // Ciel clair (aurore nocturne)
            2 => (0.0, 0.0, 0.96),   // Brouillard dense
            3 => (0.85, 0.0, 0.90),  // Pluie
            4 => (0.0, 0.85, 0.86),  // Neige
            5 => (1.00, 0.0, 0.98),  // Orage + éclairs
            _ => if weather.ready {
                crate::renderer::wmo_to_weather_fx(weather.current_wmo)
            } else {
                (0.0, 0.0, 0.15)
            },
        }
    };
    {
        use std::sync::atomic::{AtomicU32, Ordering};
        static LAST_AUTO_SEC: AtomicU32 = AtomicU32::new(u32::MAX);
        let cur_sec = t.floor() as u32;
        if LAST_AUTO_SEC.swap(cur_sec, Ordering::Relaxed) != cur_sec {
            crate::automation_links::tick_auto_rules_1hz(atmo.hour_f, weather_rain > 0.25);
        }
    }
    let live_cal = crate::live_calendar::read_live_calendar();
    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;

    let mut sel = shell.selected_tile.min(BENTO_TILES.len() - 1);
    if crate::tile_config::is_hidden(sel) {
        sel = crate::tile_config::first_visible_tile();
    }
    let target_stage = crate::tile_config::stage_color(sel);
    let stage_lerp = (dt * 7.5).clamp(0.0, 1.0);
    for c in 0..3 {
        pipe.stage_color[c] += (target_stage[c] - pipe.stage_color[c]) * stage_lerp;
    }

    // Tick de transition fluide
    let (modal_tf, _sec_ease) = pipe.ui_trans.tick(shell.folders.is_open(), shell.view_mode != crate::app_shell::ViewMode::HomeGrid, dt);

    let cacheable = !shell.solar_tour_active
        && !shell.folders.is_open()
        && !shell.qr_modal_open
        && !shell.context_menu_open
        && !shell.modules90.is_active(18)
        && !shell.modules90.is_active(36)
        && !shell.modules90.is_active(47)
        && shell.modules90.kitchen_timer_secs <= 0.0
        && !modal_tf.should_draw
        && weather_rain <= 0.05
        && weather_snow <= 0.02
        && weather_cloud <= 0.85
        && !crate::convars::is_crt_enabled()
        && !crate::convars::is_mire_enabled()
        && !crate::convars::is_zen_mode()
        && !crate::convars::is_audio_blackout()
        && crate::convars::get_weather_fx_override() == 0
        && shell.pomodoro.phase == crate::pomodoro_focus::PomodoroPhase::Idle
        && shell.modules90.sleep_timer_secs <= 0.0
        && shell.modules90.eye_break_banner_secs <= 0.0
        && !shell.modules90.is_active(26)
        && !shell.modules90.is_active(70)
        && read_postit_cached(t).is_none()
        && !crate::breathing_zen::BREATHING_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
        && !crate::audio_spectrum::SPECTRUM_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
        && !ASTRO_NIGHT_RED.load(std::sync::atomic::Ordering::Relaxed)
        && CALIB_PATTERN_MODE.load(std::sync::atomic::Ordering::Relaxed) == 0
        && !(shell.modules90.is_active(82) && !shell.solar.active);

    let cache_key = (
        sel,
        shell.header_focus.map(|v| v as u8),
        now_secs / 60,
        weather.current_wmo as i32,
        live_cal.count,
        pipe.now_playing.as_str().len(),
        crate::bento_renderer::get_diurnal_theme() as u32,
        shell.future.settings.color_profile as u8,
        crate::tile_config::version()
            ^ ((atmo.idx_a as u64) << 32)
            ^ ((atmo.idx_b as u64) << 39)
            ^ (((atmo.blend_t * 32.0) as u64) << 45)
            ^ ((crate::vpn_tunnel::get_status().region as u64) << 48)
            ^ ((crate::vpn_tunnel::get_status().state as u64) << 52)
            ^ ((crate::convars::is_hdr10_enabled() as u64) << 56)
            ^ ((crate::convars::is_zen_mode() as u64) << 57)
            ^ ((crate::convars::is_crt_enabled() as u64) << 58)
            ^ ((crate::convars::is_mire_enabled() as u64) << 59)
            ^ ((crate::convars::is_ambilight_enabled() as u64) << 60)
            ^ (((crate::convars::get_weather_fx_override() as u64) & 0x7) << 61)
            ^ (((crate::convars::get_font_scale_factor() * 100.0).round() as u64) << 20),
    );

    if crate::convars::is_audio_blackout() {
        crate::blackout_view::render_audio_blackout(gl, batcher, fonts, atmo.hour_f, t, vp_w, vp_h, sx, sy);
        return;
    }

    if cacheable && pipe.ui_cache_key == Some(cache_key) {
        pipe.bento.blit_tex(gl, pipe.ui_cache_tex, vp_w as i32, vp_h as i32);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, weather_rain, weather_snow);
        let sel_tile = &BENTO_TILES[sel];
        let sel_rect = crate::tile_config::effective_rect(sel);
        let [px, py, pw, ph] = pipe.liquid_pill.update(
            sel_rect.x * sx,
            sel_rect.y * sy,
            sel_rect.w * sx,
            sel_rect.h * sy,
            dt,
        );
        let sc = pipe.stage_color;
        pipe.glass_u.upload(gl, t, 1.0, sc, pw, ph, sel_tile.radius * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [sc[0] * 0.16, sc[1] * 0.16, sc[2] * 0.16, 0.30]);
        batcher.flush_with_current_program(gl);
        render_post_fx_world_clock_and_ctx(gl, pipe, batcher, fonts, shell, now_secs, t, vp_w, vp_h, sx, sy);
    render_floating_toast(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
        return;
    }

    // 1. Rendu Bento complet autonome (Fond diurne 26 phases 4K + Météo dynamique Québec + Dual Kawase en cache)
    pipe.bento.render(
        gl,
        &atmo,
        sel,
        [shell.parallax[0], shell.parallax[1]],
        dt,
        t,
        weather_snow,
        weather_rain,
        weather_cloud,
        vp_w as i32,
        vp_h as i32,
    );

    if crate::convars::is_zen_mode() && modal_tf.backdrop_dim <= 0.05 {
        render_floating_toast(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
        return;
    }

    // 2. Éléments graphiques imbriqués (Vignettes vidéo, barres d'agenda)
    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA); // Premultiplied alpha blending
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, weather_rain, 0.0);

    // A & B: Vignettes Vidéos & Sous-tuiles Modules rendues nativement en verre dépoli (BentoRenderer) et affiches HD (HudOverlay)

    // C. CALENDRIER STANDARD + RDV (1428×368 : Grille mensuelle à gauche + 4 RDV à droite)
    let (cal_year, cal_month, cal_today, cal_first_wd, cal_days_in_month) = {
        let secs = gaia_core::clock::unix_secs_now() as i64
            + crate::city_config::get().utc_offset_hours() * 3600;
        let z = secs.div_euclid(86400) + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u32;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31u32,
            4 | 6 | 9 | 11 => 30u32,
            2 => if leap { 29 } else { 28 },
            _ => 30,
        };
        // Jour de semaine du 1er du mois (0=Dim..6=Sam) : 1970-01-01 était Jeudi (4)
        let days_since_epoch = secs.div_euclid(86400);
        let today_wd = ((days_since_epoch + 4).rem_euclid(7)) as u32;
        let first_wd = (today_wd + 35 - ((d - 1) % 7)) % 7;
        (year, m, d, first_wd, dim)
    };
    {
        let cal_rect = &BENTO_TILES[3].rect;
        let x0 = cal_rect.x * sx;
        let y0 = cal_rect.y * sy;
        let rdv_x0 = x0 + 18.0 * sx;
        let row_w = (cal_rect.w - 36.0) * sx;
        let row_h = 56.0 * sy;

        // Séparateur horizontal + surbrillance du jour actuel dans la grille mensuelle (colonne droite)
        let cell_w = 64.0 * sx;
        let cell_h = 34.0 * sy;
        let grid_x = x0 + 26.0 * sx;
        let grid_y = y0 + 84.0 * sy;
        let today_idx = cal_first_wd + cal_today - 1;
        let t_col = (today_idx % 7) as f32;
        let t_row = (today_idx / 7) as f32;

        // Voile sombre dédié sous la grille mensuelle et les tuiles du dock pour une lisibilité maximale
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        if !crate::tile_config::is_hidden(3) {
            batcher.push_px_quad(x0 + 14.0 * sx, y0 + 12.0 * sy, (cal_rect.w - 28.0) * sx, 286.0 * sy, vp_w, vp_h, [0.02, 0.04, 0.09, 0.62]);
        }
        let patina = crate::convars::patina_warmth_snapshot();
        for dock_idx in [0usize, 1, 2, 5, 6, 7] {
            if crate::tile_config::is_hidden(dock_idx) { continue; }
            let dr = crate::tile_config::effective_rect(dock_idx);
            let pw = (patina[dock_idx] - 0.25).clamp(0.0, 0.75);
            batcher.push_px_quad(
                (dr.x + 3.0) * sx,
                (dr.y + 3.0) * sy,
                (dr.w - 6.0) * sx,
                (dr.h - 6.0) * sy,
                vp_w,
                vp_h,
                [0.02 + pw * 0.14, 0.04 + pw * 0.08, 0.08, 0.42 + pw * 0.05],
            );
        }
        batcher.flush(gl);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));

        pipe.glass_u.upload(gl, t, 0.6, [0.35, 0.72, 0.98], 44.0 * sx, 30.0 * sy, 10.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(
            grid_x + t_col * cell_w + (cell_w - 44.0 * sx) * 0.5,
            grid_y + t_row * cell_h - 3.0 * sy,
            44.0 * sx,
            30.0 * sy,
            vp_w,
            vp_h,
            [0.24, 0.56, 0.96, 0.85],
        );
        batcher.flush_with_current_program(gl);

        // Cartes Rendez-vous sans reflets météo animés ni boîtes vides superflues
        let upcoming_count = count_upcoming_cal_events(&live_cal, cal_month, cal_today).min(4);
        if upcoming_count > 0 {
            pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
            pipe.glass_u.upload(gl, t, 0.0, [0.16, 0.22, 0.34], row_w, row_h, 10.0 * sy, vp_w, vp_h);
            batcher.begin();
            for r in 0..upcoming_count {
                let ry = y0 + (354.0 + (r as f32) * 62.0) * sy;
                batcher.push_px_quad(rdv_x0, ry, row_w, row_h, vp_w, vp_h, [0.02, 0.04, 0.09, 0.92]);
            }
            batcher.flush_with_current_program(gl);
            pipe.glass_u.upload_weather(gl, t, weather_rain, 0.0);
        }

        // Séparateur horizontal entre grille mensuelle et liste RDV
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(x0 + 20.0 * sx, y0 + 306.0 * sy, (cal_rect.w - 40.0) * sx, 1.5 * sy, vp_w, vp_h, [0.75, 0.84, 0.96, 0.22]);
        batcher.flush(gl);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
    }

    // D. Prisme Liquide (Cadre de focus élastique) — sauté si on capture le cache statique, puis dessiné après
    if !cacheable {
        let sel_tile = &BENTO_TILES[sel];
        let sel_rect = crate::tile_config::effective_rect(sel);
        let [px, py, pw, ph] = pipe.liquid_pill.update(
            sel_rect.x * sx,
            sel_rect.y * sy,
            sel_rect.w * sx,
            sel_rect.h * sy,
            dt,
        );
        if modal_tf.backdrop_dim <= 0.95 {
            let sc = pipe.stage_color;
            pipe.glass_u.upload(gl, t, 1.0, sc, pw, ph, sel_tile.radius * sy, vp_w, vp_h);
            batcher.begin();
            batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [sc[0] * 0.16, sc[1] * 0.16, sc[2] * 0.16, 0.30]);
            batcher.flush_with_current_program(gl);
        }
    }

    // E. Bandeau supérieur raffiné (voile sombre léger + liseré verre) & Pilule Cycle Solaire 24h
    {
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, 84.0 * sy, vp_w, vp_h, [0.025, 0.045, 0.095, 0.34]);
        batcher.push_px_quad(0.0, 84.0 * sy, vp_w, 1.5 * sy, vp_w, vp_h, [0.88, 0.94, 1.0, 0.22]);
        batcher.flush(gl);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));

        // Pilule QR (1588, 17, 72, 50, r=24) — raccourcie de moitié et agrandie +30%
        let qx = 152.0 * sx;
        let qy = 12.0 * sy;
        let qw = 96.0 * sx;
        let qh = 60.0 * sy;
        let q_sel = shell.qr_modal_open || shell.header_focus == Some(0);
        let q_focus = if q_sel { 0.96 } else { 0.36 };
        let q_tint = if q_sel { [0.35, 0.88, 1.00] } else { [0.88, 0.94, 1.00] };
        let q_a = if q_sel { 0.48 } else { 0.34 };
        pipe.glass_u.upload(gl, t, q_focus, q_tint, qw, qh, 22.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(qx, qy, qw, qh, vp_w, vp_h, [0.04, 0.07, 0.14, q_a]);
        batcher.flush_with_current_program(gl);

        // Pilule Cycle Solaire 24h (260, 12, 96, 60, r=22)
        let bx = 260.0 * sx;
        let by = 12.0 * sy;
        let bw = 96.0 * sx;
        let bh = 60.0 * sy;
        let b_sel = shell.solar_tour_active || shell.header_focus == Some(1);
        let focus = if b_sel { 0.96 } else { 0.36 };
        let tint = if b_sel { [1.00, 0.80, 0.32] } else { [0.88, 0.94, 1.00] };
        let bg_a = if b_sel { 0.46 } else { 0.34 };
        pipe.glass_u.upload(gl, t, focus, tint, bw, bh, 22.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(bx, by, bw, bh, vp_w, vp_h, [0.04, 0.07, 0.14, bg_a]);
        batcher.flush_with_current_program(gl);

        // Pilule Terre 3D (368, 12, 96, 60, r=22)
        let gx = 368.0 * sx;
        let gy = 12.0 * sy;
        let gw = 96.0 * sx;
        let gh = 60.0 * sy;
        let g_sel = shell.header_focus == Some(2);
        let g_focus = if g_sel { 0.96 } else { 0.42 };
        let g_a = if g_sel { 0.48 } else { 0.36 };
        pipe.glass_u.upload(gl, t, g_focus, [0.35, 0.88, 1.00], gw, gh, 22.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(gx, gy, gw, gh, vp_w, vp_h, [0.04, 0.08, 0.16, g_a]);
        batcher.flush_with_current_program(gl);

        // Switch VPN CA | FR en haut à droite (1480, 16, 118, 44, r=18)
        let vx = 1480.0 * sx;
        let vy = 16.0 * sy;
        let vw = 118.0 * sx;
        let vh = 44.0 * sy;
        let vst = crate::vpn_tunnel::get_status();
        let v_sel = shell.header_focus == Some(3);
        let v_focus = if v_sel { 0.96 } else if vst.region != crate::vpn_tunnel::VpnRegion::Off { 0.72 } else { 0.36 };
        let v_tint = match vst.region {
            crate::vpn_tunnel::VpnRegion::Qc => [0.32, 0.94, 0.74],
            crate::vpn_tunnel::VpnRegion::Fr => [0.38, 0.82, 1.00],
            crate::vpn_tunnel::VpnRegion::Off => if v_sel { [0.35, 0.88, 1.00] } else { [0.88, 0.94, 1.00] },
        };
        let v_a = if v_sel { 0.48 } else { 0.36 };
        pipe.glass_u.upload(gl, t, v_focus, v_tint, vw, vh, 18.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(vx, vy, vw, vh, vp_w, vp_h, [0.04, 0.08, 0.16, v_a]);
        batcher.flush_with_current_program(gl);

        if vst.region != crate::vpn_tunnel::VpnRegion::Off {
            let seg_x = if vst.region == crate::vpn_tunnel::VpnRegion::Qc { vx + 4.0 * sx } else { vx + 60.0 * sx };
            let seg_col = if vst.state == crate::vpn_tunnel::VpnConnState::Connected {
                [0.14, 0.72, 0.56, 0.72]
            } else {
                [0.85, 0.62, 0.22, 0.68]
            };
            pipe.glass_u.upload(gl, t, 0.85, v_tint, 54.0 * sx, vh - 8.0 * sy, 14.0 * sy, vp_w, vp_h);
            batcher.begin();
            batcher.push_px_quad(seg_x, vy + 4.0 * sy, 54.0 * sx, vh - 8.0 * sy, vp_w, vp_h, seg_col);
            batcher.flush_with_current_program(gl);
        }
    }

    // --- PASSE 4B : Icônes vectorielles UI & Médaillons diamant transparents ---
    pipe.hud_overlay.begin();

    // Bandeau supérieur
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::LogoGaia, 48.0 * sx, 8.0 * sy, 48.0 * sx, 48.0 * sy, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Wifi6, 162.0 * sx, 25.0 * sy, 34.0 * sx, 34.0 * sx, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::WxSnowSun, 270.0 * sx, 25.0 * sy, 34.0 * sx, 34.0 * sx, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::GlassEarth, 376.0 * sx, 22.0 * sy, 40.0 * sx, 40.0 * sx, [0, 0, 0, 0]);
    pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Wifi6, 1842.0 * sx, 20.0 * sy, 42.0 * sx, 42.0 * sy, [0, 0, 0, 0]);

    // Météo Québec (Grand médaillon météo 110px à droite + 3 médaillons 54px en bas)
    {
        let w_r = &BENTO_TILES[4].rect;

        let wmo_tint = |code: u16| -> [u8; 4] {
            match code {
                0 => [255, 225, 120, 255],              // Dégagé / Ensoleillé
                1 | 2 => [255, 235, 160, 255],          // Éclaircies
                3 | 45 | 48 => [210, 220, 235, 255],    // Nuageux / Brouillard
                51..=67 | 80..=82 | 95..=99 => [130, 195, 255, 255], // Pluie
                71..=77 | 85..=86 => [220, 245, 255, 255],          // Neige
                _ => [0, 0, 0, 0],
            }
        };

        let cur_tint = if weather.ready { wmo_tint(weather.current_wmo) } else { [0, 0, 0, 0] };
        pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::WxSnowSun, (w_r.x + w_r.w - 110.0) * sx, (w_r.y + 42.0) * sy, 88.0 * sx, 88.0 * sx, cur_tint);
    }

    // GAIA Modules : Pagode Smart Home 30px, Wi-Fi 30px (centrées dans les sous-tuiles 180×68)
    if !crate::tile_config::is_hidden(5) {
        let mod_r = crate::tile_config::effective_rect(5);
        pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::SmartHome, (mod_r.x + mod_r.w - 48.0) * sx, (mod_r.y + 61.0) * sy, 30.0 * sx, 30.0 * sy, [0, 0, 0, 0]);
        pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Wifi6,     (mod_r.x + mod_r.w - 48.0) * sx, (mod_r.y + 139.0) * sy, 30.0 * sx, 30.0 * sy, [0, 0, 0, 0]);
    }

    // Icônes Médaillons Verre Fumé SSAA 4x dans les Tuiles Bento (Ratio 1:1 parfait)
    {
        // 0. Vidéos (Bento 0) : 4 affiches cinéma réelles + icônes officielles
        if !crate::tile_config::is_hidden(0) {
            let v_r = crate::tile_config::effective_rect(0);
            let dx_v = v_r.x - BENTO_TILES[0].rect.x;
            let dy_v = v_r.y - BENTO_TILES[0].rect.y;
            let app_icons = [
                crate::hud_data::UiIcon::Netflix,
                crate::hud_data::UiIcon::YouTube,
                crate::hud_data::UiIcon::Stremio,
                crate::hud_data::UiIcon::Jellyfin,
            ];
            for (i, icon) in app_icons.iter().enumerate() {
                if i < VIDEO_THUMBS.len() {
                    let thumb = &VIDEO_THUMBS[i];
                    let tx = (thumb.x + dx_v) * sx;
                    let ty = (thumb.y + dy_v) * sy;
                    let tw = thumb.w * sx;
                    let th = thumb.h * sy;
                    let icon_sz = tw.min(th);
                    let ix = tx + (tw - icon_sz) * 0.5;
                    let iy = ty + (th - icon_sz) * 0.5;
                    pipe.hud_overlay.push_icon(*icon, ix, iy, icon_sz, icon_sz, [0, 0, 0, 0]);
                }
            }
        }

        // 1. Jeux (carré 204×204) : 3 icônes 64px en triangle équilibré
        if !crate::tile_config::is_hidden(1) {
            let j_r = crate::tile_config::effective_rect(1);
            let icon_sz_j = 64.0 * sy;
            let game_pos = [
                (j_r.x + 30.0, j_r.y + 52.0),
                (j_r.x + 110.0, j_r.y + 52.0),
                (j_r.x + 70.0, j_r.y + 124.0),
            ];
            let game_icons = [
                crate::hud_data::UiIcon::Doom,
                crate::hud_data::UiIcon::Arcade,
                crate::hud_data::UiIcon::GtaPs1,
            ];
            for (i, icon) in game_icons.iter().enumerate() {
                pipe.hud_overlay.push_icon(*icon, game_pos[i].0 * sx, game_pos[i].1 * sy, icon_sz_j, icon_sz_j, [0, 0, 0, 0]);
            }
        }

        // 2. Sources TV (carré 204×204) : 3 ports HDMI 64px en triangle équilibré
        if !crate::tile_config::is_hidden(2) {
            let s_r = crate::tile_config::effective_rect(2);
            let icon_sz_s = 64.0 * sy;
            let hdmi_pos = [
                (s_r.x + 30.0, s_r.y + 52.0),
                (s_r.x + 110.0, s_r.y + 52.0),
                (s_r.x + 70.0, s_r.y + 124.0),
            ];
            for (px, py) in hdmi_pos {
                pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Hdmi, px * sx, py * sy, icon_sz_s, icon_sz_s, [0, 0, 0, 0]);
            }
        }

        // 6. Paramètres (carré 204×204) : icône Settings 94px centrée
        if !crate::tile_config::is_hidden(6) {
            let p_r = crate::tile_config::effective_rect(6);
            let util_sz = 94.0 * sy;
            pipe.hud_overlay.push_icon(
                crate::hud_data::UiIcon::Settings,
                (p_r.x + (p_r.w - 94.0) * 0.5) * sx,
                (p_r.y + 54.0) * sy,
                util_sz,
                util_sz,
                [0, 0, 0, 0],
            );
        }

        // 7. Apps & Store (carré 204×204) : icône 94px centrée
        if !crate::tile_config::is_hidden(7) {
            let a_r = crate::tile_config::effective_rect(7);
            pipe.hud_overlay.push_icon(
                crate::hud_data::UiIcon::SmartHome,
                (a_r.x + (a_r.w - 94.0) * 0.5) * sx,
                (a_r.y + 54.0) * sy,
                94.0 * sy,
                94.0 * sy,
                [0, 0, 0, 0],
            );
        }
    }
    pipe.hud_overlay.flush(gl, vp_w, vp_h);

    // --- PASSE 5 : Textes & Typographie VisionOS (1080p Natif) ---

    fonts.begin();

    // Libellés agrandis des pilules QR, 24h & 3D en haut à gauche
    {
        let qx = 152.0 * sx;
        let qy = 12.0 * sy;
        let q_col = if shell.qr_modal_open || shell.header_focus == Some(0) { [0.45, 0.92, 1.0, 1.0] } else { [0.94, 0.97, 1.0, 0.96] };
        fonts.queue_text("QR", qx + 48.0 * sx, qy + 18.0 * sy, 23.0 * sy, vp_w, vp_h, q_col);

        let bx = 260.0 * sx;
        let by = 12.0 * sy;
        if shell.solar_tour_active {
            let hh = atmo.hour_f.rem_euclid(24.0);
            let hr = hh.floor() as u32;
            let mut sbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(sbuf, "{:02}h", hr);
            }
            fonts.queue_text(sbuf.as_str(), bx + 46.0 * sx, by + 18.0 * sy, 23.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.65, 0.99]);
        } else {
            fonts.queue_text("24h", bx + 46.0 * sx, by + 18.0 * sy, 23.0 * sy, vp_w, vp_h, [0.94, 0.97, 1.0, 0.96]);
        }

        let gx = 368.0 * sx;
        let gy = 12.0 * sy;
        fonts.queue_text("3D", gx + 52.0 * sx, gy + 18.0 * sy, 23.0 * sy, vp_w, vp_h, [0.78, 0.95, 1.0, 0.99]);

        // Libellés Switch VPN CA | FR en haut à droite
        let vst = crate::vpn_tunnel::get_status();
        let vx = 1480.0 * sx;
        let vy = 16.0 * sy;
        let ca_col = if vst.region == crate::vpn_tunnel::VpnRegion::Qc {
            [0.98, 1.0, 0.98, 1.0]
        } else {
            [0.72, 0.80, 0.92, 0.72]
        };
        let fr_col = if vst.region == crate::vpn_tunnel::VpnRegion::Fr {
            [0.98, 1.0, 0.98, 1.0]
        } else {
            [0.72, 0.80, 0.92, 0.72]
        };
        fonts.queue_text("CA", vx + 17.0 * sx, vy + 12.0 * sy, 18.0 * sy, vp_w, vp_h, ca_col);
        fonts.queue_text("|", vx + 56.0 * sx, vy + 12.0 * sy, 17.0 * sy, vp_w, vp_h, [0.55, 0.65, 0.80, 0.45]);
        fonts.queue_text("FR", vx + 73.0 * sx, vy + 12.0 * sy, 18.0 * sy, vp_w, vp_h, fr_col);
    }



    // 1. Bandeau Supérieur
    // Petit logo texte au pied de l'arbre
    let brand_w = fonts.measure_text("GAIA-TV OS", 14.5 * sy);
    let brand_x = (48.0 + 24.0) * sx - brand_w * 0.5;
    fonts.queue_text("GAIA-TV OS", brand_x, 53.0 * sy, 14.5 * sy, vp_w, vp_h, [0.92, 0.96, 1.0, 0.95]);

    // Heure plus grosse et Date plus grosse, centrées entre les boutons gauche et la droite
    let mprefs_hdr = gaia_core::module_prefs::get();
    let mut clk12_buf = StackBuf::<16>::new();
    let clock_str = if mprefs_hdr.clock_24h {
        shell.left_header.clock.as_str()
    } else {
        use core::fmt::Write;
        let raw = shell.left_header.clock.as_str();
        if let Some((hh, mm)) = raw.split_once(':') {
            let h24: u32 = hh.trim().parse().unwrap_or(0);
            let h12 = match h24 % 12 { 0 => 12, x => x };
            let suf = if h24 >= 12 { "PM" } else { "AM" };
            let _ = write!(clk12_buf, "{:02}:{} {}", h12, mm, suf);
            clk12_buf.as_str()
        } else {
            raw
        }
    };
    let date_str = shell.left_header.date.as_str();
    // Calcul dynamique des largeurs de la zone droite (cible récente + badges) pour garantir
    // une marge propre sans chevauchement jusqu'à font_scale=1.35 et devant le switch CA|FR.
    let mut mbuf = StackBuf::<48>::new();
    {
        use core::fmt::Write;
        if crate::convars::is_hdr10_enabled() { let _ = write!(mbuf, "HDR10 "); }
        if crate::convars::is_ambilight_enabled() { let _ = write!(mbuf, "WLED "); }
        if crate::convars::is_crt_enabled() { let _ = write!(mbuf, "CRT "); }
        if crate::automation_links::is_auto_rules_enabled() { let _ = write!(mbuf, "AUTO"); }
    }
    let mtxt = mbuf.as_str().trim_end();
    let mw = if mtxt.is_empty() { 0.0 } else { fonts.measure_text(mtxt, 12.5 * sy) };
    let badges_x = (1464.0 * sx - mw).max(1320.0 * sx);
    let badges_left = if mtxt.is_empty() { 1464.0 * sx } else { badges_x - 14.0 * sx };

    let mut rbuf = StackBuf::<40>::new();
    if let Some((kind, target)) = crate::gaia_persist::load_last_target() {
        let lbl = format_recent_target_label(&kind, &target);
        use core::fmt::Write;
        let _ = write!(rbuf, "{}", lbl);
    }
    let rtxt = rbuf.as_str();
    let rw = if rtxt.is_empty() { 0.0 } else { fonts.measure_text(rtxt, 12.5 * sy) };
    let recent_x = if rtxt.is_empty() { badges_left } else { (badges_left - rw).max(1140.0 * sx) };
    let hdr_limit_x = (recent_x - 22.0 * sx).min(1450.0 * sx);
    let hdr_min_x = 460.0 * sx;
    let max_hdr_w = (hdr_limit_x - hdr_min_x).max(320.0 * sx);

    let clk_w = fonts.measure_text(clock_str, 70.0 * sy);
    let dot_w = fonts.measure_text(" · ", 48.0 * sy);
    let mut date_sz = 38.0 * sy;
    let mut date_w = fonts.measure_text(date_str, date_sz);
    let fixed_w = clk_w + dot_w + 8.0 * sx;
    if fixed_w + date_w > max_hdr_w && date_w > 1.0 {
        let ratio = ((max_hdr_w - fixed_w) / date_w).clamp(0.66, 1.0);
        date_sz *= ratio;
        date_w = fonts.measure_text(date_str, date_sz);
    }
    let total_hdr_w = fixed_w + date_w;
    let start_x = ((vp_w - total_hdr_w) * 0.5).min(hdr_limit_x - total_hdr_w).max(hdr_min_x);
    let clk_end = fonts.queue_text(clock_str, start_x, 8.0 * sy, 70.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);
    let dot_end = fonts.queue_text(" · ", clk_end + 4.0 * sx, 16.0 * sy, 48.0 * sy, vp_w, vp_h, [0.70, 0.78, 0.92, 0.78]);
    let date_y = 22.0 * sy + (38.0 * sy - date_sz) * 0.45;
    fonts.queue_text(date_str, dot_end + 4.0 * sx, date_y, date_sz, vp_w, vp_h, [0.92, 0.96, 1.0, 0.98]);

    // S2.5 : Télémétrie discrète SoC / RAM dans le bandeau supérieur droit (rafraîchie toutes les 5s, 0 alloc/frame)
    {
        let (temp_c, free_ram) = read_hud_telemetry_cached(t);
        let mut tbuf = StackBuf::<32>::new();
        {
            use core::fmt::Write;
            let _ = write!(tbuf, "{:.0}°C · {} Mo", temp_c, free_ram);
        }
        let t_col = if temp_c >= 72.0 {
            [0.98, 0.72, 0.30, 0.95]
        } else {
            [0.74, 0.84, 0.96, 0.76]
        };
        let tw = fonts.measure_text(tbuf.as_str(), 15.0 * sy);
        fonts.queue_text(tbuf.as_str(), (1828.0 * sx - tw).max(1660.0 * sx), 22.0 * sy, 15.0 * sy, vp_w, vp_h, t_col);

        // Badge VPN live sous la télémétrie
        let vst = crate::vpn_tunnel::get_status();
        let mut vbuf = StackBuf::<40>::new();
        {
            use core::fmt::Write;
            if let Some(rem) = crate::sleep_timer::remaining_secs() {
                let _ = write!(vbuf, "⏲ {:02}:{:02} · {}", rem / 60, rem % 60, vst.region.badge());
            } else if shell.modules90.kitchen_timer_secs > 0.0 {
                let ksec = shell.modules90.kitchen_timer_secs.ceil() as u32;
                let _ = write!(vbuf, "🍳 {:02}:{:02} · {}", ksec / 60, ksec % 60, vst.region.badge());
            } else if crate::profiles::get_user_profile() == crate::profiles::UserProfile::Kid {
                let _ = write!(vbuf, "👶 ENFANT · {}", vst.region.badge());
            } else if !vst.exit_ip.is_empty() {
                let _ = write!(vbuf, "{} · {}", vst.region.badge(), vst.exit_ip);
            } else if vst.state == crate::vpn_tunnel::VpnConnState::Connecting {
                let _ = write!(vbuf, "{}...", vst.region.badge());
            } else if vst.state == crate::vpn_tunnel::VpnConnState::NeedsConfig {
                let _ = write!(vbuf, "{} (CFG)", vst.region.badge());
            } else {
                let _ = write!(vbuf, "{}", vst.region.badge());
            }
        }
        let v_col = match vst.state {
            crate::vpn_tunnel::VpnConnState::Connected => [0.35, 0.94, 0.72, 0.96],
            crate::vpn_tunnel::VpnConnState::Connecting => [0.98, 0.78, 0.30, 0.95],
            crate::vpn_tunnel::VpnConnState::NeedsConfig | crate::vpn_tunnel::VpnConnState::Error => [0.98, 0.52, 0.35, 0.92],
            crate::vpn_tunnel::VpnConnState::Disconnected => [0.68, 0.78, 0.90, 0.72],
        };
        let vw = fonts.measure_text(vbuf.as_str(), 13.5 * sy);
        fonts.queue_text(vbuf.as_str(), (1828.0 * sx - vw).max(1610.0 * sx), 46.0 * sy, 13.5 * sy, vp_w, vp_h, v_col);

        if !mtxt.is_empty() {
            fonts.queue_text(mtxt, badges_x, 33.0 * sy, 12.5 * sy, vp_w, vp_h, [0.45, 0.92, 1.0, 0.88]);
        }
        if !rtxt.is_empty() {
            fonts.queue_text(rtxt, recent_x, 33.0 * sy, 12.5 * sy, vp_w, vp_h, [0.96, 0.72, 0.36, 0.92]);
        }
    }

    // 2. Textes des 9 Tuiles Bento

    // 0: Vidéos (carré 204×204)
    if !crate::tile_config::is_hidden(0) {
        let r = crate::tile_config::effective_rect(0);
        let t0 = crate::tile_config::effective_title(0, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeVideos));
        fonts.queue_text(&t0, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text("6", (r.x + r.w - 28.0) * sx, (r.y + 12.0) * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);
    }

    // 1: Jeux (carré 204×204)
    if !crate::tile_config::is_hidden(1) {
        let r = crate::tile_config::effective_rect(1);
        let t1 = crate::tile_config::effective_title(1, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeGames));
        let cnt = crate::app_grid::detected_compatible_games().len();
        let mut cnt_buf = [0u8; 16];
        let cnt_txt = fmt_stack_str(&mut cnt_buf, format_args!("{}", cnt));
        fonts.queue_text(&t1, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(cnt_txt, (r.x + r.w - 38.0) * sx, (r.y + 12.0) * sy, 18.0 * sy, vp_w, vp_h, [0.95, 0.65, 0.35, 0.95]);
    }

    // 2: Sources TV (carré 204×204)
    if !crate::tile_config::is_hidden(2) {
        let r = crate::tile_config::effective_rect(2);
        let t2 = crate::tile_config::effective_title(2, "HDMI");
        fonts.queue_text(&t2, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text("1·2·3", (r.x + r.w - 58.0) * sx, (r.y + 13.0) * sy, 16.5 * sy, vp_w, vp_h, [0.72, 0.80, 0.92, 0.90]);
    }

    // 3: Calendrier standard + RDV (1428×368)
    {
        let r = &BENTO_TILES[3].rect;
        let x0 = r.x * sx;
        let y0 = r.y * sy;

        // En-tête gauche : Mois en cours & Année
        let month_name = match cal_month {
            1 => "Janvier", 2 => "Février", 3 => "Mars", 4 => "Avril",
            5 => "Mai", 6 => "Juin", 7 => "Juillet", 8 => "Août",
            9 => "Septembre", 10 => "Octobre", 11 => "Novembre", _ => "Décembre",
        };
        let mut cal_hdr = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            let _ = write!(cal_hdr, "{} {}", month_name, cal_year);
        }
        fonts.queue_text(cal_hdr.as_str(), x0 + 28.0 * sx, y0 + 14.0 * sy, 27.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);

        let mprefs_cal = gaia_core::module_prefs::get();
        const WEEKDAYS_SUN: [&str; 7] = ["Dim", "Lun", "Mar", "Mer", "Jeu", "Ven", "Sam"];
        const WEEKDAYS_MON: [&str; 7] = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];
        let weekdays = if mprefs_cal.week_starts_monday { &WEEKDAYS_MON } else { &WEEKDAYS_SUN };
        let cell_w = 64.0 * sx;
        let cell_h = 34.0 * sy;
        let grid_x = x0 + 26.0 * sx;
        let grid_y = y0 + 84.0 * sy;
        for (c, wd) in weekdays.iter().enumerate() {
            let is_wknd = if mprefs_cal.week_starts_monday { c >= 5 } else { c == 0 || c == 6 };
            let wd_col = if is_wknd { [0.80, 0.88, 1.0, 0.95] } else { [0.94, 0.97, 1.00, 0.98] };
            fonts.queue_text(wd, grid_x + (c as f32) * cell_w + 14.0 * sx, y0 + 52.0 * sy, 16.0 * sy, vp_w, vp_h, wd_col);
        }

        let upcoming = collect_upcoming_cal_events(&live_cal, cal_month, cal_today);
        let mut rdv_days_mask: u32 = 0;
        for &(date_str, _, _, _) in &upcoming {
            if let Some((em, ed)) = parse_fr_day_month(date_str) {
                if em == cal_month && (1..=31).contains(&ed) {
                    rdv_days_mask |= 1u32 << ed;
                }
            }
        }

        let first_wd_eff = if mprefs_cal.week_starts_monday { (cal_first_wd + 6) % 7 } else { cal_first_wd };
        for d in 1..=cal_days_in_month {
            let idx = first_wd_eff + d - 1;
            let c = (idx % 7) as f32;
            let row = (idx / 7) as f32;
            let mut dbuf = StackBuf::<4>::new();
            {
                use core::fmt::Write;
                let _ = write!(dbuf, "{}", d);
            }
            let is_today = d == cal_today;
            let is_rdv = (rdv_days_mask & (1u32 << d)) != 0;
            let tx = grid_x + c * cell_w + (if d < 10 { 25.0 } else { 18.0 }) * sx;
            let ty = grid_y + row * cell_h + 2.0 * sy;
            let d_col = if is_today {
                [1.0, 1.0, 1.0, 1.0]
            } else if is_rdv {
                [1.0, 0.90, 0.52, 1.0]
            } else {
                [0.98, 0.99, 1.00, 0.98]
            };
            fonts.queue_text(dbuf.as_str(), tx, ty, 20.0 * sy, vp_w, vp_h, d_col);
            if is_rdv && !is_today {
                fonts.queue_text("·", tx + 8.0 * sx, ty + 17.0 * sy, 18.0 * sy, vp_w, vp_h, [0.40, 0.85, 1.0, 0.98]);
            }
        }

        // En-tête bas : Rendez-vous & compte aligné à droite
        let rdv_x0 = x0 + 22.0 * sx;
        fonts.queue_text(
            gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeAppointments),
            rdv_x0,
            y0 + 318.0 * sy,
            23.0 * sy,
            vp_w,
            vp_h,
            [1.0, 1.0, 1.0, 0.99],
        );
        let email_cfg = crate::accounts::summary_label();
        let email_txt = email_cfg.as_str();
        let email_w = fonts.measure_text(email_txt, 14.0 * sy);
        fonts.queue_text(email_txt, x0 + (r.w - 20.0) * sx - email_w, y0 + 323.0 * sy, 14.0 * sy, vp_w, vp_h, [0.85, 0.89, 0.96, 0.92]);

        if upcoming.is_empty() {
            fonts.queue_text(
                "Aucun rendez-vous à venir",
                rdv_x0 + 10.0 * sx,
                y0 + 362.0 * sy,
                15.5 * sy,
                vp_w,
                vp_h,
                [0.72, 0.78, 0.88, 0.86],
            );
        } else {
            for (row, &(date_str, time_str, title_str, loc_str)) in upcoming.iter().take(4).enumerate() {
                let ry = y0 + (354.0 + (row as f32) * 62.0) * sy;

                let d_end = fonts.queue_text(date_str, rdv_x0 + 10.0 * sx, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [1.0, 0.88, 0.55, 0.99]);
                let tm_end = if !time_str.is_empty() {
                    let p_end = fonts.queue_text(" · ", d_end, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [0.84, 0.88, 0.96, 0.85]);
                    fonts.queue_text(time_str, p_end, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [1.0, 0.92, 0.65, 0.99])
                } else {
                    d_end
                };
                let sep_end = fonts.queue_text(" — ", tm_end, ry + 6.0 * sy, 15.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.90]);
                let shown_title = if mprefs_cal.calendar_private_mode { "Événement privé" } else { title_str };
                let shown_loc = if mprefs_cal.calendar_private_mode { "••••" } else { loc_str };
                fonts.queue_text(shown_title, sep_end, ry + 6.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);
                fonts.queue_text(shown_loc, rdv_x0 + 10.0 * sx, ry + 31.0 * sy, 13.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.95]);
            }
        }
    }

    // 4: Météo Québec (420×308 sous la date, doublée en hauteur)
    {
        let r = &BENTO_TILES[4].rect;
        let x0 = r.x * sx;
        let y0 = r.y * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(x0 + 4.0 * sx, y0 + 4.0 * sy, (r.w - 8.0) * sx, (r.h - 8.0) * sy, vp_w, vp_h, [0.02, 0.04, 0.08, 0.58]);
        batcher.flush(gl);
        let mut wx_hdr = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            let _ = write!(
                wx_hdr,
                "{} {}",
                gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeWeatherPrefix),
                crate::city_config::get().name()
            );
        }
        fonts.queue_text(wx_hdr.as_str(), x0 + 22.0 * sx, y0 + 18.0 * sy, 26.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.99]);

        let mut b_sub = StackBuf::<64>::new();
        let insolation_pct = (atmo.insolation_factor * 100.0).round() as i32;
        {
            use core::fmt::Write;
            let sr_h = atmo.sunrise_local_h as i32;
            let sr_m = ((atmo.sunrise_local_h - sr_h as f32) * 60.0).round() as i32;
            let ss_h = atmo.sunset_local_h as i32;
            let ss_m = ((atmo.sunset_local_h - ss_h as f32) * 60.0).round() as i32;
            if atmo.solar_elevation_deg > 0.0 {
                let _ = write!(b_sub, "Soleil {}% · {:02}:{:02}-{:02}:{:02}", insolation_pct, sr_h, sr_m, ss_h, ss_m);
            } else if atmo.solar_elevation_deg > -6.0 {
                let _ = write!(b_sub, "Crépuscule · {:02}:{:02}-{:02}:{:02}", sr_h, sr_m, ss_h, ss_m);
            } else {
                let _ = write!(b_sub, "Nuit · Lever {:02}:{:02}", sr_h, sr_m);
            }
        }
        fonts.queue_text(b_sub.as_str(), x0 + 22.0 * sx, y0 + 52.0 * sy, 16.5 * sy, vp_w, vp_h, [0.94, 0.97, 1.0, 0.96]);

        let mut temp_disp = StackBuf::<16>::new();
        let temp_str = if weather.ready {
            use core::fmt::Write;
            let (tv, tu) = gaia_core::module_prefs::get().convert_temp(weather.current_temp_c);
            let _ = write!(temp_disp, "{}{}", tv, tu);
            temp_disp.as_str()
        } else {
            weather.current_temp_text.as_str()
        };
        fonts.queue_text(
            temp_str,
            x0 + 22.0 * sx,
            y0 + 92.0 * sy,
            66.0 * sy,
            vp_w,
            vp_h,
            [1.0, 1.0, 1.0, 0.99],
        );
        let (cur_cond, _, _) = crate::live_weather::wmo_to_label_and_icon(weather.current_wmo);
        fonts.queue_text(cur_cond, x0 + 24.0 * sx, y0 + 162.0 * sy, 18.0 * sy, vp_w, vp_h, [0.80, 0.90, 1.0, 0.94]);

        if let Some(aqi) = weather.air_quality_aqi {
            let (aq_lbl, aq_col) = crate::live_weather::air_quality_label(aqi);
            let mut aq_buf = StackBuf::<48>::new();
            {
                use core::fmt::Write;
                if let Some(pm25) = weather.air_quality_pm25 {
                    let _ = write!(aq_buf, "Air : {} (AQI {} · PM2.5 {:.0})", aq_lbl, aqi, pm25);
                } else {
                    let _ = write!(aq_buf, "Air : {} (AQI {})", aq_lbl, aqi);
                }
            }
            fonts.queue_text(aq_buf.as_str(), x0 + 24.0 * sx, y0 + 186.0 * sy, 14.5 * sy, vp_w, vp_h, aq_col);
        } else {
            fonts.queue_text("Air : Synchro AQI...", x0 + 24.0 * sx, y0 + 186.0 * sy, 14.5 * sy, vp_w, vp_h, [0.72, 0.82, 0.94, 0.78]);
        }

        let col_w = (r.w - 32.0) / 3.0 * sx;
        for (c, day) in weather.days.iter().enumerate().take(3) {
            let (cond_label, _icon_idx, _icon_col) = crate::live_weather::wmo_to_label_and_icon(day.wmo_code);
            let col_x = x0 + 16.0 * sx + (c as f32) * col_w;
            let center_x = col_x + col_w * 0.5;
            let lbl_w = fonts.measure_text(day.label, 15.5 * sy);
            fonts.queue_text(
                day.label,
                center_x - lbl_w * 0.5,
                y0 + 216.0 * sy,
                15.5 * sy,
                vp_w,
                vp_h,
                [0.86, 0.90, 0.98, 0.95],
            );
            let tmp_w = fonts.measure_text(day.temp_text.as_str(), 21.0 * sy);
            fonts.queue_text(
                day.temp_text.as_str(),
                center_x - tmp_w * 0.5,
                y0 + 240.0 * sy,
                21.0 * sy,
                vp_w,
                vp_h,
                [1.0, 1.0, 1.0, 0.99],
            );
            let cw_lbl = fonts.measure_text(cond_label, 12.5 * sy);
            fonts.queue_text(
                cond_label,
                center_x - cw_lbl * 0.5,
                y0 + 269.0 * sy,
                12.5 * sy,
                vp_w,
                vp_h,
                [0.75, 0.85, 0.96, 0.85],
            );
        }
    }
    // 5: GAIA Modules (carré 204×204)
    if !crate::tile_config::is_hidden(5) {
        let r = crate::tile_config::effective_rect(5);
        let t5 = crate::tile_config::effective_title(5, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeModules));
        fonts.queue_text(&t5, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);

        if let Some(ha_t) = read_ha_indoor_temp_cached(t) {
            let mut hbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(hbuf, "{:.1}°C", ha_t);
            }
            fonts.queue_text(gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeIndoor), (r.x + 22.0) * sx, (r.y + 50.0) * sy, 18.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.98]);
            fonts.queue_text(hbuf.as_str(), (r.x + 22.0) * sx, (r.y + 74.0) * sy, 20.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        } else {
            let ext_str = if weather.ready { weather.current_temp_text.as_str() } else { "--°C" };
            let city_cfg = crate::city_config::get();
            fonts.queue_text(city_cfg.name(), (r.x + 22.0) * sx, (r.y + 50.0) * sy, 18.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.98]);
            fonts.queue_text(ext_str, (r.x + 22.0) * sx, (r.y + 74.0) * sy, 20.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        }

        let vst_m = crate::vpn_tunnel::get_status();
        let online = read_net_online_cached(t);
        let (net_lbl, net_col) = if vst_m.state == crate::vpn_tunnel::VpnConnState::Connected {
            (vst_m.region.badge(), [0.35, 0.94, 0.72, 0.98])
        } else if online {
            (gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeOnline), [0.45, 0.95, 0.65, 0.98])
        } else {
            (gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeOffline), [0.98, 0.52, 0.35, 0.95])
        };
        fonts.queue_text(gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeNetwork), (r.x + 22.0) * sx, (r.y + 128.0) * sy, 18.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(net_lbl, (r.x + 22.0) * sx, (r.y + 152.0) * sy, 18.5 * sy, vp_w, vp_h, net_col);
    }

    // 6: Paramètres (carré 204×204)
    if !crate::tile_config::is_hidden(6) {
        let r = crate::tile_config::effective_rect(6);
        let t6 = crate::tile_config::effective_title(6, gaia_core::i18n::t(gaia_core::i18n::TextKey::HomeSettings));
        fonts.queue_text(&t6, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        let res_tag = if vp_w >= 3800.0 { "4K" } else { "1080p" };
        let fps_live = crate::read_last_measured_fps();
        let mut pbuf = StackBuf::<24>::new();
        {
            use core::fmt::Write;
            let _ = write!(pbuf, "{} · {} FPS", res_tag, fps_live);
        }
        let bw = fonts.measure_text(pbuf.as_str(), 18.5 * sy);
        fonts.queue_text(pbuf.as_str(), (r.x + r.w * 0.5) * sx - bw * 0.5, (r.y + 164.0) * sy, 18.5 * sy, vp_w, vp_h, [0.35, 0.92, 0.75, 0.98]);
    }

    // 7: Apps & Store (carré 204×204)
    if !crate::tile_config::is_hidden(7) {
        let r = crate::tile_config::effective_rect(7);
        let t7 = crate::tile_config::effective_title(7, "Apps");
        let app_cnt = crate::folders::with_apps_and_store_items(|l| l.len());
        let mut abuf = [0u8; 16];
        let atxt = fmt_stack_str(&mut abuf, format_args!("{}", app_cnt));
        fonts.queue_text(&t7, (r.x + 14.0) * sx, (r.y + 10.0) * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(atxt, (r.x + r.w - 40.0) * sx, (r.y + 12.0) * sy, 18.5 * sy, vp_w, vp_h, [0.35, 0.88, 1.0, 0.95]);
        let sub_lbl = "Store";
        let sw = fonts.measure_text(sub_lbl, 18.5 * sy);
        fonts.queue_text(sub_lbl, (r.x + r.w * 0.5) * sx - sw * 0.5, (r.y + 164.0) * sy, 18.5 * sy, vp_w, vp_h, [0.98, 0.78, 0.35, 0.98]);
    }

    fonts.flush(gl);


    render_ambient_hud_widgets(gl, batcher, fonts, shell, &weather, t, vp_w, vp_h, sx, sy);

    if modal_tf.should_draw {
        render_large_glass_folder_modal(gl, pipe, batcher, fonts, shell, &atmo, t, vp_w, vp_h, modal_tf);
    }
    render_qr_remote_modal(gl, pipe, batcher, fonts, shell, &atmo, vp_w, vp_h, sx, sy);
    render_modules90_catalog_modal(gl, pipe, batcher, fonts, shell, &atmo, vp_w, vp_h, sx, sy);
    render_optical_and_diag_overlays(gl, pipe, batcher, fonts, shell, &atmo, vp_w, vp_h, sx, sy);

    if cacheable {
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(pipe.ui_cache_fbo));
        gl.blit_framebuffer(0, 0, 1920, 1080, 0, 0, 1920, 1080, glow::COLOR_BUFFER_BIT, glow::NEAREST);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        pipe.ui_cache_key = Some(cache_key);

        // Dessiner la pilule de focus par-dessus
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, weather_rain, weather_snow);
        let sel_tile = &BENTO_TILES[sel];
        let sel_rect = crate::tile_config::effective_rect(sel);
        let [px, py, pw, ph] = pipe.liquid_pill.update(
            sel_rect.x * sx,
            sel_rect.y * sy,
            sel_rect.w * sx,
            sel_rect.h * sy,
            dt,
        );
        let sc = pipe.stage_color;
        pipe.glass_u.upload(gl, t, 1.0, sc, pw, ph, sel_tile.radius * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [sc[0] * 0.16, sc[1] * 0.16, sc[2] * 0.16, 0.30]);
        batcher.flush_with_current_program(gl);
    } else {
        pipe.ui_cache_key = None;
    }


    render_post_fx_world_clock_and_ctx(gl, pipe, batcher, fonts, shell, now_secs, t, vp_w, vp_h, sx, sy);

    if shell.ink_fade > 0.01 {
        let a = (shell.ink_fade * core::f32::consts::PI).sin() * 0.42;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.025, 0.032, 0.048, a]);
        batcher.flush(gl);
    }
    render_floating_toast(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
    render_dev_console_overlay(gl, pipe, batcher, fonts, shell, vp_w, vp_h, sx, sy, t);
    render_onboarding_overlay(gl, pipe, batcher, fonts, vp_w, vp_h, sx, sy, t);
    gl.disable(glow::DEPTH_TEST);

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_recent_target_labels_cleanly_without_raw_wad_or_prefix() {
        assert_eq!(
            format_recent_target_label("wad", "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad"),
            "Jeu : Freedoom"
        );
        assert_eq!(format_recent_target_label("app", "com.netflix.ninja"), "Reprendre : Netflix");
        assert_eq!(format_recent_target_label("hdmi", "HDMI2"), "Source : HDMI 2");
        assert_eq!(format_recent_target_label("app", "org.smarttube.stable,com.google.android.youtube.tv"), "Reprendre : SmartTube");
    }
}

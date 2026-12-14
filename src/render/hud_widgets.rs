//! GAIA-TV OS — Widgets Ambiants HUD, Effets Optiques & Overlay Diagnostic (`src/render/hud_widgets.rs`, Lot 10.1)

use crate::render::hud_cache::{
    read_postit_cached, read_quebec_rss_headline, ASTRO_NIGHT_RED, CALIB_PATTERN_MODE,
};
use crate::render::modals::render_quick_context_menu_modal;
use crate::renderer::{LiveHomePipeline, StackBuf, ZeroAllocUiBatcher};
use glow::HasContext;

pub(crate) unsafe fn render_ambient_hud_widgets(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    weather: &crate::live_weather::LiveWeatherSnapshot,
    t: f32,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
) {
    // HUD & Widgets ambiants (rendus AVANT les modales pour ne jamais les recouvrir)
    if shell.modules90.is_active(43) || shell.modules90.is_active(87) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(24.0 * sx, 92.0 * sy, 390.0 * sx, 30.0 * sy, vp_w, vp_h, [0.03, 0.05, 0.10, 0.78]);
        batcher.flush(gl);
        fonts.begin();
        let mut hud_line = StackBuf::<64>::new();
        {
            use core::fmt::Write;
            if shell.modules90.is_active(43) && shell.modules90.is_active(87) {
                let soc_c = crate::hardware::read_soc_temp_celsius();
                let _ = write!(hud_line, "{:.0} FPS · SoC {:.0}C ({})", shell.future.diag.fps, soc_c, shell.thermal_gov.current_tier.icon_char());
            } else if shell.modules90.is_active(43) {
                let fps = shell.profiler.avg_fps();
                let _ = write!(hud_line, "{:.0} FPS · P99 {:.1}ms (S:{})", fps, shell.profiler.p99_ms, shell.profiler.stutter_count);
            } else {
                let soc_c = crate::hardware::read_soc_temp_celsius();
                let ram_mb = crate::hardware::read_free_ram_mb();
                let _ = write!(hud_line, "SoC {:.0}C · {} · {} Mo", soc_c, shell.thermal_gov.current_tier.label(), ram_mb);
            }
        }
        fonts.queue_text(hud_line.as_str(), 36.0 * sx, 99.0 * sy, 14.0 * sy, vp_w, vp_h, [0.40, 0.96, 0.72, 0.98]);
        fonts.flush(gl);
    }

    // Pilule Pomodoro Focus (#79) sous le dock gauche (y=440..472)
    if shell.pomodoro.phase != crate::pomodoro_focus::PomodoroPhase::Idle {
        let (mm, ss) = shell.pomodoro.time_display();
        let acc = shell.pomodoro.phase.accent_rgb();
        let px = 36.0 * sx;
        let py = 440.0 * sy;
        let pw = 276.0 * sx;
        let ph = 32.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.04, 0.06, 0.12, 0.82]);
        batcher.push_px_quad(px, py + ph - 3.0 * sy, pw * shell.pomodoro.progress.clamp(0.0, 1.0), 3.0 * sy, vp_w, vp_h, [acc[0], acc[1], acc[2], 0.95]);
        batcher.flush(gl);
        fonts.begin();
        let mut pbuf = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            let _ = write!(pbuf, "{:02}:{:02} · {}", mm, ss, shell.pomodoro.phase.label());
        }
        fonts.queue_text(pbuf.as_str(), px + 12.0 * sx, py + 8.0 * sy, 13.0 * sy, vp_w, vp_h, [0.95, 0.97, 1.0, 0.96]);
        fonts.flush(gl);
    }

    // Encart Post-It Familial discret sous le dock gauche (rafraîchi toutes les 2s)
    {
        static POSTIT_CACHE: std::sync::Mutex<(f32, String)> = std::sync::Mutex::new((-10.0, String::new()));
        let mut postit_line = String::new();
        if let Ok(mut g) = POSTIT_CACHE.lock() {
            if t - g.0 > 2.0 {
                g.0 = t;
                let p = if cfg!(target_os = "android") { crate::paths::POSTIT_PATH } else { "postit.txt" };
                g.1 = std::fs::read_to_string(p).unwrap_or_default().lines().next().unwrap_or("").trim().to_string();
            }
            postit_line = g.1.clone();
        }
        if !postit_line.is_empty() {
            let px = 36.0 * sx;
            let py = 486.0 * sy;
            let pw = 488.0 * sx;
            let ph = 46.0 * sy;
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            batcher.begin();
            batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.03, 0.05, 0.11, 0.78]);
            batcher.push_px_quad(px, py, 4.0 * sx, ph, vp_w, vp_h, [0.98, 0.78, 0.30, 0.95]);
            batcher.flush(gl);
            fonts.begin();
            fonts.queue_text(&postit_line, px + 14.0 * sx, py + 13.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 0.96, 0.85, 0.96]);
            fonts.flush(gl);
        }
    }

    if shell.modules90.sleep_timer_secs > 0.0 {
        let rem = shell.modules90.sleep_timer_secs.ceil() as u32;
        let sm = rem / 60;
        let ss = rem % 60;
        let sx0 = vp_w - 250.0 * sx;
        let sy0 = 92.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(sx0, sy0, 226.0 * sx, 30.0 * sy, vp_w, vp_h, [0.05, 0.04, 0.12, 0.84]);
        batcher.flush(gl);
        fonts.begin();
        let mut sbuf = StackBuf::<32>::new();
        {
            use core::fmt::Write;
            let _ = write!(sbuf, "Sommeil : {:02}:{:02}", sm, ss);
        }
        fonts.queue_text(sbuf.as_str(), sx0 + 14.0 * sx, sy0 + 7.0 * sy, 14.0 * sy, vp_w, vp_h, [0.82, 0.72, 1.0, 0.98]);
        fonts.flush(gl);
    }

    if shell.modules90.eye_break_banner_secs > 0.0 {
        let rem = shell.modules90.eye_break_banner_secs.ceil() as u32;
        let bx = vp_w * 0.5 - 240.0 * sx;
        let by = 92.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(bx, by, 480.0 * sx, 34.0 * sy, vp_w, vp_h, [0.04, 0.14, 0.12, 0.90]);
        batcher.flush(gl);
        fonts.begin();
        let mut ebuf = StackBuf::<64>::new();
        {
            use core::fmt::Write;
            let _ = write!(ebuf, "Pause 20-20-20 : regardez au loin ({}s)", rem);
        }
        fonts.queue_text(ebuf.as_str(), bx + 18.0 * sx, by + 9.0 * sy, 14.5 * sy, vp_w, vp_h, [0.45, 0.98, 0.78, 0.98]);
        fonts.flush(gl);
    }

    if let Some(postit) = read_postit_cached(t) {
        let px = 430.0 * sx;
        let py = 92.0 * sy;
        let pw = 420.0 * sx;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(px, py, pw, 30.0 * sy, vp_w, vp_h, [0.14, 0.11, 0.04, 0.82]);
        batcher.flush(gl);
        fonts.begin();
        let short: String = postit.chars().take(42).collect();
        let line = format!("NOTE : {}", short);
        fonts.queue_text(&line, px + 12.0 * sx, py + 7.0 * sy, 13.5 * sy, vp_w, vp_h, [1.0, 0.90, 0.55, 0.98]);
        fonts.flush(gl);
    }

    if shell.modules90.is_active(70) {
        let ax = 870.0 * sx;
        let ay = 92.0 * sy;
        let aqi_val = weather.air_quality_aqi.unwrap_or(0);
        let pm25 = weather.air_quality_pm25.unwrap_or(0.0);
        let acol = if aqi_val <= 50 {
            [0.42, 0.96, 0.68, 0.98]
        } else if aqi_val <= 100 {
            [1.0, 0.85, 0.38, 0.98]
        } else {
            [1.0, 0.45, 0.40, 0.98]
        };
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(ax, ay, 290.0 * sx, 30.0 * sy, vp_w, vp_h, [0.03, 0.07, 0.11, 0.84]);
        batcher.flush(gl);
        fonts.begin();
        let mut abuf = StackBuf::<48>::new();
        {
            use core::fmt::Write;
            if weather.air_quality_aqi.is_some() {
                let _ = write!(abuf, "AQI {} · PM2.5 {:.1} µg/m³", aqi_val, pm25);
            } else {
                let _ = write!(abuf, "AQI Québec : Sync...");
            }
        }
        fonts.queue_text(abuf.as_str(), ax + 12.0 * sx, ay + 7.0 * sy, 13.5 * sy, vp_w, vp_h, acol);
        fonts.flush(gl);
    }

    if shell.modules90.is_active(26) {
        if let Some(headline) = read_quebec_rss_headline(t) {
            let rx = 24.0 * sx;
            let ry = vp_h - 42.0 * sy;
            let rw = 940.0 * sx;
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            batcher.begin();
            batcher.push_px_quad(rx, ry, rw, 30.0 * sy, vp_w, vp_h, [0.03, 0.05, 0.10, 0.86]);
            batcher.flush(gl);
            fonts.begin();
            let short: String = headline.chars().take(78).collect();
            let line = format!("RSS · {}", short);
            fonts.queue_text(&line, rx + 14.0 * sx, ry + 7.0 * sy, 13.5 * sy, vp_w, vp_h, [0.72, 0.90, 1.0, 0.98]);
            fonts.flush(gl);
        }
    }

    // Particules Saisonnières Sumi-e (#82) — 1 seul Draw Call, 0 allocation
    if shell.modules90.is_active(82) && !shell.solar.active {
        let col = shell.sumie_particles.kind.rgba();
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        for p in &shell.sumie_particles.particles {
            let x = p.x * vp_w;
            let y = p.y * vp_h;
            // Éviter les carrés lumineux sur la carte Calendrier & Rendez-vous (colonne droite)
            if x > 1374.0 * sx && y > 418.0 * sy {
                continue;
            }
            let s = p.size_px * sx;
            batcher.push_px_quad(x, y, s, s, vp_w, vp_h, col);
        }
        batcher.flush(gl);
    }

    // Guide de Respiration Cohérence Cardiaque (#49) centré dans la bande céleste (y=34%)
    if crate::breathing_zen::BREATHING_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        let exp = shell.breathing.expansion;
        let box_s = (70.0 + exp * 75.0) * sy;
        let cx = vp_w * 0.5;
        let cy = vp_h * 0.34;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(cx - box_s * 0.5, cy - box_s * 0.5, box_s, box_s, vp_w, vp_h, [0.22, 0.85, 0.72, 0.24 + exp * 0.26]);
        batcher.flush(gl);
        fonts.begin();
        let lbl = shell.breathing.stage.label();
        let lw = fonts.measure_text(lbl, 14.0 * sy);
        fonts.queue_text(lbl, cx - lw * 0.5, cy - 8.0 * sy, 14.0 * sy, vp_w, vp_h, [0.92, 0.98, 0.96, 0.95]);
        fonts.flush(gl);
    }

    // Spectre Audio 32 Bandes Liquid Glass (#29) au-dessus de la carte Calendrier (y <= 660)
    if crate::audio_spectrum::SPECTRUM_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        let mut bands = [0.0f32; 32];
        crate::audio_spectrum::read_spectrum_bands(&mut bands);
        let base_x = 36.0 * sx;
        let base_y = 660.0 * sy;
        let bar_w = 10.0 * sx;
        let gap = 4.0 * sx;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        for (i, &val) in bands.iter().enumerate() {
            let bh = (4.0 + val * 64.0) * sy;
            let bx = base_x + (i as f32) * (bar_w + gap);
            batcher.push_px_quad(bx, base_y - bh, bar_w, bh, vp_w, vp_h, [0.22, 0.85, 0.62, 0.78]);
        }
        batcher.flush(gl);
    }
}

pub(crate) unsafe fn render_optical_and_diag_overlays(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    atmo: &crate::day_cycle::DayAtmosphere,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
) {
    // Effets optiques & télémétrie temps réel des Modules 90 (#36 Bleu, #42 Aim, #43 FPS, #47 CRT, #76 Mire 4K, #80 Éco, #87 CPU°C)
    if shell.modules90.is_active(36)
        || shell.modules90.is_active(42)
        || shell.modules90.is_active(47)
        || shell.modules90.is_active(76)
        || shell.modules90.is_active(80)
    {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        if shell.modules90.is_active(80) {
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.0, 0.0, 0.0, 0.30]);
        }
        if shell.modules90.is_active(36) {
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [1.0, 0.68, 0.28, 0.14]);
        }
        if shell.modules90.is_active(47) {
            // CRT / PVM : scanlines horizontales + sous-bandes verticales RGB phosphor aperture grille (1 passe, 0 alloc, <= MAX_UI_QUADS)
            let scan_step = (vp_h / 56.0).max(6.0);
            let mut sy_line = 0.0f32;
            while sy_line < vp_h {
                batcher.push_px_quad(0.0, sy_line, vp_w, 1.5, vp_w, vp_h, [0.0, 0.0, 0.0, 0.22]);
                sy_line += scan_step;
            }
            const PHOSPHOR_RGB: [[f32; 4]; 3] = [
                [1.0, 0.15, 0.15, 0.045],
                [0.15, 1.0, 0.22, 0.045],
                [0.18, 0.42, 1.0, 0.045],
            ];
            let ap_step = (vp_w / 57.0).max(12.0);
            let sub_w = (ap_step * 0.34).max(2.0);
            let mut sx_col = 0.0f32;
            let mut col_idx = 0usize;
            while sx_col < vp_w {
                batcher.push_px_quad(sx_col, 0.0, sub_w, vp_h, vp_w, vp_h, PHOSPHOR_RGB[col_idx % 3]);
                sx_col += ap_step;
                col_idx += 1;
            }
        }
        if shell.modules90.is_active(42) {
            let cx = vp_w * 0.5;
            let cy = vp_h * 0.5;
            batcher.push_px_quad(cx - 12.0 * sx, cy - 1.5 * sy, 24.0 * sx, 3.0 * sy, vp_w, vp_h, [0.35, 0.98, 0.65, 0.90]);
            batcher.push_px_quad(cx - 1.5 * sx, cy - 12.0 * sy, 3.0 * sx, 24.0 * sy, vp_w, vp_h, [0.35, 0.98, 0.65, 0.90]);
        }
        if shell.modules90.is_active(76) {
            let m_x = vp_w * 0.04;
            let m_y = vp_h * 0.04;
            let m_w = vp_w * 0.92;
            let m_h = vp_h * 0.92;
            batcher.push_px_quad(m_x, m_y, m_w, 2.0, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
            batcher.push_px_quad(m_x, m_y + m_h - 2.0, m_w, 2.0, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
            batcher.push_px_quad(m_x, m_y, 2.0, m_h, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
            batcher.push_px_quad(m_x + m_w - 2.0, m_y, 2.0, m_h, vp_w, vp_h, [0.35, 0.90, 1.0, 0.85]);
        }
        batcher.flush(gl);
    }

    // --- PHASES 8, 18 & 20 : Toast Notification, OSD Volume eARC & Overlay Diagnostic [F12] ---
    {
        let draw_glass_hud = |batcher: &mut ZeroAllocUiBatcher, x: f32, y: f32, w: f32, h: f32, rad: f32, accent: [f32; 3], alpha: f32| {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(pipe.glass_prog));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
            pipe.glass_u.upload_sun(gl, 0.72, accent, alpha, w, h, rad, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            batcher.push_px_quad(x, y, w, h, vp_w, vp_h, [accent[0], accent[1], accent[2], alpha]);
            batcher.flush_with_current_program(gl);
        };

        let hud_43_87 = shell.modules90.is_active(43) || shell.modules90.is_active(87);

        // 1. Toast Notification (Phase 8) en haut à gauche sous le bandeau / HUD
        if let Some(toast) = shell.future.notifications.active_toast() {
            let tw = 380.0 * sx;
            let th = 72.0 * sy;
            let tx = 36.0 * sx;
            let ty = if hud_43_87 { 130.0 * sy } else { 96.0 * sy };
            draw_glass_hud(batcher, tx, ty, tw, th, 14.0 * sy, toast.accent, 0.72);
            fonts.begin();
            fonts.queue_text(toast.title.as_str(), tx + 18.0 * sx, ty + 14.0 * sy, 14.0 * sy, vp_w, vp_h, [1.0, 0.90, 0.55, 0.98]);
            fonts.queue_text(toast.body.as_str(), tx + 18.0 * sx, ty + 38.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.flush(gl);
        }

        // 2. OSD Volume eARC (Phase 18) centré en bas au-dessus du calendrier
        if shell.future.cec_earc.osd_timer_sec > 0.0 {
            let ow = 360.0 * sx;
            let oh = 58.0 * sy;
            let ox = (vp_w - ow) * 0.5;
            let oy = 596.0 * sy;
            draw_glass_hud(batcher, ox, oy, ow, oh, 16.0 * sy, [0.10, 0.16, 0.28], 0.78);
            let vol = shell.future.cec_earc.volume_pct as f32 / 100.0;
            batcher.begin();
            batcher.push_px_quad(ox + 18.0 * sx, oy + 38.0 * sy, ow - 36.0 * sx, 6.0 * sy, vp_w, vp_h, [0.20, 0.26, 0.38, 0.75]);
            batcher.push_px_quad(ox + 18.0 * sx, oy + 38.0 * sy, (ow - 36.0 * sx) * vol, 6.0 * sy, vp_w, vp_h, [0.38, 0.78, 0.98, 0.98]);
            batcher.flush(gl);
            let mut vb = StackBuf::<48>::new();
            {
                use core::fmt::Write;
                if shell.future.cec_earc.muted {
                    let _ = write!(vb, "Audio eARC · MUET");
                } else {
                    let _ = write!(vb, "Audio eARC · Volume {}%", shell.future.cec_earc.volume_pct);
                }
            }
            fonts.begin();
            fonts.queue_text(vb.as_str(), ox + 18.0 * sx, oy + 12.0 * sy, 15.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.flush(gl);
        }

        // 3. Overlay Diagnostic Temps Réel [F12] (Phase 20)
        if shell.future.diag.visible {
            let dw = 420.0 * sx;
            let dh = 228.0 * sy;
            let dx = 36.0 * sx;
            let dy = if shell.future.notifications.active_toast().is_some() {
                if hud_43_87 { 212.0 * sy } else { 178.0 * sy }
            } else if hud_43_87 {
                130.0 * sy
            } else {
                96.0 * sy
            };
            draw_glass_hud(batcher, dx, dy, dw, dh, 16.0 * sy, [0.06, 0.10, 0.18], 0.82);
            let mut l1 = StackBuf::<64>::new();
            let mut l2 = StackBuf::<64>::new();
            let mut l3 = StackBuf::<64>::new();
            let mut l4 = StackBuf::<64>::new();
            let mut l5 = StackBuf::<64>::new();
            {
                use core::fmt::Write;
                let _ = write!(l1, "FPS : {:.1} ({:.2} ms) · PSS ~{:.1} Mo", shell.future.diag.fps, shell.future.diag.frametime_ms, shell.future.diag.estimated_pss_mb);
                let _ = write!(l2, "Profil [F10] : {} · Image [F9] : {}", shell.future.profile.label(), shell.future.settings.color_profile.label());
                let _ = write!(l3, "Routine : {} · eARC : {}%", shell.future.routine.label(), shell.future.cec_earc.volume_pct);
                let _ = write!(l4, "Domotique [F8] Salon LED : {} ({}%)", if shell.future.smart_home[0].active { "ON" } else { "OFF" }, shell.future.smart_home[0].value_c_or_pct);
                let _ = write!(l5, "Offline Cache : OK · USB : {} films · LAN : Sync", shell.future.media_index.films_count);
            }
            fonts.begin();
            fonts.queue_text("DIAGNOSTIC GAIA-TV OS (PHASES 7-20) [F12]", dx + 18.0 * sx, dy + 16.0 * sy, 14.5 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.98]);
            fonts.queue_text(l1.as_str(), dx + 18.0 * sx, dy + 50.0 * sy, 13.5 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
            fonts.queue_text(l2.as_str(), dx + 18.0 * sx, dy + 80.0 * sy, 13.5 * sy, vp_w, vp_h, [1.0, 0.90, 0.58, 0.96]);
            fonts.queue_text(l3.as_str(), dx + 18.0 * sx, dy + 110.0 * sy, 13.5 * sy, vp_w, vp_h, [0.85, 0.92, 1.0, 0.92]);
            fonts.queue_text(l4.as_str(), dx + 18.0 * sx, dy + 140.0 * sy, 13.5 * sy, vp_w, vp_h, [0.55, 0.95, 0.72, 0.92]);
            fonts.queue_text(l5.as_str(), dx + 18.0 * sx, dy + 170.0 * sy, 13.0 * sy, vp_w, vp_h, [0.78, 0.84, 0.94, 0.88]);
            fonts.queue_text("Raccourcis : [F8] LED · [F9] Image · [F10] Profil · [PgUp/Dn] Vol", dx + 18.0 * sx, dy + 198.0 * sy, 11.5 * sy, vp_w, vp_h, [0.65, 0.72, 0.85, 0.82]);
            fonts.flush(gl);
        }
    }

    // Mode Nuit Rouge Astronomie (OLED 650nm) activable par touche [N]
    if ASTRO_NIGHT_RED.load(std::sync::atomic::Ordering::Relaxed) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.16, 0.01, 0.01, 0.34]);
        batcher.flush(gl);
    }

    // Mires de calibration 4K/HDR (activables via :8080 /calib/toggle)
    let calib_mode = CALIB_PATTERN_MODE.load(std::sync::atomic::Ordering::Relaxed);
    if calib_mode > 0 {
        gl.disable(glow::BLEND);
        batcher.begin();
        if calib_mode == 1 {
            // 10-step grayscale HDR + barres RGBW
            let bar_w = vp_w / 10.0;
            for step in 0..10 {
                let lum = (step as f32) / 9.0;
                batcher.push_px_quad((step as f32) * bar_w, 0.0, bar_w + 1.0, vp_h * 0.65, vp_w, vp_h, [lum, lum, lum, 1.0]);
            }
            let primaries = [
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
                [0.0, 1.0, 1.0, 1.0],
                [1.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            let pw = vp_w / 8.0;
            for (idx, col) in primaries.iter().enumerate() {
                batcher.push_px_quad((idx as f32) * pw, vp_h * 0.65, pw + 1.0, vp_h * 0.35, vp_w, vp_h, *col);
            }
        } else {
            // Grille géométrique 4K / alignement dalle
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.02, 0.02, 0.03, 1.0]);
            let cols = 16usize;
            let rows = 9usize;
            for c in 0..=cols {
                let gx = (c as f32) * (vp_w / cols as f32);
                batcher.push_px_quad(gx, 0.0, 1.5, vp_h, vp_w, vp_h, [0.85, 0.90, 0.98, 0.65]);
            }
            for r in 0..=rows {
                let gy = (r as f32) * (vp_h / rows as f32);
                batcher.push_px_quad(0.0, gy, vp_w, 1.5, vp_w, vp_h, [0.85, 0.90, 0.98, 0.65]);
            }
            batcher.push_px_quad(vp_w * 0.5 - 24.0, vp_h * 0.5 - 1.5, 48.0, 3.0, vp_w, vp_h, [1.0, 0.25, 0.25, 1.0]);
            batcher.push_px_quad(vp_w * 0.5 - 1.5, vp_h * 0.5 - 24.0, 3.0, 48.0, vp_w, vp_h, [1.0, 0.25, 0.25, 1.0]);
        }
        batcher.flush(gl);
    }
}

pub(crate) unsafe fn render_post_fx_world_clock_and_ctx(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    now_secs: i64,
    t: f32,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
) {
    // Filtre Lumière Bleue (#36) : voile ambré confort nocturne
    if shell.modules90.is_active(36) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.98, 0.56, 0.14, 0.11]);
        batcher.flush(gl);
    }

    // Simulateur CRT / PVM (#47) : scanlines phosphor légères
    if shell.modules90.is_active(47) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        let step = (4.0 * sy).max(2.0);
        let mut y = 0.0f32;
        while y < vp_h {
            batcher.push_px_quad(0.0, y, vp_w, 1.0 * sy, vp_w, vp_h, [0.0, 0.0, 0.0, 0.14]);
            y += step;
        }
        batcher.flush(gl);
    }

    // Horloge Mondiale Live (#18) : panneau verre dépoli en haut à droite
    if shell.modules90.is_active(18) {
        let wx = 1484.0 * sx;
        let wy = 104.0 * sy;
        let ww = 400.0 * sx;
        let wh = 166.0 * sy;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
        pipe.glass_u.upload(gl, t, 0.7, [0.35, 0.84, 0.98], ww, wh, 18.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(wx, wy, ww, wh, vp_w, vp_h, [0.03, 0.05, 0.11, 0.78]);
        batcher.flush_with_current_program(gl);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        fonts.queue_text("Horloge Mondiale", wx + 18.0 * sx, wy + 14.0 * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.88, 1.0, 0.98]);
        let zones: [(&str, i64); 4] = [("Paris", 1), ("Tokyo", 9), ("New York", -5), ("Londres", 0)];
        for (zi, &(city, off_h)) in zones.iter().enumerate() {
            let secs = (now_secs + off_h * 3600).rem_euclid(86400);
            let hh = secs / 3600;
            let mm = (secs % 3600) / 60;
            let row_y = wy + (48.0 + zi as f32 * 27.0) * sy;
            fonts.queue_text(city, wx + 20.0 * sx, row_y, 16.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.92]);
            let mut hbuf = StackBuf::<16>::new();
            {
                use core::fmt::Write;
                let _ = write!(hbuf, "{:02}:{:02}", hh, mm);
            }
            let hw = fonts.measure_text(hbuf.as_str(), 17.0 * sy);
            fonts.queue_text(hbuf.as_str(), wx + ww - 20.0 * sx - hw, row_y, 17.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.62, 0.98]);
        }
        fonts.flush(gl);
    }
    render_quick_context_menu_modal(gl, pipe, batcher, fonts, shell, t, vp_w, vp_h, sx, sy);
    // Viseur Réticule matériel léger (Module #42)
    if shell.modules90.is_active(42) {
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        let cx = vp_w * 0.5;
        let cy = vp_h * 0.5;
        batcher.push_px_quad(cx - 14.0 * sx, cy - 1.0 * sy, 10.0 * sx, 2.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx + 4.0 * sx, cy - 1.0 * sy, 10.0 * sx, 2.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx - 1.0 * sx, cy - 14.0 * sy, 2.0 * sx, 10.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.push_px_quad(cx - 1.0 * sx, cy + 4.0 * sy, 2.0 * sx, 10.0 * sy, vp_w, vp_h, [0.25, 0.95, 0.72, 0.90]);
        batcher.flush(gl);
    }
}

//! GAIA-TV OS — Panneaux détaillés Agenda & Observatoire Météo
//! Extraits de `renderer.rs` pour alléger le pipeline principal.

use crate::renderer::{StackBuf, ZeroAllocUiBatcher};

pub type DrawGlassCardFn<'a> = &'a dyn Fn(&mut ZeroAllocUiBatcher, f32, f32, f32, f32, f32, bool, [f32; 3]);

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Justification: signature de rendu / constructeur conservée pour éviter des structs temporaires par frame
pub unsafe fn render_calendar_detail(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    draw_glass_card: DrawGlassCardFn<'_>,
    px0: f32,
    py0: f32,
    panel_w: f32,
    sx: f32,
    sy: f32,
    vp_w: f32,
    vp_h: f32,
    sel: usize,
) {
    let live_cal = crate::live_calendar::read_live_calendar();
    use crate::calendar_weather::CALENDAR_EVENTS;

    let cols = 2usize;
    let cw = 468.0 * sx;
    let ch = 112.0 * sy;
    let gx = 20.0 * sx;
    let gy = 14.0 * sy;
    let grid_x0 = px0 + (panel_w - (cw * 2.0 + gx)) * 0.5;
    let grid_y0 = py0 + 88.0 * sy;

    for i in 0..6 {
        let c = i % cols;
        let r = i / cols;
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (c as f32) * (cw + gx);
        let y = grid_y0 + (r as f32) * (ch + gy) - lift;
        draw_glass_card(batcher, x, y, cw, ch, 14.0 * sy, i == sel, [0.40, 0.78, 0.98]);
    }

    fonts.begin();
    fonts.queue_text("AGENDA & RENDEZ-VOUS  ·  GOOGLE CALENDAR", px0 + 36.0 * sx, py0 + 26.0 * sy, 25.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    fonts.queue_text("[D-PAD] NAVIGUER  [OK/B] RETOUR", px0 + panel_w - 340.0 * sx, py0 + 30.0 * sy, 16.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

    for i in 0..6 {
        let c = i % cols;
        let r = i / cols;
        let lift = if i == sel { 5.0 * sy } else { 0.0 };
        let x = grid_x0 + (c as f32) * (cw + gx);
        let y = grid_y0 + (r as f32) * (ch + gy) - lift;

        let (time_str, title_str, date_str, loc_str) = if i < live_cal.count && !live_cal.events[i].title.as_str().is_empty() {
            let ev = &live_cal.events[i];
            let default_d = match i {
                0 => "Dim 22 Nov",
                1 => "Mar 24 Nov",
                2 => "Mer 09 Déc",
                3 => "Lun 14 Déc",
                _ => "À venir",
            };
            let d = if !ev.date.as_str().is_empty() { ev.date.as_str() } else { default_d };
            let tm = if !ev.time.as_str().is_empty() { ev.time.as_str() } else { "20:00" };
            let loc = if !ev.loc.as_str().is_empty() { ev.loc.as_str() } else { "Agenda" };
            (tm, ev.title.as_str(), d, loc)
        } else {
            let ev = &CALENDAR_EVENTS[i % CALENDAR_EVENTS.len()];
            (ev.time_str, ev.title, ev.date_str, ev.location)
        };

        fonts.queue_text(date_str, x + 20.0 * sx, y + 18.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 0.88, 0.55, 0.98]);
        fonts.queue_text(time_str, x + 150.0 * sx, y + 18.0 * sy, 16.0 * sy, vp_w, vp_h, [0.40, 0.82, 0.98, 0.98]);
        fonts.queue_text(title_str, x + 20.0 * sx, y + 48.0 * sy, 16.5 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(loc_str, x + 20.0 * sx, y + 80.0 * sy, 12.5 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.85]);
    }
    fonts.flush(gl);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Justification: signature de rendu / constructeur conservée pour éviter des structs temporaires par frame
pub unsafe fn render_weather_detail(
    gl: &glow::Context,
    hud_overlay: &mut crate::hud_overlay::HudOverlay,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    atmo: &crate::day_cycle::DayAtmosphere,
    draw_glass_card: DrawGlassCardFn<'_>,
    px0: f32,
    py0: f32,
    panel_w: f32,
    sx: f32,
    sy: f32,
    vp_w: f32,
    vp_h: f32,
    sel: usize,
) {
    let weather = crate::live_weather::read_live_weather_snapshot();
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (_a, _b, _w, alpha_deg, doy, insolation) = crate::day_cycle::compute_quebec_solar_cycle(secs);

    use core::fmt::Write;

    let top_w = 968.0 * sx;
    let top_h = 118.0 * sy;
    let top_x = px0 + (panel_w - top_w) * 0.5;
    let top_y = py0 + 84.0 * sy;

    draw_glass_card(batcher, top_x, top_y, top_w, top_h, 16.0 * sy, false, [0.95, 0.65, 0.25]);

    let cw = 310.0 * sx;
    let ch = 240.0 * sy;
    let gx = 19.0 * sx;
    let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
    let grid_y0 = top_y + top_h + 14.0 * sy;

    for i in 0..3 {
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (i as f32) * (cw + gx);
        let y = grid_y0 - lift;
        draw_glass_card(batcher, x, y, cw, ch, 16.0 * sy, i == sel, [0.95, 0.65, 0.25]);
    }

    hud_overlay.begin();
    for i in 0..3 {
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (i as f32) * (cw + gx);
        let y = grid_y0 - lift;
        hud_overlay.push_icon(crate::hud_data::UiIcon::WxSnowSun, x + (cw - 62.0 * sx) * 0.5, y + 18.0 * sy, 62.0 * sx, 62.0 * sy, [0, 0, 0, 0]);
    }
    hud_overlay.flush(gl, vp_w, vp_h);

    fonts.begin();
    fonts.queue_text("OBSERVATOIRE METEO & EPHEMERIDE  ·  QUEBEC", px0 + 36.0 * sx, py0 + 26.0 * sy, 24.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    fonts.queue_text("[D-PAD] JOURS  [OK/B] RETOUR", px0 + panel_w - 310.0 * sx, py0 + 30.0 * sy, 16.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

    let city_cfg = crate::city_config::get();
    let cycle_hdr = format!("CYCLE DIURNE & POSITION DU SOLEIL ({} · {:.2}°, {:.2}°)", city_cfg.name(), city_cfg.lat, city_cfg.lon);
    fonts.queue_text(&cycle_hdr, top_x + 22.0 * sx, top_y + 14.0 * sy, 14.5 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.95]);

    let mut b_elev = StackBuf::<48>::new();
    let elev_sign = if alpha_deg >= 0.0 { "+" } else { "" };
    let _ = write!(b_elev, "Élévation : {}{:.1}°", elev_sign, alpha_deg);
    fonts.queue_text(b_elev.as_str(), top_x + 22.0 * sx, top_y + 38.0 * sy, 19.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);

    let mut b_insol = StackBuf::<48>::new();
    let _ = write!(b_insol, "Ensoleillement : {:.0}%", insolation * 100.0);
    fonts.queue_text(b_insol.as_str(), top_x + 280.0 * sx, top_y + 38.0 * sy, 19.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.70, 0.95]);

    let mut b_doy = StackBuf::<48>::new();
    let _ = write!(b_doy, "Jour de l'année : #{}", doy);
    fonts.queue_text(b_doy.as_str(), top_x + 560.0 * sx, top_y + 38.0 * sy, 19.0 * sy, vp_w, vp_h, [0.85, 0.90, 0.98, 0.90]);

    let fmt_hm = |h: f32| -> (u32, u32) {
        let total_m = (h.rem_euclid(24.0) * 60.0).round() as u32;
        ((total_m / 60) % 24, total_m % 60)
    };
    let (sr_h, sr_m) = fmt_hm(atmo.sunrise_local_h);
    let (sn_h, sn_m) = fmt_hm(atmo.solar_noon_local_h);
    let (ss_h, ss_m) = fmt_hm(atmo.sunset_local_h);
    let mut b_ephem = StackBuf::<128>::new();
    let _ = write!(b_ephem, "Lever : {:02}h{:02}  ·  Midi : {:02}h{:02}  ·  Coucher : {:02}h{:02}  ·  Crépuscule : Civil 33 min", sr_h, sr_m, sn_h, sn_m, ss_h, ss_m);
    fonts.queue_text(b_ephem.as_str(), top_x + 22.0 * sx, top_y + 68.0 * sy, 13.5 * sy, vp_w, vp_h, [0.75, 0.82, 0.92, 0.85]);

    let cur_temp = if weather.ready { weather.current_temp_text.as_str() } else { "--°C" };
    let cur_cond = if weather.ready { weather.current_condition } else { "Synchro Open-Meteo" };
    let mut b_live = StackBuf::<80>::new();
    let _ = write!(b_live, "Cap-Diamant Live : {}  ({})", cur_temp, cur_cond);
    fonts.queue_text(b_live.as_str(), top_x + 22.0 * sx, top_y + 92.0 * sy, 14.5 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);

    for i in 0..3 {
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (i as f32) * (cw + gx);
        let y = grid_y0 - lift;

        let (lbl, temp, cond, wind, precip, uv) = if weather.ready {
            let d = &weather.days[i];
            (d.label, d.temp_text.as_str(), d.condition, d.wind_kmh, d.precip_mm, d.uv_max)
        } else {
            match i {
                0 => ("Aujourd'hui", "--°C", "Synchro...", 15.0, 0.0, 2.0),
                1 => ("Demain", "--°C", "Synchro...", 12.0, 0.0, 2.0),
                _ => ("Après-demain", "--°C", "Synchro...", 10.0, 0.0, 2.0),
            }
        };

        fonts.queue_text(lbl, x + 22.0 * sx, y + 92.0 * sy, 19.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(temp, x + 22.0 * sx, y + 122.0 * sy, 28.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.70, 0.98]);
        fonts.queue_text(cond, x + 22.0 * sx, y + 162.0 * sy, 14.5 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.90]);

        let mut b_line1 = StackBuf::<64>::new();
        let mut b_line2 = StackBuf::<64>::new();
        let _ = write!(b_line1, "Vent max {:.0} km/h · Précip. {:.1} mm", wind, precip);
        let _ = write!(b_line2, "Indice UV max : {:.0}", uv);
        fonts.queue_text(b_line1.as_str(), x + 22.0 * sx, y + 190.0 * sy, 12.0 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.78]);
        fonts.queue_text(b_line2.as_str(), x + 22.0 * sx, y + 209.0 * sy, 12.0 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.78]);
    }
    fonts.flush(gl);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Justification: signature de rendu / constructeur conservée pour éviter des structs temporaires par frame
pub unsafe fn render_tv_inputs_detail(
    gl: &glow::Context,
    hud_overlay: &mut crate::hud_overlay::HudOverlay,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    draw_glass_card: DrawGlassCardFn<'_>,
    px0: f32,
    py0: f32,
    panel_w: f32,
    sx: f32,
    sy: f32,
    vp_w: f32,
    vp_h: f32,
    sel: usize,
    t: f32,
) {
    use crate::folders::TV_INPUT_ITEMS;
    let cw = 300.0 * sx;
    let ch = 320.0 * sy;
    let gx = 20.0 * sx;
    let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
    let grid_y0 = py0 + 104.0 * sy;

    for (i, item) in TV_INPUT_ITEMS.iter().enumerate() {
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (i as f32) * (cw + gx);
        let y = grid_y0 - lift;
        draw_glass_card(batcher, x, y, cw, ch, 18.0 * sy, i == sel, item.accent_rgb);

        let bx = x + cw - 104.0 * sx;
        let by = y + 14.0 * sy;
        draw_glass_card(batcher, bx, by, 90.0 * sx, 22.0 * sy, 8.0 * sy, i == sel, item.accent_rgb);
    }

    let iw = 68.0 * sx;
    let ih = 68.0 * sy;
    hud_overlay.begin();
    for (i, _) in TV_INPUT_ITEMS.iter().enumerate() {
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (i as f32) * (cw + gx);
        let y = grid_y0 - lift;
        hud_overlay.push_icon(crate::hud_data::UiIcon::Hdmi, x + (cw - iw) * 0.5, y + 32.0 * sy, iw, ih, [0, 0, 0, 0]);
    }
    hud_overlay.flush(gl, vp_w, vp_h);

    fonts.begin();
    fonts.queue_text("SOURCES TV  ·  COMMUTATION HDMI & AUDIO", px0 + 36.0 * sx, py0 + 26.0 * sy, 25.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    fonts.queue_text("[D-PAD] CHOISIR  [OK] COMMUTER  [B] RETOUR", px0 + panel_w - 430.0 * sx, py0 + 30.0 * sy, 16.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

    for (i, item) in TV_INPUT_ITEMS.iter().enumerate() {
        let lift = if i == sel { 6.0 * sy } else { 0.0 };
        let x = grid_x0 + (i as f32) * (cw + gx);
        let y = grid_y0 - lift;

        let bx = x + cw - 104.0 * sx;
        let bw = 90.0 * sx;
        let by = y + 14.0 * sy;
        let bh = 22.0 * sy;
        let tw = fonts.measure_text(item.badge, 12.0 * sy);
        fonts.queue_text(item.badge, bx + (bw - tw) * 0.5, by + (bh - 12.0 * sy) * 0.5, 12.0 * sy, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.98]);

        let cec_lbl = crate::renderer::read_hdmi_cec_label(item.id, t);
        let title_disp = if let Some(ref lbl) = cec_lbl {
            let trimmed = lbl.trim();
            if !trimmed.is_empty()
                && !lbl.eq_ignore_ascii_case(item.title)
                && !item.title.to_ascii_lowercase().starts_with(&trimmed.to_ascii_lowercase())
            {
                format!("{} · {}", item.title, trimmed.chars().take(14).collect::<String>())
            } else {
                item.title.to_string()
            }
        } else {
            item.title.to_string()
        };
        let max_tw = cw - 44.0 * sx;
        let mut t_sz = 20.0 * sy;
        let measured = fonts.measure_text(&title_disp, t_sz);
        if measured > max_tw && measured > 1.0 {
            t_sz = (t_sz * (max_tw / measured)).max(14.5 * sy);
        }
        fonts.queue_text(&title_disp, x + 22.0 * sx, y + 122.0 * sy, t_sz, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(item.subtitle, x + 22.0 * sx, y + 156.0 * sy, 14.0 * sy, vp_w, vp_h, [0.85, 0.90, 0.98, 0.88]);

        let desc = match i {
            0 => "Signal Direct 144Hz · Latence < 1ms\nVRR FreeSync Premium · HDR 10+",
            1 => "Signal Consoles 60Hz HDR · Surround\nDétection Automatique ALLM",
            _ => "Canal Audio eARC · Passthrough\nDolby Atmos & DTS-HD Master Audio",
        };
        for (ln_i, ln) in desc.lines().enumerate() {
            fonts.queue_text(ln, x + 22.0 * sx, y + 202.0 * sy + (ln_i as f32) * 20.0 * sy, 12.5 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.80]);
        }

        if i == sel {
            fonts.queue_text(">> ENTRÉE SÉLECTIONNÉE <<", x + 22.0 * sx, y + ch - 28.0 * sy, 13.5 * sy, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.98]);
        } else {
            fonts.queue_text("Appuyer sur OK pour basculer", x + 22.0 * sx, y + ch - 28.0 * sy, 12.0 * sy, vp_w, vp_h, [0.55, 0.62, 0.72, 0.70]);
        }
    }
    fonts.flush(gl);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Justification: signature de rendu / constructeur conservée pour éviter des structs temporaires par frame
pub unsafe fn render_apps_detail(
    gl: &glow::Context,
    hud_overlay: &mut crate::hud_overlay::HudOverlay,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    draw_glass_card: DrawGlassCardFn<'_>,
    px0: f32,
    py0: f32,
    panel_w: f32,
    sx: f32,
    sy: f32,
    vp_w: f32,
    vp_h: f32,
    sel: usize,
    t: f32,
) {
    crate::folders::with_apps_and_store_items(|items| {
        const PAGE_SIZE: usize = 12;
        let total = items.len();
        let total_pages = total.max(1).div_ceil(PAGE_SIZE);
        let sel_clamped = sel.min(total.saturating_sub(1));
        let page = (sel_clamped / PAGE_SIZE).min(total_pages.saturating_sub(1));
        let start = page * PAGE_SIZE;
        let cols = 4usize;
        let cw = 228.0 * sx;
        let ch = 124.0 * sy;
        let gx = 16.0 * sx;
        let gy = 14.0 * sy;
        let grid_x0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
        let grid_y0 = py0 + 82.0 * sy;

        for slot in 0..PAGE_SIZE {
            let idx = start + slot;
            if idx >= total { break; }
            let item = &items[idx];
            let c = slot % cols;
            let r = slot / cols;
            let lift = if idx == sel_clamped { 7.0 * sy } else { 0.0 };
            let x = grid_x0 + (c as f32) * (cw + gx);
            let y = grid_y0 + (r as f32) * (ch + gy) - lift;
            let accent = if item.is_store_dl { [0.96, 0.72, 0.22] } else { [0.22, 0.78, 0.96] };
            draw_glass_card(batcher, x, y, cw, ch, 14.0 * sy, idx == sel_clamped, accent);
            let bx = x + cw - 78.0 * sx;
            let by = y + 16.0 * sy;
            draw_glass_card(batcher, bx, by, 64.0 * sx, 26.0 * sy, 8.0 * sy, idx == sel_clamped, accent);
        }

        hud_overlay.begin();
        for slot in 0..PAGE_SIZE {
            let idx = start + slot;
            if idx >= total { break; }
            let item = &items[idx];
            let c = slot % cols;
            let r = slot / cols;
            let lift = if idx == sel_clamped { 7.0 * sy } else { 0.0 };
            let x = grid_x0 + (c as f32) * (cw + gx);
            let y = grid_y0 + (r as f32) * (ch + gy) - lift;
            let p_low = item.target.to_ascii_lowercase();
            let icon = if p_low.contains("netflix") {
                crate::hud_data::UiIcon::Netflix
            } else if p_low.contains("youtube") || p_low.contains("smarttube") {
                crate::hud_data::UiIcon::YouTube
            } else if p_low.contains("stremio") || p_low.contains("vlc") || p_low.contains("kodi") {
                crate::hud_data::UiIcon::Stremio
            } else if p_low.contains("jellyfin") || p_low.contains("plex") || p_low.contains("media") {
                crate::hud_data::UiIcon::Jellyfin
            } else if p_low.contains("retroarch") || p_low.contains("moonlight") || p_low.contains("limelight") {
                crate::hud_data::UiIcon::Arcade
            } else if p_low.contains("freedoom") || p_low.contains("doom") {
                crate::hud_data::UiIcon::Doom
            } else if p_low.contains("settings") {
                crate::hud_data::UiIcon::Settings
            } else if p_low.contains("browser") {
                crate::hud_data::UiIcon::GlassEarth
            } else if item.is_store_dl {
                crate::hud_data::UiIcon::SmartHome
            } else {
                crate::hud_data::UiIcon::LogoGaia
            };
            hud_overlay.push_icon(icon, x + 14.0 * sx, y + 30.0 * sy, 46.0 * sx, 46.0 * sy, [0, 0, 0, 0]);
        }
        hud_overlay.flush(gl, vp_w, vp_h);

        fonts.begin();
        let mut hbuf = [0u8; 96];
        let htxt = crate::renderer::fmt_stack_str(&mut hbuf, format_args!("APPS & STORE  ·  PAGE {}/{}  ({} ÉLÉMENTS)", page + 1, total_pages, total));
        fonts.queue_text(htxt, px0 + 36.0 * sx, py0 + 26.0 * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        let store_st = crate::renderer::read_store_status_parsed(t);
        if let Some(ref st) = store_st {
            let st_txt = crate::renderer::format_store_banner(st);
            fonts.queue_text(&st_txt, px0 + panel_w - 520.0 * sx, py0 + 30.0 * sy, 15.5 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.98]);
        } else {
            fonts.queue_text("[D-PAD] CHOISIR  [OK] LANCER / INSTALLER  [B] FERMER", px0 + panel_w - 470.0 * sx, py0 + 30.0 * sy, 15.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);
        }

        for slot in 0..PAGE_SIZE {
            let idx = start + slot;
            if idx >= total { break; }
            let item = &items[idx];
            let c = slot % cols;
            let r = slot / cols;
            let lift = if idx == sel_clamped { 6.0 * sy } else { 0.0 };
            let x = grid_x0 + (c as f32) * (cw + gx);
            let y = grid_y0 + (r as f32) * (ch + gy) - lift;
            let active_dl = item.is_store_dl
                .then(|| item.target.strip_prefix("store_dl:"))
                .flatten()
                .and_then(|sid| store_st.as_ref().filter(|st| st.id == sid));
            let (badge_owned, bcol) = if let Some(st) = active_dl {
                if st.state == "downloading" {
                    (format!("{}%", st.pct), [0.40, 0.92, 1.0, 0.98])
                } else if st.state == "error" {
                    ("ERR".to_string(), [1.0, 0.45, 0.45, 0.98])
                } else {
                    ("OK".to_string(), [0.45, 1.0, 0.65, 0.98])
                }
            } else if item.is_store_dl {
                ("STORE".to_string(), [1.0, 0.85, 0.40, 0.98])
            } else {
                ("APP".to_string(), [0.55, 0.92, 1.0, 0.98])
            };
            fonts.queue_text(&badge_owned, x + cw - 66.0 * sx, y + 21.0 * sy, 12.5 * sy, vp_w, vp_h, bcol);

            let t_short: String = item.title.chars().take(18).collect();
            fonts.queue_text(&t_short, x + 70.0 * sx, y + 48.0 * sy, 15.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            let sub_src = active_dl.map(|st| st.msg.as_str()).unwrap_or(item.subtitle.as_str());
            let s_short: String = sub_src.chars().take(24).collect();
            fonts.queue_text(&s_short, x + 16.0 * sx, y + 88.0 * sy, 11.5 * sy, vp_w, vp_h, [0.78, 0.84, 0.94, 0.82]);
        }
        fonts.flush(gl);
    });
}


#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Justification: signature de rendu / constructeur conservée pour éviter des structs temporaires par frame
pub unsafe fn render_settings_detail(
    gl: &glow::Context,
    batcher: &mut crate::renderer::ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    draw_glass_card: &dyn Fn(&mut crate::renderer::ZeroAllocUiBatcher, f32, f32, f32, f32, f32, bool, [f32; 3]),
    px0: f32,
    py0: f32,
    panel_w: f32,
    sx: f32,
    sy: f32,
    vp_w: f32,
    vp_h: f32,
    sel: usize,
) {
    let mp = gaia_core::module_prefs::get();
    let city = crate::city_config::get();
    let rows: [(&str, String, [f32; 3]); 8] = [
        ("VILLE METEO & SOLAIRE", city.name().to_string(), [0.35, 0.80, 1.0]),
        ("UNITE METEO", if mp.temp_fahrenheit { "Fahrenheit (°F)".into() } else { "Celsius (°C)".into() }, [0.35, 0.80, 1.0]),
        ("EFFETS METEO SHADER", if mp.weather_fx_enabled { "Actifs (Pluie/Neige)".into() } else { "Désactivés".into() }, [0.35, 0.80, 1.0]),
        ("CALENDRIER : SEMAINE", if mp.week_starts_monday { "Début Lundi".into() } else { "Début Dimanche".into() }, [0.55, 0.78, 1.0]),
        ("CALENDRIER : PRIVE", if mp.calendar_private_mode { "Titres masqués".into() } else { "Affichage complet".into() }, [0.55, 0.78, 1.0]),
        ("CYCLE HORAIRE : FORMAT", if mp.clock_24h { "24 Heures".into() } else { "12 Heures AM/PM".into() }, [0.95, 0.78, 0.35]),
        ("CYCLE HORAIRE : MODE", mp.solar_mode.label().to_string(), [0.95, 0.78, 0.35]),
        ("PARAMETRES ANDROID TV", "Ouvrir le système TV".into(), [0.75, 0.78, 0.85]),
    ];

    let cols = 2usize;
    let cw = 468.0 * sx;
    let ch = 82.0 * sy;
    let gx = 20.0 * sx;
    let gy = 14.0 * sy;
    let gx0 = px0 + (panel_w - (cw * 2.0 + gx)) * 0.5;
    let gy0 = py0 + 88.0 * sy;
    let sel_c = sel.min(7);

    for (i, (_, _, acc)) in rows.iter().enumerate() {
        let c = i % cols;
        let r = i / cols;
        let lift = if i == sel_c { 4.0 * sy } else { 0.0 };
        let x = gx0 + (c as f32) * (cw + gx);
        let y = gy0 + (r as f32) * (ch + gy) - lift;
        draw_glass_card(batcher, x, y, cw, ch, 14.0 * sy, i == sel_c, *acc);
    }

    fonts.begin();
    fonts.queue_text("PARAMETRES GAIA-TV  ·  CALENDRIER, METEO & CYCLE HORAIRE", px0 + 36.0 * sx, py0 + 26.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    fonts.queue_text("[D-PAD] CHOISIR   [OK] MODIFIER   [B] RETOUR", px0 + panel_w - 430.0 * sx, py0 + 30.0 * sy, 15.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);
    for (i, (lbl, val, acc)) in rows.iter().enumerate() {
        let c = i % cols;
        let r = i / cols;
        let lift = if i == sel_c { 4.0 * sy } else { 0.0 };
        let x = gx0 + (c as f32) * (cw + gx);
        let y = gy0 + (r as f32) * (ch + gy) - lift;
        fonts.queue_text(lbl, x + 18.0 * sx, y + 14.0 * sy, 13.5 * sy, vp_w, vp_h, [0.76, 0.84, 0.94, 0.88]);
        fonts.queue_text(val, x + 18.0 * sx, y + 40.0 * sy, 19.0 * sy, vp_w, vp_h, [acc[0], acc[1], acc[2], 0.98]);
    }
    fonts.flush(gl);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub unsafe fn render_dlna_browser_detail(
    gl: &glow::Context,
    batcher: &mut crate::renderer::ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    draw_glass_card: DrawGlassCardFn<'_>,
    px0: f32,
    py0: f32,
    panel_w: f32,
    sx: f32,
    sy: f32,
    vp_w: f32,
    vp_h: f32,
    sel: usize,
) {
    let snap = crate::dlna_tv::snapshot();
    const PAGE_SIZE: usize = 8;
    let total = snap.entries.len();
    let total_pages = total.max(1).div_ceil(PAGE_SIZE);
    let sel_clamped = sel.min(total.saturating_sub(1));
    let page = (sel_clamped / PAGE_SIZE).min(total_pages.saturating_sub(1));
    let start = page * PAGE_SIZE;

    let cols = 2usize;
    let cw = 468.0 * sx;
    let ch = 82.0 * sy;
    let gx = 20.0 * sx;
    let gy = 14.0 * sy;
    let gx0 = px0 + (panel_w - (cw * 2.0 + gx)) * 0.5;
    let gy0 = py0 + 92.0 * sy;

    for slot in 0..PAGE_SIZE {
        let idx = start + slot;
        if idx >= total {
            break;
        }
        let ent = &snap.entries[idx];
        let c = slot % cols;
        let r = slot / cols;
        let lift = if idx == sel_clamped { 5.0 * sy } else { 0.0 };
        let x = gx0 + (c as f32) * (cw + gx);
        let y = gy0 + (r as f32) * (ch + gy) - lift;
        let acc = if ent.is_action {
            [0.98, 0.74, 0.24]
        } else if ent.is_folder {
            [0.24, 0.78, 0.98]
        } else {
            [0.26, 0.92, 0.58]
        };
        draw_glass_card(batcher, x, y, cw, ch, 14.0 * sy, idx == sel_clamped, acc);
        draw_glass_card(
            batcher,
            x + cw - 102.0 * sx,
            y + 14.0 * sy,
            88.0 * sx,
            24.0 * sy,
            8.0 * sy,
            idx == sel_clamped,
            acc,
        );
    }

    fonts.begin();
    let crumb_short: String = snap.breadcrumb.chars().take(34).collect();
    let hdr = format!("MÉDIATHÈQUE DLNA LAN  ·  {}", crumb_short);
    fonts.queue_text(&hdr, px0 + 36.0 * sx, py0 + 24.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    let status_short: String = if snap.loading {
        "Scan LAN...".to_string()
    } else if total_pages > 1 {
        format!("{} · p.{}/{}", snap.status_msg.chars().take(28).collect::<String>(), page + 1, total_pages)
    } else {
        snap.status_msg.chars().take(38).collect()
    };
    fonts.queue_text(&status_short, px0 + 36.0 * sx, py0 + 54.0 * sy, 13.5 * sy, vp_w, vp_h, [0.55, 0.85, 1.0, 0.92]);
    fonts.queue_text(
        "[OK] Ouvrir / Lire   [B] Remonter / Fermer",
        px0 + panel_w - 400.0 * sx,
        py0 + 30.0 * sy,
        15.0 * sy,
        vp_w,
        vp_h,
        [0.90, 0.93, 0.98, 0.88],
    );

    for slot in 0..PAGE_SIZE {
        let idx = start + slot;
        if idx >= total {
            break;
        }
        let ent = &snap.entries[idx];
        let c = slot % cols;
        let r = slot / cols;
        let lift = if idx == sel_clamped { 5.0 * sy } else { 0.0 };
        let x = gx0 + (c as f32) * (cw + gx);
        let y = gy0 + (r as f32) * (ch + gy) - lift;
        let bcol = if ent.is_action {
            [1.0, 0.86, 0.42, 0.98]
        } else if ent.is_folder {
            [0.52, 0.88, 1.0, 0.98]
        } else {
            [0.44, 0.98, 0.72, 0.98]
        };
        let bw = fonts.measure_text(ent.badge, 11.5 * sy);
        fonts.queue_text(
            ent.badge,
            x + cw - 102.0 * sx + (88.0 * sx - bw) * 0.5,
            y + 20.0 * sy,
            11.5 * sy,
            vp_w,
            vp_h,
            bcol,
        );
        let t_short: String = ent.title.chars().take(30).collect();
        let s_short: String = ent.subtitle.chars().take(40).collect();
        fonts.queue_text(&t_short, x + 18.0 * sx, y + 18.0 * sy, 16.5 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text(&s_short, x + 18.0 * sx, y + 48.0 * sy, 12.5 * sy, vp_w, vp_h, [0.76, 0.84, 0.94, 0.85]);
    }
    fonts.flush(gl);
}

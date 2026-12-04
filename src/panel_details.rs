//! GAIA-TV OS — Panneaux détaillés Agenda & Observatoire Météo
//! Extraits de `renderer.rs` pour alléger le pipeline principal.

use crate::renderer::{StackBuf, ZeroAllocUiBatcher};

#[allow(clippy::too_many_arguments)]
pub unsafe fn render_calendar_detail(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    draw_glass_card: &dyn Fn(&mut ZeroAllocUiBatcher, f32, f32, f32, f32, f32, bool, [f32; 3]),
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

#[allow(clippy::too_many_arguments)]
pub unsafe fn render_weather_detail(
    gl: &glow::Context,
    hud_overlay: &mut crate::hud_overlay::HudOverlay,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    atmo: &crate::day_cycle::DayAtmosphere,
    draw_glass_card: &dyn Fn(&mut ZeroAllocUiBatcher, f32, f32, f32, f32, f32, bool, [f32; 3]),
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

    fonts.queue_text("CYCLE DIURNE & POSITION DU SOLEIL (46.81° N, -71.21° W)", top_x + 22.0 * sx, top_y + 14.0 * sy, 14.5 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.95]);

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

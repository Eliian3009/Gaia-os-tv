//! GAIA-TV OS — Veille Horloge OLED anti-marquage (`src/render/screensaver/oled.rs`, Lot 10.1)

use crate::render::hud_cache::read_now_playing_cached;
use crate::renderer::{ChalkLeftHeaderBuf, ZeroAllocUiBatcher};
use glow::HasContext;

pub unsafe fn render_oled_clock_screensaver<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &ChalkLeftHeaderBuf,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    draw_text_fn: &mut FText,
) where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    let mprefs_ss = gaia_core::module_prefs::get();
    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    batcher.begin();
    batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.0, 0.0, 0.0, 1.0]);
    batcher.flush(gl);

    let ox = vp_w * 0.5 - 240.0 + (time_sec * 0.045).sin() * 140.0;
    let oy = vp_h * 0.5 - 110.0 + (time_sec * 0.031).cos() * 75.0;
    draw_text_fn(header.clock.as_str(), ox, oy, 3.5, [0.86, 0.90, 0.96, 0.92]);
    draw_text_fn(header.date.as_str(), ox, oy + 108.0, 1.20, [0.72, 0.78, 0.88, 0.85]);

    let city_cfg = crate::city_config::get();
    let live_wx = crate::live_weather::read_live_weather_snapshot();
    if live_wx.ready {
        let (temp_val, unit_lbl) = mprefs_ss.convert_temp(live_wx.current_temp_c);
        let wx_line = format!(
            "{} · {}{} · {}",
            city_cfg.name().to_uppercase(),
            temp_val,
            unit_lbl,
            live_wx.current_condition
        );
        draw_text_fn(&wx_line, ox, oy + 158.0, 0.95, [0.55, 0.78, 0.94, 0.86]);
    } else {
        draw_text_fn(&city_cfg.name().to_uppercase(), ox, oy + 158.0, 0.95, [0.55, 0.78, 0.94, 0.86]);
    }
    if let Some(np) = read_now_playing_cached(time_sec) {
        let np_clean = gaia_core::notif_toast::sanitize_hud_text(&np);
        let np_short: String = np_clean.chars().take(42).collect();
        let np_line = format!("[~] {}", np_short);
        draw_text_fn(&np_line, ox, oy + 206.0, 0.82, [0.40, 0.92, 0.72, 0.90]);
    }
}

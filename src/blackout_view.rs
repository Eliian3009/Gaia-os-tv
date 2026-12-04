//! GAIA-TV OS — Vue « Écran Noir Audio Pur » (15 FPS, OLED / zéro chauffe)
//! Fond noir pur + onde cuivrée 32 segments pilotée par `audio_rms_norm()`.

use glow::HasContext;

pub unsafe fn render_audio_blackout(
    gl: &glow::Context,
    batcher: &mut crate::renderer::ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    hour_f: f32,
    t: f32,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
) {
    gl.disable(glow::DEPTH_TEST);
    gl.clear_color(0.0, 0.0, 0.0, 1.0);
    gl.clear(glow::COLOR_BUFFER_BIT);
    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    let rms = crate::audio_rms_norm();
    batcher.begin();
    let segs = 32usize;
    let seg_w = vp_w / (segs as f32);
    let base_y = vp_h - 10.0 * sy;
    for i in 0..segs {
        let phase = (i as f32) * 0.35 + t * 3.2;
        let env = 0.25 + 0.75 * (0.5 + 0.5 * phase.sin());
        let amp = (2.0 + rms * 14.0 * env) * sy;
        let x = (i as f32) * seg_w;
        let alpha = (0.35 + rms * 0.55 * env).clamp(0.25, 0.92);
        batcher.push_px_quad(
            x + 2.0 * sx,
            base_y - amp,
            (seg_w - 4.0 * sx).max(2.0),
            amp,
            vp_w,
            vp_h,
            [0.88, 0.56, 0.28, alpha],
        );
    }
    batcher.flush(gl);

    let hh = (hour_f.floor() as u32) % 24;
    let mm = ((hour_f.fract() * 60.0).floor() as u32) % 60;
    let mut hbuf = crate::renderer::StackBuf::<32>::new();
    {
        use core::fmt::Write;
        let _ = write!(hbuf, "{:02}:{:02}  ·  AUDIO PUR", hh, mm);
    }
    fonts.queue_text(
        hbuf.as_str(),
        44.0 * sx,
        38.0 * sy,
        20.0 * sy,
        vp_w,
        vp_h,
        [0.46, 0.48, 0.52, 0.72],
    );
    fonts.flush(gl);
}

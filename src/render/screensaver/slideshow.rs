//! GAIA-TV OS — Veille Diaporama Photos OpenGL double-tampon (`src/render/screensaver/slideshow.rs`, Lot 10.1)

use crate::render::screensaver::oled::render_oled_clock_screensaver;
use crate::render::washi::draw_fullscreen_rgba_tex_alpha;
use crate::renderer::{ChalkLeftHeaderBuf, ZeroAllocUiBatcher};
use glow::HasContext;

struct SlideshowDoubleTex {
    tex_prev: glow::Texture,
    tex_curr: glow::Texture,
    curr_path: String,
    has_prev: bool,
    transition_start_sec: f32,
}

static SLIDESHOW_TEX: std::sync::OnceLock<std::sync::Mutex<Option<SlideshowDoubleTex>>> = std::sync::OnceLock::new();

unsafe fn alloc_slideshow_tex_1280x720(gl: &glow::Context) -> Option<glow::Texture> {
    let tex = gl.create_texture().ok()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA8 as i32,
        1280,
        720,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        None,
    );
    Some(tex)
}

/// Upload sans I/O disque (reçoit le buffer `Arc<Vec<u8>>` préchargé par `gaia-photo-loader`)
/// et affiche un fondu enchaîné de 600 ms entre `tex_prev` et `tex_curr` (Lot 8.7).
unsafe fn draw_preloaded_slideshow_rgba(
    gl: &glow::Context,
    raw_path: &str,
    pixels: &[u8],
    time_sec: f32,
) -> bool {
    if pixels.len() != gaia_core::slideshow_loader::RAW_RGBA_BYTES {
        return false;
    }
    let lock = SLIDESHOW_TEX.get_or_init(|| std::sync::Mutex::new(None));
    let Ok(mut guard) = lock.try_lock() else {
        return false;
    };
    if guard.is_none() {
        let (Some(tex_prev), Some(tex_curr)) = (
            alloc_slideshow_tex_1280x720(gl),
            alloc_slideshow_tex_1280x720(gl),
        ) else {
            return false;
        };
        *guard = Some(SlideshowDoubleTex {
            tex_prev,
            tex_curr,
            curr_path: String::new(),
            has_prev: false,
            transition_start_sec: time_sec,
        });
    }
    let Some(cache) = guard.as_mut() else {
        return false;
    };
    if cache.curr_path != raw_path {
        let had_prev = !cache.curr_path.is_empty();
        if had_prev {
            std::mem::swap(&mut cache.tex_prev, &mut cache.tex_curr);
        }
        gl.bind_texture(glow::TEXTURE_2D, Some(cache.tex_curr));
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            0,
            1280,
            720,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(pixels),
        );
        cache.has_prev = had_prev;
        cache.curr_path = raw_path.to_string();
        cache.transition_start_sec = time_sec;
    }
    let tex_prev = cache.tex_prev;
    let tex_curr = cache.tex_curr;
    let has_prev = cache.has_prev;
    let elapsed = (time_sec - cache.transition_start_sec).max(0.0);
    let fade = if has_prev { (elapsed / 0.60).clamp(0.0, 1.0) } else { 1.0 };
    drop(guard);

    if has_prev && fade < 0.999 {
        draw_fullscreen_rgba_tex_alpha(gl, tex_prev, 1.0);
        draw_fullscreen_rgba_tex_alpha(gl, tex_curr, fade);
    } else {
        draw_fullscreen_rgba_tex_alpha(gl, tex_curr, 1.0);
    }
    true
}


pub unsafe fn render_photo_slideshow_screensaver<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &ChalkLeftHeaderBuf,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    draw_text_fn: &mut FText,
) -> bool
where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    let desired_slot = (time_sec.max(0.0) / 12.0) as usize;
    if let Some(slide) = gaia_core::slideshow_loader::poll_slide_nonblocking(desired_slot) {
        let drew_tex = slide
            .rgba
            .as_ref()
            .map(|(p, arc)| draw_preloaded_slideshow_rgba(gl, p, arc.as_slice(), time_sec))
            .unwrap_or(false);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        let clean_name = gaia_core::notif_toast::sanitize_hud_text(&slide.display_name);
        if drew_tex {
            batcher.begin();
            batcher.push_px_quad(0.0, vp_h - 148.0, vp_w, 148.0, vp_w, vp_h, [0.02, 0.025, 0.035, 0.64]);
            batcher.push_px_quad(0.0, vp_h - 148.0, vp_w, 2.0, vp_w, vp_h, [0.35, 0.78, 0.95, 0.70]);
            batcher.flush(gl);

            draw_text_fn(header.clock.as_str(), 72.0, vp_h - 122.0, 2.0, [0.96, 0.97, 0.99, 0.96]);
            draw_text_fn(header.date.as_str(), 330.0, vp_h - 108.0, 0.95, [0.85, 0.89, 0.95, 0.90]);
            let label = format!("DIAPORAMA ({}/{}) · {}", slide.idx_1, slide.total, clean_name);
            draw_text_fn(&label, 330.0, vp_h - 62.0, 0.92, [0.55, 0.85, 0.98, 0.92]);
        } else {
            batcher.begin();
            batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.02, 0.025, 0.035, 1.0]);
            batcher.push_px_quad(120.0, 120.0, vp_w - 240.0, vp_h - 240.0, vp_w, vp_h, [0.05, 0.065, 0.088, 0.95]);
            batcher.push_px_quad(120.0, 120.0, vp_w - 240.0, 3.0, vp_w, vp_h, [0.35, 0.78, 0.95, 0.70]);
            batcher.flush(gl);

            draw_text_fn(header.clock.as_str(), 150.0, 150.0, 2.2, [0.95, 0.96, 0.98, 0.96]);
            draw_text_fn(header.date.as_str(), 150.0, 224.0, 1.0, [0.80, 0.84, 0.92, 0.88]);
            let label = format!("DIAPORAMA ({}/{}) · {}", slide.idx_1, slide.total, clean_name);
            draw_text_fn(&label, 150.0, vp_h - 190.0, 0.95, [0.55, 0.85, 0.98, 0.90]);
        }
        return true;
    }
    false
}

/// Rendu des modes veille alternatifs (`Horloge OLED` anti-marquage & `Diaporama Photos`).
/// Retourne `true` si la frame est entièrement rendue, sinon `false` pour repli Ardoise Washi.
pub(crate) unsafe fn render_alt_screensaver_mode<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &ChalkLeftHeaderBuf,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    draw_text_fn: &mut FText,
) -> bool
where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    let mprefs_ss = gaia_core::module_prefs::get();
    if mprefs_ss.screensaver_mode == gaia_core::module_prefs::ScreensaverMode::OledClock {
        render_oled_clock_screensaver(gl, batcher, header, time_sec, vp_w, vp_h, draw_text_fn);
        return true;
    }
    if mprefs_ss.screensaver_mode == gaia_core::module_prefs::ScreensaverMode::PhotoSlideshow {
        return render_photo_slideshow_screensaver(gl, batcher, header, time_sec, vp_w, vp_h, draw_text_fn);
    }
    false
}

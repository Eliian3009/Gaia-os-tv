//! GAIA-TV OS — Modales Liquid Glass, Dossiers, QR Mobile, 90 Modules & Onboarding (`src/render/modals.rs`, Lot 10.1)

use crate::app_grid::GAME_HUB_ITEMS;
use crate::folders::{ActiveFolderKind, FolderNavigationState, GAIA_MODULES, VIDEO_APPS};
use crate::render::hud_cache::read_watch_next_cached;
use crate::renderer::{fmt_stack_str, LiveHomePipeline, ModalTransform, StackBuf, ZeroAllocUiBatcher};
use glow::HasContext;

pub unsafe fn render_folder_modal<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    folders: &FolderNavigationState,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    if !folders.is_open() {

        return;

    }



    let modal_x = vp_w * 0.18;

    let modal_y = vp_h * 0.16;

    let modal_w = vp_w * 0.64;

    let modal_h = vp_h * 0.68;



    gl.enable(glow::BLEND);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);



    batcher.begin();

    batcher.push_px_quad(

        modal_x - 3.0,

        modal_y - 3.0,

        modal_w + 6.0,

        modal_h + 6.0,

        vp_w,

        vp_h,

        [0.92, 0.45, 0.20, 0.90],

    );

    batcher.push_px_quad(

        modal_x,

        modal_y,

        modal_w,

        modal_h,

        vp_w,

        vp_h,

        [0.06, 0.08, 0.12, 0.95],

    );

    batcher.push_px_quad(

        modal_x,

        modal_y,

        modal_w,

        52.0,

        vp_w,

        vp_h,

        [0.12, 0.15, 0.22, 0.98],

    );

    batcher.flush(gl);



    match folders.active_folder {

        ActiveFolderKind::Video => {

            draw_text_fn("DOSSIER VIDÉOS & STREAMING", modal_x + 24.0, modal_y + 14.0, 1.10, [0.98, 0.98, 1.0, 1.0]);

            

            let item_w = (modal_w - 60.0) / 2.0;

            let item_h = 58.0;

            

            for (i, app) in VIDEO_APPS.iter().enumerate() {

                let col = (i % 2) as f32;

                let row = (i / 2) as f32;

                let ix = modal_x + 20.0 + col * (item_w + 20.0);

                let iy = modal_y + 72.0 + row * (item_h + 14.0);

                

                let is_sel = i == folders.selected_idx;

                let bg_col = if is_sel {

                    [0.22, 0.28, 0.42, 0.95]

                } else {

                    [0.10, 0.12, 0.18, 0.85]

                };

                

                batcher.begin();

                if is_sel {

                    batcher.push_px_quad(ix - 2.0, iy - 2.0, item_w + 4.0, item_h + 4.0, vp_w, vp_h, [app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2], 0.95]);

                }

                batcher.push_px_quad(ix, iy, item_w, item_h, vp_w, vp_h, bg_col);

                batcher.push_px_quad(ix, iy, 6.0, item_h, vp_w, vp_h, [app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2], 1.0]);

                batcher.flush(gl);

                

                let title_col = if is_sel { [1.0, 1.0, 1.0, 1.0] } else { [0.85, 0.88, 0.92, 0.9] };

                draw_text_fn(app.title, ix + 16.0, iy + 10.0, 1.05, title_col);

                draw_text_fn(app.subtitle, ix + 16.0, iy + 32.0, 0.80, [0.65, 0.70, 0.80, 0.85]);

            }

        }

        ActiveFolderKind::Games => {
            let detected = crate::app_grid::detected_compatible_games();
            let mut hdr_buf = [0u8; 64];
            let hdr_txt = fmt_stack_str(&mut hdr_buf, format_args!("DOSSIER JEUX · {} COMPATIBLES", detected.len()));
            draw_text_fn(hdr_txt, modal_x + 24.0, modal_y + 14.0, 1.10, [0.98, 0.98, 1.0, 1.0]);

            let page_start = (folders.selected_idx / 6) * 6;
            let page_indices = &detected[page_start.min(detected.len())..(page_start + 6).min(detected.len())];

            let item_w = modal_w - 48.0;
            let item_h = 44.0;

            for (idx_rel, &game_idx) in page_indices.iter().enumerate() {
                let game = &GAME_HUB_ITEMS[game_idx];

                let actual_idx = page_start + idx_rel;

                let iy = modal_y + 70.0 + (idx_rel as f32) * (item_h + 10.0);

                let is_sel = actual_idx == folders.selected_idx;

                

                let bg_col = if is_sel {

                    [0.24, 0.18, 0.35, 0.95]

                } else {

                    [0.10, 0.12, 0.18, 0.85]

                };

                

                batcher.begin();

                if is_sel {

                    batcher.push_px_quad(modal_x + 22.0, iy - 2.0, item_w + 4.0, item_h + 4.0, vp_w, vp_h, [0.92, 0.40, 0.25, 0.95]);

                }

                batcher.push_px_quad(modal_x + 24.0, iy, item_w, item_h, vp_w, vp_h, bg_col);

                batcher.flush(gl);

                

                let title_col = if is_sel { [1.0, 0.95, 0.85, 1.0] } else { [0.85, 0.88, 0.92, 0.9] };

                draw_text_fn(game.title, modal_x + 40.0, iy + 8.0, 1.00, title_col);

                draw_text_fn(game.category, modal_x + item_w - 120.0, iy + 10.0, 0.80, [0.95, 0.65, 0.20, 0.90]);

            }

        }

        ActiveFolderKind::Gaia => {

            draw_text_fn("DOSSIER GAIA · MODULES SYSTÈME", modal_x + 24.0, modal_y + 14.0, 1.10, [0.20, 0.90, 0.70, 1.0]);

            

            let item_w = (modal_w - 60.0) / 2.0;

            let item_h = 58.0;

            

            for (i, module) in GAIA_MODULES.iter().enumerate() {

                let col = (i % 2) as f32;

                let row = (i / 2) as f32;

                let ix = modal_x + 20.0 + col * (item_w + 20.0);

                let iy = modal_y + 72.0 + row * (item_h + 14.0);

                

                let is_sel = i == folders.selected_idx;

                let bg_col = if is_sel {

                    [0.15, 0.32, 0.28, 0.95]

                } else {

                    [0.10, 0.12, 0.18, 0.85]

                };

                

                batcher.begin();

                if is_sel {

                    batcher.push_px_quad(ix - 2.0, iy - 2.0, item_w + 4.0, item_h + 4.0, vp_w, vp_h, [module.accent_rgb[0], module.accent_rgb[1], module.accent_rgb[2], 0.95]);

                }

                batcher.push_px_quad(ix, iy, item_w, item_h, vp_w, vp_h, bg_col);

                batcher.push_px_quad(ix, iy, 6.0, item_h, vp_w, vp_h, [module.accent_rgb[0], module.accent_rgb[1], module.accent_rgb[2], 1.0]);

                batcher.flush(gl);

                

                let title_col = if is_sel { [1.0, 1.0, 1.0, 1.0] } else { [0.85, 0.88, 0.92, 0.9] };

                draw_text_fn(module.title, ix + 16.0, iy + 10.0, 1.05, title_col);

                draw_text_fn(module.subtitle, ix + 16.0, iy + 32.0, 0.80, [0.65, 0.70, 0.80, 0.85]);

            }

        }

        ActiveFolderKind::TvInputs | ActiveFolderKind::WeatherDetail | ActiveFolderKind::CalendarDetail | ActiveFolderKind::Apps | ActiveFolderKind::Settings | ActiveFolderKind::DlnaBrowser => {}
        ActiveFolderKind::None => {}
    }


    draw_text_fn(

        "[OK] Lancer la sélection    [Flèches] Naviguer    [B / Retour] Fermer le dossier",

        modal_x + 24.0,

        modal_y + modal_h - 32.0,

        0.82,

        [0.85, 0.75, 0.60, 0.95],

    );

}



pub(crate) unsafe fn render_onboarding_overlay(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
    t: f32,
) {
    use core::fmt::Write;
    use glow::HasContext;
    let ob = crate::prefs::get();
    if !ob.is_active() {
        return;
    }
    let pw = 700.0 * sx;
    let ph = 220.0 * sy;
    let px = (vp_w - pw) * 0.5;
    let py = (vp_h - ph) * 0.5;
    let accent = [0.35, 0.80, 1.0];

    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
    pipe.glass_u.upload(gl, t, 0.96, accent, pw, ph, 24.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.04, 0.07, 0.12, 0.88]);
    batcher.flush_with_current_program(gl);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    fonts.begin();
    let title = gaia_core::i18n::tr(ob.lang, gaia_core::i18n::TextKey::OnboardingTitle);
    fonts.queue_text(title, px + 32.0 * sx, py + 24.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
    fonts.queue_text(ob.step_title(), px + 32.0 * sx, py + 62.0 * sy, 16.0 * sy, vp_w, vp_h, [0.55, 0.85, 1.0, 0.94]);

    let val_str = match ob.step {
        gaia_core::onboarding::OnboardingStep::Language => ob.lang.label(),
        gaia_core::onboarding::OnboardingStep::City => ob.selected_city().name,
        gaia_core::onboarding::OnboardingStep::Profile => ob.selected_profile().label(),
        gaia_core::onboarding::OnboardingStep::HdmiBrand => ob.hdmi_brand.label(),
        gaia_core::onboarding::OnboardingStep::Completed => "",
    };
    let mut vbuf = StackBuf::<64>::new();
    let _ = write!(vbuf, "<  {}  >", val_str);
    fonts.queue_text(vbuf.as_str(), px + 32.0 * sx, py + 108.0 * sy, 24.0 * sy, vp_w, vp_h, [0.98, 0.86, 0.45, 0.98]);

    let hint = if ob.lang == gaia_core::i18n::Lang::En {
        "[LEFT/RIGHT] Change    [OK] Next    [BACK] Skip"
    } else {
        "[GAUCHE/DROITE] Changer    [OK] Suivant    [RETOUR] Passer"
    };
    fonts.queue_text(hint, px + 32.0 * sx, py + ph - 36.0 * sy, 14.5 * sy, vp_w, vp_h, [0.76, 0.84, 0.94, 0.88]);
    fonts.flush(gl);
}

pub unsafe fn render_large_glass_folder_modal(
    gl: &glow::Context,
    pipe: &mut LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    atmo: &crate::day_cycle::DayAtmosphere,
    t: f32,
    vp_w: f32,
    vp_h: f32,
    modal_tf: ModalTransform,
) {
    use glow::HasContext;
    use crate::app_grid::GAME_HUB_ITEMS;
    use crate::folders::{ActiveFolderKind, GAIA_MODULES, VIDEO_APPS};

    let folder = shell.folders.active_folder;
    if folder == ActiveFolderKind::None {
        return;
    }

    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;

    // 1. Voile assombrissant d'arrière-plan (évite que l'agenda ne coupe sous les modales)
    batcher.begin();
    batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.008, 0.012, 0.020, 0.80 * modal_tf.backdrop_dim]);
    batcher.flush(gl);

    // Tuile dossier centrée compacte aux proportions équilibrées
    let panel_w = 1040.0 * sx * modal_tf.scale;
    let panel_h = 480.0 * sy * modal_tf.scale;
    let px0 = (vp_w - panel_w) * 0.5;
    let py0 = (vp_h - panel_h) * 0.5 + 16.0 * sy + modal_tf.offset_y_px * sy;

    // PowerVR TBDR : clippage glScissor sur la modale dossier (+28px pour l'ombre portée externe)
    let pad_sc = (28.0 * sy).ceil();
    let sc_x = ((px0 - pad_sc).floor() as i32).clamp(0, vp_w as i32);
    let sc_y = ((vp_h - (py0 + panel_h + pad_sc)).floor() as i32).clamp(0, vp_h as i32);
    let sc_w = ((panel_w + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_w as i32).saturating_sub(sc_x).max(1));
    let sc_h = ((panel_h + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_h as i32).saturating_sub(sc_y).max(1));
    gl.enable(glow::SCISSOR_TEST);
    gl.scissor(sc_x, sc_y, sc_w, sc_h);

    // 2. Séparateur d'en-tête subtil + Passe de verre dépoli Liquid Glass arrondi (34px)
    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    {
        let weather = crate::live_weather::read_live_weather_snapshot();
        let (weather_rain, _, _) = if weather.ready {
            crate::renderer::wmo_to_weather_fx(weather.current_wmo)
        } else {
            (0.0, 0.0, 0.15)
        };
        pipe.glass_u.upload_weather(gl, t, weather_rain, 0.0);
    }
    pipe.glass_u.upload_sun(gl, 0.42, [0.035, 0.055, 0.10], 0.56 * modal_tf.alpha, panel_w, panel_h, 34.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
    batcher.begin();
    batcher.push_px_quad(px0, py0, panel_w, panel_h, vp_w, vp_h, [0.035, 0.055, 0.10, 0.56 * modal_tf.alpha]);
    batcher.flush_with_current_program(gl);

    // Séparateur d'en-tête discret à l'intérieur du panneau
    batcher.begin();
    batcher.push_px_quad(px0 + 36.0 * sx, py0 + 72.0 * sy, panel_w - 72.0 * sx, 1.5 * sy, vp_w, vp_h, [0.55, 0.75, 1.0, 0.28 * modal_tf.alpha]);
    batcher.flush(gl);

    // Helper : Carte interne Liquid Glass SDF arrondie avec biseau & focus
    let draw_glass_card = |batcher: &mut ZeroAllocUiBatcher, x: f32, y: f32, w: f32, h: f32, rad: f32, is_sel: bool, accent: [f32; 3]| {
        let focus = if is_sel { 0.85 } else { 0.08 };
        let tint = if is_sel {
            [accent[0] * 0.24 + 0.06, accent[1] * 0.24 + 0.08, accent[2] * 0.24 + 0.12]
        } else {
            [0.055, 0.075, 0.12]
        };
        let alpha = (if is_sel { 0.66 } else { 0.44 }) * modal_tf.alpha;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_sun(gl, focus, tint, alpha, w, h, rad, vp_w, vp_h, atmo.sun_pos_uv);
        batcher.begin();
        batcher.push_px_quad(x, y, w, h, vp_w, vp_h, [tint[0], tint[1], tint[2], alpha]);
        batcher.flush_with_current_program(gl);
    };

    let sel = shell.folders.selected_idx;

    match folder {
        ActiveFolderKind::Video => {
            let cols = 3usize;
            let cw = 312.0 * sx;
            let ch = 166.0 * sy;
            let gx = 18.0 * sx;
            let gy = 16.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            let grid_y0 = py0 + 86.0 * sy;

            const VIDEO_TAGS: [&str; 6] = ["4K HDR", "4K 60FPS", "SYSTEME", "STREAM", "HI-RES", "SERVEUR"];

            // 1. Fonds des tuiles vidéo en Liquid Glass SDF arrondi
            for (i, app) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let avail = crate::folders::is_video_app_available(i);
                let card_accent = if avail { app.accent_rgb } else { [0.24, 0.26, 0.30] };
                draw_glass_card(batcher, x, y, cw, ch, 16.0 * sy, i == sel, card_accent);

                let bx = x + cw - 88.0 * sx;
                let by = y + 12.0 * sy;
                draw_glass_card(batcher, bx, by, 74.0 * sx, 21.0 * sy, 8.0 * sy, i == sel, card_accent);
            }

            // 2. Icônes des applications vidéo proportionnées (72×72 à gauche)
            pipe.hud_overlay.begin();
            let video_manga_icons = [
                crate::hud_data::UiIcon::Netflix,
                crate::hud_data::UiIcon::YouTube,
                crate::hud_data::UiIcon::LogoGaia,
                crate::hud_data::UiIcon::Stremio,
                crate::hud_data::UiIcon::Spotify,
                crate::hud_data::UiIcon::Jellyfin,
            ];
            for (i, _) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let icon = video_manga_icons[i.min(video_manga_icons.len() - 1)];
                pipe.hud_overlay.push_icon(icon, x + 16.0 * sx, y + 36.0 * sy, 72.0 * sx, 72.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 3. Textes vidéo alignés à droite de l'icône
            fonts.begin();
            fonts.queue_text("VIDÉOS  ·  STREAMING & CINEMA", px0 + 36.0 * sx, py0 + 26.0 * sy, 25.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            if let Some(wn) = read_watch_next_cached(t) {
                let wn_short: String = wn.chars().take(32).collect();
                let wn_txt = format!("À SUIVRE : {}", wn_short);
                fonts.queue_text(&wn_txt, px0 + 470.0 * sx, py0 + 30.0 * sy, 15.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.96]);
            } else {
                fonts.queue_text("6 APPS", px0 + 490.0 * sx, py0 + 30.0 * sy, 15.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);
            }
            fonts.queue_text("[OK] LANCER   [B] RETOUR", px0 + panel_w - 300.0 * sx, py0 + 30.0 * sy, 18.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for (i, app) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let avail = crate::folders::is_video_app_available(i);
                let is_dlna_fallback = i == 5 && !avail;
                let tag = if avail {
                    VIDEO_TAGS[i.min(5)]
                } else if is_dlna_fallback {
                    "DLNA"
                } else {
                    "ABSENT"
                };
                let tag_col = if avail {
                    [app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2], 0.98]
                } else if is_dlna_fallback {
                    [0.35, 0.82, 1.0, 0.98]
                } else {
                    [0.60, 0.64, 0.70, 0.72]
                };
                let title_a = if avail || is_dlna_fallback { 0.98 } else { 0.52 };

                let bx = x + cw - 88.0 * sx;
                let bw = 74.0 * sx;
                let by = y + 12.0 * sy;
                let bh = 21.0 * sy;
                let tw = fonts.measure_text(tag, 12.5 * sy);
                fonts.queue_text(tag, bx + (bw - tw) * 0.5, by + (bh - 12.5 * sy) * 0.5, 12.5 * sy, vp_w, vp_h, tag_col);

                fonts.queue_text(app.title, x + 102.0 * sx, y + 44.0 * sy, 20.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, title_a]);
                fonts.queue_text(app.subtitle, x + 102.0 * sx, y + 74.0 * sy, 13.5 * sy, vp_w, vp_h, [0.78, 0.84, 0.92, title_a * 0.85]);

                if is_dlna_fallback {
                    fonts.queue_text("Navigateur LAN · OK", x + 102.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [0.45, 0.88, 1.0, 0.95]);
                } else if !avail {
                    fonts.queue_text("NON INSTALLE", x + 102.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [0.58, 0.62, 0.68, 0.75]);
                } else if i == sel {
                    fonts.queue_text("Lancer · OK", x + 102.0 * sx, y + ch - 26.0 * sy, 13.5 * sy, vp_w, vp_h, [app.accent_rgb[0] * 0.45 + 0.55, app.accent_rgb[1] * 0.45 + 0.55, app.accent_rgb[2] * 0.45 + 0.55, 1.0]);
                } else {
                    let status = match i {
                        0 => "4K Dolby Vision",
                        1 => "YouTube 4K 60 FPS",
                        2 => "Cinéma & Addons 4K",
                        3 => "Client Média P2P",
                        4 => "Audio Hi-Res Flac",
                        _ => "Serveur Local 10G",
                    };
                    fonts.queue_text(status, x + 102.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [0.72, 0.80, 0.90, 0.92]);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::Games => {
            const PAGE_SIZE: usize = 12;
            let detected = crate::app_grid::detected_compatible_games();
            let total_games = detected.len();
            let total_pages = total_games.max(1).div_ceil(PAGE_SIZE);
            let sel_clamped = sel.min(total_games.saturating_sub(1));
            let page = (sel_clamped / PAGE_SIZE).min(total_pages.saturating_sub(1));
            let start = page * PAGE_SIZE;
            let cols = 4usize;
            let cw = 228.0 * sx;
            let ch = 124.0 * sy;
            let gx = 16.0 * sx;
            let gy = 14.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            let grid_y0 = py0 + 82.0 * sy;

            let get_game_accent = |g: &crate::app_grid::GameHubItem| -> [f32; 3] {
                if g.core == "cloud" || g.category.contains("CLOUD") {
                    [0.06, 0.78, 0.36] // Vert Xbox Game Pass
                } else if g.is_wad {
                    [0.92, 0.24, 0.16]
                } else if g.id.starts_with("gta") {
                    [0.96, 0.68, 0.14]
                } else if g.category.contains("RPG") {
                    [0.58, 0.36, 0.94]
                } else if g.category.contains("COURSE") {
                    [0.14, 0.72, 0.96]
                } else {
                    [0.24, 0.80, 0.52]
                }
            };

            // 1. Tuiles de jeux en Liquid Glass SDF arrondi
            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= total_games { break; }
                let game = &GAME_HUB_ITEMS[detected[idx]];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel_clamped { 7.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let accent = get_game_accent(game);
                draw_glass_card(batcher, x, y, cw, ch, 14.0 * sy, idx == sel_clamped, accent);

                let bx = x + cw - 78.0 * sx;
                let by = y + 16.0 * sy;
                draw_glass_card(batcher, bx, by, 64.0 * sx, 26.0 * sy, 8.0 * sy, idx == sel_clamped, accent);
            }

            // 2. Icônes des jeux
            pipe.hud_overlay.begin();
            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= total_games { break; }
                let game = &GAME_HUB_ITEMS[detected[idx]];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel_clamped { 7.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let icon = if game.is_wad {
                    crate::hud_data::UiIcon::Doom
                } else if game.id.starts_with("gta") || game.system == "PS1" {
                    crate::hud_data::UiIcon::GtaPs1
                } else if game.system == "Arcade" || game.category.contains("ARCADE") {
                    crate::hud_data::UiIcon::Arcade
                } else if game.system == "SNES" {
                    crate::hud_data::UiIcon::Snes
                } else {
                    crate::hud_data::UiIcon::Arcade
                };
                pipe.hud_overlay.push_icon(icon, x + 12.0 * sx, y + 28.0 * sy, 52.0 * sx, 52.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 3. Textes des jeux
            fonts.begin();
            let mut hdr_buf = [0u8; 96];
            let hdr_txt = fmt_stack_str(&mut hdr_buf, format_args!("JEUX DÉTECTÉS  ·  PAGE {}/{}  ({} COMPATIBLES)", page + 1, total_pages, total_games));
            fonts.queue_text(hdr_txt, px0 + 36.0 * sx, py0 + 26.0 * sy, 23.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            let mut leg_buf = [0u8; 64];
            let leg_txt = fmt_stack_str(&mut leg_buf, format_args!("[D-PAD] {} JEUX  [OK] JOUER  [B] FERMER", total_games));
            fonts.queue_text(leg_txt, px0 + panel_w - 390.0 * sx, py0 + 30.0 * sy, 15.5 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= total_games { break; }
                let game = &GAME_HUB_ITEMS[detected[idx]];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel_clamped { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let accent = get_game_accent(game);

                let tag = if game.core == "cloud" {
                    "CLOUD"
                } else if game.is_wad {
                    "WAD"
                } else if game.id.starts_with("gta") {
                    "GTA"
                } else if game.category.contains("RPG") {
                    "RPG"
                } else if game.category.contains("COURSE") {
                    "CAR"
                } else if game.category.contains("16B") {
                    "16B"
                } else {
                    "32B"
                };

                let hi_acc = [accent[0] * 0.45 + 0.55, accent[1] * 0.45 + 0.55, accent[2] * 0.45 + 0.55, 1.0];
                let tag_w = fonts.measure_text(tag, 12.0 * sy);
                fonts.queue_text(tag, x + cw - tag_w - 14.0 * sx, y + 19.0 * sy, 12.0 * sy, vp_w, vp_h, hi_acc);
                let cat_label = if game.core == "cloud" { "XBOX" } else { game.category };
                fonts.queue_text(cat_label, x + 68.0 * sx, y + 14.0 * sy, 11.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.76, 0.92]);
                fonts.queue_text(game.title, x + 68.0 * sx, y + 36.0 * sy, 12.2 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                let sys_label = if game.is_wad { "GAIA-GZDoom · 60 FPS" } else { game.system };
                fonts.queue_text(sys_label, x + 68.0 * sx, y + 60.0 * sy, 12.0 * sy, vp_w, vp_h, [0.78, 0.84, 0.94, 0.90]);

                if idx == sel_clamped {
                    fonts.queue_text("Jouer · OK", x + 70.0 * sx, y + ch - 22.0 * sy, 11.5 * sy, vp_w, vp_h, hi_acc);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::Gaia => {
            let cols = 4usize;
            let cw = 232.0 * sx;
            let ch = 174.0 * sy;
            let gx = 14.0 * sx;
            let gy = 18.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            let grid_y0 = py0 + 88.0 * sy;

            const GAIA_TAGS: [&str; 8] = ["SLEEP", "LED", "CRAIE", "QR", "3D", "24H", "ROMS", "MODS"];

            // 1. Fonds des modules GAIA en Liquid Glass SDF arrondi (grille 4×2 sans débordement)
            for (i, m) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                draw_glass_card(batcher, x, y, cw, ch, 16.0 * sy, i == sel, m.accent_rgb);

                let bx = x + cw - 76.0 * sx;
                let by = y + 12.0 * sy;
                draw_glass_card(batcher, bx, by, 64.0 * sx, 20.0 * sy, 8.0 * sy, i == sel, m.accent_rgb);
            }

            // 2. Icônes des modules GAIA proportionnées (52×52 à gauche)
            pipe.hud_overlay.begin();
            let gaia_manga_icons = [
                crate::hud_data::UiIcon::SmartHome,
                crate::hud_data::UiIcon::LogoGaia,
                crate::hud_data::UiIcon::Wifi6,
                crate::hud_data::UiIcon::GlassEarth,
                crate::hud_data::UiIcon::WxSnowSun,
                crate::hud_data::UiIcon::Settings,
                crate::hud_data::UiIcon::Arcade,
                crate::hud_data::UiIcon::Settings,
            ];
            for (i, _) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let icon = gaia_manga_icons[i.min(gaia_manga_icons.len() - 1)];
                pipe.hud_overlay.push_icon(icon, x + 12.0 * sx, y + 38.0 * sy, 52.0 * sx, 52.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 3. Textes des modules GAIA
            fonts.begin();
            fonts.queue_text("GAIA  ·  MODULES SYSTÈME", px0 + 36.0 * sx, py0 + 26.0 * sy, 25.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("8 MODULES", px0 + 470.0 * sx, py0 + 30.0 * sy, 15.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);
            fonts.queue_text("[OK] OUVRIR   [B] RETOUR", px0 + panel_w - 300.0 * sx, py0 + 30.0 * sy, 18.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for (i, m) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let tag = GAIA_TAGS[i.min(7)];

                let bx = x + cw - 76.0 * sx;
                let bw = 64.0 * sx;
                let by = y + 12.0 * sy;
                let bh = 20.0 * sy;
                let tw = fonts.measure_text(tag, 11.5 * sy);
                let tag_col = if i == sel {
                    [m.accent_rgb[0] * 0.65 + 0.35, m.accent_rgb[1] * 0.65 + 0.35, m.accent_rgb[2] * 0.65 + 0.35, 1.0]
                } else {
                    [m.accent_rgb[0], m.accent_rgb[1], m.accent_rgb[2], 0.98]
                };
                fonts.queue_text(tag, bx + (bw - tw) * 0.5, by + (bh - 11.5 * sy) * 0.5, 11.5 * sy, vp_w, vp_h, tag_col);

                fonts.queue_text(m.title, x + 72.0 * sx, y + 40.0 * sy, 14.5 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(m.subtitle, x + 72.0 * sx, y + 66.0 * sy, 11.5 * sy, vp_w, vp_h, [0.78, 0.84, 0.92, 0.85]);

                if i == sel {
                    let prompt = match i {
                        4 => "Globe 3D · OK",
                        6 => "ROMs · OK",
                        _ => "Ouvrir · OK",
                    };
                    fonts.queue_text(prompt, x + 16.0 * sx, y + ch - 26.0 * sy, 12.5 * sy, vp_w, vp_h, [m.accent_rgb[0] * 0.45 + 0.55, m.accent_rgb[1] * 0.45 + 0.55, m.accent_rgb[2] * 0.45 + 0.55, 1.0]);
                } else {
                    let status = match i {
                        0 => "15/30/60/90 min",
                        1 => "UDP 60 Hz · LED",
                        2 => "Carte NASA 2K",
                        3 => "Appairage QR",
                        4 => "24 Capitales",
                        5 => "8 Phases Diurnes",
                        6 => "Quota 11 Go",
                        _ => "90 Modules",
                    };
                    fonts.queue_text(status, x + 16.0 * sx, y + ch - 26.0 * sy, 12.0 * sy, vp_w, vp_h, [0.72, 0.80, 0.90, 0.92]);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::TvInputs => {
            crate::panel_details::render_tv_inputs_detail(
                gl, &mut pipe.hud_overlay, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel, t,
            );
        }

        ActiveFolderKind::CalendarDetail => {
            crate::panel_details::render_calendar_detail(
                gl, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::WeatherDetail => {
            crate::panel_details::render_weather_detail(
                gl, &mut pipe.hud_overlay, batcher, fonts, atmo, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::Apps => {
            crate::panel_details::render_apps_detail(
                gl, &mut pipe.hud_overlay, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel, t,
            );
        }

        ActiveFolderKind::Settings => {
            crate::panel_details::render_settings_detail(
                gl, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::DlnaBrowser => {
            crate::panel_details::render_dlna_browser_detail(
                gl, batcher, fonts, &draw_glass_card, px0, py0, panel_w, sx, sy, vp_w, vp_h, sel,
            );
        }

        ActiveFolderKind::None => {}
    }
    gl.disable(glow::SCISSOR_TEST);
}

pub(crate) unsafe fn render_qr_remote_modal(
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
    // Modale Liquid Glass — QR Code Télécommande Mobile (:8080)
    if shell.qr_modal_open {
        let mw = 460.0 * sx;
        let mh = 520.0 * sy;
        let mx = (vp_w - mw) * 0.5;
        let my = (vp_h - mh) * 0.5;

        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.008, 0.012, 0.022, 0.62]);
        batcher.flush(gl);

        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_sun(gl, 0.0, [0.10, 0.16, 0.28], 0.86, mw, mh, 28.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
        batcher.begin();
        batcher.push_px_quad(mx, my, mw, mh, vp_w, vp_h, [0.05, 0.09, 0.16, 0.86]);
        batcher.flush_with_current_program(gl);

        // Fond blanc pur (quiet-zone) + modules noirs 29x29 (QR v3-L avec jeton ?pair= usage unique, Lot 13.17)
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        let q_box = 300.0 * sy;
        let qx0 = mx + (mw - q_box) * 0.5;
        let qy0 = my + 92.0 * sy;
        let mod_sz = 8.6 * sy;
        let qr_origin_x = qx0 + (q_box - 29.0 * mod_sz) * 0.5;
        let qr_origin_y = qy0 + (q_box - 29.0 * mod_sz) * 0.5;
        batcher.begin();
        batcher.push_px_quad(qx0, qy0, q_box, q_box, vp_w, vp_h, [0.99, 0.99, 1.0, 1.0]);
        batcher.flush(gl);
        for (r, &row_bits) in shell.qr_matrix.iter().enumerate().take(29) {
            batcher.begin();
            for c in 0..29usize {
                if ((row_bits >> c) & 1) != 0 {
                    batcher.push_px_quad(
                        qr_origin_x + (c as f32) * mod_sz,
                        qr_origin_y + (r as f32) * mod_sz,
                        mod_sz + 0.35,
                        mod_sz + 0.35,
                        vp_w,
                        vp_h,
                        [0.03, 0.04, 0.07, 1.0],
                    );
                }
            }
            batcher.flush(gl);
        }

        fonts.begin();
        let t_hdr = "Télécommande Mobile";
        let tw = fonts.measure_text(t_hdr, 24.0 * sy);
        fonts.queue_text(t_hdr, mx + (mw - tw) * 0.5, my + 26.0 * sy, 24.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        let sub = "Scannez avec votre téléphone (même Wi-Fi)";
        let sw = fonts.measure_text(sub, 14.0 * sy);
        fonts.queue_text(sub, mx + (mw - sw) * 0.5, my + 58.0 * sy, 14.0 * sy, vp_w, vp_h, [0.78, 0.88, 1.0, 0.90]);
        let uw = fonts.measure_text(&shell.qr_url, 18.0 * sy);
        fonts.queue_text(&shell.qr_url, mx + (mw - uw) * 0.5, qy0 + q_box + 22.0 * sy, 18.0 * sy, vp_w, vp_h, [0.45, 0.92, 1.0, 1.0]);
        let hint = "Second écran & QR Mobile · [Q / Échap] Fermer";
        let hw = fonts.measure_text(hint, 13.0 * sy);
        fonts.queue_text(hint, mx + (mw - hw) * 0.5, qy0 + q_box + 56.0 * sy, 13.0 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.82]);
        fonts.flush(gl);
    }
}

pub(crate) unsafe fn render_modules90_catalog_modal(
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
    // Catalogue Liquid Glass — 90 Modules (6 Familles × 15 Modules) [M]
    if shell.modules90.open {
        use crate::modules_90::{family_modules, ModuleFamily};
        let fam_idx = shell.modules90.selected_family % 6;
        let fam = ModuleFamily::ALL[fam_idx];
        let accent = fam.accent_rgb();
        let mods = family_modules(fam_idx);
        let sel = shell.modules90.selected_idx.min(14);

        let pw = 1320.0 * sx;
        let ph = 700.0 * sy;
        let px0 = (vp_w - pw) * 0.5;
        let py0 = (vp_h - ph) * 0.5 + 14.0 * sy;

        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        batcher.begin();
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.008, 0.012, 0.022, 0.66]);
        batcher.flush(gl);

        // PowerVR TBDR : clippage glScissor sur la zone modale (+28px pour l'ombre portée externe)
        let pad_sc = (28.0 * sy).ceil();
        let sc_x = ((px0 - pad_sc).floor() as i32).clamp(0, vp_w as i32);
        let sc_y = ((vp_h - (py0 + ph + pad_sc)).floor() as i32).clamp(0, vp_h as i32);
        let sc_w = ((pw + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_w as i32).saturating_sub(sc_x).max(1));
        let sc_h = ((ph + pad_sc * 2.0).ceil() as i32).clamp(1, (vp_h as i32).saturating_sub(sc_y).max(1));
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(sc_x, sc_y, sc_w, sc_h);

        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_sun(gl, 0.0, accent, 0.86, pw, ph, 26.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
        batcher.begin();
        batcher.push_px_quad(px0, py0, pw, ph, vp_w, vp_h, [0.04, 0.06, 0.12, 0.86]);
        batcher.flush_with_current_program(gl);

        // 6 Onglets Familles
        let tab_w = 198.0 * sx;
        let tab_h = 36.0 * sy;
        let tab_gx = 12.0 * sx;
        let tabs_x0 = px0 + 36.0 * sx;
        let tabs_y = py0 + 62.0 * sy;
        for f in 0..6 {
            let tx = tabs_x0 + (f as f32) * (tab_w + tab_gx);
            let f_acc = ModuleFamily::ALL[f].accent_rgb();
            let is_f = f == fam_idx;
            pipe.glass_u.upload_sun(gl, if is_f { 0.85 } else { 0.15 }, f_acc, if is_f { 0.78 } else { 0.38 }, tab_w, tab_h, 12.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            let tab_bg = if is_f {
                [f_acc[0] * 0.85, f_acc[1] * 0.85, f_acc[2] * 0.85, 0.88]
            } else {
                [0.06, 0.08, 0.14, 0.86]
            };
            batcher.push_px_quad(tx, tabs_y, tab_w, tab_h, vp_w, vp_h, tab_bg);
            batcher.flush_with_current_program(gl);
        }

        // Grille 3×5 = 15 Modules
        let (cw, ch, gx, gy) = (404.0 * sx, 98.0 * sy, 18.0 * sx, 14.0 * sy);
        let gx0 = px0 + (pw - (cw * 3.0 + gx * 2.0)) * 0.5;
        let gy0 = py0 + 116.0 * sy;
        for (i, m) in mods.iter().enumerate() {
            let c = (i % 3) as f32;
            let r = (i / 3) as f32;
            let x = gx0 + c * (cw + gx);
            let y = gy0 + r * (ch + gy);
            let is_sel = i == sel;
            let is_on = shell.modules90.is_active(m.id);
            let card_acc = if is_on { [0.22, 0.92, 0.64] } else { accent };
            pipe.glass_u.upload_sun(gl, if is_sel { 0.90 } else { 0.20 }, card_acc, if is_sel { 0.74 } else { 0.42 }, cw, ch, 14.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [0.06, 0.09, 0.16, if is_sel { 0.74 } else { 0.48 }]);
            batcher.flush_with_current_program(gl);
        }

        fonts.begin();
        fonts.queue_text("GAIA-TV OS  ·  90 MODULES (6 FAMILLES x 15)", px0 + 36.0 * sx, py0 + 20.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
        fonts.queue_text("[PageUp/Down] Famille   [OK/Clic] Activer   [M/Éch] Fermer", px0 + pw - 520.0 * sx, py0 + 24.0 * sy, 14.5 * sy, vp_w, vp_h, [0.85, 0.92, 1.0, 0.90]);
        for f in 0..6 {
            let tx = tabs_x0 + (f as f32) * (tab_w + tab_gx);
            let lbl = ModuleFamily::ALL[f].label();
            let f_acc = ModuleFamily::ALL[f].accent_rgb();
            let col = if f == fam_idx {
                [0.04, 0.06, 0.10, 0.98]
            } else {
                [f_acc[0] * 0.45 + 0.55, f_acc[1] * 0.45 + 0.55, f_acc[2] * 0.45 + 0.55, 0.96]
            };
            fonts.queue_text(lbl, tx + 14.0 * sx, tabs_y + 9.0 * sy, 13.5 * sy, vp_w, vp_h, col);
        }
        for (i, m) in mods.iter().enumerate() {
            let c = (i % 3) as f32;
            let r = (i / 3) as f32;
            let x = gx0 + c * (cw + gx);
            let y = gy0 + r * (ch + gy);
            let is_on = shell.modules90.is_active(m.id);
            let mut title_buf = StackBuf::<48>::new();
            {
                use core::fmt::Write;
                let _ = write!(title_buf, "#{:02} {}", m.id, m.name);
            }
            fonts.queue_text(title_buf.as_str(), x + 16.0 * sx, y + 14.0 * sy, 16.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text(m.desc, x + 16.0 * sx, y + 48.0 * sy, 13.0 * sy, vp_w, vp_h, [0.80, 0.86, 0.95, 0.88]);
            let badge = if is_on { "ACTIF" } else { m.tag };
            let b_col = if is_on { [0.35, 0.98, 0.72, 1.0] } else { [accent[0] * 0.6 + 0.4, accent[1] * 0.6 + 0.4, accent[2] * 0.6 + 0.4, 0.95] };
            let bw = fonts.measure_text(badge, 12.0 * sy);
            fonts.queue_text(badge, x + cw - bw - 16.0 * sx, y + 16.0 * sy, 12.0 * sy, vp_w, vp_h, b_col);
        }
        fonts.flush(gl);
        gl.disable(glow::SCISSOR_TEST);
    }
}

pub(crate) unsafe fn render_quick_context_menu_modal(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    t: f32,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
) {
    // Menu Contextuel Rapide (touche Menu / :8080 /nav/ctx)
    if shell.context_menu_open {
        let mw = 420.0 * sx;
        let mh = 220.0 * sy;
        let mx = (vp_w - mw) * 0.5;
        let my = (vp_h - mh) * 0.5;
        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(pipe.glass_prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
        pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
        pipe.glass_u.upload(gl, t, 1.0, pipe.stage_color, mw, mh, 20.0 * sy, vp_w, vp_h);
        batcher.begin();
        batcher.push_px_quad(mx, my, mw, mh, vp_w, vp_h, [0.04, 0.06, 0.12, 0.90]);
        batcher.flush_with_current_program(gl);

        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        fonts.queue_text("Actions rapides", mx + 24.0 * sx, my + 18.0 * sy, 22.0 * sy, vp_w, vp_h, [0.95, 0.85, 0.45, 0.98]);
        let opts = ["Ouvrir la tuile", "Masquer cette tuile", "Réinitialiser la grille"];
        for (i, opt) in opts.iter().enumerate() {
            let oy = my + (68.0 + i as f32 * 46.0) * sy;
            let col = if shell.context_menu_idx == i { [0.35, 0.92, 1.0, 1.0] } else { [0.85, 0.90, 0.96, 0.82] };
            let prefix = if shell.context_menu_idx == i { "> " } else { "   " };
            fonts.queue_text(&format!("{}{}", prefix, opt), mx + 26.0 * sx, oy, 19.0 * sy, vp_w, vp_h, col);
        }
        fonts.flush(gl);
    }
}

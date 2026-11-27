//! GAIA-TV OS — Rendu de la Vue Intérieure du Dossier (folder_view_renderer.rs)
//! Onglets de catégories, liste dynamique sur grand écran, fiche de détail et navigation D-Pad.
//! 0 allocation dynamique par frame, 0 discard GLSL.

use glow::HasContext;
use crate::folder_navigation::{FolderNavigationState, ALL_CATEGORIES};

#[derive(Clone, Copy, Debug)]
pub struct FolderEntryView<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub meta_tag: &'a str,
    pub accent_rgb: [f32; 3],
}

pub trait QuadBatcher2D {
    fn begin_batch(&mut self);
    fn push_quad(&mut self, x: f32, y: f32, w: f32, h: f32, vp_w: f32, vp_h: f32, color: [f32; 4]);
    unsafe fn flush_batch(&mut self, gl: &glow::Context);
}

impl QuadBatcher2D for crate::renderer::ZeroAllocUiBatcher {
    #[inline(always)]
    fn begin_batch(&mut self) {
        self.begin();
    }

    #[inline(always)]
    fn push_quad(&mut self, x: f32, y: f32, w: f32, h: f32, vp_w: f32, vp_h: f32, color: [f32; 4]) {
        self.push_px_quad(x, y, w, h, vp_w, vp_h, color);
    }

    #[inline(always)]
    unsafe fn flush_batch(&mut self, gl: &glow::Context) {
        self.flush(gl);
    }
}

/// Rendu de la vue intérieure du dossier (liste + fiche de détail + onglets)
/// Zéro allocation dynamique, 0 discard GLSL.
pub unsafe fn render_folder_interior<B, FText>(
    gl: &glow::Context,
    batcher: &mut B,
    nav: &FolderNavigationState,
    entries: &[FolderEntryView<'_>],
    vp_w: f32,
    vp_h: f32,
    mut draw_text: FText,
) where
    B: QuadBatcher2D,
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    if !nav.should_render() {
        return;
    }

    let Some(folder) = nav.active_folder else {
        return;
    };

    let ease = nav.transition.eased();
    let scale = 0.94 + 0.06 * ease;
    let slide_y = (1.0 - ease) * 24.0;
    let alpha = ease;

    let base_w = vp_w * 0.72;
    let base_h = vp_h * 0.72;
    let modal_w = base_w * scale;
    let modal_h = base_h * scale;
    let modal_x = (vp_w - modal_w) * 0.5;
    let modal_y = (vp_h - modal_h) * 0.5 + slide_y;

    let accent = folder.badge_color();

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    batcher.begin_batch();

    // Voile sombre d'arrière-plan
    batcher.push_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.02, 0.03, 0.05, 0.55 * alpha]);

    // Bordure extérieure & fond du panneau principal
    batcher.push_quad(
        modal_x - 2.0,
        modal_y - 2.0,
        modal_w + 4.0,
        modal_h + 4.0,
        vp_w,
        vp_h,
        [accent[0], accent[1], accent[2], 0.85 * alpha],
    );
    batcher.push_quad(
        modal_x,
        modal_y,
        modal_w,
        modal_h,
        vp_w,
        vp_h,
        [0.06, 0.08, 0.12, 0.96 * alpha],
    );

    // Barre d'en-tête & onglets de catégories
    let header_h = 54.0 * scale;
    batcher.push_quad(
        modal_x,
        modal_y,
        modal_w,
        header_h,
        vp_w,
        vp_h,
        [0.11, 0.14, 0.21, 0.98 * alpha],
    );

    let tab_bar_y = modal_y + header_h + 8.0 * scale;
    let tab_h = 30.0 * scale;
    let tab_gap = 8.0 * scale;
    let tab_w = ((modal_w - 40.0 * scale) - tab_gap * ((ALL_CATEGORIES.len() - 1) as f32))
        / (ALL_CATEGORIES.len() as f32);

    for (idx, &cat) in ALL_CATEGORIES.iter().enumerate() {
        let tx = modal_x + 20.0 * scale + (idx as f32) * (tab_w + tab_gap);
        let is_current = cat == folder;
        let tab_col = if is_current {
            [accent[0], accent[1], accent[2], 0.90 * alpha]
        } else {
            [0.12, 0.15, 0.22, 0.80 * alpha]
        };
        batcher.push_quad(tx, tab_bar_y, tab_w, tab_h, vp_w, vp_h, tab_col);
    }

    // Colonne gauche (liste des éléments) et colonne droite (fiche de détail)
    let body_y = tab_bar_y + tab_h + 14.0 * scale;
    let footer_h = 36.0 * scale;
    let body_h = (modal_y + modal_h - footer_h - 12.0 * scale - body_y).max(80.0);

    let list_w = modal_w * 0.56;
    let detail_x = modal_x + list_w + 14.0 * scale;
    let detail_w = modal_w - list_w - 34.0 * scale;

    // Cadre de la fiche de détail à droite
    batcher.push_quad(
        detail_x,
        body_y,
        detail_w,
        body_h,
        vp_w,
        vp_h,
        [0.09, 0.12, 0.18, 0.92 * alpha],
    );
    batcher.push_quad(
        detail_x,
        body_y,
        detail_w,
        4.0 * scale,
        vp_w,
        vp_h,
        [accent[0], accent[1], accent[2], 0.95 * alpha],
    );

    // Lignes de la liste (fenêtre glissante de 6 lignes max)
    let visible_rows = 6usize;
    let page_start = if entries.is_empty() {
        0
    } else {
        (nav.selected_idx / visible_rows) * visible_rows
    };
    let page_end = (page_start + visible_rows).min(entries.len());
    let row_gap = 8.0 * scale;
    let row_h = ((body_h - row_gap * ((visible_rows - 1) as f32)) / (visible_rows as f32)).max(36.0);

    for rel_i in 0..(page_end - page_start) {
        let abs_i = page_start + rel_i;
        let entry = &entries[abs_i];
        let ry = body_y + (rel_i as f32) * (row_h + row_gap);
        let is_sel = abs_i == nav.selected_idx;

        if is_sel {
            batcher.push_quad(
                modal_x + 18.0 * scale,
                ry - 2.0 * scale,
                list_w - 18.0 * scale + 4.0 * scale,
                row_h + 4.0 * scale,
                vp_w,
                vp_h,
                [entry.accent_rgb[0], entry.accent_rgb[1], entry.accent_rgb[2], 0.95 * alpha],
            );
        }

        let row_bg = if is_sel {
            [0.18, 0.23, 0.34, 0.96 * alpha]
        } else {
            [0.09, 0.11, 0.17, 0.86 * alpha]
        };

        batcher.push_quad(modal_x + 20.0 * scale, ry, list_w - 20.0 * scale, row_h, vp_w, vp_h, row_bg);
        batcher.push_quad(
            modal_x + 20.0 * scale,
            ry,
            6.0 * scale,
            row_h,
            vp_w,
            vp_h,
            [entry.accent_rgb[0], entry.accent_rgb[1], entry.accent_rgb[2], alpha],
        );
    }

    batcher.flush_batch(gl);

    // Rendu typographique (titre, onglets, liste et fiche de détail)
    let text_scale = (1.05 * scale).max(0.6);
    draw_text(
        folder.title(),
        modal_x + 22.0 * scale,
        modal_y + 14.0 * scale,
        text_scale,
        [0.98, 0.99, 1.0, alpha],
    );

    let short_tabs = ["JEUX", "VOD", "AUDIO", "HDMI", "APPS", "USB", "SYST.", "GAIA"];
    for (idx, &label) in short_tabs.iter().enumerate() {
        let tx = modal_x + 24.0 * scale + (idx as f32) * (tab_w + tab_gap);
        let col = if idx == nav.category_idx {
            [1.0, 1.0, 1.0, alpha]
        } else {
            [0.72, 0.77, 0.86, 0.85 * alpha]
        };
        draw_text(label, tx + 6.0 * scale, tab_bar_y + 7.0 * scale, (0.72 * scale).max(0.55), col);
    }

    for rel_i in 0..(page_end - page_start) {
        let abs_i = page_start + rel_i;
        let entry = &entries[abs_i];
        let ry = body_y + (rel_i as f32) * (row_h + row_gap);
        let is_sel = abs_i == nav.selected_idx;

        let title_col = if is_sel {
            [1.0, 0.98, 0.92, alpha]
        } else {
            [0.86, 0.89, 0.94, 0.92 * alpha]
        };

        draw_text(
            entry.title,
            modal_x + 36.0 * scale,
            ry + 8.0 * scale,
            (0.95 * scale).max(0.65),
            title_col,
        );
        draw_text(
            entry.subtitle,
            modal_x + 36.0 * scale,
            ry + 28.0 * scale,
            (0.76 * scale).max(0.55),
            [0.68, 0.74, 0.84, 0.88 * alpha],
        );
        draw_text(
            entry.meta_tag,
            modal_x + list_w - 110.0 * scale,
            ry + 14.0 * scale,
            (0.74 * scale).max(0.55),
            [entry.accent_rgb[0], entry.accent_rgb[1], entry.accent_rgb[2], 0.95 * alpha],
        );
    }

    // Fiche de détail de l'élément sélectionné
    if !entries.is_empty() {
        let sel_entry = &entries[nav.selected_idx.min(entries.len() - 1)];
        draw_text(
            "FICHE DÉTAILLÉE",
            detail_x + 16.0 * scale,
            body_y + 18.0 * scale,
            (0.76 * scale).max(0.55),
            [accent[0], accent[1], accent[2], alpha],
        );
        draw_text(
            sel_entry.title,
            detail_x + 16.0 * scale,
            body_y + 46.0 * scale,
            (1.05 * scale).max(0.7),
            [1.0, 1.0, 1.0, alpha],
        );
        draw_text(
            sel_entry.subtitle,
            detail_x + 16.0 * scale,
            body_y + 82.0 * scale,
            (0.84 * scale).max(0.6),
            [0.82, 0.86, 0.92, 0.92 * alpha],
        );
        draw_text(
            sel_entry.meta_tag,
            detail_x + 16.0 * scale,
            body_y + 116.0 * scale,
            (0.80 * scale).max(0.58),
            [0.70, 0.90, 0.78, 0.92 * alpha],
        );
    }

    draw_text(
        "OK : VALIDER    |    GAUCHE/DROITE : CATÉGORIE    |    HAUT/BAS : CHOIX    |    B / RETOUR : FERMER",
        modal_x + 22.0 * scale,
        modal_y + modal_h - 26.0 * scale,
        (0.74 * scale).max(0.55),
        [0.72, 0.77, 0.86, 0.88 * alpha],
    );
}

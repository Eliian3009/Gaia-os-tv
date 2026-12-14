//! GAIA-TV OS — Accessibilité Universelle 10-foot WCAG AAA & TTS D-Pad (Lot 20.1)

/// Ratio de contraste minimum WCAG 2.1 AAA pour le texte normal.
pub const WCAG_AAA_MIN_RATIO: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccessibilityPrefs {
    pub tts_focus_enabled: bool,
    pub high_contrast_aaa: bool,
    pub font_scale: f32,
    pub opaque_subtitles: bool,
}

impl Default for AccessibilityPrefs {
    fn default() -> Self {
        Self {
            tts_focus_enabled: false,
            high_contrast_aaa: false,
            font_scale: 1.18,
            opaque_subtitles: false,
        }
    }
}

impl AccessibilityPrefs {
    pub fn clamped_font_scale(&self) -> f32 {
        self.font_scale.clamp(0.85, 1.50)
    }
}

fn srgb_channel_to_linear(c: f32) -> f32 {
    let v = c.clamp(0.0, 1.0);
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminance relative WCAG 2.1 d'une couleur sRGB `[r, g, b]` dans `[0.0..=1.0]`.
pub fn relative_luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * srgb_channel_to_linear(rgb[0])
        + 0.7152 * srgb_channel_to_linear(rgb[1])
        + 0.0722 * srgb_channel_to_linear(rgb[2])
}

/// Calcule le ratio de contraste WCAG 2.1 entre deux couleurs sRGB (`1.0 ..= 21.0`).
pub fn wcag_contrast_ratio(fg: [f32; 3], bg: [f32; 3]) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Paire `(texte, fond)` garantie WCAG AAA (`>= 7:1`) pour le mode haut contraste 10-foot.
pub const HIGH_CONTRAST_AAA_FG: [f32; 3] = [0.99, 0.99, 0.99];
pub const HIGH_CONTRAST_AAA_BG: [f32; 3] = [0.04, 0.05, 0.07];

/// Formate l'annonce vocale TTS concise lors d'un déplacement au D-Pad.
pub fn format_focus_tts(screen_label: &str, item_label: &str, index_1based: usize, total: usize) -> String {
    if total > 0 {
        format!("{}, {}, {} sur {}", screen_label, item_label, index_1based, total)
    } else {
        format!("{}, {}", screen_label, item_label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_palette_exceeds_wcag_aaa_7_to_1() {
        let ratio = wcag_contrast_ratio(HIGH_CONTRAST_AAA_FG, HIGH_CONTRAST_AAA_BG);
        assert!(ratio >= WCAG_AAA_MIN_RATIO, "expected >= 7.0, got {ratio}");
        assert!(wcag_contrast_ratio([1.0, 1.0, 1.0], [0.0, 0.0, 0.0]) > 20.9);
        assert!((wcag_contrast_ratio([0.5, 0.5, 0.5], [0.5, 0.5, 0.5]) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn focus_tts_and_font_scale_bounds() {
        let p = AccessibilityPrefs {
            font_scale: 2.2,
            ..Default::default()
        };
        assert!((p.clamped_font_scale() - 1.50).abs() < 1e-5);
        assert_eq!(format_focus_tts("Accueil", "Jeux", 2, 8), "Accueil, Jeux, 2 sur 8");
    }
}

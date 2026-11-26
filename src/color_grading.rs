//! Color Grading, Accessibility (Color-Blindness), Post-Processing GLSL Helpers & DRS.
//! Zero-allocation, PowerVR BXE-4-32 TBDR friendly (0 `discard` in all GLSL snippets).

use std::sync::atomic::{AtomicU32, Ordering};

/// Color-blindness correction modes stored atomically for lock-free UI/render access.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorBlindMode {
    Normal = 0,
    Deuteranopia = 1,
    Protanopia = 2,
    Tritanopia = 3,
}

impl ColorBlindMode {
    #[inline]
    pub const fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Deuteranopia,
            2 => Self::Protanopia,
            3 => Self::Tritanopia,
            _ => Self::Normal,
        }
    }
}

/// Global atomic color-blindness mode (0=Normal, 1=Deuteranopia, 2=Protanopia, 3=Tritanopia).
pub static COLOR_BLIND_MODE: AtomicU32 = AtomicU32::new(ColorBlindMode::Normal as u32);

#[inline]
pub fn set_color_blind_mode(mode: ColorBlindMode) {
    COLOR_BLIND_MODE.store(mode as u32, Ordering::Relaxed);
}

#[inline]
pub fn get_color_blind_mode() -> ColorBlindMode {
    ColorBlindMode::from_u32(COLOR_BLIND_MODE.load(Ordering::Relaxed))
}

/// Row-major 3x3 color-blindness correction matrices (rows sum to 1.0 to preserve white point).
const MAT_NORMAL: [[f32; 3]; 3] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
];

const MAT_DEUTERANOPIA: [[f32; 3]; 3] = [
    [0.625, 0.375, 0.000],
    [0.700, 0.300, 0.000],
    [0.000, 0.300, 0.700],
];

const MAT_PROTANOPIA: [[f32; 3]; 3] = [
    [0.567, 0.433, 0.000],
    [0.558, 0.442, 0.000],
    [0.000, 0.242, 0.758],
];

const MAT_TRITANOPIA: [[f32; 3]; 3] = [
    [0.950, 0.050, 0.000],
    [0.000, 0.433, 0.567],
    [0.000, 0.475, 0.525],
];

#[inline]
pub const fn color_blind_matrix(mode: ColorBlindMode) -> [[f32; 3]; 3] {
    match mode {
        ColorBlindMode::Normal => MAT_NORMAL,
        ColorBlindMode::Deuteranopia => MAT_DEUTERANOPIA,
        ColorBlindMode::Protanopia => MAT_PROTANOPIA,
        ColorBlindMode::Tritanopia => MAT_TRITANOPIA,
    }
}

/// Applies the 3x3 color-blindness matrix to a linear/sRGB `[r, g, b]` triplet, clamped to `0.0..=1.0`.
#[inline]
pub fn apply_color_blind_rgb(rgb: [f32; 3], mode: ColorBlindMode) -> [f32; 3] {
    if matches!(mode, ColorBlindMode::Normal) {
        return [
            rgb[0].clamp(0.0, 1.0),
            rgb[1].clamp(0.0, 1.0),
            rgb[2].clamp(0.0, 1.0),
        ];
    }
    let m = color_blind_matrix(mode);
    let r = (m[0][0] * rgb[0] + m[0][1] * rgb[1] + m[0][2] * rgb[2]).clamp(0.0, 1.0);
    let g = (m[1][0] * rgb[0] + m[1][1] * rgb[1] + m[1][2] * rgb[2]).clamp(0.0, 1.0);
    let b = (m[2][0] * rgb[0] + m[2][1] * rgb[1] + m[2][2] * rgb[2]).clamp(0.0, 1.0);
    [r, g, b]
}

/// GLSL ES 3.0 fast Interleaved Gradient Noise (Jimenez 2014) for 8-bit/HDR anti-banding (0 discard).
pub const BLUE_NOISE_DITHER_GLSL: &str = r#"
float ign_dither(vec2 frag_coord) {
    vec3 magic = vec3(0.06711056, 0.00583715, 52.9829189);
    return fract(magic.z * fract(dot(frag_coord, magic.xy)));
}

vec3 apply_ign_dither(vec3 col, vec2 frag_coord) {
    float n = (ign_dither(frag_coord) - 0.5) / 255.0;
    return clamp(col + vec3(n), 0.0, 1.0);
}
"#;

/// GLSL ES 3.0 AMD FidelityFX CAS (5-tap Contrast Adaptive Sharpening, 0 discard).
pub const CAS_SHARPEN_GLSL: &str = r#"
vec3 ffx_cas_5tap(sampler2D tex, vec2 uv, vec2 texel_size, float sharpness) {
    vec3 e = texture(tex, uv).rgb;
    vec3 b = texture(tex, uv + vec2(0.0, -texel_size.y)).rgb;
    vec3 d = texture(tex, uv + vec2(-texel_size.x, 0.0)).rgb;
    vec3 f = texture(tex, uv + vec2(texel_size.x, 0.0)).rgb;
    vec3 h = texture(tex, uv + vec2(0.0, texel_size.y)).rgb;

    vec3 mn = min(min(min(b, d), min(f, h)), e);
    vec3 mx = max(max(max(b, d), max(f, h)), e);

    vec3 amp = clamp(min(mn, 2.0 - mx) / max(mx, vec3(1e-4)), 0.0, 1.0);
    amp = sqrt(amp);
    float peak = -1.0 / mix(8.0, 5.0, clamp(sharpness, 0.0, 1.0));
    vec3 w = amp * peak;
    vec3 rcp_w = 1.0 / (1.0 + 4.0 * w);
    return clamp((e + (b + d + f + h) * w) * rcp_w, 0.0, 1.0);
}
"#;

/// GLSL ES 3.0 CRT Aperture Grille phosphor RGB mask (0 discard, PowerVR TBDR safe).
pub const CRT_APERTURE_GLSL: &str = r#"
vec3 crt_aperture_grille(vec2 frag_coord, float intensity) {
    float sub = mod(floor(frag_coord.x), 3.0);
    vec3 phosphor = vec3(
        1.0 - step(0.5, abs(sub - 0.0)) * 0.32,
        1.0 - step(0.5, abs(sub - 1.0)) * 0.32,
        1.0 - step(0.5, abs(sub - 2.0)) * 0.32
    );
    float scan = mix(0.82, 1.0, step(0.5, mod(floor(frag_coord.y), 2.0)));
    return mix(vec3(1.0), phosphor * scan, clamp(intensity, 0.0, 1.0));
}
"#;

/// Dynamic Resolution Scaling (DRS) controller targeting 60 FPS (16.67 ms budget).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrsScaler {
    pub scale: f32,
}

impl DrsScaler {
    pub const MIN_SCALE: f32 = 0.75;
    pub const MAX_SCALE: f32 = 1.0;
    pub const HIGH_FRAME_MS: f32 = 17.0;
    pub const LOW_FRAME_MS: f32 = 14.5;
    pub const STEP_DOWN: f32 = 0.025;
    pub const STEP_UP: f32 = 0.01;

    #[inline]
    pub const fn new() -> Self {
        Self { scale: Self::MAX_SCALE }
    }

    /// Updates resolution scale based on the latest frame time in milliseconds.
    /// Lowers toward `0.75` if `frame_ms > 17.0`, recovers toward `1.0` if `frame_ms < 14.5`.
    #[inline]
    pub fn update(&mut self, frame_ms: f32) -> f32 {
        if frame_ms > Self::HIGH_FRAME_MS {
            self.scale = (self.scale - Self::STEP_DOWN).clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        } else if frame_ms < Self::LOW_FRAME_MS {
            self.scale = (self.scale + Self::STEP_UP).clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        }
        self.scale
    }
}

impl Default for DrsScaler {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_blind_mode_atomic_roundtrip() {
        let modes = [
            ColorBlindMode::Normal,
            ColorBlindMode::Deuteranopia,
            ColorBlindMode::Protanopia,
            ColorBlindMode::Tritanopia,
        ];
        for &m in &modes {
            set_color_blind_mode(m);
            assert_eq!(get_color_blind_mode(), m);
        }
        assert_eq!(ColorBlindMode::from_u32(99), ColorBlindMode::Normal);
        set_color_blind_mode(ColorBlindMode::Normal);
    }

    #[test]
    fn apply_color_blind_rgb_identity_and_clamping() {
        let sample = [0.25, 0.60, 0.85];
        assert_eq!(apply_color_blind_rgb(sample, ColorBlindMode::Normal), sample);

        let unclamped = [-0.2, 1.5, 0.5];
        assert_eq!(
            apply_color_blind_rgb(unclamped, ColorBlindMode::Normal),
            [0.0, 1.0, 0.5]
        );
    }

    #[test]
    fn apply_color_blind_rgb_white_black_preserved() {
        for mode in [
            ColorBlindMode::Normal,
            ColorBlindMode::Deuteranopia,
            ColorBlindMode::Protanopia,
            ColorBlindMode::Tritanopia,
        ] {
            let black = apply_color_blind_rgb([0.0, 0.0, 0.0], mode);
            let white = apply_color_blind_rgb([1.0, 1.0, 1.0], mode);
            for c in black {
                assert!(c.abs() < 1e-6);
            }
            for c in white {
                assert!((c - 1.0).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn apply_color_blind_rgb_transforms_differ() {
        let red = [1.0, 0.0, 0.0];
        let d = apply_color_blind_rgb(red, ColorBlindMode::Deuteranopia);
        let p = apply_color_blind_rgb(red, ColorBlindMode::Protanopia);
        let t = apply_color_blind_rgb(red, ColorBlindMode::Tritanopia);
        assert_ne!(d, red);
        assert_ne!(p, red);
        assert_ne!(t, red);
    }

    #[test]
    fn glsl_snippets_have_zero_discard_and_expected_symbols() {
        for snippet in [BLUE_NOISE_DITHER_GLSL, CAS_SHARPEN_GLSL, CRT_APERTURE_GLSL] {
            assert!(!snippet.is_empty());
            assert!(!snippet.contains("discard"));
        }
        assert!(BLUE_NOISE_DITHER_GLSL.contains("ign_dither"));
        assert!(CAS_SHARPEN_GLSL.contains("ffx_cas_5tap"));
        assert!(CRT_APERTURE_GLSL.contains("crt_aperture_grille"));
    }

    #[test]
    fn drs_scaler_bounds_and_hysteresis() {
        let mut drs = DrsScaler::new();
        assert_eq!(drs.scale, 1.0);

        // Hysteresis band: no change
        assert_eq!(drs.update(16.0), 1.0);
        assert_eq!(drs.update(14.5), 1.0);
        assert_eq!(drs.update(17.0), 1.0);

        // Over budget (> 17.0 ms): steps down and clamps at 0.75
        for _ in 0..20 {
            drs.update(20.0);
        }
        assert!((drs.scale - 0.75).abs() < 1e-6);

        // Hysteresis band holds at 0.75
        assert!((drs.update(15.5) - 0.75).abs() < 1e-6);

        // Under budget (< 14.5 ms): recovers toward 1.0 and clamps at 1.0
        for _ in 0..40 {
            drs.update(10.0);
        }
        assert!((drs.scale - 1.0).abs() < 1e-6);
    }
}

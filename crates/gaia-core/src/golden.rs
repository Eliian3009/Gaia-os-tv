//! GAIA-TV OS — Encodage/comparaison d'images de référence PPM P6 (Golden Images, Lot 10.9).
//! Zéro dépendance externe : encodeur/décodeur PPM binaire, sous-échantillonnage boîte déterministe
//! (1920×1080 → 320×180), et comparateur tolérant aux écarts mineurs de rastérisation GPU/Mesa.

pub const GOLDEN_W: u32 = 320;
pub const GOLDEN_H: u32 = 180;
pub const GOLDEN_SCENES: [&str; 5] = ["home", "slate", "oled", "slideshow", "globe"];
/// Horodatage de référence : 2026-03-20 15:30:00 UTC (équinoxe de printemps, lumière du jour Québec).
pub const GOLDEN_FIXED_UNIX_SECS: u64 = 1_774_020_600;

#[derive(Debug, Clone, PartialEq)]
pub struct PpmImage {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct GoldenDiffStats {
    pub total_pixels: usize,
    pub outlier_pixels: usize,
    pub outlier_ratio: f32,
    pub max_channel_diff: u8,
    pub mean_abs_diff: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoldenError {
    InvalidFormat(&'static str),
    DimensionMismatch {
        expected: (u32, u32),
        actual: (u32, u32),
    },
    PixelRegression {
        outlier_pixels: usize,
        total_pixels: usize,
        max_channel_diff: u8,
        mean_abs_diff_x100: u32,
    },
}

/// Retourne verticalement un framebuffer OpenGL RGBA (origine bas-gauche) et le réduit en RGB
/// `dst_w × dst_h` par moyenne de boîte entière déterministe.
pub fn rgba_gl_to_downsampled_rgb(
    rgba_bottom_up: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let sw = src_w.max(1) as usize;
    let sh = src_h.max(1) as usize;
    let dw = dst_w.max(1) as usize;
    let dh = dst_h.max(1) as usize;
    let mut out = vec![0u8; dw * dh * 3];
    if rgba_bottom_up.len() < sw * sh * 4 {
        return out;
    }

    for dy in 0..dh {
        let sy0 = (dy * sh) / dh;
        let sy1 = (((dy + 1) * sh) / dh).max(sy0 + 1).min(sh);
        for dx in 0..dw {
            let sx0 = (dx * sw) / dw;
            let sx1 = (((dx + 1) * sw) / dw).max(sx0 + 1).min(sw);
            let mut sum_r: u32 = 0;
            let mut sum_g: u32 = 0;
            let mut sum_b: u32 = 0;
            let mut count: u32 = 0;
            for sy in sy0..sy1 {
                let gl_y = (sh - 1) - sy;
                let row = gl_y * sw * 4;
                for sx in sx0..sx1 {
                    let i = row + sx * 4;
                    sum_r += rgba_bottom_up[i] as u32;
                    sum_g += rgba_bottom_up[i + 1] as u32;
                    sum_b += rgba_bottom_up[i + 2] as u32;
                    count += 1;
                }
            }
            let c = count.max(1);
            let o = (dy * dw + dx) * 3;
            out[o] = (sum_r / c) as u8;
            out[o + 1] = (sum_g / c) as u8;
            out[o + 2] = (sum_b / c) as u8;
        }
    }
    out
}

/// Encode une image RGB au format PPM binaire (`P6`).
pub fn encode_ppm_p6(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let header = format!("P6\n{} {}\n255\n", width, height);
    let mut out = Vec::with_capacity(header.len() + rgb.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(rgb);
    out
}

/// Décode une image PPM binaire (`P6`, `maxval == 255`).
pub fn decode_ppm_p6(bytes: &[u8]) -> Result<PpmImage, GoldenError> {
    let mut pos = 0usize;
    let next_token = |data: &[u8], idx: &mut usize| -> Option<String> {
        while *idx < data.len() {
            let b = data[*idx];
            if b == b'#' {
                while *idx < data.len() && data[*idx] != b'\n' {
                    *idx += 1;
                }
            } else if b.is_ascii_whitespace() {
                *idx += 1;
            } else {
                break;
            }
        }
        let start = *idx;
        while *idx < data.len() && !data[*idx].is_ascii_whitespace() {
            *idx += 1;
        }
        if *idx == start {
            None
        } else {
            std::str::from_utf8(&data[start..*idx]).ok().map(|s| s.to_string())
        }
    };

    let magic = next_token(bytes, &mut pos).ok_or(GoldenError::InvalidFormat("missing magic"))?;
    if magic != "P6" {
        return Err(GoldenError::InvalidFormat("expected P6"));
    }
    let width: u32 = next_token(bytes, &mut pos)
        .and_then(|s| s.parse().ok())
        .ok_or(GoldenError::InvalidFormat("invalid width"))?;
    let height: u32 = next_token(bytes, &mut pos)
        .and_then(|s| s.parse().ok())
        .ok_or(GoldenError::InvalidFormat("invalid height"))?;
    let maxval: u32 = next_token(bytes, &mut pos)
        .and_then(|s| s.parse().ok())
        .ok_or(GoldenError::InvalidFormat("invalid maxval"))?;
    if maxval != 255 || width == 0 || height == 0 {
        return Err(GoldenError::InvalidFormat("unsupported header"));
    }
    if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
        return Err(GoldenError::InvalidFormat("missing pixel separator"));
    }
    pos += 1;

    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(3))
        .ok_or(GoldenError::InvalidFormat("size overflow"))?;
    if bytes.len().saturating_sub(pos) < expected_len {
        return Err(GoldenError::InvalidFormat("truncated pixel payload"));
    }
    Ok(PpmImage {
        width,
        height,
        rgb: bytes[pos..pos + expected_len].to_vec(),
    })
}

/// Compare une image candidate à sa référence PPM.
/// Un pixel est compté hors tolérance si `max(|ΔR|, |ΔG|, |ΔB|) > max_channel_diff`.
/// Retourne `Err(PixelRegression)` si la proportion d'outliers dépasse `max_outlier_ratio`.
pub fn compare_ppm(
    reference_bytes: &[u8],
    candidate_bytes: &[u8],
    max_channel_diff: u8,
    max_outlier_ratio: f32,
) -> Result<GoldenDiffStats, GoldenError> {
    let ref_img = decode_ppm_p6(reference_bytes)?;
    let cand_img = decode_ppm_p6(candidate_bytes)?;
    if (ref_img.width, ref_img.height) != (cand_img.width, cand_img.height) {
        return Err(GoldenError::DimensionMismatch {
            expected: (ref_img.width, ref_img.height),
            actual: (cand_img.width, cand_img.height),
        });
    }

    let total_pixels = (ref_img.width as usize) * (ref_img.height as usize);
    let mut outlier_pixels = 0usize;
    let mut worst_diff = 0u8;
    let mut sum_abs: u64 = 0;

    for i in 0..total_pixels {
        let o = i * 3;
        let dr = ref_img.rgb[o].abs_diff(cand_img.rgb[o]);
        let dg = ref_img.rgb[o + 1].abs_diff(cand_img.rgb[o + 1]);
        let db = ref_img.rgb[o + 2].abs_diff(cand_img.rgb[o + 2]);
        let px_max = dr.max(dg).max(db);
        if px_max > worst_diff {
            worst_diff = px_max;
        }
        if px_max > max_channel_diff {
            outlier_pixels += 1;
        }
        sum_abs += (dr as u64) + (dg as u64) + (db as u64);
    }

    let outlier_ratio = outlier_pixels as f32 / total_pixels.max(1) as f32;
    let mean_abs_diff = sum_abs as f32 / (total_pixels.max(1) * 3) as f32;

    if outlier_ratio > max_outlier_ratio {
        return Err(GoldenError::PixelRegression {
            outlier_pixels,
            total_pixels,
            max_channel_diff: worst_diff,
            mean_abs_diff_x100: (mean_abs_diff * 100.0).round() as u32,
        });
    }

    Ok(GoldenDiffStats {
        total_pixels,
        outlier_pixels,
        outlier_ratio,
        max_channel_diff: worst_diff,
        mean_abs_diff,
    })
}

/// Génère une image RGBA `1280×720` déterministe (paysage crépusculaire synthétique)
/// utilisée pour figer le mode veille Diaporama lors des captures `--golden`.
pub fn generate_synthetic_slideshow_rgba() -> Vec<u8> {
    let w = 1280usize;
    let h = 720usize;
    let mut buf = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let ridge = 0.58 + 0.08 * (fx * 9.0).sin() + 0.04 * (fx * 21.0).cos();
            let (r, g, b) = if fy < ridge {
                // Ciel dégradé crépuscule
                let r = (28.0 + 185.0 * fy.powf(1.4)) as u8;
                let g = (42.0 + 110.0 * fy) as u8;
                let b = (92.0 + 110.0 * (1.0 - fy)) as u8;
                (r, g, b)
            } else {
                // Silhouettes montagne + lac
                let lake = ((fy - ridge) * 2.4).clamp(0.0, 1.0);
                let r = (22.0 + 38.0 * lake) as u8;
                let g = (34.0 + 54.0 * lake) as u8;
                let b = (56.0 + 82.0 * lake) as u8;
                (r, g, b)
            };
            let idx = (y * w + x) * 4;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = 255;
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppm_roundtrip_and_box_downsample() {
        // 4x2 RGBA bottom-up: bottom row (y=0 in GL) = blue, top row (y=1 in GL) = red
        let mut rgba = Vec::new();
        for _ in 0..4 {
            rgba.extend_from_slice(&[0, 0, 200, 255]);
        }
        for _ in 0..4 {
            rgba.extend_from_slice(&[200, 0, 0, 255]);
        }
        let rgb = rgba_gl_to_downsampled_rgb(&rgba, 4, 2, 2, 2);
        // Top row in output must be red, bottom row must be blue
        assert_eq!(&rgb[0..3], &[200, 0, 0]);
        assert_eq!(&rgb[6..9], &[0, 0, 200]);

        let ppm = encode_ppm_p6(2, 2, &rgb);
        let decoded = decode_ppm_p6(&ppm).expect("valid P6 PPM");
        assert_eq!(decoded.width, 2);
        assert_eq!(decoded.height, 2);
        assert_eq!(decoded.rgb, rgb);
    }

    #[test]
    fn compare_accepts_small_gpu_noise_and_rejects_intentional_regression() {
        let mut ref_rgb = vec![40u8; (32 * 32) * 3];
        for i in 0..(32 * 32) {
            ref_rgb[i * 3] = ((i * 7) % 255) as u8;
            ref_rgb[i * 3 + 1] = ((i * 13) % 255) as u8;
            ref_rgb[i * 3 + 2] = ((i * 19) % 255) as u8;
        }
        let ref_ppm = encode_ppm_p6(32, 32, &ref_rgb);

        // Petit bruit GPU/Mesa (±4 par canal) -> doit passer
        let mut noisy = ref_rgb.clone();
        for (idx, b) in noisy.iter_mut().enumerate() {
            *b = if idx % 2 == 0 {
                b.saturating_add(4)
            } else {
                b.saturating_sub(4)
            };
        }
        let noisy_ppm = encode_ppm_p6(32, 32, &noisy);
        let stats = compare_ppm(&ref_ppm, &noisy_ppm, 12, 0.02).expect("small noise passes");
        assert_eq!(stats.outlier_pixels, 0);

        // Régression volontaire : patch 10x10 magenta vif (9,7% des pixels) -> doit échouer
        let mut broken = ref_rgb;
        for y in 4..14 {
            for x in 4..14 {
                let o = (y * 32 + x) * 3;
                broken[o] = 255;
                broken[o + 1] = 0;
                broken[o + 2] = 255;
            }
        }
        let broken_ppm = encode_ppm_p6(32, 32, &broken);
        let err = compare_ppm(&ref_ppm, &broken_ppm, 12, 0.02)
            .expect_err("intentional regression must fail golden comparison");
        assert!(matches!(err, GoldenError::PixelRegression { .. }));
    }
}

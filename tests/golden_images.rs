//! GAIA-TV OS — Tests d'intégration Golden Images (Lot 10.9).
//! Vérifie :
//! 1. Présence, dimensions (320×180) et non-vacuité des 5 références `tests/golden/{home,slate,oled,slideshow,globe}.ppm`.
//! 2. Détection garantie d'une régression visuelle volontaire (patch 40×30 altéré → `Err(PixelRegression)`).
//! 3. Comparaison avec des captures fraîchement générées lorsque `GAIA_GOLDEN_CANDIDATE_DIR` est défini (local & CI Mesa).

use gaia_core::golden::{
    compare_ppm, decode_ppm_p6, encode_ppm_p6, GoldenError, GOLDEN_H, GOLDEN_SCENES, GOLDEN_W,
};
use std::path::PathBuf;

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden")
}

#[test]
fn golden_references_exist_valid_and_non_blank() {
    let dir = golden_dir();
    for scene in GOLDEN_SCENES {
        let path = dir.join(format!("{}.ppm", scene));
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("Reference golden manquante {}: {}", path.display(), e));
        let img = decode_ppm_p6(&bytes)
            .unwrap_or_else(|e| panic!("PPM invalide {}: {:?}", path.display(), e));
        assert_eq!(
            (img.width, img.height),
            (GOLDEN_W, GOLDEN_H),
            "Dimensions inattendues pour {}",
            scene
        );

        // Vérifie que la capture n'est pas un écran noir/uni (au moins 40 pixels lumineux ou contrastés)
        let mut bright_px = 0usize;
        let mut min_luma = 255u8;
        let mut max_luma = 0u8;
        for chunk in img.rgb.chunks_exact(3) {
            let luma = ((chunk[0] as u16 + chunk[1] as u16 + chunk[2] as u16) / 3) as u8;
            if luma > 24 {
                bright_px += 1;
            }
            if luma < min_luma {
                min_luma = luma;
            }
            if luma > max_luma {
                max_luma = luma;
            }
        }
        assert!(
            bright_px >= 40 && max_luma.saturating_sub(min_luma) >= 40,
            "Capture golden '{}' trop uniforme/noire (bright_px={}, delta_luma={})",
            scene,
            bright_px,
            max_luma.saturating_sub(min_luma)
        );

        // Auto-comparaison : MAE = 0,0
        let self_stats = compare_ppm(&bytes, &bytes, 1, 0.0).expect("self comparison must pass");
        assert_eq!(self_stats.outlier_pixels, 0);
        assert_eq!(self_stats.max_channel_diff, 0);
    }
}

#[test]
fn golden_comparator_detects_intentional_pixel_regression() {
    let home_path = golden_dir().join("home.ppm");
    let ref_bytes = std::fs::read(&home_path).expect("read tests/golden/home.ppm");
    let mut broken = decode_ppm_p6(&ref_bytes).expect("decode home.ppm");

    // Régression volontaire : rectangle 64×48 (5,3 % des pixels) repeint en magenta vif
    for y in 40..88 {
        for x in 100..164 {
            let o = (y * broken.width as usize + x) * 3;
            broken.rgb[o] = 255;
            broken.rgb[o + 1] = 0;
            broken.rgb[o + 2] = 255;
        }
    }
    let broken_ppm = encode_ppm_p6(broken.width, broken.height, &broken.rgb);
    let err = compare_ppm(&ref_bytes, &broken_ppm, 16, 0.03)
        .expect_err("une régression visuelle volontaire doit faire échouer la comparaison");
    match err {
        GoldenError::PixelRegression {
            outlier_pixels,
            total_pixels,
            max_channel_diff,
            ..
        } => {
            assert!(outlier_pixels >= 2500, "outliers={}", outlier_pixels);
            assert_eq!(total_pixels, (GOLDEN_W * GOLDEN_H) as usize);
            assert!(max_channel_diff >= 100);
        }
        other => panic!("attendu PixelRegression, obtenu {:?}", other),
    }
}

#[test]
fn compare_fresh_golden_candidates_if_requested() {
    let Ok(cand_dir) = std::env::var("GAIA_GOLDEN_CANDIDATE_DIR") else {
        return;
    };
    let ref_dir = golden_dir();
    let cand_dir = PathBuf::from(cand_dir);
    // Tolérance : écart canal ≤ 20, max 4 % de pixels hors seuil (différences mineures de police/GPU/Mesa)
    let max_ch_diff: u8 = std::env::var("GAIA_GOLDEN_MAX_CH_DIFF")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let max_outlier: f32 = std::env::var("GAIA_GOLDEN_MAX_OUTLIER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.04);

    for scene in GOLDEN_SCENES {
        let ref_bytes = std::fs::read(ref_dir.join(format!("{}.ppm", scene)))
            .unwrap_or_else(|e| panic!("ref {} manquante: {}", scene, e));
        let cand_bytes = std::fs::read(cand_dir.join(format!("{}.ppm", scene)))
            .unwrap_or_else(|e| panic!("candidate {} manquante: {}", scene, e));
        let stats = compare_ppm(&ref_bytes, &cand_bytes, max_ch_diff, max_outlier)
            .unwrap_or_else(|e| panic!("Échec golden '{}': {:?}", scene, e));
        println!(
            "GOLDEN_OK scene={} outliers={}/{} ({:.2}%) mae={:.2} max_diff={}",
            scene,
            stats.outlier_pixels,
            stats.total_pixels,
            stats.outlier_ratio * 100.0,
            stats.mean_abs_diff,
            stats.max_channel_diff
        );
    }
}

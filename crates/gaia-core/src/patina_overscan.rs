//! GAIA-TV OS — S6.1 Patine Organique & S9.3 Calibration Overscan / Police 10-foot
//! Structures `Copy` bornées pour le rendu GPU sans allocation.

#![allow(dead_code)]

#[derive(Clone, Copy, Debug)]
pub struct TilePatina {
    pub warmth: [f32; 8],
}

impl Default for TilePatina {
    fn default() -> Self {
        Self { warmth: [0.25; 8] }
    }
}

impl TilePatina {
    pub fn record_open(&mut self, tile_idx: usize) {
        if let Some(w) = self.warmth.get_mut(tile_idx) {
            *w = (*w + 0.08).min(1.0);
        }
    }

    pub fn decay_day(&mut self) {
        for w in &mut self.warmth {
            *w = (*w - 0.02).max(0.10);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayCalibration {
    pub overscan_pct: f32,
    pub font_scale: f32,
}

impl Default for DisplayCalibration {
    fn default() -> Self {
        Self {
            overscan_pct: 0.0,
            font_scale: 1.0,
        }
    }
}

impl DisplayCalibration {
    pub fn set_overscan(&mut self, pct: f32) {
        self.overscan_pct = pct.clamp(0.0, 8.0);
    }

    pub fn set_font_scale(&mut self, scale: f32) {
        self.font_scale = scale.clamp(0.85, 1.35);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patina_and_calibration_stay_clamped() {
        let mut p = TilePatina::default();
        for _ in 0..20 {
            p.record_open(0);
        }
        assert!((p.warmth[0] - 1.0).abs() < 1e-6);
        let mut cal = DisplayCalibration::default();
        cal.set_overscan(25.0);
        cal.set_font_scale(2.0);
        assert_eq!(cal.overscan_pct, 8.0);
        assert_eq!(cal.font_scale, 1.35);
    }
}

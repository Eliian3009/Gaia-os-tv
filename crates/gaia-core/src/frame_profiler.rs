//! GAIA-TV OS — Profiler Frame-Time & Jitter PowerVR TBDR (100% On-Device)
//! Enregistre les 120 dernières frames dans un tampon circulaire statique (0 allocation) :
//! - FPS moyen, P99 (1% Low) et compteur de micro-saccades (> 24 ms)
//! - Alimente le HUD télémétrie (#43 / #19) pour diagnostiquer les shaders PowerVR en direct.

#![allow(dead_code)]

pub const PROFILER_WINDOW: usize = 120;

pub struct FrameProfiler {
    pub samples_ms: [f32; PROFILER_WINDOW],
    pub idx: usize,
    pub filled: usize,
    pub avg_ms: f32,
    pub p99_ms: f32,
    pub stutter_count: u32,
}

impl Default for FrameProfiler {
    fn default() -> Self {
        Self {
            samples_ms: [16.67; PROFILER_WINDOW],
            idx: 0,
            filled: 0,
            avg_ms: 16.67,
            p99_ms: 16.67,
            stutter_count: 0,
        }
    }
}

impl FrameProfiler {
    /// Enregistre une durée de frame en millisecondes (0-alloc).
    pub fn record_frame_ms(&mut self, frame_ms: f32) {
        let clamped = frame_ms.clamp(0.5, 250.0);
        self.samples_ms[self.idx] = clamped;
        self.idx = (self.idx + 1) % PROFILER_WINDOW;
        if self.filled < PROFILER_WINDOW {
            self.filled += 1;
        }
        if clamped > 24.0 {
            self.stutter_count = self.stutter_count.saturating_add(1);
        }

        // Recalcule avg et max/P99 toutes les 15 frames pour économiser le CPU
        if self.idx.is_multiple_of(15) && self.filled > 0 {
            let mut sum = 0.0f32;
            let mut max1 = 0.0f32;
            let mut max2 = 0.0f32;
            for &v in &self.samples_ms[..self.filled] {
                sum += v;
                if v > max1 {
                    max2 = max1;
                    max1 = v;
                } else if v > max2 {
                    max2 = v;
                }
            }
            self.avg_ms = sum / self.filled as f32;
            self.p99_ms = if self.filled >= 60 { max2 } else { max1 };
        }
    }

    #[inline]
    pub fn avg_fps(&self) -> f32 {
        if self.avg_ms > 0.1 { (1000.0 / self.avg_ms).clamp(1.0, 240.0) } else { 60.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profiler_p99_and_stutters() {
        let mut prof = FrameProfiler::default();
        for i in 0..120 {
            let ms = if i == 50 { 32.0 } else { 16.6 };
            prof.record_frame_ms(ms);
        }
        assert_eq!(prof.stutter_count, 1);
        assert!(prof.avg_fps() > 55.0 && prof.avg_fps() < 62.0);
        assert!(prof.p99_ms >= 16.6);
    }
}

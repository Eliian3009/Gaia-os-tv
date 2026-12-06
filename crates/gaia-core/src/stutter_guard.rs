//! GAIA-TV OS — Auto-guérison Stuttering (dégradation gracieuse, sans purge shader)
//! Fenêtre glissante de 30 frames sur un masque u32 : 0 allocation par frame.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const STUTTER_THRESHOLD_MS: f32 = 33.3;

pub static ECO_VRAM_AUTO: AtomicBool = AtomicBool::new(false);
pub static STUTTER_HEAL_COUNT: AtomicU32 = AtomicU32::new(0);
pub static TRIM_MEMORY_REQUESTS: AtomicU32 = AtomicU32::new(0);
pub static LAST_FRAME_MS_X10: AtomicU32 = AtomicU32::new(166);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StutterAction {
    None,
    EnableEcoVram,
    RequestTrimMemory,
    Recovered,
}

#[derive(Clone, Copy, Debug)]
pub struct StutterGuard {
    window_mask: u32,
    idx: u8,
    slow_streak: u16,
    eco_active: bool,
}

impl Default for StutterGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl StutterGuard {
    pub const fn new() -> Self {
        Self {
            window_mask: 0,
            idx: 0,
            slow_streak: 0,
            eco_active: false,
        }
    }

    pub fn record_frame(&mut self, frame_ms: f32) -> StutterAction {
        let clamped_x10 = (frame_ms.clamp(0.0, 999.9) * 10.0) as u32;
        LAST_FRAME_MS_X10.store(clamped_x10, Ordering::Relaxed);

        let bit = 1u32 << (self.idx % 30);
        let is_slow = frame_ms > STUTTER_THRESHOLD_MS;
        if is_slow {
            self.window_mask |= bit;
            self.slow_streak = self.slow_streak.saturating_add(1);
        } else {
            self.window_mask &= !bit;
            self.slow_streak = 0;
        }
        self.idx = (self.idx + 1) % 30;

        let slow_count = (self.window_mask & ((1u32 << 30) - 1)).count_ones();
        if !self.eco_active && slow_count >= 10 {
            self.eco_active = true;
            ECO_VRAM_AUTO.store(true, Ordering::Relaxed);
            STUTTER_HEAL_COUNT.fetch_add(1, Ordering::Relaxed);
            return StutterAction::EnableEcoVram;
        }
        if self.slow_streak == 60 {
            TRIM_MEMORY_REQUESTS.fetch_add(1, Ordering::Relaxed);
            return StutterAction::RequestTrimMemory;
        }
        if self.eco_active && slow_count <= 2 && self.slow_streak == 0 {
            self.eco_active = false;
            ECO_VRAM_AUTO.store(false, Ordering::Relaxed);
            return StutterAction::Recovered;
        }
        StutterAction::None
    }

    #[inline]
    pub const fn is_eco_active(&self) -> bool {
        self.eco_active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_spike_does_not_trigger_eco() {
        let mut g = StutterGuard::new();
        assert_eq!(g.record_frame(50.0), StutterAction::None);
        for _ in 0..20 {
            assert_eq!(g.record_frame(16.6), StutterAction::None);
        }
        assert!(!g.is_eco_active());
    }

    #[test]
    fn sustained_stutter_triggers_and_recovers() {
        let mut g = StutterGuard::new();
        let mut triggered = false;
        for _ in 0..12 {
            if g.record_frame(40.0) == StutterAction::EnableEcoVram {
                triggered = true;
            }
        }
        assert!(triggered);
        assert!(g.is_eco_active());

        let mut recovered = false;
        for _ in 0..30 {
            if g.record_frame(16.0) == StutterAction::Recovered {
                recovered = true;
            }
        }
        assert!(recovered);
        assert!(!g.is_eco_active());
    }

    #[test]
    fn prolonged_stutter_escalates_to_trim_memory() {
        let mut g = StutterGuard::new();
        let mut trimmed = false;
        for _ in 0..65 {
            if g.record_frame(45.0) == StutterAction::RequestTrimMemory {
                trimmed = true;
            }
        }
        assert!(trimmed);
    }
}

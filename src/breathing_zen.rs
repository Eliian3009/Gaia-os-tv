//! GAIA-TV OS — Guide de Respiration & Cohérence Cardiaque (100% On-Device)
//! Transforme l'écran 4K en guide visuel + audio synchronisé sans aucune connexion :
//! - Mode Cohérence 5.5s / 5.5s (6 respirations/min)
//! - Mode Sommeil 4-7-8 (Inspiration 4s, Rétention 7s, Expiration 8s)
//! - Pilote un facteur de modulation douce (0.25 .. 1.0) partagé avec le halo visuel et l'audio.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static BREATHING_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Mode respiration encodé : 0 = Cohérence 5.5s, 1 = Sommeil 4-7-8
pub static BREATH_PATTERN: AtomicU32 = AtomicU32::new(0);
/// Facteur d'expansion normalisé * 1000 (250 .. 1000) lu par l'audio/HUD
static BREATH_MOD_MILLI: AtomicU32 = AtomicU32::new(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreathingPattern {
    Coherence55,
    Sleep478,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreathStage {
    Inhale,
    Hold,
    Exhale,
}

impl BreathStage {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Inhale => "INSPIRER",
            Self::Hold => "RETENIR",
            Self::Exhale => "EXPIRER",
        }
    }
}

pub struct BreathingState {
    pub pattern: BreathingPattern,
    pub cycle_elapsed: f32,
    pub stage: BreathStage,
    /// Expansion normalisée [0.0 .. 1.0] pour le cercle Liquid Glass
    pub expansion: f32,
    pub completed_cycles: u32,
}

impl Default for BreathingState {
    fn default() -> Self {
        Self {
            pattern: BreathingPattern::Coherence55,
            cycle_elapsed: 0.0,
            stage: BreathStage::Inhale,
            expansion: 0.0,
            completed_cycles: 0,
        }
    }
}

#[inline]
pub fn read_breath_audio_mod() -> f32 {
    if !BREATHING_ACTIVE.load(Ordering::Relaxed) {
        return 1.0;
    }
    (BREATH_MOD_MILLI.load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.25, 1.0)
}

impl BreathingState {
    pub fn tick(&mut self, dt: f32) {
        if !BREATHING_ACTIVE.load(Ordering::Relaxed) {
            return;
        }
        self.pattern = match BREATH_PATTERN.load(Ordering::Relaxed) {
            1 => BreathingPattern::Sleep478,
            _ => BreathingPattern::Coherence55,
        };
        let dt = dt.clamp(0.001, 0.05);
        self.cycle_elapsed += dt;

        let (t_in, t_hold, t_ex) = match self.pattern {
            BreathingPattern::Coherence55 => (5.5f32, 0.0f32, 5.5f32),
            BreathingPattern::Sleep478 => (4.0f32, 7.0f32, 8.0f32),
        };
        let total = t_in + t_hold + t_ex;
        if self.cycle_elapsed >= total {
            self.cycle_elapsed -= total;
            self.completed_cycles += 1;
        }

        let t = self.cycle_elapsed;
        if t < t_in {
            self.stage = BreathStage::Inhale;
            let p = (t / t_in).clamp(0.0, 1.0);
            self.expansion = p * p * (3.0 - 2.0 * p);
        } else if t < t_in + t_hold {
            self.stage = BreathStage::Hold;
            self.expansion = 1.0;
        } else {
            self.stage = BreathStage::Exhale;
            let p = ((t - t_in - t_hold) / t_ex).clamp(0.0, 1.0);
            self.expansion = 1.0 - (p * p * (3.0 - 2.0 * p));
        }

        let mod_milli = ((0.35 + self.expansion * 0.65) * 1000.0) as u32;
        BREATH_MOD_MILLI.store(mod_milli, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_coherence_cycle_and_audio_mod() {
        let mut st = BreathingState::default();
        BREATHING_ACTIVE.store(true, Ordering::Relaxed);

        for _ in 0..55 {
            st.tick(0.05);
        }
        assert_eq!(st.stage, BreathStage::Inhale);
        assert!(st.expansion > 0.4 && st.expansion < 0.6);

        for _ in 0..110 {
            st.tick(0.05);
        }
        assert_eq!(st.stage, BreathStage::Exhale);

        let m = read_breath_audio_mod();
        assert!(m >= 0.35 && m <= 1.0);

        BREATHING_ACTIVE.store(false, Ordering::Relaxed);
    }
}

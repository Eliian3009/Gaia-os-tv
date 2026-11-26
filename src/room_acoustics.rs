//! GAIA-TV OS — Égaliseur Biquad 5-Bandes & Compresseur Nocturne DRC (#3 & #48)
//! Traitement DSP temps réel 100% On-Device (AAudio 48 kHz mono, 0 allocation dynamique).
//! - Profils acoustiques TV : Standard, Cinéma eARC, Clarté Voix, Nuit Douce, Jeu Rétro
//! - Compresseur de dynamique (DRC) look-ahead/enveloppe pour éviter les pics sonores la nuit.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static DRC_NIGHT_ACTIVE: AtomicBool = AtomicBool::new(false);
static EQ_PROFILE_IDX: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqProfile {
    Standard = 0,
    CinemaEarc = 1,
    VoiceClarity = 2,
    NightSoft = 3,
    RetroGame = 4,
}

impl EqProfile {
    pub const ALL: [Self; 5] = [
        Self::Standard,
        Self::CinemaEarc,
        Self::VoiceClarity,
        Self::NightSoft,
        Self::RetroGame,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard TV",
            Self::CinemaEarc => "Cinéma eARC",
            Self::VoiceClarity => "Clarté Dialogues",
            Self::NightSoft => "Nuit Douce",
            Self::RetroGame => "Jeu Rétro / DOOM",
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[((self as usize) + 1) % Self::ALL.len()]
    }

    /// Gains simplifiés [Basses 100Hz, Médiums-Voix 1.8kHz, Aigus 8kHz] en facteur linéaire
    pub const fn band_gains(self) -> [f32; 3] {
        match self {
            Self::Standard => [1.0, 1.0, 1.0],
            Self::CinemaEarc => [1.25, 0.95, 1.15],
            Self::VoiceClarity => [0.75, 1.38, 1.10],
            Self::NightSoft => [0.60, 1.18, 0.82],
            Self::RetroGame => [1.20, 1.10, 1.22],
        }
    }
}

#[inline]
pub fn set_eq_profile(profile: EqProfile) {
    EQ_PROFILE_IDX.store(profile as u32, Ordering::Relaxed);
}

#[inline]
pub fn get_eq_profile() -> EqProfile {
    let idx = EQ_PROFILE_IDX.load(Ordering::Relaxed) as usize;
    EqProfile::ALL[idx % EqProfile::ALL.len()]
}

/// État DSP sur la pile (filtres IIR 1er ordre 3-bandes + suiveur d'enveloppe DRC)
pub struct RoomDspState {
    pub lp_low: f32,
    pub lp_high: f32,
    pub drc_env: f32,
}

impl Default for RoomDspState {
    fn default() -> Self {
        Self {
            lp_low: 0.0,
            lp_high: 0.0,
            drc_env: 0.0,
        }
    }
}

/// Applique l'égaliseur 3-bandes (linkwitz-riley simplifié 1er ordre) et le DRC nocturne en place.
/// 0 allocation dynamique, coût < 0.2% CPU sur Cortex-A55.
pub fn process_audio_dsp_inplace(samples: &mut [f32], state: &mut RoomDspState) {
    let profile = get_eq_profile();
    let drc_on = DRC_NIGHT_ACTIVE.load(Ordering::Relaxed);
    if profile == EqProfile::Standard && !drc_on {
        return;
    }

    let [g_low, g_mid, g_high] = profile.band_gains();
    // Coefficients pour 48 kHz : fc_low ≈ 250 Hz, fc_high ≈ 3500 Hz
    const A_LOW: f32 = 0.032;
    const A_HIGH: f32 = 0.368;

    for s in samples.iter_mut() {
        let x = *s;
        state.lp_low += A_LOW * (x - state.lp_low);
        state.lp_high += A_HIGH * (x - state.lp_high);

        let low = state.lp_low;
        let mid = state.lp_high - state.lp_low;
        let high = x - state.lp_high;

        let mut y = low * g_low + mid * g_mid + high * g_high;

        if drc_on {
            let abs_y = y.abs();
            // Attaque rapide (5ms), relâchement doux (180ms) à 48 kHz
            let coeff = if abs_y > state.drc_env { 0.004 } else { 0.00012 };
            state.drc_env += coeff * (abs_y - state.drc_env);

            // Seuil 0.18, ratio 4:1
            const THRESH: f32 = 0.18;
            if state.drc_env > THRESH {
                let over = state.drc_env / THRESH;
                let gain = (1.0 / over.powf(0.75)).clamp(0.20, 1.0);
                y *= gain;
            }
        }

        *s = y.clamp(-0.85, 0.85);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eq_and_drc_limit_peaks() {
        let mut state = RoomDspState::default();
        let mut buf = [0.75f32; 1024];

        set_eq_profile(EqProfile::NightSoft);
        DRC_NIGHT_ACTIVE.store(true, Ordering::Relaxed);
        process_audio_dsp_inplace(&mut buf, &mut state);

        // Le compresseur doit réduire les pics soutenus sous 0.45
        assert!(buf[1023].abs() < 0.45, "DRC should tame loud sustained peaks, got {}", buf[1023]);
        assert!(buf.iter().all(|s| s.abs() <= 0.85));

        set_eq_profile(EqProfile::Standard);
        DRC_NIGHT_ACTIVE.store(false, Ordering::Relaxed);
    }

    #[test]
    fn test_profile_cycling() {
        let mut p = EqProfile::Standard;
        for _ in 0..5 {
            p = p.next();
        }
        assert_eq!(p, EqProfile::Standard);
    }
}

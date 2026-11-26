//! GAIA-TV OS — Égaliseur Biquad RBJ 2ème Ordre, Virtual Bass, Ducking, DRC & Foley (#3 & #48)
//! Traitement DSP temps réel 100% On-Device (AAudio 48 kHz mono, 0 allocation dynamique).
//! - Profils acoustiques TV : Standard, Cinéma eARC, Clarté Voix, Nuit Douce, Jeu Rétro
//! - Cascade de filtres Biquad 2ème ordre (Low Shelf 100Hz, Peaking 1.8kHz, High Shelf 8kHz)
//! - Virtual Bass (générateur d'harmoniques 100-200 Hz via `soft_clip_tanh` pour HP TV compacts)
//! - Audio Ducking fluide (-6 dB sur ~400 ms lors des annonces / overlays)
//! - Compresseur de dynamique (DRC) pour éviter les pics sonores la nuit
//! - Synthèse Foley procédurale 0-alloc (`WashiTap`, `WoodClick`, `SoftBell`).

#![allow(dead_code)]

use core::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const SAMPLE_RATE_HZ: f32 = 48_000.0;
const DUCKING_RAMP_SAMPLES: f32 = 19_200.0; // ~400 ms à 48 kHz
const DUCKING_STEP: f32 = 0.5 / DUCKING_RAMP_SAMPLES;

pub static DRC_NIGHT_ACTIVE: AtomicBool = AtomicBool::new(false);
pub static DUCKING_ACTIVE: AtomicBool = AtomicBool::new(false);
pub static VIRTUAL_BASS_ACTIVE: AtomicBool = AtomicBool::new(false);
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

    /// Gains en dB [Low Shelf 100Hz, Peaking 1.8kHz, High Shelf 8kHz]
    pub const fn band_gains_db(self) -> [f32; 3] {
        match self {
            Self::Standard => [0.0, 0.0, 0.0],
            Self::CinemaEarc => [1.94, -0.45, 1.21],
            Self::VoiceClarity => [-2.50, 2.80, 0.83],
            Self::NightSoft => [-4.44, 1.44, -1.72],
            Self::RetroGame => [1.58, 0.83, 1.73],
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

/// Filtre Biquad IIR 2ème ordre (forme directe II transposée, 0 allocation).
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
    pub z1: f32,
    pub z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::identity()
    }
}

impl Biquad {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Met à jour les coefficients en préservant la mémoire d'état (`z1`, `z2`).
    #[inline]
    pub fn copy_coeffs_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    #[inline(always)]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    /// RBJ Low-Shelf (Audio EQ Cookbook)
    pub fn low_shelf(fs: f32, freq: f32, slope: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 1e-4 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db * 0.025);
        let w0 = 2.0 * PI * (freq / fs).clamp(0.0001, 0.49);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.max(0.1);
        let alpha = sin_w0 * 0.5 * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0).sqrt();
        let beta = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + beta);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - beta);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + beta;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - beta;

        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// RBJ Peaking EQ (Audio EQ Cookbook)
    pub fn peaking(fs: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 1e-4 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db * 0.025);
        let w0 = 2.0 * PI * (freq / fs).clamp(0.0001, 0.49);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// RBJ High-Shelf (Audio EQ Cookbook)
    pub fn high_shelf(fs: f32, freq: f32, slope: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 1e-4 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db * 0.025);
        let w0 = 2.0 * PI * (freq / fs).clamp(0.0001, 0.49);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.max(0.1);
        let alpha = sin_w0 * 0.5 * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0).sqrt();
        let beta = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + beta);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - beta);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + beta;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - beta;

        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

/// Approximation rapide de `tanh(x)` pour le générateur d'harmoniques Virtual Bass (0-alloc).
#[inline(always)]
pub fn soft_clip_tanh(x: f32) -> f32 {
    let xc = x.clamp(-3.0, 3.0);
    let x2 = xc * xc;
    (xc * (27.0 + x2) / (27.0 + 9.0 * x2)).clamp(-1.0, 1.0)
}

/// État DSP sur la pile (cascade Biquad 2ème ordre + Virtual Bass + Ducking + DRC).
pub struct RoomDspState {
    pub biquad_low: Biquad,
    pub biquad_mid: Biquad,
    pub biquad_high: Biquad,
    pub cached_profile: EqProfile,
    pub vbass_lp: f32,
    pub vbass_dc: f32,
    pub drc_env: f32,
    pub duck_gain: f32,
}

impl Default for RoomDspState {
    fn default() -> Self {
        Self {
            biquad_low: Biquad::identity(),
            biquad_mid: Biquad::identity(),
            biquad_high: Biquad::identity(),
            cached_profile: EqProfile::Standard,
            vbass_lp: 0.0,
            vbass_dc: 0.0,
            drc_env: 0.0,
            duck_gain: 1.0,
        }
    }
}

impl RoomDspState {
    fn sync_profile(&mut self, profile: EqProfile) {
        if self.cached_profile == profile {
            return;
        }
        let [db_low, db_mid, db_high] = profile.band_gains_db();
        self.biquad_low.copy_coeffs_from(&Biquad::low_shelf(SAMPLE_RATE_HZ, 100.0, 0.9, db_low));
        self.biquad_mid.copy_coeffs_from(&Biquad::peaking(SAMPLE_RATE_HZ, 1800.0, 0.85, db_mid));
        self.biquad_high.copy_coeffs_from(&Biquad::high_shelf(SAMPLE_RATE_HZ, 8000.0, 0.9, db_high));
        self.cached_profile = profile;
    }
}

/// Applique la cascade Biquad 2ème ordre, le Virtual Bass, l'Audio Ducking et le DRC en place.
/// 0 allocation dynamique.
pub fn process_audio_dsp_inplace(samples: &mut [f32], state: &mut RoomDspState) {
    let profile = get_eq_profile();
    let drc_on = DRC_NIGHT_ACTIVE.load(Ordering::Relaxed);
    let duck_on = DUCKING_ACTIVE.load(Ordering::Relaxed);
    let vbass_on = VIRTUAL_BASS_ACTIVE.load(Ordering::Relaxed);

    state.sync_profile(profile);

    if profile == EqProfile::Standard
        && !drc_on
        && !vbass_on
        && !duck_on
        && (state.duck_gain - 1.0).abs() < 1e-5
    {
        return;
    }

    // Coefficients 1er ordre à 48 kHz pour extraction 45-160 Hz du Virtual Bass
    const VBASS_LP_COEFF: f32 = 0.0207; // ~160 Hz
    const VBASS_DC_COEFF: f32 = 0.0059; // ~45 Hz

    for s in samples.iter_mut() {
        let mut y = *s;

        if profile != EqProfile::Standard {
            y = state.biquad_low.process(y);
            y = state.biquad_mid.process(y);
            y = state.biquad_high.process(y);
        }

        if vbass_on {
            state.vbass_lp += VBASS_LP_COEFF * (y - state.vbass_lp);
            state.vbass_dc += VBASS_DC_COEFF * (state.vbass_lp - state.vbass_dc);
            let sub_band = state.vbass_lp - state.vbass_dc;
            let sq = sub_band * sub_band * 3.0;
            let odd = soft_clip_tanh(sub_band * 2.5) - sub_band * 2.5;
            let harmonics = (sq + odd).clamp(-0.35, 0.35);
            y += harmonics * 0.45;
        }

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

        // Audio Ducking fluide vers 0.5 (-6 dB) ou retour vers 1.0 sur ~400 ms
        if duck_on {
            state.duck_gain = (state.duck_gain - DUCKING_STEP).max(0.5);
        } else if state.duck_gain < 1.0 {
            state.duck_gain = (state.duck_gain + DUCKING_STEP).min(1.0);
        }
        y *= state.duck_gain;

        *s = y.clamp(-0.85, 0.85);
    }
}

/// Sons de foley procéduraux (UI Sumi-e / Washi) synthétisés sans aucune allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoleyKind {
    WashiTap,
    WoodClick,
    SoftBell,
}

/// Remplit `out` avec un son foley procédural (0 allocation dynamique).
pub fn fill_foley_samples(kind: FoleyKind, out: &mut [f32], sample_rate: f32) {
    let fs = sample_rate.max(8_000.0);
    let mut rng: u32 = 0x6D2B_79F5;

    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / fs;
        // PRNG déterministe Xorshift32 dans [-1.0, 1.0]
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = ((rng & 0xFFFF) as f32 / 32_767.5) - 1.0;

        let sample = match kind {
            FoleyKind::WashiTap => {
                let env = (-t * 95.0).exp();
                let thud = (2.0 * PI * 185.0 * t).sin();
                (0.55 * thud + 0.35 * noise) * env * 0.45
            }
            FoleyKind::WoodClick => {
                let env = (-t * 210.0).exp();
                let mode1 = (2.0 * PI * 920.0 * t).sin();
                let mode2 = (2.0 * PI * 2150.0 * t).sin() * 0.45;
                (mode1 + mode2) * env * 0.40
            }
            FoleyKind::SoftBell => {
                let attack = (t / 0.008).min(1.0);
                let decay = (-t * 11.0).exp();
                let p1 = (2.0 * PI * 528.0 * t).sin();
                let p2 = (2.0 * PI * 1056.0 * t).sin() * 0.30;
                let p3 = (2.0 * PI * 1584.0 * t).sin() * 0.12;
                (p1 + p2 + p3) * attack * decay * 0.38
            }
        };
        *s = sample.clamp(-0.85, 0.85);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_DSP_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_eq_and_drc_limit_peaks() {
        let _guard = TEST_DSP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = RoomDspState::default();
        let mut buf = [0.75f32; 1024];

        set_eq_profile(EqProfile::NightSoft);
        DRC_NIGHT_ACTIVE.store(true, Ordering::Relaxed);
        DUCKING_ACTIVE.store(false, Ordering::Relaxed);
        VIRTUAL_BASS_ACTIVE.store(false, Ordering::Relaxed);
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

    #[test]
    fn test_biquad_boost_and_cut() {
        let mut boost = Biquad::peaking(48_000.0, 1000.0, 1.0, 6.0);
        let mut cut = Biquad::low_shelf(48_000.0, 200.0, 0.9, -6.0);
        let mut high = Biquad::high_shelf(48_000.0, 8000.0, 0.9, 4.0);

        let mut peak_boost = 0.0f32;
        let mut dc_cut = 0.0f32;
        for i in 0..1024 {
            let t = i as f32 / 48_000.0;
            let tone = (2.0 * PI * 1000.0 * t).sin() * 0.25;
            let y_b = boost.process(tone);
            if i > 256 {
                peak_boost = peak_boost.max(y_b.abs());
            }
            dc_cut = cut.process(0.5);
            let _ = high.process(tone);
        }
        // +6 dB ≈ 2x amplitude (0.25 -> ~0.50)
        assert!(peak_boost > 0.42, "1 kHz peaking +6dB should boost, got {}", peak_boost);
        // -6 dB ≈ 0.5x DC (0.5 -> ~0.25)
        assert!((dc_cut - 0.25).abs() < 0.02, "low_shelf -6dB DC should be ~0.25, got {}", dc_cut);
    }

    #[test]
    fn test_audio_ducking_ramp_and_recovery() {
        let _guard = TEST_DSP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = RoomDspState::default();
        set_eq_profile(EqProfile::Standard);
        DRC_NIGHT_ACTIVE.store(false, Ordering::Relaxed);
        VIRTUAL_BASS_ACTIVE.store(false, Ordering::Relaxed);

        DUCKING_ACTIVE.store(true, Ordering::Relaxed);
        let mut buf = [0.6f32; 19_200];
        process_audio_dsp_inplace(&mut buf, &mut state);
        assert!((state.duck_gain - 0.5).abs() < 1e-3, "expected duck_gain ~0.5, got {}", state.duck_gain);
        assert!((buf[19_199] - 0.3).abs() < 1e-3);

        DUCKING_ACTIVE.store(false, Ordering::Relaxed);
        let mut buf2 = [0.6f32; 19_200];
        process_audio_dsp_inplace(&mut buf2, &mut state);
        assert!((state.duck_gain - 1.0).abs() < 1e-3, "expected duck_gain ~1.0, got {}", state.duck_gain);
    }

    #[test]
    fn test_virtual_bass_and_foley_synthesis() {
        let h = soft_clip_tanh(0.8);
        assert!(h > 0.0 && h < 0.8);

        let mut tap = [0.0f32; 2048];
        let mut click = [0.0f32; 1024];
        let mut bell = [0.0f32; 4096];
        fill_foley_samples(FoleyKind::WashiTap, &mut tap, 48_000.0);
        fill_foley_samples(FoleyKind::WoodClick, &mut click, 48_000.0);
        fill_foley_samples(FoleyKind::SoftBell, &mut bell, 48_000.0);

        assert!(tap.iter().any(|s| s.abs() > 0.05));
        assert!(click.iter().any(|s| s.abs() > 0.05));
        assert!(bell.iter().any(|s| s.abs() > 0.05));
        assert!(tap.iter().all(|s| s.is_finite() && s.abs() <= 0.85));
        assert!(bell[4095].abs() < bell[400].abs());
    }
}

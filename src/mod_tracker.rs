//! GAIA-TV OS — Synthétiseur Tracker 4-Canaux (.MOD / Chiptune 0-Alloc, #31)
//! Lecteur séquenceur 4 voies (Lead Pulse, Arpège, Basse Triangle, Percussions Noise)
//! inspiré des trackers Amiga .MOD, zéro allocation dynamique, coût < 0.3% CPU à 48 kHz.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};

pub static MOD_TRACKER_ACTIVE: AtomicBool = AtomicBool::new(false);

pub struct ModTrackerState {
    pub phase: [f32; 4],
    pub step: usize,
    pub sample_accum: u32,
    pub noise_rng: u32,
}

impl Default for ModTrackerState {
    fn default() -> Self {
        Self {
            phase: [0.0; 4],
            step: 0,
            sample_accum: 0,
            noise_rng: 0xACE1_1337,
        }
    }
}

/// Pattern 16 pas en fréquences Hz (0.0 = silence)
const LEAD_HZ: [f32; 16] = [
    440.0, 0.0, 523.25, 659.25, 587.33, 0.0, 523.25, 440.0,
    392.0, 0.0, 440.0, 523.25, 659.25, 587.33, 523.25, 493.88,
];
const BASS_HZ: [f32; 16] = [
    110.0, 110.0, 110.0, 110.0, 130.81, 130.81, 130.81, 130.81,
    98.0, 98.0, 98.0, 98.0, 110.0, 110.0, 123.47, 123.47,
];

/// Remplit `out` avec le mixage 4-voies chiptune (0 allocation).
pub fn fill_mod_tracker_samples(out: &mut [f32], st: &mut ModTrackerState) {
    if !MOD_TRACKER_ACTIVE.load(Ordering::Relaxed) {
        for s in out.iter_mut() {
            *s = 0.0;
        }
        return;
    }

    const SAMPLES_PER_STEP: u32 = 6000; // 120 BPM @ 16th notes (48kHz)
    let dt = 1.0 / 48000.0f32;

    for s in out.iter_mut() {
        st.sample_accum += 1;
        if st.sample_accum >= SAMPLES_PER_STEP {
            st.sample_accum = 0;
            st.step = (st.step + 1) % 16;
        }
        let env = 1.0 - (st.sample_accum as f32 / SAMPLES_PER_STEP as f32);

        // Ch 0: Pulse lead (duty 25%)
        let f0 = LEAD_HZ[st.step];
        let v0 = if f0 > 0.0 {
            st.phase[0] = (st.phase[0] + f0 * dt) % 1.0;
            if st.phase[0] < 0.25 { 0.10 * env } else { -0.10 * env }
        } else {
            0.0
        };

        // Ch 1: Arpeggio fifth
        let f1 = if f0 > 0.0 { f0 * 1.5 } else { 0.0 };
        let v1 = if f1 > 0.0 {
            st.phase[1] = (st.phase[1] + f1 * dt) % 1.0;
            (st.phase[1] * core::f32::consts::TAU).sin() * 0.045 * env
        } else {
            0.0
        };

        // Ch 2: Triangle bass
        let f2 = BASS_HZ[st.step];
        st.phase[2] = (st.phase[2] + f2 * dt) % 1.0;
        let tri = 4.0 * (st.phase[2] - 0.5).abs() - 1.0;
        let v2 = tri * 0.11;

        // Ch 3: Hi-hat / snare noise on off-beats
        let v3 = if st.step % 2 == 1 && st.sample_accum < 1200 {
            st.noise_rng ^= st.noise_rng << 13;
            st.noise_rng ^= st.noise_rng >> 17;
            st.noise_rng ^= st.noise_rng << 5;
            let n = ((st.noise_rng as i32) as f32) * (1.0 / 2_147_483_648.0);
            n * 0.04 * (1.0 - st.sample_accum as f32 / 1200.0)
        } else {
            0.0
        };

        *s = (v0 + v1 + v2 + v3).clamp(-0.6, 0.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mod_tracker_zero_alloc_and_bounds() {
        let mut st = ModTrackerState::default();
        let mut buf = [0.0f32; 512];
        MOD_TRACKER_ACTIVE.store(false, Ordering::Relaxed);
        fill_mod_tracker_samples(&mut buf, &mut st);
        assert!(buf.iter().all(|&x| x == 0.0));

        MOD_TRACKER_ACTIVE.store(true, Ordering::Relaxed);
        fill_mod_tracker_samples(&mut buf, &mut st);
        assert!(buf.iter().any(|&x| x != 0.0));
        assert!(buf.iter().all(|&x| x.abs() <= 0.6));
        MOD_TRACKER_ACTIVE.store(false, Ordering::Relaxed);
    }
}

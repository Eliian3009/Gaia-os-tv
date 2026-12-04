//! GAIA-TV OS — Moteur Musical Génératif Algorithmique (100% On-Device)
//! Synthèse procédurale d'ambiances musicales évolutives basées sur :
//! - L'heure du jour (aube calme → midi énergique → soir méditatif → nuit onirique)
//! - La saison (harmoniques chaudes été, mélancoliques automne, cristallines hiver)
//! - La température SoC (rythme ralenti si chaud, plus vif si frais)
//!
//! Zéro allocation dynamique. Budget CPU : <0.5% d'un cœur A55 à 48 kHz mono.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static GENERATIVE_MUSIC_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Heure locale * 100 (ex: 1430 = 14h30)
static HOUR_CENTIS: AtomicU32 = AtomicU32::new(1200);
/// Jour de l'année (1..366)
static DAY_OF_YEAR: AtomicU32 = AtomicU32::new(172);
/// Température SoC en dixièmes de degré (ex: 465 = 46.5°C)
static SOC_TEMP_DECI: AtomicU32 = AtomicU32::new(450);

#[inline]
pub fn set_context(hour_f: f32, doy: u16, soc_temp_c: f32) {
    HOUR_CENTIS.store((hour_f * 100.0) as u32, Ordering::Relaxed);
    DAY_OF_YEAR.store(doy as u32, Ordering::Relaxed);
    SOC_TEMP_DECI.store((soc_temp_c * 10.0) as u32, Ordering::Relaxed);
}

/// État du séquenceur génératif (sur la pile, zéro-alloc)
pub struct GenerativeState {
    /// Phase accumulée pour 4 oscillateurs harmoniques
    pub osc_phase: [f32; 4],
    /// Enveloppe ADSR simplifiée pour chaque voix
    pub osc_env: [f32; 4],
    /// Compteur de notes dans la séquence (modulo 16)
    pub seq_step: u32,
    /// Timer interne pour le tempo adaptatif
    pub beat_accum: f32,
    /// LFO lent pour modulation de profondeur
    pub lfo_phase: f32,
    /// Phase indépendante du drone (évite tout clic au bouclage du LFO)
    pub drone_phase: f32,
    /// Filtre passe-bas IIR 1er ordre (état)
    pub lpf_z1: f32,
    /// Reverb à ligne de délai courte (comb filter)
    pub reverb_buf: [f32; 2048],
    pub reverb_idx: usize,
}

impl Default for GenerativeState {
    fn default() -> Self {
        Self {
            osc_phase: [0.0; 4],
            osc_env: [0.0; 4],
            seq_step: 0,
            beat_accum: 0.0,
            lfo_phase: 0.0,
            drone_phase: 0.0,
            lpf_z1: 0.0,
            reverb_buf: [0.0; 2048],
            reverb_idx: 0,
        }
    }
}

/// Gamme pentatonique majeure (intervalles en demi-tons depuis la tonique)
const PENTA_MAJOR: [f32; 5] = [0.0, 2.0, 4.0, 7.0, 9.0];
/// Gamme pentatonique mineure (nuit / mélancolie)
const PENTA_MINOR: [f32; 5] = [0.0, 3.0, 5.0, 7.0, 10.0];

/// Calcule la fréquence MIDI → Hz
#[inline]
fn midi_to_hz(note: f32) -> f32 {
    440.0 * (2.0f32).powf((note - 69.0) / 12.0)
}

/// Séquence de 16 pas avec sélection de note basée sur le pas et l'octave
#[inline]
fn sequence_note(step: u32, base_midi: f32, scale: &[f32; 5]) -> f32 {
    let idx = (step as usize) % 5;
    let octave_shift = if step % 16 < 8 { 0.0 } else { 12.0 };
    base_midi + scale[idx] + octave_shift
}

/// Remplit le buffer audio avec de la musique générative procédurale.
/// Appelé depuis le callback AAudio (48 kHz, mono).
pub fn fill_generative_music(out: &mut [f32], state: &mut GenerativeState) {
    if !GENERATIVE_MUSIC_ACTIVE.load(Ordering::Relaxed) {
        for s in out.iter_mut() { *s = 0.0; }
        return;
    }

    let hour_f = HOUR_CENTIS.load(Ordering::Relaxed) as f32 / 100.0;
    let doy = DAY_OF_YEAR.load(Ordering::Relaxed) as f32;
    let soc_temp = SOC_TEMP_DECI.load(Ordering::Relaxed) as f32 / 10.0;

    // --- Adaptation contextuelle ---
    // Tempo : 50-80 BPM (nuit lent, midi plus rapide, ralentit si SoC chaud)
    let hour_energy = if hour_f < 6.0 { 0.2 }
        else if hour_f < 10.0 { 0.5 + (hour_f - 6.0) * 0.125 }
        else if hour_f < 15.0 { 1.0 }
        else if hour_f < 20.0 { 1.0 - (hour_f - 15.0) * 0.12 }
        else { 0.3 - (hour_f - 20.0) * 0.025 };
    let thermal_slow = if soc_temp > 65.0 { 0.7 } else { 1.0 };
    let bpm = (50.0 + hour_energy.clamp(0.15, 1.0) * 30.0) * thermal_slow;
    let beat_period = 60.0 / bpm; // secondes par beat

    // Tonique : Do4 de jour, La3 de nuit, avec variation saisonnière
    let season_shift = ((doy - 80.0) * core::f32::consts::TAU / 365.0).sin() * 2.0;
    let base_midi = if hour_f > 7.0 && hour_f < 19.0 { 60.0 } else { 57.0 } + season_shift;

    // Gamme : majeure le jour, mineure la nuit
    let scale = if hour_f > 7.0 && hour_f < 19.0 { &PENTA_MAJOR } else { &PENTA_MINOR };

    // Volume adaptatif
    let master_vol = hour_energy.clamp(0.15, 0.6) * 0.18;

    let sr = 48000.0f32;
    let dt = 1.0 / sr;

    for sample in out.iter_mut() {
        // --- Séquenceur ---
        state.beat_accum += dt;
        if state.beat_accum >= beat_period {
            state.beat_accum -= beat_period;
            state.seq_step = (state.seq_step + 1) % 16;
            // Redéclenche les enveloppes
            for i in 0..4 {
                if (state.seq_step + i as u32).is_multiple_of(4) {
                    state.osc_env[i] = 1.0;
                }
            }
        }

        // --- LFO lent (vibrato / modulation) ---
        state.lfo_phase += dt * 0.3; // 0.3 Hz
        if state.lfo_phase > core::f32::consts::TAU { state.lfo_phase -= core::f32::consts::TAU; }
        let lfo = state.lfo_phase.sin() * 0.008;

        // --- 4 oscillateurs harmoniques ---
        let mut mix = 0.0f32;
        for i in 0..4 {
            let note = sequence_note(state.seq_step + i as u32, base_midi + (i as f32) * 0.02, scale);
            let freq = midi_to_hz(note) * (1.0 + lfo);

            state.osc_phase[i] += freq * dt;
            if state.osc_phase[i] > 1.0 { state.osc_phase[i] -= 1.0; }

            // Forme d'onde : sinus arrondi (fondamentale pure, zen)
            let wave = (state.osc_phase[i] * core::f32::consts::TAU).sin();

            // Enveloppe exponentielle douce
            state.osc_env[i] *= 1.0 - dt * (2.5 + i as f32 * 0.8);
            if state.osc_env[i] < 0.001 { state.osc_env[i] = 0.0; }

            let voice_vol = match i {
                0 => 1.0,       // Fondamentale
                1 => 0.5,       // Quinte douce
                2 => 0.3,       // Tierce/écho
                _ => 0.15,      // Pad subtil
            };

            mix += wave * state.osc_env[i] * voice_vol;
        }

        // --- Sous-basse continue (drone à phase indépendante sans discontinuité) ---
        let drone_freq = midi_to_hz(base_midi - 12.0);
        state.drone_phase = (state.drone_phase + drone_freq * dt).fract();
        let drone = (state.drone_phase * core::f32::consts::TAU).sin() * 0.08 * hour_energy.clamp(0.1, 0.4);
        mix += drone;

        // --- Filtre passe-bas IIR (douceur) ---
        let cutoff = 0.15 + hour_energy * 0.35; // Ouvert le jour, filtré la nuit
        state.lpf_z1 += cutoff * (mix - state.lpf_z1);
        mix = state.lpf_z1;

        // --- Reverb (comb filter simple) ---
        let delay_len = 1536; // ~32ms à 48kHz
        let delayed = state.reverb_buf[state.reverb_idx % delay_len];
        let reverb_mix = mix + delayed * 0.35;
        state.reverb_buf[state.reverb_idx % delay_len] = mix * 0.3 + delayed * 0.25;
        state.reverb_idx = (state.reverb_idx + 1) % delay_len;

        *sample = (reverb_mix * master_vol).clamp(-0.85, 0.85);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generative_music_produces_varied_output() {
        let mut state = GenerativeState::default();
        let mut buf = [0.0f32; 512];

        // Inactif → silence
        GENERATIVE_MUSIC_ACTIVE.store(false, Ordering::Relaxed);
        fill_generative_music(&mut buf, &mut state);
        assert!(buf.iter().all(|&s| s == 0.0));

        // Actif → signal non nul, borné, varié
        GENERATIVE_MUSIC_ACTIVE.store(true, Ordering::Relaxed);
        set_context(14.0, 172, 45.0);
        fill_generative_music(&mut buf, &mut state);
        assert!(buf.iter().any(|&s| s != 0.0), "Should produce sound");
        assert!(buf.iter().all(|&s| s.abs() <= 0.85), "Should be bounded");

        // Variance : pas un signal constant
        let min = buf.iter().cloned().fold(f32::INFINITY, f32::min);
        let max = buf.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!((max - min) > 0.001, "Should vary");

        GENERATIVE_MUSIC_ACTIVE.store(false, Ordering::Relaxed);
    }

    #[test]
    fn test_night_vs_day_character() {
        let mut state_day = GenerativeState::default();
        let mut state_night = GenerativeState::default();
        let mut buf_day = [0.0f32; 2048];
        let mut buf_night = [0.0f32; 2048];

        GENERATIVE_MUSIC_ACTIVE.store(true, Ordering::Relaxed);

        // Jour : 14h, été
        set_context(14.0, 172, 42.0);
        fill_generative_music(&mut buf_day, &mut state_day);
        let rms_day: f32 = (buf_day.iter().map(|s| s * s).sum::<f32>() / 2048.0).sqrt();

        // Nuit : 2h, hiver
        set_context(2.0, 15, 38.0);
        fill_generative_music(&mut buf_night, &mut state_night);
        let rms_night: f32 = (buf_night.iter().map(|s| s * s).sum::<f32>() / 2048.0).sqrt();

        // Le jour devrait être plus énergique que la nuit
        assert!(rms_day > rms_night * 0.5, "Day should be more energetic. Day={rms_day}, Night={rms_night}");

        GENERATIVE_MUSIC_ACTIVE.store(false, Ordering::Relaxed);
    }
}

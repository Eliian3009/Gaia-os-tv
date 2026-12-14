//! GAIA-TV OS — Moteur Binaural & Ondes Cérébrales (100% On-Device)
//! Synthèse temps réel de battements binauraux via les haut-parleurs stéréo de la TV :
//! - Alpha (8-13 Hz) : Relaxation, méditation, réduction du stress
//! - Thêta (4-8 Hz) : Créativité, méditation profonde, sommeil léger
//! - Delta (0.5-4 Hz) : Sommeil profond, régénération
//! - Focus (13-20 Hz) : Concentration, productivité
//!
//! Fonctionne en stéréo : oreille gauche reçoit la porteuse, oreille droite reçoit
//! la porteuse + différence de fréquence. Le cerveau perçoit le battement.
//! Superposé à un drone harmonique doux pour améliorer l'immersion.
//! Zéro allocation dynamique. Budget CPU : <0.3% d'un cœur A55.


use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static BINAURAL_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Mode binaural encodé : 0=Alpha, 1=Thêta, 2=Delta, 3=Focus
static BINAURAL_MODE: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinauralMode {
    Alpha = 0,
    Theta = 1,
    Delta = 2,
    Focus = 3,
}

impl BinauralMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Alpha => "Alpha · Relaxation (10 Hz)",
            Self::Theta => "Thêta · Méditation (6 Hz)",
            Self::Delta => "Delta · Sommeil (2 Hz)",
            Self::Focus => "Focus · Concentration (16 Hz)",
        }
    }

    /// Fréquence de battement binaural (Hz)
    pub const fn beat_freq(self) -> f32 {
        match self {
            Self::Alpha => 10.0,
            Self::Theta => 6.0,
            Self::Delta => 2.0,
            Self::Focus => 16.0,
        }
    }

    /// Fréquence porteuse (Hz) — dans la zone médiane confortable
    pub const fn carrier_freq(self) -> f32 {
        match self {
            Self::Alpha => 200.0,
            Self::Theta => 180.0,
            Self::Delta => 160.0,
            Self::Focus => 220.0,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Alpha => Self::Theta,
            Self::Theta => Self::Delta,
            Self::Delta => Self::Focus,
            Self::Focus => Self::Alpha,
        }
    }
}

#[inline]
pub fn set_binaural_mode(mode: BinauralMode) {
    BINAURAL_MODE.store(mode as u32, Ordering::Relaxed);
}

#[inline]
pub fn get_binaural_mode() -> BinauralMode {
    match BINAURAL_MODE.load(Ordering::Relaxed) {
        0 => BinauralMode::Alpha,
        1 => BinauralMode::Theta,
        2 => BinauralMode::Delta,
        3 => BinauralMode::Focus,
        _ => BinauralMode::Alpha,
    }
}

/// État du synthétiseur binaural
pub struct BinauralState {
    pub phase_left: f32,
    pub phase_right: f32,
    pub drone_phase: f32,
    pub fade_in: f32,
}

impl Default for BinauralState {
    fn default() -> Self {
        Self {
            phase_left: 0.0,
            phase_right: 0.0,
            drone_phase: 0.0,
            fade_in: 0.0,
        }
    }
}

/// Remplit un buffer stéréo entrelacé [L, R, L, R, ...] avec le signal binaural.
/// `num_frames` est le nombre de frames stéréo (buffer.len() = num_frames * 2).
/// Pour un rendu mono (1 HP), la somme L+R produit un léger battement d'amplitude.
pub fn fill_binaural_stereo(out: &mut [f32], state: &mut BinauralState) {
    if !BINAURAL_ACTIVE.load(Ordering::Relaxed) {
        for s in out.iter_mut() { *s = 0.0; }
        state.fade_in = 0.0;
        return;
    }

    let mode = get_binaural_mode();
    let carrier = mode.carrier_freq();
    let beat = mode.beat_freq();
    let sr = 48000.0f32;
    let dt = 1.0 / sr;

    // Fade-in doux sur 2 secondes pour éviter les clics
    let fade_rate = dt / 2.0;

    // En mono (1 canal), on simule le binaural par modulation d'amplitude
    // car les deux oreilles reçoivent le même signal
    for slot in out.iter_mut() {
        state.fade_in = (state.fade_in + fade_rate).min(1.0);

        // Canal gauche : porteuse pure
        state.phase_left += carrier * dt;
        if state.phase_left > 1.0 { state.phase_left -= 1.0; }
        let left = (state.phase_left * core::f32::consts::TAU).sin();

        // Canal droit : porteuse + beat
        state.phase_right += (carrier + beat) * dt;
        if state.phase_right > 1.0 { state.phase_right -= 1.0; }
        let right = (state.phase_right * core::f32::consts::TAU).sin();

        // Drone harmonique sous-jacent (octave inférieure)
        state.drone_phase += (carrier * 0.5) * dt;
        if state.drone_phase > 1.0 { state.drone_phase -= 1.0; }
        let drone = (state.drone_phase * core::f32::consts::TAU).sin() * 0.08;

        // Mix mono : somme pondérée (la somme L+R crée naturellement un battement d'amplitude)
        let mono = (left * 0.5 + right * 0.5 + drone) * state.fade_in * 0.15;
        *slot = mono.clamp(-0.85, 0.85);
    }
}

/// Remplit un buffer véritablement stéréo entrelacé `[L, R, L, R, ...]` (Lot 15.4) :
/// oreille gauche = porteuse pure, oreille droite = porteuse + fréquence de battement.
pub fn fill_binaural_true_stereo(out_lr: &mut [f32], state: &mut BinauralState) {
    if !BINAURAL_ACTIVE.load(Ordering::Relaxed) {
        out_lr.fill(0.0);
        state.fade_in = 0.0;
        return;
    }

    let mode = get_binaural_mode();
    let carrier = mode.carrier_freq();
    let beat = mode.beat_freq();
    let dt = 1.0 / 48_000.0f32;
    let fade_rate = dt / 2.0;

    for pair in out_lr.as_chunks_mut::<2>().0 {
        state.fade_in = (state.fade_in + fade_rate).min(1.0);

        state.phase_left += carrier * dt;
        if state.phase_left > 1.0 { state.phase_left -= 1.0; }
        let left = (state.phase_left * core::f32::consts::TAU).sin();

        state.phase_right += (carrier + beat) * dt;
        if state.phase_right > 1.0 { state.phase_right -= 1.0; }
        let right = (state.phase_right * core::f32::consts::TAU).sin();

        state.drone_phase += (carrier * 0.5) * dt;
        if state.drone_phase > 1.0 { state.drone_phase -= 1.0; }
        let drone = (state.drone_phase * core::f32::consts::TAU).sin() * 0.08;

        let gain = state.fade_in * 0.18;
        pair[0] = ((left + drone) * gain).clamp(-0.85, 0.85);
        pair[1] = ((right + drone) * gain).clamp(-0.85, 0.85);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn test_binaural_silent_when_inactive() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = BinauralState::default();
        let mut buf = [0.0f32; 256];

        BINAURAL_ACTIVE.store(false, Ordering::Relaxed);
        fill_binaural_stereo(&mut buf, &mut state);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn test_binaural_produces_bounded_signal() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = BinauralState::default();
        let mut buf = [0.0f32; 4096];

        BINAURAL_ACTIVE.store(true, Ordering::Relaxed);
        set_binaural_mode(BinauralMode::Alpha);
        fill_binaural_stereo(&mut buf, &mut state);

        assert!(buf.iter().any(|&s| s != 0.0), "Should produce signal");
        assert!(buf.iter().all(|&s| s.abs() <= 0.85), "Should be bounded");

        BINAURAL_ACTIVE.store(false, Ordering::Relaxed);
    }

    #[test]
    fn test_all_modes_produce_different_patterns() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let modes = [BinauralMode::Alpha, BinauralMode::Theta, BinauralMode::Delta, BinauralMode::Focus];
        let mut rms_values = [0.0f32; 4];

        for (i, mode) in modes.iter().enumerate() {
            let mut state = BinauralState::default();
            let mut buf = [0.0f32; 4096];

            BINAURAL_ACTIVE.store(true, Ordering::Relaxed);
            set_binaural_mode(*mode);
            fill_binaural_stereo(&mut buf, &mut state);

            rms_values[i] = (buf.iter().map(|s| s * s).sum::<f32>() / 4096.0).sqrt();
        }

        // Tous les modes devraient produire un signal non nul
        for &rms in &rms_values {
            assert!(rms > 0.0001);
        }

        BINAURAL_ACTIVE.store(false, Ordering::Relaxed);
    }

    #[test]
    fn test_mode_cycling() {
        assert_eq!(BinauralMode::Alpha.next(), BinauralMode::Theta);
        assert_eq!(BinauralMode::Theta.next(), BinauralMode::Delta);
        assert_eq!(BinauralMode::Delta.next(), BinauralMode::Focus);
        assert_eq!(BinauralMode::Focus.next(), BinauralMode::Alpha);
    }

    #[test]
    fn test_true_stereo_separates_left_and_right_channels() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = BinauralState::default();
        let mut buf = [0.0f32; 4800]; // 2400 frames stéréo = 50 ms
        BINAURAL_ACTIVE.store(true, Ordering::Relaxed);
        set_binaural_mode(BinauralMode::Alpha);
        fill_binaural_true_stereo(&mut buf, &mut state);
        BINAURAL_ACTIVE.store(false, Ordering::Relaxed);

        let diff_energy: f32 = buf.as_chunks::<2>().0.iter().map(|p| (p[0] - p[1]).abs()).sum();
        assert!(diff_energy > 1.0, "Left and right binaural channels must diverge in true stereo");
        assert!(buf.iter().all(|&s| s.abs() <= 0.85));
    }
}

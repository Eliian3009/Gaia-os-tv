//! GAIA-TV OS — Normalisation Audio EBU R128 / ITU-R BS.1770-4 (48 kHz, 0 alloc, Lot 15.4)
//! - Filtre K-weighting à 2 étages biquad (pré-filtre plateau +4 dB + passe-haut 38 Hz)
//! - Mesure momentanée LUFS + gain doux vers cible `-16.0 LUFS`
//! - Limiteur true-peak `-1.0 dBFS` (0,89125 linéaire) pour zéro saturation sur HP TV.

/// Cible de sonie salon TV conforme recommandation streaming/TV (-16 LUFS).
pub const TARGET_LOUDNESS_LUFS: f32 = -16.0;
/// Plafond crête `-1.0 dBFS` en amplitude linéaire (`10^(-1/20)`).
pub const TRUE_PEAK_CEILING: f32 = 0.891_251;

#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    /// Étage 1 ITU-R BS.1770-4 à 48 kHz : filtre plateau acoustique tête (+4 dB).
    const fn k_weight_stage1_48k() -> Self {
        Self {
            b0: 1.535_124_9,
            b1: -2.691_696_2,
            b2: 1.198_392_9,
            a1: -1.690_659_3,
            a2: 0.732_480_8,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Étage 2 ITU-R BS.1770-4 à 48 kHz : filtre passe-haut RLB (~38 Hz).
    const fn k_weight_stage2_48k() -> Self {
        Self {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: -1.990_047_5,
            a2: 0.990_072_25,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

/// Normaliseur stéréo EBU R128 en temps réel (zéro allocation dynamique).
pub struct LoudnessNormalizerR128 {
    s1_l: Biquad,
    s2_l: Biquad,
    s1_r: Biquad,
    s2_r: Biquad,
    mean_square_ema: f32,
    current_gain: f32,
    target_lufs: f32,
}

impl Default for LoudnessNormalizerR128 {
    fn default() -> Self {
        Self::new(TARGET_LOUDNESS_LUFS)
    }
}

impl LoudnessNormalizerR128 {
    pub const fn new(target_lufs: f32) -> Self {
        Self {
            s1_l: Biquad::k_weight_stage1_48k(),
            s2_l: Biquad::k_weight_stage2_48k(),
            s1_r: Biquad::k_weight_stage1_48k(),
            s2_r: Biquad::k_weight_stage2_48k(),
            mean_square_ema: 0.0,
            current_gain: 1.0,
            target_lufs,
        }
    }

    /// Retourne la sonie momentanée estimée en LUFS (`-0.691 + 10 * log10(sum_mean_sq)`).
    pub fn momentary_lufs(&self) -> f32 {
        let ms = self.mean_square_ema.max(1e-10);
        -0.691 + 10.0 * ms.log10()
    }

    pub fn current_gain(&self) -> f32 {
        self.current_gain
    }

    /// Traite un tampon stéréo entrelacé `[L, R, L, R, ...]` à 48 kHz en place.
    pub fn process_stereo_interleaved(&mut self, buf: &mut [f32]) {
        // Constante de temps ~400 ms à 48 kHz (alpha = 1 / 19200)
        const EMA_ALPHA: f32 = 1.0 / 19200.0;
        const GAIN_SMOOTH: f32 = 0.0005;

        for pair in buf.as_chunks_mut::<2>().0 {
            let xl = pair[0];
            let xr = pair[1];
            let kl = self.s2_l.process(self.s1_l.process(xl));
            let kr = self.s2_r.process(self.s1_r.process(xr));
            let energy = kl * kl + kr * kr;
            self.mean_square_ema += (energy - self.mean_square_ema) * EMA_ALPHA;

            let lufs = self.momentary_lufs();
            // Gate de silence sous -60 LUFS pour ne jamais amplifier le bruit de fond
            let desired_gain = if lufs > -60.0 {
                let db_delta = (self.target_lufs - lufs).clamp(-18.0, 12.0);
                10.0f32.powf(db_delta / 20.0)
            } else {
                1.0
            };
            self.current_gain += (desired_gain - self.current_gain) * GAIN_SMOOTH;

            let mut yl = xl * self.current_gain;
            let mut yr = xr * self.current_gain;
            // Limiteur doux true-peak -1.0 dBFS
            let peak = yl.abs().max(yr.abs());
            if peak > TRUE_PEAK_CEILING {
                let scale = TRUE_PEAK_CEILING / peak;
                yl *= scale;
                yr *= scale;
            }
            pair[0] = yl;
            pair[1] = yr;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r128_attenuates_loud_signal_and_enforces_true_peak_ceiling() {
        let mut norm = LoudnessNormalizerR128::default();
        let mut buf = vec![0.0f32; 48_000 * 2]; // 1 seconde stéréo @ 48 kHz
        for i in 0..48_000 {
            let s = (2.0 * core::f32::consts::PI * 1000.0 * (i as f32) / 48_000.0).sin() * 0.95;
            buf[i * 2] = s;
            buf[i * 2 + 1] = s;
        }
        norm.process_stereo_interleaved(&mut buf);
        assert!(norm.current_gain() < 0.7, "expected attenuation on loud -0.5 dBFS sine, got {}", norm.current_gain());
        assert!(
            buf.iter().all(|&v| v.abs() <= TRUE_PEAK_CEILING + 1e-4),
            "true-peak ceiling -1 dBFS must never be exceeded"
        );
    }

    #[test]
    fn r128_does_not_boost_silence_below_gate() {
        let mut norm = LoudnessNormalizerR128::default();
        let mut silent = vec![0.0f32; 48_000 * 2];
        norm.process_stereo_interleaved(&mut silent);
        assert!(norm.current_gain() <= 1.05);
        assert!(silent.iter().all(|&s| s == 0.0));
    }
}

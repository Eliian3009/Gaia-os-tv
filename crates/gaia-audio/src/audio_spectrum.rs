//! GAIA-TV OS — Analyseur Spectre Audio 32 Bandes Temps Réel (#29, 0-Alloc)
//! Calcule l'énergie de 32 bandes de fréquences (ou sous-bandes temporelles + enveloppe)
//! directement depuis le flux PCM 48 kHz dans `audio.rs` vers `[AtomicU32; 32]`.
//! Rendu à 60 FPS en 1 seul draw call Liquid Glass dans `renderer.rs`.


use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static SPECTRUM_ACTIVE: AtomicBool = AtomicBool::new(false);
static BANDS_MILLI: [AtomicU32; 32] = [
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
];

/// Met à jour les 32 bandes sans allocation depuis un buffer PCM mono via un banc de 16 filtres Goertzel (60 Hz → 12 kHz).
pub fn push_audio_spectrum_samples(samples: &[f32]) {
    if !SPECTRUM_ACTIVE.load(Ordering::Relaxed) || samples.is_empty() {
        return;
    }

    // 16 fréquences logarithmiques (60 Hz .. 12 kHz) à 48 kHz, interpolées vers 32 bandes
    const FREQS_HZ: [f32; 16] = [
        60.0, 90.0, 130.0, 190.0, 270.0, 380.0, 540.0, 760.0,
        1080.0, 1520.0, 2150.0, 3040.0, 4300.0, 6080.0, 8600.0, 12000.0,
    ];
    let n = samples.len().min(512);
    let inv_n = 1.0 / n as f32;
    let mut mag16 = [0.0f32; 16];

    for (k, &freq) in FREQS_HZ.iter().enumerate() {
        let omega = core::f32::consts::TAU * freq / 48_000.0;
        let coeff = 2.0 * omega.cos();
        let mut s1 = 0.0f32;
        let mut s2 = 0.0f32;
        for &x in &samples[..n] {
            let s0 = x + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
        let rms = (power.sqrt() * inv_n * 2.0) * 3.8;
        mag16[k] = rms.clamp(0.0, 1.0);
    }

    for (b, slot) in BANDS_MILLI.iter().enumerate() {
        let k0 = b / 2;
        let k1 = (k0 + 1).min(15);
        let norm = if b % 2 == 0 { mag16[k0] } else { (mag16[k0] + mag16[k1]) * 0.5 };
        let prev_m = slot.load(Ordering::Relaxed) as f32 / 1000.0;
        let smoothed = prev_m * 0.68 + norm * 0.32;
        slot.store((smoothed * 1000.0) as u32, Ordering::Relaxed);
    }
}

/// Lit les 32 niveaux normalisés `[0.0 .. 1.0]` pour le rendu GPU 60 FPS.
#[inline]
pub fn read_spectrum_bands(out: &mut [f32; 32]) {
    for i in 0..32 {
        out[i] = (BANDS_MILLI[i].load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.0, 1.0);
    }
}

/// Désentrelace un buffer stéréo `[L0,R0,...]`, applique `gain` et la fenêtre de Hann (SIMD NEON sur ARMv7, scalaire sinon).
pub fn downmix_window(stereo_in: &[f32], hann_win: &[f32], mono_out: &mut [f32], gain: f32) {
    let n = mono_out.len().min(hann_win.len()).min(stereo_in.len() / 2);
    #[cfg(all(target_arch = "arm", target_feature = "neon"))]
    // SAFETY: bloc NEON protégé par cfg(target_feature = "neon") et tranches bornées >= 4 f32.
    unsafe {
        use core::arch::arm::*;
        let v_half_gain = vdupq_n_f32(gain * 0.5);
        let mut i = 0;
        while i + 4 <= n {
            let lr = vld2q_f32(stereo_in.as_ptr().add(i * 2));
            let w = vld1q_f32(hann_win.as_ptr().add(i));
            let mono = vmulq_f32(vaddq_f32(lr.0, lr.1), v_half_gain);
            vst1q_f32(mono_out.as_mut_ptr().add(i), vmulq_f32(mono, w));
            i += 4;
        }
        while i < n {
            mono_out[i] = (stereo_in[i * 2] + stereo_in[i * 2 + 1]) * 0.5 * gain * hann_win[i];
            i += 1;
        }
        return;
    }
    #[cfg(not(all(target_arch = "arm", target_feature = "neon")))]
    for i in 0..n {
        mono_out[i] = (stereo_in[i * 2] + stereo_in[i * 2 + 1]) * 0.5 * gain * hann_win[i];
    }
}

/// Calcule `re^2 + im^2` par paquets de 4 bins FFT (SIMD NEON sur ARMv7, scalaire sinon).
pub fn fft_mag_sq(re: &[f32], im: &[f32], mag_sq: &mut [f32]) {
    let n = mag_sq.len().min(re.len()).min(im.len());
    #[cfg(all(target_arch = "arm", target_feature = "neon"))]
    // SAFETY: bloc NEON protégé par cfg(target_feature = "neon") et tranches bornées >= 4 f32.
    unsafe {
        use core::arch::arm::*;
        let mut i = 0;
        while i + 4 <= n {
            let vr = vld1q_f32(re.as_ptr().add(i));
            let vi = vld1q_f32(im.as_ptr().add(i));
            let sq = vmlaq_f32(vmulq_f32(vr, vr), vi, vi);
            vst1q_f32(mag_sq.as_mut_ptr().add(i), sq);
            i += 4;
        }
        while i < n {
            mag_sq[i] = re[i] * re[i] + im[i] * im[i];
            i += 1;
        }
        return;
    }
    #[cfg(not(all(target_arch = "arm", target_feature = "neon")))]
    for i in 0..n {
        mag_sq[i] = re[i] * re[i] + im[i] * im[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spectrum_bands_update_and_bounds() {
        SPECTRUM_ACTIVE.store(true, Ordering::Relaxed);
        let mut pcm = [0.0f32; 512];
        for (i, s) in pcm.iter_mut().enumerate() {
            *s = ((i as f32) * 0.15).sin() * 0.5;
        }
        push_audio_spectrum_samples(&pcm);
        let mut bands = [0.0f32; 32];
        read_spectrum_bands(&mut bands);
        assert!(bands.iter().any(|&v| v > 0.01));
        assert!(bands.iter().all(|&v| v >= 0.0 && v <= 1.0));
        SPECTRUM_ACTIVE.store(false, Ordering::Relaxed);

        let stereo = [1.0f32, 0.0, 0.5, 0.5, -1.0, 1.0, 0.25, 0.75];
        let win = [1.0f32; 4];
        let mut mono = [0.0f32; 4];
        downmix_window(&stereo, &win, &mut mono, 1.0);
        assert!((mono[0] - 0.5).abs() < 1e-5);
        assert!((mono[2] - 0.0).abs() < 1e-5);

        let re = [3.0f32, 0.0, 1.0, 2.0];
        let im = [4.0f32, 5.0, 1.0, 0.0];
        let mut sq = [0.0f32; 4];
        fft_mag_sq(&re, &im, &mut sq);
        assert_eq!(sq, [25.0, 25.0, 2.0, 4.0]);
    }
}

//! GAIA-TV OS — Analyseur Spectre Audio 32 Bandes Temps Réel (#29, 0-Alloc)
//! Calcule l'énergie de 32 bandes de fréquences (ou sous-bandes temporelles + enveloppe)
//! directement depuis le flux PCM 48 kHz dans `audio.rs` vers `[AtomicU32; 32]`.
//! Rendu à 60 FPS en 1 seul draw call Liquid Glass dans `renderer.rs`.

#![allow(dead_code)]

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

/// Met à jour les 32 bandes sans allocation depuis un buffer PCM mono.
/// Utilise un banc de filtres légers (différences finies + sous-échantillonnage) à coût quasi nul.
pub fn push_audio_spectrum_samples(samples: &[f32]) {
    if !SPECTRUM_ACTIVE.load(Ordering::Relaxed) || samples.is_empty() {
        return;
    }

    let step = (samples.len() / 32).max(1);
    let mut prev = 0.0f32;
    let mut lp = 0.0f32;

    for b in 0..32 {
        let start = (b * step).min(samples.len() - 1);
        let end = ((b + 1) * step).min(samples.len());
        let mut acc = 0.0f32;
        let mut count = 0u32;

        for &s in &samples[start..end] {
            lp += 0.15 * (s - lp);
            let hp = s - prev;
            prev = s;
            // Pondère graves → aigus selon l'index de bande
            let weight = if b < 10 { lp.abs() * 2.2 } else if b < 22 { s.abs() * 1.6 } else { hp.abs() * 1.9 };
            acc += weight;
            count += 1;
        }

        let avg = if count > 0 { acc / count as f32 } else { 0.0 };
        let norm = (avg * 4.5).clamp(0.0, 1.0);
        let prev_m = BANDS_MILLI[b].load(Ordering::Relaxed) as f32 / 1000.0;
        let smoothed = prev_m * 0.72 + norm * 0.28;
        BANDS_MILLI[b].store((smoothed * 1000.0) as u32, Ordering::Relaxed);
    }
}

/// Lit les 32 niveaux normalisés `[0.0 .. 1.0]` pour le rendu GPU 60 FPS.
#[inline]
pub fn read_spectrum_bands(out: &mut [f32; 32]) {
    for i in 0..32 {
        out[i] = (BANDS_MILLI[i].load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.0, 1.0);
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
    }
}

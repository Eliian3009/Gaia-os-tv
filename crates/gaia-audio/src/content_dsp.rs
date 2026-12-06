//! GAIA-TV OS — S5.2 Détection de Silence & S5.3 EQ Automatique par Contenu
//! 0 allocation dans le chemin audio 48 kHz.

#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentEqProfile {
    Standard = 0,
    Cinema = 1,
    Speech = 2,
    Retro8Bit = 3,
}

impl ContentEqProfile {
    pub fn from_hint(hint: &str) -> Self {
        let lower = hint.to_ascii_lowercase();
        if lower.ends_with(".nes")
            || lower.ends_with(".sfc")
            || lower.ends_with(".gba")
            || lower.ends_with(".wad")
            || lower.contains("retroarch")
        {
            Self::Retro8Bit
        } else if lower.contains("podcast") || lower.contains("news") || lower.contains("radio") {
            Self::Speech
        } else if lower.ends_with(".mkv")
            || lower.ends_with(".mp4")
            || lower.contains("netflix")
            || lower.contains("jellyfin")
            || lower.contains("kodi")
        {
            Self::Cinema
        } else {
            Self::Standard
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard TV",
            Self::Cinema => "Cinéma (V-Bass)",
            Self::Speech => "Parole (Médiums)",
            Self::Retro8Bit => "Rétro 8-Bit (Passe-bas)",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SilenceDetector {
    threshold: f32,
    silent_samples: u64,
    trigger_samples: u64,
}

impl SilenceDetector {
    pub const fn new(threshold: f32, timeout_secs: u64, sample_rate: u64) -> Self {
        Self {
            threshold,
            silent_samples: 0,
            trigger_samples: timeout_secs.saturating_mul(sample_rate),
        }
    }

    /// Retourne `true` si le silence dépasse `timeout_secs`.
    pub fn process(&mut self, samples: &[f32]) -> bool {
        let mut peak = 0.0f32;
        for &s in samples {
            let a = s.abs();
            if a > peak {
                peak = a;
            }
        }
        if peak < self.threshold {
            self.silent_samples = self.silent_samples.saturating_add(samples.len() as u64);
        } else {
            self.silent_samples = 0;
        }
        self.trigger_samples > 0 && self.silent_samples >= self.trigger_samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_eq_detects_retro_cinema_and_speech() {
        assert_eq!(ContentEqProfile::from_hint("com.netflix.ninja"), ContentEqProfile::Cinema);
        assert_eq!(ContentEqProfile::from_hint("DOOM.WAD"), ContentEqProfile::Retro8Bit);
        assert_eq!(ContentEqProfile::from_hint("podcast_stream"), ContentEqProfile::Speech);
    }

    #[test]
    fn silence_detector_triggers_only_after_timeout() {
        let mut sd = SilenceDetector::new(0.005, 1, 100);
        assert!(!sd.process(&[0.0; 50]));
        assert!(sd.process(&[0.0; 60]));
        assert!(!sd.process(&[0.5; 10]));
    }
}

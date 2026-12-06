//! GAIA-TV OS — Console Développeur (Konami Code D-Pad)
//! 0 allocation dynamique : tampon circulaire fixe de 8 touches + AtomicBool global.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};

pub static DEV_CONSOLE_OPEN: AtomicBool = AtomicBool::new(false);

/// Séquence Konami D-Pad Android : Haut, Haut, Bas, Bas, Gauche, Droite, Gauche, Droite
pub const KONAMI_DPAD: [i32; 8] = [19, 19, 20, 20, 21, 22, 21, 22];

#[derive(Clone, Copy, Debug)]
pub struct DevConsoleDetector {
    buf: [i32; 8],
    pos: usize,
}

impl Default for DevConsoleDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl DevConsoleDetector {
    pub const fn new() -> Self {
        Self { buf: [0; 8], pos: 0 }
    }

    /// Enregistre une touche D-Pad (19..=22). Retourne `true` si la séquence Konami vient d'être complétée.
    pub fn push_key(&mut self, key_code: i32) -> bool {
        if !(19..=22).contains(&key_code) {
            return false;
        }
        self.buf[self.pos % 8] = key_code;
        self.pos = self.pos.wrapping_add(1);
        if self.pos < 8 {
            return false;
        }
        let start = self.pos % 8;
        let mut matched = true;
        for (i, &expected) in KONAMI_DPAD.iter().enumerate() {
            if self.buf[(start + i) % 8] != expected {
                matched = false;
                break;
            }
        }
        if matched {
            self.buf = [0; 8];
            self.pos = 0;
            toggle_open();
        }
        matched
    }
}

#[inline]
pub fn is_open() -> bool {
    DEV_CONSOLE_OPEN.load(Ordering::Relaxed)
}

#[inline]
pub fn set_open(open: bool) {
    DEV_CONSOLE_OPEN.store(open, Ordering::Relaxed);
}

#[inline]
pub fn toggle_open() -> bool {
    let prev = DEV_CONSOLE_OPEN.fetch_xor(true, Ordering::Relaxed);
    !prev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn konami_sequence_toggles_console() {
        set_open(false);
        let mut det = DevConsoleDetector::new();
        for &k in &KONAMI_DPAD[..7] {
            assert!(!det.push_key(k));
        }
        assert!(det.push_key(KONAMI_DPAD[7]));
        assert!(is_open());

        // Bruit puis nouvelle séquence pour refermer
        assert!(!det.push_key(19));
        assert!(!det.push_key(21));
        for &k in &KONAMI_DPAD[..7] {
            assert!(!det.push_key(k));
        }
        assert!(det.push_key(KONAMI_DPAD[7]));
        assert!(!is_open());
    }
}

//! GAIA-TV OS — Synthèse Physique Karplus-Strong (Bambou / Corde 0-alloc)
//! Sonification D-Pad accordée sur la gamme pentatonique selon l'heure solaire.

#![allow(dead_code)]

const MAX_DELAY: usize = 512;

#[derive(Clone, Debug)]
pub struct KarplusString {
    buf: [f32; MAX_DELAY],
    len: usize,
    pos: usize,
    prev: f32,
    damping: f32,
    rng: u32,
}

impl Default for KarplusString {
    fn default() -> Self {
        Self::new()
    }
}

impl KarplusString {
    pub const fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY],
            len: 120,
            pos: 0,
            prev: 0.0,
            damping: 0.992,
            rng: 0x9E37_79B9,
        }
    }

    #[inline]
    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0xFFFF) as f32 / 32768.0) - 1.0
    }

    pub fn trigger(&mut self, freq_hz: f32, sample_rate: f32, damping: f32) {
        let period = (sample_rate / freq_hz.max(95.0)).round() as usize;
        self.len = period.clamp(16, MAX_DELAY - 1);
        self.pos = 0;
        self.prev = 0.0;
        self.damping = damping.clamp(0.90, 0.999);
        for i in 0..self.len {
            self.buf[i] = self.next_rand() * 0.45;
        }
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.len < 2 {
            return 0.0;
        }
        let cur = self.buf[self.pos];
        let avg = 0.5 * (cur + self.prev) * self.damping;
        self.prev = cur;
        self.buf[self.pos] = avg;
        self.pos = (self.pos + 1) % self.len;
        cur.clamp(-1.0, 1.0)
    }
}

/// Gamme pentatonique accordée sur le cycle solaire (nuit grave / jour lumineux).
pub fn solar_pentatonic_hz(hour_f: f32, step: usize) -> f32 {
    const NIGHT_SCALE: [f32; 5] = [146.83, 174.61, 196.00, 220.00, 261.63]; // D3 min pent
    const DAY_SCALE: [f32; 5] = [293.66, 329.63, 392.00, 440.00, 523.25];   // G/D maj pent
    let is_day = (6.5..=19.5).contains(&hour_f);
    let scale = if is_day { &DAY_SCALE } else { &NIGHT_SCALE };
    scale[step % scale.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karplus_decays_and_stays_bounded() {
        let mut ks = KarplusString::new();
        ks.trigger(220.0, 48_000.0, 0.98);
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            let s = ks.next_sample().abs();
            assert!(s <= 1.0);
            if s > peak { peak = s; }
        }
        assert!(peak > 0.05);
        // Après 1 seconde à damping 0.98, l'énergie a chuté
        for _ in 0..48_000 {
            let _ = ks.next_sample();
        }
        let mut tail = 0.0f32;
        for _ in 0..512 {
            tail = tail.max(ks.next_sample().abs());
        }
        assert!(tail < peak * 0.25);
    }

    #[test]
    fn solar_pentatonic_varies_day_vs_night() {
        assert!(solar_pentatonic_hz(12.0, 0) > solar_pentatonic_hz(2.0, 0));
    }
}

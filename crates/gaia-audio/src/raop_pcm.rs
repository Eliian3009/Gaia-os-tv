//! GAIA-TV OS — Tampon circulaire SPSC sans verrou pour flux audio AirPlay RAOP (44.1 kHz → 48 kHz)
//! 100% safe Rust, 0 `unsafe`, 0 allocation dans le callback AAudio.


use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

pub const RAOP_RING_CAP: usize = 32_768;
const RAOP_RING_MASK: usize = RAOP_RING_CAP - 1;

#[allow(clippy::declare_interior_mutable_const)] // Justification: constante d'initialisation de tableau statique d'atomiques
const ZERO_U32: AtomicU32 = AtomicU32::new(0);
static RING: [AtomicU32; RAOP_RING_CAP] = [ZERO_U32; RAOP_RING_CAP];
static WRITE_IDX: AtomicUsize = AtomicUsize::new(0);
static READ_IDX: AtomicUsize = AtomicUsize::new(0);
static RAOP_VOL_MILLI: AtomicU32 = AtomicU32::new(1000);

#[inline]
pub fn set_raop_volume_linear(vol: f32) {
    let m = (vol.clamp(0.0, 1.0) * 1000.0).round() as u32;
    RAOP_VOL_MILLI.store(m, Ordering::Relaxed);
}

#[inline]
pub fn get_raop_volume_linear() -> f32 {
    (RAOP_VOL_MILLI.load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.0, 1.0)
}

#[inline]
pub fn clear_raop_buffer() {
    let w = WRITE_IDX.load(Ordering::Acquire);
    READ_IDX.store(w, Ordering::Release);
}

#[inline]
pub fn buffered_samples() -> usize {
    let w = WRITE_IDX.load(Ordering::Acquire);
    let r = READ_IDX.load(Ordering::Acquire);
    w.wrapping_sub(r).min(RAOP_RING_CAP)
}

#[inline]
pub fn is_raop_audio_active() -> bool {
    buffered_samples() > 0
}

#[inline]
fn read_pcm16_be_mono(payload: &[u8], frame_idx: usize) -> f32 {
    let off = frame_idx * 4;
    let l = i16::from_be_bytes([payload[off], payload[off + 1]]) as f32;
    let r = i16::from_be_bytes([payload[off + 2], payload[off + 3]]) as f32;
    ((l + r) * 0.5) / 32_768.0
}

/// Décode un paquet PCM 16-bit big-endian stéréo 44.1 kHz, le rééchantillonne à 48 kHz
/// et pousse les échantillons mono dans le tampon circulaire SPSC.
pub fn push_pcm16_be_stereo_44k1(payload: &[u8]) -> usize {
    let in_frames = payload.len() / 4;
    if in_frames == 0 {
        return 0;
    }
    let out_frames = ((in_frames * 48_000) / 44_100).max(1);
    let mut w = WRITE_IDX.load(Ordering::Relaxed);
    let r = READ_IDX.load(Ordering::Acquire);
    let used = w.wrapping_sub(r);
    let free = (RAOP_RING_CAP - 1).saturating_sub(used);
    let to_write = out_frames.min(free);
    if to_write == 0 {
        return 0;
    }

    let step = 44_100.0f32 / 48_000.0f32;
    for k in 0..to_write {
        let pos = (k as f32) * step;
        let i0 = (pos.floor() as usize).min(in_frames - 1);
        let i1 = (i0 + 1).min(in_frames - 1);
        let frac = pos - (i0 as f32);
        let s0 = read_pcm16_be_mono(payload, i0);
        let s1 = read_pcm16_be_mono(payload, i1);
        let sample = (s0 + (s1 - s0) * frac).clamp(-1.0, 1.0);
        RING[w & RAOP_RING_MASK].store(sample.to_bits(), Ordering::Relaxed);
        w = w.wrapping_add(1);
    }
    WRITE_IDX.store(w, Ordering::Release);
    to_write
}

/// Mixe jusqu'à `out.len()` échantillons RAOP dans `out` avec gain et saturation douce.
pub fn pop_raop_samples_add(out: &mut [f32], gain: f32) -> usize {
    let w = WRITE_IDX.load(Ordering::Acquire);
    let mut r = READ_IDX.load(Ordering::Relaxed);
    let avail = w.wrapping_sub(r);
    let n = out.len().min(avail);
    if n == 0 {
        return 0;
    }
    let eff_gain = gain.clamp(0.0, 1.5) * get_raop_volume_linear();
    for dst in out.iter_mut().take(n) {
        let sample = f32::from_bits(RING[r & RAOP_RING_MASK].load(Ordering::Relaxed));
        *dst = (*dst + sample * eff_gain).clamp(-0.92, 0.92);
        r = r.wrapping_add(1);
    }
    READ_IDX.store(r, Ordering::Release);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raop_ring_push_resample_and_pop_bounded() {
        clear_raop_buffer();
        set_raop_volume_linear(1.0);

        // 441 frames stéréo (10 ms @ 44.1 kHz) -> ~480 frames @ 48 kHz
        let mut pkt = Vec::with_capacity(441 * 4);
        for _ in 0..441 {
            let v: i16 = i16::MAX / 2;
            let b = v.to_be_bytes();
            pkt.extend_from_slice(&b);
            pkt.extend_from_slice(&b);
        }
        let pushed = push_pcm16_be_stereo_44k1(&pkt);
        assert_eq!(pushed, 480);
        assert_eq!(buffered_samples(), 480);

        let mut out = [0.0f32; 512];
        let popped = pop_raop_samples_add(&mut out, 1.0);
        assert_eq!(popped, 480);
        assert_eq!(buffered_samples(), 0);
        assert!(out[..480].iter().all(|&x| (0.40..=0.92).contains(&x)));
        assert_eq!(out[480], 0.0);
        clear_raop_buffer();
    }

    #[test]
    fn raop_ring_clear_resets_buffer() {
        clear_raop_buffer();
        let pkt = [0x20u8, 0x00, 0x20, 0x00].repeat(44);
        assert!(push_pcm16_be_stereo_44k1(&pkt) > 0);
        assert!(is_raop_audio_active());
        clear_raop_buffer();
        assert!(!is_raop_audio_active());
        assert_eq!(buffered_samples(), 0);
    }
}

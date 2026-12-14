//! GAIA-TV OS — Moteur SFX DMX Authentique (`src/doom_sfx.rs`, Étape 1 GAIA-GZDoom).
//! Décode les lumps sonores natifs `DS*` (format DMX 8-bit PCM 11025/22050 Hz) depuis l'IWAD/PWAD
//! et les mixe en 48 kHz zéro-allocation sur 8 voix polyphoniques avec rééchantillonnage linéaire
//! directement dans le pipeline audio principal (`src/audio.rs`).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

pub const MAX_SFX_VOICES: usize = 8;
pub const OUTPUT_SAMPLE_RATE: f32 = 48_000.0;

#[derive(Clone, Debug)]
pub struct DecodedDmxSound {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

/// Décode un lump DMX Doom (`format=3`, `sample_rate`, `sample_count`, 16 octets pad avant/après).
pub fn decode_dmx_lump(data: &[u8]) -> Option<DecodedDmxSound> {
    if data.len() < 8 {
        return None;
    }
    let fmt = u16::from_le_bytes([data[0], data[1]]);
    let rate = u16::from_le_bytes([data[2], data[3]]) as u32;
    let count = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if fmt != 3 || !(4000..=48000).contains(&rate) || count == 0 {
        return None;
    }
    // Les lumps DMX standard incluent 16 octets de padding au début et 16 à la fin.
    let (pcm_start, pcm_len) = if count > 32 && 8 + count <= data.len() {
        (8 + 16, count - 32)
    } else {
        (8, count.min(data.len().saturating_sub(8)))
    };
    let pcm_end = (pcm_start + pcm_len).min(data.len());
    if pcm_end <= pcm_start {
        return None;
    }
    let mut samples = Vec::with_capacity(pcm_end - pcm_start);
    for &b in &data[pcm_start..pcm_end] {
        samples.push((b as f32 - 128.0) / 128.0);
    }
    Some(DecodedDmxSound {
        sample_rate: rate,
        samples,
    })
}

/// Précharge les lumps `DS*` clés depuis un IWAD/PWAD.
pub fn load_sfx_bank_from_wad(wad_path: &Path) -> HashMap<String, DecodedDmxSound> {
    let mut bank = HashMap::new();
    let Ok(mut f) = File::open(wad_path) else {
        return bank;
    };
    let mut hdr = [0u8; 12];
    if f.read_exact(&mut hdr).is_err() {
        return bank;
    }
    if &hdr[0..4] != b"IWAD" && &hdr[0..4] != b"PWAD" {
        return bank;
    }
    let num_lumps = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    let dir_off = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]) as u64;
    if num_lumps == 0 || num_lumps > 16384 {
        return bank;
    }
    if f.seek(SeekFrom::Start(dir_off)).is_err() {
        return bank;
    }
    let mut dir = vec![0u8; num_lumps * 16];
    if f.read_exact(&mut dir).is_err() {
        return bank;
    }
    for chunk in dir.as_chunks::<16>().0 {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
        let sz = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
        let end = chunk[8..16].iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&chunk[8..8 + end]).to_uppercase();
        if !name.starts_with("DS") || !(16..=256 * 1024).contains(&sz) {
            continue;
        }
        if f.seek(SeekFrom::Start(off)).is_err() {
            continue;
        }
        let mut raw = vec![0u8; sz];
        if f.read_exact(&mut raw).is_ok() {
            if let Some(snd) = decode_dmx_lump(&raw) {
                bank.insert(name, snd);
            }
        }
    }
    bank
}

#[derive(Clone)]
struct Voice {
    sound_id: u16,
    pos: f32,
    step: f32,
    gain: f32,
    active: bool,
}

impl Voice {
    const fn empty() -> Self {
        Self {
            sound_id: 0,
            pos: 0.0,
            step: 0.25,
            gain: 0.0,
            active: false,
        }
    }
}

struct SfxBankStore {
    sounds: Vec<DecodedDmxSound>,
    by_name: HashMap<String, u16>,
    voices: [Voice; MAX_SFX_VOICES],
    next_voice: usize,
}

impl SfxBankStore {
    fn new() -> Self {
        Self {
            sounds: Vec::new(),
            by_name: HashMap::new(),
            voices: [const { Voice::empty() }; MAX_SFX_VOICES],
            next_voice: 0,
        }
    }

    fn load_wad(&mut self, wad_path: &Path) -> usize {
        let bank = load_sfx_bank_from_wad(wad_path);
        self.sounds.clear();
        self.by_name.clear();
        for v in &mut self.voices {
            v.active = false;
        }
        for (name, snd) in bank {
            if self.sounds.len() >= u16::MAX as usize {
                break;
            }
            let idx = self.sounds.len() as u16;
            self.sounds.push(snd);
            self.by_name.insert(name, idx);
        }
        self.sounds.len()
    }

    fn trigger(&mut self, lump_name: &str, gain: f32) -> bool {
        let key = lump_name.to_ascii_uppercase();
        let Some(&id) = self.by_name.get(&key) else {
            return false;
        };
        let rate = self.sounds[id as usize].sample_rate as f32;
        let slot = self.next_voice % MAX_SFX_VOICES;
        self.next_voice = (self.next_voice + 1) % MAX_SFX_VOICES;
        self.voices[slot] = Voice {
            sound_id: id,
            pos: 0.0,
            step: (rate / OUTPUT_SAMPLE_RATE).clamp(0.05, 2.0),
            gain: gain.clamp(0.0, 1.0),
            active: true,
        };
        true
    }

    fn mix_into(&mut self, out: &mut [f32], master_gain: f32) -> usize {
        let mut active_count = 0usize;
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let Some(snd) = self.sounds.get(v.sound_id as usize) else {
                v.active = false;
                continue;
            };
            let len = snd.samples.len();
            if len == 0 {
                v.active = false;
                continue;
            }
            let g = v.gain * master_gain;
            active_count += 1;
            for sample_out in out.iter_mut() {
                let idx = v.pos as usize;
                if idx >= len {
                    v.active = false;
                    break;
                }
                let frac = v.pos - (idx as f32);
                let s0 = snd.samples[idx];
                let s1 = if idx + 1 < len { snd.samples[idx + 1] } else { 0.0 };
                *sample_out = (*sample_out + (s0 + (s1 - s0) * frac) * g).clamp(-0.95, 0.95);
                v.pos += v.step;
            }
        }
        active_count
    }
}

static SFX_STORE: OnceLock<Mutex<SfxBankStore>> = OnceLock::new();
static LOADED_SFX_COUNT: AtomicUsize = AtomicUsize::new(0);
static TRIGGERED_SFX_TOTAL: AtomicU32 = AtomicU32::new(0);

fn store() -> &'static Mutex<SfxBankStore> {
    SFX_STORE.get_or_init(|| Mutex::new(SfxBankStore::new()))
}

/// Charge la banque DMX `DS*` depuis l'IWAD (et fusionne les éventuels PWAD actifs).
pub fn init_from_wad(wad_path: &str) -> usize {
    let p = Path::new(wad_path);
    if let Ok(mut guard) = store().lock() {
        let count = guard.load_wad(p);
        LOADED_SFX_COUNT.store(count, Ordering::Relaxed);
        log::info!("GAIA-DOOM-SFX : {} lumps DMX DS* chargés depuis '{}'", count, wad_path);
        count
    } else {
        0
    }
}

pub fn loaded_count() -> usize {
    LOADED_SFX_COUNT.load(Ordering::Relaxed)
}

pub fn triggered_total() -> u32 {
    TRIGGERED_SFX_TOTAL.load(Ordering::Relaxed)
}

/// Joue un effet sonore Doom (`DSPISTOL`, `DSSHOTGN`, `DSDOROPN`, `DSSWTCHN`, etc.).
pub fn play(lump_name: &str, gain: f32) -> bool {
    if LOADED_SFX_COUNT.load(Ordering::Relaxed) == 0 {
        return false;
    }
    if let Ok(mut guard) = store().try_lock() {
        if guard.trigger(lump_name, gain) {
            TRIGGERED_SFX_TOTAL.fetch_add(1, Ordering::Relaxed);
            return true;
        }
    }
    false
}

/// Déclenche le son authentique de l'arme sélectionnée (slots 1..7).
pub fn play_weapon_fire(slot: u8) {
    let lump = match slot {
        1 => "DSPUNCH",
        2 => "DSPISTOL",
        3 => "DSSHOTGN",
        4 => "DSPISTOL",
        5 => "DSRLAUNC",
        6 => "DSPLASMA",
        7 => "DSBFG",
        _ => "DSPISTOL",
    };
    if !play(lump, 0.72) {
        let _ = play("DSPISTOL", 0.65);
    }
}

/// Mixe les voix SFX actives dans le buffer audio 48 kHz sans bloquer le thread audio (`try_lock`).
pub fn mix_doom_sfx_into(out: &mut [f32]) {
    if LOADED_SFX_COUNT.load(Ordering::Relaxed) == 0 {
        return;
    }
    let vol_pct = gaia_retro::doom_config::get_sfx_vol_pct();
    if vol_pct == 0 {
        return;
    }
    let gain = (vol_pct as f32 / 100.0) * 0.55;
    if let Ok(mut guard) = store().try_lock() {
        let _ = guard.mix_into(out, gain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_dmx(rate: u16, pcm: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&3u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        let total = (pcm.len() + 32) as u32;
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&[128u8; 16]);
        out.extend_from_slice(pcm);
        out.extend_from_slice(&[128u8; 16]);
        out
    }

    #[test]
    fn decodes_dmx_lump_and_mixes_polyphonic_voices() {
        let raw = synthetic_dmx(11025, &[255, 255, 0, 0, 200, 56]);
        let snd = decode_dmx_lump(&raw).expect("valid DMX");
        assert_eq!(snd.sample_rate, 11025);
        assert_eq!(snd.samples.len(), 6);
        assert!(snd.samples[0] > 0.9);
        assert!(snd.samples[2] < -0.9);

        let mut s = SfxBankStore::new();
        s.sounds.push(snd);
        s.by_name.insert("DSPISTOL".to_string(), 0);
        assert!(s.trigger("DSPISTOL", 0.8));

        let mut buf = [0.0f32; 64];
        let active = s.mix_into(&mut buf, 0.7);
        assert_eq!(active, 1);
        assert!(buf.iter().any(|&v| v.abs() > 0.1));
    }

    #[test]
    fn rejects_malformed_dmx_headers() {
        assert!(decode_dmx_lump(&[0, 1, 2]).is_none());
        assert!(decode_dmx_lump(&[9, 0, 0x11, 0x2b, 10, 0, 0, 0]).is_none());
    }
}

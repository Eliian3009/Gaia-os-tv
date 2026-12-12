//! GAIA-TV OS — Musique pure Rust (DMX .MUS + OPL2 FM + Orgue de cathédrale).
//! Intégré dans le callback AAudio existant (audio.rs), zéro allocation dans le callback.
//! Corrections appliquées vs document source :
//!   - CATHEDRAL_ORGAN_CHORDS : vraies notes MIDI (la syntaxe [1-4] était invalide en Rust).
//!   - note_on : `unwrap_or(&mut self.voices)` illégal → recherche du 1er slot libre,
//!     sinon replacement du premier slot (voix bornées, pas de Vec).
//!   - rendu mono (le flux AAudio réel est channel_count(1)) — adapté depuis stéréo.

pub const MAX_FM_VOICES: usize = 6;
pub const CATHEDRAL_REVERB_LEN: usize = 2048; // ~46 ms @ 44,1 kHz (16 Ko statiques)

/// Progression d'accords d'orgue en Ré mineur (Bourdon 16' + 8'), notes MIDI.
const CATHEDRAL_ORGAN_CHORDS: [[u8; 4]; 8] = [
    [38, 50, 57, 62], // Ré mineur  (D2, D3, A3, D4)
    [34, 46, 53, 62], // Si bémol   (Bb1, Bb2, F3, D4)
    [33, 45, 52, 61], // La majeur  (A1, A2, E3, C#4)
    [38, 50, 57, 65], // Ré mineur  (D2, D3, A3, F4)
    [43, 55, 62, 67], // Sol mineur (G1, G2, D3, G3)
    [36, 48, 55, 64], // Do majeur  (C2, C3, G3, E4)
    [33, 45, 53, 61], // La 7e      (A1, A2, F3, C#4)
    [38, 50, 57, 62], // Résolution Ré mineur
];

/// Riff de secours D_E1M1 ("At Doom's Gate" — Bobby Prince).
const E1M1_RIFF_NOTES: [u8; 32] = [
    40, 40, 52, 40, 40, 50, 40, 40, 48, 40, 40, 46, 40, 40, 47, 48,
    40, 40, 52, 40, 40, 50, 40, 40, 48, 40, 40, 46, 46, 46, 0, 0,
];

#[derive(Clone, Copy, Default)]
pub struct Opl2FmVoice {
    pub carrier_phase: f32,
    pub mod_phase: f32,
    pub freq: f32,
    pub env: f32,
    pub velocity: f32,
    pub channel: u8,
    pub note: u8,
    pub active: bool,
}

pub struct PureMusicSequencer {
    pub mus_data: [u8; 4096], // buffer fixe, pas de Vec dans le callback
    pub mus_len: usize,
    pub score_start: usize,
    pub cursor: usize,
    pub delay_ticks: u32,
    pub tick_accum: f32,
    pub voices: [Opl2FmVoice; MAX_FM_VOICES],
    pub fallback_step: usize,
    pub music_volume: f32,
    pub lowpass_state: f32,
    pub is_in_corridor: bool,
    pub doom_door_proximity: f32,
    pub organ_phases: [f32; 4],
    pub organ_chord_timer: f32,
    pub organ_chord_idx: usize,
    pub organ_env: f32,
    pub reverb_buf: [f32; CATHEDRAL_REVERB_LEN],
    pub reverb_cursor: usize,
    // Carol of the Bells (celesta FM) — 3 phases, 0 allocation.
    pub carol_idx: usize,
    pub carol_timer: f32,
    pub carol_phase_c: f32,
    pub carol_phase_m: f32,
}

impl Default for PureMusicSequencer {
    fn default() -> Self {
        Self {
            mus_data: [0u8; 4096],
            mus_len: 0,
            score_start: 0,
            cursor: 0,
            delay_ticks: 0,
            tick_accum: 0.0,
            voices: [Opl2FmVoice::default(); MAX_FM_VOICES],
            fallback_step: 0,
            music_volume: 0.35,
            lowpass_state: 0.0,
            is_in_corridor: true,
            doom_door_proximity: 0.0,
            organ_phases: [0.0; 4],
            organ_chord_timer: 0.0,
            organ_chord_idx: 0,
            organ_env: 0.0,
            reverb_buf: [0.0; CATHEDRAL_REVERB_LEN],
            reverb_cursor: 0,
            carol_idx: 0,
            carol_timer: 0.0,
            carol_phase_c: 0.0,
            carol_phase_m: 0.0,
        }
    }
}

/// Carol of the Bells (Shchedryk) — motif ostinato G5-F#5-G5-E5. (freq, duree)
const CAROL_BELLS: &[(f32, f32)] = &[
    (783.99, 0.30), (739.99, 0.15), (783.99, 0.15), (659.25, 0.30),
    (783.99, 0.30), (739.99, 0.15), (783.99, 0.15), (659.25, 0.30),
    (987.77, 0.30), (932.33, 0.15), (987.77, 0.15), (783.99, 0.30),
    (880.00, 0.15), (783.99, 0.15), (698.46, 0.15), (659.25, 0.60),
];

impl PureMusicSequencer {
    /// Charge une partition .MUS (copie dans le buffer fixe — aucun Vec).
    pub fn load_mus_lump(&mut self, raw: &[u8]) -> bool {
        if raw.len() < 22 || raw.len() > self.mus_data.len() || &raw[0..4] != b"MUS\x1A" {
            return false;
        }
        let score_start = u16::from_le_bytes([raw[19], raw[20]]) as usize;
        if score_start >= raw.len() {
            return false;
        }
        self.mus_data[..raw.len()].copy_from_slice(raw);
        self.mus_len = raw.len();
        self.score_start = score_start;
        self.cursor = score_start;
        self.delay_ticks = 0;
        true
    }

    #[inline]
    fn midi_note_to_hz(note: u8) -> f32 {
        440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
    }

    fn note_on(&mut self, channel: u8, note: u8, vol: f32) {
        if note == 0 { return; }
        let hz = Self::midi_note_to_hz(note);
        // 1er slot libre, sinon même note/canal, sinon on réutilise le slot 0.
        let mut idx = 0usize;
        for (i, v) in self.voices.iter().enumerate() {
            if !v.active { idx = i; break; }
            if v.channel == channel && v.note == note { idx = i; break; }
            idx = i; // dernier recours : écraser la dernière voix
        }
        self.voices[idx] = Opl2FmVoice {
            carrier_phase: 0.0,
            mod_phase: 0.0,
            freq: hz,
            env: 1.0,
            velocity: vol.clamp(0.1, 1.0),
            channel,
            note,
            active: true,
        };
    }

    fn note_off(&mut self, channel: u8, note: u8) {
        for v in &mut self.voices {
            if v.active && v.channel == channel && v.note == note {
                v.env *= 0.25;
            }
        }
    }

    /// Décodage .MUS cadencé à 140 Hz (standard DMX id Software).
    fn step_140hz_mus_tick(&mut self) {
        if self.mus_len == 0 {
            if self.delay_ticks > 0 { self.delay_ticks -= 1; return; }
            self.delay_ticks = 15;
            let n = E1M1_RIFF_NOTES[self.fallback_step % E1M1_RIFF_NOTES.len()];
            self.fallback_step = self.fallback_step.wrapping_add(1);
            if n > 0 {
                self.note_on(0, n, 0.85);
                self.note_on(1, n.saturating_sub(12), 0.70);
            }
            return;
        }
        if self.delay_ticks > 0 { self.delay_ticks -= 1; return; }

        for _ in 0..32 {
            if self.cursor >= self.mus_len { self.cursor = self.score_start; break; }
            let desc = self.mus_data[self.cursor];
            self.cursor += 1;
            let is_last = (desc & 0x80) != 0;
            let event_type = (desc >> 4) & 0x07;
            let channel = desc & 0x0F;

            match event_type {
                0 => {
                    if self.cursor < self.mus_len {
                        let note = self.mus_data[self.cursor] & 0x7F;
                        self.cursor += 1;
                        self.note_off(channel, note);
                    }
                }
                1 => {
                    if self.cursor < self.mus_len {
                        let b = self.mus_data[self.cursor];
                        self.cursor += 1;
                        let note = b & 0x7F;
                        let mut vol = 0.80;
                        if (b & 0x80) != 0 && self.cursor < self.mus_len {
                            vol = (self.mus_data[self.cursor] & 0x7F) as f32 / 127.0;
                            self.cursor += 1;
                        }
                        self.note_on(channel, note, vol);
                    }
                }
                2 | 3 => { self.cursor = (self.cursor + 1).min(self.mus_len); }
                4 => { self.cursor = (self.cursor + 2).min(self.mus_len); }
                6 => { self.cursor = self.score_start; break; }
                _ => {}
            }
            if is_last {
                let mut delay = 0u32;
                while self.cursor < self.mus_len {
                    let tb = self.mus_data[self.cursor];
                    self.cursor += 1;
                    delay = (delay << 7) | ((tb & 0x7F) as u32);
                    if (tb & 0x80) == 0 { break; }
                }
                self.delay_ticks = delay;
                break;
            }
        }
    }

    /// Orgue de cathédrale (Bourdon 16', 8', 4' + Quinte) avec réverb mono.
    #[inline]
    fn sample_cathedral_organ(&mut self, dt: f32) -> f32 {
        self.organ_chord_timer += dt;
        if self.organ_chord_timer >= 3.6 {
            self.organ_chord_timer -= 3.6;
            self.organ_chord_idx = (self.organ_chord_idx + 1) % CATHEDRAL_ORGAN_CHORDS.len();
        }
        let target_env = if self.organ_chord_timer < 0.45 {
            self.organ_chord_timer / 0.45
        } else if self.organ_chord_timer > 3.15 {
            ((3.6 - self.organ_chord_timer) / 0.45).max(0.0)
        } else { 1.0 };
        self.organ_env += (target_env - self.organ_env) * (dt * 12.0).min(1.0);

        let chord = CATHEDRAL_ORGAN_CHORDS[self.organ_chord_idx];
        let mut dry = 0.0f32;
        for (i, &midi_note) in chord.iter().enumerate() {
            let hz = Self::midi_note_to_hz(midi_note);
            let vibrato = 1.0 + 0.0018 * (self.organ_chord_timer * 5.2 + i as f32).sin();
            self.organ_phases[i] = (self.organ_phases[i] + hz * vibrato * dt).fract();
            let ph = self.organ_phases[i] * core::f32::consts::TAU;
            let pipe = ph.sin() + 0.38 * (ph * 2.0).sin() + 0.16 * (ph * 3.0).sin();
            dry += pipe * if i == 0 { 0.42 } else { 0.24 } * self.organ_env;
        }
        let tap = self.reverb_buf[self.reverb_cursor];
        let wet = dry * 0.65 + tap * 0.48;
        self.reverb_buf[self.reverb_cursor] = (dry + tap * 0.52).clamp(-1.0, 1.0);
        self.reverb_cursor = (self.reverb_cursor + 1) % CATHEDRAL_REVERB_LEN;
        wet
    }

    /// Un échantillon mono à 48 000 Hz.
    #[inline]
    pub fn render_sample(&mut self, dt: f32) -> f32 {
        self.tick_accum += dt * 140.0;
        while self.tick_accum >= 1.0 {
            self.tick_accum -= 1.0;
            self.step_140hz_mus_tick();
        }
        let mut fm = 0.0f32;
        for v in &mut self.voices {
            if !v.active { continue; }
            v.env -= dt * 2.2;
            if v.env <= 0.005 { v.active = false; continue; }
            v.mod_phase += v.freq * 2.0 * core::f32::consts::TAU * dt;
            let modulator = (v.mod_phase.sin() * 2.8 * v.env).tanh();
            v.carrier_phase += v.freq * core::f32::consts::TAU * dt;
            let raw = (v.carrier_phase + modulator).sin();
            fm += (raw * 2.4).clamp(-0.85, 0.85) * v.env * v.velocity;
        }
        fm *= self.music_volume;

        if self.is_in_corridor {
            let org = self.sample_cathedral_organ(dt) * self.music_volume * 0.85;
            let prox = self.doom_door_proximity.clamp(0.0, 1.0);
            if prox > 0.05 {
                self.lowpass_state += 0.14 * (fm - self.lowpass_state);
                org * (1.0 - prox * 0.35) + self.lowpass_state * (prox * 0.55)
            } else { org }
        } else { fm };

        // Carol of the Bells — celesta FM (rapport 1:3.5), enveloppe cloche.
        let (cfreq, cdur) = CAROL_BELLS[self.carol_idx];
        self.carol_timer += dt;
        if self.carol_timer >= cdur {
            self.carol_timer -= cdur;
            self.carol_idx = (self.carol_idx + 1) % CAROL_BELLS.len();
        }
        let cenv = (-self.carol_timer * 7.0).exp();
        let menv = (-self.carol_timer * 15.0).exp();
        self.carol_phase_m = (self.carol_phase_m + cfreq * 3.5 * dt) % 1.0;
        let mod_sig = (self.carol_phase_m * core::f32::consts::TAU).sin() * 1.7 * menv;
        self.carol_phase_c = (self.carol_phase_c + cfreq * dt) % 1.0;
        let carol = (self.carol_phase_c * core::f32::consts::TAU + mod_sig).sin() * cenv * 0.16;

        fm + carol * self.music_volume
    }
}

// ============================================================================
// Clochettes de traîneau (Sleigh Bells) — synthèse FM inharmonique
// ============================================================================
pub struct SleighBellSynth {
    pub timer: f32,
    pub env: f32,
    pub phases: [f32; 3],
}

impl SleighBellSynth {
    pub const fn new() -> Self {
        Self { timer: 0.0, env: 0.0, phases: [0.0; 3] }
    }

    #[inline]
    pub fn step_frame(&mut self, dt: f32) -> f32 {
        self.timer += dt;
        if self.timer >= 0.50 {
            self.timer -= 0.50;
            self.env = 1.0;
        }
        if self.env <= 0.005 { return 0.0; }
        self.env -= dt * 6.5;
        const FREQS: [f32; 3] = [2450.0, 3120.0, 4280.0];
        let mut bell = 0.0f32;
        for (i, &f) in FREQS.iter().enumerate() {
            self.phases[i] = (self.phases[i] + f * core::f32::consts::TAU * dt).fract();
            bell += self.phases[i].sin() * 0.33;
        }
        bell * self.env * 0.22
    }
}

impl Default for SleighBellSynth {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Crépitement du feu de cheminée (salle de banquet, Z < -15 m)
// ============================================================================
pub struct FireplaceAudioGen {
    noise_lfsr: u32,
    crackle_env: f32,
}

impl FireplaceAudioGen {
    pub const fn new() -> Self {
        Self { noise_lfsr: 0xCAFEBABE, crackle_env: 0.0 }
    }

    #[inline]
    pub fn step(&mut self, dt: f32, dist_to_fireplace: f32) -> f32 {
        if dist_to_fireplace > 8.0 { return 0.0; }
        self.crackle_env = (self.crackle_env - dt * 28.0).max(0.0);
        self.noise_lfsr = self.noise_lfsr.wrapping_mul(1664525).wrapping_add(1013904223);
        if (self.noise_lfsr & 0x0FFF) < 14 { self.crackle_env = 1.0; }
        let raw = ((self.noise_lfsr & 0xFFFF) as f32 / 32768.0) - 1.0;
        let crackle = raw * self.crackle_env * 0.35;
        let hum = raw * 0.04;
        let gain = (1.0 - (dist_to_fireplace / 8.0)).clamp(0.0, 1.0);
        (crackle + hum) * gain * 0.40
    }
}

impl Default for FireplaceAudioGen {
    fn default() -> Self {
        Self::new()
    }
}

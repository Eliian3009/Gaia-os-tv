// Coupe totale des sons de l'app (musique + SFX). Mettre false pour reactiver.
const AUDIO_MUTED: bool = true;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use ndk::audio::{
    AudioDirection, AudioFormat, AudioPerformanceMode, AudioSharingMode, AudioStream,
    AudioStreamBuilder, AudioCallbackResult,
};

pub struct HotelAudioEngine {
    _stream: Option<AudioStream>,
    footstep_env: Arc<AtomicU32>,
    chime_env: Arc<AtomicU32>,
    door_env: Arc<AtomicU32>,
    key_env: Arc<AtomicU32>,
    zone_id: Arc<AtomicU32>, // 0 = Couloir, 1 = Salle de Bal, 2 = Chaufferie
}

impl HotelAudioEngine {
    pub fn start() -> Self {
        let footstep_env = Arc::new(AtomicU32::new(0));
        let chime_env    = Arc::new(AtomicU32::new(0));
        let door_env     = Arc::new(AtomicU32::new(0));
        let key_env      = Arc::new(AtomicU32::new(0));
        let zone_id      = Arc::new(AtomicU32::new(0));

        let step_cb  = footstep_env.clone();
        let chime_cb = chime_env.clone();
        let door_cb  = door_env.clone();
        let key_cb   = key_env.clone();
        let zone_cb  = zone_id.clone();

        let stream_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut phase_hum: f32 = 0.0;
            let mut phase_neon: f32 = 0.0;
            let mut phase_chime: f32 = 0.0;
            let mut phase_key: f32 = 0.0;
            let mut phase_chord1: f32 = 0.0;
            let mut phase_chord2: f32 = 0.0;
            let mut sample_counter: u64 = 0;
            let mut lfsr: u32 = 0xACE1u32;
            // Séquenceur musical pur Rust (.MUS/OPL2 + orgue de cathédrale).
            let mut music = crate::audio_music::PureMusicSequencer::default();
            // Ambiance de Noël : clochettes + crépitement du feu.
            let mut sleigh = crate::audio_music::SleighBellSynth::new();
            let mut fire = crate::audio_music::FireplaceAudioGen::new();

            let builder = AudioStreamBuilder::new().ok()?;
            let s = builder
                .direction(AudioDirection::Output)
                .sharing_mode(AudioSharingMode::Shared)
                .performance_mode(AudioPerformanceMode::None)
                .format(AudioFormat::PCM_Float)
                .channel_count(1)
                .sample_rate(48000)
                .data_callback(Box::new(move |_stream, data, num_frames| {
                    let out = unsafe {
                        std::slice::from_raw_parts_mut(data as *mut f32, num_frames as usize)
                    };
                    let dt = 1.0 / 48000.0;
                    let current_zone = zone_cb.load(Ordering::Relaxed);

                    for sample in out.iter_mut() {
                        sample_counter += 1;

                        // Bourdonnement grave hotel
                        phase_hum = (phase_hum + 55.0 * dt) % 1.0;
                        let hum = (phase_hum * std::f32::consts::TAU).sin() * 0.042;

                        phase_neon = (phase_neon + 120.0 * dt) % 1.0;
                        let neon = (phase_neon * std::f32::consts::TAU).sin() * 0.009;

                        // Ambiance dynamique selon la zone (Salle de Bal = accord retro 1920, Chaufferie = grondement vapeur)
                        let zone_sig = if current_zone == 1 {
                            let vibrato = ((sample_counter as f32 * 0.00045).sin()) * 1.4;
                            phase_chord1 = (phase_chord1 + (261.6 + vibrato) * dt) % 1.0;
                            phase_chord2 = (phase_chord2 + (329.6 + vibrato) * dt) % 1.0;
                            let w1 = (phase_chord1 * std::f32::consts::TAU).sin();
                            let w2 = (phase_chord2 * std::f32::consts::TAU).sin();
                            (w1 + w2) * 0.018
                        } else if current_zone == 2 {
                            phase_chord1 = (phase_chord1 + 38.0 * dt) % 1.0;
                            let rumble = (phase_chord1 * std::f32::consts::TAU).sin() * 0.075;
                            rumble
                        } else {
                            0.0
                        };

                        // Tic-tac horloge
                        let sec_pos = sample_counter % 48000;
                        let tick = if sec_pos < 850 {
                            let decay = 1.0 - (sec_pos as f32 / 850.0);
                            (sec_pos as f32 * 0.14).sin() * decay * decay * 0.055
                        } else {
                            0.0
                        };

                        // Bruit de pas
                        let mut env_s = f32::from_bits(step_cb.load(Ordering::Relaxed));
                        let step_sig = if env_s > 0.001 {
                            let bit = ((lfsr >> 0) ^ (lfsr >> 2) ^ (lfsr >> 3) ^ (lfsr >> 5)) & 1;
                            lfsr = (lfsr >> 1) | (bit << 15);
                            let noise = ((lfsr as f32 / 65535.0) * 2.0 - 1.0) * 0.45
                                + ((env_s * 18.0).sin() * 0.55);
                            let out_s = noise * env_s * 0.22;
                            env_s *= 0.99935;
                            step_cb.store(env_s.to_bits(), Ordering::Relaxed);
                            out_s
                        } else {
                            0.0
                        };

                        // Carillon laiton (focus)
                        let mut env_c = f32::from_bits(chime_cb.load(Ordering::Relaxed));
                        let chime_sig = if env_c > 0.001 {
                            phase_chime = (phase_chime + 880.0 * dt) % 1.0;
                            let bell = (phase_chime * std::f32::consts::TAU).sin()
                                + 0.35 * (phase_chime * 2.0 * std::f32::consts::TAU).sin();
                            let out_c = bell * env_c * 0.13;
                            env_c *= 0.99972;
                            chime_cb.store(env_c.to_bits(), Ordering::Relaxed);
                            out_c
                        } else {
                            0.0
                        };

                        // Ouverture porte / action
                        let mut env_d = f32::from_bits(door_cb.load(Ordering::Relaxed));
                        let door_sig = if env_d > 0.001 {
                            let creak = ((1.0 - env_d) * 320.0).sin() * 0.5 + ((env_d * 95.0).sin() * 0.5);
                            let out_d = creak * env_d * 0.24;
                            env_d *= 0.99955;
                            door_cb.store(env_d.to_bits(), Ordering::Relaxed);
                            out_d
                        } else {
                            0.0
                        };

                        // Collecte d'une Cle d'Or (Arpege cristallin)
                        let mut env_k = f32::from_bits(key_cb.load(Ordering::Relaxed));
                        let key_sig = if env_k > 0.001 {
                            let freq = if env_k > 0.6 { 1046.5 } else if env_k > 0.3 { 1318.5 } else { 1567.98 };
                            phase_key = (phase_key + freq * dt) % 1.0;
                            let out_k = (phase_key * std::f32::consts::TAU).sin() * env_k * 0.22;
                            env_k *= 0.99965;
                            key_cb.store(env_k.to_bits(), Ordering::Relaxed);
                            out_k
                        } else {
                            0.0
                        };

                        // Musique : orgue de cathédrale (couloir) ou .MUS/OPL2 (DOOM).
                        // Cou coupé par la proximité d'une porte pour laisser les SFX.
                        music.doom_door_proximity = (env_d * 2.0).min(1.0);
                        let music_sig = music.render_sample(dt) * 0.38;
                        // Noël : clochettes dans le couloir, feu de bois en salle de banquet.
                        let bell_sig = sleigh.step_frame(dt) * 0.16;
                        let fire_sig = if current_zone == 1 { fire.step(dt, 2.0) } else { 0.0 };

                        *sample = if AUDIO_MUTED { 0.0 } else {
                            (hum + neon + zone_sig + tick + step_sig + chime_sig + door_sig + key_sig
                            + music_sig + bell_sig + fire_sig).clamp(-0.85, 0.85)
                        };
                    }
                    AudioCallbackResult::Continue
                }))
                .open_stream()
                .ok()?;

            let _ = s.request_start();
            Some(s)
        }));

        let stream = match stream_result {
            Ok(Some(s)) => {
                log::info!("GAIA-AUDIO v22 Multi-Zones actif");
                Some(s)
            }
            _ => None,
        };

        Self {
            _stream: stream,
            footstep_env,
            chime_env,
            door_env,
            key_env,
            zone_id,
        }
    }

    #[inline]
    pub fn trigger_footstep(&self) {
        self.footstep_env.store(1.0f32.to_bits(), Ordering::Relaxed);
    }

    #[inline]
    pub fn trigger_chime(&self) {
        self.chime_env.store(1.0f32.to_bits(), Ordering::Relaxed);
    }

    #[inline]
    pub fn trigger_door_open(&self) {
        self.door_env.store(1.0f32.to_bits(), Ordering::Relaxed);
    }

    #[inline]
    pub fn trigger_key_pickup(&self) {
        self.key_env.store(1.0f32.to_bits(), Ordering::Relaxed);
    }

    #[inline]
    pub fn set_zone(&self, z: u32) {
        self.zone_id.store(z, Ordering::Relaxed);
    }
}
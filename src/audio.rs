//! GAIA-TV OS — Moteur Audio Zéro-Alloc (audio.rs)
//! Mode Silencieux : Sons d'interface coupés et boucle de musique supprimée.
//! 0 allocation dynamique, budget < 35 Mo RAM.
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::Arc;

pub static AUDIO_MUTED: AtomicBool = AtomicBool::new(true);
pub static MASTER_VOLUME_PCT: AtomicU8 = AtomicU8::new(0);
pub static NIGHT_DIM_FACTOR_MILLI: AtomicU32 = AtomicU32::new(0);

#[inline]
pub fn is_audio_muted() -> bool {
    AUDIO_MUTED.load(Ordering::Relaxed)
}

#[inline]
pub fn set_audio_muted(muted: bool) {
    AUDIO_MUTED.store(muted, Ordering::Relaxed);
}

#[inline]
pub fn toggle_audio_muted() -> bool {
    let prev = AUDIO_MUTED.fetch_xor(true, Ordering::Relaxed);
    !prev
}

#[inline]
pub fn toggle_audio_mute() -> bool {
    toggle_audio_muted()
}

#[inline]
pub fn get_master_volume() -> f32 {
    if is_audio_muted() {
        0.0
    } else {
        let pct = MASTER_VOLUME_PCT.load(Ordering::Relaxed) as f32 / 100.0;
        let night = NIGHT_DIM_FACTOR_MILLI.load(Ordering::Relaxed) as f32 / 1000.0;
        (pct * night).clamp(0.0, 1.0)
    }
}

#[inline]
pub fn set_master_volume_pct(val: u8) {
    MASTER_VOLUME_PCT.store(val.min(100), Ordering::Relaxed);
}

#[inline]
pub fn set_night_dim_factor(factor: f32) {
    NIGHT_DIM_FACTOR_MILLI.store((factor.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
}

// ─── VECTORISATION SIMD NEON 4-VOIES (Cortex-A53 / ARMv7) ─────────────────────

/// Calcul de puissance / RMS vectorisé 4-voies (SIMD NEON sur Cortex-A53 avec repli scalaire)
#[inline]
pub fn compute_buffer_rms_simd(samples: &[f32]) -> f32 {
    let len = samples.len();
    if len == 0 {
        return 0.0;
    }

    #[cfg(all(target_arch = "arm", target_feature = "neon"))]
    unsafe {
        use core::arch::arm::*;
        let mut sum_vec = vdupq_n_f32(0.0);
        let chunks = len / 4;
        let ptr = samples.as_ptr();

        for i in 0..chunks {
            let v = vld1q_f32(ptr.add(i * 4));
            sum_vec = vmlaq_f32(sum_vec, v, v);
        }

        let mut sum_arr = [0.0f32; 4];
        vst1q_f32(sum_arr.as_mut_ptr(), sum_vec);
        let mut sum = sum_arr[0] + sum_arr[1] + sum_arr[2] + sum_arr[3];

        for i in (chunks * 4)..len {
            let s = *ptr.add(i);
            sum += s * s;
        }

        (sum / len as f32).sqrt()
    }

    #[cfg(not(all(target_arch = "arm", target_feature = "neon")))]
    {
        let mut sum0 = 0.0f32;
        let mut sum1 = 0.0f32;
        let mut sum2 = 0.0f32;
        let mut sum3 = 0.0f32;

        let chunks = samples.chunks_exact(4);
        let rem = chunks.remainder();

        for chunk in chunks {
            sum0 += chunk[0] * chunk[0];
            sum1 += chunk[1] * chunk[1];
            sum2 += chunk[2] * chunk[2];
            sum3 += chunk[3] * chunk[3];
        }

        let mut sum = sum0 + sum1 + sum2 + sum3;
        for &s in rem {
            sum += s * s;
        }

        (sum / len as f32).sqrt()
    }
}

/// Application de gain vectorisé 4-voies en place
#[inline]
pub fn apply_buffer_gain_simd(samples: &mut [f32], gain: f32) {
    let len = samples.len();
    if len == 0 { return; }

    #[cfg(all(target_arch = "arm", target_feature = "neon"))]
    unsafe {
        use core::arch::arm::*;
        let g_vec = vdupq_n_f32(gain);
        let chunks = len / 4;
        let ptr = samples.as_mut_ptr();

        for i in 0..chunks {
            let v = vld1q_f32(ptr.add(i * 4));
            let out = vmulq_f32(v, g_vec);
            vst1q_f32(ptr.add(i * 4), out);
        }

        for i in (chunks * 4)..len {
            *ptr.add(i) *= gain;
        }
    }

    #[cfg(not(all(target_arch = "arm", target_feature = "neon")))]
    {
        for s in samples.iter_mut() {
            *s *= gain;
        }
    }
}

#[cfg(target_os = "android")]
use ndk::audio::{
    AudioCallbackResult, AudioDirection, AudioFormat, AudioPerformanceMode, AudioSharingMode, AudioStream,
    AudioStreamBuilder,
};

pub struct HotelAudioEngine {
    #[cfg(target_os = "android")]
    _stream: Option<AudioStream>,
    footstep_env: Arc<AtomicU32>,
    chime_env: Arc<AtomicU32>,
    door_env: Arc<AtomicU32>,
    key_env: Arc<AtomicU32>,
    zone_id: Arc<AtomicU32>,
}

impl Default for HotelAudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl HotelAudioEngine {
    #[inline]
    pub fn start() -> Self {
        Self::new()
    }

    #[cfg(not(target_os = "android"))]
    pub fn new() -> Self {
        Self {
            footstep_env: Arc::new(AtomicU32::new(0)),
            chime_env: Arc::new(AtomicU32::new(0)),
            door_env: Arc::new(AtomicU32::new(0)),
            key_env: Arc::new(AtomicU32::new(0)),
            zone_id: Arc::new(AtomicU32::new(0)),
        }
    }

    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        let footstep_env = Arc::new(AtomicU32::new(0));
        let chime_env    = Arc::new(AtomicU32::new(0));
        let door_env     = Arc::new(AtomicU32::new(0));
        let key_env      = Arc::new(AtomicU32::new(0));
        let zone_id      = Arc::new(AtomicU32::new(0));

        let stream_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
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
                    // Silence absolu : boucle de musique supprimée, sons d'interface coupés
                    for sample in out.iter_mut() {
                        *sample = 0.0;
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
                log::info!("GAIA-AUDIO : Mode silencieux actif (sons d'interface & musique coupés)");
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
        // Coupé : sons de navigation silencieux
    }

    #[inline]
    pub fn trigger_chime(&self) {
        // Coupé : sons de focus silencieux
    }

    #[inline]
    pub fn trigger_door_open(&self) {
        // Coupé : sons d'ouverture silencieux
    }

    #[inline]
    pub fn trigger_key_pickup(&self) {
        // Coupé : son de clé silencieux
    }

    #[inline]
    pub fn set_zone(&self, z: u32) {
        self.zone_id.store(z, Ordering::Relaxed);
    }
}

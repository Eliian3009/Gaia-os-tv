//! GAIA-TV OS — Moteur Audio Zéro-Alloc (audio.rs)
//! Mode Silencieux : Sons d'interface coupés et boucle de musique supprimée.
//! 0 allocation dynamique, budget < 35 Mo RAM.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::Arc;

pub static AUDIO_MUTED: AtomicBool = AtomicBool::new(false);
pub static MASTER_VOLUME_PCT: AtomicU8 = AtomicU8::new(0);
pub static NIGHT_DIM_FACTOR_MILLI: AtomicU32 = AtomicU32::new(1000);
pub static AMBIENT_RAIN_ACTIVE: AtomicBool = AtomicBool::new(false);
pub static ZEN_CHIME_ENV: AtomicU32 = AtomicU32::new(0);

#[inline]
pub fn set_ambient_rain(active: bool) {
    AMBIENT_RAIN_ACTIVE.store(active, Ordering::Relaxed);
}

#[inline]
pub fn trigger_zen_chime() {
    ZEN_CHIME_ENV.store(48000, Ordering::Relaxed);
}

/// Synthèse temps réel 0-allocation : #28 Ambiance Pluie/Feu (bruit rose filtré) + #53 Carillon Zen FM OPL2.
pub fn fill_ambient_audio_samples(out: &mut [f32], rng: &mut u32, pink_b: &mut [f32; 3], phase_idx: &mut u32) {
    let rain_on = AMBIENT_RAIN_ACTIVE.load(Ordering::Relaxed);
    let mut chime_rem = ZEN_CHIME_ENV.load(Ordering::Relaxed);
    if !rain_on && chime_rem == 0 {
        for s in out.iter_mut() {
            *s = 0.0;
        }
        return;
    }

    for sample in out.iter_mut() {
        let mut v = 0.0f32;
        if rain_on {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 17;
            *rng ^= *rng << 5;
            let white = ((*rng as i32) as f32) * (1.0 / 2_147_483_648.0);
            pink_b[0] = 0.99765 * pink_b[0] + white * 0.0990460;
            pink_b[1] = 0.96300 * pink_b[1] + white * 0.2965164;
            pink_b[2] = 0.57000 * pink_b[2] + white * 1.0526913;
            v += (pink_b[0] + pink_b[1] + pink_b[2] + white * 0.1848) * 0.035;
        }
        if chime_rem > 0 {
            let t = (48000 - chime_rem) as f32 / 48000.0;
            let env = (-3.5 * t).exp();
            let mod_sig = (core::f32::consts::TAU * 1056.0 * t).sin() * 1.4 * (-6.0 * t).exp();
            let carrier = (core::f32::consts::TAU * 528.0 * t + mod_sig).sin();
            v += carrier * env * 0.22;
            chime_rem -= 1;
            *phase_idx = phase_idx.wrapping_add(1);
        }
        *sample = v.clamp(-0.85, 0.85);
    }
    ZEN_CHIME_ENV.store(chime_rem, Ordering::Relaxed);
}

/// Mixeur audio complet 0-allocation (48 kHz mono) :
/// Bruit rose (#28) + Carillon FM (#53) + Musique Générative (#6) + Binaural (#55) + EQ/DRC (#3/#48) + Respiration.
pub fn fill_all_audio_samples(
    out: &mut [f32],
    rng: &mut u32,
    pink_b: &mut [f32; 3],
    phase_idx: &mut u32,
    gen_state: &mut crate::generative_music::GenerativeState,
    bin_state: &mut crate::binaural_engine::BinauralState,
    dsp_state: &mut crate::room_acoustics::RoomDspState,
    mod_state: &mut crate::mod_tracker::ModTrackerState,
) {
    let master_vol = get_master_volume();
    let raop_primed = gaia_audio::raop_pcm::is_raop_playback_primed();
    let raop_active = gaia_audio::raop_pcm::is_raop_audio_active();
    if master_vol <= 0.0001 {
        out.fill(0.0);
        if !is_audio_muted() {
            if raop_active {
                let got = gaia_audio::raop_pcm::pop_raop_samples_add(out, 0.85);
                if raop_primed && got < out.len() {
                    gaia_audio::raop_pcm::record_raop_underrun();
                }
            }
            crate::doom_sfx::mix_doom_sfx_into(out);
            crate::audio_spectrum::push_audio_spectrum_samples(out);
        }
        return;
    }

    fill_ambient_audio_samples(out, rng, pink_b, phase_idx);

    let gen_on = crate::generative_music::GENERATIVE_MUSIC_ACTIVE.load(Ordering::Relaxed);
    let bin_on = crate::binaural_engine::BINAURAL_ACTIVE.load(Ordering::Relaxed);
    let mod_on = crate::mod_tracker::MOD_TRACKER_ACTIVE.load(Ordering::Relaxed);

    if gen_on || bin_on || mod_on {
        // Buffer stack-allocated (zéro heap alloc) pour le mixage additif
        let mut tmp = [0.0f32; 512];
        for chunk in out.chunks_mut(512) {
            let n = chunk.len();
            if gen_on {
                crate::generative_music::fill_generative_music(&mut tmp[..n], gen_state);
                for i in 0..n {
                    chunk[i] += tmp[i];
                }
            }
            if bin_on {
                crate::binaural_engine::fill_binaural_stereo(&mut tmp[..n], bin_state);
                for i in 0..n {
                    chunk[i] += tmp[i];
                }
            }
            if mod_on {
                crate::mod_tracker::fill_mod_tracker_samples(&mut tmp[..n], mod_state);
                for i in 0..n {
                    chunk[i] += tmp[i];
                }
            }
        }
    }

    let breath_mod = crate::breathing_zen::read_breath_audio_mod();
    let total_gain = master_vol * breath_mod;
    if (total_gain - 1.0).abs() > 0.001 {
        apply_buffer_gain_simd(out, total_gain);
    }

    if raop_active {
        let got = gaia_audio::raop_pcm::pop_raop_samples_add(out, master_vol.max(0.25));
        if raop_primed && got < out.len() {
            gaia_audio::raop_pcm::record_raop_underrun();
        }
    }

    if !is_audio_muted() {
        crate::doom_sfx::mix_doom_sfx_into(out);
    }

    crate::room_acoustics::process_audio_dsp_inplace(out, dsp_state);
    crate::audio_spectrum::push_audio_spectrum_samples(out);
}

static KARPLUS_TRIGGER_HZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub static SILENCE_AUTO_PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn trigger_karplus_dpad(hour_f: f32, step: usize) {
    let hz = gaia_audio::karplus::solar_pentatonic_hz(hour_f, step);
    KARPLUS_TRIGGER_HZ.store(hz.to_bits(), Ordering::Relaxed);
}

pub fn mix_karplus_into(
    out: &mut [f32],
    ks: &mut gaia_audio::karplus::KarplusString,
    rem: &mut u32,
) {
    let trig = KARPLUS_TRIGGER_HZ.swap(0, Ordering::Relaxed);
    if trig != 0 {
        let hz = f32::from_bits(trig);
        ks.trigger(hz, 48_000.0, 0.986);
        *rem = 14_400; // ~300 ms
    }
    if *rem == 0 {
        return;
    }
    let vol = get_master_volume() * 0.14;
    for s in out.iter_mut() {
        if *rem == 0 {
            break;
        }
        *s = (*s + ks.next_sample() * vol).clamp(-0.90, 0.90);
        *rem -= 1;
    }
}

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
        let raw_pct = MASTER_VOLUME_PCT.load(Ordering::Relaxed);
        let pct = crate::profiles::cap_volume_for_profile(raw_pct) as f32 / 100.0;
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
    // SAFETY: intrinsèques NEON protégés par cfg(target_feature = "neon") sur tranche bornée.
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

        let (chunks, rem) = samples.as_chunks::<4>();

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
    // SAFETY: intrinsèques NEON protégés par cfg(target_feature = "neon") sur tranche bornée.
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

#[allow(dead_code)] // Justification: enveloppes Foley conservées vivantes pour la durée du moteur audio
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
                .data_callback(Box::new({
                    let mut rng: u32 = 0x1357_9BDF;
                    let mut pink_b = [0.0f32; 3];
                    let mut phase_idx: u32 = 0;
                    let mut gen_state = Box::new(crate::generative_music::GenerativeState::default());
                    let mut bin_state = crate::binaural_engine::BinauralState::default();
                    let mut dsp_state = crate::room_acoustics::RoomDspState::default();
                    let mut mod_state = crate::mod_tracker::ModTrackerState::default();
                    let mut karplus = gaia_audio::karplus::KarplusString::new();
                    let mut karplus_rem: u32 = 0;
                    let mut silence_det = gaia_audio::content_dsp::SilenceDetector::new(0.002, 900, 48_000);
                    move |_stream, data, num_frames| {
                        // SAFETY: intrinsèques NEON protégés par cfg(target_feature = "neon") sur tranche bornée.
                        let out = unsafe {
                            std::slice::from_raw_parts_mut(data as *mut f32, num_frames as usize)
                        };
                        fill_all_audio_samples(
                            out,
                            &mut rng,
                            &mut pink_b,
                            &mut phase_idx,
                            &mut gen_state,
                            &mut bin_state,
                            &mut dsp_state,
                            &mut mod_state,
                        );
                        mix_karplus_into(out, &mut karplus, &mut karplus_rem);
                        if silence_det.process(out) {
                            SILENCE_AUTO_PAUSED.store(true, Ordering::Relaxed);
                        }
                        AudioCallbackResult::Continue
                    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ambient_pink_noise_and_zen_chime_zero_alloc() {
        let mut buf = [0.0f32; 256];
        let mut rng = 0x2468_ACE1u32;
        let mut pink = [0.0f32; 3];
        let mut phase = 0u32;

        set_ambient_rain(false);
        ZEN_CHIME_ENV.store(0, Ordering::Relaxed);
        fill_ambient_audio_samples(&mut buf, &mut rng, &mut pink, &mut phase);
        assert!(buf.iter().all(|&s| s == 0.0));

        set_ambient_rain(true);
        trigger_zen_chime();
        fill_ambient_audio_samples(&mut buf, &mut rng, &mut pink, &mut phase);
        assert!(buf.iter().any(|&s| s != 0.0));
        assert!(buf.iter().all(|&s| s.abs() <= 0.85));
        set_ambient_rain(false);
        ZEN_CHIME_ENV.store(0, Ordering::Relaxed);
    }

    #[test]
    fn test_fill_all_audio_counts_raop_underruns_only_on_starvation() {
        gaia_audio::raop_pcm::set_raop_stream_live(false);
        gaia_audio::raop_pcm::clear_raop_buffer();
        gaia_audio::raop_pcm::reset_raop_underruns();
        gaia_audio::raop_pcm::set_raop_volume_linear(1.0);
        set_audio_muted(false);
        set_master_volume_pct(0);

        let mut buf = [0.0f32; 256];
        let mut rng = 1u32;
        let mut pink = [0.0f32; 3];
        let mut phase = 0u32;
        let mut gen = crate::generative_music::GenerativeState::default();
        let mut bin = crate::binaural_engine::BinauralState::default();
        let mut dsp = crate::room_acoustics::RoomDspState::default();
        let mut mod_st = crate::mod_tracker::ModTrackerState::default();

        // Flux actif avec tampon suffisant -> 0 underrun
        gaia_audio::raop_pcm::set_raop_stream_live(true);
        let pcm = vec![12_000i16; 352 * 2]; // -> 383 samples @ 48 kHz > 256
        gaia_audio::raop_pcm::push_pcm16_interleaved(&pcm, 44_100, 2);
        fill_all_audio_samples(&mut buf, &mut rng, &mut pink, &mut phase, &mut gen, &mut bin, &mut dsp, &mut mod_st);
        assert_eq!(gaia_audio::raop_pcm::raop_underrun_count(), 0);

        // Second appel : reste seulement 127 samples (< 256) -> 1 underrun compté
        fill_all_audio_samples(&mut buf, &mut rng, &mut pink, &mut phase, &mut gen, &mut bin, &mut dsp, &mut mod_st);
        assert_eq!(gaia_audio::raop_pcm::raop_underrun_count(), 1);

        gaia_audio::raop_pcm::set_raop_stream_live(false);
        gaia_audio::raop_pcm::reset_raop_underruns();
    }
}

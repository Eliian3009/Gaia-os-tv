//! GAIA-TV OS — `gaia-audio`
//! Moteur DSP & synthèse audio pur Rust 48 kHz (zéro allocation, zéro dépendance OS).
//! Regroupe : spectre FFT, binaural, musique générative, mod tracker, acoustique salon, respiration zen.

pub mod alac;
pub mod audio_spectrum;
pub mod binaural_engine;
pub mod breathing_zen;
pub mod content_dsp;
pub mod generative_music;
pub mod karplus;
pub mod loudness_r128;
pub mod mod_tracker;
pub mod raop_pcm;
pub mod room_acoustics;

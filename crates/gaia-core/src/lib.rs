//! GAIA-TV OS — `gaia-core`
//! Noyau pur Rust (zéro dépendance OpenGL / Android / NDK).
//! Regroupe la gouvernance thermique, le profiler de frames, les minuteries,
//! les profils utilisateurs, les toasts et les logs circulaires.

pub mod frame_profiler;
pub mod notif_toast;
pub mod pomodoro_focus;
pub mod presence_habits;
pub mod profiles;
pub mod ring_log;
pub mod sleep_timer;
pub mod thermal_governor;

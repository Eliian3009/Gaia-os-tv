//! GAIA-TV OS — `gaia-core`
//! Noyau pur Rust (zéro dépendance OpenGL / Android / NDK).
//! Regroupe la gouvernance thermique, le profiler de frames, les minuteries,
//! les profils utilisateurs, les toasts et les logs circulaires.

pub mod accessibility;
pub mod auth_pin;
pub mod clock;
pub mod dev_console;
pub mod diag_bundle;
pub mod frame_profiler;
pub mod golden;
pub mod i18n;
pub mod module_prefs;
pub mod notif_toast;
pub mod onboarding;
pub mod ota_verify;
pub mod paths;
pub mod patina_overscan;
pub mod plugin_sandbox;
pub mod pomodoro_focus;
pub mod presence_habits;
pub mod profiles;
pub mod ring_log;
pub mod rituals;
pub mod shader_guard;
pub mod sleep_timer;
pub mod slideshow_loader;
pub mod stutter_guard;
pub mod subtitles;
pub mod theme_pack;
pub mod thermal_governor;
pub mod vault_backup;

//! GAIA-TV OS — Architecture Unifiée Salon Sumi-e & Ardoise Zen (8 Tuiles Objectif)
//! - Colonne Gauche (3 tuiles) : Vidéos, Jeux, TV Inputs
//! - Colonne Centre (2 tuiles) : Agenda Multi-Comptes, Météo Locale (3-day)
//! - Colonne Droite (3 tuiles) : GAIA OS, Settings, Photos / Veille Zen
//!   0 allocation dynamique dans la boucle de rendu, 0 discard dans les shaders.

use std::time::Instant;
pub use crate::hud_data::read_local_time;
use crate::spatial_os::LaunchTarget;
use crate::folders::{ActiveFolderKind, FolderNavigationState};
use crate::calendar_weather::CalendarWeatherState;

pub static PREDICTED_TILE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    HomeGrid,
    ChalkboardScreensaver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Calendar = 0,
    Weather = 1,
    Videos = 2,
    Games = 3,
    TvInputs = 4,
    Gaia = 5,
    Settings = 6,
    Photos = 7,
}

#[derive(Clone, Copy, Debug)]
pub struct TileDef {
    pub kind: TileKind,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub uv_center: [f32; 2],
    pub uv_size: [f32; 2],
    pub launch: LaunchTarget,
}

pub const HOME_TILES: [TileDef; 8] = [
    TileDef {
        kind: TileKind::Calendar,
        title: "AGENDA",
        subtitle: "Agenda Multi-Comptes",
        uv_center: [0.5000, 0.6750],
        uv_size: [0.4875, 0.4315],
        launch: LaunchTarget::SystemAction("toggle_calendar_detail"),
    },
    TileDef {
        kind: TileKind::Weather,
        title: "METEO",
        subtitle: "Québec · 3-day",
        uv_center: [0.5000, 0.2500],
        uv_size: [0.4875, 0.3481],
        launch: LaunchTarget::SystemAction("toggle_weather_detail"),
    },
    TileDef {
        kind: TileKind::Videos,
        title: "VIDEOS",
        subtitle: "Netflix · Prime · Disney+",
        uv_center: [0.1349, 0.7667],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("open_folder_video"),
    },
    TileDef {
        kind: TileKind::Games,
        title: "JEUX",
        subtitle: "36 Titres · DOOM · Rétro",
        uv_center: [0.1349, 0.4833],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("open_folder_games"),
    },
    TileDef {
        kind: TileKind::TvInputs,
        title: "TV INPUTS",
        subtitle: "HDMI 1   ·   HDMI 2",
        uv_center: [0.1349, 0.2000],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::TvSource("HDMI1"),
    },
    TileDef {
        kind: TileKind::Gaia,
        title: "GAIA",
        subtitle: "OS modules",
        uv_center: [0.8651, 0.7667],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("open_folder_gaia"),
    },
    TileDef {
        kind: TileKind::Settings,
        title: "SETTINGS",
        subtitle: "Paramètres TV",
        uv_center: [0.8651, 0.4833],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::AndroidApp("com.android.tv.settings"),
    },
    TileDef {
        kind: TileKind::Photos,
        title: "PHOTOS / VEILLE",
        subtitle: "Tableau Zen",
        uv_center: [0.8651, 0.2000],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("enter_screensaver"),
    },
];

pub const SCREENSAVER_NOTES: [&str; 7] = [
    "• Evening Mindfulness — Détente du soir & recentrage",
    "• Mindful Breathing 18:30 — Respiration rythmée & cohérence cardiaque",
    "• Kyoto Temples 20:00 — Visite sonore méditative des sanctuaires",
    "• Zen Garden Walk 21:00 — Balade crépusculaire & poésie japonaise",
    "• Horloge Craie — 20:47 Québec · Cycle astronomique",
    "• Météo Craie — 18°C · Ciel Boréal Dégagé",
    "• Carte du Monde Craie — Fuseaux horaires & méridiens",
];

pub const SCREENSAVER_DETAILS: [&str; 7] = [
    "DETAILS : Respiration lente 4s-6s, éclairage chaud et réduction de luminance pour préparer le repos.",
    "DETAILS : Exercice de cohérence cardiaque 5 minutes. Inspirez par le nez, expirez lentement par la bouche.",
    "DETAILS : Immersion sonore au son des cloches de temple et du vent dans les bambous de Sagano.",
    "DETAILS : Méditation visuelle guidée à travers les érables rouges du jardin sec Ryoan-ji.",
    "DETAILS : Heure locale Québec UTC-5. Déclinaison solaire calculée en temps réel selon les éphémérides.",
    "DETAILS : Prévisions Québec 3 jours : Aujourd'hui 18°C éclaircies, Demain 16°C pluie, Après-demain 15°C.",
    "DETAILS : Carte du monde craie : Québec (UTC-5), Londres (UTC+0), Paris (UTC+1), Tokyo (UTC+9).",
];

#[derive(Clone, Copy, Debug)]
#[derive(Default)]
pub struct ChalkboardDetailView {
    pub open: bool,
    pub selected_note: usize,
}


impl ChalkboardDetailView {
    pub fn on_key(&mut self, key_code: i32, state: &mut AppShellState) -> bool {
        if state.view_mode != ViewMode::ChalkboardScreensaver {
            self.open = false;
            return false;
        }

        self.selected_note = state.selected_note % SCREENSAVER_NOTES.len();

        match key_code {
            23 | 66 | 96 => {
                self.open = !self.open;
                true
            }
            4 | 97 | 111 => {
                if self.open {
                    self.open = false;
                } else {
                    state.view_mode = ViewMode::HomeGrid;
                }
                true
            }
            19 => {
                state.nav_up();
                self.selected_note = state.selected_note % SCREENSAVER_NOTES.len();
                true
            }
            20 => {
                state.nav_down();
                self.selected_note = state.selected_note % SCREENSAVER_NOTES.len();
                true
            }
            _ => false,
        }
    }

    pub fn lines(&self) -> [&'static str; 3] {
        let items = &crate::renderer::WORLD_TELEMETRY_ITEMS;
        let idx = self.selected_note % items.len();
        let item = &items[idx];
        [
            "FICHE DETAILLEE · TELEMETRIE MONDIALE",
            item.headline,
            item.detail,
        ]
    }
}

pub const LEFT_BUF_CAP: usize = 48;

#[derive(Clone, Copy)]
pub struct FixedText48 {
    pub buf: [u8; LEFT_BUF_CAP],
    pub len: usize,
}

impl Default for FixedText48 {
    fn default() -> Self {
        Self::from_str("")
    }
}

impl FixedText48 {
    pub const fn from_str(s: &str) -> Self {
        let mut buf = [0u8; LEFT_BUF_CAP];
        let bytes = s.as_bytes();
        let n = if bytes.len() < LEFT_BUF_CAP {
            bytes.len()
        } else {
            LEFT_BUF_CAP
        };
        let mut i = 0;
        while i < n {
            buf[i] = bytes[i];
            i += 1;
        }
        Self { buf, len: n }
    }

    pub fn set_str(&mut self, s: &str) {
        self.buf.fill(0);
        let bytes = s.as_bytes();
        let n = bytes.len().min(LEFT_BUF_CAP);
        self.buf[..n].copy_from_slice(&bytes[..n]);
        self.len = n;
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy)]
pub struct ChalkLeftHeaderBuf {
    pub clock: FixedText48,
    pub date: FixedText48,
    pub weather: FixedText48,
}

impl Default for ChalkLeftHeaderBuf {
    fn default() -> Self {
        Self {
            clock: FixedText48::from_str("20:00"),
            date: FixedText48::from_str("Dimanche 22 Novembre"),
            weather: FixedText48::from_str("QUÉBEC · 4°C · NUAGEUX"),
        }
    }
}

impl ChalkLeftHeaderBuf {
    pub fn update_from_epoch_seconds(&mut self, epoch_sec: i64) {
        const SECS_PER_MIN: i64 = 60;
        const SECS_PER_HOUR: i64 = 3600;
        const SECS_PER_DAY: i64 = 86400;

        let local_sec = epoch_sec - (5 * SECS_PER_HOUR);
        let days = local_sec.div_euclid(SECS_PER_DAY);
        let mut day_sec = local_sec % SECS_PER_DAY;
        if day_sec < 0 {
            day_sec += SECS_PER_DAY;
        }
        let h = (day_sec / SECS_PER_HOUR) as u8;
        let m = ((day_sec % SECS_PER_HOUR) / SECS_PER_MIN) as u8;

        let mut h_buf = [0u8; 5];
        h_buf[0] = b'0' + (h / 10);
        h_buf[1] = b'0' + (h % 10);
        h_buf[2] = b':';
        h_buf[3] = b'0' + (m / 10);
        h_buf[4] = b'0' + (m % 10);
        if let Ok(s) = core::str::from_utf8(&h_buf[..5]) {
            self.clock.set_str(s);
        }

        // Calcul civil Hinnant pour le calendrier grégorien (0 allocation sur la pile)
        let z = days + 719468;
        let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
        let doe = (z - era * 146097) as u32;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let mut _y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        if m <= 2 { _y += 1; }
        let w = ((days + 3) % 7).rem_euclid(7) as usize; // 0=Lundi .. 6=Dimanche

        const DAYS_FR: [&str; 7] = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"];
        const MONTHS_FR: [&str; 12] = ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"];

        let d_name = DAYS_FR[w];
        let m_name = MONTHS_FR[((m - 1) as usize).min(11)];

        let mut d_buf = [0u8; 48];
        let mut pos = 0usize;
        let copy_slice = |buf: &mut [u8; 48], pos: &mut usize, src: &[u8]| {
            let rem = 48 - *pos;
            let n = src.len().min(rem);
            buf[*pos..*pos + n].copy_from_slice(&src[..n]);
            *pos += n;
        };
        copy_slice(&mut d_buf, &mut pos, d_name.as_bytes());
        copy_slice(&mut d_buf, &mut pos, b" ");
        if d >= 10 {
            copy_slice(&mut d_buf, &mut pos, &[b'0' + (d / 10), b'0' + (d % 10)]);
        } else {
            copy_slice(&mut d_buf, &mut pos, &[b'0' + d]);
        }
        copy_slice(&mut d_buf, &mut pos, b" ");
        copy_slice(&mut d_buf, &mut pos, m_name.as_bytes());

        if let Ok(s) = core::str::from_utf8(&d_buf[..pos]) {
            self.date.set_str(s);
        }
    }

    pub fn sync_datetime_if_changed(&mut self) {
        let secs = gaia_core::clock::unix_secs_now();
        if secs > 0 {
            self.update_from_epoch_seconds(secs as i64);
        }
    }
}

pub struct AppShellState {
    pub view_mode: ViewMode,
    pub selected_tile: usize,
    pub selected_note: usize,
    pub focus_energy: f32,
    pub last_activity: Instant,
    pub last_back_press: Instant,
    pub last_confirm_press: Instant,
    pub idle_timeout_secs: f32,
    pub pending_launch: LaunchTarget,
    pub detail_view: ChalkboardDetailView,
    pub left_header: ChalkLeftHeaderBuf,
    pub folders: FolderNavigationState,
    pub calendar_weather: CalendarWeatherState,
    pub card_anim: [f32; 7],
    pub parallax: [f32; 2],
    pub parallax_spring: crate::spring2d::Spring2D,
    pub hdmi_focus_secs: f32,
    pub safe_inset: f32,
    pub child_mode: bool,
    pub dpad_history: [u8; 4],
    pub solar: crate::solar_globe::SolarGlobeState,
    pub solar_hud: crate::solar_globe::SolarHudBannerBuf,
    pub future: crate::gaia_future::GaiaFutureState,
    pub solar_tour_active: bool,
    pub solar_tour_progress: f32,
    pub qr_modal_open: bool,
    pub context_menu_open: bool,
    pub context_menu_idx: usize,
    pub qr_url: String,
    pub qr_matrix: [u32; 29],
    pub modules90: crate::modules_90::Modules90State,
    pub washi_screensaver: bool,
    pub header_focus: Option<usize>,
    pub thermal_gov: crate::thermal_governor::ThermalGovernor,
    pub presence: crate::presence_habits::PresenceState,
    pub pomodoro: crate::pomodoro_focus::PomodoroState,
    pub tick_counter: u64,
    pub astro_next: Option<crate::astro_events::AstroEvent>,
    pub sumie_particles: crate::sumie_physics::SumieParticleField,
    pub breathing: crate::breathing_zen::BreathingState,
    pub profiler: crate::frame_profiler::FrameProfiler,
    pub stutter_guard: gaia_core::stutter_guard::StutterGuard,
    pub dev_console: gaia_core::dev_console::DevConsoleDetector,
    pub drs: crate::color_grading::DrsScaler,
    pub uptime_secs: f32,
    pub boot_stable_marked: bool,
    pub prev_view_mode: ViewMode,
    pub prev_solar_active: bool,
    pub ink_fade: f32,
    pub markov: gaia_core::rituals::MarkovPredictor,
}

impl Default for AppShellState {
    fn default() -> Self {
        Self {
            view_mode: ViewMode::HomeGrid,
            selected_tile: 0, // Vidéos (Bento 0) sélectionné par défaut pour un accès média direct immédiat
            selected_note: 0,
            focus_energy: 1.0,
            last_activity: Instant::now(),
            last_back_press: Instant::now(),
            last_confirm_press: Instant::now(),
            idle_timeout_secs: 120.0,
            pending_launch: LaunchTarget::None,
            detail_view: ChalkboardDetailView::default(),
            left_header: ChalkLeftHeaderBuf::default(),
            folders: FolderNavigationState::default(),
            calendar_weather: CalendarWeatherState::default(),
            card_anim: [0.0; 7],
            parallax: [0.0, 0.0],
            parallax_spring: crate::spring2d::Spring2D::new(0.0, 0.0),
            hdmi_focus_secs: 0.0,
            safe_inset: 0.04, // Marge de sécurité 4% anti-overscan TV
            child_mode: false,
            dpad_history: [0; 4],
            solar: crate::solar_globe::SolarGlobeState::default(),
            solar_hud: crate::solar_globe::SolarHudBannerBuf::new(),
            future: crate::gaia_future::GaiaFutureState::default(),
            solar_tour_active: false,
            solar_tour_progress: 0.0,
            qr_modal_open: false,
            context_menu_open: false,
            context_menu_idx: 0,
            qr_url: String::new(),
            qr_matrix: [0u32; 29],
            modules90: crate::modules_90::Modules90State::default(),
            washi_screensaver: true,
            header_focus: None,
            thermal_gov: crate::thermal_governor::ThermalGovernor::default(),
            presence: crate::presence_habits::PresenceState::default(),
            pomodoro: crate::pomodoro_focus::PomodoroState::default(),
            tick_counter: 0,
            astro_next: {
                let atmo = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0);
                crate::astro_events::next_major_event(atmo.day_of_year, 2026)
            },
            sumie_particles: crate::sumie_physics::SumieParticleField::default(),
            breathing: crate::breathing_zen::BreathingState::default(),
            profiler: crate::frame_profiler::FrameProfiler::default(),
            stutter_guard: gaia_core::stutter_guard::StutterGuard::default(),
            dev_console: gaia_core::dev_console::DevConsoleDetector::default(),
            drs: crate::color_grading::DrsScaler::default(),
            uptime_secs: 0.0,
            boot_stable_marked: false,
            prev_view_mode: ViewMode::HomeGrid,
            prev_solar_active: false,
            ink_fade: 0.0,
            markov: gaia_core::rituals::MarkovPredictor::new(),
        }
    }
}

impl AppShellState {
    pub fn toggle_qr_modal(&mut self) {
        self.qr_modal_open = !self.qr_modal_open;
        if self.qr_modal_open {
            let ip = crate::qr_remote::detect_lan_ip();
            let pair_tok = gaia_core::auth_pin::issue_pairing_token();
            let pair_url = crate::qr_remote::build_pairing_url(&ip, 8080, &pair_tok);
            self.qr_matrix = crate::qr_remote::encode_qr_v3_l(&pair_url);
            self.qr_url = format!("http://{}:8080", ip);
        }
    }
    pub fn trigger_solar_tour(&mut self) {
        self.solar_tour_active = true;
        self.solar_tour_progress = 0.0;
    }

    /// Avance l'animation du tour solaire (52 clés en ~18s à cadence uniforme) et retourne le décalage en secondes.
    pub fn tick_solar_tour(&mut self, dt: f32) -> i64 {
        if !self.solar_tour_active {
            return 0;
        }
        self.solar_tour_progress += dt.max(0.001) / 18.0;
        if self.solar_tour_progress >= 1.0 {
            self.solar_tour_active = false;
            self.solar_tour_progress = 0.0;
            return 0;
        }
        let p = self.solar_tour_progress.clamp(0.0, 1.0);
        (p * 86_400.0).round() as i64
    }
}

impl AppShellState {
    pub fn tick(&mut self, dt: f32) {
        self.solar.tick(dt);
        self.safe_inset = crate::convars::get_overscan_inset();
        self.future.settings.font_scale = crate::convars::get_font_scale_factor();
        let wx = crate::live_weather::read_live_weather_snapshot();
        let temp_c = if wx.ready { wx.current_temp_c } else { 0.0 };
        let in_games = self.folders.active_folder == crate::folders::ActiveFolderKind::Games;
        self.future.tick(dt, temp_c, in_games);
        let dt_c = dt.clamp(0.001, 0.05);
        if self.view_mode != self.prev_view_mode || self.solar.active != self.prev_solar_active {
            self.ink_fade = 1.0;
            self.prev_view_mode = self.view_mode;
            self.prev_solar_active = self.solar.active;
        }
        if self.ink_fade > 0.0 {
            self.ink_fade = (self.ink_fade - dt_c / 0.28).max(0.0);
        }
        self.tick_counter = self.tick_counter.wrapping_add(1);
        self.uptime_secs += dt_c;
        if !self.boot_stable_marked && self.uptime_secs >= 15.0 {
            self.boot_stable_marked = true;
            let _ = crate::gaia_persist::mark_boot_stable();
            crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 101, "Boot stable 15s (SafeMode OK)");
        }
        self.profiler.record_frame_ms(dt_c * 1000.0);
        if self.last_activity.elapsed().as_secs() < 15 {
            match self.stutter_guard.record_frame(dt_c * 1000.0) {
                gaia_core::stutter_guard::StutterAction::EnableEcoVram => {
                    crate::ring_log::push_log(crate::ring_log::LogLevel::Warn, 201, "StutterGuard: Eco-VRAM ON (>33ms)");
                }
                gaia_core::stutter_guard::StutterAction::RequestTrimMemory => {
                    crate::ring_log::push_log(crate::ring_log::LogLevel::Warn, 202, "StutterGuard: TrimMemory requested");
                }
                gaia_core::stutter_guard::StutterAction::Recovered => {
                    crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 203, "StutterGuard: FPS recovered");
                }
                gaia_core::stutter_guard::StutterAction::None => {}
            }
        }
        crate::convars::publish_frame_telemetry(self.profiler.avg_fps(), self.profiler.p99_ms);
        self.drs.update(self.profiler.avg_ms);
        self.breathing.tick(dt_c);
        let toast_on = self.future.notifications.items.iter().any(|n| n.active);
        #[cfg(not(test))]
        crate::room_acoustics::DUCKING_ACTIVE.store(toast_on, std::sync::atomic::Ordering::Relaxed);
        #[cfg(test)]
        let _ = toast_on;
        #[cfg(not(test))]
        if self.tick_counter % 3600 == 120 && crate::automation_links::is_auto_rules_enabled() {
            let atmo_r = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0);
            let hr = (atmo_r.hour_f.floor() as u8).min(23);
            let soc_t = crate::hardware::read_soc_temp_celsius();
            let playing = crate::renderer::has_now_playing();
            for act in gaia_core::rituals::eval_rules(&gaia_core::rituals::DEFAULT_LOCAL_RULES, hr, soc_t, playing) {
                match act {
                    gaia_core::rituals::RuleAction::EnableNightDrc => {
                        crate::convars::apply_convar("gaia_drc", "1");
                    }
                    gaia_core::rituals::RuleAction::SetTargetFps30 => {
                        crate::convars::apply_convar("gaia_target_fps", "30");
                    }
                    gaia_core::rituals::RuleAction::SetTheme(thm) => {
                        crate::convars::apply_convar("gaia_theme", thm);
                    }
                }
            }
        }
        let doy_approx = ((self.tick_counter / 86400) % 365 + 1) as u16;
        let _ = doy_approx;
        if self.modules90.is_active(82) {
            let atmo_doy = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0).day_of_year;
            self.sumie_particles.tick(dt_c, atmo_doy);
        }

        // Synchronisation Pomodoro (#79) + notifications & carillon OPL2
        let pomo_req = crate::pomodoro_focus::POMODORO_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
        if pomo_req && self.pomodoro.phase == crate::pomodoro_focus::PomodoroPhase::Idle {
            self.pomodoro.start();
        } else if !pomo_req && self.pomodoro.phase != crate::pomodoro_focus::PomodoroPhase::Idle {
            self.pomodoro.stop();
        }
        if let Some((title, msg)) = self.pomodoro.tick(dt_c) {
            crate::audio::trigger_zen_chime();
            let mode = match self.pomodoro.phase {
                crate::pomodoro_focus::PomodoroPhase::Work => crate::binaural_engine::BinauralMode::Focus,
                _ => crate::binaural_engine::BinauralMode::Alpha,
            };
            crate::binaural_engine::set_binaural_mode(mode);
            self.future.notifications.push(title, msg, self.pomodoro.phase.accent_rgb(), 4.5);
        }

        // Gouverneur thermique + contexte musical génératif (toutes les ~120 frames, 0-alloc)
        if self.tick_counter % 120 == 1 {
            let atmo = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0);
            let soc_c = crate::hardware::read_soc_temp_celsius();
            crate::generative_music::set_context(atmo.hour_f, atmo.day_of_year, soc_c);
            if let Some((_old, new_tier)) = self.thermal_gov.update(soc_c, self.tick_counter) {
                crate::ring_log::push_log(
                    if new_tier.should_alert() { crate::ring_log::LogLevel::Error } else { crate::ring_log::LogLevel::Warn },
                    200 + (new_tier as u16),
                    new_tier.label(),
                );
                if new_tier.should_alert() {
                    self.future.notifications.push("Alerte Thermique SoC", new_tier.label(), [0.98, 0.35, 0.25], 5.0);
                }
            }
            self.astro_next = crate::astro_events::next_major_event(atmo.day_of_year, 2026);
        }

        // Détection de présence & apprentissage d'habitudes IR/BT
        let hour_now = (crate::day_cycle::compute_real_day_atmosphere(-5, 0.0).hour_f as u8).min(23);
        self.presence.tick(dt_c, self.tick_counter, hour_now, 1);

        if let Some((title, msg)) = self.modules90.tick(dt_c) {
            self.future.notifications.push(title, msg, [0.35, 0.88, 0.98], 3.5);
            crate::notif_toast::push(&format!("{} : {}", title, msg), crate::notif_toast::NotifKind::Success);
            crate::audio::trigger_zen_chime();
        }
        self.folders.tick(dt_c);
        self.focus_energy = (self.focus_energy + (1.0 - self.focus_energy) * 8.0 * dt).clamp(0.0, 1.0);
        for i in 0..7 {
            let target = if self.view_mode == ViewMode::HomeGrid && self.selected_tile == i { 1.0 } else { 0.0 };
            self.card_anim[i] += (target - self.card_anim[i]) * (12.0 * dt_c).min(1.0);
        }

        // Caméra fixe : aucun mouvement du décor lors du changement de tuile
        self.parallax = [0.0, 0.0];

        let on_hdmi_tile = self.view_mode == ViewMode::HomeGrid
            && !self.folders.is_open()
            && self.selected_tile == 2;
        if on_hdmi_tile {
            let prev = self.hdmi_focus_secs;
            self.hdmi_focus_secs += dt_c;
            if prev < 1.2 && self.hdmi_focus_secs >= 1.2 {
                crate::ipc_ram::send_abstract_ipc("PIP:ON");
            }
        } else if self.hdmi_focus_secs > 0.0 {
            if self.hdmi_focus_secs >= 1.2 {
                crate::ipc_ram::send_abstract_ipc("PIP:OFF");
            }
            self.hdmi_focus_secs = 0.0;
        }

        if self.view_mode == ViewMode::HomeGrid && !self.folders.is_open() && !self.qr_modal_open && !self.modules90.open
            && self.last_activity.elapsed().as_secs_f32() >= self.idle_timeout_secs {
                self.view_mode = ViewMode::ChalkboardScreensaver;
                self.detail_view.open = false;
                self.focus_energy = 1.0;
            }
    }

    pub fn notify_activity(&mut self) {
        self.last_activity = Instant::now();
        #[cfg(not(test))]
        crate::presence_habits::INPUT_EVENT_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.sumie_particles.apply_nav_impulse(0.25, -0.08);
    }

    /// 6. Mode Enfant / Verrouillage Rapide : Séquence D-Pad secrète (Haut, Haut, Bas, Droite)
    pub fn record_dpad(&mut self, code: u8) -> bool {
        self.dpad_history[0] = self.dpad_history[1];
        self.dpad_history[1] = self.dpad_history[2];
        self.dpad_history[2] = self.dpad_history[3];
        self.dpad_history[3] = code;

        // Détection de la combinaison secrète : [Haut=19, Haut=19, Bas=20, Droite=22]
        if self.dpad_history == [19, 19, 20, 22] {
            self.child_mode = !self.child_mode;
            self.dpad_history = [0; 4];
            log::info!("GAIA-CHILD-MODE-TOGGLE : Mode Enfant = {}", self.child_mode);
            return true;
        }
        if self.modules90.is_active(40) {
            crate::notif_toast::push(&format!("Diagnostic Touche : keyCode={}", code), crate::notif_toast::NotifKind::Info);
        }
        false
    }

    pub fn nav_left(&mut self) {
        self.notify_activity();
        self.record_dpad(21);
        if self.folders.is_open() {
            self.folders.move_grid(-1, 0);
            return;
        }

        if self.view_mode == ViewMode::HomeGrid {
            if let Some(hf) = self.header_focus {
                self.header_focus = Some((hf + 3) % 4);
            } else {
                self.selected_tile = crate::tile_config::navigate_bento_custom(self.selected_tile, crate::bento_layout::Dir::Left);
            }
            self.focus_energy = 0.4;
        } else if self.view_mode == ViewMode::ChalkboardScreensaver && self.detail_view.open && self.selected_note == 6 {
            self.solar.apply_stick_or_dpad(-1.0, 0.0, 0.0, 0.033);
        } else if self.view_mode == ViewMode::ChalkboardScreensaver && !self.detail_view.open && crate::renderer::has_now_playing() {
            crate::ipc_ram::send_abstract_ipc("MEDIA:PREV");
            crate::notif_toast::push("⏮ Piste précédente", crate::notif_toast::NotifKind::Info);
        } else {
            if self.detail_view.open {
                self.detail_view.open = false;
            } else if self.selected_note < 4 {
                self.selected_note = 6; // Méditation -> Carte du Monde
            } else if self.selected_note == 6 {
                self.selected_note = 4; // Carte du Monde -> Horloge Craie
            } else {
                self.view_mode = ViewMode::HomeGrid;
            }
        }
    }

    pub fn nav_right(&mut self) {
        self.notify_activity();
        self.record_dpad(22);
        if self.folders.is_open() {
            self.folders.move_grid(1, 0);
            return;
        }

        if self.view_mode == ViewMode::HomeGrid {
            if let Some(hf) = self.header_focus {
                self.header_focus = Some((hf + 1) % 4);
            } else {
                self.selected_tile = crate::tile_config::navigate_bento_custom(self.selected_tile, crate::bento_layout::Dir::Right);
            }
            self.focus_energy = 0.4;
        } else if self.view_mode == ViewMode::ChalkboardScreensaver && self.detail_view.open && self.selected_note == 6 {
            self.solar.apply_stick_or_dpad(1.0, 0.0, 0.0, 0.033);
        } else if self.view_mode == ViewMode::ChalkboardScreensaver && !self.detail_view.open && crate::renderer::has_now_playing() {
            crate::ipc_ram::send_abstract_ipc("MEDIA:NEXT");
            crate::notif_toast::push("⏭ Piste suivante", crate::notif_toast::NotifKind::Info);
        } else {
            if self.detail_view.open {
                self.detail_view.open = false;
            } else if self.selected_note == 4 || self.selected_note == 5 {
                self.selected_note = 6; // Horloge/Météo -> Carte du Monde
            } else if self.selected_note == 6 {
                self.selected_note = 0; // Carte du Monde -> Notes Méditation
            }
        }
    }

    pub fn nav_up(&mut self) {
        self.notify_activity();
        self.record_dpad(19);
        if self.folders.is_open() {
            self.folders.move_grid(0, -1);
            return;
        }
        if self.context_menu_open {
            self.context_menu_idx = (self.context_menu_idx + 2) % 3;
            return;
        }

        if self.view_mode == ViewMode::HomeGrid {
            if self.header_focus.is_none() {
                let next = crate::tile_config::navigate_bento_custom(self.selected_tile, crate::bento_layout::Dir::Up);
                if next == self.selected_tile {
                    // Rangée 1 (0,1,2) → header ; rangée 2 (5,6,7) → rangée 1
                    self.markov.record_transition(self.selected_tile);
        crate::convars::record_patina_open(self.selected_tile);
        let pred = self.markov.predict_next(self.selected_tile).unwrap_or(0);
        PREDICTED_TILE.store(pred, std::sync::atomic::Ordering::Relaxed);

        match self.selected_tile {
                        5 => self.selected_tile = 0, // GAIA Modules → Vidéos
                        6 => self.selected_tile = 1, // Paramètres → Jeux
                        7 => self.selected_tile = 2, // Apps → Sources TV
                        0 => self.header_focus = Some(0),
                        1 => self.header_focus = Some(1),
                        2 => self.header_focus = Some(2),
                        _ => self.header_focus = Some(3),
                    }
                } else {
                    self.selected_tile = next;
                }
            }
            self.focus_energy = 0.4;
        } else if self.view_mode == ViewMode::ChalkboardScreensaver && self.detail_view.open && self.selected_note == 6 {
            self.solar.apply_stick_or_dpad(0.0, 1.0, 0.0, 0.033);
        } else {
            self.selected_note = if self.selected_note == 0 { 6 } else { self.selected_note - 1 };
            self.detail_view.selected_note = self.selected_note;
        }
    }

    pub fn nav_down(&mut self) {
        self.notify_activity();
        self.record_dpad(20);
        if self.folders.is_open() {
            self.folders.move_grid(0, 1);
            return;
        }
        if self.context_menu_open {
            self.context_menu_idx = (self.context_menu_idx + 1) % 3;
            return;
        }

        if self.view_mode == ViewMode::HomeGrid {
            if let Some(hf) = self.header_focus.take() {
                // header → rangée 1 (Vidéos/Jeux/Sources TV)
                self.selected_tile = match hf {
                    0 => 0, // QR   → Vidéos
                    1 => 1, // 24h  → Jeux
                    2 => 2, // 3D   → Sources TV
                    _ => 4, // VPN  → Météo Québec
                };
            } else {
                self.selected_tile = crate::tile_config::navigate_bento_custom(self.selected_tile, crate::bento_layout::Dir::Down);
            }
            self.focus_energy = 0.4;
        } else if self.view_mode == ViewMode::ChalkboardScreensaver && self.detail_view.open && self.selected_note == 6 {
            self.solar.apply_stick_or_dpad(0.0, -1.0, 0.0, 0.033);
        } else {
            self.selected_note = (self.selected_note + 1) % 7;
            self.detail_view.selected_note = self.selected_note;
        }
    }

    pub fn on_confirm(&mut self) -> LaunchTarget {
        let now = Instant::now();
        if now.duration_since(self.last_confirm_press).as_millis() < 220 {
            return LaunchTarget::None;
        }
        self.last_confirm_press = now;
        self.notify_activity();

        if self.context_menu_open {
            self.context_menu_open = false;
            self.focus_energy = 1.0;
            match self.context_menu_idx {
                0 => {} // Ouvrir la tuile
                1 => {
                    let _ = crate::tile_config::set_tile_hidden(self.selected_tile, true);
                    self.selected_tile = crate::tile_config::first_visible_tile();
                    crate::notif_toast::push("Tuile masquée", crate::notif_toast::NotifKind::Info);
                    return LaunchTarget::None;
                }
                _ => {
                    crate::tile_config::reset_all();
                    crate::notif_toast::push("Tuiles réinitialisées", crate::notif_toast::NotifKind::Info);
                    return LaunchTarget::None;
                }
            }
        }
        if self.folders.is_open() {
            if self.folders.active_folder == ActiveFolderKind::DlnaBrowser {
                match crate::dlna_tv::activate_index(self.folders.selected_idx) {
                    crate::dlna_tv::DlnaActivateResult::EnteredFolder
                    | crate::dlna_tv::DlnaActivateResult::Refreshing => {
                        self.folders.selected_idx = 0;
                    }
                    crate::dlna_tv::DlnaActivateResult::PlayMedia { title, url } => {
                        crate::ipc_ram::send_abstract_ipc(&format!("PLAY_MEDIA:{}", url));
                        crate::notif_toast::push(
                            &format!("Lecture DLNA : {}", title),
                            crate::notif_toast::NotifKind::Success,
                        );
                        self.folders.close();
                    }
                    crate::dlna_tv::DlnaActivateResult::Noop => {}
                }
                return LaunchTarget::None;
            }
            let target = self.folders.current_launch_target();
            if target == LaunchTarget::SystemAction("gaia_dlna_browser") {
                self.folders.open(ActiveFolderKind::DlnaBrowser);
                crate::dlna_tv::open_and_scan();
                self.focus_energy = 1.0;
                return LaunchTarget::None;
            }
            let keep_open = matches!(target, LaunchTarget::SystemAction(act) if act.starts_with("store_dl:"));
            if !keep_open {
                self.folders.close();
            }
            self.pending_launch = target;
            if let LaunchTarget::SystemAction(act) = target {
                if act == "gaia_globe" || act == "start_globe" {
                    self.view_mode = ViewMode::ChalkboardScreensaver;
                    self.detail_view.open = true;
                    self.selected_note = 6;
                    self.solar.active = true;
                }
            }
            return target;
        }

        if self.view_mode == ViewMode::ChalkboardScreensaver {
            if !self.detail_view.open && self.selected_note != 6 && crate::renderer::has_now_playing() {
                crate::ipc_ram::send_abstract_ipc("MEDIA:PLAY_PAUSE");
                crate::notif_toast::push("⏯ Lecture / Pause", crate::notif_toast::NotifKind::Info);
                self.focus_energy = 0.7;
                return LaunchTarget::None;
            }
            self.detail_view.selected_note = self.selected_note % SCREENSAVER_NOTES.len();
            self.detail_view.open = !self.detail_view.open;
            if self.selected_note == 6 {
                self.solar.active = self.detail_view.open;
            }
            self.focus_energy = 1.0;
            return LaunchTarget::None;
        }

        if self.view_mode == ViewMode::HomeGrid {
            if let Some(hf) = self.header_focus {
                match hf {
                    0 => self.toggle_qr_modal(),
                    1 => self.trigger_solar_tour(),
                    2 => {
                        self.view_mode = ViewMode::ChalkboardScreensaver;
                        self.selected_note = 6;
                        self.detail_view.open = true;
                        self.detail_view.selected_note = 6;
                        self.solar.active = true;
                        self.header_focus = None;
                    }
                    _ => {
                        let cur = crate::vpn_tunnel::get_status().region;
                        let next = match cur {
                            crate::vpn_tunnel::VpnRegion::Off => crate::vpn_tunnel::VpnRegion::Qc,
                            crate::vpn_tunnel::VpnRegion::Qc => crate::vpn_tunnel::VpnRegion::Fr,
                            crate::vpn_tunnel::VpnRegion::Fr => crate::vpn_tunnel::VpnRegion::Off,
                        };
                        let _ = crate::vpn_tunnel::request_switch(next);
                    }
                }
                self.focus_energy = 1.0;
                return LaunchTarget::None;
            }
        }

        self.markov.record_transition(self.selected_tile);
        crate::convars::record_patina_open(self.selected_tile);
        let pred = self.markov.predict_next(self.selected_tile).unwrap_or(0);
        PREDICTED_TILE.store(pred, std::sync::atomic::Ordering::Relaxed);

        match self.selected_tile {
            0 => {
                // Videos : Dossier Vidéos (Bento 0)
                crate::folders::refresh_video_availability_mask();
                self.folders.open(ActiveFolderKind::Video);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            1 => {
                // Games : Dossier Jeux 36 Titres (Bento 1)
                self.folders.open(ActiveFolderKind::Games);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            2 => {
                // Sources TV : Dossier Sélecteur HDMI 1/2/3 (Bento 2)
                self.folders.open(ActiveFolderKind::TvInputs);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            3 => {
                // Calendar : Vue Détaillée Agenda Google (Bento 3)
                self.folders.open(ActiveFolderKind::CalendarDetail);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            4 => {
                // Météo Québec : Vue Détaillée Éphéméride & Météo (Bento 4)
                self.folders.open(ActiveFolderKind::WeatherDetail);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            5 => {
                // GAIA Modules : Smart Home & Wake-on-LAN PC (Bento 5)
                #[cfg(target_os = "android")]
                crate::wol::wake_target_pc();
                self.folders.open(ActiveFolderKind::Gaia);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            6 => {
                // Paramètres GAIA-TV : Calendrier, Météo, Cycle Horaire & Android TV (Bento 6)
                self.folders.open(ActiveFolderKind::Settings);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            7 => {
                // Apps & Store : Applications Android installées + Catalogue Store (Bento 7)
                self.folders.open(ActiveFolderKind::Apps);
                self.focus_energy = 1.0;
                LaunchTarget::None
            }
            _ => LaunchTarget::None,
        }
    }

    pub fn toggle_context_menu(&mut self) {
        if self.view_mode == ViewMode::HomeGrid && !self.folders.is_open() && !self.qr_modal_open {
            self.context_menu_open = !self.context_menu_open;
            self.context_menu_idx = 0;
            self.notify_activity();
        }
    }

    pub fn on_back(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_back_press).as_millis() < 350 {
            return;
        }
        self.last_back_press = now;
        self.on_back_immediate();
    }

    fn on_back_immediate(&mut self) {
        self.notify_activity();

        if self.qr_modal_open {
            self.qr_modal_open = false;
            self.focus_energy = 1.0;
            return;
        }
        if self.modules90.open {
            self.modules90.open = false;
            self.focus_energy = 1.0;
            return;
        }
        if self.header_focus.take().is_some() {
            self.focus_energy = 1.0;
            return;
        }
        if self.context_menu_open {
            self.context_menu_open = false;
            self.focus_energy = 1.0;
            return;
        }
        if self.folders.active_folder != crate::folders::ActiveFolderKind::None
            && self.folders.transition.target > 0.5
        {
            if self.folders.active_folder == ActiveFolderKind::DlnaBrowser
                && crate::dlna_tv::navigate_back()
            {
                self.folders.selected_idx = 0;
                self.focus_energy = 1.0;
                return;
            }
            self.folders.close();
            self.focus_energy = 1.0;
            return;
        }

        if self.view_mode == ViewMode::ChalkboardScreensaver {
            if self.detail_view.open {
                self.detail_view.open = false;
                self.solar.active = false;
            } else {
                self.view_mode = ViewMode::HomeGrid;
            }
        } else {
            self.view_mode = ViewMode::ChalkboardScreensaver;
            self.detail_view.open = false;
        }
        self.focus_energy = 1.0;
    }

    pub fn current_focus_uv(&self) -> [f32; 2] {
        if self.view_mode == ViewMode::ChalkboardScreensaver {
            match self.selected_note {
                0 => [0.7138, 0.7954],
                1 => [0.6690, 0.6991],
                2 => [0.6297, 0.6028],
                3 => [0.6104, 0.4074],
                _ => [0.7138, 0.7954],
            }
        } else {
            let r = crate::tile_config::effective_rect(self.selected_tile.min(7));
        [r.cx() / 1920.0, r.cy() / 1080.0]
        }
    }

    /// Vue unifiée de l'écran actif (machine à états unique + pile retour cohérente, Lot 13.8).
    pub fn active_screen(&self) -> Screen {
        if self.context_menu_open {
            Screen::ContextMenu
        } else if self.qr_modal_open {
            Screen::QrModal
        } else if self.modules90.open {
            Screen::Modules90
        } else if self.solar.active {
            Screen::SolarGlobe
        } else if self.folders.active_folder != crate::folders::ActiveFolderKind::None
            && self.folders.transition.target > 0.5
        {
            Screen::Folder(self.folders.active_folder)
        } else if self.view_mode == ViewMode::ChalkboardScreensaver {
            if self.detail_view.open {
                Screen::Detail
            } else {
                Screen::Screensaver
            }
        } else {
            Screen::Home
        }
    }

    /// Dépile l'écran courant d'un niveau vers son parent logique et retourne le nouvel écran actif.
    pub fn pop_screen(&mut self) -> Screen {
        self.on_back_immediate();
        self.active_screen()
    }
}

/// Machine à états unifiée des écrans de GAIA-TV OS (Lot 13.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Folder(crate::folders::ActiveFolderKind),
    QrModal,
    Modules90,
    ContextMenu,
    Screensaver,
    Detail,
    SolarGlobe,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deterministic_soak_10k_frames() {
        let mut shell = AppShellState::default();
        shell.modules90.execute_module(82); // Sumi-e particles
        shell.modules90.execute_module(49); // Cardiac breathing
        shell.modules90.execute_module(79); // Pomodoro
        shell.modules90.execute_module(6);  // Generative music

        for i in 0..10_000u32 {
            if i % 250 == 0 {
                shell.notify_activity();
            }
            shell.tick(0.016);
        }

        assert!(shell.tick_counter == 10_000);
        assert!(shell.boot_stable_marked, "160s uptime must mark boot stable");
        assert!(shell.drs.scale >= 0.75 && shell.drs.scale <= 1.0);
        assert!(shell.profiler.avg_fps() > 50.0);

        // Test accessibilité des boutons du header haut via D-Pad (depuis Météo Québec tile 4 en haut)
        shell.selected_tile = 4;
        shell.header_focus = None;
        shell.nav_up();
        assert_eq!(shell.header_focus, Some(3));
        shell.nav_left();
        assert_eq!(shell.header_focus, Some(2));
        shell.nav_left();
        assert_eq!(shell.header_focus, Some(1));
        shell.nav_left();
        assert_eq!(shell.header_focus, Some(0));
        shell.nav_down();
        assert_eq!(shell.header_focus, None);
        assert_eq!(shell.selected_tile, 0);

        // Clean up global atomics after test
        crate::breathing_zen::BREATHING_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::pomodoro_focus::POMODORO_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::generative_music::GENERATIVE_MUSIC_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::procedural_art::PROCEDURAL_ART_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::room_acoustics::DUCKING_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    #[test]
    fn test_unified_screen_state_machine_dpad_sequence() {
        let mut shell = AppShellState::default();
        assert_eq!(shell.active_screen(), Screen::Home);

        // 1. Modale QR -> Retour -> Home
        shell.toggle_qr_modal();
        assert_eq!(shell.active_screen(), Screen::QrModal);
        assert_eq!(shell.pop_screen(), Screen::Home);

        // 2. Modules 90 -> Retour -> Home
        shell.modules90.open = true;
        assert_eq!(shell.active_screen(), Screen::Modules90);
        assert_eq!(shell.pop_screen(), Screen::Home);

        // 3. Dossier Vidéos -> Retour -> Home
        shell.folders.open(crate::folders::ActiveFolderKind::Video);
        assert_eq!(
            shell.active_screen(),
            Screen::Folder(crate::folders::ActiveFolderKind::Video)
        );
        assert_eq!(shell.pop_screen(), Screen::Home);

        // 4. Veille -> Fiche détail -> Retour -> Veille -> Retour -> Home
        shell.view_mode = ViewMode::ChalkboardScreensaver;
        shell.detail_view.open = true;
        assert_eq!(shell.active_screen(), Screen::Detail);
        assert_eq!(shell.pop_screen(), Screen::Screensaver);
        assert_eq!(shell.pop_screen(), Screen::Home);
    }
}

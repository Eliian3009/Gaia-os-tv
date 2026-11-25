//! GAIA-TV OS — Architecture Phases 7 à 20 (gaia_future.rs)
//! Module zéro-allocation par frame calibré sur les limites matérielles de la TV TCL
//! (Realtek RTD2875P, PowerVR BXE-4-32 ES 3.0 TBDR, 1.5 Go RAM / < 35 Mo PSS)
//! et déployé sur PC Desktop pour tests interactifs complets.

#![allow(dead_code)]

use crate::app_shell::FixedText48;

/// Phase 7 & 18 : Profils colorimétriques & HDR calibrés dalle TCL / Desktop
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorProfile {
    Standard,
    CinemaNocturne,
    JeuAllm,
    JourLumineux,
}

impl ColorProfile {
    pub fn next(self) -> Self {
        match self {
            Self::Standard => Self::CinemaNocturne,
            Self::CinemaNocturne => Self::JeuAllm,
            Self::JeuAllm => Self::JourLumineux,
            Self::JourLumineux => Self::Standard,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard 4K",
            Self::CinemaNocturne => "Cinéma Nocturne",
            Self::JeuAllm => "Jeu ALLM (<1ms)",
            Self::JourLumineux => "Jour Lumineux",
        }
    }

    pub fn exposure_bias(self) -> f32 {
        match self {
            Self::Standard => 1.00,
            Self::CinemaNocturne => 0.88,
            Self::JeuAllm => 1.06,
            Self::JourLumineux => 1.14,
        }
    }
}

/// Phase 7 : Paramètres natifs in-app
#[derive(Clone, Copy, Debug)]
pub struct GaiaSettingsState {
    pub color_profile: ColorProfile,
    pub weather_fx_scale: f32,
    pub ambilight_preset: usize,
    pub simulated_hour: Option<f32>,
    pub crt_scanlines: bool, // Phase 13
    pub font_scale: f32,     // Phase 15 A11y (1.0 .. 1.4)
    pub high_contrast: bool, // Phase 15 A11y
}

impl Default for GaiaSettingsState {
    fn default() -> Self {
        Self {
            color_profile: ColorProfile::Standard,
            weather_fx_scale: 1.0,
            ambilight_preset: 0,
            simulated_hour: None,
            crt_scanlines: false,
            font_scale: 1.0,
            high_contrast: false,
        }
    }
}

/// Phase 8 : Routines déterministes & Notifications Glass (file fixe 4 emplacements)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveRoutine {
    VeilleDiurne,
    CinemaSoir,
    JeuAllm,
    AlerteGelQuebec,
}

impl ActiveRoutine {
    pub fn label(self) -> &'static str {
        match self {
            Self::VeilleDiurne => "Veille Diurne",
            Self::CinemaSoir => "Cinéma du Soir",
            Self::JeuAllm => "Jeu ALLM Actif",
            Self::AlerteGelQuebec => "Alerte Gel Québec",
        }
    }
}

#[derive(Clone, Copy)]
pub struct GlassNotification {
    pub active: bool,
    pub title: FixedText48,
    pub body: FixedText48,
    pub ttl_sec: f32,
    pub accent: [f32; 3],
}

impl Default for GlassNotification {
    fn default() -> Self {
        Self {
            active: false,
            title: FixedText48::default(),
            body: FixedText48::default(),
            ttl_sec: 0.0,
            accent: [0.38, 0.72, 0.98],
        }
    }
}

pub struct NotificationQueue {
    pub items: [GlassNotification; 4],
}

impl Default for NotificationQueue {
    fn default() -> Self {
        Self {
            items: [GlassNotification::default(); 4],
        }
    }
}

impl NotificationQueue {
    pub fn push(&mut self, title: &str, body: &str, accent: [f32; 3], ttl_sec: f32) {
        // Décale pour garder la notification la plus récente à l'index 0
        for i in (1..self.items.len()).rev() {
            self.items[i] = self.items[i - 1];
        }
        let mut n = GlassNotification::default();
        n.active = true;
        n.title.set_str(title);
        n.body.set_str(body);
        n.ttl_sec = ttl_sec;
        n.accent = accent;
        self.items[0] = n;
    }

    pub fn tick(&mut self, dt: f32) {
        for item in &mut self.items {
            if item.active {
                item.ttl_sec -= dt;
                if item.ttl_sec <= 0.0 {
                    item.active = false;
                }
            }
        }
    }

    pub fn active_toast(&self) -> Option<&GlassNotification> {
        self.items.iter().find(|n| n.active)
    }
}

/// Phase 9 : Audio FFT 32 bandes & Enveloppe Ambilight
#[derive(Clone, Copy)]
pub struct AudioFftState {
    pub bands: [f32; 32],
    pub energy: f32,
}

impl Default for AudioFftState {
    fn default() -> Self {
        Self {
            bands: [0.0; 32],
            energy: 0.0,
        }
    }
}

/// Phase 10 : Widgets déclaratifs & Packs diurnes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePackId {
    FujiUltraHd,
    KyotoAutomne,
    AlpesSuisses,
}

#[derive(Clone, Copy)]
pub struct DeclarativeWidget {
    pub title: &'static str,
    pub value: FixedText48,
    pub accent_rgb: [f32; 3],
}

/// Phase 11 : Paramètres atmosphériques légers (< 10 ALU)
#[derive(Clone, Copy, Debug)]
pub struct AtmoLightConfig {
    pub valley_mist: f32,
    pub lunar_rim: f32,
}

impl Default for AtmoLightConfig {
    fn default() -> Self {
        Self {
            valley_mist: 0.24,
            lunar_rim: 0.40,
        }
    }
}

/// Phase 12 : Domotique Home Assistant / Matter & Caméra PiP MediaCodec
#[derive(Clone, Copy)]
pub struct SmartHomeEntity {
    pub name: &'static str,
    pub active: bool,
    pub value_c_or_pct: i16,
}

#[derive(Clone, Copy, Default)]
pub struct CameraPipState {
    pub open: bool,
    pub source_name: FixedText48,
}

/// Phase 13 & 14 : Rétro-gaming synchro LAN & Déport PC
#[derive(Clone, Copy, Default)]
pub struct LanOffloadState {
    pub pc_online: bool,
    pub saves_synced: bool,
    pub encrypted_vault_ready: bool,
}

/// Phase 15 & 20 : Watchdog Mémoire & Overlay Diagnostic
#[derive(Clone, Copy)]
pub struct DiagnosticOverlayState {
    pub visible: bool,
    pub fps: f32,
    pub frametime_ms: f32,
    pub estimated_pss_mb: f32,
    pub degrad_active: bool,
}

impl Default for DiagnosticOverlayState {
    fn default() -> Self {
        Self {
            visible: false,
            fps: 60.0,
            frametime_ms: 16.6,
            estimated_pss_mb: 31.4,
            degrad_active: false,
        }
    }
}

/// Phase 16 : Profils Multi-Utilisateurs & Contrôle Parental
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserProfile {
    Principal,
    Enfant,
    Invite,
}

impl UserProfile {
    pub fn next(self) -> Self {
        match self {
            Self::Principal => Self::Enfant,
            Self::Enfant => Self::Invite,
            Self::Invite => Self::Principal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Principal => "Principal",
            Self::Enfant => "Enfant",
            Self::Invite => "Invité",
        }
    }

    pub fn allows_mature_games(self) -> bool {
        matches!(self, Self::Principal)
    }
}

/// Phase 17 : Médiathèque USB/SMB locale
#[derive(Clone, Copy, Debug)]
pub struct MediaIndexSummary {
    pub films_count: u16,
    pub series_count: u16,
    pub music_tracks: u16,
    pub usb_mounted: bool,
}

impl Default for MediaIndexSummary {
    fn default() -> Self {
        Self {
            films_count: 14,
            series_count: 6,
            music_tracks: 48,
            usb_mounted: false,
        }
    }
}

/// Phase 18 : HDMI-CEC & Volume eARC OSD
#[derive(Clone, Copy)]
pub struct CecEarcState {
    pub volume_pct: u8,
    pub muted: bool,
    pub active_hdmi: u8,
    pub osd_timer_sec: f32,
}

impl Default for CecEarcState {
    fn default() -> Self {
        Self {
            volume_pct: 42,
            muted: false,
            active_hdmi: 1,
            osd_timer_sec: 0.0,
        }
    }
}

impl CecEarcState {
    pub fn adjust_volume(&mut self, delta: i8) {
        let v = (self.volume_pct as i16 + delta as i16).clamp(0, 100) as u8;
        self.volume_pct = v;
        self.muted = v == 0;
        self.osd_timer_sec = 2.4;
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.osd_timer_sec = 2.4;
    }
}

/// Phase 19 : Cache Offline-First & Résilience
#[derive(Clone, Copy)]
pub struct OfflineCacheState {
    pub weather_cached: bool,
    pub calendar_cached: bool,
    pub j2000_autonomous: bool,
}

impl Default for OfflineCacheState {
    fn default() -> Self {
        Self {
            weather_cached: true,
            calendar_cached: true,
            j2000_autonomous: true,
        }
    }
}

/// État unifié des Phases 7 à 20 (zéro allocation dynamique)
pub struct GaiaFutureState {
    pub settings: GaiaSettingsState,
    pub routine: ActiveRoutine,
    pub notifications: NotificationQueue,
    pub fft: AudioFftState,
    pub theme_pack: ThemePackId,
    pub atmo_light: AtmoLightConfig,
    pub smart_home: [SmartHomeEntity; 4],
    pub camera_pip: CameraPipState,
    pub lan_offload: LanOffloadState,
    pub diag: DiagnosticOverlayState,
    pub profile: UserProfile,
    pub media_index: MediaIndexSummary,
    pub cec_earc: CecEarcState,
    pub offline: OfflineCacheState,
    frame_accum_dt: f32,
    frame_accum_cnt: u32,
}

impl Default for GaiaFutureState {
    fn default() -> Self {
        Self {
            settings: GaiaSettingsState::default(),
            routine: ActiveRoutine::VeilleDiurne,
            notifications: NotificationQueue::default(),
            fft: AudioFftState::default(),
            theme_pack: ThemePackId::FujiUltraHd,
            atmo_light: AtmoLightConfig::default(),
            smart_home: [
                SmartHomeEntity { name: "Salon LED", active: true, value_c_or_pct: 80 },
                SmartHomeEntity { name: "Thermostat", active: true, value_c_or_pct: 21 },
                SmartHomeEntity { name: "Prise TV", active: true, value_c_or_pct: 100 },
                SmartHomeEntity { name: "Entrée", active: false, value_c_or_pct: 0 },
            ],
            camera_pip: CameraPipState::default(),
            lan_offload: LanOffloadState {
                pc_online: true,
                saves_synced: true,
                encrypted_vault_ready: true,
            },
            diag: DiagnosticOverlayState::default(),
            profile: UserProfile::Principal,
            media_index: MediaIndexSummary::default(),
            cec_earc: CecEarcState::default(),
            offline: OfflineCacheState::default(),
            frame_accum_dt: 0.0,
            frame_accum_cnt: 0,
        }
    }
}

impl GaiaFutureState {
    /// Mise à jour déterministe par frame (0 allocation)
    pub fn tick(&mut self, dt: f32, temp_c: f32, in_games_folder: bool) {
        let dt_c = dt.clamp(0.001, 0.1);
        self.notifications.tick(dt_c);
        if self.cec_earc.osd_timer_sec > 0.0 {
            self.cec_earc.osd_timer_sec = (self.cec_earc.osd_timer_sec - dt_c).max(0.0);
        }

        // Routine déterministe (Phase 8)
        self.routine = if in_games_folder || self.settings.color_profile == ColorProfile::JeuAllm {
            ActiveRoutine::JeuAllm
        } else if temp_c <= -2.0 {
            ActiveRoutine::AlerteGelQuebec
        } else if self.settings.color_profile == ColorProfile::CinemaNocturne {
            ActiveRoutine::CinemaSoir
        } else {
            ActiveRoutine::VeilleDiurne
        };

        // Mesure FPS/Frametime lissée sur 0.5 s (Phase 20)
        self.frame_accum_dt += dt_c;
        self.frame_accum_cnt += 1;
        if self.frame_accum_dt >= 0.5 {
            let avg_dt = self.frame_accum_dt / (self.frame_accum_cnt.max(1) as f32);
            self.diag.frametime_ms = avg_dt * 1000.0;
            self.diag.fps = (1.0 / avg_dt).min(240.0);
            self.diag.degrad_active = self.diag.fps < 48.0;
            self.frame_accum_dt = 0.0;
            self.frame_accum_cnt = 0;
        }
    }

    pub fn cycle_profile(&mut self) {
        self.profile = self.profile.next();
        self.notifications.push(
            "Profil Actif (Phase 16)",
            self.profile.label(),
            [0.38, 0.78, 0.98],
            2.8,
        );
    }

    pub fn cycle_color_profile(&mut self) {
        self.settings.color_profile = self.settings.color_profile.next();
        self.notifications.push(
            "Profil Image (Phase 18)",
            self.settings.color_profile.label(),
            [0.95, 0.76, 0.35],
            2.8,
        );
    }

    pub fn toggle_diag(&mut self) {
        self.diag.visible = !self.diag.visible;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phases_7_to_20_state_machine() {
        let mut s = GaiaFutureState::default();
        assert_eq!(s.profile, UserProfile::Principal);
        s.cycle_profile();
        assert_eq!(s.profile, UserProfile::Enfant);
        assert!(!s.profile.allows_mature_games());

        s.cec_earc.adjust_volume(10);
        assert_eq!(s.cec_earc.volume_pct, 52);
        assert!(s.cec_earc.osd_timer_sec > 2.0);

        s.tick(0.016, -5.0, false);
        assert_eq!(s.routine, ActiveRoutine::AlerteGelQuebec);
        assert!(s.notifications.active_toast().is_some());
    }

    #[test]
    fn test_color_profile_next_and_exposure_bias() {
        let p = ColorProfile::Standard;
        assert!((p.exposure_bias() - 1.00).abs() < 1e-6);

        let p = p.next();
        assert_eq!(p, ColorProfile::CinemaNocturne);
        assert!((p.exposure_bias() - 0.88).abs() < 1e-6);

        let p = p.next();
        assert_eq!(p, ColorProfile::JeuAllm);
        assert!((p.exposure_bias() - 1.06).abs() < 1e-6);

        let p = p.next();
        assert_eq!(p, ColorProfile::JourLumineux);
        assert!((p.exposure_bias() - 1.14).abs() < 1e-6);

        let p = p.next();
        assert_eq!(p, ColorProfile::Standard);
    }

    #[test]
    fn test_notification_queue_fifo_and_ttl() {
        let mut q = NotificationQueue::default();
        assert!(q.active_toast().is_none());

        q.push("T1", "B1", [1.0, 0.0, 0.0], 1.0);
        q.push("T2", "B2", [0.0, 1.0, 0.0], 1.0);
        q.push("T3", "B3", [0.0, 0.0, 1.0], 1.0);
        q.push("T4", "B4", [1.0, 1.0, 0.0], 1.0);
        q.push("T5", "B5", [0.0, 1.0, 1.0], 2.5);

        // Décalage FIFO sur 4 slots : la plus récente à l'index 0, T1 évincée
        assert_eq!(q.items[0].title.as_str(), "T5");
        assert_eq!(q.items[1].title.as_str(), "T4");
        assert_eq!(q.items[2].title.as_str(), "T3");
        assert_eq!(q.items[3].title.as_str(), "T2");
        assert_eq!(q.active_toast().unwrap().title.as_str(), "T5");

        // Expiration TTL des anciennes notifications (1.0s), T5 (2.5s) reste active
        q.tick(1.2);
        assert!(q.items[0].active);
        assert!(!q.items[1].active);
        assert!(!q.items[2].active);
        assert!(!q.items[3].active);
        assert_eq!(q.active_toast().unwrap().title.as_str(), "T5");

        // Expiration complète de T5
        q.tick(1.5);
        assert!(!q.items[0].active);
        assert!(q.active_toast().is_none());
    }

    #[test]
    fn test_cec_earc_clamp_and_toggle_mute() {
        let mut cec = CecEarcState::default();
        assert_eq!(cec.volume_pct, 42);
        assert!(!cec.muted);

        cec.adjust_volume(100);
        assert_eq!(cec.volume_pct, 100);
        assert!(!cec.muted);
        assert!((cec.osd_timer_sec - 2.4).abs() < 1e-6);

        cec.adjust_volume(-127);
        assert_eq!(cec.volume_pct, 0);
        assert!(cec.muted);

        cec.adjust_volume(15);
        assert_eq!(cec.volume_pct, 15);
        assert!(!cec.muted);

        cec.osd_timer_sec = 0.0;
        cec.toggle_mute();
        assert!(cec.muted);
        assert!((cec.osd_timer_sec - 2.4).abs() < 1e-6);

        cec.toggle_mute();
        assert!(!cec.muted);
    }

    #[test]
    fn test_tick_jeu_allm_and_fps_smoothing() {
        let mut s = GaiaFutureState::default();

        // Routine JeuAllm déclenchée par le dossier Jeux
        s.tick(0.016, 20.0, true);
        assert_eq!(s.routine, ActiveRoutine::JeuAllm);

        // Routine JeuAllm déclenchée par le profil colorimétrique
        s.settings.color_profile = ColorProfile::JeuAllm;
        s.tick(0.016, 20.0, false);
        assert_eq!(s.routine, ActiveRoutine::JeuAllm);

        // Lissage FPS nominal (~50 FPS sur fenêtre >= 0.5 s)
        let mut s_fps = GaiaFutureState::default();
        for _ in 0..25 {
            s_fps.tick(0.02, 20.0, false);
        }
        assert!((s_fps.diag.frametime_ms - 20.0).abs() < 0.1);
        assert!((s_fps.diag.fps - 50.0).abs() < 0.2);
        assert!(!s_fps.diag.degrad_active);

        // Lissage FPS dégradé (< 48 FPS => degrad_active = true)
        for _ in 0..20 {
            s_fps.tick(0.03, 20.0, false);
        }
        assert!((s_fps.diag.frametime_ms - 30.0).abs() < 0.1);
        assert!((s_fps.diag.fps - (1.0 / 0.03)).abs() < 0.2);
        assert!(s_fps.diag.degrad_active);
    }
}

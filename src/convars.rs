//! GAIA-TV OS — Système de ConVars & Console Live (inspiré Source / Source 2)
//! Variables de configuration lock-free modifiables à chaud sans recompilation,
//! pilotables depuis la télécommande Web `:8080` (`GET /convar?set=nom&val=...`)
//! ou par raccourcis internes. Zéro allocation dans la boucle de rendu.


use std::sync::atomic::{AtomicU32, Ordering};

/// Descripteur déclaratif d'une ConVar bornée (Lot 13.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConvarSpec {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

macro_rules! define_convars {
    ($( $variant:ident => ($name:literal, $min:expr, $max:expr, $default:expr) ),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Convar {
            $( $variant, )+
        }

        impl Convar {
            pub const ALL: &'static [Convar] = &[ $( Convar::$variant, )+ ];

            pub fn from_name(name: &str) -> Option<Self> {
                match name.trim() {
                    $( $name => Some(Convar::$variant), )+
                    "ambilight" => Some(Convar::Ambilight),
                    _ => None,
                }
            }

            pub const fn spec(self) -> ConvarSpec {
                match self {
                    $( Convar::$variant => ConvarSpec { name: $name, min: $min, max: $max, default: $default }, )+
                }
            }

            #[inline]
            pub const fn name(self) -> &'static str {
                self.spec().name
            }

            #[inline]
            pub fn clamp(self, value: f32) -> f32 {
                let s = self.spec();
                if value.is_nan() { s.default } else { value.clamp(s.min, s.max) }
            }

            pub fn parse_bounded(self, raw: &str) -> Result<f32, &'static str> {
                let t = raw.trim();
                if t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("on") {
                    return Ok(self.clamp(1.0));
                }
                if t.eq_ignore_ascii_case("false") || t.eq_ignore_ascii_case("off") {
                    return Ok(self.clamp(0.0));
                }
                t.parse::<f32>()
                    .map(|v| self.clamp(v))
                    .map_err(|_| "valeur numérique ou booléenne invalide")
            }
        }
    };
}

define_convars! {
    Exposure      => ("gaia_exposure",     0.4,   1.6,   1.0),
    HalfLambert   => ("gaia_halflambert",  0.0,   1.0,   0.45),
    TargetFps     => ("gaia_target_fps",  30.0,  60.0,  60.0),
    Music         => ("gaia_music",        0.0,   1.0,   0.0),
    Binaural      => ("gaia_binaural",     0.0,   1.0,   0.0),
    Drc           => ("gaia_drc",          0.0,   1.0,   0.0),
    Eq            => ("gaia_eq",           0.0,   4.0,   0.0),
    Breath        => ("gaia_breath",       0.0,   1.0,   0.0),
    BreathMode    => ("gaia_breath_mode",  0.0,   1.0,   0.0),
    Pomo          => ("gaia_pomo",         0.0,   1.0,   0.0),
    ColorBlind    => ("gaia_colorblind",   0.0,   3.0,   0.0),
    VirtualBass   => ("gaia_virtual_bass", 0.0,   1.0,   0.0),
    Ducking       => ("gaia_ducking",      0.0,   1.0,   0.0),
    ModTracker    => ("gaia_mod",          0.0,   1.0,   0.0),
    Profile       => ("gaia_profile",      0.0,   2.0,   0.0),
    Hdr10         => ("gaia_hdr10",        0.0,   1.0,   0.0),
    Zen           => ("gaia_zen",          0.0,   1.0,   0.0),
    Crt           => ("gaia_crt",          0.0,   1.0,   0.0),
    Mire          => ("gaia_mire",         0.0,   1.0,   0.0),
    Ambilight     => ("gaia_ambilight",    0.0,   1.0,   0.0),
    Links         => ("gaia_links",        0.0,   1.0,   1.0),
    AutoRules     => ("gaia_auto_rules",   0.0,   1.0,   1.0),
    WeatherFx     => ("gaia_weather_fx",   0.0,   5.0,   0.0),
    Blackout      => ("gaia_blackout",     0.0,   1.0,   0.0),
    NightMode     => ("night_mode",        0.0,   1.0,   0.0),
    AutoNight     => ("gaia_auto_night",   0.0,   1.0,   1.0),
    Theme         => ("gaia_theme",        0.0,   2.0,   2.0),
}

/// Exporte le schéma déclaratif de toutes les ConVars (nom, min, max, défaut) en JSON.
pub fn convar_schema_json() -> String {
    let mut out = String::from("[");
    for (i, c) in Convar::ALL.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let s = c.spec();
        out.push_str(&format!(
            "{{\"name\":\"{}\",\"min\":{},\"max\":{},\"default\":{}}}",
            s.name, s.min, s.max, s.default
        ));
    }
    out.push(']');
    out
}

/// Exposition globale du renderer en millièmes (1000 = 1.00)
pub static CVAR_EXPOSURE_MILLI: AtomicU32 = AtomicU32::new(1000);
/// Intensité Half-Lambert sur le Globe 3D en millièmes (450 = 0.45)
pub static CVAR_HALFLAMBERT_MILLI: AtomicU32 = AtomicU32::new(450);
/// Budget cible PowerVR FPS (60 ou 30)
pub static CVAR_TARGET_FPS: AtomicU32 = AtomicU32::new(60);

static AUTO_NIGHT_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static AUTO_NIGHT_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HDR10_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ZEN_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CRT_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static MIRE_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AMBILIGHT_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AUDIO_BLACKOUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WLED_IP_U32: AtomicU32 = AtomicU32::new(0xFFFF_FFFF);
static LIVE_FPS_X10: AtomicU32 = AtomicU32::new(600);
static LIVE_P99_X10: AtomicU32 = AtomicU32::new(167);
/// 0=Auto (Open-Meteo), 1=Clair, 2=Brouillard, 3=Pluie, 4=Neige, 5=Orage
static WEATHER_FX_OVERRIDE: AtomicU32 = AtomicU32::new(0);

pub fn get_wled_target(port: u16) -> std::net::SocketAddrV4 {
    let ip = std::net::Ipv4Addr::from(WLED_IP_U32.load(Ordering::Relaxed));
    std::net::SocketAddrV4::new(ip, port)
}

pub fn get_wled_ip_str() -> String {
    std::net::Ipv4Addr::from(WLED_IP_U32.load(Ordering::Relaxed)).to_string()
}

pub fn set_wled_ip_str(raw: &str) -> bool {
    let trimmed = raw.trim();
    let ip = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("broadcast") {
        std::net::Ipv4Addr::new(255, 255, 255, 255)
    } else if let Ok(parsed) = trimmed.parse::<std::net::Ipv4Addr>() {
        parsed
    } else {
        return false;
    };
    WLED_IP_U32.store(u32::from(ip), Ordering::Relaxed);
    let path = if cfg!(target_os = "android") {
        crate::paths::WLED_IP_PATH
    } else {
        "wled_ip.txt"
    };
    let _ = std::fs::write(path, ip.to_string());
    true
}

pub fn load_wled_ip_from_disk() {
    let path = if cfg!(target_os = "android") {
        crate::paths::WLED_IP_PATH
    } else {
        "wled_ip.txt"
    };
    if let Ok(s) = std::fs::read_to_string(path) {
        if let Ok(ip) = s.trim().parse::<std::net::Ipv4Addr>() {
            WLED_IP_U32.store(u32::from(ip), Ordering::Relaxed);
        }
    }
}

pub fn publish_frame_telemetry(fps: f32, p99_ms: f32) {
    LIVE_FPS_X10.store((fps.clamp(0.0, 240.0) * 10.0) as u32, Ordering::Relaxed);
    LIVE_P99_X10.store((p99_ms.clamp(0.0, 999.9) * 10.0) as u32, Ordering::Relaxed);
}

pub fn read_frame_telemetry() -> (f32, f32) {
    (
        LIVE_FPS_X10.load(Ordering::Relaxed) as f32 * 0.1,
        LIVE_P99_X10.load(Ordering::Relaxed) as f32 * 0.1,
    )
}

pub fn is_audio_blackout() -> bool {
    AUDIO_BLACKOUT.load(Ordering::Relaxed)
}

pub fn set_audio_blackout(v: bool) {
    AUDIO_BLACKOUT.store(v, Ordering::Relaxed);
    CVAR_TARGET_FPS.store(if v { 15 } else { 60 }, Ordering::Relaxed);
}

pub fn get_weather_fx_override() -> u32 {
    WEATHER_FX_OVERRIDE.load(Ordering::Relaxed)
}

pub fn is_hdr10_enabled() -> bool {
    HDR10_ENABLED.load(Ordering::Relaxed)
}

pub fn is_zen_mode() -> bool {
    ZEN_MODE.load(Ordering::Relaxed)
}

pub fn is_crt_enabled() -> bool {
    CRT_ENABLED.load(Ordering::Relaxed)
}

pub fn set_crt_enabled(v: bool) {
    CRT_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_mire_enabled() -> bool {
    MIRE_ENABLED.load(Ordering::Relaxed)
}

pub fn set_mire_enabled(v: bool) {
    MIRE_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_ambilight_enabled() -> bool {
    AMBILIGHT_ENABLED.load(Ordering::Relaxed)
}

pub fn set_ambilight_enabled(v: bool) {
    AMBILIGHT_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_auto_night_enabled() -> bool {
    AUTO_NIGHT_ENABLED.load(Ordering::Relaxed)
}

pub fn set_auto_night_active(active: bool) {
    AUTO_NIGHT_ACTIVE.store(active, Ordering::Relaxed);
}

pub fn is_auto_night_active() -> bool {
    AUTO_NIGHT_ACTIVE.load(Ordering::Relaxed)
}

#[inline]
pub fn get_exposure_scale() -> f32 {
    (CVAR_EXPOSURE_MILLI.load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.4, 1.6)
}

#[inline]
pub fn get_halflambert_weight() -> f32 {
    (CVAR_HALFLAMBERT_MILLI.load(Ordering::Relaxed) as f32 / 1000.0).clamp(0.0, 1.0)
}

#[inline]
fn persist_if_live() {
    #[cfg(not(test))]
    let _ = crate::gaia_persist::save_live_to_disk();
}

/// Exécute une commande ConVar de type `nom=valeur` ou `(name, val)` et retourne un statut court.
pub fn apply_convar(name: &str, val_str: &str) -> &'static str {
    let v_f32 = val_str.trim().parse::<f32>().ok();
    let v_bool = match val_str.trim() {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    };

    // Configuration ville / courriel (format "gaia_city_set=nom,lat,lon,tz,email")
    if name.trim() == "gaia_city_set" {
        let parts: Vec<&str> = val_str.split(',').collect();
        if parts.len() >= 3 {
            if let (Ok(lat), Ok(lon)) = (parts[1].trim().parse::<f32>(), parts[2].trim().parse::<f32>()) {
                let tz = parts.get(3).copied().unwrap_or("");
                let em = parts.get(4).copied().unwrap_or("");
                return crate::city_config::apply_city(parts[0], lat, lon, tz, em);
            }
        }
        return " ville invalide (nom,lat,lon[,tz,email])";
    }

    match name.trim() {
        "gaia_exposure" => {
            if let Some(v) = v_f32 {
                CVAR_EXPOSURE_MILLI.store((v.clamp(0.4, 1.6) * 1000.0) as u32, Ordering::Relaxed);
                persist_if_live();
                return "gaia_exposure mis a jour";
            }
            "valeur invalide (0.4..1.6)"
        }
        "gaia_halflambert" => {
            if let Some(v) = v_f32 {
                CVAR_HALFLAMBERT_MILLI.store((v.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
                persist_if_live();
                return "gaia_halflambert mis a jour";
            }
            "valeur invalide (0.0..1.0)"
        }
        "gaia_target_fps" => {
            if let Some(v) = v_f32 {
                let fps = if v < 45.0 { 30 } else { 60 };
                CVAR_TARGET_FPS.store(fps, Ordering::Relaxed);
                persist_if_live();
                return "gaia_target_fps mis a jour";
            }
            "valeur invalide (30 ou 60)"
        }
        "gaia_music" => {
            if let Some(b) = v_bool {
                crate::generative_music::GENERATIVE_MUSIC_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_music ON" } else { "gaia_music OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_binaural" => {
            if let Some(b) = v_bool {
                crate::binaural_engine::BINAURAL_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_binaural ON" } else { "gaia_binaural OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_drc" => {
            if let Some(b) = v_bool {
                crate::room_acoustics::DRC_NIGHT_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_drc ON" } else { "gaia_drc OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_eq" => {
            if let Some(v) = v_f32 {
                let idx = (v as usize).min(crate::room_acoustics::EqProfile::ALL.len() - 1);
                crate::room_acoustics::set_eq_profile(crate::room_acoustics::EqProfile::ALL[idx]);
                persist_if_live();
                return crate::room_acoustics::EqProfile::ALL[idx].label();
            }
            "valeur invalide (0..4)"
        }
        "gaia_breath" => {
            if let Some(b) = v_bool {
                crate::breathing_zen::BREATHING_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_breath ON" } else { "gaia_breath OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_breath_mode" => {
            if let Some(v) = v_f32 {
                let mode = if v as u32 == 1 { 1 } else { 0 };
                crate::breathing_zen::BREATH_PATTERN.store(mode, Ordering::Relaxed);
                return if mode == 1 { "Respiration Sommeil 4-7-8" } else { "Respiration Cohérence 5.5s" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_pomo" => {
            if let Some(b) = v_bool {
                crate::pomodoro_focus::POMODORO_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_pomo ON" } else { "gaia_pomo OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_colorblind" => {
            if let Some(v) = v_f32 {
                let (mode, lbl) = match v as u32 {
                    1 => (crate::color_grading::ColorBlindMode::Deuteranopia, "Daltonisme: Deutéranopie"),
                    2 => (crate::color_grading::ColorBlindMode::Protanopia, "Daltonisme: Protanopie"),
                    3 => (crate::color_grading::ColorBlindMode::Tritanopia, "Daltonisme: Tritanopie"),
                    _ => (crate::color_grading::ColorBlindMode::Normal, "Daltonisme: Normal"),
                };
                crate::color_grading::set_color_blind_mode(mode);
                persist_if_live();
                return lbl;
            }
            "valeur invalide (0..3)"
        }
        "gaia_virtual_bass" => {
            if let Some(b) = v_bool {
                crate::room_acoustics::VIRTUAL_BASS_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_virtual_bass ON" } else { "gaia_virtual_bass OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_ducking" => {
            if let Some(b) = v_bool {
                crate::room_acoustics::DUCKING_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_ducking ON" } else { "gaia_ducking OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_mod" => {
            if let Some(b) = v_bool {
                crate::mod_tracker::MOD_TRACKER_ACTIVE.store(b, Ordering::Relaxed);
                persist_if_live();
                return if b { "gaia_mod ON" } else { "gaia_mod OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_profile" => {
            if let Some(v) = v_f32 {
                let p = match v as u32 {
                    1 => crate::profiles::UserProfile::Kid,
                    2 => crate::profiles::UserProfile::Guest,
                    _ => crate::profiles::UserProfile::Adult,
                };
                crate::profiles::set_user_profile(p);
                crate::profiles::save_active_profile_to_disk();
                crate::notif_toast::push(p.label(), crate::notif_toast::NotifKind::Info);
                return p.label();
            }
            "valeur invalide (0..2)"
        }
        "gaia_hdr10" => {
            if let Some(b) = v_bool {
                HDR10_ENABLED.store(b, Ordering::Relaxed);
                return if b { "gaia_hdr10 ON (Rec.2020 PQ)" } else { "gaia_hdr10 OFF (SDR)" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_zen" => {
            if let Some(b) = v_bool {
                ZEN_MODE.store(b, Ordering::Relaxed);
                return if b { "gaia_zen ON (Ambiance Pure)" } else { "gaia_zen OFF (HUD Bento)" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_crt" => {
            if let Some(b) = v_bool {
                CRT_ENABLED.store(b, Ordering::Relaxed);
                return if b { "gaia_crt ON (PVM Scanlines)" } else { "gaia_crt OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_mire" => {
            if let Some(b) = v_bool {
                MIRE_ENABLED.store(b, Ordering::Relaxed);
                return if b { "gaia_mire ON (Mire 4K)" } else { "gaia_mire OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_ambilight" | "ambilight" => {
            if let Some(b) = v_bool {
                AMBILIGHT_ENABLED.store(b, Ordering::Relaxed);
                return if b { "gaia_ambilight ON (WLED :21324)" } else { "gaia_ambilight OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_links" => {
            if let Some(b) = v_bool {
                crate::automation_links::set_links_enabled(b);
                return if b { "gaia_links ON (Synergies)" } else { "gaia_links OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_auto_rules" => {
            if let Some(b) = v_bool {
                crate::automation_links::set_auto_rules_enabled(b);
                return if b { "gaia_auto_rules ON" } else { "gaia_auto_rules OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_weather_fx" => {
            let (code, lbl) = match val_str.trim().to_ascii_lowercase().as_str() {
                "1" | "clear" | "clair" => (1, "Météo FX : Ciel clair"),
                "2" | "fog" | "brouillard" => (2, "Météo FX : Brouillard"),
                "3" | "rain" | "pluie" => (3, "Météo FX : Pluie"),
                "4" | "snow" | "neige" => (4, "Météo FX : Neige"),
                "5" | "storm" | "orage" => (5, "Météo FX : Orage"),
                _ => (0, "Météo FX : Auto (Open-Meteo)"),
            };
            WEATHER_FX_OVERRIDE.store(code, Ordering::Relaxed);
            lbl
        }
        "gaia_blackout" => {
            let next = match val_str.trim().to_ascii_lowercase().as_str() {
                "toggle" => !is_audio_blackout(),
                _ => v_bool.unwrap_or(false),
            };
            set_audio_blackout(next);
            if next { "Écran Noir Audio ON (15 FPS)" } else { "Écran Noir Audio OFF" }
        }
        "night_mode" => {
            if let Some(b) = v_bool {
                AUTO_NIGHT_ACTIVE.store(b, Ordering::Relaxed);
                return if b { "night_mode ON" } else { "night_mode OFF" };
            }
            "valeur invalide (0|1)"
        }
        "video_preset" => {
            let (milli, label) = match val_str.trim().to_ascii_lowercase().as_str() {
                "cinema" => (850, "video_preset=cinema (0.85x)"),
                "vivid" | "hdr" => (1150, "video_preset=vivid (1.15x)"),
                "night" => (750, "video_preset=night (0.75x)"),
                _ => (1000, "video_preset=standard (1.00x)"),
            };
            CVAR_EXPOSURE_MILLI.store(milli, Ordering::Relaxed);
            label
        }
        "gaia_auto_night" => {
            if let Some(b) = v_bool {
                AUTO_NIGHT_ENABLED.store(b, Ordering::Relaxed);
                if !b { AUTO_NIGHT_ACTIVE.store(false, Ordering::Relaxed); }
                return if b { "gaia_auto_night ON" } else { "gaia_auto_night OFF" };
            }
            "valeur invalide (0|1)"
        }
        "gaia_theme" => {
            if let Some(v) = v_f32 {
                let t = match v as u32 {
                    0 => crate::bento_renderer::DiurnalTheme::MontFuji,
                    1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                    2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                    _ => return "theme invalide (0-2 uniquement)",
                };
                crate::bento_renderer::set_diurnal_theme(t);
                #[cfg(not(test))]
                let _ = crate::gaia_persist::save_live_to_disk();
                return t.label();
            }
            "valeur invalide (0|1)"
        }
        _ => "convar inconnue",
    }
}

/// Sérialise l'état courant des ConVars en JSON pour l'endpoint `:8080/api/convars`.
pub fn convars_json() -> String {
    format!(
        "{{\"gaia_exposure\":{:.2},\"gaia_halflambert\":{:.2},\"gaia_target_fps\":{},\"gaia_music\":{},\"gaia_binaural\":{},\"gaia_drc\":{},\"gaia_eq\":\"{}\",\"gaia_breath\":{},\"gaia_pomo\":{},\"gaia_theme\":{},\"gaia_colorblind\":{},\"gaia_virtual_bass\":{},\"gaia_ducking\":{},\"gaia_mod\":{},\"gaia_profile\":{},\"gaia_auto_night\":{},\"auto_night_active\":{},\"gaia_hdr10\":{},\"gaia_zen\":{},\"gaia_crt\":{},\"gaia_mire\":{},\"gaia_ambilight\":{},\"gaia_links\":{},\"gaia_auto_rules\":{},\"gaia_blackout\":{}}}",
        get_exposure_scale(),
        get_halflambert_weight(),
        CVAR_TARGET_FPS.load(Ordering::Relaxed),
        crate::generative_music::GENERATIVE_MUSIC_ACTIVE.load(Ordering::Relaxed),
        crate::binaural_engine::BINAURAL_ACTIVE.load(Ordering::Relaxed),
        crate::room_acoustics::DRC_NIGHT_ACTIVE.load(Ordering::Relaxed),
        crate::room_acoustics::get_eq_profile().label(),
        crate::breathing_zen::BREATHING_ACTIVE.load(Ordering::Relaxed),
        crate::pomodoro_focus::POMODORO_ACTIVE.load(Ordering::Relaxed),
        crate::bento_renderer::get_diurnal_theme() as u32,
        crate::color_grading::COLOR_BLIND_MODE.load(Ordering::Relaxed),
        crate::room_acoustics::VIRTUAL_BASS_ACTIVE.load(Ordering::Relaxed),
        crate::room_acoustics::DUCKING_ACTIVE.load(Ordering::Relaxed),
        crate::mod_tracker::MOD_TRACKER_ACTIVE.load(Ordering::Relaxed),
        crate::profiles::ACTIVE_PROFILE.load(Ordering::Relaxed),
        is_auto_night_enabled(),
        is_auto_night_active(),
        is_hdr10_enabled(),
        is_zen_mode(),
        is_crt_enabled(),
        is_mire_enabled(),
        is_ambilight_enabled(),
        crate::automation_links::is_links_enabled(),
        crate::automation_links::is_auto_rules_enabled(),
        is_audio_blackout(),
    )
}

// ---------------------------------------------------------------------------
// S6.1 Patine Organique, S9.3 Calibration Overscan/Police & S10 Mode Kiosque
// ---------------------------------------------------------------------------

static TILE_PATINA: std::sync::OnceLock<std::sync::Mutex<gaia_core::patina_overscan::TilePatina>> =
    std::sync::OnceLock::new();
static DISPLAY_CAL: std::sync::OnceLock<std::sync::Mutex<gaia_core::patina_overscan::DisplayCalibration>> =
    std::sync::OnceLock::new();
static DISPLAY_OVERSCAN_X100: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DISPLAY_FONT_SCALE_X100: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(118);
pub static KIOSK_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn patina_store() -> &'static std::sync::Mutex<gaia_core::patina_overscan::TilePatina> {
    TILE_PATINA.get_or_init(|| std::sync::Mutex::new(gaia_core::patina_overscan::TilePatina::default()))
}

fn cal_store() -> &'static std::sync::Mutex<gaia_core::patina_overscan::DisplayCalibration> {
    DISPLAY_CAL.get_or_init(|| {
        std::sync::Mutex::new(gaia_core::patina_overscan::DisplayCalibration {
            overscan_pct: 0.0,
            font_scale: 1.18,
        })
    })
}

pub fn record_patina_open(tile_idx: usize) {
    if let Ok(mut g) = patina_store().lock() {
        g.record_open(tile_idx);
    }
}

pub fn decay_patina_day() {
    if let Ok(mut g) = patina_store().lock() {
        g.decay_day();
    }
}

pub fn patina_warmth_snapshot() -> [f32; 8] {
    patina_store().lock().map(|g| g.warmth).unwrap_or([0.25; 8])
}

pub fn set_display_calibration(
    overscan_pct: Option<f32>,
    font_scale: Option<f32>,
) -> gaia_core::patina_overscan::DisplayCalibration {
    set_display_calibration_internal(overscan_pct, font_scale, true)
}

pub fn set_display_calibration_internal(
    overscan_pct: Option<f32>,
    font_scale: Option<f32>,
    persist: bool,
) -> gaia_core::patina_overscan::DisplayCalibration {
    let out = if let Ok(mut g) = cal_store().lock() {
        if let Some(o) = overscan_pct {
            g.set_overscan(o);
            DISPLAY_OVERSCAN_X100.store((g.overscan_pct * 100.0).round() as u32, Ordering::Relaxed);
        }
        if let Some(s) = font_scale {
            g.set_font_scale(s);
            DISPLAY_FONT_SCALE_X100.store((g.font_scale * 100.0).round() as u32, Ordering::Relaxed);
        }
        *g
    } else {
        gaia_core::patina_overscan::DisplayCalibration::default()
    };
    if persist {
        #[cfg(not(test))]
        {
            let _ = crate::gaia_persist::save_live_to_disk();
        }
    }
    out
}

pub fn get_display_calibration() -> gaia_core::patina_overscan::DisplayCalibration {
    cal_store().lock().map(|g| *g).unwrap_or_default()
}

pub fn get_overscan_inset() -> f32 {
    0.04 + (DISPLAY_OVERSCAN_X100.load(Ordering::Relaxed) as f32 / 10_000.0)
}

pub fn get_font_scale_factor() -> f32 {
    DISPLAY_FONT_SCALE_X100.load(Ordering::Relaxed) as f32 / 100.0
}

pub fn is_kiosk_mode() -> bool {
    KIOSK_MODE.load(Ordering::Relaxed)
}

pub fn set_kiosk_mode(on: bool) {
    set_kiosk_mode_internal(on, true);
}

pub fn set_kiosk_mode_internal(on: bool, persist: bool) {
    KIOSK_MODE.store(on, Ordering::Relaxed);
    if persist {
        #[cfg(not(test))]
        {
            let _ = crate::gaia_persist::save_live_to_disk();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convar_apply_and_clamp() {
        assert_eq!(apply_convar("gaia_exposure", "2.5"), "gaia_exposure mis a jour");
        assert!((get_exposure_scale() - 1.6).abs() < 0.01);

        assert_eq!(apply_convar("gaia_eq", "2"), "Clarté Dialogues");
        assert_eq!(apply_convar("gaia_drc", "1"), "gaia_drc ON");
        assert_eq!(apply_convar("gaia_drc", "0"), "gaia_drc OFF");
        assert_eq!(apply_convar("gaia_blackout", "1"), "Écran Noir Audio ON (15 FPS)");
        assert!(is_audio_blackout());
        assert_eq!(apply_convar("gaia_blackout", "0"), "Écran Noir Audio OFF");
        assert!(!is_audio_blackout());
        assert_eq!(apply_convar("unknown_var", "1"), "convar inconnue");

        assert!(set_wled_ip_str("192.168.2.50"));
        assert_eq!(get_wled_ip_str(), "192.168.2.50");
        assert_eq!(get_wled_target(21324).port(), 21324);
        assert!(!set_wled_ip_str("not_an_ip"));
        assert!(set_wled_ip_str("broadcast"));
        assert_eq!(get_wled_ip_str(), "255.255.255.255");

        publish_frame_telemetry(59.8, 16.9);
        let (fps, p99) = read_frame_telemetry();
        assert!((fps - 59.8).abs() < 0.2);
        assert!((p99 - 16.9).abs() < 0.2);

        let json = convars_json();
        assert!(json.contains("gaia_exposure"));
        assert!(json.contains("gaia_eq"));

        apply_convar("gaia_exposure", "1.0");
        apply_convar("gaia_eq", "0");
    }

    #[test]
    fn test_s6_s9_s10_patina_cal_kiosk() {
        record_patina_open(2);
        let w = patina_warmth_snapshot();
        assert!(w[2] > 0.25);

        let cal = set_display_calibration(Some(6.0), Some(1.25));
        assert!((cal.overscan_pct - 6.0).abs() < 1e-4);
        assert!((cal.font_scale - 1.25).abs() < 1e-4);
        assert!(get_overscan_inset() > 0.09);
        assert!((get_font_scale_factor() - 1.25).abs() < 0.02);

        set_kiosk_mode(true);
        assert!(is_kiosk_mode());
        set_kiosk_mode(false);
        assert!(!is_kiosk_mode());

        set_display_calibration(Some(0.0), Some(1.18));
    }

    #[test]
    fn test_declarative_convar_enum_bounds_and_schema_json() {
        assert_eq!(Convar::from_name("gaia_exposure"), Some(Convar::Exposure));
        assert_eq!(Convar::from_name("ambilight"), Some(Convar::Ambilight));
        assert_eq!(Convar::from_name("inconnue"), None);

        assert_eq!(Convar::Exposure.parse_bounded("9.9"), Ok(1.6));
        assert_eq!(Convar::Exposure.parse_bounded("0.1"), Ok(0.4));
        assert_eq!(Convar::Drc.parse_bounded("on"), Ok(1.0));
        assert_eq!(Convar::Drc.parse_bounded("false"), Ok(0.0));
        assert!(Convar::Exposure.parse_bounded("abc").is_err());
        assert_eq!(Convar::HalfLambert.clamp(f32::NAN), 0.45);

        let schema = convar_schema_json();
        assert!(schema.contains("\"name\":\"gaia_exposure\",\"min\":0.4,\"max\":1.6"));
        assert!(schema.contains("\"name\":\"gaia_theme\",\"min\":0,\"max\":2"));
    }

    #[test]
    fn test_all_declared_convars_roundtrip_name_and_default_in_bounds() {
        for &cv in Convar::ALL {
            assert_eq!(Convar::from_name(cv.name()), Some(cv));
            let spec = cv.spec();
            assert!(spec.min <= spec.default && spec.default <= spec.max);
            assert!((cv.clamp(spec.min - 100.0) - spec.min).abs() < 1e-5);
            assert!((cv.clamp(spec.max + 100.0) - spec.max).abs() < 1e-5);
        }
    }

    #[test]
    fn test_video_preset_and_target_fps_convars() {
        assert_eq!(apply_convar("video_preset", "cinema"), "video_preset=cinema (0.85x)");
        assert!((get_exposure_scale() - 0.85).abs() < 0.01);
        assert_eq!(apply_convar("video_preset", "standard"), "video_preset=standard (1.00x)");
        assert_eq!(apply_convar("gaia_target_fps", "30"), "gaia_target_fps mis a jour");
        assert_eq!(CVAR_TARGET_FPS.load(Ordering::Relaxed), 30);
        assert_eq!(apply_convar("gaia_target_fps", "60"), "gaia_target_fps mis a jour");
        assert_eq!(CVAR_TARGET_FPS.load(Ordering::Relaxed), 60);
    }
}

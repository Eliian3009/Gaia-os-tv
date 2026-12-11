//! GAIA-TV OS — Préférences des modules Calendrier, Météo & Cycle Horaire
//! Structure `Copy` sans allocation dynamique dans la boucle de rendu.

#![allow(dead_code)]

use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SolarCycleMode {
    AutoRealtime = 0,
    FixedDawn = 1,
    FixedNoon = 2,
    FixedDusk = 3,
    FixedNight = 4,
}

impl SolarCycleMode {
    pub const ALL: [Self; 5] = [
        Self::AutoRealtime,
        Self::FixedDawn,
        Self::FixedNoon,
        Self::FixedDusk,
        Self::FixedNight,
    ];

    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::FixedDawn,
            2 => Self::FixedNoon,
            3 => Self::FixedDusk,
            4 => Self::FixedNight,
            _ => Self::AutoRealtime,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::AutoRealtime => "Temps Réel",
            Self::FixedDawn => "Aube fixe (06h30)",
            Self::FixedNoon => "Midi fixe (12h30)",
            Self::FixedDusk => "Crépuscule (18h30)",
            Self::FixedNight => "Nuit fixe (23h30)",
        }
    }

    pub const fn fixed_hour_f(self) -> Option<f32> {
        match self {
            Self::AutoRealtime => None,
            Self::FixedDawn => Some(6.5),
            Self::FixedNoon => Some(12.5),
            Self::FixedDusk => Some(18.5),
            Self::FixedNight => Some(23.5),
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[((self as usize) + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ScreensaverMode {
    Slate = 0,
    OledClock = 1,
    PhotoSlideshow = 2,
}

impl ScreensaverMode {
    pub const ALL: [Self; 3] = [Self::Slate, Self::OledClock, Self::PhotoSlideshow];

    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::OledClock,
            2 => Self::PhotoSlideshow,
            _ => Self::Slate,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Slate => "Ardoise Washi",
            Self::OledClock => "Horloge OLED",
            Self::PhotoSlideshow => "Diaporama Photos",
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[((self as usize) + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModulePrefs {
    pub week_starts_monday: bool,
    pub calendar_private_mode: bool,
    pub temp_fahrenheit: bool,
    pub weather_fx_enabled: bool,
    pub clock_24h: bool,
    pub solar_mode: SolarCycleMode,
    /// `127` = Auto selon ville, sinon `-12..=14`
    pub utc_offset_override: i8,
    pub screensaver_mode: ScreensaverMode,
}

impl Default for ModulePrefs {
    fn default() -> Self {
        Self {
            week_starts_monday: false,
            calendar_private_mode: false,
            temp_fahrenheit: false,
            weather_fx_enabled: true,
            clock_24h: true,
            solar_mode: SolarCycleMode::AutoRealtime,
            utc_offset_override: 127,
            screensaver_mode: ScreensaverMode::Slate,
        }
    }
}

impl ModulePrefs {
    #[inline]
    pub fn convert_temp(&self, celsius: f32) -> (i32, &'static str) {
        if self.temp_fahrenheit {
            (((celsius * 9.0 / 5.0) + 32.0).round() as i32, "°F")
        } else {
            (celsius.round() as i32, "°C")
        }
    }

    pub fn to_persist_line(&self) -> String {
        format!(
            "mon={}|priv={}|fahr={}|wfx={}|c24={}|solar={}|tz={}|ss={}",
            self.week_starts_monday as u8,
            self.calendar_private_mode as u8,
            self.temp_fahrenheit as u8,
            self.weather_fx_enabled as u8,
            self.clock_24h as u8,
            self.solar_mode as u8,
            self.utc_offset_override,
            self.screensaver_mode as u8
        )
    }

    pub fn from_persist_line(line: &str) -> Self {
        let mut p = Self::default();
        for tok in line.trim().split('|') {
            if let Some(v) = tok.strip_prefix("mon=") {
                p.week_starts_monday = v == "1";
            } else if let Some(v) = tok.strip_prefix("priv=") {
                p.calendar_private_mode = v == "1";
            } else if let Some(v) = tok.strip_prefix("fahr=") {
                p.temp_fahrenheit = v == "1";
            } else if let Some(v) = tok.strip_prefix("wfx=") {
                p.weather_fx_enabled = v != "0";
            } else if let Some(v) = tok.strip_prefix("c24=") {
                p.clock_24h = v != "0";
            } else if let Some(v) = tok.strip_prefix("solar=") {
                if let Ok(n) = v.parse::<u8>() {
                    p.solar_mode = SolarCycleMode::from_u8(n);
                }
            } else if let Some(v) = tok.strip_prefix("tz=") {
                if let Ok(n) = v.parse::<i8>() {
                    if n == 127 || (-12..=14).contains(&n) {
                        p.utc_offset_override = n;
                    }
                }
            } else if let Some(v) = tok.strip_prefix("ss=") {
                if let Ok(n) = v.parse::<u8>() {
                    p.screensaver_mode = ScreensaverMode::from_u8(n);
                }
            }
        }
        p
    }
}

static STORE: OnceLock<Mutex<ModulePrefs>> = OnceLock::new();

fn store() -> &'static Mutex<ModulePrefs> {
    STORE.get_or_init(|| Mutex::new(ModulePrefs::default()))
}

#[cfg(target_os = "android")]
fn prefs_path() -> &'static str { "/data/data/org.gaiatv.gaia/files/gaia_module_prefs.txt" }
#[cfg(not(target_os = "android"))]
fn prefs_path() -> &'static str { "gaia_module_prefs.txt" }

pub fn load_from_disk() {
    if let Ok(raw) = std::fs::read_to_string(prefs_path()) {
        let parsed = ModulePrefs::from_persist_line(&raw);
        if let Ok(mut g) = store().lock() {
            *g = parsed;
        }
    }
}

pub fn save_to_disk(p: &ModulePrefs) {
    let _ = std::fs::write(prefs_path(), p.to_persist_line());
}

#[inline]
pub fn get() -> ModulePrefs {
    store().try_lock().map(|g| *g).unwrap_or_default()
}

pub fn update<F: FnOnce(&mut ModulePrefs)>(f: F) -> ModulePrefs {
    let mut g = store().lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g);
    let snap = *g;
    save_to_disk(&snap);
    snap
}

pub fn to_json() -> String {
    let p = get();
    format!(
        "{{\"week_starts_monday\":{},\"calendar_private_mode\":{},\"temp_fahrenheit\":{},\"weather_fx_enabled\":{},\"clock_24h\":{},\"solar_mode\":{},\"solar_label\":\"{}\",\"utc_offset_override\":{},\"screensaver_mode\":{},\"screensaver_label\":\"{}\"}}",
        p.week_starts_monday,
        p.calendar_private_mode,
        p.temp_fahrenheit,
        p.weather_fx_enabled,
        p.clock_24h,
        p.solar_mode as u8,
        p.solar_mode.label(),
        p.utc_offset_override,
        p.screensaver_mode as u8,
        p.screensaver_mode.label()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_temp_conversion() {
        let p = ModulePrefs {
            week_starts_monday: true,
            calendar_private_mode: true,
            temp_fahrenheit: true,
            weather_fx_enabled: false,
            clock_24h: false,
            solar_mode: SolarCycleMode::FixedDusk,
            utc_offset_override: 1,
            screensaver_mode: ScreensaverMode::OledClock,
        };
        let line = p.to_persist_line();
        let parsed = ModulePrefs::from_persist_line(&line);
        assert_eq!(p, parsed);
        assert_eq!(parsed.convert_temp(20.0), (68, "°F"));
        assert_eq!(ScreensaverMode::from_u8(1), ScreensaverMode::OledClock);
        assert_eq!(ScreensaverMode::Slate.next(), ScreensaverMode::OledClock);
        assert_eq!(ScreensaverMode::PhotoSlideshow.next(), ScreensaverMode::Slate);
    }
}

//! GAIA-TV OS — Préférences des modules Calendrier, Météo & Cycle Horaire
//! Structure `Copy` sans allocation dynamique dans la boucle de rendu.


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

    pub fn to_v2_tlv(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(48);
        out.extend_from_slice(b"GAIA");
        out.push(2u8); // version 2 TLV
        out.push(0u8); // flags
        out.extend_from_slice(&8u16.to_le_bytes());
        let fields: [(u8, u8); 8] = [
            (0x01, self.week_starts_monday as u8),
            (0x02, self.calendar_private_mode as u8),
            (0x03, self.temp_fahrenheit as u8),
            (0x04, self.weather_fx_enabled as u8),
            (0x05, self.clock_24h as u8),
            (0x06, self.solar_mode as u8),
            (0x07, self.utc_offset_override as u8),
            (0x08, self.screensaver_mode as u8),
        ];
        for (tag, val) in fields {
            out.push(tag);
            out.extend_from_slice(&1u16.to_le_bytes());
            out.push(val);
        }
        let mut h = 0x811C_9DC5u32;
        for &b in &out {
            h ^= b as u32;
            h = h.wrapping_mul(16_777_619);
        }
        out.extend_from_slice(&h.to_le_bytes());
        out
    }

    pub fn from_v2_tlv(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 12 || &bytes[0..4] != b"GAIA" || bytes[4] != 2 {
            return None;
        }
        let body = &bytes[..bytes.len() - 4];
        let stored = u32::from_le_bytes([
            bytes[bytes.len() - 4],
            bytes[bytes.len() - 3],
            bytes[bytes.len() - 2],
            bytes[bytes.len() - 1],
        ]);
        let mut h = 0x811C_9DC5u32;
        for &b in body {
            h ^= b as u32;
            h = h.wrapping_mul(16_777_619);
        }
        if h != stored {
            return None;
        }
        let count = u16::from_le_bytes([body[6], body[7]]) as usize;
        let mut p = Self::default();
        let mut pos = 8usize;
        for _ in 0..count {
            if pos + 3 > body.len() {
                return None;
            }
            let tag = body[pos];
            let len = u16::from_le_bytes([body[pos + 1], body[pos + 2]]) as usize;
            pos += 3;
            if pos + len > body.len() {
                return None;
            }
            let v = &body[pos..pos + len];
            if len == 1 {
                match tag {
                    0x01 => p.week_starts_monday = v[0] != 0,
                    0x02 => p.calendar_private_mode = v[0] != 0,
                    0x03 => p.temp_fahrenheit = v[0] != 0,
                    0x04 => p.weather_fx_enabled = v[0] != 0,
                    0x05 => p.clock_24h = v[0] != 0,
                    0x06 => p.solar_mode = SolarCycleMode::from_u8(v[0]),
                    0x07 => {
                        let n = v[0] as i8;
                        if n == 127 || (-12..=14).contains(&n) {
                            p.utc_offset_override = n;
                        }
                    }
                    0x08 => p.screensaver_mode = ScreensaverMode::from_u8(v[0]),
                    _ => {}
                }
            }
            pos += len;
        }
        Some(p)
    }

    pub fn from_persist_bytes(bytes: &[u8]) -> (Self, u8) {
        if let Some(v2) = Self::from_v2_tlv(bytes) {
            return (v2, 2);
        }
        let raw = String::from_utf8_lossy(bytes);
        (Self::from_persist_line(&raw), 1)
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

fn prefs_path() -> String {
    crate::paths::host_or_android_file("gaia_module_prefs.txt")
}

pub fn load_from_disk() {
    let path = prefs_path();
    if let Ok(bytes) = std::fs::read(&path) {
        let (parsed, ver) = ModulePrefs::from_persist_bytes(&bytes);
        if let Ok(mut g) = store().lock() {
            *g = parsed;
        }
        if ver == 1 {
            // Migration transparente v1 texte -> v2 TLV (Lot 12.3)
            let _ = std::fs::write(&path, parsed.to_v2_tlv());
        }
    }
}

pub fn save_to_disk(p: &ModulePrefs) {
    let _ = std::fs::write(prefs_path(), p.to_v2_tlv());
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

        // Migration v1 texte -> v2 TLV binaire (Lot 12.3)
        let (from_v1, v1_ver) = ModulePrefs::from_persist_bytes(line.as_bytes());
        assert_eq!(v1_ver, 1);
        assert_eq!(from_v1, p);

        let v2_bytes = p.to_v2_tlv();
        assert_eq!(&v2_bytes[0..4], b"GAIA");
        assert_eq!(v2_bytes[4], 2);
        let (from_v2, v2_ver) = ModulePrefs::from_persist_bytes(&v2_bytes);
        assert_eq!(v2_ver, 2);
        assert_eq!(from_v2, p);
    }
}

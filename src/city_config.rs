//! GAIA-TV OS — Configuration ville pour météo, agenda et courriels.
//! Structure `Copy` à buffers fixes : 0 allocation dans la boucle 60 FPS.
//! Persistance dans `city_config.txt` (fichier séparé, format textuel + checksum FNV-1a),
//! sans toucher au format binaire 32 octets de `gaia_state.bin`.

#![allow(dead_code)] // utilise sous Android uniquement (serveur :8080)

use std::sync::{Mutex, OnceLock};

const NAME_MAX: usize = 32;
const TZ_MAX: usize = 40;
const EMAIL_MAX: usize = 64;

/// Valeurs par défaut : Québec (historique du projet).
pub const DEFAULT_LAT: f32 = 46.8139;
pub const DEFAULT_LON: f32 = -71.2080;
pub const DEFAULT_NAME: &str = "Québec";
pub const DEFAULT_TZ: &str = "America/Toronto";
pub const DEFAULT_EMAIL: &str = "utilisateur@exemple.com";

#[derive(Clone, Copy)]
pub struct CityConfig {
    pub name: [u8; NAME_MAX],
    pub name_len: usize,
    pub lat: f32,
    pub lon: f32,
    pub tz: [u8; TZ_MAX],
    pub tz_len: usize,
    pub email: [u8; EMAIL_MAX],
    pub email_len: usize,
}

impl CityConfig {
    pub const fn default_config() -> Self {
        let mut s = Self {
            name: [0u8; NAME_MAX], name_len: 0,
            lat: DEFAULT_LAT, lon: DEFAULT_LON,
            tz: [0u8; TZ_MAX], tz_len: 0,
            email: [0u8; EMAIL_MAX], email_len: 0,
        };
        let nb = DEFAULT_NAME.as_bytes(); let mut i = 0;
        while i < nb.len() { s.name[i] = nb[i]; i += 1; }
        s.name_len = nb.len();
        let tb = DEFAULT_TZ.as_bytes(); i = 0;
        while i < tb.len() { s.tz[i] = tb[i]; i += 1; }
        s.tz_len = tb.len();
        let eb = DEFAULT_EMAIL.as_bytes(); i = 0;
        while i < eb.len() { s.email[i] = eb[i]; i += 1; }
        s.email_len = eb.len();
        s
    }

    #[inline]
    pub fn name(&self) -> &str { core::str::from_utf8(&self.name[..self.name_len]).unwrap_or(DEFAULT_NAME) }
    #[inline]
    pub fn tz(&self) -> &str { core::str::from_utf8(&self.tz[..self.tz_len]).unwrap_or(DEFAULT_TZ) }
    #[inline]
    pub fn email(&self) -> &str { core::str::from_utf8(&self.email[..self.email_len]).unwrap_or(DEFAULT_EMAIL) }

    #[inline]
    pub fn utc_offset_hours(&self) -> i64 {
        match self.tz() {
            "America/Toronto" | "America/Montreal" | "America/New_York" => -5,
            "America/Chicago" | "America/Mexico_City" => -6,
            "America/Denver" => -7,
            "America/Los_Angeles" | "America/Vancouver" => -8,
            "Europe/Paris" | "Europe/Brussels" | "Europe/Madrid" | "Europe/Zurich"
            | "Europe/Berlin" | "Europe/Rome" | "Europe/Amsterdam" | "Africa/Casablanca" => 1,
            "Europe/London" => 0,
            "Asia/Tokyo" => 9,
            _ => (self.lon / 15.0).round() as i64,
        }
    }

    fn set_name(&mut self, s: &str) { self.name.fill(0); let b = s.as_bytes(); let n = b.len().min(NAME_MAX); self.name[..n].copy_from_slice(&b[..n]); self.name_len = n; }
    fn set_tz(&mut self, s: &str) { self.tz.fill(0); let b = s.as_bytes(); let n = b.len().min(TZ_MAX); self.tz[..n].copy_from_slice(&b[..n]); self.tz_len = n; }
    fn set_email(&mut self, s: &str) { self.email.fill(0); let b = s.as_bytes(); let n = b.len().min(EMAIL_MAX); self.email[..n].copy_from_slice(&b[..n]); self.email_len = n; }

    /// Constructeur pur en mémoire (sans écriture disque, utile pour tests et simulation).
    pub fn with_city(name: &str, lat: f32, lon: f32, tz: &str) -> Self {
        let mut c = Self::default_config();
        c.set_name(name);
        c.lat = lat;
        c.lon = lon;
        c.set_tz(tz);
        c
    }
}

impl Default for CityConfig { fn default() -> Self { Self::default_config() } }

static CITY: OnceLock<Mutex<CityConfig>> = OnceLock::new();

fn store() -> &'static Mutex<CityConfig> { CITY.get_or_init(|| Mutex::new(CityConfig::default_config())) }

/// Lecture non-bloquante (0 allocation) pour la boucle de rendu.
#[inline]
pub fn get() -> CityConfig { store().try_lock().map(|g| *g).unwrap_or_else(|_| CityConfig::default_config()) }

/// Décodage percent-encoding (%2F -> /, %40 -> @, + -> espace) pour les paramètres HTTP.
pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut bytes: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'+' {
            bytes.push(b' ');
            i += 1;
            continue;
        }
        if b[i] == b'%' && i + 2 < b.len() {
            let h = |c: u8| -> Option<u8> {
                match c { b'0'..=b'9' => Some(c - b'0'), b'a'..=b'f' => Some(c - b'a' + 10), b'A'..=b'F' => Some(c - b'A' + 10), _ => None }
            };
            if let (Some(hi), Some(lo)) = (h(b[i+1]), h(b[i+2])) {
                bytes.push(hi << 4 | lo);
                i += 3;
                continue;
            }
        }
        bytes.push(b[i]);
        i += 1;
    }
    String::from_utf8(bytes).unwrap_or_else(|_| s.to_string())
}

fn fnv1a(data: &[u8]) -> u32 {
    let mut h = 0x811c9dc5u32;
    for &b in data { h ^= b as u32; h = h.wrapping_mul(0x01000193); }
    h
}

pub fn config_path() -> String { crate::paths::host_or_android_file("city_config.txt") }

/// Applique une nouvelle configuration (ville, coordonnées, fuseau, courriel) et la persiste.
pub fn apply_city(name: &str, lat: f32, lon: f32, tz: &str, email: &str) -> &'static str {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) || name.trim().is_empty() {
        return " ville invalide (lat -90..90, lon -180..180, nom requis)";
    }
    let mut c = CityConfig::default_config();
    c.set_name(name.trim());
    c.set_tz(if tz.trim().is_empty() { DEFAULT_TZ } else { tz.trim() });
    c.set_email(if email.trim().is_empty() { DEFAULT_EMAIL } else { email.trim() });
    c.lat = lat;
    c.lon = lon;
    if let Ok(mut g) = store().lock() { *g = c; save(&c); }
    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
        q.push_back("WX_REFRESH".to_string());
    }
    log::info!("GAIA-CITY : ville='{}' lat={} lon={} tz={} email={}", c.name(), c.lat, c.lon, c.tz(), c.email());
    " configuration ville mise a jour"
}

/// Charge la configuration depuis le disque au démarrage.
pub fn load_from_disk() {
    let Ok(raw) = std::fs::read_to_string(config_path()) else { return; };
    let line = raw.lines().next().unwrap_or("");
    let parts: Vec<&str> = line.split('|').collect();
    if parts.len() < 6 { return; }
    let Ok(check) = u32::from_str_radix(parts[5].trim(), 16) else { return; };
    let payload = parts[..5].join("|");
    if fnv1a(payload.as_bytes()) != check { return; }
    let Ok(lat) = parts[1].parse::<f32>() else { return; };
    let Ok(lon) = parts[2].parse::<f32>() else { return; };
    let mut c = CityConfig::default_config();
    c.set_name(parts[0]); c.set_tz(parts[3]); c.set_email(parts[4]); c.lat = lat; c.lon = lon;
    if let Ok(mut g) = store().lock() { *g = c; }
    log::info!("GAIA-CITY : configuration chargee -> {} ({}, {})", c.name(), c.lat, c.lon);
}

fn save(c: &CityConfig) {
    let payload = format!("{}|{}|{}|{}|{}", c.name(), c.lat, c.lon, c.tz(), c.email());
    let data = format!("{}|{:08x}\n", payload, fnv1a(payload.as_bytes()));
    let _ = std::fs::write(config_path(), data);
}

#[inline]
pub fn url_forecast() -> String {
    let c = get();
    format!("https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min,wind_speed_10m_max,precipitation_sum,uv_index_max&timezone={}&forecast_days=3", c.lat, c.lon, c.tz())
}

#[inline]
pub fn url_air_quality() -> String {
    let c = get();
    format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={}&longitude={}&current=us_aqi,pm2_5", c.lat, c.lon)
}

pub fn city_json() -> String {
    let c = get();
    format!("{{\"ok\":true,\"name\":\"{}\",\"lat\":{},\"lon\":{},\"tz\":\"{}\",\"email\":\"{}\"}}", c.name(), c.lat, c.lon, c.tz(), c.email())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_decode_handles_plus_and_utf8_percent() {
        assert_eq!(url_decode("theme+dan+da+dan+v2"), "theme dan da dan v2");
        assert_eq!(url_decode("Qu%C3%A9bec+Ville"), "Québec Ville");
        assert_eq!(url_decode("a%2Fb%40c"), "a/b@c");
    }
}

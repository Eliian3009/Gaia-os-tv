//! GAIA-TV OS — Météo Réelle Open-Meteo (Québec 46.8139, -71.2080)
//! Zéro dépendance Cargo externe, zéro allocation dans la boucle de rendu.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct FixedStr24 {
    buf: [u8; 24],
    len: usize,
}

impl FixedStr24 {
    pub const fn from_str(s: &str) -> Self {
        let mut buf = [0u8; 24];
        let b = s.as_bytes();
        let n = if b.len() < 24 { b.len() } else { 24 };
        let mut i = 0;
        while i < n { buf[i] = b[i]; i += 1; }
        Self { buf, len: n }
    }

    pub fn set_temp_c(&mut self, val: i32) {
        use core::fmt::Write;
        struct W<'a>(&'a mut [u8], &'a mut usize);
        impl<'a> Write for W<'a> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let raw = s.as_bytes();
                let n = raw.len().min(self.0.len().saturating_sub(*self.1));
                self.0[*self.1..*self.1 + n].copy_from_slice(&raw[..n]);
                *self.1 += n;
                Ok(())
            }
        }
        self.buf.fill(0);
        let mut pos = 0;
        let _ = write!(W(&mut self.buf, &mut pos), "{}°C", val);
        self.len = pos;
    }

    pub fn set_str(&mut self, s: &str) {
        self.buf.fill(0);
        let b = s.as_bytes();
        let n = b.len().min(24);
        self.buf[..n].copy_from_slice(&b[..n]);
        self.len = n;
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy)]
pub struct LiveWeatherDay {
    pub label: &'static str,
    pub temp_text: FixedStr24,
    pub condition: &'static str,
    pub wmo_code: u16,
    pub wind_kmh: f32,
    pub precip_mm: f32,
    pub uv_max: f32,
}

#[derive(Clone, Copy)]
pub struct LiveWeatherSnapshot {
    pub ready: bool,
    pub current_temp_text: FixedStr24,
    pub current_condition: &'static str,
    pub current_temp_c: f32,
    pub current_wmo: u16,
    pub air_quality_aqi: Option<u16>,
    pub air_quality_pm25: Option<f32>,
    pub days: [LiveWeatherDay; 3],
}

impl Default for LiveWeatherSnapshot {
    fn default() -> Self {
        Self {
            ready: false,
            current_temp_text: FixedStr24::from_str("--°C"),
            current_condition: "SYNCHRO...",
            current_temp_c: 0.0,
            current_wmo: 3,
            air_quality_aqi: None,
            air_quality_pm25: None,
            days: [
                LiveWeatherDay { label: "Aujourd'hui",  temp_text: FixedStr24::from_str("--°C"), condition: "...", wmo_code: 3, wind_kmh: 15.0, precip_mm: 0.0, uv_max: 2.0 },
                LiveWeatherDay { label: "Demain",       temp_text: FixedStr24::from_str("--°C"), condition: "...", wmo_code: 3, wind_kmh: 12.0, precip_mm: 0.0, uv_max: 2.0 },
                LiveWeatherDay { label: "Après-demain", temp_text: FixedStr24::from_str("--°C"), condition: "...", wmo_code: 3, wind_kmh: 10.0, precip_mm: 0.0, uv_max: 2.0 },
            ],
        }
    }
}

pub fn air_quality_label(aqi: u16) -> (&'static str, [f32; 4]) {
    match aqi {
        0..=50 => ("Bonne", [0.42, 0.94, 0.62, 0.98]),
        51..=100 => ("Modérée", [0.98, 0.84, 0.36, 0.98]),
        101..=150 => ("Sensible", [0.98, 0.58, 0.28, 0.98]),
        _ => ("Mauvaise", [0.96, 0.35, 0.35, 0.98]),
    }
}

static WEATHER_STATE: OnceLock<Mutex<LiveWeatherSnapshot>> = OnceLock::new();
static WORKER_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn wmo_to_label_and_icon(code: u16) -> (&'static str, usize, [f32; 4]) {
    use crate::font_renderer::{WEATHER_ICON_CLOUD, WEATHER_ICON_RAIN, WEATHER_ICON_SUN};
    match code {
        0 => ("Dégagé", WEATHER_ICON_SUN, [1.00, 0.80, 0.28, 1.0]),
        1 | 2 => ("Éclaircies", WEATHER_ICON_SUN, [0.96, 0.84, 0.45, 1.0]),
        3 | 45 | 48 => ("Nuageux", WEATHER_ICON_CLOUD, [0.88, 0.90, 0.95, 1.0]),
        51..=67 | 80..=82 | 95..=99 => ("Pluie", WEATHER_ICON_RAIN, [0.46, 0.76, 0.98, 1.0]),
        71..=77 | 85..=86 => ("Neige", WEATHER_ICON_RAIN, [0.84, 0.94, 1.00, 1.0]),
        _ => ("Variable", WEATHER_ICON_CLOUD, [0.86, 0.88, 0.92, 1.0]),
    }
}

fn extract_f32_after(src: &str, key: &str) -> Option<f32> {
    let idx = src.find(key)? + key.len();
    let rest = src[idx..].trim_start_matches(|c: char| c == ':' || c == ' ' || c == '[');
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(rest.len());
    rest[..end].parse::<f32>().ok()
}

fn extract_3_f32_array(src: &str, key: &str) -> Option<[f32; 3]> {
    let idx = src.find(key)? + key.len();
    let start = src[idx..].find('[')? + idx + 1;
    let end = src[start..].find(']')? + start;
    let mut vals = [0.0f32; 3];
    for (i, part) in src[start..end].split(',').take(3).enumerate() {
        vals[i] = part.trim().parse::<f32>().ok()?;
    }
    Some(vals)
}

pub fn parse_open_meteo_json(json: &str) -> Option<LiveWeatherSnapshot> {
    let cur_sec = json.find("\"current\"").map(|i| &json[i..])?;
    let cur_temp = extract_f32_after(cur_sec, "\"temperature_2m\"")?.round() as i32;
    let cur_wmo = extract_f32_after(cur_sec, "\"weather_code\"").unwrap_or(3.0).round().max(0.0) as u16;

    let daily_sec = json.find("\"daily\"").map(|i| &json[i..])?;
    let max_arr = extract_3_f32_array(daily_sec, "\"temperature_2m_max\"")?;
    let wmo_arr = extract_3_f32_array(daily_sec, "\"weather_code\"").unwrap_or([cur_wmo as f32; 3]);
    let wind_arr = extract_3_f32_array(daily_sec, "\"wind_speed_10m_max\"").unwrap_or([15.0, 12.0, 10.0]);
    let prec_arr = extract_3_f32_array(daily_sec, "\"precipitation_sum\"").unwrap_or([0.0, 0.0, 0.0]);
    let uv_arr = extract_3_f32_array(daily_sec, "\"uv_index_max\"").unwrap_or([2.0, 2.0, 2.0]);

    let mut snap = LiveWeatherSnapshot::default();
    snap.ready = true;
    snap.current_temp_text.set_temp_c(cur_temp);
    snap.current_temp_c = extract_f32_after(cur_sec, "\"temperature_2m\"").unwrap_or(cur_temp as f32);
    snap.current_wmo = cur_wmo;
    snap.current_condition = wmo_to_label_and_icon(cur_wmo).0;

    let labels = ["Aujourd'hui", "Demain", "Après-demain"];
    for i in 0..3 {
        let code = wmo_arr[i].round().max(0.0) as u16;
        snap.days[i].label = labels[i];
        snap.days[i].temp_text.set_temp_c(max_arr[i].round() as i32);
        snap.days[i].wmo_code = code;
        snap.days[i].condition = wmo_to_label_and_icon(code).0;
        snap.days[i].wind_kmh = wind_arr[i];
        snap.days[i].precip_mm = prec_arr[i];
        snap.days[i].uv_max = uv_arr[i];
    }
    Some(snap)
}

/// Démarre le thread arrière-plan qui synchronise la vraie météo (Android: weather_live.txt / PC: curl HTTPS)
pub fn start_live_weather_sync() {
    if WORKER_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let store = WEATHER_STATE.get_or_init(|| Mutex::new(LiveWeatherSnapshot::default()));
    std::thread::Builder::new()
        .name("gaia-weather-reader".into())
        .spawn(move || {
            const URL: &str = "https://api.open-meteo.com/v1/forecast?latitude=46.8139&longitude=-71.2080&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min,wind_speed_10m_max,precipitation_sum,uv_index_max&timezone=America%2FToronto&forecast_days=3";
            loop {
                let raw_json: Option<String> = if cfg!(target_os = "android") {
                    std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/weather_live.txt").ok()
                } else {
                    std::process::Command::new("curl")
                        .args(["-sS", "--max-time", "6", URL])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| String::from_utf8(o.stdout).ok())
                };

                let aq_json: Option<String> = if cfg!(target_os = "android") {
                    std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/air_quality_live.txt").ok()
                } else {
                    std::process::Command::new("curl")
                        .args(["-sS", "--max-time", "6", "https://air-quality-api.open-meteo.com/v1/air-quality?latitude=46.8139&longitude=-71.2080&current=us_aqi,pm2_5"])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| String::from_utf8(o.stdout).ok())
                };
                let (aqi_val, pm25_val) = if let Some(ref aq) = aq_json {
                    let cur = aq.find("\"current\"").map(|i| &aq[i..]).unwrap_or(aq.as_str());
                    (
                        extract_f32_after(cur, "\"us_aqi\"").map(|v| v.round().max(0.0) as u16),
                        extract_f32_after(cur, "\"pm2_5\""),
                    )
                } else {
                    (None, None)
                };

                if let Some(json) = raw_json {
                    if let Some(mut parsed) = parse_open_meteo_json(&json) {
                        parsed.air_quality_aqi = aqi_val;
                        parsed.air_quality_pm25 = pm25_val;
                        log::info!("GAIA-WEATHER-SYNC : Météo Québec mise à jour -> {} ({}) · AQI={:?}", parsed.current_temp_text.as_str(), parsed.current_condition, aqi_val);
                        if let Ok(mut guard) = store.lock() {
                            *guard = parsed;
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(if cfg!(target_os = "android") { 10 } else { 900 }));
            }
        })
        .ok();
}

/// Lecture non-bloquante (0 allocation) pour la boucle 60 FPS
#[inline]
pub fn read_live_weather_snapshot() -> LiveWeatherSnapshot {
    let store = WEATHER_STATE.get_or_init(|| Mutex::new(LiveWeatherSnapshot::default()));
    store.try_lock().map(|g| *g).unwrap_or_default()
}
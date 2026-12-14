//! GAIA-TV OS — Lecteur Agenda Live (calendar_live.txt), 0 allocation par frame.
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct FixedCalStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedCalStr<N> {
    pub const fn empty() -> Self {
        Self { buf: [0u8; N], len: 0 }
    }
    pub fn set_str(&mut self, s: &str) {
        self.buf.fill(0);
        let b = s.as_bytes();
        let n = b.len().min(N);
        self.buf[..n].copy_from_slice(&b[..n]);
        self.len = n;
    }
    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy)]
pub struct LiveCalEvent {
    pub date: FixedCalStr<24>,
    pub time: FixedCalStr<16>,
    pub title: FixedCalStr<56>,
    pub loc: FixedCalStr<56>,
}

#[derive(Clone, Copy)]
pub struct LiveCalendarSnapshot {
    pub count: usize,
    pub events: [LiveCalEvent; 6],
    pub cached_at_unix: u64,
    pub cache_age_label: FixedCalStr<24>,
}

impl Default for LiveCalendarSnapshot {
    fn default() -> Self {
        Self {
            count: 0,
            events: [LiveCalEvent {
                date: FixedCalStr::empty(),
                time: FixedCalStr::empty(),
                title: FixedCalStr::empty(),
                loc: FixedCalStr::empty(),
            }; 6],
            cached_at_unix: 0,
            cache_age_label: FixedCalStr::empty(),
        }
    }
}

pub const CALENDAR_CACHE_TTL_SECS: u64 = 48 * 3600;

pub fn parse_calendar_text(raw: &str) -> LiveCalendarSnapshot {
    let mut snap = LiveCalendarSnapshot::default();
    for line in raw.lines().take(6) {
        let clean = line.trim_start_matches('\u{feff}').trim();
        if clean.is_empty() || clean.starts_with("GAIA_CACHE_TS=") {
            continue;
        }
        let mut it = clean.split('|');
        let f0 = it.next().map(|s| s.trim()).unwrap_or("");
        let f1 = it.next().map(|s| s.trim()).unwrap_or("");
        let f2 = it.next().map(|s| s.trim()).unwrap_or("");
        let f3 = it.next().map(|s| s.trim()).unwrap_or("");

        if !f1.is_empty() {
            let (d, tm, tit, lc) = if !f3.is_empty() {
                (f0, f1, f2, f3)
            } else if !f2.is_empty() {
                if let Some((d_part, t_part)) = f0.split_once('·') {
                    (d_part.trim(), t_part.trim(), f1, f2)
                } else if let Some((d_part, t_part)) = f0.split_once(" - ") {
                    (d_part.trim(), t_part.trim(), f1, f2)
                } else {
                    (f0, "", f1, f2)
                }
            } else if let Some((d_part, t_part)) = f0.split_once('·') {
                (d_part.trim(), t_part.trim(), f1, "")
            } else {
                (f0, "", f1, "")
            };

            snap.events[snap.count].date.set_str(d);
            snap.events[snap.count].time.set_str(tm);
            snap.events[snap.count].title.set_str(tit);
            snap.events[snap.count].loc.set_str(lc);
            snap.count += 1;
        }
    }
    snap
}

pub fn save_calendar_cache_at(path: &std::path::Path, now_unix: u64, raw: &str) -> bool {
    std::fs::write(path, format!("GAIA_CACHE_TS={}\n{}", now_unix, raw)).is_ok()
}

pub fn load_calendar_cache_at(path: &std::path::Path, now_unix: u64, ttl_secs: u64) -> Option<LiveCalendarSnapshot> {
    let raw = std::fs::read_to_string(path).ok()?;
    let (ts_line, body) = raw.split_once('\n')?;
    let saved_ts = ts_line.trim().strip_prefix("GAIA_CACHE_TS=")?.parse::<u64>().ok()?;
    let age = now_unix.saturating_sub(saved_ts);
    if age > ttl_secs {
        return None;
    }
    let mut snap = parse_calendar_text(body);
    if snap.count == 0 {
        return None;
    }
    snap.cached_at_unix = saved_ts;
    snap.cache_age_label.set_str(&crate::live_weather::format_cache_age_fr(age));
    Some(snap)
}

static CAL_STORE: OnceLock<Mutex<LiveCalendarSnapshot>> = OnceLock::new();
static CAL_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn start_live_calendar_sync() {
    if CAL_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let store = CAL_STORE.get_or_init(|| Mutex::new(LiveCalendarSnapshot::default()));
    std::thread::Builder::new()
        .name("gaia-cal-reader".into())
        .spawn(move || {
            let candidates = if cfg!(target_os = "android") {
                [
                    crate::paths::CALENDAR_LIVE_PATH,
                    "/sdcard/Android/data/org.gaiatv.gaia/files/calendar_live.txt",
                    "calendar_live.txt",
                ]
            } else {
                [
                    "calendar_live.txt",
                    "C:/GAIA-TV/gaia-native/calendar_live.txt",
                    "../calendar_live.txt",
                ]
            };
            loop {
                let mut raw_opt = None;
                for p in &candidates {
                    if let Ok(r) = std::fs::read_to_string(p) {
                        raw_opt = Some(r);
                        break;
                    }
                }
                let cache_path = std::path::PathBuf::from(crate::paths::host_or_android_file("calendar_cache.txt"));
                let now_u = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                if let Some(raw) = raw_opt {
                    let mut snap = parse_calendar_text(&raw);
                    if snap.count > 0 {
                        snap.cached_at_unix = now_u;
                        snap.cache_age_label.set_str("à l'instant");
                        let _ = save_calendar_cache_at(&cache_path, now_u, &raw);
                        if let Ok(mut g) = store.lock() {
                            *g = snap;
                        }
                    }
                } else if let Some(cached) = load_calendar_cache_at(&cache_path, now_u, CALENDAR_CACHE_TTL_SECS) {
                    if let Ok(mut g) = store.lock() {
                        *g = cached;
                    }
                }
                std::thread::sleep(Duration::from_secs(15));
            }
        })
        .ok();
}

#[inline]
pub fn read_live_calendar() -> LiveCalendarSnapshot {
    CAL_STORE
        .get_or_init(|| Mutex::new(LiveCalendarSnapshot::default()))
        .try_lock()
        .map(|g| *g)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_calendar_disk_cache_displays_age_and_respects_ttl() {
        let tmp = std::env::temp_dir().join("gaia_test_calendar_cache.txt");
        let _ = std::fs::remove_file(&tmp);
        let raw = "2026-12-14 | 18:00 | Cinéma Salon | Québec\n";
        let t0 = 1_765_000_000u64;
        assert!(save_calendar_cache_at(&tmp, t0, raw));

        let snap = load_calendar_cache_at(&tmp, t0 + 7200, CALENDAR_CACHE_TTL_SECS).expect("cache hit");
        assert_eq!(snap.count, 1);
        assert_eq!(snap.events[0].title.as_str(), "Cinéma Salon");
        assert_eq!(snap.cache_age_label.as_str(), "il y a 2 h");

        assert!(load_calendar_cache_at(&tmp, t0 + CALENDAR_CACHE_TTL_SECS + 5, CALENDAR_CACHE_TTL_SECS).is_none());
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn parse_calendar_text_supports_multiple_formats_and_skips_bom() {
        let raw = "\u{feff}GAIA_CACHE_TS=123\n2026-12-15 · 09:30 | Dentiste | Centre-ville\n2026-12-16 - 20:00 | Match | Colisée\nDemain | Course\n";
        let snap = parse_calendar_text(raw);
        assert_eq!(snap.count, 3);
        assert_eq!(snap.events[0].date.as_str(), "2026-12-15");
        assert_eq!(snap.events[0].time.as_str(), "09:30");
        assert_eq!(snap.events[0].title.as_str(), "Dentiste");
        assert_eq!(snap.events[1].time.as_str(), "20:00");
        assert_eq!(snap.events[2].title.as_str(), "Course");
    }
}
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
        }
    }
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
                    "/data/data/org.gaiatv.gaia/files/calendar_live.txt",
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
                if let Some(raw) = raw_opt {
                    let mut snap = LiveCalendarSnapshot::default();
                    for line in raw.lines().take(6) {
                        let clean = line.trim_start_matches('\u{feff}').trim();
                        if clean.is_empty() {
                            continue;
                        }
                        let mut it = clean.split('|');
                        let f0 = it.next().map(|s| s.trim()).unwrap_or("");
                        let f1 = it.next().map(|s| s.trim()).unwrap_or("");
                        let f2 = it.next().map(|s| s.trim()).unwrap_or("");
                        let f3 = it.next().map(|s| s.trim()).unwrap_or("");

                        if !f1.is_empty() {
                            let (d, tm, tit, lc) = if !f3.is_empty() {
                                // Format: date | time | title | location
                                (f0, f1, f2, f3)
                            } else if !f2.is_empty() {
                                // Format: date_time | title | location
                                if let Some((d_part, t_part)) = f0.split_once('·') {
                                    (d_part.trim(), t_part.trim(), f1, f2)
                                } else if let Some((d_part, t_part)) = f0.split_once(" - ") {
                                    (d_part.trim(), t_part.trim(), f1, f2)
                                } else {
                                    (f0, "", f1, f2)
                                }
                            } else {
                                // Format: time | title OR date_time | title
                                if let Some((d_part, t_part)) = f0.split_once('·') {
                                    (d_part.trim(), t_part.trim(), f1, "")
                                } else {
                                    (f0, "", f1, "")
                                }
                            };

                            snap.events[snap.count].date.set_str(d);
                            snap.events[snap.count].time.set_str(tm);
                            snap.events[snap.count].title.set_str(tit);
                            snap.events[snap.count].loc.set_str(lc);
                            snap.count += 1;
                        }
                    }
                    if snap.count > 0 {
                        if let Ok(mut g) = store.lock() {
                            *g = snap;
                        }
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
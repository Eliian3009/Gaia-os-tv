//! GAIA-TV OS — Atlas d'Icônes UI + Double-Buffer Météo 3 Jours & Agenda
//! Zéro allocation dynamique par frame, synchronisation atomique lock-free.

use std::sync::atomic::{AtomicUsize, Ordering};

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UiIcon {
    Netflix     = 0,  // N manga pinceau noir & entaille rouge
    YouTube     = 1,  // Bouton play pinceau noir & triangle rouge
    Doom        = 2,  // Mark of the Slayer pinceau rouge sang & noir
    GtaPs1      = 3,  // Manette PS1 & GTA calligraphiée noir & rouge
    Arcade      = 4,  // Stick & boutons arcade calligraphiés
    Snes        = 5,  // Manette 16-bit Super Famicom
    Spotify     = 6,  // Ondes sonores pinceau dynamique rouge & noir
    Stremio     = 7,  // Faisceau de vision manga & orbe rouge
    Jellyfin    = 8,  // Nageoire fluide d'encre noire & flamme rouge
    GlassEarth  = 9,  // Orbe terrestre en verre 3D calligraphié & halo cyan
    LogoGaia    = 10, // Arbre en verre GAIA / Ensō calligraphié & sceau rouge
    Hdmi        = 11, // Fiche HDMI & éclair rouge manga
    Settings    = 12, // Shuriken / engrenage noir & rouge
    WxSnowSun   = 13, // Soleil Hinomaru rouge & nuage d'encre
    SmartHome   = 14, // Pagode / temple rouge & noir
    Wifi6       = 15, // Ondes Wi-Fi encre noire & point rouge
}

/// Retourne [u0, v0, u1, v1] dans l'atlas 256x256 (0 allocation)
pub const fn icon_uv(icon: UiIcon) -> [f32; 4] {
    let idx = icon as u32;
    let col = (idx % 4) as f32;
    let row = (idx / 4) as f32;
    let step = 0.25;
    [col * step, row * step, (col + 1.0) * step, (row + 1.0) * step]
}

/// Convertit un code météo WMO (Open-Meteo) en icône de l'atlas
pub const fn wmo_to_icon(_code: u8) -> UiIcon {
    UiIcon::WxSnowSun
}

/// Chaîne fixe sur la pile (zéro allocation heap)
#[derive(Copy, Clone)]
pub struct FixedStr<const N: usize> {
    buf: [u8; N],
    len: u8,
}

impl<const N: usize> FixedStr<N> {
    pub const fn empty() -> Self { Self { buf: [0; N], len: 0 } }
    #[allow(clippy::should_implement_trait)] // Justification: méthode from_str dédiée retournant Self (API historique sans Err)
    pub fn from_str(s: &str) -> Self {
        let mut res = Self::empty();
        res.set(s);
        res
    }
    pub fn set(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let n = bytes.len().min(N);
        self.buf[..n].copy_from_slice(&bytes[..n]);
        self.len = n as u8;
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }
}

#[derive(Copy, Clone)]
pub struct DayForecast {
    pub label: FixedStr<12>, // "1 jour", "2 jour", "3 jour"
    pub temp_c: i8,
    pub icon: UiIcon,
}

#[derive(Copy, Clone)]
pub struct CalendarItem {
    pub title: FixedStr<40>,
    pub time_range: FixedStr<20>, // "18h30 - 19h15"
    pub accent_rgba: [u8; 4],     // Barre verticale colorée (bleu, vert, rouge)
}

#[derive(Copy, Clone)]
pub struct InfoSnapshot {
    pub generation: u32,
    pub clock_hhmm: FixedStr<8>,  // "09:54"
    pub hour_f: f32,              // 9.90 (pilote DIURNAL_PHASES)
    pub current_temp_c: i8,       // -1
    pub current_icon: UiIcon,
    pub forecast_3d: [DayForecast; 3],
    pub events: [CalendarItem; 3],
    pub event_count: u8,
    pub wifi_ok: bool,
    pub hdr_active: bool,
    pub pc_gpu_temp: u8,          // Mission Control (RTX 4070 Ti)
    pub pc_cpu_load: u8,
}

impl InfoSnapshot {
    pub const fn default_init() -> Self {
        Self {
            generation: 1,
            clock_hhmm: FixedStr::empty(),
            hour_f: 12.0,
            current_temp_c: -1,
            current_icon: UiIcon::WxSnowSun,
            forecast_3d: [
                DayForecast { label: FixedStr::empty(), temp_c: -1, icon: UiIcon::WxSnowSun },
                DayForecast { label: FixedStr::empty(), temp_c: -4, icon: UiIcon::WxSnowSun },
                DayForecast { label: FixedStr::empty(), temp_c: 1,  icon: UiIcon::WxSnowSun },
            ],
            events: [
                CalendarItem { title: FixedStr::empty(), time_range: FixedStr::empty(), accent_rgba: [58, 134, 255, 255] },
                CalendarItem { title: FixedStr::empty(), time_range: FixedStr::empty(), accent_rgba: [46, 196, 182, 255] },
                CalendarItem { title: FixedStr::empty(), time_range: FixedStr::empty(), accent_rgba: [231, 111, 81, 255] },
            ],
            event_count: 3,
            wifi_ok: true,
            hdr_active: true,
            pc_gpu_temp: 42,
            pc_cpu_load: 18,
        }
    }
}

pub struct HudDoubleBuffer {
    slots: [std::cell::UnsafeCell<InfoSnapshot>; 2],
    active: AtomicUsize,
}
// SAFETY: double tampon écrivain unique (slot inactif) publié par atomic Release/Acquire.
unsafe impl Sync for HudDoubleBuffer {}

pub static HUD_BUFFER: HudDoubleBuffer = HudDoubleBuffer::new();

impl HudDoubleBuffer {
    pub const fn new() -> Self {
        Self {
            slots: [
                std::cell::UnsafeCell::new(InfoSnapshot::default_init()),
                std::cell::UnsafeCell::new(InfoSnapshot::default_init()),
            ],
            active: AtomicUsize::new(0),
        }
    }

    /// Lecture thread OpenGL : 0 mutex, 0 alloc
    pub fn read(&self) -> &InfoSnapshot {
        let idx = self.active.load(Ordering::Acquire);
        // SAFETY: slot actif immuable en lecture, publié par Acquire sur active_idx.
        unsafe { &*self.slots[idx].get() }
    }

    /// Écriture thread Logique/Réseau (producteur unique)
    pub fn update<F: FnOnce(&mut InfoSnapshot)>(&self, f: F) {
        let cur = self.active.load(Ordering::Relaxed);
        let next = 1 - cur;
        // SAFETY: slot inactif exclusivement mutable par l'écrivain unique ou appel POSIX libc::time(null).
        unsafe {
            let dst = &mut *self.slots[next].get();
            *dst = *self.slots[cur].get();
            f(dst);
            dst.generation = dst.generation.wrapping_add(1);
        }
        self.active.store(next, Ordering::Release);
    }
}

impl Default for HudDoubleBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Heure locale Québec exacte (suit automatiquement EST/EDT Android)
pub fn read_local_time() -> (u8, u8, f32) {
    #[cfg(unix)]
    // SAFETY: slot inactif exclusivement mutable par l'écrivain unique ou appel POSIX libc::time(null).
    unsafe {
        let now = libc::time(core::ptr::null_mut());
        let mut tm: libc::tm = core::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        let h = tm.tm_hour as u8;
        let m = tm.tm_min as u8;
        let hour_f = (h as f32) + (m as f32) / 60.0 + (tm.tm_sec as f32) / 3600.0;
        (h, m, hour_f)
    }
    #[cfg(not(unix))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let offset_secs = crate::city_config::get().utc_offset_hours() * 3600;
        let local_secs = (secs as i64 + offset_secs).rem_euclid(86_400);
        let h = ((local_secs / 3600) % 24) as u8;
        let m = ((local_secs % 3600) / 60) as u8;
        let s = (local_secs % 60) as u8;
        let hour_f = (h as f32) + (m as f32) / 60.0 + (s as f32) / 3600.0;
        (h, m, hour_f)
    }
}

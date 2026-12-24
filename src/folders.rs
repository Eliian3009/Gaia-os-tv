//! GAIA-TV OS — Gestion des Dossiers Modaux et Interfaces de Deuxième Niveau
//! 1. Dossier VIDÉO (Streaming & VOD : Netflix, SmartTube, Kodi, Stremio, Spotify, Jellyfin)
//! 2. Dossier JEUX (Bibliothèque 36 Jeux Rétro 32-bits & WADs avec icônes distinctes)
//! 3. Dossier SOURCES TV (Sélecteur HDMI 1/2/3 : Alienware 4K 144Hz VRR, Consoles, eARC)
//! 4. Vue Détaillée CALENDRIER (Agenda Google complet 6 événements, horaires & lieux)
//! 5. Vue Détaillée MÉTÉO (Éphéméride Solaire Québec, Équation du Temps, 3-Day Forecast)
//! 6. Dossier GAIA (Modules Système : Ambilight, Télémétrie, Second Écran, Audio Zen, Coffre)
//!
//! 0 allocation dynamique par frame, navigation fluide au D-Pad / Clavier.

use crate::app_grid::{detected_compatible_games, GameHubItem, GAME_HUB_ITEMS};
use crate::spatial_os::LaunchTarget;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveFolderKind {
    None,
    Video,
    Games,
    Gaia,
    TvInputs,
    WeatherDetail,
    CalendarDetail,
    Apps,
    Settings,
    DlnaBrowser,
}

#[derive(Clone, Debug)]
pub struct AppOrStoreItem {
    pub title: String,
    pub subtitle: String,
    pub target: &'static str,
    pub is_store_dl: bool,
    pub installed: bool,
}

fn intern_pkg(s: &str) -> &'static str {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static POOL: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let map = POOL.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = map.lock() {
        if let Some(&existing) = guard.get(s) {
            return existing;
        }
        let leaked: &'static str = Box::leak(s.to_string().into_boxed_str());
        guard.insert(s.to_string(), leaked);
        return leaked;
    }
    ""
}

pub fn get_apps_and_store_items() -> Vec<AppOrStoreItem> {
    let installed = crate::jni_bridge::get_installed_apps_snapshot();
    let mut seen_pkgs = std::collections::HashSet::with_capacity(installed.len());
    let mut items = Vec::with_capacity(installed.len() + 8);
    for (title, pkg) in &installed {
        if pkg == "org.gaiatv.gaia" || !seen_pkgs.insert(pkg.to_ascii_lowercase()) {
            continue;
        }
        items.push(AppOrStoreItem {
            title: title.clone(),
            subtitle: pkg.clone(),
            target: intern_pkg(pkg),
            is_store_dl: false,
            installed: true,
        });
    }
    items.sort_by_key(|a| a.title.to_ascii_lowercase());

    let store_catalog = [
        ("store_dl:betterxcloud", "Xbox Game Pass · Better xCloud", "Cloud Gaming 1080p60 Android TV", "betterxcloud"),
        ("store_dl:smarttube", "SmartTube (Store)",    "YouTube sans pub · Open Source", "smarttube"),
        ("store_dl:kodi",      "Kodi 21 (Store)",      "Media Center SMB/DLNA",          "xbmc.kodi"),
        ("store_dl:vlc",       "VLC Android (Store)",  "Lecteur vidéo 4K universel",     "videolan.vlc"),
        ("store_dl:moonlight", "Moonlight TV (Store)", "Stream PC 4K 120Hz",             "limelight"),
        ("store_dl:retroarch", "RetroArch (Store)",    "Émulateur multi-consoles",       "retroarch"),
        ("store_dl:fdroid",    "F-Droid Store",        "Catalogue d'apps libres",        "fdroid"),
        ("store_dl:freedoom",  "Freedoom 1+2 (.WAD)",  "FPS libre pour GAIA DOOM",       "freedoom"),
    ];

    for (act, title, desc, match_key) in store_catalog {
        let already = if match_key == "freedoom" {
            std::path::Path::new(crate::paths::WAD_FREEDOOM1).exists()
        } else {
            installed.iter().any(|(_, p)| p.to_ascii_lowercase().contains(match_key))
        };
        if !already {
            items.push(AppOrStoreItem {
                title: title.to_string(),
                subtitle: desc.to_string(),
                target: act,
                is_store_dl: true,
                installed: false,
            });
        }
    }
    items
}

/// Accès zéro-allocation au catalogue Apps & Store (mis en cache tant que `INSTALLED_APPS_COUNT` ne change pas).
pub fn with_apps_and_store_items<F, R>(f: F) -> R
where
    F: FnOnce(&[AppOrStoreItem]) -> R,
{
    use std::sync::{atomic::Ordering, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<(usize, Vec<AppOrStoreItem>)>> = OnceLock::new();
    let count_now = crate::jni_bridge::INSTALLED_APPS_COUNT.load(Ordering::Relaxed);
    let lock = CACHE.get_or_init(|| Mutex::new((usize::MAX, Vec::new())));
    if let Ok(mut guard) = lock.lock() {
        if guard.0 != count_now || guard.1.is_empty() {
            guard.1 = get_apps_and_store_items();
            guard.0 = count_now;
        }
        return f(&guard.1);
    }
    let fallback = get_apps_and_store_items();
    f(&fallback)
}

#[derive(Clone, Copy, Debug)]
pub struct VideoAppItem {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub package_target: &'static str,
    pub accent_rgb: [f32; 3],
}

pub const VIDEO_APPS: [VideoAppItem; 6] = [
    VideoAppItem {
        id: "netflix",
        title: "Netflix",
        subtitle: "Films, Séries & 4K HDR",
        package_target: "com.netflix.ninja",
        accent_rgb: [0.89, 0.05, 0.09], // Rouge Netflix
    },
    VideoAppItem {
        id: "smarttube",
        title: "SmartTube",
        subtitle: "YouTube sans pub 60 FPS",
        package_target: "org.smarttube.stable,com.teamsmart.videomanager.tv,com.google.android.youtube.tv",
        accent_rgb: [0.95, 0.20, 0.15], // Rouge SmartTube
    },
    VideoAppItem {
        id: "kodi",
        title: "Kodi Media Center",
        subtitle: "Cinéma & Addons TV",
        package_target: "org.xbmc.kodi,com.amazon.amazonvideo.livingroom",
        accent_rgb: [0.10, 0.65, 0.90], // Bleu Kodi
    },
    VideoAppItem {
        id: "stremio",
        title: "Stremio 4K",
        subtitle: "Lecteur Multimédia & VOD",
        package_target: "tv.stremio.one,org.videolan.vlc,org.xbmc.kodi",
        accent_rgb: [0.55, 0.30, 0.85], // Violet Stremio
    },
    VideoAppItem {
        id: "spotify",
        title: "Spotify Music",
        subtitle: "Musique & Podcasts Hi-Fi",
        package_target: "com.spotify.tv.android,com.spotify.music",
        accent_rgb: [0.12, 0.84, 0.38], // Vert Spotify
    },
    VideoAppItem {
        id: "jellyfin",
        title: "Jellyfin / Plex",
        subtitle: "Médiathèque Personnelle 4K",
        package_target: "org.jellyfin.androidtv,com.plexapp.android,org.xbmc.kodi",
        accent_rgb: [0.00, 0.65, 0.90], // Bleu Jellyfin
    },
];

#[derive(Clone, Copy, Debug)]
pub struct TvInputItem {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub badge: &'static str,
    pub target: &'static str,
    pub accent_rgb: [f32; 3],
}

pub const TV_INPUT_ITEMS: [TvInputItem; 3] = [
    TvInputItem {
        id: "hdmi1",
        title: "HDMI 1 — PC Alienware",
        subtitle: "4K 144Hz VRR · Game Master ALLM",
        badge: "144 Hz VRR",
        target: "HDMI1",
        accent_rgb: [0.15, 0.75, 0.95], // Cyan Alienware
    },
    TvInputItem {
        id: "hdmi2",
        title: "HDMI 2 — Consoles Next-Gen",
        subtitle: "PlayStation 5 & Nintendo Switch",
        badge: "4K HDR 60",
        target: "HDMI2",
        accent_rgb: [0.95, 0.35, 0.20], // Rouge / Ambre
    },
    TvInputItem {
        id: "hdmi3",
        title: "HDMI 3 — Audio eARC",
        subtitle: "Barre de son Dolby Atmos & Ampli",
        badge: "eARC ATMOS",
        target: "HDMI3",
        accent_rgb: [0.65, 0.30, 0.90], // Violet Audio
    },
];

#[derive(Clone, Copy, Debug)]
pub struct GaiaModuleItem {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub action_cmd: &'static str,
    pub accent_rgb: [f32; 3],
}

pub const GAIA_MODULES: [GaiaModuleItem; 8] = [
    GaiaModuleItem {
        id: "sleep_timer",
        title: "Minuterie Veille",
        subtitle: "15 · 30 · 60 · 90 min / Off",
        action_cmd: "sleep_cycle",
        accent_rgb: [0.62, 0.72, 0.98],
    },
    GaiaModuleItem {
        id: "ambilight",
        title: "Ambilight TV UDP",
        subtitle: "Sync Ruban LED arrière 60 Hz",
        action_cmd: "gaia_ambilight",
        accent_rgb: [0.95, 0.60, 0.15],
    },
    GaiaModuleItem {
        id: "telemetry",
        title: "Télémétrie & Craie",
        subtitle: "Carte NASA 2K, Météo & Éphémérides",
        action_cmd: "gaia_telemetry",
        accent_rgb: [0.15, 0.85, 0.95],
    },
    GaiaModuleItem {
        id: "second_screen",
        title: "Télécommande QR",
        subtitle: "Second écran & appairage QR",
        action_cmd: "gaia_second_screen",
        accent_rgb: [0.85, 0.35, 0.95],
    },
    GaiaModuleItem {
        id: "globe",
        title: "Terre & Système 3D",
        subtitle: "Globe Terrestre & Orbite ISS",
        action_cmd: "gaia_globe",
        accent_rgb: [0.18, 0.82, 0.96],
    },
    GaiaModuleItem {
        id: "solar_tour",
        title: "Cycle Solaire 24h",
        subtitle: "Cycle diurne Québec (8 phases)",
        action_cmd: "gaia_solar_tour",
        accent_rgb: [0.98, 0.78, 0.25],
    },
    GaiaModuleItem {
        id: "vpn_switch",
        title: "VPN Natif (QC ↔ Paris)",
        subtitle: "Switch WireGuard Pur Rust",
        action_cmd: "vpn_cycle",
        accent_rgb: [0.30, 0.90, 0.72],
    },
    GaiaModuleItem {
        id: "vault",
        title: "Coffre WAD & ROMs",
        subtitle: "Explorateur jeux & sauvegardes",
        action_cmd: "gaia_vault",
        accent_rgb: [0.20, 0.82, 0.60],
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CategoryFolder {
    Games,
    Vod,
    Music,
    Sources,
    InstalledApps,
    FoldersUsb,
    Settings,
    GaiaTools,
}

#[derive(Clone, Copy, Debug)]
pub struct FolderTransition {
    pub progress: f32, // 0.0 = fermé, 1.0 = ouvert
    pub target: f32,
}

impl FolderTransition {
    pub const fn new() -> Self {
        Self { progress: 0.0, target: 0.0 }
    }

    pub fn set_open(&mut self, open: bool) {
        self.target = if open { 1.0 } else { 0.0 };
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let speed = 7.5; // ~130-180 ms de transition souple
        let diff = self.target - self.progress;
        let max_step = speed * dt;
        if diff.abs() <= max_step {
            self.progress = self.target;
        } else {
            self.progress += diff.signum() * max_step;
        }
    }

    pub fn eased(&self) -> f32 {
        let t = self.progress.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn is_visible(&self) -> bool {
        self.progress > 0.005
    }
}

impl Default for FolderTransition {
    fn default() -> Self {
        Self::new()
    }
}

/// État interactif des tiroirs/dossiers
#[derive(Clone, Copy, Debug)]
pub struct FolderNavigationState {
    pub active_folder: ActiveFolderKind,
    pub selected_idx: usize,
    pub category_filter_idx: usize,
    pub transition: FolderTransition,
}

impl Default for FolderNavigationState {
    fn default() -> Self {
        Self {
            active_folder: ActiveFolderKind::None,
            selected_idx: 0,
            category_filter_idx: 0,
            transition: FolderTransition::new(),
        }
    }
}

impl FolderNavigationState {
    pub fn is_open(&self) -> bool {
        self.active_folder != ActiveFolderKind::None || self.transition.is_visible()
    }

    pub fn open(&mut self, folder: ActiveFolderKind) {
        self.active_folder = folder;
        self.selected_idx = 0;
        self.transition.set_open(true);
    }

    pub fn close(&mut self) {
        self.transition.set_open(false);
    }

    pub fn tick(&mut self, dt: f32) {
        self.transition.step(dt);
        if !self.transition.is_visible() && self.transition.target == 0.0 {
            self.active_folder = ActiveFolderKind::None;
        }
    }

    pub fn move_grid(&mut self, dcol: i32, drow: i32) {
        let (len, cols): (i32, i32) = match self.active_folder {
            ActiveFolderKind::None => return,
            ActiveFolderKind::Video => (VIDEO_APPS.len() as i32, 3),
            ActiveFolderKind::Games => (detected_compatible_games().len() as i32, 4),
            ActiveFolderKind::Gaia => (GAIA_MODULES.len() as i32, 4),
            ActiveFolderKind::TvInputs => (TV_INPUT_ITEMS.len() as i32, 3),
            ActiveFolderKind::WeatherDetail => (3, 3),
            ActiveFolderKind::CalendarDetail => (6, 2),
            ActiveFolderKind::Apps => (with_apps_and_store_items(|l| l.len()) as i32, 4),
            ActiveFolderKind::Settings => (8, 2),
            ActiveFolderKind::DlnaBrowser => (crate::dlna_tv::item_count() as i32, 2),
        };
        if len <= 0 { return; }
        if cols == len && drow != 0 && dcol == 0 {
            return;
        }
        let delta = dcol + drow * cols;
        self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
    }

    pub fn move_selection(&mut self, delta: i32) {
        match self.active_folder {
            ActiveFolderKind::None => {}
            ActiveFolderKind::Video => {
                let len = VIDEO_APPS.len() as i32;
                self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
            }
            ActiveFolderKind::Games => {
                let len = detected_compatible_games().len() as i32;
                if len > 0 {
                    self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
                }
            }
            ActiveFolderKind::Gaia => {
                let len = GAIA_MODULES.len() as i32;
                self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
            }
            ActiveFolderKind::TvInputs => {
                let len = TV_INPUT_ITEMS.len() as i32;
                self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
            }
            ActiveFolderKind::WeatherDetail => {
                self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(3) as usize;
            }
            ActiveFolderKind::CalendarDetail => {
                self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(6) as usize;
            }
            ActiveFolderKind::Apps => {
                let len = with_apps_and_store_items(|l| l.len()) as i32;
                if len > 0 {
                    self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
                }
            }
            ActiveFolderKind::Settings => {
                self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(8) as usize;
            }
            ActiveFolderKind::DlnaBrowser => {
                let len = crate::dlna_tv::item_count() as i32;
                if len > 0 {
                    self.selected_idx = (self.selected_idx as i32 + delta).rem_euclid(len) as usize;
                }
            }
        }
    }

    pub fn current_video_app(&self) -> VideoAppItem {
        VIDEO_APPS[self.selected_idx.min(VIDEO_APPS.len() - 1)]
    }

    pub fn current_game(&self) -> GameHubItem {
        let list = detected_compatible_games();
        if list.is_empty() {
            return GAME_HUB_ITEMS[0];
        }
        GAME_HUB_ITEMS[list[self.selected_idx.min(list.len() - 1)]]
    }

    pub fn current_gaia_module(&self) -> GaiaModuleItem {
        GAIA_MODULES[self.selected_idx.min(GAIA_MODULES.len() - 1)]
    }

    pub fn current_tv_input(&self) -> TvInputItem {
        TV_INPUT_ITEMS[self.selected_idx.min(TV_INPUT_ITEMS.len() - 1)]
    }

    pub fn current_launch_target(&self) -> LaunchTarget {
        match self.active_folder {
            ActiveFolderKind::None => LaunchTarget::None,
            ActiveFolderKind::Video => {
                if self.selected_idx == 5 && !is_video_app_available(5) {
                    LaunchTarget::SystemAction("gaia_dlna_browser")
                } else {
                    let app = self.current_video_app();
                    LaunchTarget::AndroidApp(app.package_target)
                }
            }
            ActiveFolderKind::Games => {
                let game = self.current_game();
                if game.is_wad {
                    let start_map = if game.target.contains("DOOM2") || game.target.contains("PLUTONIA") || game.target.contains("TNT") || game.target.contains("HEXEN") {
                        "MAP01"
                    } else {
                        "E1M1"
                    };
                    LaunchTarget::DoomWad(game.target, start_map)
                } else {
                    LaunchTarget::RetroGame(game.id, game.system, game.core, game.rom_tag)
                }
            }
            ActiveFolderKind::Gaia => {
                let module = self.current_gaia_module();
                LaunchTarget::SystemAction(module.action_cmd)
            }
            ActiveFolderKind::TvInputs => {
                let item = self.current_tv_input();
                LaunchTarget::TvSource(item.target)
            }
            ActiveFolderKind::WeatherDetail => LaunchTarget::None,
            ActiveFolderKind::CalendarDetail => LaunchTarget::None,
            ActiveFolderKind::DlnaBrowser => LaunchTarget::None,
            ActiveFolderKind::Settings => {
                match self.selected_idx {
                    0 => {
                        let cur = crate::city_config::get();
                        let presets = &gaia_core::onboarding::CITY_PRESETS;
                        let pos = presets.iter().position(|c| c.name == cur.name()).unwrap_or(0);
                        let next = presets[(pos + 1) % presets.len()];
                        let _ = crate::city_config::apply_city(next.name, next.lat, next.lon, next.tz, cur.email());
                        LaunchTarget::None
                    }
                    1 => { gaia_core::module_prefs::update(|p| p.temp_fahrenheit = !p.temp_fahrenheit); LaunchTarget::None }
                    2 => { gaia_core::module_prefs::update(|p| p.weather_fx_enabled = !p.weather_fx_enabled); LaunchTarget::None }
                    3 => { gaia_core::module_prefs::update(|p| p.week_starts_monday = !p.week_starts_monday); LaunchTarget::None }
                    4 => { gaia_core::module_prefs::update(|p| p.calendar_private_mode = !p.calendar_private_mode); LaunchTarget::None }
                    5 => { gaia_core::module_prefs::update(|p| p.clock_24h = !p.clock_24h); LaunchTarget::None }
                    6 => { gaia_core::module_prefs::update(|p| p.solar_mode = p.solar_mode.next()); LaunchTarget::None }
                    _ => LaunchTarget::AndroidApp("com.android.tv.settings"),
                }
            }
            ActiveFolderKind::Apps => {
                with_apps_and_store_items(|list| {
                    if list.is_empty() {
                        LaunchTarget::None
                    } else {
                        let item = &list[self.selected_idx.min(list.len() - 1)];
                        if item.is_store_dl {
                            LaunchTarget::SystemAction(item.target)
                        } else {
                            LaunchTarget::AndroidApp(item.target)
                        }
                    }
                })
            }
        }
    }
}


pub fn compute_video_availability_mask(installed: &[(String, String)]) -> u8 {
    if installed.is_empty() {
        return 0x3F;
    }
    let mut mask = 0u8;
    for (i, app) in VIDEO_APPS.iter().enumerate() {
        let found = app.package_target.split(',').any(|cand| {
            let c = cand.trim();
            !c.is_empty() && installed.iter().any(|(_, pkg)| pkg.eq_ignore_ascii_case(c))
        });
        if found {
            mask |= 1u8 << i;
        }
    }
    mask
}

static VIDEO_AVAIL_MASK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0x3F);

pub fn refresh_video_availability_mask() {
    let installed = crate::jni_bridge::get_installed_apps_snapshot();
    let mask = compute_video_availability_mask(&installed);
    VIDEO_AVAIL_MASK.store(mask, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
pub fn is_video_app_available(idx: usize) -> bool {
    if idx >= VIDEO_APPS.len() {
        return false;
    }
    (VIDEO_AVAIL_MASK.load(std::sync::atomic::Ordering::Relaxed) & (1u8 << idx)) != 0
}

#[cfg(test)]
mod s2_tests {
    use super::*;

    #[test]
    fn test_s2_4_video_availability_mask() {
        assert_eq!(compute_video_availability_mask(&[]), 0x3F);
        let installed = vec![
            ("Netflix".to_string(), "com.netflix.ninja".to_string()),
            ("SmartTube".to_string(), "org.smarttube.stable".to_string()),
            ("Spotify".to_string(), "com.spotify.tv.android".to_string()),
        ];
        let m = compute_video_availability_mask(&installed);
        assert_eq!(m & (1 << 0), 1 << 0);
        assert_eq!(m & (1 << 1), 1 << 1);
        assert_eq!(m & (1 << 2), 0);
        assert_eq!(m & (1 << 3), 0);
        assert_eq!(m & (1 << 4), 1 << 4);
        assert_eq!(m & (1 << 5), 0);
    }
}

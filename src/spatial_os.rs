//! GAIA-TV OS — Navigation Spatiale par Catégories & Machine d'État
//! Gestion des 8 dossiers (Jeux, VOD, Musique, Sources, Apps, Dossiers, Paramètres, Tools)
//! et indexation des archives WAD (.WAD IWAD/PWAD).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::hardware::read_soc_temp_celsius;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualProfile {
    Day,
    Evening,
    Cinema,
}

pub struct SeasonalPalette {
    pub name: &'static str,
    pub accent_tint: [f32; 3],
    pub ambient_night_factor: f32,
    pub detail_enabled: bool,
}

/// Calcule la palette saisonnière pour le Québec en fonction du mois système (1..12)
pub fn get_quebec_seasonal_palette(month: u32, profile: VisualProfile) -> SeasonalPalette {
    let (base_accent, name) = match month {
        12 | 1 | 2 => ([0.75, 0.85, 0.95], "Hiver Québécois"),
        3..=5  => ([0.45, 0.95, 0.65], "Printemps Saint-Laurent"),
        6..=8  => ([1.00, 0.65, 0.15], "Été Boréal"),
        _          => ([0.94, 0.38, 0.18], "Automne Érable"),
    };

    let (ambient_night_factor, detail_enabled) = match profile {
        VisualProfile::Day => (0.0, true),
        VisualProfile::Evening => (0.75, false),
        VisualProfile::Cinema => (1.0, false),
    };

    SeasonalPalette {
        name,
        accent_tint: base_accent,
        ambient_night_factor,
        detail_enabled,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WadEntry {
    pub name: [u8; 32],
    pub name_len: usize,
    pub size_mb: f32,
    pub is_valid: bool,
}

impl Default for WadEntry {
    fn default() -> Self {
        Self {
            name: [0u8; 32],
            name_len: 0,
            size_mb: 0.0,
            is_valid: false,
        }
    }
}

pub fn scan_wads_directory(out: &mut [WadEntry; 32]) -> usize {
    let search_paths = [
        "/sdcard/Android/data/org.gaiatv.gaia/files/wads",
        crate::paths::ANDROID_WADS_DIR,
    ];

    let mut count = 0;
    for &dir in &search_paths {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                if count >= 32 { break; }
                let path = entry.path();
                if path.is_file() {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    if ext.eq_ignore_ascii_case("wad") {
                        if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                            let mut item = WadEntry::default();
                            let b = file_name.as_bytes();
                            let len = b.len().min(32);
                            item.name[..len].copy_from_slice(&b[..len]);
                            item.name_len = len;

                            if let Ok(meta) = entry.metadata() {
                                item.size_mb = meta.len() as f32 / (1024.0 * 1024.0);
                            }

                            if let Ok(mut f) = File::open(&path) {
                                let mut sig = [0u8; 4];
                                if f.read_exact(&mut sig).is_ok() {
                                    item.is_valid = &sig == b"IWAD" || &sig == b"PWAD";
                                }
                            }

                            out[count] = item;
                            count += 1;
                        }
                    }
                }
            }
        }
        if count > 0 { break; }
    }
    count
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenMode {
    CategoryFolders,
    InsideFolder(usize),
    DoomSession,
    ChalkboardScreensaver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchTarget {
    None,
    AndroidApp(&'static str),
    DoomWad(&'static str, &'static str),
    RetroGame(&'static str, &'static str, &'static str, &'static str), // (id, system, core, rom_tag)
    TvSource(&'static str),
    SystemAction(&'static str),
}

#[derive(Clone, Copy)]
pub struct FolderItem {
    pub title: &'static str,
    pub target: LaunchTarget,
}

#[derive(Clone, Copy)]
pub struct CategoryFolder {
    pub name: &'static str,
    pub items: &'static [FolderItem],
}

pub const GAMES_ITEMS: &[FolderItem] = &[
    FolderItem { title: "DOOM (1993) - E1M1", target: LaunchTarget::DoomWad("DOOM.WAD", "E1M1") },
    FolderItem { title: "DOOM II - MAP01", target: LaunchTarget::DoomWad("DOOM2.WAD", "MAP01") },
    FolderItem { title: "Freedoom Phase 1", target: LaunchTarget::DoomWad("freedoom1.wad", "E1M1") },
    FolderItem { title: "Freedoom Phase 2", target: LaunchTarget::DoomWad("freedoom2.wad", "MAP01") },
];

pub const VOD_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Netflix", target: LaunchTarget::AndroidApp("com.netflix.ninja") },
    FolderItem { title: "SmartTube", target: LaunchTarget::AndroidApp("org.smarttube.stable") },
    FolderItem { title: "Plex", target: LaunchTarget::AndroidApp("com.plexapp.android") },
    FolderItem { title: "Prime Video", target: LaunchTarget::AndroidApp("com.amazon.amazonvideo.livingroom") },
];

pub const MUSIC_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Spotify", target: LaunchTarget::AndroidApp("com.spotify.tv.android") },
    FolderItem { title: "VLC Media Player", target: LaunchTarget::AndroidApp("org.videolan.vlc") },
    FolderItem { title: "Synthé FM 48 kHz", target: LaunchTarget::SystemAction("toggle_synth") },
];

pub const SOURCES_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Entrée HDMI 1", target: LaunchTarget::TvSource("HDMI1") },
    FolderItem { title: "Entrée HDMI 2", target: LaunchTarget::TvSource("HDMI2") },
    FolderItem { title: "Entrée HDMI 3 (eARC)", target: LaunchTarget::TvSource("HDMI3") },
    FolderItem { title: "TV / Antenne", target: LaunchTarget::TvSource("TV") },
];

pub const INSTALLED_APPS_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Kodi", target: LaunchTarget::AndroidApp("org.xbmc.kodi") },
    FolderItem { title: "Steam Link", target: LaunchTarget::AndroidApp("com.valvesoftware.steamlink") },
];

pub const FOLDERS_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Dossier WADs", target: LaunchTarget::SystemAction("open_wads_dir") },
    FolderItem { title: "Sauvegardes", target: LaunchTarget::SystemAction("open_saves_dir") },
];

pub const SETTINGS_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Paramètres Android TV", target: LaunchTarget::AndroidApp("com.android.tv.settings") },
    FolderItem { title: "Basculer Mode Nuit", target: LaunchTarget::SystemAction("toggle_night") },
    FolderItem { title: "Économiseur Tableau", target: LaunchTarget::SystemAction("enter_screensaver") },
];

pub const GAIA_TOOLS_ITEMS: &[FolderItem] = &[
    FolderItem { title: "Télémétrie SoC Realtek", target: LaunchTarget::SystemAction("telemetry_soc") },
    FolderItem { title: "Vérifier Quota 11 Go", target: LaunchTarget::SystemAction("check_quota") },
    FolderItem { title: "NetStream (RTSP / ONVIF)", target: LaunchTarget::SystemAction("netstream") },
];

pub const CATEGORIES: [CategoryFolder; 8] = [
    CategoryFolder { name: "JEUX", items: GAMES_ITEMS },
    CategoryFolder { name: "VOD", items: VOD_ITEMS },
    CategoryFolder { name: "MUSIQUE", items: MUSIC_ITEMS },
    CategoryFolder { name: "SOURCES", items: SOURCES_ITEMS },
    CategoryFolder { name: "APPS INSTALLEES", items: INSTALLED_APPS_ITEMS },
    CategoryFolder { name: "DOSSIERS", items: FOLDERS_ITEMS },
    CategoryFolder { name: "PARAMETRES", items: SETTINGS_ITEMS },
    CategoryFolder { name: "GAIA TOOLS", items: GAIA_TOOLS_ITEMS },
];

/// Décodeur minimal d'en-tête WAD (IWAD / PWAD) et index des lumps
pub struct WadArchive {
    pub wad_type: [u8; 4],
    pub lump_offsets: HashMap<String, (u32, u32)>,
}

impl WadArchive {
    pub fn open_and_index(path: &str) -> Result<Self, &'static str> {
        let mut file = File::open(path).map_err(|_| "Fichier WAD introuvable")?;
        let mut header = [0u8; 12];
        file.read_exact(&mut header).map_err(|_| "En-tête WAD invalide")?;

        let wad_type = [header[0], header[1], header[2], header[3]];
        if &wad_type != b"IWAD" && &wad_type != b"PWAD" {
            return Err("Signature WAD non reconnue");
        }

        let num_lumps = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let info_table_ofs = u32::from_le_bytes([header[8], header[9], header[10], header[11]]) as u64;

        let mut dir_bytes = vec![0u8; num_lumps.saturating_mul(16)];
        file.seek(SeekFrom::Start(info_table_ofs))
            .map_err(|_| "Seek table WAD impossible")?;
        file.read_exact(&mut dir_bytes)
            .map_err(|_| "Lecture table WAD impossible")?;

        let mut lump_offsets = HashMap::with_capacity(num_lumps);
        for i in 0..num_lumps {
            let base = i * 16;
            let ofs = u32::from_le_bytes([
                dir_bytes[base],
                dir_bytes[base + 1],
                dir_bytes[base + 2],
                dir_bytes[base + 3],
            ]);
            let size = u32::from_le_bytes([
                dir_bytes[base + 4],
                dir_bytes[base + 5],
                dir_bytes[base + 6],
                dir_bytes[base + 7],
            ]);
            let name_slice = &dir_bytes[base + 8..base + 16];
            let end = name_slice.iter().position(|&b| b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&name_slice[..end]).to_ascii_uppercase();
            lump_offsets.insert(name, (ofs, size));
        }

        Ok(Self {
            wad_type,
            lump_offsets,
        })
    }

    pub fn has_map(&self, map_name: &str) -> bool {
        self.lump_offsets.contains_key(&map_name.to_ascii_uppercase())
    }
}

pub struct GaiaState {
    pub mode: ScreenMode,
    pub folder_cursor: usize,
    pub item_cursor: usize,
    pub night_mode: bool,
    pub quality_detailed: bool,
    pub visual_profile: VisualProfile,
    pub scanned_wads: [WadEntry; 32],
    pub scanned_wads_count: usize,
    pub last_activity: Instant,
    pub idle_timeout_secs: u64,
    pub cached_temp_c: f32,
    pub frame_count: u64,
    pub active_wad_map: Option<(String, String)>,
    pub pending_launch: LaunchTarget,
}

impl Default for GaiaState {
    fn default() -> Self {
        Self {
            mode: ScreenMode::CategoryFolders,
            folder_cursor: 0,
            item_cursor: 0,
            night_mode: true,
            quality_detailed: false,
            visual_profile: VisualProfile::Evening,
            scanned_wads: [WadEntry::default(); 32],
            scanned_wads_count: 0,
            last_activity: Instant::now(),
            idle_timeout_secs: 120,
            cached_temp_c: 46.0,
            frame_count: 0,
            active_wad_map: None,
            pending_launch: LaunchTarget::None,
        }
    }
}

impl GaiaState {
    pub fn take_launch_target(&mut self) -> LaunchTarget {
        std::mem::replace(&mut self.pending_launch, LaunchTarget::None)
    }

    pub fn touch(&mut self, now: Instant) {
        self.last_activity = now;
        if self.mode == ScreenMode::ChalkboardScreensaver {
            self.mode = ScreenMode::CategoryFolders;
        }
    }

    pub fn on_dpad(&mut self, dx: isize, dy: isize, now: Instant) {
        self.touch(now);
        let step = dx + dy * 2;
        match self.mode {
            ScreenMode::CategoryFolders => {
                let len = CATEGORIES.len() as isize;
                self.folder_cursor = ((self.folder_cursor as isize + step).rem_euclid(len)) as usize;
            }
            ScreenMode::InsideFolder(f_idx) => {
                let items = CATEGORIES[f_idx].items;
                if !items.is_empty() {
                    let len = items.len() as isize;
                    self.item_cursor = ((self.item_cursor as isize + step).rem_euclid(len)) as usize;
                }
            }
            ScreenMode::ChalkboardScreensaver | ScreenMode::DoomSession => {}
        }
    }

    pub fn on_select(&mut self, now: Instant) {
        self.touch(now);
        match self.mode {
            ScreenMode::CategoryFolders => {
                self.item_cursor = 0;
                if self.folder_cursor == 0 {
                    self.scanned_wads_count = scan_wads_directory(&mut self.scanned_wads);
                    log::info!("GAIA-SPATIAL: Scan WADs a l'ouverture Jeux -> {} fichiers trouves", self.scanned_wads_count);
                }
                self.mode = ScreenMode::InsideFolder(self.folder_cursor);
            }
            ScreenMode::InsideFolder(f_idx) => {
                if let Some(item) = CATEGORIES[f_idx].items.get(self.item_cursor) {
                    match item.target {
                        LaunchTarget::DoomWad(wad_file, map_code) => {
                            self.active_wad_map = Some((wad_file.to_string(), map_code.to_string()));
                            self.mode = ScreenMode::DoomSession;
                            self.pending_launch = item.target;
                        }
                        LaunchTarget::SystemAction("enter_screensaver") => {
                            self.mode = ScreenMode::ChalkboardScreensaver;
                        }
                        LaunchTarget::SystemAction("toggle_night") => {
                            self.night_mode = !self.night_mode;
                        }
                        LaunchTarget::SystemAction("telemetry_soc") => {
                            self.cached_temp_c = read_soc_temp_celsius();
                        }
                        other => {
                            self.pending_launch = other;
                        }
                    }
                }
            }
            ScreenMode::ChalkboardScreensaver => {
                self.mode = ScreenMode::CategoryFolders;
            }
            ScreenMode::DoomSession => {}
        }
    }

    pub fn on_back(&mut self, now: Instant) {
        self.touch(now);
        match self.mode {
            ScreenMode::InsideFolder(_) => {
                self.mode = ScreenMode::CategoryFolders;
            }
            ScreenMode::DoomSession => {
                self.mode = ScreenMode::InsideFolder(0);
            }
            ScreenMode::ChalkboardScreensaver => {
                self.mode = ScreenMode::CategoryFolders;
            }
            ScreenMode::CategoryFolders => {}
        }
    }

    pub fn tick_frame(&mut self, now: Instant, rms_energy: f32) {
        self.frame_count = self.frame_count.wrapping_add(1);
        if self.frame_count.is_multiple_of(120) {
            self.cached_temp_c = read_soc_temp_celsius();
        }
        if self.mode != ScreenMode::ChalkboardScreensaver
            && self.mode != ScreenMode::DoomSession
            && now.duration_since(self.last_activity).as_secs() >= self.idle_timeout_secs
        {
            self.mode = ScreenMode::ChalkboardScreensaver;
        }
        let energy_bits = rms_energy.max(0.0).to_bits();
        GLOBAL_RMS_BITS.store(energy_bits, Ordering::Relaxed);
    }
}

static GLOBAL_RMS_BITS: AtomicU32 = AtomicU32::new(0);
static GLOBAL_GAIA_STATE: OnceLock<Mutex<GaiaState>> = OnceLock::new();

pub fn global_state() -> &'static Mutex<GaiaState> {
    GLOBAL_GAIA_STATE.get_or_init(|| Mutex::new(GaiaState::default()))
}

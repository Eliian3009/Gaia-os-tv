//! GAIA-TV OS — Interface 3D à Sélecteur Radial / Anneau Orbital
//! Conçu pour un budget mémoire réduit (< 35 Mo) et zéro discard sur GPU PowerVR BXE-4-32 (TBDR).

use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialActionKind {
    OpenGameHub,
    LaunchDoomWad,
    ToggleQualityMode,
    ToggleNightMode,
    OpenTelemetry,
    SwitchHdmi(u8),
    BackToGrid,
    OpenFreeLibrary,
}

#[derive(Clone, Copy, Debug)]
pub struct RadialSlot {
    pub id: usize,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub angle_rad: f32,
    pub action: RadialActionKind,
}

pub const RADIAL_SLOT_COUNT: usize = 8;

pub const RADIAL_SLOTS: [RadialSlot; RADIAL_SLOT_COUNT] = [
    RadialSlot {
        id: 0,
        label: "HUB 36 JEUX",
        subtitle: "Catalogue rétro & 32 bits",
        angle_rad: 0.0,
        action: RadialActionKind::OpenGameHub,
    },
    RadialSlot {
        id: 1,
        label: "DOOM / WAD",
        subtitle: "Démarrage direct .WAD",
        angle_rad: std::f32::consts::FRAC_PI_4,
        action: RadialActionKind::LaunchDoomWad,
    },
    RadialSlot {
        id: 2,
        label: "QUALITE GPU",
        subtitle: "Fluide / Détaillé",
        angle_rad: std::f32::consts::FRAC_PI_2,
        action: RadialActionKind::ToggleQualityMode,
    },
    RadialSlot {
        id: 3,
        label: "MODE NUIT",
        subtitle: "Ambiance douce salon",
        angle_rad: 3.0 * std::f32::consts::FRAC_PI_4,
        action: RadialActionKind::ToggleNightMode,
    },
    RadialSlot {
        id: 4,
        label: "TELEMETRIE",
        subtitle: "FPS, °C SoC et RAM libre",
        angle_rad: std::f32::consts::PI,
        action: RadialActionKind::OpenTelemetry,
    },
    RadialSlot {
        id: 5,
        label: "HDMI 1",
        subtitle: "Entrée matérielle TV",
        angle_rad: 5.0 * std::f32::consts::FRAC_PI_4,
        action: RadialActionKind::SwitchHdmi(1),
    },
    RadialSlot {
        id: 6,
        label: "HDMI 2",
        subtitle: "Entrée matérielle TV",
        angle_rad: 3.0 * std::f32::consts::FRAC_PI_2,
        action: RadialActionKind::SwitchHdmi(2),
    },
    RadialSlot {
        id: 7,
        label: "LIBRE-SERVICE",
        subtitle: "Bibliothèque & ROMs USB",
        angle_rad: 7.0 * std::f32::consts::FRAC_PI_4,
        action: RadialActionKind::OpenFreeLibrary,
    },
];

#[derive(Clone, Debug)]
pub struct RadialInterfaceState {
    pub active: bool,
    pub selected_slot: usize,
    pub ring_angle: f32,
    pub target_angle: f32,
    pub pulse_phase: f32,
    pub detailed_quality: bool,
    pub night_mode: bool,
    pub stick_x: f32,
    pub stick_y: f32,
    pub last_status: String,
}

impl Default for RadialInterfaceState {
    fn default() -> Self {
        Self {
            active: false, // Inactif par défaut, ouvert par raccourci/télécommande
            selected_slot: 0,
            ring_angle: 0.0,
            target_angle: 0.0,
            pulse_phase: 0.0,
            detailed_quality: false,
            night_mode: false,
            stick_x: 0.0,
            stick_y: 0.0,
            last_status: String::from("PRET"),
        }
    }
}

impl RadialInterfaceState {
    pub fn open(&mut self) {
        self.active = true;
        self.pulse_phase = 0.0;
        self.sync_target_angle();
        self.last_status = String::from("ANNEAU ACTIF");
    }

    pub fn close_and_reset_inputs(&mut self) {
        self.active = false;
        self.stick_x = 0.0;
        self.stick_y = 0.0;
        self.last_status = String::from("RETOUR GRILLE");
    }

    pub fn reset_all_inputs(&mut self) {
        self.stick_x = 0.0;
        self.stick_y = 0.0;
    }

    #[inline]
    pub fn quality_uniform(&self) -> f32 {
        if self.detailed_quality { 1.0 } else { 0.0 }
    }

    #[inline]
    pub fn current_slot(&self) -> RadialSlot {
        RADIAL_SLOTS[self.selected_slot % RADIAL_SLOT_COUNT]
    }

    fn sync_target_angle(&mut self) {
        let step = std::f32::consts::TAU / (RADIAL_SLOT_COUNT as f32);
        self.target_angle = -((self.selected_slot % RADIAL_SLOT_COUNT) as f32) * step;
    }

    pub fn step_selection(&mut self, delta: isize) -> bool {
        if !self.active { return false; }
        let count = RADIAL_SLOT_COUNT as isize;
        let next = ((self.selected_slot as isize + delta).rem_euclid(count)) as usize;
        let changed = next != self.selected_slot;
        self.selected_slot = next;
        self.sync_target_angle();
        if changed { self.pulse_phase = 0.0; }
        changed
    }

    pub fn tick(&mut self, dt_secs: f32) {
        let dt = dt_secs.clamp(0.0, 0.1);
        let blend = (dt * 12.0).clamp(0.0, 1.0);
        self.ring_angle += (self.target_angle - self.ring_angle) * blend;
        self.pulse_phase = (self.pulse_phase + dt * 3.5) % std::f32::consts::TAU;
    }

    pub fn confirm_selected(&mut self) -> RadialActionKind {
        let slot = self.current_slot();
        match slot.action {
            RadialActionKind::ToggleQualityMode => {
                self.detailed_quality = !self.detailed_quality;
                self.last_status = if self.detailed_quality { String::from("QUALITE: DETAILLE") } else { String::from("QUALITE: FLUIDE") };
            }
            RadialActionKind::ToggleNightMode => {
                self.night_mode = !self.night_mode;
                self.last_status = if self.night_mode { String::from("MODE: NUIT") } else { String::from("MODE: JOUR") };
            }
            RadialActionKind::BackToGrid => {
                self.close_and_reset_inputs();
            }
            _ => {
                self.last_status = String::from(slot.label);
            }
        }
        slot.action
    }

    pub fn handle_back_button(&mut self) -> bool {
        if self.active {
            self.close_and_reset_inputs();
            true
        } else {
            self.reset_all_inputs();
            false
        }
    }

    pub fn status_bar_text(&self, fps: u32, temp_c: f32, free_ram_mb: u32) -> String {
        let slot = self.current_slot();
        let q_label = if self.detailed_quality { "DETAILLE" } else { "FLUIDE" };
        let n_label = if self.night_mode { "NUIT" } else { "JOUR" };
        format!("{} [{}] | {} | {} | {}FPS | {:.1}C | {}MB", slot.label, slot.subtitle, q_label, n_label, fps, temp_c, free_ram_mb)
    }
}

// ============================================================================
// Scanner Dynamique de ROMs / WADs (Bibliothèque Libre-Service)
// ============================================================================

pub const TV_WADS_DIR: &str = "/sdcard/Android/data/org.gaiatv.gaia/files/wads";
pub const TV_INTERNAL_WADS_DIR: &str = "/data/data/org.gaiatv.gaia/files/wads";

#[derive(Clone, Debug)]
pub struct DynamicRomItem {
    pub file_name: String,
    pub full_path: String,
    pub size_kb: u64,
}

pub fn scan_tv_rom_directory() -> Vec<DynamicRomItem> {
    let mut items: Vec<DynamicRomItem> = crate::app_grid::scan_tv_roms()
        .into_iter()
        .map(|r| {
            let file_name = std::path::Path::new(&r.path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&r.title)
                .to_string();
            DynamicRomItem {
                file_name,
                full_path: r.path,
                size_kb: r.size_kb,
            }
        })
        .collect();
    items.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    items
}

#[derive(Clone, Debug, Default)]
pub struct FreeLibraryMenu {
    pub open: bool,
    pub selected: usize,
    pub items: Vec<DynamicRomItem>,
}

pub type FreeLibraryMenuState = FreeLibraryMenu;

impl FreeLibraryMenu {
    pub fn open_and_rescan(&mut self) {
        self.items = scan_tv_rom_directory();
        self.selected = 0;
        self.open = true;
    }

    #[inline]
    pub fn open_and_scan(&mut self) {
        self.open_and_rescan();
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn step(&mut self, delta: isize) {
        if self.items.is_empty() {
            return;
        }
        let len = self.items.len() as isize;
        self.selected = ((self.selected as isize + delta).rem_euclid(len)) as usize;
    }

    pub fn current_item(&self) -> Option<&DynamicRomItem> {
        self.items.get(self.selected)
    }

    pub fn hud_summary(&self) -> String {
        if let Some(item) = self.current_item() {
            format!(
                "LIB [{}/{}] {} ({} KB) | [OK] Lancer  [B] Retour",
                self.selected + 1,
                self.items.len(),
                item.file_name,
                item.size_kb
            )
        } else {
            String::from("LIB : AUCUN FICHIER ROM/WAD")
        }
    }
}

pub fn handle_free_library_key<F>(
    lib: &mut FreeLibraryMenuState,
    key_code: i32,
    pressed: bool,
    on_launch_file: F,
) -> bool
where
    F: FnOnce(&str),
{
    if !pressed || !lib.open {
        return false;
    }
    match key_code {
        21 | 19 => {
            lib.step(-1);
            true
        }
        22 | 20 => {
            lib.step(1);
            true
        }
        23 | 66 | 96 => {
            if let Some(item) = lib.current_item() {
                let path = item.full_path.clone();
                lib.close();
                on_launch_file(&path);
            }
            true
        }
        4 | 97 | 111 => {
            lib.close();
            true
        }
        _ => false,
    }
}

// ============================================================================
// Bibliothèque Libre-Service & Open-Source
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeEntryKind {
    WadAsset,
    RetroOrChip8,
    OpenSourceApp,
}

#[derive(Clone, Copy, Debug)]
pub struct FreeLibraryEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub license_or_tag: &'static str,
    pub kind: FreeEntryKind,
    pub local_path_or_pkg: &'static str,
}

pub const FREE_LIBRARY_ITEMS: &[FreeLibraryEntry] = &[
    FreeLibraryEntry {
        id: "freedoom1",
        title: "Freedoom: Phase 1",
        license_or_tag: "LIBRE · WAD",
        kind: FreeEntryKind::WadAsset,
        local_path_or_pkg: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad",
    },
    FreeLibraryEntry {
        id: "freedoom2",
        title: "Freedoom: Phase 2",
        license_or_tag: "LIBRE · WAD",
        kind: FreeEntryKind::WadAsset,
        local_path_or_pkg: "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom2.wad",
    },
    FreeLibraryEntry {
        id: "retroarch_free",
        title: "RetroArch (Cores Libres)",
        license_or_tag: "OPEN-SOURCE · RETRO",
        kind: FreeEntryKind::OpenSourceApp,
        local_path_or_pkg: "com.retroarch,com.retroarch.ra32",
    },
    FreeLibraryEntry {
        id: "vlc_free",
        title: "VLC Media Player",
        license_or_tag: "OPEN-SOURCE · MEDIA",
        kind: FreeEntryKind::OpenSourceApp,
        local_path_or_pkg: "org.videolan.vlc",
    },
];

pub fn check_free_entry_available(entry: &FreeLibraryEntry) -> bool {
    match entry.kind {
        FreeEntryKind::WadAsset | FreeEntryKind::RetroOrChip8 => {
            Path::new(entry.local_path_or_pkg).exists()
        }
        FreeEntryKind::OpenSourceApp => !entry.local_path_or_pkg.is_empty(),
    }
}

// ============================================================================
// Helpers Géométrie & Dispatch
// ============================================================================

pub fn build_radial_ring_quad(y_level: f32, half_size: f32) -> Vec<f32> {
    let x0 = -half_size;
    let x1 = half_size;
    let z0 = -half_size;
    let z1 = half_size;
    vec![
        x0, y_level, z1, 0.0, 1.0,
        x1, y_level, z1, 1.0, 1.0,
        x1, y_level, z0, 1.0, 0.0,
        x0, y_level, z1, 0.0, 1.0,
        x1, y_level, z0, 1.0, 0.0,
        x0, y_level, z0, 0.0, 0.0,
    ]
}

pub const DEFAULT_DOOM_WAD_PATH: &str =
    "/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD";

pub fn dispatch_radial_action_with_gaia(
    action: RadialActionKind,
    radial: &mut RadialInterfaceState,
    phases: &mut crate::gaia_phases_1_20::GaiaPhasesController,
    on_launch_wad: impl FnOnce(&'static str),
) {
    match action {
        RadialActionKind::OpenGameHub => {
            radial.close_and_reset_inputs();
            phases.open_game_hub();
            log::info!("GAIA-RADIAL -> Hub 36 jeux ouvert");
        }
        RadialActionKind::LaunchDoomWad => {
            radial.close_and_reset_inputs();
            log::info!("GAIA-RADIAL -> Lancement WAD : {}", DEFAULT_DOOM_WAD_PATH);
            on_launch_wad(DEFAULT_DOOM_WAD_PATH);
        }
        RadialActionKind::ToggleQualityMode => {
            let _ = phases.toggle_quality();
            radial.detailed_quality = phases.quality == crate::gaia_phases_1_20::QualityMode::Detaille;
            log::info!("GAIA-RADIAL -> Qualité basculée : {}", phases.quality.label());
        }
        RadialActionKind::ToggleNightMode => {
            phases.toggle_night_mode();
            radial.night_mode = phases.night_mode;
            log::info!("GAIA-RADIAL -> Mode Nuit basculé : {}", phases.night_mode);
        }
        RadialActionKind::OpenTelemetry => {
            log::info!(
                "GAIA-RADIAL -> Télémétrie : {:.1}C | {}MB | {}FPS",
                phases.soc_temp_c,
                phases.free_ram_mb,
                phases.current_fps
            );
        }
        RadialActionKind::SwitchHdmi(port) => {
            log::info!("GAIA-RADIAL -> Entrée HDMI {}", port);
            let _ = fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("HDMI:HDMI{}\n", port));
        }
        RadialActionKind::OpenFreeLibrary => {
            radial.close_and_reset_inputs();
            log::info!("GAIA-RADIAL -> Bibliothèque libre-service sélectionnée");
        }
        RadialActionKind::BackToGrid => {
            radial.close_and_reset_inputs();
            phases.close_game_hub_to_grid();
            log::info!("GAIA-RADIAL -> Retour grille");
        }
    }
}

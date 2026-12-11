//! GAIA-TV OS — Persistance Binaire Zéro-Copie (`bytemuck`, sans JSON)
//! Sauvegarde et restaure instantanément les ConVars & préférences sur la flash interne (`/data/data/.../gaia_state.bin`).
//! Format fixe 32 octets avec magic `GAIA`, compteur anti-bootloop (Safe Mode) et checksum FNV-1a.

#![allow(dead_code)]

use bytemuck::{Pod, Zeroable};
use std::path::Path;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct GaiaBinaryPersist {
    pub active_modules_lo: u64,// bits 0..63
    pub magic: [u8; 4],        // b"GAIA"
    pub active_modules_hi: u32,// bits 64..95
    pub version: u16,          // 1
    pub exposure_milli: u16,   // 1000 = 1.00
    pub halflambert_milli: u16,// 450 = 0.45
    pub target_fps: u16,       // 30 | 60
    pub eq_profile: u8,        // 0..4
    pub drc_night: u8,         // 0|1
    pub boot_failures: u8,     // compteur crashs consécutifs au démarrage
    pub safe_mode: u8,         // 1 si boot_failures >= 2
    pub checksum: u32,
}

impl GaiaBinaryPersist {
    pub fn compute_checksum(&self) -> u32 {
        let bytes = bytemuck::bytes_of(self);
        let mut h = 0x811C_9DC5u32;
        // Exclut les 4 derniers octets (checksum)
        for &b in &bytes[..bytes.len() - 4] {
            h ^= b as u32;
            h = h.wrapping_mul(16777619);
        }
        h
    }

    pub fn from_live() -> Self {
        use std::sync::atomic::Ordering::Relaxed;
        let theme_bit = crate::bento_renderer::get_diurnal_theme() as u32;
        let mut flags_lo = 0u64;
        if crate::generative_music::GENERATIVE_MUSIC_ACTIVE.load(Relaxed) { flags_lo |= 1 << 0; }
        if crate::binaural_engine::BINAURAL_ACTIVE.load(Relaxed) { flags_lo |= 1 << 1; }
        if crate::room_acoustics::VIRTUAL_BASS_ACTIVE.load(Relaxed) { flags_lo |= 1 << 2; }
        if crate::room_acoustics::DUCKING_ACTIVE.load(Relaxed) { flags_lo |= 1 << 3; }
        if crate::breathing_zen::BREATHING_ACTIVE.load(Relaxed) { flags_lo |= 1 << 4; }
        if crate::pomodoro_focus::POMODORO_ACTIVE.load(Relaxed) { flags_lo |= 1 << 5; }
        if crate::mod_tracker::MOD_TRACKER_ACTIVE.load(Relaxed) { flags_lo |= 1 << 6; }
        let cb = crate::color_grading::COLOR_BLIND_MODE.load(Relaxed) as u64;
        flags_lo |= (cb & 0x3) << 8;

        let cal = crate::convars::get_display_calibration();
        let font_x100 = (cal.font_scale * 100.0).round().clamp(0.0, 511.0) as u32;
        let over_x100 = (cal.overscan_pct * 100.0).round().clamp(0.0, 2047.0) as u32;
        let kiosk_bit = if crate::convars::is_kiosk_mode() { 1u32 << 22 } else { 0u32 };
        let hi_bits = 0x8000_0000
            | ((theme_bit & 0x7F) << 24)
            | (1u32 << 23)
            | kiosk_bit
            | ((over_x100 & 0x7FF) << 9)
            | (font_x100 & 0x1FF);

        let mut s = Self {
            active_modules_lo: flags_lo,
            magic: *b"GAIA",
            active_modules_hi: hi_bits,
            version: 1,
            exposure_milli: crate::convars::CVAR_EXPOSURE_MILLI.load(Relaxed) as u16,
            halflambert_milli: crate::convars::CVAR_HALFLAMBERT_MILLI.load(Relaxed) as u16,
            target_fps: crate::convars::CVAR_TARGET_FPS.load(Relaxed) as u16,
            eq_profile: crate::room_acoustics::get_eq_profile() as u8,
            drc_night: crate::room_acoustics::DRC_NIGHT_ACTIVE.load(Relaxed) as u8,
            boot_failures: 0,
            safe_mode: 0,
            checksum: 0,
        };
        s.checksum = s.compute_checksum();
        s
    }

    pub fn decode_checked(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < core::mem::size_of::<Self>() {
            return None;
        }
        let s: Self = *bytemuck::from_bytes(&bytes[..core::mem::size_of::<Self>()]);
        if &s.magic != b"GAIA" || s.version != 1 || s.checksum != s.compute_checksum() {
            return None;
        }
        Some(s)
    }

    pub fn is_safe_mode(&self) -> bool {
        self.boot_failures >= 2 || self.safe_mode != 0
    }

    pub fn apply_to_live(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        let eq_idx = (self.eq_profile as usize).min(crate::room_acoustics::EqProfile::ALL.len() - 1);
        crate::room_acoustics::set_eq_profile(crate::room_acoustics::EqProfile::ALL[eq_idx]);
        crate::room_acoustics::DRC_NIGHT_ACTIVE.store(self.drc_night != 0, Relaxed);
        crate::convars::CVAR_EXPOSURE_MILLI.store((self.exposure_milli as u32).clamp(400, 1600), Relaxed);
        crate::convars::CVAR_HALFLAMBERT_MILLI.store((self.halflambert_milli as u32).min(1000), Relaxed);
        crate::convars::CVAR_TARGET_FPS.store(if self.target_fps < 45 { 30 } else { 60 }, Relaxed);
        crate::generative_music::GENERATIVE_MUSIC_ACTIVE.store((self.active_modules_lo & (1 << 0)) != 0, Relaxed);
        crate::binaural_engine::BINAURAL_ACTIVE.store((self.active_modules_lo & (1 << 1)) != 0, Relaxed);
        crate::room_acoustics::VIRTUAL_BASS_ACTIVE.store((self.active_modules_lo & (1 << 2)) != 0, Relaxed);
        crate::room_acoustics::DUCKING_ACTIVE.store((self.active_modules_lo & (1 << 3)) != 0, Relaxed);
        crate::breathing_zen::BREATHING_ACTIVE.store((self.active_modules_lo & (1 << 4)) != 0, Relaxed);
        crate::pomodoro_focus::POMODORO_ACTIVE.store((self.active_modules_lo & (1 << 5)) != 0, Relaxed);
        crate::mod_tracker::MOD_TRACKER_ACTIVE.store((self.active_modules_lo & (1 << 6)) != 0, Relaxed);
        let cb_mode = match (self.active_modules_lo >> 8) & 0x3 {
            1 => crate::color_grading::ColorBlindMode::Deuteranopia,
            2 => crate::color_grading::ColorBlindMode::Protanopia,
            3 => crate::color_grading::ColorBlindMode::Tritanopia,
            _ => crate::color_grading::ColorBlindMode::Normal,
        };
        crate::color_grading::set_color_blind_mode(cb_mode);
        if (self.active_modules_hi & 0x8000_0000) != 0 {
            let t = match (self.active_modules_hi >> 24) & 0x7F {
                1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                _ => crate::bento_renderer::DiurnalTheme::MontFuji,
            };
            crate::bento_renderer::set_diurnal_theme(t);
        }
        if (self.active_modules_hi & (1 << 23)) != 0 {
            let font_x100 = self.active_modules_hi & 0x1FF;
            let over_x100 = (self.active_modules_hi >> 9) & 0x7FF;
            let fs = if font_x100 >= 50 { Some(font_x100 as f32 / 100.0) } else { None };
            let ov = Some(over_x100 as f32 / 100.0);
            crate::convars::set_display_calibration_internal(ov, fs, false);
            crate::convars::set_kiosk_mode_internal((self.active_modules_hi & (1 << 22)) != 0, false);
        }
    }
}

pub fn default_persist_path() -> &'static str {
    #[cfg(target_os = "android")]
    { "/data/data/org.gaiatv.gaia/files/gaia_state.bin" }
    #[cfg(not(target_os = "android"))]
    { "gaia_state.bin" }
}

fn load_snapshot_from_path(path: &Path) -> Option<GaiaBinaryPersist> {
    let bytes = std::fs::read(path).ok()?;
    GaiaBinaryPersist::decode_checked(&bytes)
}

fn save_snapshot_to_path(path: &Path, snap: &GaiaBinaryPersist) -> bool {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::write(path, bytemuck::bytes_of(snap)).is_ok()
}

pub fn save_live_to_disk() -> bool {
    let mut snap = GaiaBinaryPersist::from_live();
    if let Some(prev) = load_snapshot_from_path(Path::new(default_persist_path())) {
        snap.boot_failures = prev.boot_failures;
        snap.safe_mode = prev.safe_mode;
        snap.checksum = snap.compute_checksum();
    }
    save_snapshot_to_path(Path::new(default_persist_path()), &snap)
}

pub fn load_live_from_disk() -> bool {
    let Some(snap) = load_snapshot_from_path(Path::new(default_persist_path())) else {
        return false;
    };
    snap.apply_to_live();
    true
}

/// Incrémente `boot_failures` au démarrage avant l'init GL ; active `safe_mode` si >= 2.
pub fn mark_boot_attempt_at(path: &Path) -> u8 {
    let mut snap = load_snapshot_from_path(path).unwrap_or_else(GaiaBinaryPersist::from_live);
    snap.boot_failures = snap.boot_failures.saturating_add(1);
    snap.safe_mode = if snap.boot_failures >= 2 { 1 } else { 0 };
    snap.checksum = snap.compute_checksum();
    let _ = save_snapshot_to_path(path, &snap);
    snap.boot_failures
}

/// Marque le démarrage comme stable (réinitialise `boot_failures` et `safe_mode` à 0).
pub fn mark_boot_stable_at(path: &Path) -> bool {
    let mut snap = load_snapshot_from_path(path).unwrap_or_else(GaiaBinaryPersist::from_live);
    snap.boot_failures = 0;
    snap.safe_mode = 0;
    snap.checksum = snap.compute_checksum();
    save_snapshot_to_path(path, &snap)
}

/// Indique si le mode sans échec est déclenché (`boot_failures >= 2`).
pub fn is_safe_mode_triggered_at(path: &Path) -> bool {
    load_snapshot_from_path(path)
        .map(|s| s.boot_failures >= 2)
        .unwrap_or(false)
}

pub fn mark_boot_attempt() -> u8 {
    mark_boot_attempt_at(Path::new(default_persist_path()))
}

pub fn mark_boot_stable() -> bool {
    mark_boot_stable_at(Path::new(default_persist_path()))
}

pub fn is_safe_mode_triggered() -> bool {
    is_safe_mode_triggered_at(Path::new(default_persist_path()))
}

/// Sauvegarde l'état binaire courant vers un répertoire USB (`<dir>/gaia_state.bin`).
pub fn backup_to_usb_path(dir: &str) -> bool {
    let dst = Path::new(dir).join("gaia_state.bin");
    let snap = load_snapshot_from_path(Path::new(default_persist_path()))
        .unwrap_or_else(GaiaBinaryPersist::from_live);
    save_snapshot_to_path(&dst, &snap)
}

/// Restaure l'état binaire depuis un répertoire USB (`<dir>/gaia_state.bin`) et l'applique en live.
pub fn restore_from_usb_path(dir: &str) -> bool {
    let src = Path::new(dir).join("gaia_state.bin");
    let Some(snap) = load_snapshot_from_path(&src) else {
        return false;
    };
    snap.apply_to_live();
    save_snapshot_to_path(Path::new(default_persist_path()), &snap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zero_copy_roundtrip() {
        assert_eq!(core::mem::size_of::<GaiaBinaryPersist>(), 32);

        let snap = GaiaBinaryPersist::from_live();
        let bytes = bytemuck::bytes_of(&snap);
        let decoded = GaiaBinaryPersist::decode_checked(bytes).expect("valid snapshot");
        assert_eq!(snap, decoded);

        let mut corrupted = bytes.to_vec();
        corrupted[8] ^= 0xFF;
        assert!(GaiaBinaryPersist::decode_checked(&corrupted).is_none());
    }

    #[test]
    fn test_safe_mode_trigger_and_reset() {
        let tmp_path = std::env::temp_dir().join("gaia_test_safe_mode.bin");
        let _ = std::fs::remove_file(&tmp_path);

        assert!(!is_safe_mode_triggered_at(&tmp_path));
        assert_eq!(mark_boot_attempt_at(&tmp_path), 1);
        assert!(!is_safe_mode_triggered_at(&tmp_path));

        assert_eq!(mark_boot_attempt_at(&tmp_path), 2);
        assert!(is_safe_mode_triggered_at(&tmp_path));

        assert!(mark_boot_stable_at(&tmp_path));
        assert!(!is_safe_mode_triggered_at(&tmp_path));

        let snap = load_snapshot_from_path(&tmp_path).expect("saved snapshot");
        assert_eq!(snap.boot_failures, 0);
        assert_eq!(snap.safe_mode, 0);

        let _ = std::fs::remove_file(&tmp_path);
    }

    #[test]
    fn test_usb_backup_and_restore() {
        let usb_dir = std::env::temp_dir().join("gaia_test_usb_backup");
        let _ = std::fs::remove_dir_all(&usb_dir);
        let dir_str = usb_dir.to_str().expect("utf-8 temp path");

        assert!(backup_to_usb_path(dir_str));
        assert!(usb_dir.join("gaia_state.bin").exists());
        assert!(restore_from_usb_path(dir_str));

        let _ = std::fs::remove_dir_all(&usb_dir);
    }

    #[test]
    fn test_persist_calibration_and_kiosk_roundtrip() {
        crate::convars::set_display_calibration_internal(Some(3.5), Some(1.30), false);
        crate::convars::set_kiosk_mode_internal(true, false);

        let snap = GaiaBinaryPersist::from_live();
        assert_eq!(core::mem::size_of::<GaiaBinaryPersist>(), 32);
        let bytes = bytemuck::bytes_of(&snap);
        let decoded = GaiaBinaryPersist::decode_checked(bytes).expect("valid snapshot");

        crate::convars::set_display_calibration_internal(Some(0.0), Some(1.00), false);
        crate::convars::set_kiosk_mode_internal(false, false);

        decoded.apply_to_live();
        let cal = crate::convars::get_display_calibration();
        assert!((cal.overscan_pct - 3.5).abs() < 0.02);
        assert!((cal.font_scale - 1.30).abs() < 0.02);
        assert!(crate::convars::is_kiosk_mode());

        // Restore defaults cleanly for sibling tests
        crate::convars::set_display_calibration_internal(Some(0.0), Some(1.18), false);
        crate::convars::set_kiosk_mode_internal(false, false);
    }
}


// ─── S2.1 : derniere cible de lancement (fichier SEPARE, format 32 octets intact) ───
pub fn last_target_path() -> &'static str {
    #[cfg(target_os = "android")]
    { "/data/data/org.gaiatv.gaia/files/last_target.txt" }
    #[cfg(not(target_os = "android"))]
    { "last_target.txt" }
}

/// Sauvegarde `kind|value` (ex: `wad|DOOM.WAD:E1M1`, `app|com.netflix.ninja`).
pub fn save_last_target(kind: &str, value: &str) -> bool {
    if kind.is_empty() || kind.contains('|') || kind.contains('\n') || value.contains('\n') {
        return false;
    }
    // FNV-1a sur la ligne SANS le '\n' — doit correspondre au decodage (lines()).
    let line = format!("{}|{}", kind, value);
    let mut h = 0x811C_9DC5u32;
    for &b in line.as_bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); }
    let mut data = line.into_bytes();
    data.push(b'\n');
    data.extend_from_slice(format!("{:08x}\n", h).as_bytes());
    let ok = std::fs::write(last_target_path(), data).is_ok();
    if ok {
        push_recent_target(kind, value);
    }
    ok
}

fn recent_targets_path() -> &'static str {
    if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/recent_targets.txt"
    } else {
        "recent_targets.txt"
    }
}

pub fn push_recent_target(kind: &str, value: &str) {
    if kind.is_empty() || value.is_empty() { return; }
    let entry = format!("{}|{}", kind, value);
    let mut items: Vec<String> = std::fs::read_to_string(recent_targets_path())
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && l != &entry)
        .take(4)
        .collect();
    items.insert(0, entry);
    let _ = std::fs::write(recent_targets_path(), items.join("\n"));
}

pub fn load_recent_targets() -> Vec<(String, String)> {
    std::fs::read_to_string(recent_targets_path())
        .unwrap_or_default()
        .lines()
        .take(5)
        .filter_map(|l| {
            let (k, v) = l.split_once('|')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

pub fn recent_targets_json() -> String {
    let items: Vec<String> = load_recent_targets()
        .into_iter()
        .map(|(k, v)| format!("{{\"kind\":\"{}\",\"value\":\"{}\"}}", k.replace('"', "'"), v.replace('"', "'")))
        .collect();
    format!("[{}]", items.join(","))
}

pub fn load_last_target() -> Option<(String, String)> {
    let data = std::fs::read(last_target_path()).ok()?;
    let text = String::from_utf8(data).ok()?;
    let mut lines = text.lines();
    let line = lines.next()?;
    let expected = lines.next()?;
    let mut h = 0x811C_9DC5u32;
    for &b in line.as_bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); }
    if format!("{:08x}", h) != expected { return None; }
    let (kind, value) = line.split_once('|')?;
    Some((kind.to_string(), value.to_string()))
}

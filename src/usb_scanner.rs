//! Moteur de règles locales autonomes & catalogue USB statique (0 alloc en rendu)
use std::fs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsbEntryKind {
    WadGame,
    AndroidApk,
    AudioMedia,
    SubtitleSrt,
}

#[derive(Clone, Copy)]
pub struct UsbCatalogEntry {
    pub kind: UsbEntryKind,
    pub path_buf: [u8; 128],
    pub path_len: usize,
    pub label_buf: [u8; 40],
    pub label_len: usize,
}

impl UsbCatalogEntry {
    pub const fn empty() -> Self {
        Self {
            kind: UsbEntryKind::WadGame,
            path_buf: [0; 128],
            path_len: 0,
            label_buf: [0; 40],
            label_len: 0,
        }
    }
}

pub struct SalonAutomationState {
    pub night_dim_enabled: bool,
    pub night_start_hour: u8,
    pub night_end_hour: u8,
    pub screen_off_audio_mode: bool,
    pub night_dim_factor: f32, // 1.0 = jour, 0.58 = nuit reposante
}

impl Default for SalonAutomationState {
    fn default() -> Self {
        Self {
            night_dim_enabled: true,
            night_start_hour: 22,
            night_end_hour: 7,
            screen_off_audio_mode: false,
            night_dim_factor: 1.0,
        }
    }
}

impl SalonAutomationState {
    /// Met à jour l'atténuation circadienne selon l'heure locale (Québec UTC-5 / UTC-4)
    pub fn evaluate_circadian(&mut self, local_hour: u8) {
        if self.screen_off_audio_mode {
            self.night_dim_factor = 0.02;
            return;
        }
        if !self.night_dim_enabled {
            self.night_dim_factor = 1.0;
            return;
        }
        let is_night = if self.night_start_hour > self.night_end_hour {
            local_hour >= self.night_start_hour || local_hour < self.night_end_hour
        } else {
            local_hour >= self.night_start_hour && local_hour < self.night_end_hour
        };
        self.night_dim_factor = if is_night { 0.62 } else { 1.0 };
    }
}

/// Parcours sans allocation des points de montage USB et dossiers locaux
pub fn scan_media_storage(entries: &mut [UsbCatalogEntry]) -> usize {
    let mut count = 0;
    let scan_dirs = [
        "/mnt/media_rw",
        "/sdcard/Android/data/org.gaiatv.gaia/files/wads",
        crate::paths::ANDROID_WADS_DIR,
    ];

    for dir in scan_dirs {
        let Ok(read_dir) = fs::read_dir(dir) else { continue };
        for entry in read_dir.flatten() {
            if count >= entries.len() {
                return count;
            }
            let path = entry.path();
            let Some(ext) = path.extension().and_then(|s| s.to_str()) else { continue };
            let kind = if ext.eq_ignore_ascii_case("wad") {
                UsbEntryKind::WadGame
            } else if ext.eq_ignore_ascii_case("apk") {
                UsbEntryKind::AndroidApk
            } else if ext.eq_ignore_ascii_case("flac") || ext.eq_ignore_ascii_case("mp3") {
                UsbEntryKind::AudioMedia
            } else if ext.eq_ignore_ascii_case("srt") {
                UsbEntryKind::SubtitleSrt
            } else {
                continue;
            };

            let path_str = path.to_string_lossy();
            let name_str = path.file_name().unwrap_or_default().to_string_lossy();
            if !is_safe_usb_filename(&name_str) {
                continue;
            }

            let mut ent = UsbCatalogEntry::empty();
            ent.kind = kind;

            let p_bytes = path_str.as_bytes();
            let p_len = p_bytes.len().min(128);
            ent.path_buf[..p_len].copy_from_slice(&p_bytes[..p_len]);
            ent.path_len = p_len;

            let n_bytes = name_str.as_bytes();
            let n_len = n_bytes.len().min(40);
            ent.label_buf[..n_len].copy_from_slice(&n_bytes[..n_len]);
            ent.label_len = n_len;

            entries[count] = ent;
            count += 1;
        }
    }
    count
}

/// Vérifie qu'un nom de fichier USB passe le résolveur anti-traversal commun (Lot 13.9).
pub fn is_safe_usb_filename(name: &str) -> bool {
    gaia_retro::save_states::resolve_safe_child_path(std::path::Path::new("."), name).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_scanner_rejects_traversal_filenames() {
        assert!(!is_safe_usb_filename("../DOOM.WAD"));
        assert!(!is_safe_usb_filename("dir/DOOM.WAD"));
        assert!(!is_safe_usb_filename("dir\\DOOM.WAD"));
        assert!(is_safe_usb_filename("DOOM.WAD"));
    }
}

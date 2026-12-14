//! GAIA-TV OS — Explorateur USB & Stockage Local Natif (0 allocation dans le rendu)
//! Parcourt /mnt/media_rw, /storage et /sdcard/Android/data/org.gaiatv.gaia/files

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileActionKind {
    Directory,
    DoomWad,
    AudioMedia,
    AndroidApk,
    ImageWallpaper,
    Other,
}

#[derive(Clone, Debug)]
pub struct BrowserEntry {
    pub name: String,
    pub path: PathBuf,
    pub kind: FileActionKind,
}

pub struct UsbFileBrowser {
    pub open: bool,
    pub current_dir: PathBuf,
    pub entries: Vec<BrowserEntry>,
    pub selected: usize,
}

impl Default for UsbFileBrowser {
    fn default() -> Self {
        Self {
            open: false,
            current_dir: PathBuf::from("/storage"),
            entries: Vec::with_capacity(64),
            selected: 0,
        }
    }
}

impl UsbFileBrowser {
    pub fn classify(path: &Path) -> FileActionKind {
        if path.is_dir() {
            return FileActionKind::Directory;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "wad" => FileActionKind::DoomWad,
            "mp3" | "flac" | "ogg" | "wav" => FileActionKind::AudioMedia,
            "apk" => FileActionKind::AndroidApk,
            "jpg" | "jpeg" | "png" => FileActionKind::ImageWallpaper,
            _ => FileActionKind::Other,
        }
    }

    pub fn open_root(&mut self) {
        self.open = true;
        self.entries.clear();
        self.selected = 0;

        // Détecte automatiquement les clés USB (/mnt/media_rw/* et /storage/*) + dossier privé
        for root in ["/mnt/media_rw", "/storage"] {
            if let Ok(rd) = fs::read_dir(root) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n != "self" && e.path().is_dir() {
                        self.entries.push(BrowserEntry {
                            name: format!("[USB/VOL] {}", n),
                            path: e.path(),
                            kind: FileActionKind::Directory,
                        });
                    }
                }
            }
        }
        let wads = PathBuf::from("/sdcard/Android/data/org.gaiatv.gaia/files/wads");
        if wads.is_dir() {
            self.entries.push(BrowserEntry {
                name: "[GAIA] Dossier WADs".to_string(),
                path: wads,
                kind: FileActionKind::Directory,
            });
        }
    }

    pub fn scan_dir(&mut self, dir: PathBuf) {
        self.current_dir = dir.clone();
        self.entries.clear();
        self.selected = 0;

        if let Some(parent) = dir.parent() {
            self.entries.push(BrowserEntry {
                name: ".. (Retour)".to_string(),
                path: parent.to_path_buf(),
                kind: FileActionKind::Directory,
            });
        }

        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten().take(96) {
                let p = e.path();
                let kind = Self::classify(&p);
                let name = e.file_name().to_string_lossy().to_string();
                self.entries.push(BrowserEntry { name, path: p, kind });
            }
        }
    }

    pub fn move_sel(&mut self, delta: isize) {
        if self.entries.is_empty() { return; }
        let n = self.entries.len() as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(n) as usize;
    }

    /// Valide l'entrée active : ouvre un dossier ou retourne (FileActionKind, chemin) à exécuter
    pub fn confirm(&mut self) -> Option<(FileActionKind, String)> {
        let entry = self.entries.get(self.selected)?.clone();
        if entry.kind == FileActionKind::Directory {
            self.scan_dir(entry.path);
            None
        } else {
            Some((entry.kind, entry.path.to_string_lossy().to_string()))
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Résout un enfant sûr sous `self.current_dir` via le résolveur anti-traversal commun (Lot 13.9).
    pub fn resolve_safe_entry(
        &self,
        child_name: &str,
    ) -> Result<PathBuf, gaia_retro::save_states::SaveStateError> {
        gaia_retro::save_states::resolve_safe_child_path(&self.current_dir, child_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_browser_rejects_path_traversal_entries() {
        let browser = UsbFileBrowser {
            current_dir: std::env::temp_dir(),
            ..Default::default()
        };
        assert!(browser.resolve_safe_entry("../shadow").is_err());
        assert!(browser.resolve_safe_entry("a/b.wad").is_err());
        assert!(browser.resolve_safe_entry("a\\b.wad").is_err());
        assert!(browser.resolve_safe_entry("movie.mp4").is_ok());
    }
}

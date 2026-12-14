//! GAIA-TV OS — Sauvegarde & Restauration Portable (Clé USB ou stockage interne)
//! Copie config.gaia, gaia_phases.cfg, gaia_favorites.txt, calendar_ics_url.txt et doom_saves/*.dsg

use std::fs;
use std::path::{Path, PathBuf};

const APP_FILES: &str = crate::paths::ANDROID_FILES_DIR;
const CONFIG_FILES: [&str; 4] = [
    "config.gaia",
    "gaia_phases.cfg",
    "gaia_favorites.txt",
    "calendar_ics_url.txt",
];

/// Détecte la première clé USB montée (/mnt/media_rw/* ou /storage/*), sinon repli interne
pub fn detect_backup_root() -> PathBuf {
    for base in ["/mnt/media_rw", "/storage"] {
        if let Ok(entries) = fs::read_dir(base) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name != "emulated" && name != "self" && e.path().is_dir() {
                    let candidate = e.path().join("gaia_tv_backup");
                    if fs::create_dir_all(&candidate).is_ok() {
                        return candidate;
                    }
                }
            }
        }
    }
    let fallback = PathBuf::from("/sdcard/Android/data/org.gaiatv.gaia/files/backup");
    let _ = fs::create_dir_all(&fallback);
    fallback
}

/// Exporte la configuration et les sauvegardes DOOM vers USB/backup. Retourne le nombre de fichiers copiés.
pub fn export_backup() -> usize {
    let dst = detect_backup_root();
    let mut copied = 0usize;

    for fname in CONFIG_FILES {
        let src = Path::new(APP_FILES).join(fname);
        if src.exists() && fs::copy(&src, dst.join(fname)).is_ok() {
            copied += 1;
        }
    }

    let saves_src = Path::new(APP_FILES).join("doom_saves");
    let saves_dst = dst.join("doom_saves");
    if saves_src.is_dir() && fs::create_dir_all(&saves_dst).is_ok() {
        if let Ok(entries) = fs::read_dir(saves_src) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("dsg")).unwrap_or(false) {
                    if let Some(name) = p.file_name() {
                        if fs::copy(&p, saves_dst.join(name)).is_ok() {
                            copied += 1;
                        }
                    }
                }
            }
        }
    }

    log::info!("GAIA-BACKUP : {} fichiers sauvegardés vers {:?}", copied, dst);
    copied
}

/// Résout un fichier de sauvegarde sous `root` via le résolveur anti-traversal commun (Lot 13.9).
pub fn resolve_backup_child(root: &Path, filename: &str) -> Result<PathBuf, gaia_retro::save_states::SaveStateError> {
    gaia_retro::save_states::resolve_safe_child_path(root, filename)
}

/// Restaure la configuration et les sauvegardes DOOM depuis USB/backup.
pub fn restore_backup() -> usize {
    let src_root = detect_backup_root();
    let mut restored = 0usize;

    for fname in CONFIG_FILES {
        let Ok(src) = resolve_backup_child(&src_root, fname) else {
            continue;
        };
        if src.exists() && fs::copy(&src, Path::new(APP_FILES).join(fname)).is_ok() {
            restored += 1;
        }
    }

    let saves_src = src_root.join("doom_saves");
    let saves_dst = Path::new(APP_FILES).join("doom_saves");
    if saves_src.is_dir() && fs::create_dir_all(&saves_dst).is_ok() {
        if let Ok(entries) = fs::read_dir(&saves_src) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_file() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if let Ok(dst_file) = resolve_backup_child(&saves_dst, name) {
                            if fs::copy(&p, dst_file).is_ok() {
                                restored += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    log::info!("GAIA-BACKUP : {} fichiers restaurés depuis {:?}", restored, src_root);
    restored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_resolver_rejects_traversal_paths() {
        let root = std::env::temp_dir();
        assert!(resolve_backup_child(&root, "../etc/passwd").is_err());
        assert!(resolve_backup_child(&root, "sub/config.gaia").is_err());
        assert!(resolve_backup_child(&root, "sub\\config.gaia").is_err());
        assert!(resolve_backup_child(&root, "config.gaia").is_ok());
    }
}

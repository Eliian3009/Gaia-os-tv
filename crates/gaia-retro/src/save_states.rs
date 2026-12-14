//! GAIA-TV OS — S3.3 Save State Visualizer RetroArch
//! Scanne les paires `.state` + `.state.png` (max 6 entrées) pour reprise rapide.


use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveStateError {
    InvalidFilename,
    NotFound,
    Io(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveStateEntry {
    pub title: String,
    pub state_path: String,
    pub thumb_path: Option<String>,
}

/// Résolveur anti-traversal réutilisable (Lot 13.9 / 13.20) : interdit `..`, `/`, `\`, `\0`
/// et vérifie que le chemin canonique reste strictement sous `base_dir` si la cible existe.
pub fn resolve_safe_child_path(base_dir: &Path, filename: &str) -> Result<PathBuf, SaveStateError> {
    if filename.is_empty()
        || filename.contains("..")
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains('\0')
    {
        return Err(SaveStateError::InvalidFilename);
    }
    let cand = base_dir.join(filename);
    if cand.exists() {
        if let (Ok(canon_base), Ok(canon_cand)) = (base_dir.canonicalize(), cand.canonicalize()) {
            if !canon_cand.starts_with(&canon_base) {
                return Err(SaveStateError::InvalidFilename);
            }
        }
    }
    Ok(cand)
}

pub fn scan_save_states_checked(dir: &Path) -> Result<Vec<SaveStateEntry>, SaveStateError> {
    let rd = std::fs::read_dir(dir).map_err(|e| SaveStateError::Io(e.to_string()))?;
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_file() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().to_string();
        if name.ends_with(".png") {
            continue;
        }
        let is_state = name.ends_with(".state")
            || (name.contains(".state") && !name.ends_with(".bak"));
        if !is_state {
            continue;
        }
        let png_candidate = format!("{}.png", p.to_string_lossy());
        let thumb_path = if Path::new(&png_candidate).is_file() {
            Some(png_candidate)
        } else {
            None
        };
        let title = name
            .split(".state")
            .next()
            .unwrap_or(&name)
            .replace('_', " ");
        out.push(SaveStateEntry {
            title,
            state_path: p.to_string_lossy().to_string(),
            thumb_path,
        });
        if out.len() >= 6 {
            break;
        }
    }
    Ok(out)
}

pub fn scan_save_states_in_dir(dir: &Path) -> Vec<SaveStateEntry> {
    scan_save_states_checked(dir).unwrap_or_default()
}

pub fn scan_default_retroarch_saves() -> Vec<SaveStateEntry> {
    const DIRS: [&str; 3] = [
        "/sdcard/RetroArch/states",
        "/storage/emulated/0/RetroArch/states",
        gaia_core::paths::ANDROID_STATES_DIR,
    ];
    let mut all = Vec::new();
    for d in DIRS {
        for item in scan_save_states_in_dir(Path::new(d)) {
            if all.len() < 6 {
                all.push(item);
            }
        }
    }
    all
}

pub fn resolve_save_thumbnail_checked(dir: &Path, filename: &str) -> Result<PathBuf, SaveStateError> {
    if !filename.to_ascii_lowercase().ends_with(".png") {
        return Err(SaveStateError::InvalidFilename);
    }
    let cand = resolve_safe_child_path(dir, filename)?;
    if cand.is_file() {
        Ok(cand)
    } else {
        Err(SaveStateError::NotFound)
    }
}

pub fn resolve_save_thumbnail_in_dir(dir: &Path, filename: &str) -> Option<PathBuf> {
    resolve_save_thumbnail_checked(dir, filename).ok()
}

pub fn resolve_default_save_thumbnail(filename: &str) -> Option<PathBuf> {
    const DIRS: [&str; 3] = [
        "/sdcard/RetroArch/states",
        "/storage/emulated/0/RetroArch/states",
        gaia_core::paths::ANDROID_STATES_DIR,
    ];
    for d in DIRS {
        if let Some(p) = resolve_save_thumbnail_in_dir(Path::new(d), filename) {
            return Some(p);
        }
    }
    None
}

pub fn save_states_json(entries: &[SaveStateEntry]) -> String {
    let mut out = String::from("[");
    for (i, e) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let tp = e.thumb_path.as_deref().unwrap_or("");
        out.push_str(&format!(
            "{{\"title\":\"{}\",\"state_path\":\"{}\",\"thumb_path\":\"{}\"}}",
            e.title.replace('"', ""),
            e.state_path.replace('\\', "/").replace('"', ""),
            tp.replace('\\', "/").replace('"', "")
        ));
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_state_and_png_thumbnail() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join("gaia_s3_3_states_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("Super_Mario_World.state"), b"STATE")?;
        std::fs::write(dir.join("Super_Mario_World.state.png"), b"PNG")?;
        std::fs::write(dir.join("Doom_64.state1"), b"STATE1")?;

        let res = scan_save_states_checked(&dir).map_err(|e| format!("{e:?}"))?;
        assert_eq!(res.len(), 2);
        let smw = res
            .iter()
            .find(|x| x.title == "Super Mario World")
            .ok_or("Super Mario World missing")?;
        assert!(smw.thumb_path.is_some());
        let json = save_states_json(&res);
        assert!(json.contains("Super Mario World"));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn thumbnail_resolver_blocks_traversal_and_reads_png() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join("gaia_s3_3_thumb_resolver_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("Super_Mario_World.state"), b"STATE")?;
        std::fs::write(dir.join("Super_Mario_World.state.png"), b"PNG")?;

        assert_eq!(
            resolve_save_thumbnail_checked(&dir, "../secret.png"),
            Err(SaveStateError::InvalidFilename)
        );
        assert_eq!(
            resolve_save_thumbnail_checked(&dir, "a/b.png"),
            Err(SaveStateError::InvalidFilename)
        );
        assert_eq!(
            resolve_save_thumbnail_checked(&dir, "a\\b.png"),
            Err(SaveStateError::InvalidFilename)
        );
        assert_eq!(
            resolve_save_thumbnail_checked(&dir, "Super_Mario_World.state"),
            Err(SaveStateError::InvalidFilename)
        );
        assert_eq!(
            resolve_save_thumbnail_checked(&dir, "missing.png"),
            Err(SaveStateError::NotFound)
        );

        let ok = resolve_save_thumbnail_checked(&dir, "Super_Mario_World.state.png")
            .map_err(|e| format!("{e:?}"))?;
        assert_eq!(ok, dir.join("Super_Mario_World.state.png"));

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}

//! GAIA-TV OS — S3.3 Save State Visualizer RetroArch
//! Scanne les paires `.state` + `.state.png` (max 6 entrées) pour reprise rapide.

#![allow(dead_code)]

use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveStateEntry {
    pub title: String,
    pub state_path: String,
    pub thumb_path: Option<String>,
}

pub fn scan_save_states_in_dir(dir: &Path) -> Vec<SaveStateEntry> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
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
            || name.contains(".state") && !name.ends_with(".bak");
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
    out
}

pub fn scan_default_retroarch_saves() -> Vec<SaveStateEntry> {
    const DIRS: [&str; 3] = [
        "/sdcard/RetroArch/states",
        "/storage/emulated/0/RetroArch/states",
        "/data/data/org.gaiatv.gaia/files/states",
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

pub fn resolve_save_thumbnail_in_dir(dir: &Path, filename: &str) -> Option<std::path::PathBuf> {
    if filename.is_empty()
        || filename.contains("..")
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains('\0')
        || !filename.to_ascii_lowercase().ends_with(".png")
    {
        return None;
    }
    let cand = dir.join(filename);
    if cand.is_file() {
        Some(cand)
    } else {
        None
    }
}

pub fn resolve_default_save_thumbnail(filename: &str) -> Option<std::path::PathBuf> {
    const DIRS: [&str; 3] = [
        "/sdcard/RetroArch/states",
        "/storage/emulated/0/RetroArch/states",
        "/data/data/org.gaiatv.gaia/files/states",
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
    fn pairs_state_and_png_thumbnail() {
        let dir = std::env::temp_dir().join("gaia_s3_3_states_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Super_Mario_World.state"), b"STATE").unwrap();
        std::fs::write(dir.join("Super_Mario_World.state.png"), b"PNG").unwrap();
        std::fs::write(dir.join("Doom_64.state1"), b"STATE1").unwrap();

        let res = scan_save_states_in_dir(&dir);
        assert_eq!(res.len(), 2);
        let smw = res.iter().find(|x| x.title == "Super Mario World").unwrap();
        assert!(smw.thumb_path.is_some());
        let json = save_states_json(&res);
        assert!(json.contains("Super Mario World"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn thumbnail_resolver_blocks_traversal_and_reads_png() {
        let dir = std::env::temp_dir().join("gaia_s3_3_thumb_resolver_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Super_Mario_World.state"), b"STATE").unwrap();
        std::fs::write(dir.join("Super_Mario_World.state.png"), b"PNG").unwrap();

        assert!(resolve_save_thumbnail_in_dir(&dir, "../secret.png").is_none());
        assert!(resolve_save_thumbnail_in_dir(&dir, "a/b.png").is_none());
        assert!(resolve_save_thumbnail_in_dir(&dir, "a\\b.png").is_none());
        assert!(resolve_save_thumbnail_in_dir(&dir, "Super_Mario_World.state").is_none());
        assert!(resolve_save_thumbnail_in_dir(&dir, "").is_none());

        let ok = resolve_save_thumbnail_in_dir(&dir, "Super_Mario_World.state.png");
        assert_eq!(ok, Some(dir.join("Super_Mario_World.state.png")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

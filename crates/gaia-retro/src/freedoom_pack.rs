//! GAIA-TV OS — S7.3 Pack Freedoom Phase 1 & 2 (licence BSD libre)
//! Fournit des WADs jouables immédiatement sans embarquer de données propriétaires dans Git.

#![allow(dead_code)]

use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct FreedoomAsset {
    pub id: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
    pub approx_mb: u16,
}

pub const FREEDOOM_ASSETS: [FreedoomAsset; 2] = [
    FreedoomAsset {
        id: "freedoom1",
        filename: "freedoom1.wad",
        url: "https://github.com/freedoom/freedoom/releases/latest/download/freedoom1.wad",
        approx_mb: 28,
    },
    FreedoomAsset {
        id: "freedoom2",
        filename: "freedoom2.wad",
        url: "https://github.com/freedoom/freedoom/releases/latest/download/freedoom2.wad",
        approx_mb: 32,
    },
];

pub fn manifest_json_with_dir(wad_dir: &Path) -> String {
    let mut out = String::from("[");
    for (i, a) in FREEDOOM_ASSETS.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let installed = wad_dir.join(a.filename).is_file()
            || wad_dir.join(a.filename.to_ascii_uppercase()).is_file();
        out.push_str(&format!(
            "{{\"id\":\"{}\",\"filename\":\"{}\",\"url\":\"{}\",\"approx_mb\":{},\"installed\":{}}}",
            a.id, a.filename, a.url, a.approx_mb, installed
        ));
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freedoom_manifest_reports_installed_status() {
        let dir = std::env::temp_dir().join("gaia_freedoom_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("freedoom1.wad"), b"IWAD").unwrap();
        let json = manifest_json_with_dir(&dir);
        assert!(json.contains("\"id\":\"freedoom1\"") && json.contains("\"installed\":true"));
        assert!(json.contains("\"id\":\"freedoom2\"") && json.contains("\"installed\":false"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

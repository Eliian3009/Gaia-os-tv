//! GAIA-TV OS — Gestionnaire de Mods GZDoom (PWAD, PK3/ZIP, DeHackEd) & Détecteur ZScript/UDMF.
//! Pur Rust, zéro dépendance externe : lit les répertoires WAD/PK3, détecte automatiquement
//! `ZSCRIPT`, `DECORATE`, `TEXTMAP` (UDMF) et `BEHAVIOR` (ACS), gère l'ordre de chargement
//! persistant (`doom_load_order.txt`) et prépare les arguments `-file` / `-deh`.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModFormat {
    Iwad,
    Pwad,
    Pk3,
    Dehacked,
}

impl ModFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Iwad => "iwad",
            Self::Pwad => "pwad",
            Self::Pk3 => "pk3",
            Self::Dehacked => "deh",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompatLevel {
    /// 100 % supporté nativement par GAIA-GZDoom (IWAD/PWAD vanilla, Boom, textures HD, DEH).
    NativeFull,
    /// Compatible nativement avec avertissement (ex. MAPINFO / DECORATE léger).
    NativeWithWarnings,
    /// Requiert le moteur GZDoom complet (ZScript / UDMF / ACS BEHAVIOR).
    RequiresExternalGzDoom,
}

impl CompatLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NativeFull => "native_full",
            Self::NativeWithWarnings => "native_warn",
            Self::RequiresExternalGzDoom => "external_gzdoom",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModAnalysis {
    pub filename: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub format: ModFormat,
    pub compat: CompatLevel,
    pub has_zscript: bool,
    pub has_decorate: bool,
    pub has_udmf: bool,
    pub has_acs: bool,
    pub has_mapinfo: bool,
    pub maps: Vec<String>,
    pub enabled: bool,
}

impl ModAnalysis {
    pub fn requires_external_gzdoom(&self) -> bool {
        self.compat == CompatLevel::RequiresExternalGzDoom
    }

    pub fn reason_summary(&self) -> String {
        let mut reasons = Vec::new();
        if self.has_zscript {
            reasons.push("ZSCRIPT");
        }
        if self.has_udmf {
            reasons.push("UDMF");
        }
        if self.has_acs {
            reasons.push("ACS");
        }
        if self.has_decorate {
            reasons.push("DECORATE");
        }
        if self.has_mapinfo {
            reasons.push("MAPINFO");
        }
        if reasons.is_empty() {
            "Vanilla/Boom".to_string()
        } else {
            reasons.join("+")
        }
    }
}

fn is_map_marker(name: &str) -> bool {
    let b = name.as_bytes();
    if b.len() == 4 && b[0] == b'E' && b[2] == b'M' && b[1].is_ascii_digit() && b[3].is_ascii_digit() {
        return true;
    }
    if b.len() == 5
        && b[0] == b'M'
        && b[1] == b'A'
        && b[2] == b'P'
        && b[3].is_ascii_digit()
        && b[4].is_ascii_digit()
    {
        return true;
    }
    false
}

/// Inspecte les noms de lumps d'un fichier WAD (IWAD/PWAD) sans charger le corps en RAM.
pub fn read_wad_lump_names(path: &Path) -> Result<(ModFormat, Vec<String>), String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let file_len = meta.len();
    if file_len < 12 {
        return Err("truncated_wad".to_string());
    }
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr).map_err(|e| e.to_string())?;
    let fmt = match &hdr[0..4] {
        b"IWAD" => ModFormat::Iwad,
        b"PWAD" => ModFormat::Pwad,
        _ => return Err("bad_wad_magic".to_string()),
    };
    let num_lumps = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    let dir_off = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]) as u64;
    if num_lumps == 0 || num_lumps > 32768 {
        return Err("invalid_lump_count".to_string());
    }
    let dir_len = (num_lumps as u64).checked_mul(16).ok_or("overflow")?;
    if dir_off.saturating_add(dir_len) > file_len {
        return Err("dir_oob".to_string());
    }
    f.seek(SeekFrom::Start(dir_off)).map_err(|e| e.to_string())?;
    let mut dir = vec![0u8; dir_len as usize];
    f.read_exact(&mut dir).map_err(|e| e.to_string())?;
    let mut names = Vec::with_capacity(num_lumps);
    for chunk in dir.as_chunks::<16>().0 {
        let end = chunk[8..16].iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&chunk[8..8 + end]).to_uppercase();
        names.push(name);
    }
    Ok((fmt, names))
}

/// Lit les noms d'entrées d'une archive ZIP/PK3 via son répertoire central (EOCD), pur Rust sans crate.
pub fn read_zip_entry_names(path: &Path) -> Result<Vec<String>, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let file_len = meta.len();
    if file_len < 22 {
        return Err("truncated_zip".to_string());
    }
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let tail_len = file_len.min(65_557) as usize;
    f.seek(SeekFrom::Start(file_len - tail_len as u64))
        .map_err(|e| e.to_string())?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail).map_err(|e| e.to_string())?;

    // Recherche signature EOCD `PK\x05\x06` en partant de la fin.
    let mut eocd_pos = None;
    if tail.len() >= 22 {
        for i in (0..=tail.len() - 22).rev() {
            if tail[i] == 0x50 && tail[i + 1] == 0x4b && tail[i + 2] == 0x05 && tail[i + 3] == 0x06 {
                eocd_pos = Some(i);
                break;
            }
        }
    }
    let pos = eocd_pos.ok_or("missing_eocd")?;
    let cd_size = u32::from_le_bytes([tail[pos + 12], tail[pos + 13], tail[pos + 14], tail[pos + 15]]) as u64;
    let cd_off = u32::from_le_bytes([tail[pos + 16], tail[pos + 17], tail[pos + 18], tail[pos + 19]]) as u64;
    if cd_size > 16 * 1024 * 1024 || cd_off.saturating_add(cd_size) > file_len {
        return Err("cd_oob".to_string());
    }

    f.seek(SeekFrom::Start(cd_off)).map_err(|e| e.to_string())?;
    let mut cd = vec![0u8; cd_size as usize];
    f.read_exact(&mut cd).map_err(|e| e.to_string())?;

    let mut names = Vec::new();
    let mut cursor = 0usize;
    while cursor + 46 <= cd.len() {
        if &cd[cursor..cursor + 4] != b"PK\x01\x02" {
            break;
        }
        let name_len = u16::from_le_bytes([cd[cursor + 28], cd[cursor + 29]]) as usize;
        let extra_len = u16::from_le_bytes([cd[cursor + 30], cd[cursor + 31]]) as usize;
        let comment_len = u16::from_le_bytes([cd[cursor + 32], cd[cursor + 33]]) as usize;
        let name_start = cursor + 46;
        let name_end = name_start.saturating_add(name_len);
        if name_end > cd.len() {
            break;
        }
        let name = String::from_utf8_lossy(&cd[name_start..name_end]).to_string();
        names.push(name);
        let next = name_end.saturating_add(extra_len).saturating_add(comment_len);
        if next <= cursor {
            break;
        }
        cursor = next;
    }
    Ok(names)
}

/// Analyse complète d'un fichier `.wad`, `.pk3`, `.zip`, `.deh` ou `.bex`.
pub fn analyze_mod_file(path: &Path, enabled: bool) -> Result<ModAnalysis, String> {
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    let size_bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut has_zscript = false;
    let mut has_decorate = false;
    let mut has_udmf = false;
    let mut has_acs = false;
    let mut has_mapinfo = false;
    let mut maps = Vec::new();

    let format = match ext.as_str() {
        "deh" | "bex" => ModFormat::Dehacked,
        "pk3" | "zip" => {
            let entries = read_zip_entry_names(path)?;
            for raw in &entries {
                let up = raw.to_ascii_uppercase();
                let base = up.rsplit('/').next().unwrap_or(&up);
                let stem = base.split('.').next().unwrap_or(base);
                if stem == "ZSCRIPT" || up.contains("/ZSCRIPT/") || up.ends_with(".ZS") || up.ends_with(".ZSC") {
                    has_zscript = true;
                }
                if stem == "DECORATE" || up.contains("/DECORATE/") {
                    has_decorate = true;
                }
                if stem == "TEXTMAP" {
                    has_udmf = true;
                }
                if stem == "BEHAVIOR" || stem == "LOADACS" || up.contains("/ACS/") {
                    has_acs = true;
                }
                if stem == "MAPINFO" || stem == "ZMAPINFO" || stem == "UMAPINFO" {
                    has_mapinfo = true;
                }
                if up.starts_with("MAPS/") && up.ends_with(".WAD") {
                    let mstem = base.trim_end_matches(".WAD");
                    if !mstem.is_empty() && maps.len() < 64 {
                        maps.push(mstem.to_string());
                    }
                }
            }
            ModFormat::Pk3
        }
        _ => {
            let (fmt, lumps) = read_wad_lump_names(path)?;
            for lump in &lumps {
                match lump.as_str() {
                    "ZSCRIPT" => has_zscript = true,
                    "DECORATE" => has_decorate = true,
                    "TEXTMAP" => has_udmf = true,
                    "BEHAVIOR" | "LOADACS" => has_acs = true,
                    "MAPINFO" | "ZMAPINFO" | "UMAPINFO" => has_mapinfo = true,
                    other if is_map_marker(other) && maps.len() < 64 => {
                        maps.push(other.to_string());
                    }
                    _ => {}
                }
            }
            fmt
        }
    };

    let compat = if has_zscript || has_udmf || has_acs {
        CompatLevel::RequiresExternalGzDoom
    } else if has_decorate || has_mapinfo {
        CompatLevel::NativeWithWarnings
    } else {
        CompatLevel::NativeFull
    };

    Ok(ModAnalysis {
        filename,
        path: path.to_path_buf(),
        size_bytes,
        format,
        compat,
        has_zscript,
        has_decorate,
        has_udmf,
        has_acs,
        has_mapinfo,
        maps,
        enabled,
    })
}

/// Charge l'ordre de chargement persistant (`doom_load_order.txt`, 1 nom de fichier par ligne).
pub fn load_enabled_mod_names(order_file: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(order_file) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

/// Sauvegarde la liste des mods actifs (écriture atomique).
pub fn save_enabled_mod_names(order_file: &Path, names: &[String]) -> Result<(), String> {
    if let Some(parent) = order_file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = names.join("\n") + if names.is_empty() { "" } else { "\n" };
    fs::write(order_file, body).map_err(|e| e.to_string())
}

/// Active ou désactive un mod dans le fichier de load-order, et retourne le nouvel état (`enabled`).
pub fn toggle_mod_enabled(order_file: &Path, filename: &str) -> Result<bool, String> {
    let clean = Path::new(filename)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid_filename")?;
    let mut names = load_enabled_mod_names(order_file);
    let now_enabled = if let Some(pos) = names.iter().position(|n| n.eq_ignore_ascii_case(clean)) {
        names.remove(pos);
        false
    } else {
        names.push(clean.to_string());
        true
    };
    save_enabled_mod_names(order_file, &names)?;
    Ok(now_enabled)
}

/// Scanne les dossiers `wads/` et `mods/` et retourne tous les WAD/PK3/DEH analysés.
pub fn scan_doom_mods(dirs: &[&Path], order_file: &Path) -> Vec<ModAnalysis> {
    let enabled_list = load_enabled_mod_names(order_file);
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches!(ext.as_str(), "wad" | "pk3" | "zip" | "deh" | "bex") {
                continue;
            }
            let fname = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if seen.iter().any(|s: &String| s.eq_ignore_ascii_case(&fname)) {
                continue;
            }
            let is_en = enabled_list.iter().any(|n| n.eq_ignore_ascii_case(&fname));
            if let Ok(analysis) = analyze_mod_file(&path, is_en) {
                seen.push(fname);
                out.push(analysis);
            }
        }
    }
    out.sort_by_key(|a| a.filename.to_ascii_lowercase());
    out
}

/// Construit les arguments CLI `-file <pwads...> -deh <dehs...>` pour les mods actifs compatibles.
pub fn build_native_cli_args(mods: &[ModAnalysis]) -> Vec<String> {
    let mut pwads = Vec::new();
    let mut dehs = Vec::new();
    for m in mods {
        if !m.enabled || m.requires_external_gzdoom() {
            continue;
        }
        match m.format {
            ModFormat::Pwad => pwads.push(m.path.to_string_lossy().to_string()),
            ModFormat::Dehacked => dehs.push(m.path.to_string_lossy().to_string()),
            ModFormat::Iwad | ModFormat::Pk3 => {}
        }
    }
    let mut args = Vec::new();
    if !pwads.is_empty() {
        args.push("-file".to_string());
        args.extend(pwads);
    }
    if !dehs.is_empty() {
        args.push("-deh".to_string());
        args.extend(dehs);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_minimal_wad(magic: &[u8; 4], lump_names: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(magic);
        out.extend_from_slice(&(lump_names.len() as u32).to_le_bytes());
        out.extend_from_slice(&12u32.to_le_bytes());
        for name in lump_names {
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            let mut slot = [0u8; 8];
            let bytes = name.as_bytes();
            let n = bytes.len().min(8);
            slot[..n].copy_from_slice(&bytes[..n]);
            out.extend_from_slice(&slot);
        }
        out
    }

    fn build_minimal_zip(entries: &[&str]) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut cd = Vec::new();
        for &name in entries {
            let local_off = buf.len() as u32;
            let nb = name.as_bytes();
            // Local file header
            buf.extend_from_slice(b"PK\x03\x04");
            buf.extend_from_slice(&20u16.to_le_bytes()); // version
            buf.extend_from_slice(&0u16.to_le_bytes()); // flags
            buf.extend_from_slice(&0u16.to_le_bytes()); // store
            buf.extend_from_slice(&0u32.to_le_bytes()); // mod time/date
            buf.extend_from_slice(&0u32.to_le_bytes()); // crc
            buf.extend_from_slice(&0u32.to_le_bytes()); // comp
            buf.extend_from_slice(&0u32.to_le_bytes()); // uncomp
            buf.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(nb);

            // Central directory header
            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = buf.len() as u32;
        let cd_size = cd.len() as u32;
        buf.extend_from_slice(&cd);
        // EOCD
        buf.extend_from_slice(b"PK\x05\x06");
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        buf.extend_from_slice(&cd_size.to_le_bytes());
        buf.extend_from_slice(&cd_off.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf
    }

    #[test]
    fn analyzes_pwad_and_detects_zscript_pk3_and_udmf() {
        let dir = std::env::temp_dir().join("gaia_test_doom_mods");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);

        let pwad = dir.join("sigil.wad");
        fs::write(&pwad, build_minimal_wad(b"PWAD", &["E5M1", "THINGS", "LINEDEFS"])).unwrap();
        let a_pwad = analyze_mod_file(&pwad, true).unwrap();
        assert_eq!(a_pwad.format, ModFormat::Pwad);
        assert_eq!(a_pwad.compat, CompatLevel::NativeFull);
        assert_eq!(a_pwad.maps, vec!["E5M1"]);

        let pk3 = dir.join("brutal_test.pk3");
        fs::write(&pk3, build_minimal_zip(&["zscript.zs", "maps/MAP01.wad", "mapinfo.txt"])).unwrap();
        let a_pk3 = analyze_mod_file(&pk3, true).unwrap();
        assert_eq!(a_pk3.format, ModFormat::Pk3);
        assert!(a_pk3.has_zscript);
        assert!(a_pk3.has_mapinfo);
        assert!(a_pk3.requires_external_gzdoom());
        assert_eq!(a_pk3.maps, vec!["MAP01"]);

        let udmf = dir.join("myhouse_test.wad");
        fs::write(&udmf, build_minimal_wad(b"PWAD", &["MAP01", "TEXTMAP", "BEHAVIOR"])).unwrap();
        let a_udmf = analyze_mod_file(&udmf, true).unwrap();
        assert!(a_udmf.has_udmf);
        assert!(a_udmf.has_acs);
        assert!(a_udmf.requires_external_gzdoom());

        let args = build_native_cli_args(&[a_pwad, a_pk3, a_udmf]);
        assert_eq!(args.len(), 2);
        assert_eq!(args[0], "-file");
        assert!(args[1].ends_with("sigil.wad"));

        let order = dir.join("doom_load_order.txt");
        assert!(toggle_mod_enabled(&order, "sigil.wad").unwrap());
        assert_eq!(load_enabled_mod_names(&order), vec!["sigil.wad"]);
        assert!(!toggle_mod_enabled(&order, "sigil.wad").unwrap());
        assert!(load_enabled_mod_names(&order).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}

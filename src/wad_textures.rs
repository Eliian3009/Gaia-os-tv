use glow::HasContext;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const TEX_WIDTH: usize = 128;
pub const TEX_HEIGHT: usize = 128;
pub const MAX_TEX_LAYERS: usize = 128;
const WALL_LAYER_START: u8 = 6;
const FLAT_LAYER_START: u8 = 96;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WadError {
    Io(String),
    TruncatedHeader,
    BadMagic,
    InvalidLumpCount(usize),
    DirectoryOutOfBounds,
    LumpOutOfBounds(String),
}

fn read_u32_le(slice: &[u8], offset: usize) -> Option<u32> {
    let b = slice.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Valide intégralement l'en-tête IWAD/PWAD et la table des lumps en mémoire (0 `unwrap`, Lot 13.3).
pub fn validate_wad_bytes(data: &[u8]) -> Result<Vec<LumpEntry>, WadError> {
    if data.len() < 12 {
        return Err(WadError::TruncatedHeader);
    }
    if &data[0..4] != b"IWAD" && &data[0..4] != b"PWAD" {
        return Err(WadError::BadMagic);
    }
    let num_lumps = read_u32_le(data, 4).ok_or(WadError::TruncatedHeader)? as usize;
    let dir_offset = read_u32_le(data, 8).ok_or(WadError::TruncatedHeader)? as usize;
    if num_lumps == 0 || num_lumps > 16384 {
        return Err(WadError::InvalidLumpCount(num_lumps));
    }
    let dir_len = num_lumps.checked_mul(16).ok_or(WadError::DirectoryOutOfBounds)?;
    let dir_end = dir_offset.checked_add(dir_len).ok_or(WadError::DirectoryOutOfBounds)?;
    if dir_end > data.len() {
        return Err(WadError::DirectoryOutOfBounds);
    }
    let mut entries = Vec::with_capacity(num_lumps);
    for i in 0..num_lumps {
        let base = dir_offset + i * 16;
        let offset = read_u32_le(data, base).ok_or(WadError::DirectoryOutOfBounds)? as usize;
        let size = read_u32_le(data, base + 4).ok_or(WadError::DirectoryOutOfBounds)? as usize;
        let name_slice = &data[base + 8..base + 16];
        let end = name_slice.iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&name_slice[..end]).to_uppercase();
        let lump_end = offset.checked_add(size).ok_or_else(|| WadError::LumpOutOfBounds(name.clone()))?;
        if size > 0 && lump_end > data.len() {
            return Err(WadError::LumpOutOfBounds(name));
        }
        entries.push(LumpEntry {
            name,
            offset: offset as u64,
            size,
        });
    }
    Ok(entries)
}

/// Valide un fichier WAD sur disque sans charger tout son contenu en RAM (en-tête + répertoire).
pub fn validate_wad_file(path: &Path) -> Result<usize, WadError> {
    let meta = std::fs::metadata(path).map_err(|e| WadError::Io(e.to_string()))?;
    let file_len = meta.len();
    if file_len < 12 {
        return Err(WadError::TruncatedHeader);
    }
    let mut file = File::open(path).map_err(|e| WadError::Io(e.to_string()))?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header).map_err(|_| WadError::TruncatedHeader)?;
    if &header[0..4] != b"IWAD" && &header[0..4] != b"PWAD" {
        return Err(WadError::BadMagic);
    }
    let num_lumps = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    let dir_offset = u32::from_le_bytes([header[8], header[9], header[10], header[11]]) as u64;
    if num_lumps == 0 || num_lumps > 16384 {
        return Err(WadError::InvalidLumpCount(num_lumps));
    }
    let dir_bytes_len = (num_lumps as u64).checked_mul(16).ok_or(WadError::DirectoryOutOfBounds)?;
    let dir_end = dir_offset.checked_add(dir_bytes_len).ok_or(WadError::DirectoryOutOfBounds)?;
    if dir_end > file_len {
        return Err(WadError::DirectoryOutOfBounds);
    }
    file.seek(SeekFrom::Start(dir_offset)).map_err(|e| WadError::Io(e.to_string()))?;
    let mut dir_buf = vec![0u8; dir_bytes_len as usize];
    file.read_exact(&mut dir_buf).map_err(|_| WadError::DirectoryOutOfBounds)?;
    for chunk in dir_buf.as_chunks::<16>().0 {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
        let sz = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        if sz > 0 && off.saturating_add(sz) > file_len {
            let end = chunk[8..16].iter().position(|&b| b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&chunk[8..8 + end]).to_uppercase();
            return Err(WadError::LumpOutOfBounds(name));
        }
    }
    Ok(num_lumps)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LumpEntry {
    pub name: String,
    pub offset: u64,
    pub size: usize,
}

#[derive(Clone, Debug)]
pub struct PatchReference {
    pub origin_x: i16,
    pub origin_y: i16,
    pub patch_idx: u16,
}

#[derive(Clone, Debug)]
pub struct CompositeTextureDef {
    pub name: String,
    pub width: u16,
    pub height: u16,
    pub patches: Vec<PatchReference>,
}

#[derive(Clone, Debug)]
pub struct DecodedDoomSprite {
    pub width: u16,
    pub height: u16,
    pub left_offset: i16,
    pub top_offset: i16,
    pub rgba: Vec<u8>,
}

pub struct DoomWadTextureManager {
    pub gl_tex_array: glow::Texture,
    pub name_to_layer: HashMap<String, u8>,
    pub palette: [[u8; 3]; 256],
    pub loaded_from_wad: bool,
    pub active_wad_path: Option<String>,
}

impl DoomWadTextureManager {
    pub fn new(gl: &glow::Context) -> Self {
        let mut palette = [[0u8; 3]; 256];
        let mut name_to_layer = HashMap::with_capacity(256);
        let mut loaded_from_wad = false;
        let mut active_wad_path = None;

        let mut all_layers_rgba = vec![0u8; TEX_WIDTH * TEX_HEIGHT * 4 * MAX_TEX_LAYERS];
        Self::generate_fallback_layers(&mut all_layers_rgba);

        let wad_candidates = [
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD",
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM2.WAD",
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD",
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads/TNT.WAD",
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad",
            "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom2.wad",
            crate::paths::WAD_DOOM1,
            crate::paths::WAD_DOOM2,
            crate::paths::WAD_PLUTONIA,
            crate::paths::WAD_TNT,
            "/sdcard/gaia_tv/wads/DOOM.WAD",
            "/sdcard/gaia_tv/wads/DOOM2.WAD",
            "wads/DOOM.WAD",
            "wads/DOOM2.WAD",
        ];

        if let Some(path) = wad_candidates.iter().find(|p| Path::new(p).exists()) {
            if Self::load_authentic_wad_assets(
                path,
                None,
                &mut palette,
                &mut name_to_layer,
                &mut all_layers_rgba,
            ) {
                loaded_from_wad = true;
                active_wad_path = Some((*path).to_string());
                log::info!("GAIA-WAD-TEX : Ressources authentiques chargées depuis {}", path);
            }
        } else {
            log::warn!("GAIA-WAD-TEX : Aucun fichier .WAD détecté, textures procédurales actives.");
        }

        // SAFETY: contexte GLES 3.2 courant sur le thread rendu ; tampon RGBA exactement dimensionné.
        let gl_tex_array = unsafe {
            let tex = gl.create_texture().expect("Création GL_TEXTURE_2D_ARRAY échouée");
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex));
            gl.tex_image_3d(
                glow::TEXTURE_2D_ARRAY,
                0,
                glow::RGBA8 as i32,
                TEX_WIDTH as i32,
                TEX_HEIGHT as i32,
                MAX_TEX_LAYERS as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(&all_layers_rgba),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            gl.generate_mipmap(glow::TEXTURE_2D_ARRAY);
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, None);
            tex
        };

        Self {
            gl_tex_array,
            name_to_layer,
            palette,
            loaded_from_wad,
            active_wad_path,
        }
    }

    #[inline]
    pub fn resolve_tex_name(&self, raw_8_bytes: &[u8]) -> u8 {
        let end = raw_8_bytes.iter().position(|&b| b == 0).unwrap_or(raw_8_bytes.len().min(8));
        if end == 0 || raw_8_bytes[0] == b'-' {
            return 0;
        }
        let name = String::from_utf8_lossy(&raw_8_bytes[..end]).to_uppercase();
        if let Some(&layer) = self.name_to_layer.get(&name) {
            return layer;
        }
        if name.starts_with("DOOR") || name.starts_with("BIGDOOR") {
            3
        } else if name.starts_with("EXIT") || name.starts_with("SW1") || name.starts_with("SW2") {
            5
        } else if name.starts_with("NUKAGE") || name.starts_with("SFALL") || name.starts_with("BFALL") {
            4
        } else if name.starts_with("MARB") || name.starts_with("GST") || name.starts_with("BRICK") {
            2
        } else if name.starts_with("FLOOR") || name.starts_with("CEIL") || name.starts_with("FLAT") {
            FLAT_LAYER_START
        } else {
            1
        }
    }

    /// Recharge à chaud l'atlas 128 couches existant en priorisant les textures de `map_name` (zéro fuite GPU).
    ///
    /// # Safety
    /// Le contexte OpenGL ES 3.0 `gl` doit être courant et `gl_tex_array` valide.
    pub unsafe fn reload_wad_atlas_for_map(
        gl: &glow::Context,
        gl_tex_array: glow::Texture,
        wad_path: &str,
        map_name: Option<&str>,
        name_to_layer: &mut HashMap<String, u8>,
    ) -> bool {
        let mut palette = [[0u8; 3]; 256];
        let mut new_map = HashMap::with_capacity(256);
        let mut all_layers_rgba = vec![0u8; TEX_WIDTH * TEX_HEIGHT * 4 * MAX_TEX_LAYERS];
        Self::generate_fallback_layers(&mut all_layers_rgba);
        if !Self::load_authentic_wad_assets(
            wad_path,
            map_name,
            &mut palette,
            &mut new_map,
            &mut all_layers_rgba,
        ) {
            return false;
        }
        gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(gl_tex_array));
        gl.tex_sub_image_3d(
            glow::TEXTURE_2D_ARRAY,
            0,
            0,
            0,
            0,
            TEX_WIDTH as i32,
            TEX_HEIGHT as i32,
            MAX_TEX_LAYERS as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(&all_layers_rgba),
        );
        gl.generate_mipmap(glow::TEXTURE_2D_ARRAY);
        gl.bind_texture(glow::TEXTURE_2D_ARRAY, None);
        *name_to_layer = new_map;
        log::info!(
            "GAIA-WAD-TEX : Atlas 128 couches rechargé pour '{}' ({} textures mappées)",
            map_name.unwrap_or("defaut"),
            name_to_layer.len()
        );
        true
    }

    fn load_authentic_wad_assets(
        wad_path: &str,
        target_map: Option<&str>,
        palette: &mut [[u8; 3]; 256],
        name_to_layer: &mut HashMap<String, u8>,
        all_layers_rgba: &mut [u8],
    ) -> bool {
        let Ok(mut file) = File::open(wad_path) else { return false };
        let mut header = [0u8; 12];
        if file.read_exact(&mut header).is_err() {
            return false;
        }
        if &header[0..4] != b"IWAD" && &header[0..4] != b"PWAD" {
            return false;
        }

        let num_lumps = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let dir_offset = u32::from_le_bytes([header[8], header[9], header[10], header[11]]) as u64;
        if num_lumps == 0 || num_lumps > 16384 {
            return false;
        }

        if file.seek(SeekFrom::Start(dir_offset)).is_err() {
            return false;
        }
        let mut dir_bytes = vec![0u8; num_lumps * 16];
        if file.read_exact(&mut dir_bytes).is_err() {
            return false;
        }

        let mut directory = Vec::with_capacity(num_lumps);
        let mut lump_map: HashMap<String, usize> = HashMap::with_capacity(num_lumps);

        for (idx, chunk) in dir_bytes.as_chunks::<16>().0.iter().enumerate() {
            let offset = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
            let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
            let end = chunk[8..16].iter().position(|&b| b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&chunk[8..8 + end]).to_uppercase();
            lump_map.insert(name.clone(), idx);
            directory.push(LumpEntry { name, offset, size });
        }

        let read_lump = |name: &str, f: &mut File| -> Option<Vec<u8>> {
            let &idx = lump_map.get(name)?;
            let entry = &directory[idx];
            f.seek(SeekFrom::Start(entry.offset)).ok()?;
            let mut buf = vec![0u8; entry.size];
            f.read_exact(&mut buf).ok()?;
            Some(buf)
        };

        let Some(playpal_raw) = read_lump("PLAYPAL", &mut file) else { return false };
        if playpal_raw.len() < 768 {
            return false;
        }
        for i in 0..256 {
            palette[i] = [playpal_raw[i * 3], playpal_raw[i * 3 + 1], playpal_raw[i * 3 + 2]];
        }

        let Some(pnames_raw) = read_lump("PNAMES", &mut file) else { return false };
        let pnames = Self::parse_pnames(&pnames_raw);
        let (priority_walls, priority_flats) =
            Self::collect_priority_map_textures(&mut file, &directory, target_map);

        let mut all_defs: Vec<CompositeTextureDef> = Vec::new();
        for tex_lump_name in ["TEXTURE1", "TEXTURE2"] {
            if let Some(tex_raw) = read_lump(tex_lump_name, &mut file) {
                all_defs.extend(Self::parse_texture_definitions(&tex_raw));
            }
        }

        let mut next_wall_layer = WALL_LAYER_START;
        let mut loaded_walls = 0usize;
        for pass_priority in [true, false] {
            for def in &all_defs {
                if next_wall_layer >= FLAT_LAYER_START {
                    break;
                }
                if name_to_layer.contains_key(&def.name) {
                    continue;
                }
                let is_prio = priority_walls.contains(&def.name);
                if is_prio != pass_priority {
                    continue;
                }
                if let Some(composite_rgba) =
                    Self::compose_texture_rgba(def, &mut file, &lump_map, &directory, &pnames, palette)
                {
                    let target_layer = if def.name.starts_with("SW1") || def.name.starts_with("EXIT") {
                        5
                    } else {
                        let l = next_wall_layer;
                        next_wall_layer += 1;
                        l
                    };

                    Self::write_normalized_128(
                        all_layers_rgba,
                        target_layer as usize,
                        def.width as usize,
                        def.height as usize,
                        &composite_rgba,
                    );
                    name_to_layer.insert(def.name.clone(), target_layer);
                    loaded_walls += 1;
                }
            }
        }

        let loaded_flats = Self::load_wad_flats(
            &mut file,
            &directory,
            palette,
            &priority_flats,
            all_layers_rgba,
            name_to_layer,
        );
        log::info!(
            "GAIA-WAD-TEX : {} murs & {} sols authentiques chargés (prioritaires carte: {} murs, {} sols)",
            loaded_walls,
            loaded_flats,
            priority_walls.len(),
            priority_flats.len()
        );
        true
    }

    fn is_map_marker_name(name: &str) -> bool {
        let b = name.as_bytes();
        (b.len() == 4 && b[0] == b'E' && b[2] == b'M' && b[1].is_ascii_digit() && b[3].is_ascii_digit())
            || (b.len() == 5
                && b[0] == b'M'
                && b[1] == b'A'
                && b[2] == b'P'
                && b[3].is_ascii_digit()
                && b[4].is_ascii_digit())
    }

    fn read_tex_name8(bytes: &[u8]) -> String {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).trim().to_uppercase()
    }

    /// Extrait les noms de murs (`SIDEDEFS`) et flats (`SECTORS`) de `target_map` (ou la première carte du WAD).
    fn collect_priority_map_textures(
        file: &mut File,
        directory: &[LumpEntry],
        target_map: Option<&str>,
    ) -> (HashSet<String>, HashSet<String>) {
        let mut priority_walls = HashSet::new();
        let mut priority_flats = HashSet::new();
        let req_upper = target_map.map(|s| s.to_ascii_uppercase());
        let map_idx = req_upper
            .as_deref()
            .and_then(|req| {
                directory
                    .iter()
                    .enumerate()
                    .find(|(idx, e)| e.name == req && idx + 5 < directory.len())
                    .map(|(idx, _)| idx)
            })
            .or_else(|| {
                directory
                    .iter()
                    .enumerate()
                    .find(|(idx, e)| Self::is_map_marker_name(&e.name) && idx + 5 < directory.len())
                    .map(|(idx, _)| idx)
            });
        let Some(map_idx) = map_idx else {
            return (priority_walls, priority_flats);
        };

        let mut read_map_lump = |target: &str| -> Option<Vec<u8>> {
            for entry in directory.iter().skip(map_idx + 1).take(11) {
                if entry.name == target && entry.size > 0 && entry.size <= 4 * 1024 * 1024 {
                    file.seek(SeekFrom::Start(entry.offset)).ok()?;
                    let mut buf = vec![0u8; entry.size];
                    file.read_exact(&mut buf).ok()?;
                    return Some(buf);
                }
            }
            None
        };

        if let Some(sd_raw) = read_map_lump("SIDEDEFS") {
            for chunk in sd_raw.as_chunks::<30>().0 {
                for slice in [&chunk[4..12], &chunk[12..20], &chunk[20..28]] {
                    let n = Self::read_tex_name8(slice);
                    if !n.is_empty() && n != "-" {
                        priority_walls.insert(n);
                    }
                }
            }
        }
        if let Some(sec_raw) = read_map_lump("SECTORS") {
            for chunk in sec_raw.as_chunks::<26>().0 {
                for slice in [&chunk[4..12], &chunk[12..20]] {
                    let n = Self::read_tex_name8(slice);
                    if !n.is_empty() && !n.starts_with("F_SKY") {
                        priority_flats.insert(n);
                    }
                }
            }
        }
        (priority_walls, priority_flats)
    }

    pub fn parse_pnames(pnames_bytes: &[u8]) -> Vec<String> {
        if pnames_bytes.len() < 4 {
            return Vec::new();
        }
        let num_names = u32::from_le_bytes([pnames_bytes[0], pnames_bytes[1], pnames_bytes[2], pnames_bytes[3]]) as usize;
        let mut names = Vec::with_capacity(num_names.min(4096));

        for i in 0..num_names {
            let pos = 4 + i * 8;
            if pos + 8 > pnames_bytes.len() {
                break;
            }
            let slice = &pnames_bytes[pos..pos + 8];
            let end = slice.iter().position(|&b| b == 0).unwrap_or(8);
            names.push(String::from_utf8_lossy(&slice[..end]).to_uppercase());
        }
        names
    }

    pub fn parse_texture_definitions(tex_bytes: &[u8]) -> Vec<CompositeTextureDef> {
        if tex_bytes.len() < 4 {
            return Vec::new();
        }
        let num_textures = u32::from_le_bytes([tex_bytes[0], tex_bytes[1], tex_bytes[2], tex_bytes[3]]) as usize;
        let mut textures = Vec::with_capacity(num_textures.min(2048));

        for i in 0..num_textures {
            let off_pos = 4 + i * 4;
            if off_pos + 4 > tex_bytes.len() {
                break;
            }
            let tex_offset = u32::from_le_bytes([
                tex_bytes[off_pos],
                tex_bytes[off_pos + 1],
                tex_bytes[off_pos + 2],
                tex_bytes[off_pos + 3],
            ]) as usize;
            if tex_offset + 22 > tex_bytes.len() {
                continue;
            }

            let chunk = &tex_bytes[tex_offset..];
            let name_slice = &chunk[0..8];
            let end = name_slice.iter().position(|&b| b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&name_slice[..end]).to_uppercase();

            let width = u16::from_le_bytes([chunk[12], chunk[13]]);
            let height = u16::from_le_bytes([chunk[14], chunk[15]]);
            let num_patches = u16::from_le_bytes([chunk[20], chunk[21]]) as usize;

            let mut patches = Vec::with_capacity(num_patches);
            for p in 0..num_patches {
                let p_pos = 22 + p * 10;
                if p_pos + 10 > chunk.len() {
                    break;
                }
                let origin_x = i16::from_le_bytes([chunk[p_pos], chunk[p_pos + 1]]);
                let origin_y = i16::from_le_bytes([chunk[p_pos + 2], chunk[p_pos + 3]]);
                let patch_idx = u16::from_le_bytes([chunk[p_pos + 4], chunk[p_pos + 5]]);
                patches.push(PatchReference { origin_x, origin_y, patch_idx });
            }

            textures.push(CompositeTextureDef { name, width, height, patches });
        }
        textures
    }

    fn compose_texture_rgba(
        def: &CompositeTextureDef,
        file: &mut File,
        lump_map: &HashMap<String, usize>,
        directory: &[LumpEntry],
        pnames: &[String],
        palette: &[[u8; 3]; 256],
    ) -> Option<Vec<u8>> {
        let w = def.width as usize;
        let h = def.height as usize;
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            return None;
        }

        let mut canvas = vec![0u8; w * h * 4];
        for pref in &def.patches {
            let pname = pnames.get(pref.patch_idx as usize)?;
            let &lump_idx = lump_map.get(pname)?;
            let entry = &directory[lump_idx];

            file.seek(SeekFrom::Start(entry.offset)).ok()?;
            let mut patch_bytes = vec![0u8; entry.size];
            file.read_exact(&mut patch_bytes).ok()?;

            Self::blit_patch_into_canvas(
                &patch_bytes,
                palette,
                pref.origin_x as isize,
                pref.origin_y as isize,
                w,
                h,
                &mut canvas,
            );
        }
        Some(canvas)
    }

    pub fn decode_doom_sprite_rgba(patch: &[u8], palette: &[[u8; 3]; 256]) -> Option<DecodedDoomSprite> {
        if patch.len() < 8 {
            return None;
        }
        let width = u16::from_le_bytes([patch[0], patch[1]]);
        let height = u16::from_le_bytes([patch[2], patch[3]]);
        let left_offset = i16::from_le_bytes([patch[4], patch[5]]);
        let top_offset = i16::from_le_bytes([patch[6], patch[7]]);

        let w = width as usize;
        let h = height as usize;
        if w == 0 || h == 0 || w > 1024 || h > 1024 || patch.len() < 8 + w * 4 {
            return None;
        }

        let mut rgba = vec![0u8; w * h * 4];
        Self::blit_patch_into_canvas(patch, palette, 0, 0, w, h, &mut rgba);
        Some(DecodedDoomSprite { width, height, left_offset, top_offset, rgba })
    }

    fn blit_patch_into_canvas(
        patch: &[u8],
        palette: &[[u8; 3]; 256],
        origin_x: isize,
        origin_y: isize,
        canvas_w: usize,
        canvas_h: usize,
        dst_rgba: &mut [u8],
    ) {
        if patch.len() < 8 {
            return;
        }
        let patch_w = u16::from_le_bytes([patch[0], patch[1]]) as usize;
        if patch_w == 0 || patch_w > 1024 || patch.len() < 8 + patch_w * 4 {
            return;
        }

        for col in 0..patch_w {
            let dest_x = origin_x + (col as isize);
            if dest_x < 0 || (dest_x as usize) >= canvas_w {
                continue;
            }
            let off_pos = 8 + col * 4;
            let mut post_ofs = u32::from_le_bytes([
                patch[off_pos],
                patch[off_pos + 1],
                patch[off_pos + 2],
                patch[off_pos + 3],
            ]) as usize;

            while post_ofs < patch.len() {
                let topdelta = patch[post_ofs];
                if topdelta == 0xFF {
                    break;
                }
                if post_ofs + 3 >= patch.len() {
                    break;
                }
                let length = patch[post_ofs + 1] as usize;
                let mut src_ptr = post_ofs + 3;

                for i in 0..length {
                    let dest_y = origin_y + (topdelta as isize) + (i as isize);
                    if dest_y >= 0 && (dest_y as usize) < canvas_h && src_ptr < patch.len() {
                        let color_idx = patch[src_ptr] as usize;
                        let [r, g, b] = palette[color_idx];
                        let out_idx = ((dest_y as usize) * canvas_w + (dest_x as usize)) * 4;
                        dst_rgba[out_idx] = r;
                        dst_rgba[out_idx + 1] = g;
                        dst_rgba[out_idx + 2] = b;
                        dst_rgba[out_idx + 3] = 255;
                    }
                    src_ptr += 1;
                }
                post_ofs = src_ptr + 1;
            }
        }
    }

    fn load_wad_flats(
        file: &mut File,
        directory: &[LumpEntry],
        palette: &[[u8; 3]; 256],
        priority_flats: &HashSet<String>,
        all_layers_rgba: &mut [u8],
        name_to_layer: &mut HashMap<String, u8>,
    ) -> usize {
        let mut in_flats = false;
        let mut flat_entries: Vec<&LumpEntry> = Vec::new();
        for entry in directory {
            if entry.name == "F_START" || entry.name == "FF_START" {
                in_flats = true;
                continue;
            }
            if entry.name == "F_END" || entry.name == "FF_END" {
                break;
            }
            if in_flats && entry.size == 4096 {
                flat_entries.push(entry);
            }
        }

        let mut flat_layer = FLAT_LAYER_START;
        let mut loaded = 0usize;
        for pass_priority in [true, false] {
            for entry in &flat_entries {
                if (flat_layer as usize) >= MAX_TEX_LAYERS {
                    return loaded;
                }
                if name_to_layer.contains_key(&entry.name) {
                    continue;
                }
                if priority_flats.contains(&entry.name) != pass_priority {
                    continue;
                }
                if file.seek(SeekFrom::Start(entry.offset)).is_ok() {
                    let mut raw_flat = [0u8; 4096];
                    if file.read_exact(&mut raw_flat).is_ok() {
                        let base = (flat_layer as usize) * TEX_WIDTH * TEX_HEIGHT * 4;
                        for y in 0..TEX_HEIGHT {
                            for x in 0..TEX_WIDTH {
                                let src_idx = (y % 64) * 64 + (x % 64);
                                let [r, g, b] = palette[raw_flat[src_idx] as usize];
                                let dst = base + (y * TEX_WIDTH + x) * 4;
                                all_layers_rgba[dst] = r;
                                all_layers_rgba[dst + 1] = g;
                                all_layers_rgba[dst + 2] = b;
                                all_layers_rgba[dst + 3] = 255;
                            }
                        }
                        name_to_layer.insert(entry.name.clone(), flat_layer);
                        flat_layer += 1;
                        loaded += 1;
                    }
                }
            }
        }
        loaded
    }

    fn write_normalized_128(all_layers: &mut [u8], layer: usize, src_w: usize, src_h: usize, src_rgba: &[u8]) {
        if layer >= MAX_TEX_LAYERS || src_w == 0 || src_h == 0 {
            return;
        }
        let layer_start = layer * TEX_WIDTH * TEX_HEIGHT * 4;
        for y in 0..TEX_HEIGHT {
            for x in 0..TEX_WIDTH {
                let sx = x % src_w;
                let sy = y % src_h;
                let src = (sy * src_w + sx) * 4;
                let dst = layer_start + (y * TEX_WIDTH + x) * 4;
                if src + 4 <= src_rgba.len() {
                    all_layers[dst..dst + 4].copy_from_slice(&src_rgba[src..src + 4]);
                }
            }
        }
    }

    fn generate_fallback_layers(all_layers: &mut [u8]) {
        // Injection directe des 4 logos officiels M_DOOM id Software (DOOM I, DOOM II, Plutonia, TNT)
        const TILES_BYTES: &[u8] = include_bytes!("wad_official_tiles.bin");
        let copy_len = TILES_BYTES.len().min(4 * TEX_WIDTH * TEX_HEIGHT * 4);
        let start_dst = TEX_WIDTH * TEX_HEIGHT * 4;
        all_layers[start_dst..start_dst + copy_len].copy_from_slice(&TILES_BYTES[..copy_len]);

        for layer in 5..MAX_TEX_LAYERS {
            let base = layer * TEX_WIDTH * TEX_HEIGHT * 4;
            for y in 0..TEX_HEIGHT {
                for x in 0..TEX_WIDTH {
                    let dst = base + (y * TEX_WIDTH + x) * 4;
                    let mortar = (x % 32 == 0) || (y % 16 == 0);
                    let (r, g, b) = match layer % 6 {
                        1 => if mortar { (40, 48, 55) } else { (105, 118, 132) },
                        2 => if mortar { (55, 20, 14) } else { (170, 58, 38) },
                        3 => if y % 32 < 3 { (245, 195, 55) } else { (115, 98, 78) },
                        4 => (25, (140 + ((x ^ y) % 90)) as u8, 40),
                        5 => if (48..80).contains(&x) && (48..80).contains(&y) { (255, 40, 40) } else { (90, 90, 95) },
                        _ => (150, 120, 80),
                    };
                    all_layers[dst] = r;
                    all_layers[dst + 1] = g;
                    all_layers[dst + 2] = b;
                    all_layers[dst + 3] = 255;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_or_corrupt_wad_returns_error_without_panic() {
        assert_eq!(validate_wad_bytes(b"IWAD"), Err(WadError::TruncatedHeader));
        assert_eq!(validate_wad_bytes(b"NOPE01234567"), Err(WadError::BadMagic));

        // En-tête IWAD annonçant 2 lumps hors limites (tronqué)
        let mut trunc = Vec::new();
        trunc.extend_from_slice(b"IWAD");
        trunc.extend_from_slice(&2u32.to_le_bytes());
        trunc.extend_from_slice(&12u32.to_le_bytes());
        trunc.extend_from_slice(&[0u8; 8]); // < 32 octets attendus
        assert_eq!(validate_wad_bytes(&trunc), Err(WadError::DirectoryOutOfBounds));

        // WAD valide minimal (1 lump PLAYPAL de 4 octets)
        let mut good = Vec::new();
        good.extend_from_slice(b"IWAD");
        good.extend_from_slice(&1u32.to_le_bytes());
        good.extend_from_slice(&16u32.to_le_bytes());
        good.extend_from_slice(&[1, 2, 3, 4]); // lump @ 12..16
        good.extend_from_slice(&12u32.to_le_bytes());
        good.extend_from_slice(&4u32.to_le_bytes());
        good.extend_from_slice(b"PLAYPAL\0");
        let lumps = validate_wad_bytes(&good).expect("valid minimal WAD");
        assert_eq!(lumps.len(), 1);
        assert_eq!(lumps[0].name, "PLAYPAL");
    }

    #[test]
    fn validate_wad_file_detects_truncation_bad_magic_and_valid_iwad() {
        let dir = std::env::temp_dir().join("gaia_test_wad_file_13_3");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let p_trunc = dir.join("trunc.wad");
        std::fs::write(&p_trunc, b"IWAD\x01").expect("write trunc");
        assert_eq!(validate_wad_file(&p_trunc), Err(WadError::TruncatedHeader));

        let p_magic = dir.join("badmagic.wad");
        std::fs::write(&p_magic, b"XXXX\x01\x00\x00\x00\x0c\x00\x00\x00").expect("write magic");
        assert_eq!(validate_wad_file(&p_magic), Err(WadError::BadMagic));

        let p_ok = dir.join("ok.wad");
        let mut good = Vec::new();
        good.extend_from_slice(b"IWAD");
        good.extend_from_slice(&1u32.to_le_bytes());
        good.extend_from_slice(&16u32.to_le_bytes());
        good.extend_from_slice(&[9, 8, 7, 6]);
        good.extend_from_slice(&12u32.to_le_bytes());
        good.extend_from_slice(&4u32.to_le_bytes());
        good.extend_from_slice(b"PLAYPAL\0");
        std::fs::write(&p_ok, &good).expect("write ok");
        assert_eq!(validate_wad_file(&p_ok), Ok(1));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_pnames_and_texture_defs_handle_short_buffers_without_panic() {
        assert!(DoomWadTextureManager::parse_pnames(&[]).is_empty());
        assert!(DoomWadTextureManager::parse_pnames(&[10, 0, 0, 0]).is_empty());
        assert!(DoomWadTextureManager::parse_texture_definitions(&[]).is_empty());
        assert!(DoomWadTextureManager::parse_texture_definitions(&[5, 0, 0, 0]).is_empty());
    }

    #[test]
    fn collect_priority_map_textures_extracts_walls_and_flats() {
        let mut sd = [0u8; 30];
        sd[4..12].copy_from_slice(b"STEP1\0\0\0");
        sd[12..20].copy_from_slice(b"-\0\0\0\0\0\0\0");
        sd[20..28].copy_from_slice(b"STARTAN2");

        let mut sec = [0u8; 26];
        sec[4..12].copy_from_slice(b"FLOOR4_8");
        sec[12..20].copy_from_slice(b"F_SKY1\0\0");

        let lumps: [(&str, &[u8]); 6] = [
            ("E1M1", &[]),
            ("THINGS", &[]),
            ("LINEDEFS", &[]),
            ("SIDEDEFS", &sd),
            ("VERTEXES", &[]),
            ("SECTORS", &sec),
        ];
        let mut wad = Vec::new();
        wad.extend_from_slice(b"IWAD");
        wad.extend_from_slice(&(lumps.len() as u32).to_le_bytes());
        wad.extend_from_slice(&0u32.to_le_bytes());
        let mut dir = Vec::new();
        for (name, data) in &lumps {
            let off = wad.len() as u64;
            wad.extend_from_slice(data);
            dir.push(LumpEntry {
                name: (*name).to_string(),
                offset: off,
                size: data.len(),
            });
        }

        let path = std::env::temp_dir().join("gaia_test_prio_tex.wad");
        std::fs::write(&path, &wad).expect("write temp wad");
        let mut f = File::open(&path).expect("open temp wad");
        let (walls, flats) = DoomWadTextureManager::collect_priority_map_textures(&mut f, &dir, None);
        let _ = std::fs::remove_file(&path);

        assert!(walls.contains("STEP1"));
        assert!(walls.contains("STARTAN2"));
        assert!(!walls.contains("-"));
        assert!(flats.contains("FLOOR4_8"));
        assert!(!flats.contains("F_SKY1"));
    }

    #[test]
    fn collect_priority_map_textures_targets_requested_map() {
        let mut sd1 = [0u8; 30];
        sd1[20..28].copy_from_slice(b"STARTAN2");
        let mut sec1 = [0u8; 26];
        sec1[4..12].copy_from_slice(b"FLOOR4_8");

        let mut sd2 = [0u8; 30];
        sd2[20..28].copy_from_slice(b"TEKWALL4");
        let mut sec2 = [0u8; 26];
        sec2[4..12].copy_from_slice(b"NUKAGE1\0");

        let lumps: [(&str, &[u8]); 12] = [
            ("E1M1", &[]), ("THINGS", &[]), ("LINEDEFS", &[]), ("SIDEDEFS", &sd1), ("VERTEXES", &[]), ("SECTORS", &sec1),
            ("E1M2", &[]), ("THINGS", &[]), ("LINEDEFS", &[]), ("SIDEDEFS", &sd2), ("VERTEXES", &[]), ("SECTORS", &sec2),
        ];
        let mut wad = Vec::new();
        wad.extend_from_slice(b"IWAD");
        wad.extend_from_slice(&(lumps.len() as u32).to_le_bytes());
        wad.extend_from_slice(&0u32.to_le_bytes());
        let mut dir = Vec::new();
        for (name, data) in &lumps {
            let off = wad.len() as u64;
            wad.extend_from_slice(data);
            dir.push(LumpEntry { name: (*name).to_string(), offset: off, size: data.len() });
        }

        let path = std::env::temp_dir().join("gaia_test_prio_e1m2.wad");
        std::fs::write(&path, &wad).expect("write temp wad");
        let mut f = File::open(&path).expect("open temp wad");
        let (walls, flats) = DoomWadTextureManager::collect_priority_map_textures(&mut f, &dir, Some("E1M2"));
        let _ = std::fs::remove_file(&path);

        assert!(walls.contains("TEKWALL4"));
        assert!(!walls.contains("STARTAN2"));
        assert!(flats.contains("NUKAGE1"));
        assert!(!flats.contains("FLOOR4_8"));
    }
}

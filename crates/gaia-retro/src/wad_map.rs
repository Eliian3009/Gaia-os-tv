//! GAIA-TV OS — Parseur de Cartes DOOM WAD 3D & Constructeur de Maillage GPU (`wad_map.rs`, Étape 2 GAIA-GZDoom).
//! Lit `VERTEXES`, `LINEDEFS`, `SIDEDEFS`, `SECTORS`, `THINGS` depuis n'importe quel IWAD/PWAD
//! et génère un maillage OpenGL ES 3.0 natif (murs 1/2 faces, sols/plafonds triangulés,
//! lumières dynamiques GZDoom, liquides caustiques, ciel 360° et collision de secteurs).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// 10 floats par sommet GPU : `[x, y, z, u, v, tex_layer, light, shade, flags, pad]`
/// - `flags`: `0.0` = solide, `1.0` = liquide (nukage/lave/eau), `2.0` = ciel `F_SKY1`.
pub const VERTEX_STRIDE_FLOATS: usize = 10;

/// Échelle unités Doom -> mètres 3D (64 unités Doom = 2.0 mètres -> 1/32).
pub const DOOM_SCALE: f32 = 1.0 / 32.0;

#[derive(Clone, Copy, Debug)]
pub struct WadVertex {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct WadSector {
    pub floor_h: f32,
    pub ceil_h: f32,
    pub floor_tex: String,
    pub ceil_tex: String,
    pub light: f32,
    pub special: i16,
}

#[derive(Clone, Debug)]
pub struct WadSidedef {
    pub x_off: f32,
    pub y_off: f32,
    pub upper_tex: String,
    pub lower_tex: String,
    pub mid_tex: String,
    pub sector: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct WadLinedef {
    pub v1: usize,
    pub v2: usize,
    pub flags: u16,
    pub right_side: Option<usize>,
    pub left_side: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub struct DynamicLight3d {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
    pub flicker_phase: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CollisionWall {
    pub x1: f32,
    pub z1: f32,
    pub x2: f32,
    pub z2: f32,
    pub blocking: bool,
    pub floor_diff: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct FloorTri {
    pub ax: f32,
    pub az: f32,
    pub bx: f32,
    pub bz: f32,
    pub cx: f32,
    pub cz: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Doom3dMap {
    pub map_name: String,
    pub vertices: Vec<f32>,
    pub vertex_count: usize,
    pub lights: Vec<DynamicLight3d>,
    pub walls: Vec<CollisionWall>,
    pub floor_tris: Vec<FloorTri>,
    pub spawn_pos: [f32; 3],
    pub spawn_yaw: f32,
    pub available_maps: Vec<String>,
    pub sector_count: usize,
    pub linedef_count: usize,
}

impl Doom3dMap {
    /// Retourne la hauteur de sol du secteur sous `(x, z)` si couvert par un triangle de sol.
    pub fn floor_height_at(&self, x: f32, z: f32) -> Option<f32> {
        let p = (x, z);
        for ft in &self.floor_tris {
            let a = (ft.ax, ft.az);
            let b = (ft.bx, ft.bz);
            let c = (ft.cx, ft.cz);
            if point_in_tri(p, a, b, c) || point_in_tri(p, a, c, b) {
                return Some(ft.y);
            }
        }
        None
    }
}

fn read_str8(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).to_uppercase()
}

fn is_map_marker(name: &str) -> bool {
    let b = name.as_bytes();
    (b.len() == 4 && b[0] == b'E' && b[2] == b'M' && b[1].is_ascii_digit() && b[3].is_ascii_digit())
        || (b.len() == 5
            && b[0] == b'M'
            && b[1] == b'A'
            && b[2] == b'P'
            && b[3].is_ascii_digit()
            && b[4].is_ascii_digit())
}

fn is_liquid_flat(name: &str) -> bool {
    name.starts_with("NUKAGE")
        || name.starts_with("LAVA")
        || name.starts_with("BLOOD")
        || name.starts_with("FWATER")
        || name.starts_with("SLIME")
}

fn is_sky_flat(name: &str) -> bool {
    name.starts_with("F_SKY")
}

fn resolve_layer(name: &str, name_to_layer: &HashMap<String, u8>) -> f32 {
    if let Some(&l) = name_to_layer.get(name) {
        return l as f32;
    }
    // Hash déterministe dans les couches fallback (0..31) si la texture n'est pas dans l'atlas.
    let mut h: u32 = 2166136261;
    for b in name.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h % 24) as f32
}

#[allow(clippy::too_many_arguments)]
fn push_vert(
    out: &mut Vec<f32>,
    x: f32,
    y: f32,
    z: f32,
    u: f32,
    v: f32,
    layer: f32,
    light: f32,
    shade: f32,
    flags: f32,
) {
    out.extend_from_slice(&[x, y, z, u, v, layer, light, shade, flags, 0.0]);
}

#[allow(clippy::too_many_arguments)]
fn push_wall_quad(
    out: &mut Vec<f32>,
    x1: f32,
    z1: f32,
    x2: f32,
    z2: f32,
    y_bot: f32,
    y_top: f32,
    u1: f32,
    u2: f32,
    v_bot: f32,
    v_top: f32,
    layer: f32,
    light: f32,
    shade: f32,
    flags: f32,
) {
    if y_top <= y_bot + 0.001 {
        return;
    }
    push_vert(out, x1, y_bot, z1, u1, v_bot, layer, light, shade, flags);
    push_vert(out, x2, y_bot, z2, u2, v_bot, layer, light, shade, flags);
    push_vert(out, x2, y_top, z2, u2, v_top, layer, light, shade, flags);

    push_vert(out, x1, y_bot, z1, u1, v_bot, layer, light, shade, flags);
    push_vert(out, x2, y_top, z2, u2, v_top, layer, light, shade, flags);
    push_vert(out, x1, y_top, z1, u1, v_top, layer, light, shade, flags);
}

/// Triangule une boucle 2D de sommets de secteur (ear-clipping robuste avec repli éventail).
fn triangulate_polygon(pts: &[(f32, f32)]) -> Vec<(usize, usize, usize)> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![(0, 1, 2)];
    }

    // Aire signée pour orienter en CCW
    let mut area2 = 0.0f32;
    for i in 0..n {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % n];
        area2 += x1 * y2 - x2 * y1;
    }
    let mut idx: Vec<usize> = if area2 >= 0.0 {
        (0..n).collect()
    } else {
        (0..n).rev().collect()
    };

    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = n * 4;
    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let a = idx[(i + m - 1) % m];
            let b = idx[i];
            let c = idx[(i + 1) % m];
            let pa = pts[a];
            let pb = pts[b];
            let pc = pts[c];
            let cross = (pb.0 - pa.0) * (pc.1 - pa.1) - (pb.1 - pa.1) * (pc.0 - pa.0);
            if cross <= 1e-6 {
                continue;
            }
            let mut inside = false;
            for &other in &idx {
                if other == a || other == b || other == c {
                    continue;
                }
                if point_in_tri(pts[other], pa, pb, pc) {
                    inside = true;
                    break;
                }
            }
            if !inside {
                tris.push((a, b, c));
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push((idx[0], idx[1], idx[2]));
    } else if tris.is_empty() {
        for i in 1..n - 1 {
            tris.push((0, i, i + 1));
        }
    }
    tris
}

fn point_in_tri(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let c1 = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let c2 = (c.0 - b.0) * (p.1 - b.1) - (c.1 - b.1) * (p.0 - b.0);
    let c3 = (a.0 - c.0) * (p.1 - c.1) - (a.1 - c.1) * (p.0 - c.0);
    c1 >= -1e-5 && c2 >= -1e-5 && c3 >= -1e-5
}

fn thing_dynamic_light(thing_type: i16) -> Option<([f32; 3], f32)> {
    match thing_type {
        // Torches grandes & petites (Bleu, Vert, Rouge)
        44 | 55 => Some(([0.22, 0.55, 1.00], 7.5)),
        45 | 56 => Some(([0.25, 1.00, 0.38], 7.5)),
        46 | 57 => Some(([1.00, 0.36, 0.14], 8.0)),
        // Candélabre & lampes tech
        35 => Some(([1.00, 0.72, 0.30], 7.0)),
        2028 | 85 | 86 => Some(([0.88, 0.94, 1.00], 8.5)),
        // Baril explosif radioactif
        2035 => Some(([0.20, 0.95, 0.30], 4.5)),
        // Powerups lumineux (Soul Sphere, Mega Sphere, Plasma, BFG)
        2013 | 2022 => Some(([0.30, 0.65, 1.00], 5.5)),
        2004 | 2006 => Some(([0.30, 1.00, 0.55], 5.5)),
        _ => None,
    }
}

/// Charge une carte 3D depuis un fichier IWAD/PWAD. Si `requested_map` est introuvable,
/// sélectionne automatiquement la première carte valide du WAD (`E1M1`, `MAP01`, etc.).
pub fn load_wad_3d_map(
    wad_path: &Path,
    requested_map: Option<&str>,
    name_to_layer: &HashMap<String, u8>,
) -> Result<Doom3dMap, String> {
    let mut f = File::open(wad_path).map_err(|e| e.to_string())?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr).map_err(|e| e.to_string())?;
    if &hdr[0..4] != b"IWAD" && &hdr[0..4] != b"PWAD" {
        return Err("bad_wad_magic".to_string());
    }
    let num_lumps = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    let dir_off = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]) as u64;
    if num_lumps == 0 || num_lumps > 32768 {
        return Err("invalid_lumps".to_string());
    }
    f.seek(SeekFrom::Start(dir_off)).map_err(|e| e.to_string())?;
    let mut dir_raw = vec![0u8; num_lumps * 16];
    f.read_exact(&mut dir_raw).map_err(|e| e.to_string())?;

    let mut dir = Vec::with_capacity(num_lumps);
    let mut available_maps = Vec::new();
    for (idx, chunk) in dir_raw.as_chunks::<16>().0.iter().enumerate() {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
        let sz = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
        let name = read_str8(&chunk[8..16]);
        if is_map_marker(&name) && idx + 5 < num_lumps {
            available_maps.push((name.clone(), idx));
        }
        dir.push((name, off, sz));
    }
    if available_maps.is_empty() {
        return Err("no_maps_in_wad".to_string());
    }

    let chosen = if let Some(req) = requested_map {
        let up = req.to_ascii_uppercase();
        available_maps
            .iter()
            .find(|(n, _)| n == &up)
            .cloned()
            .unwrap_or_else(|| available_maps[0].clone())
    } else {
        available_maps[0].clone()
    };

    let map_name = chosen.0;
    let start_idx = chosen.1;
    let map_names_only: Vec<String> = available_maps.into_iter().map(|(n, _)| n).collect();

    let mut read_lump = |target: &str| -> Result<Vec<u8>, String> {
        for entry in dir.iter().skip(start_idx + 1).take(11) {
            if entry.0 == target {
                if entry.2 > 8 * 1024 * 1024 {
                    return Err("lump_too_large".to_string());
                }
                f.seek(SeekFrom::Start(entry.1)).map_err(|e| e.to_string())?;
                let mut buf = vec![0u8; entry.2];
                f.read_exact(&mut buf).map_err(|e| e.to_string())?;
                return Ok(buf);
            }
        }
        Err(format!("missing_{}", target))
    };

    let v_raw = read_lump("VERTEXES")?;
    let l_raw = read_lump("LINEDEFS")?;
    let sd_raw = read_lump("SIDEDEFS")?;
    let sec_raw = read_lump("SECTORS")?;
    let th_raw = read_lump("THINGS").unwrap_or_default();

    let verts: Vec<WadVertex> = v_raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| WadVertex {
            x: i16::from_le_bytes([c[0], c[1]]) as f32 * DOOM_SCALE,
            y: -(i16::from_le_bytes([c[2], c[3]]) as f32 * DOOM_SCALE),
        })
        .collect();

    let sectors: Vec<WadSector> = sec_raw
        .as_chunks::<26>()
        .0
        .iter()
        .map(|c| WadSector {
            floor_h: i16::from_le_bytes([c[0], c[1]]) as f32 * DOOM_SCALE,
            ceil_h: i16::from_le_bytes([c[2], c[3]]) as f32 * DOOM_SCALE,
            floor_tex: read_str8(&c[4..12]),
            ceil_tex: read_str8(&c[12..20]),
            light: (i16::from_le_bytes([c[20], c[21]]) as f32 / 255.0).clamp(0.12, 1.0),
            special: i16::from_le_bytes([c[22], c[23]]),
        })
        .collect();

    let sidedefs: Vec<WadSidedef> = sd_raw
        .as_chunks::<30>()
        .0
        .iter()
        .map(|c| WadSidedef {
            x_off: i16::from_le_bytes([c[0], c[1]]) as f32,
            y_off: i16::from_le_bytes([c[2], c[3]]) as f32,
            upper_tex: read_str8(&c[4..12]),
            lower_tex: read_str8(&c[12..20]),
            mid_tex: read_str8(&c[20..28]),
            sector: u16::from_le_bytes([c[28], c[29]]) as usize,
        })
        .collect();

    let linedefs: Vec<WadLinedef> = l_raw
        .as_chunks::<14>()
        .0
        .iter()
        .map(|c| {
            let r = u16::from_le_bytes([c[10], c[11]]);
            let l = u16::from_le_bytes([c[12], c[13]]);
            WadLinedef {
                v1: u16::from_le_bytes([c[0], c[1]]) as usize,
                v2: u16::from_le_bytes([c[2], c[3]]) as usize,
                flags: u16::from_le_bytes([c[4], c[5]]),
                right_side: if r == 0xFFFF { None } else { Some(r as usize) },
                left_side: if l == 0xFFFF { None } else { Some(l as usize) },
            }
        })
        .collect();

    build_mesh_from_parsed(
        map_name,
        map_names_only,
        &verts,
        &sectors,
        &sidedefs,
        &linedefs,
        &th_raw,
        name_to_layer,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_mesh_from_parsed(
    map_name: String,
    available_maps: Vec<String>,
    verts: &[WadVertex],
    sectors: &[WadSector],
    sidedefs: &[WadSidedef],
    linedefs: &[WadLinedef],
    things_raw: &[u8],
    name_to_layer: &HashMap<String, u8>,
) -> Result<Doom3dMap, String> {
    let mut gpu_verts: Vec<f32> = Vec::with_capacity(linedefs.len() * 18 * VERTEX_STRIDE_FLOATS);
    let mut walls = Vec::with_capacity(linedefs.len());
    let mut sector_edges: Vec<Vec<(usize, usize)>> = vec![Vec::new(); sectors.len()];

    for ld in linedefs {
        let (Some(&p1), Some(&p2)) = (verts.get(ld.v1), verts.get(ld.v2)) else {
            continue;
        };
        let dx = p2.x - p1.x;
        let dz = p2.y - p1.y;
        let len_world = (dx * dx + dz * dz).sqrt().max(0.001);
        let len_doom = len_world / DOOM_SCALE;
        // Faux-contraste authentique Doom : murs Est-Ouest légèrement plus lumineux, Nord-Sud plus sombres.
        let shade = if dz.abs() < 0.001 {
            1.08
        } else if dx.abs() < 0.001 {
            0.88
        } else {
            1.0
        };

        let right_sd = ld.right_side.and_then(|i| sidedefs.get(i));
        let left_sd = ld.left_side.and_then(|i| sidedefs.get(i));

        if let Some(rsd) = right_sd {
            if rsd.sector < sectors.len() {
                sector_edges[rsd.sector].push((ld.v1, ld.v2));
            }
        }
        if let Some(lsd) = left_sd {
            if lsd.sector < sectors.len() {
                sector_edges[lsd.sector].push((ld.v2, ld.v1));
            }
        }

        match (right_sd, left_sd) {
            (Some(rsd), None) => {
                if let Some(sec) = sectors.get(rsd.sector) {
                    let layer = resolve_layer(&rsd.mid_tex, name_to_layer);
                    let u1 = rsd.x_off / 128.0;
                    let u2 = (rsd.x_off + len_doom) / 128.0;
                    let h_doom = (sec.ceil_h - sec.floor_h) / DOOM_SCALE;
                    let v_top = rsd.y_off / 128.0;
                    let v_bot = (rsd.y_off + h_doom) / 128.0;
                    push_wall_quad(
                        &mut gpu_verts,
                        p1.x,
                        p1.y,
                        p2.x,
                        p2.y,
                        sec.floor_h,
                        sec.ceil_h,
                        u1,
                        u2,
                        v_bot,
                        v_top,
                        layer,
                        sec.light,
                        shade,
                        0.0,
                    );
                    walls.push(CollisionWall {
                        x1: p1.x,
                        z1: p1.y,
                        x2: p2.x,
                        z2: p2.y,
                        blocking: true,
                        floor_diff: 999.0,
                    });
                }
            }
            (Some(rsd), Some(lsd)) => {
                if let (Some(rsec), Some(lsec)) = (sectors.get(rsd.sector), sectors.get(lsd.sector)) {
                    let u1 = rsd.x_off / 128.0;
                    let u2 = (rsd.x_off + len_doom) / 128.0;
                    // Marche basse côté droit
                    if lsec.floor_h > rsec.floor_h {
                        let layer = resolve_layer(&rsd.lower_tex, name_to_layer);
                        let h_d = (lsec.floor_h - rsec.floor_h) / DOOM_SCALE;
                        push_wall_quad(
                            &mut gpu_verts,
                            p1.x,
                            p1.y,
                            p2.x,
                            p2.y,
                            rsec.floor_h,
                            lsec.floor_h,
                            u1,
                            u2,
                            h_d / 128.0,
                            0.0,
                            layer,
                            rsec.light,
                            shade,
                            0.0,
                        );
                    }
                    // Marche basse côté gauche
                    if rsec.floor_h > lsec.floor_h {
                        let layer = resolve_layer(&lsd.lower_tex, name_to_layer);
                        let h_d = (rsec.floor_h - lsec.floor_h) / DOOM_SCALE;
                        push_wall_quad(
                            &mut gpu_verts,
                            p2.x,
                            p2.y,
                            p1.x,
                            p1.y,
                            lsec.floor_h,
                            rsec.floor_h,
                            u1,
                            u2,
                            h_d / 128.0,
                            0.0,
                            layer,
                            lsec.light,
                            shade,
                            0.0,
                        );
                    }
                    // Linteau haut côté droit (sauf si deux plafonds F_SKY1)
                    if rsec.ceil_h > lsec.ceil_h && !(is_sky_flat(&rsec.ceil_tex) && is_sky_flat(&lsec.ceil_tex)) {
                        let layer = resolve_layer(&rsd.upper_tex, name_to_layer);
                        let h_d = (rsec.ceil_h - lsec.ceil_h) / DOOM_SCALE;
                        push_wall_quad(
                            &mut gpu_verts,
                            p1.x,
                            p1.y,
                            p2.x,
                            p2.y,
                            lsec.ceil_h,
                            rsec.ceil_h,
                            u1,
                            u2,
                            h_d / 128.0,
                            0.0,
                            layer,
                            rsec.light,
                            shade,
                            0.0,
                        );
                    }
                    // Linteau haut côté gauche
                    if lsec.ceil_h > rsec.ceil_h && !(is_sky_flat(&rsec.ceil_tex) && is_sky_flat(&lsec.ceil_tex)) {
                        let layer = resolve_layer(&lsd.upper_tex, name_to_layer);
                        let h_d = (lsec.ceil_h - rsec.ceil_h) / DOOM_SCALE;
                        push_wall_quad(
                            &mut gpu_verts,
                            p2.x,
                            p2.y,
                            p1.x,
                            p1.y,
                            rsec.ceil_h,
                            lsec.ceil_h,
                            u1,
                            u2,
                            h_d / 128.0,
                            0.0,
                            layer,
                            lsec.light,
                            shade,
                            0.0,
                        );
                    }
                    let impassable = (ld.flags & 1) != 0;
                    let diff = (rsec.floor_h - lsec.floor_h).abs();
                    walls.push(CollisionWall {
                        x1: p1.x,
                        z1: p1.y,
                        x2: p2.x,
                        z2: p2.y,
                        blocking: impassable || diff > 24.0 * DOOM_SCALE,
                        floor_diff: diff,
                    });
                }
            }
            _ => {}
        }
    }

    // Sols & Plafonds par secteur (reconstruction des boucles fermées + ear-clipping)
    let mut floor_tris = Vec::with_capacity(sectors.len() * 4);
    for (sec_idx, sec) in sectors.iter().enumerate() {
        let edges = &sector_edges[sec_idx];
        if edges.len() < 3 {
            continue;
        }
        let mut used = vec![false; edges.len()];
        let floor_layer = resolve_layer(&sec.floor_tex, name_to_layer);
        let ceil_layer = resolve_layer(&sec.ceil_tex, name_to_layer);
        let floor_flags = if is_liquid_flat(&sec.floor_tex) { 1.0 } else { 0.0 };
        let ceil_flags = if is_sky_flat(&sec.ceil_tex) { 2.0 } else { 0.0 };

        for start in 0..edges.len() {
            if used[start] {
                continue;
            }
            used[start] = true;
            let mut loop_v = vec![edges[start].0, edges[start].1];
            let mut cur = edges[start].1;
            let mut closed = false;
            for _ in 0..edges.len() {
                if cur == edges[start].0 {
                    closed = true;
                    break;
                }
                if let Some(pos) = edges.iter().enumerate().position(|(i, e)| !used[i] && e.0 == cur) {
                    used[pos] = true;
                    cur = edges[pos].1;
                    if cur != edges[start].0 {
                        loop_v.push(cur);
                    } else {
                        closed = true;
                        break;
                    }
                } else {
                    break;
                }
            }
            if !closed || loop_v.len() < 3 {
                continue;
            }
            let pts: Vec<(f32, f32)> = loop_v
                .iter()
                .filter_map(|&vi| verts.get(vi).map(|v| (v.x, v.y)))
                .collect();
            let tris = triangulate_polygon(&pts);
            for (a, b, c) in tris {
                let pa = pts[a];
                let pb = pts[b];
                let pc = pts[c];
                // Sol (UV aligné grille 64 Doom = 2.0 m)
                push_vert(&mut gpu_verts, pa.0, sec.floor_h, pa.1, pa.0 * 0.5, pa.1 * 0.5, floor_layer, sec.light, 0.96, floor_flags);
                push_vert(&mut gpu_verts, pb.0, sec.floor_h, pb.1, pb.0 * 0.5, pb.1 * 0.5, floor_layer, sec.light, 0.96, floor_flags);
                push_vert(&mut gpu_verts, pc.0, sec.floor_h, pc.1, pc.0 * 0.5, pc.1 * 0.5, floor_layer, sec.light, 0.96, floor_flags);
                floor_tris.push(FloorTri {
                    ax: pa.0,
                    az: pa.1,
                    bx: pb.0,
                    bz: pb.1,
                    cx: pc.0,
                    cz: pc.1,
                    y: sec.floor_h,
                });
                // Plafond (winding inversé)
                push_vert(&mut gpu_verts, pa.0, sec.ceil_h, pa.1, pa.0 * 0.5, pa.1 * 0.5, ceil_layer, sec.light, 0.90, ceil_flags);
                push_vert(&mut gpu_verts, pc.0, sec.ceil_h, pc.1, pc.0 * 0.5, pc.1 * 0.5, ceil_layer, sec.light, 0.90, ceil_flags);
                push_vert(&mut gpu_verts, pb.0, sec.ceil_h, pb.1, pb.0 * 0.5, pb.1 * 0.5, ceil_layer, sec.light, 0.90, ceil_flags);
            }
        }
    }

    // Spawn joueur (Thing type 1) + Lumières dynamiques GZDoom
    let mut spawn_pos = [0.0f32, 1.35, 0.0];
    let mut spawn_yaw = 0.0f32;
    let mut lights = Vec::new();
    for (ti, c) in things_raw.as_chunks::<10>().0.iter().enumerate() {
        let tx = i16::from_le_bytes([c[0], c[1]]) as f32 * DOOM_SCALE;
        let tz = -(i16::from_le_bytes([c[2], c[3]]) as f32 * DOOM_SCALE);
        let angle_deg = i16::from_le_bytes([c[4], c[5]]) as f32;
        let kind = i16::from_le_bytes([c[6], c[7]]);
        if kind == 1 {
            let floor_y = sectors.first().map(|s| s.floor_h).unwrap_or(0.0);
            spawn_pos = [tx, floor_y + 41.0 * DOOM_SCALE, tz];
            spawn_yaw = angle_deg.to_radians();
        } else if let Some((color, radius)) = thing_dynamic_light(kind) {
            if lights.len() < 64 {
                let base_y = sectors.first().map(|s| s.floor_h).unwrap_or(0.0) + 1.4;
                lights.push(DynamicLight3d {
                    pos: [tx, base_y, tz],
                    color,
                    radius,
                    flicker_phase: (ti as f32) * 1.37,
                });
            }
        }
    }

    let vertex_count = gpu_verts.len() / VERTEX_STRIDE_FLOATS;
    Ok(Doom3dMap {
        map_name,
        vertices: gpu_verts,
        vertex_count,
        lights,
        walls,
        floor_tris,
        spawn_pos,
        spawn_yaw,
        available_maps,
        sector_count: sectors.len(),
        linedef_count: linedefs.len(),
    })
}

/// Arène 3D Hangar E1M1 procédurale de repli (garantit un rendu 3D riche même sans WAD sur disque).
pub fn build_procedural_hangar_map() -> Doom3dMap {
    let mut gpu = Vec::with_capacity(400 * VERTEX_STRIDE_FLOATS);
    let mut walls = Vec::new();
    let half = 12.0f32;
    let h = 4.2f32;
    // 4 murs extérieurs du Hangar
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    for i in 0..4 {
        let (x1, z1) = corners[i];
        let (x2, z2) = corners[(i + 1) % 4];
        push_wall_quad(&mut gpu, x1, z1, x2, z2, 0.0, h, 0.0, 6.0, 2.0, 0.0, 1.0, 0.72, if i % 2 == 0 { 1.08 } else { 0.88 }, 0.0);
        walls.push(CollisionWall { x1, z1, x2, z2, blocking: true, floor_diff: 999.0 });
    }
    // 2 piliers centraux
    for px in [-4.5f32, 4.5f32] {
        let s = 1.2f32;
        let pc = [(px - s, -s), (px + s, -s), (px + s, s), (px - s, s)];
        for i in 0..4 {
            let (x1, z1) = pc[i];
            let (x2, z2) = pc[(i + 1) % 4];
            push_wall_quad(&mut gpu, x2, z2, x1, z1, 0.0, h, 0.0, 1.0, 2.0, 0.0, 2.0, 0.82, 1.0, 0.0);
            walls.push(CollisionWall { x1, z1, x2, z2, blocking: true, floor_diff: 999.0 });
        }
    }
    // Sol principal + bassin Nukage central (flags = 1.0)
    let floor_quads = [
        (-half, -half, half, -3.0, 0.0, 3.0, 0.0),
        (-half, 3.0, half, half, 0.0, 3.0, 0.0),
        (-half, -3.0, -3.0, 3.0, 0.0, 3.0, 0.0),
        (3.0, -3.0, half, 3.0, 0.0, 3.0, 0.0),
        (-3.0, -3.0, 3.0, 3.0, -0.35, 4.0, 1.0), // Bassin Nukage radioactif
    ];
    let mut floor_tris = Vec::with_capacity(floor_quads.len() * 2);
    for (x1, z1, x2, z2, y, layer, flags) in floor_quads {
        push_vert(&mut gpu, x1, y, z1, x1 * 0.5, z1 * 0.5, layer, 0.78, 0.96, flags);
        push_vert(&mut gpu, x2, y, z1, x2 * 0.5, z1 * 0.5, layer, 0.78, 0.96, flags);
        push_vert(&mut gpu, x2, y, z2, x2 * 0.5, z2 * 0.5, layer, 0.78, 0.96, flags);
        floor_tris.push(FloorTri { ax: x1, az: z1, bx: x2, bz: z1, cx: x2, cz: z2, y });
        push_vert(&mut gpu, x1, y, z1, x1 * 0.5, z1 * 0.5, layer, 0.78, 0.96, flags);
        push_vert(&mut gpu, x2, y, z2, x2 * 0.5, z2 * 0.5, layer, 0.78, 0.96, flags);
        push_vert(&mut gpu, x1, y, z2, x1 * 0.5, z2 * 0.5, layer, 0.78, 0.96, flags);
        floor_tris.push(FloorTri { ax: x1, az: z1, bx: x2, bz: z2, cx: x1, cz: z2, y });
    }
    // Plafond ouvert ciel 360° (flags = 2.0)
    push_vert(&mut gpu, -half, h, -half, 0.0, 0.0, 0.0, 0.9, 1.0, 2.0);
    push_vert(&mut gpu, half, h, half, 1.0, 1.0, 0.0, 0.9, 1.0, 2.0);
    push_vert(&mut gpu, half, h, -half, 1.0, 0.0, 0.0, 0.9, 1.0, 2.0);
    push_vert(&mut gpu, -half, h, -half, 0.0, 0.0, 0.0, 0.9, 1.0, 2.0);
    push_vert(&mut gpu, -half, h, half, 0.0, 1.0, 0.0, 0.9, 1.0, 2.0);
    push_vert(&mut gpu, half, h, half, 1.0, 1.0, 0.0, 0.9, 1.0, 2.0);

    let lights = vec![
        DynamicLight3d { pos: [0.0, 1.0, 0.0], color: [0.18, 1.0, 0.35], radius: 8.5, flicker_phase: 0.0 },
        DynamicLight3d { pos: [-6.5, 2.2, -6.5], color: [1.0, 0.42, 0.14], radius: 9.0, flicker_phase: 1.4 },
        DynamicLight3d { pos: [6.5, 2.2, -6.5], color: [0.25, 0.62, 1.0], radius: 9.0, flicker_phase: 2.8 },
        DynamicLight3d { pos: [0.0, 2.4, 7.0], color: [1.0, 0.78, 0.35], radius: 8.0, flicker_phase: 4.1 },
    ];
    let vertex_count = gpu.len() / VERTEX_STRIDE_FLOATS;
    Doom3dMap {
        map_name: "HANGAR_3D".to_string(),
        vertices: gpu,
        vertex_count,
        lights,
        walls,
        floor_tris,
        spawn_pos: [0.0, 1.35, 8.5],
        spawn_yaw: -std::f32::consts::FRAC_PI_2,
        available_maps: vec!["HANGAR_3D".to_string()],
        sector_count: 2,
        linedef_count: 12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_3d_map_from_synthetic_wad_and_procedural_fallback() {
        let proc_map = build_procedural_hangar_map();
        assert!(proc_map.vertex_count >= 60);
        assert_eq!(proc_map.vertices.len(), proc_map.vertex_count * VERTEX_STRIDE_FLOATS);
        assert_eq!(proc_map.lights.len(), 4);
        assert!(proc_map.floor_height_at(0.0, 0.0).is_some());

        // WAD synthétique avec une salle carrée E1M1 + 1 spawn + 1 torche rouge
        let mut verts = Vec::new();
        for &(x, y) in &[(-128i16, -128i16), (128, -128), (128, 128), (-128, 128)] {
            verts.extend_from_slice(&x.to_le_bytes());
            verts.extend_from_slice(&y.to_le_bytes());
        }
        let mut linedefs = Vec::new();
        for i in 0u16..4 {
            let v1 = i;
            let v2 = (i + 1) % 4;
            linedefs.extend_from_slice(&v1.to_le_bytes());
            linedefs.extend_from_slice(&v2.to_le_bytes());
            linedefs.extend_from_slice(&1u16.to_le_bytes()); // blocking
            linedefs.extend_from_slice(&0u16.to_le_bytes()); // special
            linedefs.extend_from_slice(&0u16.to_le_bytes()); // tag
            linedefs.extend_from_slice(&0u16.to_le_bytes()); // right sidedef 0
            linedefs.extend_from_slice(&0xFFFFu16.to_le_bytes()); // no left
        }
        let mut sidedefs = Vec::new();
        sidedefs.extend_from_slice(&0i16.to_le_bytes());
        sidedefs.extend_from_slice(&0i16.to_le_bytes());
        sidedefs.extend_from_slice(b"STARTAN2");
        sidedefs.extend_from_slice(b"STARTAN2");
        sidedefs.extend_from_slice(b"STARTAN2");
        sidedefs.extend_from_slice(&0u16.to_le_bytes());

        let mut sectors = Vec::new();
        sectors.extend_from_slice(&0i16.to_le_bytes());
        sectors.extend_from_slice(&128i16.to_le_bytes());
        sectors.extend_from_slice(b"NUKAGE1\0");
        sectors.extend_from_slice(b"F_SKY1\0\0");
        sectors.extend_from_slice(&192i16.to_le_bytes());
        sectors.extend_from_slice(&0i16.to_le_bytes());
        sectors.extend_from_slice(&0i16.to_le_bytes());

        let mut things = Vec::new();
        // Player 1 start (type 1)
        things.extend_from_slice(&0i16.to_le_bytes());
        things.extend_from_slice(&0i16.to_le_bytes());
        things.extend_from_slice(&90i16.to_le_bytes());
        things.extend_from_slice(&1i16.to_le_bytes());
        things.extend_from_slice(&7i16.to_le_bytes());
        // Red torch (type 46)
        things.extend_from_slice(&64i16.to_le_bytes());
        things.extend_from_slice(&64i16.to_le_bytes());
        things.extend_from_slice(&0i16.to_le_bytes());
        things.extend_from_slice(&46i16.to_le_bytes());
        things.extend_from_slice(&7i16.to_le_bytes());

        // Assemble IWAD
        let lumps: [(&str, &[u8]); 6] = [
            ("E1M1", &[]),
            ("THINGS", &things),
            ("LINEDEFS", &linedefs),
            ("SIDEDEFS", &sidedefs),
            ("VERTEXES", &verts),
            ("SECTORS", &sectors),
        ];
        let mut wad = Vec::new();
        wad.extend_from_slice(b"IWAD");
        wad.extend_from_slice(&(lumps.len() as u32).to_le_bytes());
        wad.extend_from_slice(&0u32.to_le_bytes()); // placeholder dir_off
        let mut meta = Vec::new();
        for (name, data) in &lumps {
            let off = wad.len() as u32;
            wad.extend_from_slice(data);
            meta.push((name, off, data.len() as u32));
        }
        let dir_off = wad.len() as u32;
        wad[8..12].copy_from_slice(&dir_off.to_le_bytes());
        for (name, off, sz) in meta {
            wad.extend_from_slice(&off.to_le_bytes());
            wad.extend_from_slice(&sz.to_le_bytes());
            let mut n8 = [0u8; 8];
            let nb = name.as_bytes();
            n8[..nb.len()].copy_from_slice(nb);
            wad.extend_from_slice(&n8);
        }

        let path = std::env::temp_dir().join("gaia_test_wad_map_3d.wad");
        std::fs::write(&path, &wad).unwrap();
        let map = load_wad_3d_map(&path, Some("E1M1"), &HashMap::new()).expect("parsed E1M1");
        assert_eq!(map.map_name, "E1M1");
        assert_eq!(map.sector_count, 1);
        assert_eq!(map.linedef_count, 4);
        assert!(map.vertex_count >= 36); // 4 walls (24) + floor (6) + ceil (6)
        assert_eq!(map.lights.len(), 1);
        assert!(map.floor_height_at(0.0, 0.0).is_some());
        let _ = std::fs::remove_file(&path);
    }
}

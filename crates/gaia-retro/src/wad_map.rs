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
    pub special: u16,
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
    pub is_door: bool,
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

fn floor_height_at_tris(floor_tris: &[FloorTri], x: f32, z: f32) -> Option<f32> {
    let p = (x, z);
    for ft in floor_tris {
        let a = (ft.ax, ft.az);
        let b = (ft.bx, ft.bz);
        let c = (ft.cx, ft.cz);
        if point_in_tri(p, a, b, c) || point_in_tri(p, a, c, b) {
            return Some(ft.y);
        }
    }
    None
}

impl Doom3dMap {
    /// Retourne la hauteur de sol du secteur sous `(x, z)` si couvert par un triangle de sol.
    pub fn floor_height_at(&self, x: f32, z: f32) -> Option<f32> {
        floor_height_at_tris(&self.floor_tris, x, z)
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
    // Hash déterministe dans les couches murs/fallback (6..94) sans écraser les logos M_DOOM (1..4).
    let mut h: u32 = 2166136261;
    for b in name.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    (6 + (h % 88)) as f32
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

fn pts_close(a: (f32, f32), b: (f32, f32)) -> bool {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    dx * dx + dy * dy < 1e-10
}

fn signed_area2(pts: &[(f32, f32)]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut area2 = 0.0f32;
    for i in 0..n {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % n];
        area2 += x1 * y2 - x2 * y1;
    }
    area2
}

fn clean_loop(pts: &mut Vec<(f32, f32)>) {
    let mut changed = true;
    while changed && pts.len() >= 3 {
        changed = false;
        let mut dedup: Vec<(f32, f32)> = Vec::with_capacity(pts.len());
        for &p in pts.iter() {
            if dedup.last().is_none_or(|&prev| (p.0 - prev.0).powi(2) + (p.1 - prev.1).powi(2) >= 1e-8) {
                dedup.push(p);
            }
        }
        while dedup.len() >= 2
            && (dedup[0].0 - dedup[dedup.len() - 1].0).powi(2)
                + (dedup[0].1 - dedup[dedup.len() - 1].1).powi(2)
                < 1e-8
        {
            dedup.pop();
            changed = true;
        }
        if dedup.len() != pts.len() {
            *pts = dedup;
            changed = true;
            continue;
        }
        let n = pts.len();
        let mut keep = Vec::with_capacity(n);
        for i in 0..n {
            let a = pts[(i + n - 1) % n];
            let b = pts[i];
            let c = pts[(i + 1) % n];
            let v1x = b.0 - a.0;
            let v1y = b.1 - a.1;
            let v2x = c.0 - b.0;
            let v2y = c.1 - b.1;
            let cross = (v1x * v2y - v1y * v2x).abs();
            let l1 = (v1x * v1x + v1y * v1y).sqrt();
            let l2 = (v2x * v2x + v2y * v2y).sqrt();
            let dot = v1x * v2x + v1y * v2y;
            if cross < 1e-6 * l1 * l2 && dot > 0.0 {
                changed = true;
            } else {
                keep.push(b);
            }
        }
        *pts = keep;
    }
}

fn extract_sector_loops(raw_edges: &[(usize, usize)], verts: &[WadVertex]) -> Vec<Vec<(f32, f32)>> {
    // Annule les arêtes opposées identiques (a, b) et (b, a) internes à un même secteur.
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(raw_edges.len());
    for &(a, b) in raw_edges {
        if a == b {
            continue;
        }
        if let Some(pos) = edges.iter().position(|&(ea, eb)| ea == b && eb == a) {
            edges.swap_remove(pos);
        } else {
            edges.push((a, b));
        }
    }
    if edges.len() < 3 {
        return Vec::new();
    }

    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let first_v = edges[start].0;
        let mut prev_v = first_v;
        let mut cur_v = edges[start].1;
        let mut loop_v = vec![first_v, cur_v];
        let mut closed = false;

        for _ in 0..=edges.len() {
            if cur_v == first_v {
                loop_v.pop();
                closed = true;
                break;
            }
            let candidates: Vec<usize> = edges
                .iter()
                .enumerate()
                .filter(|(i, e)| !used[*i] && e.0 == cur_v)
                .map(|(i, _)| i)
                .collect();
            if candidates.is_empty() {
                break;
            }
            let pick = if candidates.len() == 1 {
                candidates[0]
            } else {
                let (Some(vp), Some(vc)) = (verts.get(prev_v), verts.get(cur_v)) else {
                    break;
                };
                let ang_in = (vp.y - vc.y).atan2(vp.x - vc.x);
                let mut best_i = candidates[0];
                let mut best_ang = f32::INFINITY;
                for ci in candidates {
                    if let Some(vn) = verts.get(edges[ci].1) {
                        let ang_out = (vn.y - vc.y).atan2(vn.x - vc.x);
                        let sweep = (ang_in - ang_out).rem_euclid(std::f32::consts::TAU);
                        if sweep < best_ang {
                            best_ang = sweep;
                            best_i = ci;
                        }
                    }
                }
                best_i
            };
            used[pick] = true;
            prev_v = cur_v;
            cur_v = edges[pick].1;
            if cur_v == first_v {
                closed = true;
                break;
            }
            loop_v.push(cur_v);
        }

        if closed && loop_v.len() >= 3 {
            let mut pts: Vec<(f32, f32)> = loop_v
                .iter()
                .filter_map(|&vi| verts.get(vi).map(|v| (v.x, v.y)))
                .collect();
            clean_loop(&mut pts);
            if pts.len() >= 3 && signed_area2(&pts).abs() >= 1e-6 {
                loops.push(pts);
            }
        }
    }
    loops
}

fn point_in_polygon(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let crosses = (yi > p.1) != (yj > p.1);
        if crosses {
            let x_inter = (xj - xi) * (p.1 - yi) / (yj - yi) + xi;
            if p.0 < x_inter {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn loop_test_point(inner: &[(f32, f32)], outer: &[(f32, f32)]) -> (f32, f32) {
    for &p in inner {
        if !outer.iter().any(|&op| pts_close(p, op)) {
            return p;
        }
    }
    let a = inner[0];
    let b = inner[1 % inner.len()];
    ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5)
}

/// Raccorde un trou (CW) dans un polygone externe (CCW) via l'algorithme de pont d'Eberly.
fn bridge_hole_into_outer(outer: Vec<(f32, f32)>, hole: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    let (m_idx, &m) = match hole
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
    {
        Some(v) => v,
        None => return outer,
    };

    let n = outer.len();
    let mut best_ix = f32::INFINITY;
    let mut best_edge = 0usize;
    let mut hit_vertex: Option<usize> = None;

    for i in 0..n {
        let a = outer[i];
        let b = outer[(i + 1) % n];
        // Ignore arêtes strictement à gauche de M
        if a.0 < m.0 - 1e-6 && b.0 < m.0 - 1e-6 {
            continue;
        }
        if (a.1 - b.1).abs() < 1e-6 {
            if (a.1 - m.1).abs() < 1e-6 {
                let (v_idx, v) = if a.0 <= b.0 { (i, a) } else { ((i + 1) % n, b) };
                if v.0 >= m.0 - 1e-6 && v.0 < best_ix {
                    best_ix = v.0;
                    best_edge = i;
                    hit_vertex = Some(v_idx);
                }
            }
            continue;
        }
        let crosses = (a.1 <= m.1 && b.1 >= m.1) || (b.1 <= m.1 && a.1 >= m.1);
        if !crosses {
            continue;
        }
        let t = (m.1 - a.1) / (b.1 - a.1);
        let ix = a.0 + t * (b.0 - a.0);
        if ix >= m.0 - 1e-6 && ix < best_ix {
            best_ix = ix;
            best_edge = i;
            if pts_close((ix, m.1), a) {
                hit_vertex = Some(i);
            } else if pts_close((ix, m.1), b) {
                hit_vertex = Some((i + 1) % n);
            } else {
                hit_vertex = None;
            }
        }
    }

    if !best_ix.is_finite() {
        return outer;
    }

    let p_idx = if let Some(vi) = hit_vertex {
        vi
    } else {
        let a_idx = best_edge;
        let b_idx = (best_edge + 1) % n;
        let r_idx = if outer[a_idx].0 >= outer[b_idx].0 { a_idx } else { b_idx };
        let r = outer[r_idx];
        let inter = (best_ix, m.1);

        let mut best_reflex: Option<usize> = None;
        let mut best_tan = f32::INFINITY;
        let mut best_dist2 = f32::INFINITY;
        for i in 0..n {
            if i == r_idx {
                continue;
            }
            let prev = outer[(i + n - 1) % n];
            let v = outer[i];
            let next = outer[(i + 1) % n];
            if pts_close(v, m) {
                continue;
            }
            // Sommet réflexe dans un polygone CCW : produit vectoriel <= 0
            let cross = (v.0 - prev.0) * (next.1 - v.1) - (v.1 - prev.1) * (next.0 - v.0);
            if cross > 1e-6 {
                continue;
            }
            if point_in_tri(v, m, inter, r) || point_in_tri(v, m, r, inter) {
                let dx = (v.0 - m.0).abs().max(1e-6);
                let dy = (v.1 - m.1).abs();
                let tan = dy / dx;
                let d2 = (v.0 - m.0) * (v.0 - m.0) + (v.1 - m.1) * (v.1 - m.1);
                if tan < best_tan - 1e-6 || ((tan - best_tan).abs() <= 1e-6 && d2 < best_dist2) {
                    best_tan = tan;
                    best_dist2 = d2;
                    best_reflex = Some(i);
                }
            }
        }
        best_reflex.unwrap_or(r_idx)
    };

    let mut merged = Vec::with_capacity(outer.len() + hole.len() + 2);
    merged.extend_from_slice(&outer[..=p_idx]);
    merged.extend_from_slice(&hole[m_idx..]);
    merged.extend_from_slice(&hole[..=m_idx]);
    merged.extend_from_slice(&outer[p_idx..]);
    merged
}

type Pt2 = (f32, f32);
type Tri2 = (Pt2, Pt2, Pt2);

struct OuterWithHoles {
    orig_idx: usize,
    poly: Vec<Pt2>,
    holes: Vec<Vec<Pt2>>,
}

fn triangulate_sector_loops(loops: Vec<Vec<Pt2>>) -> Vec<Tri2> {
    if loops.is_empty() {
        return Vec::new();
    }
    let m = loops.len();
    let areas: Vec<f32> = loops.iter().map(|l| signed_area2(l).abs()).collect();
    let mut depths = vec![0usize; m];
    for i in 0..m {
        let mut d = 0usize;
        for j in 0..m {
            if i == j {
                continue;
            }
            let tp = loop_test_point(&loops[i], &loops[j]);
            if point_in_polygon(tp, &loops[j]) {
                d += 1;
            }
        }
        depths[i] = d;
    }

    let mut outers: Vec<OuterWithHoles> = Vec::new();
    for i in 0..m {
        if depths[i].is_multiple_of(2) {
            let mut poly = loops[i].clone();
            if signed_area2(&poly) < 0.0 {
                poly.reverse();
            }
            outers.push(OuterWithHoles {
                orig_idx: i,
                poly,
                holes: Vec::new(),
            });
        }
    }

    for i in 0..m {
        if !depths[i].is_multiple_of(2) {
            let mut best_outer: Option<usize> = None;
            let mut best_area = f32::INFINITY;
            for (oi, outer_item) in outers.iter().enumerate() {
                if depths[outer_item.orig_idx] >= depths[i] {
                    continue;
                }
                let tp = loop_test_point(&loops[i], &outer_item.poly);
                if point_in_polygon(tp, &outer_item.poly) && areas[outer_item.orig_idx] < best_area {
                    best_area = areas[outer_item.orig_idx];
                    best_outer = Some(oi);
                }
            }
            if let Some(oi) = best_outer {
                let mut hole = loops[i].clone();
                if signed_area2(&hole) > 0.0 {
                    hole.reverse();
                }
                outers[oi].holes.push(hole);
            }
        }
    }

    let mut out_tris = Vec::new();
    for item in outers {
        let mut outer = item.poly;
        let mut holes = item.holes;
        holes.sort_by(|a, b| {
            let max_a = a.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
            let max_b = b.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
            max_b.total_cmp(&max_a)
        });
        for hole in holes {
            outer = bridge_hole_into_outer(outer, hole);
        }
        let tris = triangulate_polygon(&outer);
        for (a, b, c) in tris {
            let pa = outer[a];
            let pb = outer[b];
            let pc = outer[c];
            let cross = (pb.0 - pa.0) * (pc.1 - pa.1) - (pb.1 - pa.1) * (pc.0 - pa.0);
            if cross.abs() > 1e-6 {
                out_tris.push((pa, pb, pc));
            }
        }
    }
    out_tris
}

/// Triangule une boucle 2D de sommets de secteur (ear-clipping robuste avec support des ponts de trous).
fn triangulate_polygon(pts: &[(f32, f32)]) -> Vec<(usize, usize, usize)> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![(0, 1, 2)];
    }

    let area2 = signed_area2(pts);
    let mut idx: Vec<usize> = if area2 >= 0.0 {
        (0..n).collect()
    } else {
        (0..n).rev().collect()
    };

    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = n * 6;
    let mut allow_collinear = false;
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
            if (!allow_collinear && cross <= 1e-6) || (allow_collinear && cross < -1e-6) {
                continue;
            }
            let mut inside = false;
            if cross > 1e-6 {
                for &other in &idx {
                    if other == a || other == b || other == c {
                        continue;
                    }
                    let po = pts[other];
                    if pts_close(po, pa) || pts_close(po, pb) || pts_close(po, pc) {
                        continue;
                    }
                    if point_in_tri(po, pa, pb, pc) {
                        inside = true;
                        break;
                    }
                }
            }
            if !inside {
                if cross > 1e-6 {
                    tris.push((a, b, c));
                }
                idx.remove(i);
                clipped = true;
                allow_collinear = false;
                break;
            }
        }
        if !clipped {
            if !allow_collinear {
                allow_collinear = true;
            } else {
                break;
            }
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
                special: u16::from_le_bytes([c[6], c[7]]),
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

        // Ignore les linedefs auto-référencés (même secteur des deux côtés) pour la triangulation des sols.
        if right_sd.map(|s| s.sector) != left_sd.map(|s| s.sector) {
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
                        is_door: false,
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
                    let is_door = matches!(ld.special, 1 | 26 | 27 | 28 | 31 | 32 | 33 | 34 | 117 | 118)
                        || (rsec.ceil_h - rsec.floor_h).abs() <= 0.1
                        || (lsec.ceil_h - lsec.floor_h).abs() <= 0.1;
                    walls.push(CollisionWall {
                        x1: p1.x,
                        z1: p1.y,
                        x2: p2.x,
                        z2: p2.y,
                        blocking: impassable || diff > 24.0 * DOOM_SCALE,
                        floor_diff: diff,
                        is_door,
                    });
                }
            }
            _ => {}
        }
    }

    // Sols & Plafonds par secteur (annulation doublons, boucles à virage serré, trous Eberly + ear-clipping)
    let mut floor_tris = Vec::with_capacity(sectors.len() * 4);
    for (sec_idx, sec) in sectors.iter().enumerate() {
        let edges = &sector_edges[sec_idx];
        if edges.len() < 3 {
            continue;
        }
        let loops = extract_sector_loops(edges, verts);
        if loops.is_empty() {
            continue;
        }
        let floor_layer = resolve_layer(&sec.floor_tex, name_to_layer);
        let ceil_layer = resolve_layer(&sec.ceil_tex, name_to_layer);
        let floor_flags = if is_liquid_flat(&sec.floor_tex) { 1.0 } else { 0.0 };
        let ceil_flags = if is_sky_flat(&sec.ceil_tex) { 2.0 } else { 0.0 };

        for (pa, pb, pc) in triangulate_sector_loops(loops) {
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

    // Spawn joueur (Thing type 1) + Lumières dynamiques GZDoom à la vraie hauteur du secteur sous (x, z)
    let fallback_floor_y = sectors.first().map(|s| s.floor_h).unwrap_or(0.0);
    let mut spawn_pos = [0.0f32, fallback_floor_y + 41.0 * DOOM_SCALE, 0.0];
    let mut spawn_yaw = 0.0f32;
    let mut lights = Vec::new();
    for (ti, c) in things_raw.as_chunks::<10>().0.iter().enumerate() {
        let tx = i16::from_le_bytes([c[0], c[1]]) as f32 * DOOM_SCALE;
        let tz = -(i16::from_le_bytes([c[2], c[3]]) as f32 * DOOM_SCALE);
        let angle_deg = i16::from_le_bytes([c[4], c[5]]) as f32;
        let kind = i16::from_le_bytes([c[6], c[7]]);
        if kind == 1 {
            let floor_y = floor_height_at_tris(&floor_tris, tx, tz).unwrap_or(fallback_floor_y);
            spawn_pos = [tx, floor_y + 41.0 * DOOM_SCALE, tz];
            spawn_yaw = angle_deg.to_radians();
        } else if let Some((color, radius)) = thing_dynamic_light(kind) {
            if lights.len() < 64 {
                let floor_y = floor_height_at_tris(&floor_tris, tx, tz).unwrap_or(fallback_floor_y);
                lights.push(DynamicLight3d {
                    pos: [tx, floor_y + 1.4, tz],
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
        walls.push(CollisionWall { x1, z1, x2, z2, blocking: true, floor_diff: 999.0, is_door: false });
    }
    // 2 piliers centraux
    for px in [-4.5f32, 4.5f32] {
        let s = 1.2f32;
        let pc = [(px - s, -s), (px + s, -s), (px + s, s), (px - s, s)];
        for i in 0..4 {
            let (x1, z1) = pc[i];
            let (x2, z2) = pc[(i + 1) % 4];
            push_wall_quad(&mut gpu, x2, z2, x1, z1, 0.0, h, 0.0, 1.0, 2.0, 0.0, 2.0, 0.82, 1.0, 0.0);
            walls.push(CollisionWall { x1, z1, x2, z2, blocking: true, floor_diff: 999.0, is_door: false });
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

    fn make_test_sector(floor_h: f32, ceil_h: f32) -> WadSector {
        WadSector {
            floor_h,
            ceil_h,
            floor_tex: "FLOOR4_8".to_string(),
            ceil_tex: "CEIL3_5".to_string(),
            light: 0.8,
            special: 0,
        }
    }

    fn make_test_sidedef(sector: usize) -> WadSidedef {
        WadSidedef {
            x_off: 0.0,
            y_off: 0.0,
            upper_tex: "STARTAN2".to_string(),
            lower_tex: "STARTAN2".to_string(),
            mid_tex: "STARTAN2".to_string(),
            sector,
        }
    }

    #[test]
    fn concave_l_shape_sector_triangulates_without_filling_notch() {
        let verts = vec![
            WadVertex { x: 0.0, y: 0.0 },
            WadVertex { x: 4.0, y: 0.0 },
            WadVertex { x: 4.0, y: 1.5 },
            WadVertex { x: 1.5, y: 1.5 },
            WadVertex { x: 1.5, y: 4.0 },
            WadVertex { x: 0.0, y: 4.0 },
        ];
        let sectors = vec![make_test_sector(0.5, 4.0)];
        let sidedefs = vec![make_test_sidedef(0)];
        let linedefs: Vec<WadLinedef> = (0..6)
            .map(|i| WadLinedef {
                v1: i,
                v2: (i + 1) % 6,
                flags: 1,
                special: 0,
                right_side: Some(0),
                left_side: None,
            })
            .collect();

        let map = build_mesh_from_parsed(
            "LSHAPE".to_string(),
            vec!["LSHAPE".to_string()],
            &verts,
            &sectors,
            &sidedefs,
            &linedefs,
            &[],
            &HashMap::new(),
        )
        .expect("L shape map");
        assert_eq!(map.floor_height_at(0.75, 0.75), Some(0.5));
        assert_eq!(map.floor_height_at(0.75, 3.0), Some(0.5));
        assert_eq!(map.floor_height_at(3.0, 0.75), Some(0.5));
        assert_eq!(map.floor_height_at(3.0, 3.0), None);
    }

    #[test]
    fn room_with_pillar_hole_preserves_area_and_excludes_center() {
        let verts = vec![
            // Outer 4x4 around origin
            WadVertex { x: -2.0, y: -2.0 },
            WadVertex { x: 2.0, y: -2.0 },
            WadVertex { x: 2.0, y: 2.0 },
            WadVertex { x: -2.0, y: 2.0 },
            // Inner 1x1 pillar hole
            WadVertex { x: -0.5, y: -0.5 },
            WadVertex { x: -0.5, y: 0.5 },
            WadVertex { x: 0.5, y: 0.5 },
            WadVertex { x: 0.5, y: -0.5 },
        ];
        let sectors = vec![make_test_sector(0.0, 4.0)];
        let sidedefs = vec![make_test_sidedef(0)];
        let mut linedefs: Vec<WadLinedef> = (0..4)
            .map(|i| WadLinedef {
                v1: i,
                v2: (i + 1) % 4,
                flags: 1,
                special: 0,
                right_side: Some(0),
                left_side: None,
            })
            .collect();
        for i in 0..4 {
            linedefs.push(WadLinedef {
                v1: 4 + i,
                v2: 4 + (i + 1) % 4,
                flags: 1,
                special: 0,
                right_side: Some(0),
                left_side: None,
            });
        }

        let map = build_mesh_from_parsed(
            "PILLAR".to_string(),
            vec!["PILLAR".to_string()],
            &verts,
            &sectors,
            &sidedefs,
            &linedefs,
            &[],
            &HashMap::new(),
        )
        .expect("pillar map");

        assert_eq!(map.floor_height_at(0.0, 0.0), None);
        assert_eq!(map.floor_height_at(1.2, 0.0), Some(0.0));
        assert_eq!(map.floor_height_at(-1.2, 1.2), Some(0.0));
        assert_eq!(map.floor_height_at(0.0, -1.2), Some(0.0));

        let total_area: f32 = map
            .floor_tris
            .iter()
            .map(|t| {
                0.5 * ((t.bx - t.ax) * (t.cz - t.az) - (t.bz - t.az) * (t.cx - t.ax)).abs()
            })
            .sum();
        assert!((total_area - 15.0).abs() < 1e-2, "expected area 15.0, got {}", total_area);
    }

    #[test]
    fn self_referencing_linedef_and_elevated_spawn_height_work() {
        let verts = vec![
            // Sector 0 (floor 0) at x in [-4, 0]
            WadVertex { x: -4.0, y: -2.0 },
            WadVertex { x: 0.0, y: -2.0 },
            WadVertex { x: 0.0, y: 2.0 },
            WadVertex { x: -4.0, y: 2.0 },
            // Sector 1 (floor 64 * DOOM_SCALE = 2.0) at x in [0, 4]
            WadVertex { x: 4.0, y: -2.0 },
            WadVertex { x: 4.0, y: 2.0 },
        ];
        let elevated_y = 64.0 * DOOM_SCALE;
        let sectors = vec![make_test_sector(0.0, 6.0), make_test_sector(elevated_y, 6.0)];
        let sidedefs = vec![make_test_sidedef(0), make_test_sidedef(1)];
        let linedefs = vec![
            // Sector 0 outer
            WadLinedef { v1: 0, v2: 1, flags: 1, special: 0, right_side: Some(0), left_side: None },
            WadLinedef { v1: 2, v2: 3, flags: 1, special: 0, right_side: Some(0), left_side: None },
            WadLinedef { v1: 3, v2: 0, flags: 1, special: 0, right_side: Some(0), left_side: None },
            // Shared edge (right=0, left=1)
            WadLinedef { v1: 1, v2: 2, flags: 4, special: 0, right_side: Some(0), left_side: Some(1) },
            // Sector 1 outer
            WadLinedef { v1: 1, v2: 4, flags: 1, special: 0, right_side: Some(1), left_side: None },
            WadLinedef { v1: 4, v2: 5, flags: 1, special: 0, right_side: Some(1), left_side: None },
            WadLinedef { v1: 5, v2: 2, flags: 1, special: 0, right_side: Some(1), left_side: None },
            // Self-referencing linedef inside sector 1 (both sides sector 1)
            WadLinedef { v1: 1, v2: 5, flags: 4, special: 0, right_side: Some(1), left_side: Some(1) },
        ];
        // Player 1 spawn inside elevated sector 1 at doom (64, 0) -> world (2.0, 0.0)
        let mut things = Vec::new();
        things.extend_from_slice(&64i16.to_le_bytes());
        things.extend_from_slice(&0i16.to_le_bytes());
        things.extend_from_slice(&0i16.to_le_bytes());
        things.extend_from_slice(&1i16.to_le_bytes());
        things.extend_from_slice(&7i16.to_le_bytes());

        let map = build_mesh_from_parsed(
            "ELEV".to_string(),
            vec!["ELEV".to_string()],
            &verts,
            &sectors,
            &sidedefs,
            &linedefs,
            &things,
            &HashMap::new(),
        )
        .expect("elevated map");
        assert_eq!(map.floor_height_at(2.0, 0.0), Some(elevated_y));
        let expected_eye = elevated_y + 41.0 * DOOM_SCALE;
        assert!(
            (map.spawn_pos[1] - expected_eye).abs() < 1e-3,
            "expected spawn y {}, got {}",
            expected_eye,
            map.spawn_pos[1]
        );
        // Fallback hash layer must never hit M_DOOM logo slots 1..4
        let l = resolve_layer("NONEXISTENT_TEX_XYZ", &HashMap::new()) as u32;
        assert!((6..94).contains(&l), "fallback layer {} out of safe range", l);
    }
}

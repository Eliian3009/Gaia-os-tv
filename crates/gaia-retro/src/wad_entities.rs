//! GAIA-TV OS — Entités 3D & Billboards procéduraux pour GAIA-GZDoom (`wad_entities.rs`, Étape 5).
//! Parse le lump `THINGS` depuis un IWAD/PWAD sans toucher `wad_map.rs`,
//! classifie les objets Doom/Freedoom (torches, barils, ennemis, soins, munitions, armures, armes, clés, décors),
//! et génère des quads billboards face caméra triés back-to-front (0 allocation par frame après warmup).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// 10 floats par sommet billboard GPU : `[x, y, z, u, v, r, g, b, kind_f, phase]`.
pub const BILLBOARD_STRIDE_FLOATS: usize = 10;

/// Échelle unités Doom -> mètres 3D (alignée sur `wad_map::DOOM_SCALE`).
pub const DOOM_SCALE: f32 = 1.0 / 32.0;

/// Plafond d'entités 3D rendues pour garantir 60 FPS sur PowerVR SGX.
pub const MAX_ENTITIES: usize = 256;

/// Distance maximale de rendu des billboards (en mètres).
pub const MAX_BILLBOARD_DIST: f32 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    Torch,
    Barrel,
    Enemy,
    PickupHealth,
    PickupAmmo,
    PickupArmor,
    PickupWeapon,
    PickupKey,
    Decor,
}

impl EntityKind {
    /// Identifiant numérique passé au fragment shader `doom_3d_sprite.frag.glsl` (`0.0..=6.0`).
    #[inline]
    pub fn shader_kind_id(self) -> f32 {
        match self {
            Self::Torch => 0.0,
            Self::Barrel => 1.0,
            Self::Enemy => 2.0,
            Self::PickupHealth => 3.0,
            Self::PickupAmmo | Self::PickupWeapon => 4.0,
            Self::PickupArmor | Self::PickupKey => 5.0,
            Self::Decor => 6.0,
        }
    }

    #[inline]
    pub fn is_pickup(self) -> bool {
        matches!(
            self,
            Self::PickupHealth
                | Self::PickupAmmo
                | Self::PickupArmor
                | Self::PickupWeapon
                | Self::PickupKey
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Doom3dEntity {
    pub pos: [f32; 3],
    pub width: f32,
    pub height: f32,
    pub color: [f32; 3],
    pub kind: EntityKind,
    pub phase: f32,
    pub collected: bool,
    pub hp: i32,
    pub hit_flash: f32,
}

impl Doom3dEntity {
    #[inline]
    pub fn initial_hp(kind: EntityKind) -> i32 {
        match kind {
            EntityKind::Enemy => 30,
            EntityKind::Barrel => 20,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitscanResult {
    pub hit_idx: usize,
    pub kind: EntityKind,
    pub destroyed: bool,
    pub splash_kills: u32,
}

/// Classifie un Thing ID Doom / Freedoom en `(kind, largeur_m, hauteur_m, couleur_rgb)`.
/// Exclut les spawns joueur (`1..=4`, `11`) et les destinations de téléportation (`14`).
pub fn classify_doom_thing(thing_id: i16) -> Option<(EntityKind, f32, f32, [f32; 3])> {
    match thing_id {
        // Spawns & marqueurs invisibles
        1..=4 | 11 | 14 => None,

        // Torches & lampes
        44 | 55 => Some((EntityKind::Torch, 0.52, 1.75, [0.22, 0.62, 1.0])), // Blue torch
        45 | 56 => Some((EntityKind::Torch, 0.52, 1.75, [0.18, 0.96, 0.36])), // Green torch
        46 | 57 => Some((EntityKind::Torch, 0.52, 1.75, [1.0, 0.28, 0.14])),  // Red torch
        34 | 35 => Some((EntityKind::Torch, 0.42, 0.95, [1.0, 0.72, 0.26])),  // Candle / Candelabra
        2028 => Some((EntityKind::Torch, 0.48, 1.55, [1.0, 0.88, 0.52])),     // Floor lamp

        // Barils explosifs Nukage
        2035 => Some((EntityKind::Barrel, 0.65, 1.05, [0.22, 0.92, 0.30])),

        // Ennemis classiques Doom / Freedoom
        3004 => Some((EntityKind::Enemy, 1.02, 1.70, [0.68, 0.62, 0.50])), // Zombieman
        9 => Some((EntityKind::Enemy, 1.05, 1.72, [0.78, 0.32, 0.26])),    // Shotgun Guy
        65 => Some((EntityKind::Enemy, 1.12, 1.78, [0.85, 0.22, 0.20])),   // Chaingunner
        3001 => Some((EntityKind::Enemy, 1.12, 1.75, [0.62, 0.36, 0.20])), // Imp
        3002 | 58 => Some((EntityKind::Enemy, 1.25, 1.65, [0.92, 0.34, 0.44])), // Demon / Spectre
        3006 => Some((EntityKind::Enemy, 0.95, 1.25, [1.0, 0.58, 0.20])),  // Lost Soul
        3005 => Some((EntityKind::Enemy, 1.38, 1.58, [0.95, 0.24, 0.18])), // Cacodemon
        3003 => Some((EntityKind::Enemy, 1.35, 2.05, [0.82, 0.28, 0.22])), // Baron of Hell
        69 => Some((EntityKind::Enemy, 1.30, 2.00, [0.72, 0.58, 0.34])),   // Hell Knight
        64 | 66 | 67 | 68 | 70 | 71 | 72 | 84 => {
            Some((EntityKind::Enemy, 1.48, 2.10, [0.88, 0.36, 0.24]))
        }

        // Soins & bonus santé
        2011..=2014 | 2022..=2026 => {
            Some((EntityKind::PickupHealth, 0.62, 0.56, [0.96, 0.98, 1.0]))
        }

        // Munitions
        2007..=2010 | 2046..=2049 | 17 => {
            Some((EntityKind::PickupAmmo, 0.66, 0.50, [0.94, 0.76, 0.26]))
        }

        // Armures
        2015 | 2018 => Some((EntityKind::PickupArmor, 0.70, 0.64, [0.22, 0.88, 0.44])),
        2019 => Some((EntityKind::PickupArmor, 0.74, 0.68, [0.28, 0.62, 1.0])),

        // Armes
        2001..=2006 | 82 => Some((EntityKind::PickupWeapon, 0.90, 0.50, [0.84, 0.88, 0.94])),

        // Clés
        5 | 40 => Some((EntityKind::PickupKey, 0.48, 0.52, [0.22, 0.66, 1.0])), // Blue
        6 | 39 => Some((EntityKind::PickupKey, 0.48, 0.52, [1.0, 0.86, 0.20])), // Yellow
        13 | 38 => Some((EntityKind::PickupKey, 0.48, 0.52, [1.0, 0.24, 0.20])), // Red

        // Colonnes & décors
        30..=33 | 36..=37 | 41..=43 | 47..=54 | 73..=81 | 85..=86 => {
            Some((EntityKind::Decor, 0.70, 1.90, [0.64, 0.68, 0.72]))
        }

        _ => None,
    }
}

/// Parse le lump `THINGS` brut (10 octets par entrée LE) avec repli sûr sur entrées tronquées.
pub fn parse_things_lump_bytes(
    things_raw: &[u8],
    floor_fn: impl Fn(f32, f32) -> f32,
) -> Vec<Doom3dEntity> {
    let mut out = Vec::new();
    for (i, chunk) in things_raw.as_chunks::<10>().0.iter().enumerate() {
        if out.len() >= MAX_ENTITIES {
            break;
        }
        let kind_id = i16::from_le_bytes([chunk[6], chunk[7]]);
        let Some((kind, width, height, color)) = classify_doom_thing(kind_id) else {
            continue;
        };
        let tx = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 * DOOM_SCALE;
        let tz = -(i16::from_le_bytes([chunk[2], chunk[3]]) as f32 * DOOM_SCALE);
        let floor_y = floor_fn(tx, tz);
        let base_y = if kind.is_pickup() {
            floor_y + 0.08
        } else {
            floor_y
        };
        out.push(Doom3dEntity {
            pos: [tx, base_y, tz],
            width,
            height,
            color,
            kind,
            phase: (i as f32) * 1.13,
            collected: false,
            hp: Doom3dEntity::initial_hp(kind),
            hit_flash: 0.0,
        });
    }
    out
}

fn read_str8(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).to_uppercase()
}

/// Lit le lump `THINGS` d'une carte précise (`E1M1`, `MAP01`, ...) depuis un IWAD/PWAD.
pub fn load_wad_entities_for_map(
    wad_path: &Path,
    map_name: &str,
    floor_fn: impl Fn(f32, f32) -> f32,
) -> Result<Vec<Doom3dEntity>, String> {
    let mut file = File::open(wad_path).map_err(|e| format!("open WAD: {}", e))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("stat WAD: {}", e))?
        .len();
    if file_len < 12 {
        return Err("WAD trop court".to_string());
    }
    let mut hdr = [0u8; 12];
    file.read_exact(&mut hdr)
        .map_err(|e| format!("read header: {}", e))?;
    if &hdr[0..4] != b"IWAD" && &hdr[0..4] != b"PWAD" {
        return Err("Signature IWAD/PWAD invalide".to_string());
    }
    let num_lumps = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    let dir_off = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]) as u64;
    if num_lumps > 65_536 || dir_off.saturating_add((num_lumps as u64) * 16) > file_len {
        return Err("Répertoire WAD hors bornes".to_string());
    }
    file.seek(SeekFrom::Start(dir_off))
        .map_err(|e| format!("seek dir: {}", e))?;
    let mut dir = vec![0u8; num_lumps * 16];
    file.read_exact(&mut dir)
        .map_err(|e| format!("read dir: {}", e))?;

    let target = map_name.to_uppercase();
    let mut found_map = false;
    for entry in dir.as_chunks::<16>().0 {
        let name = read_str8(&entry[8..16]);
        if !found_map {
            if name == target {
                found_map = true;
            }
            continue;
        }
        if name == "THINGS" {
            let lump_off = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]) as u64;
            let lump_sz = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]) as usize;
            if lump_sz > 4 * 1024 * 1024 || lump_off.saturating_add(lump_sz as u64) > file_len {
                return Err("Lump THINGS hors bornes".to_string());
            }
            file.seek(SeekFrom::Start(lump_off))
                .map_err(|e| format!("seek THINGS: {}", e))?;
            let mut raw = vec![0u8; lump_sz];
            file.read_exact(&mut raw)
                .map_err(|e| format!("read THINGS: {}", e))?;
            return Ok(parse_things_lump_bytes(&raw, floor_fn));
        }
        // Si on rencontre un autre marqueur de carte ou un lump non-carte trop tôt, arrêter.
        if !matches!(
            name.as_str(),
            "LINEDEFS" | "SIDEDEFS" | "VERTEXES" | "SEGS" | "SSECTORS" | "NODES" | "SECTORS"
        ) {
            break;
        }
    }
    Err(format!("Lump THINGS introuvable pour '{}'", target))
}

/// 10 entités procédurales pour l'arène `HANGAR_3D` de repli (4 torches, 2 barils, 3 pickups, 1 gardien).
pub fn build_procedural_hangar_entities() -> Vec<Doom3dEntity> {
    let mk = |pos, width, height, color, kind: EntityKind, phase| Doom3dEntity {
        pos,
        width,
        height,
        color,
        kind,
        phase,
        collected: false,
        hp: Doom3dEntity::initial_hp(kind),
        hit_flash: 0.0,
    };
    vec![
        // 4 torches aux coins
        mk([-6.5, 0.0, -6.5], 0.56, 1.95, [1.0, 0.34, 0.14], EntityKind::Torch, 0.0),
        mk([6.5, 0.0, -6.5], 0.56, 1.95, [0.22, 0.64, 1.0], EntityKind::Torch, 1.3),
        mk([-6.5, 0.0, 6.5], 0.56, 1.95, [1.0, 0.72, 0.24], EntityKind::Torch, 2.6),
        mk([6.5, 0.0, 6.5], 0.56, 1.95, [0.20, 0.96, 0.38], EntityKind::Torch, 3.9),
        // 2 barils nukage près du bassin central
        mk([-3.8, 0.0, -0.8], 0.68, 1.08, [0.22, 0.94, 0.30], EntityKind::Barrel, 0.5),
        mk([3.8, 0.0, 0.9], 0.68, 1.08, [0.22, 0.94, 0.30], EntityKind::Barrel, 1.9),
        // 3 pickups (medkit, munitions, clé bleue)
        mk([-2.4, 0.08, 4.6], 0.64, 0.58, [0.96, 0.98, 1.0], EntityKind::PickupHealth, 0.2),
        mk([2.4, 0.08, 4.6], 0.68, 0.52, [0.94, 0.78, 0.26], EntityKind::PickupAmmo, 1.4),
        mk([0.0, 0.08, -4.8], 0.52, 0.56, [0.22, 0.68, 1.0], EntityKind::PickupKey, 2.7),
        // 1 ennemi gardien au fond de la salle
        mk([0.0, 0.0, -7.8], 1.35, 2.05, [0.92, 0.26, 0.20], EntityKind::Enemy, 0.8),
    ]
}

/// Tire un rayon hitscan horizontal dans l'axe de visée `cam_yaw`.
/// Touche l'ennemi ou baril le plus proche ; un baril détruit déclenche un splash de 40 dégâts (<= 4,2 m).
pub fn fire_hitscan_3d(
    entities: &mut [Doom3dEntity],
    cam_pos: [f32; 3],
    cam_yaw: f32,
    damage: i32,
) -> Option<HitscanResult> {
    let fx = cam_yaw.cos();
    let fz = cam_yaw.sin();
    let mut best: Option<(f32, usize)> = None;

    for (i, e) in entities.iter().enumerate() {
        if e.collected || !matches!(e.kind, EntityKind::Enemy | EntityKind::Barrel) {
            continue;
        }
        let dx = e.pos[0] - cam_pos[0];
        let dz = e.pos[2] - cam_pos[2];
        let fwd = dx * fx + dz * fz;
        if !(0.2..=28.0).contains(&fwd) {
            continue;
        }
        let lat = (-dx * fz + dz * fx).abs();
        if lat <= e.width * 0.55 && best.is_none_or(|(bd, _)| fwd < bd) {
            best = Some((fwd, i));
        }
    }

    let (_, hit_idx) = best?;
    let hit_kind = entities[hit_idx].kind;
    entities[hit_idx].hp -= damage;
    entities[hit_idx].hit_flash = 1.0;

    let mut destroyed = false;
    let mut splash_kills = 0u32;
    if entities[hit_idx].hp <= 0 {
        entities[hit_idx].collected = true;
        destroyed = true;
        if hit_kind == EntityKind::Barrel {
            // Réaction en chaîne bornée (file locale, max 16 explosions).
            let mut queue = vec![entities[hit_idx].pos];
            let mut blasts = 0usize;
            while let Some(origin) = queue.pop() {
                if blasts >= 16 {
                    break;
                }
                blasts += 1;
                for other in entities.iter_mut() {
                    if other.collected || !matches!(other.kind, EntityKind::Enemy | EntityKind::Barrel) {
                        continue;
                    }
                    let dx = other.pos[0] - origin[0];
                    let dz = other.pos[2] - origin[2];
                    if dx * dx + dz * dz <= 4.2 * 4.2 {
                        other.hp -= 40;
                        other.hit_flash = 1.0;
                        if other.hp <= 0 {
                            other.collected = true;
                            if other.kind == EntityKind::Enemy {
                                splash_kills = splash_kills.saturating_add(1);
                            } else {
                                queue.push(other.pos);
                            }
                        }
                    }
                }
            }
        }
    }

    Some(HitscanResult {
        hit_idx,
        kind: hit_kind,
        destroyed,
        splash_kills,
    })
}

/// Fait décroître l'éclair blanc d'impact `hit_flash` sur chaque entité active.
pub fn step_entity_feedback(entities: &mut [Doom3dEntity], dt: f32) {
    let decay = dt.max(0.0) * 5.0;
    for e in entities.iter_mut() {
        if e.hit_flash > 0.0 {
            e.hit_flash = (e.hit_flash - decay).max(0.0);
        }
    }
}

/// Construit les quads billboards cylindriques triés back-to-front dans des tampons réutilisés.
/// Retourne le nombre de sommets écrits dans `out_verts`.
pub fn build_billboard_vertices(
    entities: &[Doom3dEntity],
    cam_pos: [f32; 3],
    cam_yaw: f32,
    time: f32,
    out_verts: &mut Vec<f32>,
    order_buf: &mut Vec<(f32, usize)>,
) -> usize {
    out_verts.clear();
    order_buf.clear();

    let max_d2 = MAX_BILLBOARD_DIST * MAX_BILLBOARD_DIST;
    for (i, e) in entities.iter().enumerate() {
        if e.collected {
            continue;
        }
        let dx = e.pos[0] - cam_pos[0];
        let dz = e.pos[2] - cam_pos[2];
        let d2 = dx * dx + dz * dz;
        if d2 <= max_d2 {
            order_buf.push((d2, i));
        }
    }
    if order_buf.is_empty() {
        return 0;
    }

    // Tri back-to-front (distance décroissante) pour alpha blending sans discard.
    order_buf.sort_by(|a, b| b.0.total_cmp(&a.0));

    // Vecteur droite perpendiculaire à la direction caméra horizontale.
    let rx = -cam_yaw.sin();
    let rz = cam_yaw.cos();

    out_verts.reserve(order_buf.len() * 6 * BILLBOARD_STRIDE_FLOATS);
    for &(_, idx) in order_buf.iter() {
        let e = &entities[idx];
        let hw = e.width * 0.5;
        let bob = if e.kind.is_pickup() {
            (time * 3.2 + e.phase).sin() * 0.06
        } else {
            0.0
        };
        let x0 = e.pos[0] - rx * hw;
        let z0 = e.pos[2] - rz * hw;
        let x1 = e.pos[0] + rx * hw;
        let z1 = e.pos[2] + rz * hw;
        let y0 = e.pos[1] + bob;
        let y1 = y0 + e.height;
        let kind_f = e.kind.shader_kind_id();
        let hf = e.hit_flash.clamp(0.0, 1.0);
        let r = e.color[0] + (1.0 - e.color[0]) * hf;
        let g = e.color[1] + (0.92 - e.color[1]) * hf;
        let b = e.color[2] + (0.78 - e.color[2]) * hf;
        let ph = e.phase;

        // Triangle 1
        out_verts.extend_from_slice(&[x0, y0, z0, 0.0, 0.0, r, g, b, kind_f, ph]);
        out_verts.extend_from_slice(&[x1, y0, z1, 1.0, 0.0, r, g, b, kind_f, ph]);
        out_verts.extend_from_slice(&[x1, y1, z1, 1.0, 1.0, r, g, b, kind_f, ph]);
        // Triangle 2
        out_verts.extend_from_slice(&[x0, y0, z0, 0.0, 0.0, r, g, b, kind_f, ph]);
        out_verts.extend_from_slice(&[x1, y1, z1, 1.0, 1.0, r, g, b, kind_f, ph]);
        out_verts.extend_from_slice(&[x0, y1, z0, 0.0, 1.0, r, g, b, kind_f, ph]);
    }
    order_buf.len() * 6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_standard_doom_things_and_skips_spawns() {
        assert!(classify_doom_thing(1).is_none());
        assert!(classify_doom_thing(11).is_none());
        assert!(classify_doom_thing(14).is_none());
        assert_eq!(classify_doom_thing(46).unwrap().0, EntityKind::Torch);
        assert_eq!(classify_doom_thing(2035).unwrap().0, EntityKind::Barrel);
        assert_eq!(classify_doom_thing(3001).unwrap().0, EntityKind::Enemy);
        assert_eq!(classify_doom_thing(2012).unwrap().0, EntityKind::PickupHealth);
        assert_eq!(classify_doom_thing(2007).unwrap().0, EntityKind::PickupAmmo);
        assert_eq!(classify_doom_thing(2018).unwrap().0, EntityKind::PickupArmor);
        assert_eq!(classify_doom_thing(2001).unwrap().0, EntityKind::PickupWeapon);
        assert_eq!(classify_doom_thing(5).unwrap().0, EntityKind::PickupKey);
        assert_eq!(classify_doom_thing(48).unwrap().0, EntityKind::Decor);
        assert!(EntityKind::PickupHealth.is_pickup());
        assert!(!EntityKind::Barrel.is_pickup());
    }

    #[test]
    fn parses_things_lump_from_synthetic_iwad_and_rejects_truncated() {
        let mut things = Vec::new();
        // Player start (ignored)
        for v in [0i16, 0, 90, 1, 7] {
            things.extend_from_slice(&v.to_le_bytes());
        }
        // Red torch (46)
        for v in [64i16, 128, 0, 46, 7] {
            things.extend_from_slice(&v.to_le_bytes());
        }
        // Barrel (2035)
        for v in [-64i16, 0, 0, 2035, 7] {
            things.extend_from_slice(&v.to_le_bytes());
        }
        // Imp (3001)
        for v in [32i16, -32, 0, 3001, 7] {
            things.extend_from_slice(&v.to_le_bytes());
        }

        let lumps: [(&str, &[u8]); 2] = [("E1M1", &[]), ("THINGS", &things)];
        let mut wad = Vec::new();
        wad.extend_from_slice(b"IWAD");
        wad.extend_from_slice(&(lumps.len() as u32).to_le_bytes());
        wad.extend_from_slice(&0u32.to_le_bytes());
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
            n8[..name.len()].copy_from_slice(name.as_bytes());
            wad.extend_from_slice(&n8);
        }

        let path = std::env::temp_dir().join("gaia_test_wad_entities.wad");
        std::fs::write(&path, &wad).expect("write test wad");
        let parsed = load_wad_entities_for_map(&path, "E1M1", |_, _| 0.5).expect("load entities");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].kind, EntityKind::Torch);
        assert!((parsed[0].pos[0] - 2.0).abs() < 1e-3);
        assert!((parsed[0].pos[1] - 0.5).abs() < 1e-3);
        assert_eq!(parsed[1].kind, EntityKind::Barrel);
        assert_eq!(parsed[2].kind, EntityKind::Enemy);

        // Truncated WAD must return Err cleanly
        std::fs::write(&path, b"IWAD\x01\x00").expect("write trunc");
        assert!(load_wad_entities_for_map(&path, "E1M1", |_, _| 0.0).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn billboard_builder_sorts_back_to_front_skips_collected_and_far() {
        let mut entities = build_procedural_hangar_entities();
        assert_eq!(entities.len(), 10);
        entities[0].collected = true; // skip
        entities.push(Doom3dEntity {
            pos: [100.0, 0.0, 100.0], // too far
            width: 1.0,
            height: 1.0,
            color: [1.0, 0.0, 0.0],
            kind: EntityKind::Enemy,
            phase: 0.0,
            collected: false,
            hp: 30,
            hit_flash: 0.0,
        });

        let mut verts = Vec::new();
        let mut order = Vec::new();
        let vcount = build_billboard_vertices(&entities, [0.0, 1.3, 8.5], -std::f32::consts::FRAC_PI_2, 1.25, &mut verts, &mut order);
        assert_eq!(vcount, 9 * 6);
        assert_eq!(verts.len(), vcount * BILLBOARD_STRIDE_FLOATS);
        // Verify strictly descending distance order
        for w in order.windows(2) {
            assert!(w[0].0 >= w[1].0);
        }
    }

    #[test]
    fn hitscan_hits_nearest_enemy_misses_off_axis_and_barrel_splashes() {
        let mut ents = vec![
            Doom3dEntity {
                pos: [6.0, 0.0, 0.0],
                width: 1.0,
                height: 1.8,
                color: [1.0, 0.2, 0.2],
                kind: EntityKind::Enemy,
                phase: 0.0,
                collected: false,
                hp: 30,
                hit_flash: 0.0,
            },
            Doom3dEntity {
                pos: [6.0, 0.0, 5.0], // off-axis
                width: 1.0,
                height: 1.8,
                color: [1.0, 0.2, 0.2],
                kind: EntityKind::Enemy,
                phase: 0.0,
                collected: false,
                hp: 30,
                hit_flash: 0.0,
            },
            Doom3dEntity {
                pos: [12.0, 0.0, 0.0],
                width: 0.7,
                height: 1.0,
                color: [0.2, 0.9, 0.3],
                kind: EntityKind::Barrel,
                phase: 0.0,
                collected: false,
                hp: 20,
                hit_flash: 0.0,
            },
            Doom3dEntity {
                pos: [14.0, 0.0, 0.8], // near barrel (splash radius 4.2m)
                width: 1.0,
                height: 1.8,
                color: [1.0, 0.2, 0.2],
                kind: EntityKind::Enemy,
                phase: 0.0,
                collected: false,
                hp: 30,
                hit_flash: 0.0,
            },
        ];

        // Misses when aiming sideways
        assert!(fire_hitscan_3d(&mut ents, [0.0, 1.3, 0.0], std::f32::consts::FRAC_PI_2, 15).is_none());

        // Hits nearest enemy along +X (yaw = 0)
        let r1 = fire_hitscan_3d(&mut ents, [0.0, 1.3, 0.0], 0.0, 15).expect("hit enemy");
        assert_eq!(r1.hit_idx, 0);
        assert!(!r1.destroyed);
        assert!(ents[0].hit_flash > 0.9);
        step_entity_feedback(&mut ents, 0.1);
        assert!(ents[0].hit_flash < 0.6);

        // Second shot destroys enemy 0
        let r2 = fire_hitscan_3d(&mut ents, [0.0, 1.3, 0.0], 0.0, 15).expect("kill enemy");
        assert!(r2.destroyed);
        assert!(ents[0].collected);

        // Third shot explodes barrel 2 and splash-kills enemy 3
        let r3 = fire_hitscan_3d(&mut ents, [0.0, 1.3, 0.0], 0.0, 20).expect("explode barrel");
        assert_eq!(r3.hit_idx, 2);
        assert_eq!(r3.kind, EntityKind::Barrel);
        assert!(r3.destroyed);
        assert_eq!(r3.splash_kills, 1);
        assert!(ents[3].collected);
        assert!(!ents[1].collected); // off-axis untouched
    }
}

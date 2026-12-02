//! Personnalisation des tuiles HomeGrid (masquer, renommer, réordonner) + teintes The Stage.

use crate::bento_layout::{BentoTile, Dir, Rect, BENTO_TILES};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

pub const DOCK_SLOTS: [usize; 6] = [0, 1, 2, 5, 6, 7];

#[derive(Clone, Debug)]
pub struct TilePrefs {
    pub titles: [Option<String>; 8],
    pub hidden: [bool; 8],
    pub dock_order: [usize; 6],
}

impl Default for TilePrefs {
    fn default() -> Self {
        Self {
            titles: Default::default(),
            hidden: [false; 8],
            dock_order: DOCK_SLOTS,
        }
    }
}

static PREFS: OnceLock<Mutex<TilePrefs>> = OnceLock::new();
static PREFS_VERSION: AtomicU64 = AtomicU64::new(1);

fn prefs_path() -> &'static str {
    if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/tile_prefs.txt"
    } else {
        "tile_prefs.txt"
    }
}

pub fn version() -> u64 {
    PREFS_VERSION.load(Ordering::Relaxed)
}

fn bump_version() {
    PREFS_VERSION.fetch_add(1, Ordering::Relaxed);
}

fn parse_prefs(raw: &str) -> TilePrefs {
    let mut p = TilePrefs::default();
    for line in raw.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("order=") {
            let nums: Vec<usize> = rest.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if nums.len() == 6 && DOCK_SLOTS.iter().all(|s| nums.contains(s)) {
                p.dock_order.copy_from_slice(&nums);
            }
        } else if let Some(rest) = line.strip_prefix("tile=") {
            let parts: Vec<&str> = rest.splitn(3, '|').collect();
            if parts.len() == 3 {
                if let Ok(idx) = parts[0].trim().parse::<usize>() {
                    if idx < 8 {
                        p.hidden[idx] = parts[1].trim() == "1";
                        let t = parts[2].trim();
                        p.titles[idx] = if t.is_empty() { None } else { Some(t.to_string()) };
                    }
                }
            }
        }
    }
    if p.hidden.iter().all(|&h| h) {
        p.hidden[0] = false;
    }
    p
}

fn serialize_prefs(p: &TilePrefs) -> String {
    let mut out = format!(
        "order={},{},{},{},{},{}\n",
        p.dock_order[0], p.dock_order[1], p.dock_order[2],
        p.dock_order[3], p.dock_order[4], p.dock_order[5]
    );
    for i in 0..8 {
        let h = if p.hidden[i] { 1 } else { 0 };
        let t = p.titles[i].as_deref().unwrap_or("").replace(['\n', '\r', '|'], " ");
        out.push_str(&format!("tile={}|{}|{}\n", i, h, t));
    }
    out
}

fn with_prefs<R>(f: impl FnOnce(&mut TilePrefs) -> R) -> R {
    let lock = PREFS.get_or_init(|| {
        let loaded = std::fs::read_to_string(prefs_path())
            .map(|s| parse_prefs(&s))
            .unwrap_or_default();
        Mutex::new(loaded)
    });
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

fn save_locked(p: &TilePrefs) {
    let _ = std::fs::write(prefs_path(), serialize_prefs(p));
    bump_version();
}

pub fn is_hidden(tile_idx: usize) -> bool {
    if tile_idx >= 8 { return false; }
    with_prefs(|p| p.hidden[tile_idx])
}

pub fn effective_title(tile_idx: usize, fallback: &str) -> String {
    if tile_idx >= 8 { return fallback.to_string(); }
    with_prefs(|p| p.titles[tile_idx].clone().unwrap_or_else(|| fallback.to_string()))
}

/// Retourne le rectangle écran (coordonnées 1920x1080) effectif de `tile_idx` après réordonnancement du dock.
pub fn effective_rect(tile_idx: usize) -> Rect {
    if tile_idx >= BENTO_TILES.len() {
        return BENTO_TILES[0].rect;
    }
    if !DOCK_SLOTS.contains(&tile_idx) {
        return BENTO_TILES[tile_idx].rect;
    }
    let slot_tile_idx = with_prefs(|p| {
        p.dock_order
            .iter()
            .position(|&id| id == tile_idx)
            .map(|pos| DOCK_SLOTS[pos])
            .unwrap_or(tile_idx)
    });
    BENTO_TILES[slot_tile_idx].rect
}

pub fn set_tile_title(tile_idx: usize, title: &str) -> bool {
    if tile_idx >= 8 { return false; }
    with_prefs(|p| {
        let clean = title.trim();
        p.titles[tile_idx] = if clean.is_empty() {
            None
        } else {
            Some(clean.chars().take(24).collect())
        };
        save_locked(p);
    });
    true
}

pub fn set_tile_hidden(tile_idx: usize, hidden: bool) -> bool {
    if tile_idx >= 8 { return false; }
    with_prefs(|p| {
        if hidden && p.hidden.iter().enumerate().filter(|&(i, &h)| i != tile_idx && !h).count() == 0 {
            return false; // Garder au moins une tuile visible
        }
        p.hidden[tile_idx] = hidden;
        save_locked(p);
        true
    })
}

pub fn move_dock_tile(tile_idx: usize, delta: i32) -> bool {
    if !DOCK_SLOTS.contains(&tile_idx) { return false; }
    with_prefs(|p| {
        if let Some(pos) = p.dock_order.iter().position(|&id| id == tile_idx) {
            let new_pos = (pos as i32 + delta).clamp(0, 5) as usize;
            if new_pos != pos {
                p.dock_order.swap(pos, new_pos);
                save_locked(p);
                return true;
            }
        }
        false
    })
}

pub fn reset_all() {
    with_prefs(|p| {
        *p = TilePrefs::default();
        save_locked(p);
    });
}

pub fn first_visible_tile() -> usize {
    with_prefs(|p| (0..8).find(|&i| !p.hidden[i]).unwrap_or(0))
}

pub fn to_json() -> String {
    with_prefs(|p| {
        let items: Vec<String> = (0..8)
            .map(|i| {
                let def = BENTO_TILES[i].title;
                let cur = p.titles[i].as_deref().unwrap_or(def).replace('"', "'");
                let dock_pos = p.dock_order.iter().position(|&id| id == i).map(|v| v as i32).unwrap_or(-1);
                format!(
                    "{{\"id\":{},\"default_title\":\"{}\",\"title\":\"{}\",\"hidden\":{},\"dock_pos\":{}}}",
                    i, def, cur, p.hidden[i], dock_pos
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    })
}

/// Navigation Bento tenant compte des tuiles masquées et de l'ordre personnalisé du dock.
pub fn navigate_bento_custom(current: usize, dir: Dir) -> usize {
    let cur = effective_rect(current.min(BENTO_TILES.len() - 1));
    let (cx, cy) = (cur.cx(), cur.cy());
    let (dx_dir, dy_dir) = match dir {
        Dir::Up    => ( 0.0, -1.0),
        Dir::Down  => ( 0.0,  1.0),
        Dir::Left  => (-1.0,  0.0),
        Dir::Right => ( 1.0,  0.0),
    };

    let mut best_idx = current;
    let mut best_score = f32::MAX;

    for i in 0..BENTO_TILES.len() {
        if i == current || is_hidden(i) { continue; }
        let r = effective_rect(i);
        let vx = r.cx() - cx;
        let vy = r.cy() - cy;
        let along = vx * dx_dir + vy * dy_dir;
        if along <= 20.0 { continue; }
        if matches!(dir, Dir::Up) && cur.y <= 110.0 && r.y <= 110.0 {
            continue;
        }
        let perp = (vx * dy_dir - vy * dx_dir).abs();
        let score = along + perp * 2.4;
        if score < best_score {
            best_score = score;
            best_idx = i;
        }
    }
    best_idx
}

/// Couleur d'accent dynamique "The Stage" selon la tuile focusée.
pub fn stage_color(tile_idx: usize) -> [f32; 3] {
    match tile_idx {
        0 => [0.95, 0.34, 0.44], // Vidéos : Rouge Cinéma
        1 => [0.25, 0.90, 0.58], // Jeux : Émeraude Arcade
        2 => [0.26, 0.80, 0.98], // Sources TV : Cyan Électrique
        3 => [0.46, 0.62, 0.98], // Calendrier : Indigo Royal
        4 => [0.35, 0.84, 0.98], // Météo : Azur Ciel
        5 => [0.74, 0.48, 0.98], // GAIA Modules : Améthyste
        6 => [0.92, 0.74, 0.38], // Paramètres : Or Chaleureux
        7 => [0.98, 0.56, 0.28], // Apps & Store : Corail
        _ => [0.92, 0.74, 0.38],
    }
}

pub fn default_tile(idx: usize) -> &'static BentoTile {
    &BENTO_TILES[idx.min(BENTO_TILES.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_serialize_roundtrip() {
        let mut p = TilePrefs::default();
        p.titles[0] = Some("Cinéma".to_string());
        p.hidden[2] = true;
        p.dock_order = [1, 0, 2, 5, 6, 7];
        let raw = serialize_prefs(&p);
        let parsed = parse_prefs(&raw);
        assert_eq!(parsed.titles[0].as_deref(), Some("Cinéma"));
        assert!(parsed.hidden[2]);
        assert_eq!(parsed.dock_order, [1, 0, 2, 5, 6, 7]);
    }

    #[test]
    fn test_stage_colors_valid_range() {
        for i in 0..8 {
            let c = stage_color(i);
            assert!(c.iter().all(|&v| (0.0..=1.0).contains(&v)));
        }
    }
}

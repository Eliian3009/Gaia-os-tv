//! Damier plein écran 5x4 = 20 Gros Cubes — Proportions 16/9 (STEP_X=4.60, STEP_Z=3.40, 13 686 sommets)

pub const GRID_COLS: usize = 5;
pub const GRID_ROWS: usize = 4;
pub const GRID_COUNT: usize = GRID_COLS * GRID_ROWS;
pub const STEP_X: f32 = 4.65;
pub const STEP_Z: f32 = 3.15;

pub const MAT_GRID_FLOOR: f32 = 30.0;
pub const MAT_GRID_GLASS: f32 = 31.0;
pub const MAT_GRID_FRAME: f32 = 32.0;
pub const MAT_STELE_BASE: f32 = 33.0;

#[derive(Clone, Copy)]
pub enum GridAction {
    AndroidApp(&'static str),
    InternalWad(&'static str, &'static str),
    TvInput(&'static str),
    GaiaTool(&'static str),
}

pub struct AppEntry {
    pub title: &'static str,
    pub category: &'static str,
    pub action: GridAction,
}

pub const APPS: [AppEntry; GRID_COUNT] = [
    AppEntry { title: "Netflix",        category: "STREAMING",    action: GridAction::AndroidApp("com.netflix.ninja,netflix") },
    AppEntry { title: "SmartTube",      category: "STREAMING",    action: GridAction::AndroidApp("org.smarttube.stable,com.teamsmart.videomanager.tv,com.liskovsoft.smarttubetv.beta,com.liskovsoft.smarttubetv,com.google.android.youtube.tv,smarttube") },
    AppEntry { title: "Prime Video",    category: "STREAMING",    action: GridAction::AndroidApp("com.amazon.amazonvideo.livingroom,com.amazon.avod,prime") },
    AppEntry { title: "Disney+",        category: "STREAMING",    action: GridAction::AndroidApp("com.disney.disneyplus,disney") },
    AppEntry { title: "Plex",           category: "STREAMING",    action: GridAction::AndroidApp("com.plexapp.android,plex") },

    AppEntry { title: "DOOM (1993)",    category: "WAD RETRO",    action: GridAction::InternalWad("/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD", "E1M1") },
    AppEntry { title: "DOOM II",        category: "WAD RETRO",    action: GridAction::InternalWad("/data/data/org.gaiatv.gaia/files/wads/DOOM2.WAD", "MAP01") },
    AppEntry { title: "Plutonia",       category: "WAD RETRO",    action: GridAction::InternalWad("/data/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD", "MAP01") },
    AppEntry { title: "TNT Evilution",  category: "WAD RETRO",    action: GridAction::InternalWad("/data/data/org.gaiatv.gaia/files/wads/TNT.WAD", "MAP01") },
    AppEntry { title: "GTA (1997)",     category: "PS1 RETRO",    action: GridAction::AndroidApp("com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta1") },

    AppEntry { title: "Spotify",        category: "MEDIA AUDIO",  action: GridAction::AndroidApp("com.spotify.tv.android,com.spotify.music,spotify") },
    AppEntry { title: "VLC",            category: "MEDIA VIDEO",  action: GridAction::AndroidApp("org.videolan.vlc,vlc") },
    AppEntry { title: "Kodi",           category: "MEDIA HUB",    action: GridAction::AndroidApp("org.xbmc.kodi,tv.stremio.one,kodi") },
    AppEntry { title: "HDMI 1",         category: "ENTREE TV",    action: GridAction::TvInput("HDMI1") },
    AppEntry { title: "GTA 2 (1999)",   category: "PS1 RETRO",    action: GridAction::AndroidApp("com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta2") },

    AppEntry { title: "HDMI 3 eARC",    category: "ENTREE TV",    action: GridAction::TvInput("HDMI3") },
    AppEntry { title: "Coffre 11 Go",   category: "VAULT 11GO",   action: GridAction::GaiaTool("vault_media") },
    AppEntry { title: "Reseau Wi-Fi",   category: "SECOND ECRAN", action: GridAction::GaiaTool("net_monitor") },
    AppEntry { title: "Telemetrie SoC", category: "REALTEK",      action: GridAction::GaiaTool("telemetry_soc") },
    AppEntry { title: "Parametres TV",  category: "ANDROID TV",   action: GridAction::AndroidApp("com.android.tv.settings") },
];

pub struct AppGridState {
    pub col: usize,
    pub row: usize,
    pub stick_pan_x: f32,
    pub stick_pan_z: f32,
}

impl Default for AppGridState {
    fn default() -> Self {
        Self { col: 2, row: 1, stick_pan_x: 0.0, stick_pan_z: 0.0 }
    }
}

impl AppGridState {
    #[inline]
    pub fn current_app_idx(&self) -> usize {
        self.row * GRID_COLS + self.col
    }

    #[inline]
    pub fn current_world_coords(&self) -> (f32, f32) {
        ((self.col as f32 - 2.0) * STEP_X, (self.row as f32 - 1.5) * STEP_Z)
    }

    pub fn move_selection(&mut self, dcol: i32, drow: i32) -> bool {
        let nc = (self.col as i32 + dcol).clamp(0, (GRID_COLS - 1) as i32) as usize;
        let nr = (self.row as i32 + drow).clamp(0, (GRID_ROWS - 1) as i32) as usize;
        let changed = nc != self.col || nr != self.row;
        self.col = nc;
        self.row = nr;
        self.stick_pan_x = ((self.col as f32 - 2.0) * 0.09).clamp(-0.24, 0.24);
        self.stick_pan_z = ((self.row as f32 - 1.5) * 0.07).clamp(-0.14, 0.14);
        changed
    }
}

#[inline]
fn push_quad(v: &mut Vec<f32>, p0: (f32, f32, f32), p1: (f32, f32, f32), p2: (f32, f32, f32), p3: (f32, f32, f32), mat: f32) {
    for &p in &[p0, p1, p2, p0, p2, p3] {
        v.extend_from_slice(&[p.0, p.1, p.2, mat]);
    }
}

fn push_box(v: &mut Vec<f32>, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, mat: f32) {
    push_quad(v, (x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0), mat);
    push_quad(v, (x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1), mat);
    push_quad(v, (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), mat);
    push_quad(v, (x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0), mat);
    push_quad(v, (x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0), mat);
    push_quad(v, (x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1), mat);
}

/// Relief 2.5D agrandi (3 boîtes extrudées entre Y=0.81 et Y=0.94) adapté aux gros cubes 2.64 x 2.24
fn push_official_logo_25d_mesh(v: &mut Vec<f32>, app_id: usize, cx: f32, cz: f32, mat: f32) {
    match app_id {
        0 => {
            push_box(v, cx - 0.50, 0.81, cz - 0.56, cx - 0.26, 0.89, cz + 0.56, mat);
            push_box(v, cx + 0.26, 0.81, cz - 0.56, cx + 0.50, 0.89, cz + 0.56, mat);
            push_box(v, cx - 0.28, 0.83, cz - 0.50, cx + 0.28, 0.94, cz + 0.50, mat);
        }
        1 => {
            push_box(v, cx - 0.68, 0.81, cz - 0.45, cx + 0.68, 0.88, cz + 0.45, mat);
            push_box(v, cx - 0.26, 0.88, cz - 0.29, cx + 0.08, 0.94, cz + 0.29, mat);
            push_box(v, cx + 0.08, 0.88, cz - 0.16, cx + 0.36, 0.94, cz + 0.16, mat);
        }
        2 => {
            push_box(v, cx - 0.54, 0.81, cz - 0.50, cx + 0.54, 0.88, cz + 0.03, mat);
            push_box(v, cx - 0.58, 0.81, cz + 0.16, cx + 0.44, 0.92, cz + 0.46, mat);
            push_box(v, cx + 0.32, 0.81, cz + 0.06, cx + 0.62, 0.94, cz + 0.48, mat);
        }
        3 => {
            push_box(v, cx - 0.62, 0.81, cz - 0.54, cx + 0.46, 0.88, cz - 0.18, mat);
            push_box(v, cx - 0.56, 0.81, cz - 0.18, cx + 0.24, 0.92, cz + 0.54, mat);
            push_box(v, cx + 0.32, 0.81, cz - 0.12, cx + 0.66, 0.94, cz + 0.26, mat);
        }
        4 => {
            push_box(v, cx - 0.46, 0.81, cz - 0.56, cx + 0.08, 0.89, cz - 0.18, mat);
            push_box(v, cx - 0.14, 0.81, cz - 0.22, cx + 0.52, 0.94, cz + 0.22, mat);
            push_box(v, cx - 0.46, 0.81, cz + 0.18, cx + 0.08, 0.89, cz + 0.56, mat);
        }
        5..=8 => {
            push_box(v, cx - 0.68, 0.81, cz - 0.50, cx + 0.68, 0.90, cz + 0.06, mat);
            push_box(v, cx - 0.60, 0.81, cz + 0.06, cx - 0.08, 0.94, cz + 0.54, mat);
            push_box(v, cx + 0.08, 0.81, cz + 0.06, cx + 0.60, 0.94, cz + 0.54, mat);
        }
        9 => {
            // GTA (1997) Relief 2.5D : Lettres G, T, A sculptées
            push_box(v, cx - 0.54, 0.81, cz - 0.42, cx - 0.18, 0.93, cz + 0.42, mat);
            push_box(v, cx - 0.14, 0.81, cz - 0.42, cx + 0.14, 0.94, cz + 0.42, mat);
            push_box(v, cx + 0.18, 0.81, cz - 0.42, cx + 0.54, 0.93, cz + 0.42, mat);
        }
        10 => {
            push_box(v, cx - 0.58, 0.81, cz - 0.48, cx + 0.58, 0.92, cz - 0.18, mat);
            push_box(v, cx - 0.50, 0.81, cz - 0.10, cx + 0.50, 0.92, cz + 0.14, mat);
            push_box(v, cx - 0.38, 0.81, cz + 0.22, cx + 0.38, 0.92, cz + 0.48, mat);
        }
        11 => {
            push_box(v, cx - 0.60, 0.81, cz + 0.22, cx + 0.60, 0.88, cz + 0.56, mat);
            push_box(v, cx - 0.42, 0.81, cz - 0.18, cx + 0.42, 0.91, cz + 0.22, mat);
            push_box(v, cx - 0.22, 0.81, cz - 0.56, cx + 0.22, 0.94, cz - 0.18, mat);
        }
        12 => {
            push_box(v, cx - 0.30, 0.81, cz - 0.58, cx + 0.30, 0.92, cz - 0.14, mat);
            push_box(v, cx - 0.60, 0.81, cz - 0.22, cx + 0.60, 0.94, cz + 0.22, mat);
            push_box(v, cx - 0.30, 0.81, cz + 0.14, cx + 0.30, 0.92, cz + 0.58, mat);
        }
        13 | 15 => {
            push_box(v, cx - 0.68, 0.81, cz - 0.40, cx + 0.68, 0.89, cz + 0.10, mat);
            push_box(v, cx - 0.50, 0.81, cz + 0.10, cx + 0.50, 0.89, cz + 0.40, mat);
            push_box(v, cx - 0.46, 0.89, cz - 0.10, cx + 0.46, 0.94, cz + 0.08, mat);
        }
        14 => {
            // GTA 2 (1999) Relief 2.5D : Bandeau titre GTA + Colonnes romaines II
            push_box(v, cx - 0.58, 0.81, cz - 0.46, cx + 0.58, 0.89, cz - 0.05, mat);
            push_box(v, cx - 0.22, 0.81, cz + 0.06, cx - 0.05, 0.94, cz + 0.46, mat);
            push_box(v, cx + 0.05, 0.81, cz + 0.06, cx + 0.22, 0.94, cz + 0.46, mat);
        }
        _ => {
            push_box(v, cx - 0.56, 0.81, cz - 0.52, cx + 0.56, 0.88, cz + 0.52, mat);
            push_box(v, cx - 0.38, 0.88, cz - 0.36, cx + 0.38, 0.91, cz + 0.36, mat);
            push_box(v, cx - 0.20, 0.91, cz - 0.18, cx + 0.20, 0.94, cz + 0.18, mat);
        }
    }
}

/// 1 quad de sol (6 sommets) + 20 cubes * 19 boîtes * 36 sommets = 13 686 sommets exacts
pub fn build_app_grid_geometry() -> Vec<f32> {
    let mut v = Vec::with_capacity(13_686 * 4);

    // 1. Mare d'huile noire plein écran 16/9 étendu
    push_quad(&mut v, (-18.5, 0.0, -12.0), (-18.5, 0.0, 12.0), (18.5, 0.0, 12.0), (18.5, 0.0, -12.0), MAT_GRID_FLOOR);

    // Gros cubes monolithiques 16/9 : 2.64 x 2.24 x 0.96
    let rx = 1.32f32;
    let rz = 1.04f32;
    let e  = 0.056f32;
    let h_top = 0.94f32;

    for i in 0..GRID_COUNT {
        let col = i % GRID_COLS;
        let row = i / GRID_COLS;
        let cx = (col as f32 - 2.0) * STEP_X;
        let cz = (row as f32 - 1.5) * STEP_Z;
        let app_mat = 100.0 + (i as f32);

        // A. Stèle interne + Sertissage + Dalle porte-logo + Sculpture 2.5D (6 boîtes)
        push_box(&mut v, cx - 1.12, 0.06, cz - 0.87, cx + 1.12, 0.66, cz + 0.87, MAT_STELE_BASE);
        push_box(&mut v, cx - 1.16, 0.68, cz - 0.91, cx + 1.16, 0.72, cz + 0.91, MAT_GRID_FRAME);
        push_box(&mut v, cx - 1.12, 0.74, cz - 0.87, cx + 1.12, 0.79, cz + 0.87, app_mat);
        push_official_logo_25d_mesh(&mut v, i, cx, cz, app_mat);

        // B. Enveloppe de verre fumé (1 boîte)
        push_box(&mut v, cx - (rx - 0.03), 0.02, cz - (rz - 0.03), cx + (rx - 0.03), 0.67, cz + (rz - 0.03), MAT_GRID_GLASS);

        // C. Armature 12 arêtes en bronze/or (12 boîtes)
        push_box(&mut v, cx - rx, 0.0, cz - rz, cx - rx + e, h_top, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, 0.0, cz - rz, cx + rx, h_top, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, 0.0, cz + rz - e, cx - rx + e, h_top, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, 0.0, cz + rz - e, cx + rx, h_top, cz + rz, MAT_GRID_FRAME);

        push_box(&mut v, cx - rx, 0.0, cz - rz, cx + rx, e, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, 0.0, cz + rz - e, cx + rx, e, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, 0.0, cz - rz, cx - rx + e, e, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, 0.0, cz - rz, cx + rx, e, cz + rz, MAT_GRID_FRAME);

        push_box(&mut v, cx - rx, h_top - e, cz - rz, cx + rx, h_top, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, h_top - e, cz + rz - e, cx + rx, h_top, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, h_top - e, cz - rz, cx - rx + e, h_top, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, h_top - e, cz - rz, cx + rx, h_top, cz + rz, MAT_GRID_FRAME);
    }

    v
}

pub fn build_wad_map_geometry(wad_path: &str, map_name: &str) -> Option<Vec<f32>> {
    let data = std::fs::read(wad_path).ok()?;
    if data.len() < 12 { return None; }
    let num_lumps = i32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
    let dir_offset = i32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    if dir_offset + num_lumps * 16 > data.len() { return None; }

    let mut found_map = false;
    let mut linedefs: &[u8] = &[];
    let mut vertexes: &[u8] = &[];

    for i in 0..num_lumps {
        let entry = &data[dir_offset + i * 16 .. dir_offset + (i + 1) * 16];
        let filepos = i32::from_le_bytes(entry[0..4].try_into().ok()?) as usize;
        let size    = i32::from_le_bytes(entry[4..8].try_into().ok()?) as usize;
        let name    = std::str::from_utf8(&entry[8..16]).unwrap_or("").trim_end_matches('\0');

        if !found_map {
            if name.eq_ignore_ascii_case(map_name) { found_map = true; }
        } else if name == "LINEDEFS" && filepos + size <= data.len() {
            linedefs = &data[filepos .. filepos + size];
        } else if name == "VERTEXES" && filepos + size <= data.len() {
            vertexes = &data[filepos .. filepos + size];
        } else if !linedefs.is_empty() && !vertexes.is_empty() {
            break;
        }
    }

    if linedefs.is_empty() || vertexes.is_empty() { return None; }

    let num_verts = vertexes.len() / 4;
    let num_lines = (linedefs.len() / 14).min(1800);

    let mut min_x = f32::MAX; let mut max_x = f32::MIN;
    let mut min_y = f32::MAX; let mut max_y = f32::MIN;
    for i in 0..num_verts {
        let vx = i16::from_le_bytes([vertexes[i * 4], vertexes[i * 4 + 1]]) as f32;
        let vy = i16::from_le_bytes([vertexes[i * 4 + 2], vertexes[i * 4 + 3]]) as f32;
        min_x = min_x.min(vx); max_x = max_x.max(vx);
        min_y = min_y.min(vy); max_y = max_y.max(vy);
    }
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let span = (max_x - min_x).max(max_y - min_y).max(1.0);
    let scale = 20.0 / span;

    let mut out = Vec::with_capacity(6 + num_lines * 6 * 4);
    push_quad(&mut out, (-18.5, 0.0, -12.0), (-18.5, 0.0, 12.0), (18.5, 0.0, 12.0), (18.5, 0.0, -12.0), MAT_GRID_FLOOR);

    for i in 0..num_lines {
        let base = i * 14;
        let v1_idx = u16::from_le_bytes([linedefs[base], linedefs[base + 1]]) as usize;
        let v2_idx = u16::from_le_bytes([linedefs[base + 2], linedefs[base + 3]]) as usize;
        let flags  = u16::from_le_bytes([linedefs[base + 4], linedefs[base + 5]]);
        if v1_idx >= num_verts || v2_idx >= num_verts { continue; }

        let x1 = (i16::from_le_bytes([vertexes[v1_idx * 4], vertexes[v1_idx * 4 + 1]]) as f32 - cx) * scale;
        let z1 = -(i16::from_le_bytes([vertexes[v1_idx * 4 + 2], vertexes[v1_idx * 4 + 3]]) as f32 - cy) * scale;
        let x2 = (i16::from_le_bytes([vertexes[v2_idx * 4], vertexes[v2_idx * 4 + 1]]) as f32 - cx) * scale;
        let z2 = -(i16::from_le_bytes([vertexes[v2_idx * 4 + 2], vertexes[v2_idx * 4 + 3]]) as f32 - cy) * scale;

        let wall_h = if (flags & 4) != 0 { 0.45 } else { 0.95 };
        let mat = if (flags & 4) != 0 { 32.0 } else { 105.0 };
        push_quad(&mut out, (x1, 0.03, z1), (x2, 0.03, z2), (x2, wall_h, z2), (x1, wall_h, z1), mat);
    }

    Some(out)
}
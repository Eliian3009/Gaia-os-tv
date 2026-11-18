//! Damier plein écran 5x4 = 20 Cubes — Sculptures 2.5D Logos Officiels (13 686 sommets exacts)

pub const GRID_COLS: usize = 5;
pub const GRID_ROWS: usize = 4;
pub const GRID_COUNT: usize = GRID_COLS * GRID_ROWS; // 20 cubes
pub const STEP: f32 = 3.80;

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
    AppEntry { title: "Netflix",        category: "STREAMING",   action: GridAction::AndroidApp("com.netflix.ninja,netflix") },
    AppEntry { title: "SmartTube",      category: "STREAMING",   action: GridAction::AndroidApp("com.teamsmart.videomanager.tv,com.liskovsoft.smarttubetv.beta,com.liskovsoft.smarttubetv,smarttube") },
    AppEntry { title: "Prime Video",    category: "STREAMING",   action: GridAction::AndroidApp("com.amazon.amazonvideo.livingroom,com.amazon.avod,prime") },
    AppEntry { title: "Disney+",        category: "STREAMING",   action: GridAction::AndroidApp("com.disney.disneyplus,disney") },
    AppEntry { title: "Plex",           category: "STREAMING",   action: GridAction::AndroidApp("com.plexapp.android,plex") },
    AppEntry { title: "DOOM (E1M1)",    category: "WAD RETRO",   action: GridAction::InternalWad("/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD", "E1M1") },
    AppEntry { title: "DOOM II",        category: "WAD RETRO",   action: GridAction::InternalWad("/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM2.WAD", "MAP01") },
    AppEntry { title: "Plutonia",       category: "WAD RETRO",   action: GridAction::InternalWad("/sdcard/Android/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD", "MAP01") },
    AppEntry { title: "Freedoom 1",     category: "WAD RETRO",   action: GridAction::InternalWad("/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad", "E1M1") },
    AppEntry { title: "Steam Link",     category: "GAMING",      action: GridAction::AndroidApp("com.valvesoftware.steamlink,steam") },
    AppEntry { title: "Spotify",        category: "MEDIA AUDIO", action: GridAction::AndroidApp("com.spotify.tv.android,com.spotify.music,spotify") },
    AppEntry { title: "VLC",            category: "MEDIA VIDEO", action: GridAction::AndroidApp("org.videolan.vlc,vlc") },
    AppEntry { title: "Kodi",           category: "MEDIA HUB",   action: GridAction::AndroidApp("org.xbmc.kodi,tv.stremio.one,kodi") },
    AppEntry { title: "HDMI 1",         category: "ENTREE TV",   action: GridAction::TvInput("HDMI1") },
    AppEntry { title: "HDMI 2",         category: "ENTREE TV",   action: GridAction::TvInput("HDMI2") },
    AppEntry { title: "HDMI 3 eARC",    category: "ENTREE TV",   action: GridAction::TvInput("HDMI3") },
    AppEntry { title: "Coffre 11 Go",   category: "VAULT 11GO",  action: GridAction::GaiaTool("vault_media") },
    AppEntry { title: "Réseau LAN",     category: "SECOND ECRAN",action: GridAction::GaiaTool("net_monitor") },
    AppEntry { title: "Télémétrie SoC", category: "REALTEK",     action: GridAction::GaiaTool("telemetry_soc") },
    AppEntry { title: "Paramètres TV",  category: "ANDROID TV",  action: GridAction::AndroidApp("com.android.tv.settings") },
];

pub struct AppGridState {
    pub col: usize,
    pub row: usize,
    pub stick_pan_x: f32,
    pub stick_pan_z: f32,
}

impl Default for AppGridState {
    fn default() -> Self { Self { col: 2, row: 1, stick_pan_x: 0.0, stick_pan_z: 0.0 } }
}

impl AppGridState {
    pub fn current_app_idx(&self) -> usize { self.row * GRID_COLS + self.col }
    pub fn current_world_coords(&self) -> (f32, f32) {
        ((self.col as f32 - 2.0) * STEP, (self.row as f32 - 1.5) * STEP)
    }
    pub fn move_selection(&mut self, dcol: i32, drow: i32) -> bool {
        let nc = (self.col as i32 + dcol).clamp(0, (GRID_COLS - 1) as i32) as usize;
        let nr = (self.row as i32 + drow).clamp(0, (GRID_ROWS - 1) as i32) as usize;
        let changed = nc != self.col || nr != self.row;
        self.col = nc; self.row = nr;
        self.stick_pan_x = ((self.col as f32 - 2.0) * 0.08).clamp(-0.22, 0.22);
        self.stick_pan_z = ((self.row as f32 - 1.5) * 0.08).clamp(-0.16, 0.16);
        changed
    }
}

fn push_quad(v: &mut Vec<f32>, p0:(f32,f32,f32), p1:(f32,f32,f32), p2:(f32,f32,f32), p3:(f32,f32,f32), mat:f32) {
    for &p in &[p0,p1,p2,p0,p2,p3] { v.extend_from_slice(&[p.0,p.1,p.2,mat]); }
}
fn push_box(v:&mut Vec<f32>, x0:f32,y0:f32,z0:f32, x1:f32,y1:f32,z1:f32, mat:f32) {
    push_quad(v,(x0,y1,z1),(x1,y1,z1),(x1,y1,z0),(x0,y1,z0),mat);
    push_quad(v,(x0,y0,z0),(x1,y0,z0),(x1,y0,z1),(x0,y0,z1),mat);
    push_quad(v,(x0,y0,z1),(x1,y0,z1),(x1,y1,z1),(x0,y1,z1),mat);
    push_quad(v,(x1,y0,z0),(x0,y0,z0),(x0,y1,z0),(x1,y1,z0),mat);
    push_quad(v,(x0,y0,z0),(x0,y0,z1),(x0,y1,z1),(x0,y1,z0),mat);
    push_quad(v,(x1,y0,z1),(x1,y0,z0),(x1,y1,z0),(x1,y1,z1),mat);
}

/// Sculpture 3D dédiée (3 boîtes extrudées) pour chacun des 20 logos officiels
fn push_official_logo_25d_mesh(v:&mut Vec<f32>, app_id:usize, cx:f32, cz:f32, mat:f32) {
    match app_id {
        0 => { push_box(v,cx-0.30,0.90,cz-0.36,cx-0.16,0.99,cz+0.36,mat); push_box(v,cx+0.16,0.90,cz-0.36,cx+0.30,0.99,cz+0.36,mat); push_box(v,cx-0.17,0.92,cz-0.32,cx+0.17,1.04,cz+0.32,mat); }
        1 => { push_box(v,cx-0.40,0.90,cz-0.28,cx+0.40,0.97,cz+0.28,mat); push_box(v,cx-0.16,0.97,cz-0.19,cx+0.05,1.04,cz+0.19,mat); push_box(v,cx+0.05,0.97,cz-0.11,cx+0.22,1.04,cz+0.11,mat); }
        2 => { push_box(v,cx-0.32,0.90,cz-0.32,cx+0.32,0.98,cz+0.02,mat); push_box(v,cx-0.34,0.90,cz+0.10,cx+0.26,1.02,cz+0.28,mat); push_box(v,cx+0.20,0.90,cz+0.02,cx+0.38,1.04,cz+0.30,mat); }
        3 => { push_box(v,cx-0.38,0.90,cz-0.34,cx+0.28,0.98,cz-0.12,mat); push_box(v,cx-0.34,0.90,cz-0.12,cx+0.14,1.02,cz+0.34,mat); push_box(v,cx+0.20,0.90,cz-0.08,cx+0.40,1.04,cz+0.16,mat); }
        4 => { push_box(v,cx-0.28,0.90,cz-0.36,cx+0.05,0.99,cz-0.12,mat); push_box(v,cx-0.08,0.90,cz-0.14,cx+0.32,1.04,cz+0.14,mat); push_box(v,cx-0.28,0.90,cz+0.12,cx+0.05,0.99,cz+0.36,mat); }
        5..=8 => { push_box(v,cx-0.42,0.90,cz-0.32,cx+0.42,1.00,cz+0.04,mat); push_box(v,cx-0.38,0.90,cz+0.04,cx-0.05,1.04,cz+0.34,mat); push_box(v,cx+0.05,0.90,cz+0.04,cx+0.38,1.04,cz+0.34,mat); }
        9 => { push_box(v,cx+0.05,0.90,cz-0.32,cx+0.36,1.02,cz+0.02,mat); push_box(v,cx-0.22,0.90,cz-0.12,cx+0.16,0.99,cz+0.20,mat); push_box(v,cx-0.38,0.90,cz+0.05,cx-0.10,1.04,cz+0.34,mat); }
        10 => { push_box(v,cx-0.36,0.90,cz-0.30,cx+0.36,1.02,cz-0.12,mat); push_box(v,cx-0.30,0.90,cz-0.07,cx+0.30,1.02,cz+0.09,mat); push_box(v,cx-0.24,0.90,cz+0.14,cx+0.24,1.02,cz+0.30,mat); }
        11 => { push_box(v,cx-0.38,0.90,cz+0.14,cx+0.38,0.98,cz+0.36,mat); push_box(v,cx-0.26,0.90,cz-0.12,cx+0.26,1.01,cz+0.14,mat); push_box(v,cx-0.14,0.90,cz-0.36,cx+0.14,1.04,cz-0.12,mat); }
        12 => { push_box(v,cx-0.18,0.90,cz-0.38,cx+0.18,1.02,cz-0.08,mat); push_box(v,cx-0.38,0.90,cz-0.14,cx+0.38,1.04,cz+0.14,mat); push_box(v,cx-0.18,0.90,cz+0.08,cx+0.18,1.02,cz+0.38,mat); }
        13|14|15 => { push_box(v,cx-0.42,0.90,cz-0.26,cx+0.42,0.99,cz+0.08,mat); push_box(v,cx-0.30,0.90,cz+0.08,cx+0.30,0.99,cz+0.26,mat); push_box(v,cx-0.28,0.99,cz-0.07,cx+0.28,1.04,cz+0.05,mat); }
        _ => { push_box(v,cx-0.34,0.90,cz-0.34,cx+0.34,0.98,cz+0.34,mat); push_box(v,cx-0.24,0.98,cz-0.24,cx+0.24,1.02,cz+0.24,mat); push_box(v,cx-0.12,1.02,cz-0.12,cx+0.12,1.05,cz+0.12,mat); }
    }
}

/// 1 quad de sol (6) + 20 cubes * 19 boîtes * 36 = 13 686 sommets
pub fn build_app_grid_geometry() -> Vec<f32> {
    let mut v = Vec::with_capacity(13_686 * 4);
    push_quad(&mut v,(-15.0,0.0,-10.5),(-15.0,0.0,10.5),(15.0,0.0,10.5),(15.0,0.0,-10.5),MAT_GRID_FLOOR);
    let r=0.68f32; let e=0.045f32; let h_top=1.05f32;
    for i in 0..GRID_COUNT {
        let col=i%GRID_COLS; let row=i/GRID_COLS;
        let cx=(col as f32-2.0)*STEP; let cz=(row as f32-1.5)*STEP;
        let app_mat=100.0+(i as f32);
        push_box(&mut v,cx-0.52,0.08,cz-0.52,cx+0.52,0.77,cz+0.52,MAT_STELE_BASE);
        push_box(&mut v,cx-0.56,0.77,cz-0.56,cx+0.56,0.83,cz+0.56,MAT_GRID_FRAME);
        push_box(&mut v,cx-0.52,0.83,cz-0.52,cx+0.52,0.90,cz+0.52,app_mat);
        push_official_logo_25d_mesh(&mut v,i,cx,cz,app_mat);
        push_box(&mut v,cx-(r-0.025),0.03,cz-(r-0.025),cx+(r-0.025),0.76,cz+(r-0.025),MAT_GRID_GLASS);
        push_box(&mut v,cx-r,0.0,cz-r,cx-r+e,h_top,cz-r+e,MAT_GRID_FRAME);
        push_box(&mut v,cx+r-e,0.0,cz-r,cx+r,h_top,cz-r+e,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,0.0,cz+r-e,cx-r+e,h_top,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx+r-e,0.0,cz+r-e,cx+r,h_top,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,0.0,cz-r,cx+r,e,cz-r+e,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,0.0,cz+r-e,cx+r,e,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,0.0,cz-r,cx-r+e,e,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx+r-e,0.0,cz-r,cx+r,e,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,h_top-e,cz-r,cx+r,h_top,cz-r+e,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,h_top-e,cz+r-e,cx+r,h_top,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx-r,h_top-e,cz-r,cx-r+e,h_top,cz+r,MAT_GRID_FRAME);
        push_box(&mut v,cx+r-e,h_top-e,cz-r,cx+r,h_top,cz+r,MAT_GRID_FRAME);
    }
    v
}

pub fn build_wad_map_geometry(wad_path:&str, map_name:&str) -> Option<Vec<f32>> {
    let data=std::fs::read(wad_path).ok()?;
    if data.len()<12 { return None; }
    let num_lumps=i32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
    let dir_offset=i32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    if dir_offset+num_lumps*16>data.len() { return None; }
    let mut found_map=false; let mut linedefs:&[u8]=&[]; let mut vertexes:&[u8]=&[];
    for i in 0..num_lumps {
        let entry=&data[dir_offset+i*16..dir_offset+(i+1)*16];
        let filepos=i32::from_le_bytes(entry[0..4].try_into().ok()?) as usize;
        let size=i32::from_le_bytes(entry[4..8].try_into().ok()?) as usize;
        let name=std::str::from_utf8(&entry[8..16]).unwrap_or("").trim_end_matches('\0');
        if !found_map { if name.eq_ignore_ascii_case(map_name) { found_map=true; } }
        else if name=="LINEDEFS" && filepos+size<=data.len() { linedefs=&data[filepos..filepos+size]; }
        else if name=="VERTEXES" && filepos+size<=data.len() { vertexes=&data[filepos..filepos+size]; }
        else if !linedefs.is_empty() && !vertexes.is_empty() { break; }
    }
    if linedefs.is_empty()||vertexes.is_empty() { return None; }
    let num_verts=vertexes.len()/4; let num_lines=(linedefs.len()/14).min(1800);
    let mut min_x=f32::MAX; let mut max_x=f32::MIN; let mut min_y=f32::MAX; let mut max_y=f32::MIN;
    for i in 0..num_verts {
        let vx=i16::from_le_bytes([vertexes[i*4],vertexes[i*4+1]]) as f32;
        let vy=i16::from_le_bytes([vertexes[i*4+2],vertexes[i*4+3]]) as f32;
        min_x=min_x.min(vx); max_x=max_x.max(vx); min_y=min_y.min(vy); max_y=max_y.max(vy);
    }
    let cx=(min_x+max_x)*0.5; let cy=(min_y+max_y)*0.5;
    let span=(max_x-min_x).max(max_y-min_y).max(1.0); let scale=20.0/span;
    let mut out=Vec::with_capacity(6+num_lines*6*4);
    push_quad(&mut out,(-15.0,0.0,-10.5),(-15.0,0.0,10.5),(15.0,0.0,10.5),(15.0,0.0,-10.5),MAT_GRID_FLOOR);
    for i in 0..num_lines {
        let base=i*14;
        let v1=u16::from_le_bytes([linedefs[base],linedefs[base+1]]) as usize;
        let v2=u16::from_le_bytes([linedefs[base+2],linedefs[base+3]]) as usize;
        let flags=u16::from_le_bytes([linedefs[base+4],linedefs[base+5]]);
        if v1>=num_verts||v2>=num_verts { continue; }
        let x1=(i16::from_le_bytes([vertexes[v1*4],vertexes[v1*4+1]]) as f32-cx)*scale;
        let z1=-(i16::from_le_bytes([vertexes[v1*4+2],vertexes[v1*4+3]]) as f32-cy)*scale;
        let x2=(i16::from_le_bytes([vertexes[v2*4],vertexes[v2*4+1]]) as f32-cx)*scale;
        let z2=-(i16::from_le_bytes([vertexes[v2*4+2],vertexes[v2*4+3]]) as f32-cy)*scale;
        let wall_h=if (flags&4)!=0 {0.45} else {0.95};
        let mat=if (flags&4)!=0 {32.0} else {105.0};
        push_quad(&mut out,(x1,0.03,z1),(x2,0.03,z2),(x2,wall_h,z2),(x1,wall_h,z1),mat);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_exact_vertex_count_20_cubes() {
        let verts=build_app_grid_geometry();
        assert_eq!(verts.len()/4,13_686);
        assert!((verts.len()/4)<(u16::MAX as usize));
    }
}

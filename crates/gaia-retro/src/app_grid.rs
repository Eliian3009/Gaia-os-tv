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

#[derive(Clone, Copy)]
pub struct GameHubItem {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub target: &'static str,
    pub is_wad: bool,
    pub system: &'static str,
    pub core: &'static str,
    pub rom_tag: &'static str,
}

pub const GAME_HUB_ITEMS: [GameHubItem; 36] = [
    // --- DOOM & WADs (6 titres principaux) ---
    GameHubItem { id: "doom1",       title: "DOOM (1993)",                    category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD",     is_wad: true,  system: "WAD", core: "prboom", rom_tag: "DOOM.WAD" },
    GameHubItem { id: "doom2",       title: "DOOM II",                        category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/DOOM2.WAD",    is_wad: true,  system: "WAD", core: "prboom", rom_tag: "DOOM2.WAD" },
    GameHubItem { id: "plutonia",    title: "Plutonia",                       category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD", is_wad: true,  system: "WAD", core: "prboom", rom_tag: "PLUTONIA.WAD" },
    GameHubItem { id: "tnt",         title: "TNT Evilution",                  category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/TNT.WAD",      is_wad: true,  system: "WAD", core: "prboom", rom_tag: "TNT.WAD" },
    GameHubItem { id: "heretic",     title: "Heretic (1994)",                 category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/HERETIC.WAD",  is_wad: true,  system: "WAD", core: "prboom", rom_tag: "HERETIC.WAD" },
    GameHubItem { id: "hexen",       title: "Hexen (1995)",                   category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/HEXEN.WAD",    is_wad: true,  system: "WAD", core: "prboom", rom_tag: "HEXEN.WAD" },

    // --- GTA & Action / Run-and-Gun (6 titres) ---
    GameHubItem { id: "gta1",        title: "GTA (1997)",                     category: "ACTION 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta1", is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "gta" },
    GameHubItem { id: "gta2",        title: "GTA 2 (1999)",                   category: "ACTION 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta2", is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "gta2" },
    GameHubItem { id: "quake",       title: "Quake (1996)",                   category: "FPS 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,quake",      is_wad: false, system: "DOS", core: "dosbox_pure", rom_tag: "quake" },
    GameHubItem { id: "duke3d",      title: "Duke Nukem 3D (1996)",           category: "FPS 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,duke3d",     is_wad: false, system: "DOS", core: "dosbox_pure", rom_tag: "duke3d" },
    GameHubItem { id: "mslug3",      title: "Metal Slug 3 (2000)",            category: "ARCADE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,mslug3",     is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "mslug3" },
    GameHubItem { id: "contra_hc",   title: "Contra: Hard Corps (1994)",      category: "ACTION 16B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,contra_hc",  is_wad: false, system: "Genesis", core: "genesis_plus_gx", rom_tag: "contra" },

    // --- Plateforme & Action-Aventure (6 titres) ---
    GameHubItem { id: "sotn",        title: "Castlevania: SotN (1997)",       category: "AVENTURE 32B", target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sotn",       is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "castlevania" },
    GameHubItem { id: "smetroid",    title: "Super Metroid (1994)",           category: "AVENTURE 16B", target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,smetroid",   is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "metroid" },
    GameHubItem { id: "sonic3k",     title: "Sonic 3 & Knuckles (1994)",      category: "PLATEFORME",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sonic3k",    is_wad: false, system: "Genesis", core: "genesis_plus_gx", rom_tag: "sonic3" },
    GameHubItem { id: "crash2",      title: "Crash Bandicoot 2 (1997)",       category: "PLATEFORME",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,crash2",     is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "crash2" },
    GameHubItem { id: "mmx4",        title: "Mega Man X4 (1997)",             category: "ACTION 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,mmx4",       is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "megaman" },
    GameHubItem { id: "smw",         title: "Super Mario World (1990)",       category: "PLATEFORME",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,smw",        is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "mario" },

    // --- Course & Arcade (6 titres) ---
    GameHubItem { id: "wipeoutxl",   title: "Wipeout XL (1996)",              category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,wipeoutxl",  is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "wipeout" },
    GameHubItem { id: "rrt4",        title: "Ridge Racer Type 4 (1998)",      category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,rrt4",       is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "ridge" },
    GameHubItem { id: "ctr",         title: "Crash Team Racing (1999)",       category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,ctr",        is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "ctr" },
    GameHubItem { id: "segarally",   title: "Sega Rally (1995)",              category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,segarally",  is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "segarally" },
    GameHubItem { id: "outrun",      title: "OutRun (1986)",                  category: "ARCADE",       target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,outrun",     is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "outrun" },
    GameHubItem { id: "topgear2",    title: "Top Gear 2 (1993)",              category: "COURSE 16B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,topgear2",   is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "topgear" },

    // --- RPG & Aventure (6 titres) ---
    GameHubItem { id: "chrono",      title: "Chrono Trigger (1995)",          category: "RPG 16B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,chrono",     is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "chrono" },
    GameHubItem { id: "ff7",         title: "Final Fantasy VII (1997)",       category: "RPG 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,ff7",        is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "ff7" },
    GameHubItem { id: "som",         title: "Secret of Mana (1993)",          category: "RPG 16B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,som",        is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "mana" },
    GameHubItem { id: "valkyrie",    title: "Valkyrie Profile (1999)",        category: "RPG 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,valkyrie",   is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "valkyrie" },
    GameHubItem { id: "zelda_alttp", title: "Zelda: A Link to the Past",      category: "AVENTURE 16B", target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,zelda_alttp",is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "zelda" },
    GameHubItem { id: "suikoden2",   title: "Suikoden II (1998)",             category: "RPG 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,suikoden2",  is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "suikoden" },

    // --- Combat, Beat'em up & Rétro Léger (6 titres) ---
    GameHubItem { id: "sor2",        title: "Streets of Rage 2 (1992)",       category: "BEAT'EM UP",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sor2",       is_wad: false, system: "Genesis", core: "genesis_plus_gx", rom_tag: "sor2" },
    GameHubItem { id: "sfa3",        title: "Street Fighter Alpha 3 (1998)",  category: "COMBAT 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sfa3",       is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "sfa3" },
    GameHubItem { id: "tekken3",     title: "Tekken 3 (1997)",                category: "COMBAT 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,tekken3",    is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "tekken3" },
    GameHubItem { id: "soulcal",     title: "SoulCalibur (1999)",             category: "COMBAT 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,soulcal",    is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "soulcal" },
    GameHubItem { id: "avp",         title: "Alien vs. Predator (1994)",      category: "ARCADE",       target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,avp",        is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "avp" },
    GameHubItem { id: "chip8",       title: "Classiques CHIP-8",              category: "HOMEBREW",     target: "gaia_chip8",                                                 is_wad: false, system: "CHIP8", core: "internal", rom_tag: "chip8" },
];

/// Retourne les indices dans `GAME_HUB_ITEMS` des jeux réellement détectés sur disque et compatibles.
pub fn detected_compatible_games() -> &'static [usize] {
    static DETECTED: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();
    DETECTED.get_or_init(|| {
        #[cfg(not(target_os = "android"))]
        {
            (0..GAME_HUB_ITEMS.len()).collect()
        }
        #[cfg(target_os = "android")]
        {
            let mut out = Vec::with_capacity(GAME_HUB_ITEMS.len());
            for (idx, item) in GAME_HUB_ITEMS.iter().enumerate() {
                if is_game_detected_and_compatible(item) {
                    out.push(idx);
                }
            }
            if out.is_empty() {
                if let Some(c8) = GAME_HUB_ITEMS.iter().position(|g| g.core == "internal") {
                    out.push(c8);
                }
            }
            out
        }
    })
}

#[cfg(target_os = "android")]
fn is_game_detected_and_compatible(item: &GameHubItem) -> bool {
    if item.core == "internal" {
        return true;
    }
    if item.is_wad {
        let fname = std::path::Path::new(item.target)
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or(item.rom_tag);
        let candidates = [
            format!("/data/data/org.gaiatv.gaia/files/wads/{}", fname),
            format!("/sdcard/Android/data/org.gaiatv.gaia/files/wads/{}", fname),
            format!("/sdcard/ROMs/WAD/{}", fname),
        ];
        return candidates
            .iter()
            .any(|p| std::fs::metadata(p).map(|m| m.is_file() && m.len() >= 65_536).unwrap_or(false));
    }
    let min_bytes: u64 = if item.system == "PS1" { 1_048_576 } else { 4_096 };
    let dir = format!("/sdcard/ROMs/{}", item.system);
    let tag_norm: String = item
        .rom_tag
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || meta.len() < min_bytes {
            continue;
        }
        let name_norm: String = entry
            .file_name()
            .to_string_lossy()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if name_norm.contains(&tag_norm)
            || (item.id == "sor2" && name_norm.contains("streetsofrage2"))
        {
            return true;
        }
    }
    false
}

pub const APPS: [AppEntry; GRID_COUNT] = [
    AppEntry { title: "Netflix",        category: "STREAMING",    action: GridAction::AndroidApp("com.netflix.ninja,netflix") },
    AppEntry { title: "SmartTube",      category: "STREAMING",    action: GridAction::AndroidApp("org.smarttube.stable,com.teamsmart.videomanager.tv,com.liskovsoft.smarttubetv.beta,com.liskovsoft.smarttubetv,com.google.android.youtube.tv,smarttube") },
    AppEntry { title: "Prime Video",    category: "STREAMING",    action: GridAction::AndroidApp("com.amazon.amazonvideo.livingroom,com.amazon.avod,prime") },
    AppEntry { title: "Disney+",        category: "STREAMING",    action: GridAction::AndroidApp("com.disney.disneyplus,disney") },
    AppEntry { title: "Plex",           category: "STREAMING",    action: GridAction::AndroidApp("com.plexapp.android,plex") },

    AppEntry { title: "DOOM (1993)",    category: "WAD RETRO",    action: GridAction::InternalWad("/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD", "E1M1") },
    AppEntry { title: "DOOM II",        category: "WAD RETRO",    action: GridAction::InternalWad("/data/data/org.gaiatv.gaia/files/wads/DOOM2.WAD", "MAP01") },
    AppEntry { title: "GTA (1997)",     category: "PS1 RETRO",    action: GridAction::AndroidApp("com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta1") },
    AppEntry { title: "GTA 2 (1999)",   category: "PS1 RETRO",    action: GridAction::AndroidApp("com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta2") },
    AppEntry { title: "Jeux (36 Titres)", category: "HUB RETRO",   action: GridAction::GaiaTool("game_hub") },

    AppEntry { title: "Spotify",        category: "MEDIA AUDIO",  action: GridAction::AndroidApp("com.spotify.tv.android,com.spotify.music,spotify") },
    AppEntry { title: "VLC",            category: "MEDIA VIDEO",  action: GridAction::AndroidApp("org.videolan.vlc,vlc") },
    AppEntry { title: "Kodi",           category: "MEDIA HUB",    action: GridAction::AndroidApp("org.xbmc.kodi,tv.stremio.one,kodi") },
    AppEntry { title: "RetroArch",      category: "EMULATEURS",   action: GridAction::AndroidApp("com.retroarch,com.retroarch.ra32,org.libretro.retroarch") },
    AppEntry { title: "HDMI 1",         category: "ENTREE TV",    action: GridAction::TvInput("HDMI1") },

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

#[allow(clippy::too_many_arguments)]
fn push_box(v: &mut Vec<f32>, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, mat: f32) {
    push_quad(v, (x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0), mat);
    push_quad(v, (x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1), mat);
    push_quad(v, (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), mat);
    push_quad(v, (x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0), mat);
    push_quad(v, (x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0), mat);
    push_quad(v, (x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1), mat);
}

/// Relief 2.5D au-dessus de la dalle Washi (posé sur Y=0.80 jusqu'à Y=0.88)
fn push_official_logo_25d_mesh(v: &mut Vec<f32>, app_id: usize, cx: f32, cz: f32, mat: f32) {
    match app_id {
        0 => {
            push_box(v, cx - 0.58, 0.80, cz - 0.52, cx - 0.30, 0.87, cz + 0.52, mat);
            push_box(v, cx + 0.30, 0.80, cz - 0.52, cx + 0.58, 0.87, cz + 0.52, mat);
            push_box(v, cx - 0.32, 0.81, cz - 0.48, cx + 0.32, 0.88, cz + 0.48, mat);
        }
        1 => {
            push_box(v, cx - 0.76, 0.80, cz - 0.42, cx + 0.76, 0.86, cz + 0.42, mat);
            push_box(v, cx - 0.30, 0.86, cz - 0.28, cx + 0.10, 0.88, cz + 0.28, mat);
            push_box(v, cx + 0.10, 0.86, cz - 0.15, cx + 0.40, 0.88, cz + 0.15, mat);
        }
        2 => {
            push_box(v, cx - 0.62, 0.80, cz - 0.46, cx + 0.62, 0.86, cz + 0.04, mat);
            push_box(v, cx - 0.66, 0.80, cz + 0.15, cx + 0.50, 0.87, cz + 0.44, mat);
            push_box(v, cx + 0.36, 0.80, cz + 0.06, cx + 0.70, 0.88, cz + 0.46, mat);
        }
        3 => {
            push_box(v, cx - 0.70, 0.80, cz - 0.50, cx + 0.52, 0.86, cz - 0.18, mat);
            push_box(v, cx - 0.64, 0.80, cz - 0.18, cx + 0.28, 0.87, cz + 0.50, mat);
            push_box(v, cx + 0.36, 0.80, cz - 0.12, cx + 0.74, 0.88, cz + 0.26, mat);
        }
        4 => {
            push_box(v, cx - 0.52, 0.80, cz - 0.52, cx + 0.10, 0.86, cz - 0.16, mat);
            push_box(v, cx - 0.16, 0.80, cz - 0.22, cx + 0.58, 0.88, cz + 0.22, mat);
            push_box(v, cx - 0.52, 0.80, cz + 0.16, cx + 0.10, 0.86, cz + 0.52, mat);
        }
        5..=8 => {
            push_box(v, cx - 0.76, 0.80, cz - 0.48, cx + 0.76, 0.86, cz + 0.06, mat);
            push_box(v, cx - 0.68, 0.80, cz + 0.06, cx - 0.10, 0.88, cz + 0.50, mat);
            push_box(v, cx + 0.10, 0.80, cz + 0.06, cx + 0.68, 0.88, cz + 0.50, mat);
        }
        9 => {
            // GTA (1997) Relief 2.5D : Lettres G, T, A sculptées
            push_box(v, cx - 0.60, 0.80, cz - 0.42, cx - 0.20, 0.87, cz + 0.42, mat);
            push_box(v, cx - 0.16, 0.80, cz - 0.42, cx + 0.16, 0.88, cz + 0.42, mat);
            push_box(v, cx + 0.20, 0.80, cz - 0.42, cx + 0.60, 0.87, cz + 0.42, mat);
        }
        10 => {
            push_box(v, cx - 0.65, 0.80, cz - 0.46, cx + 0.65, 0.87, cz - 0.16, mat);
            push_box(v, cx - 0.56, 0.80, cz - 0.10, cx + 0.56, 0.87, cz + 0.14, mat);
            push_box(v, cx - 0.42, 0.80, cz + 0.20, cx + 0.42, 0.87, cz + 0.46, mat);
        }
        11 => {
            push_box(v, cx - 0.68, 0.80, cz + 0.20, cx + 0.68, 0.85, cz + 0.52, mat);
            push_box(v, cx - 0.48, 0.80, cz - 0.16, cx + 0.48, 0.87, cz + 0.20, mat);
            push_box(v, cx - 0.25, 0.80, cz - 0.52, cx + 0.25, 0.88, cz - 0.16, mat);
        }
        12 => {
            push_box(v, cx - 0.34, 0.80, cz - 0.54, cx + 0.34, 0.87, cz - 0.14, mat);
            push_box(v, cx - 0.68, 0.80, cz - 0.22, cx + 0.68, 0.88, cz + 0.22, mat);
            push_box(v, cx - 0.34, 0.80, cz + 0.14, cx + 0.34, 0.87, cz + 0.54, mat);
        }
        13 | 15 => {
            push_box(v, cx - 0.76, 0.80, cz - 0.38, cx + 0.76, 0.86, cz + 0.10, mat);
            push_box(v, cx - 0.56, 0.80, cz + 0.10, cx + 0.56, 0.86, cz + 0.38, mat);
            push_box(v, cx - 0.52, 0.86, cz - 0.10, cx + 0.52, 0.88, cz + 0.10, mat);
        }
        14 => {
            // GTA 2 (1999) Relief 2.5D : Bandeau titre GTA + Colonnes romaines II
            push_box(v, cx - 0.65, 0.80, cz - 0.44, cx + 0.65, 0.86, cz - 0.05, mat);
            push_box(v, cx - 0.25, 0.80, cz + 0.06, cx - 0.06, 0.88, cz + 0.44, mat);
            push_box(v, cx + 0.06, 0.80, cz + 0.06, cx + 0.25, 0.88, cz + 0.44, mat);
        }
        _ => {
            push_box(v, cx - 0.62, 0.80, cz - 0.50, cx + 0.62, 0.85, cz + 0.50, mat);
            push_box(v, cx - 0.42, 0.85, cz - 0.35, cx + 0.42, 0.87, cz + 0.35, mat);
            push_box(v, cx - 0.22, 0.87, cz - 0.18, cx + 0.22, 0.88, cz + 0.18, mat);
        }
    }
}

/// 1 quad de sol (6 sommets) + 20 cubes * 19 boîtes * 36 sommets = 13 686 sommets exacts
pub fn build_app_grid_geometry() -> Vec<f32> {
    let mut v = Vec::with_capacity(13_686 * 4);

    // Gros cubes monolithiques 16/9 authentiques : 3.10 de large x 1.76 de profondeur (Ratio 16/9 exact)
    let rx = 1.55f32;
    let rz = 0.88f32;
    let e  = 0.048f32;
    let h_top = 0.80f32;

    for i in 0..GRID_COUNT {
        let col = i % GRID_COLS;
        let row = i / GRID_COLS;
        let cx = (col as f32 - 2.0) * STEP_X;
        let cz = (row as f32 - 1.5) * STEP_Z;
        let app_mat = 100.0 + (i as f32);

        // 1. Socle intérieur opaque en marbre noir/or (bloque toute transparence parasite)
        push_box(&mut v, cx - (rx - e), 0.02, cz - (rz - e), cx + (rx - e), 0.70, cz + (rz - e), MAT_STELE_BASE);

        // 2. Sertissage en or brossé sous la dalle
        push_box(&mut v, cx - (rx - e + 0.01), 0.70, cz - (rz - e + 0.01), cx + (rx - e - 0.01), 0.74, cz + (rz - e - 0.01), MAT_GRID_FRAME);

        // 3. Dalle de façade Washi Ivoire (parfaitement calée dans l'ouverture 16/9 du cadre)
        push_box(&mut v, cx - (rx - e), 0.74, cz - (rz - e), cx + (rx - e), h_top, cz + (rz - e), app_mat);

        // 4. Sculpture 2.5D du logo officiel (3 boîtes posées sur la dalle)
        push_official_logo_25d_mesh(&mut v, i, cx, cz, app_mat);

        // 5. Flancs en verre poli albâtre
        push_box(&mut v, cx - (rx - 0.015), 0.02, cz - (rz - 0.015), cx + (rx - 0.015), 0.74, cz + (rz - 0.015), MAT_GRID_GLASS);

        // 6. Armature 12 arêtes en or brossé (12 boîtes impeccablement alignées)
        // 4 colonnes verticales de coin
        push_box(&mut v, cx - rx, 0.0, cz - rz, cx - rx + e, h_top, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, 0.0, cz - rz, cx + rx, h_top, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, 0.0, cz + rz - e, cx - rx + e, h_top, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, 0.0, cz + rz - e, cx + rx, h_top, cz + rz, MAT_GRID_FRAME);

        // 4 traverses inférieures
        push_box(&mut v, cx - rx, 0.0, cz - rz, cx + rx, e, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, 0.0, cz + rz - e, cx + rx, e, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, 0.0, cz - rz, cx - rx + e, e, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, 0.0, cz - rz, cx + rx, e, cz + rz, MAT_GRID_FRAME);

        // 4 traverses supérieures encadrant la dalle
        push_box(&mut v, cx - rx, h_top - e, cz - rz, cx + rx, h_top, cz - rz + e, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, h_top - e, cz + rz - e, cx + rx, h_top, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx - rx, h_top - e, cz - rz, cx - rx + e, h_top, cz + rz, MAT_GRID_FRAME);
        push_box(&mut v, cx + rx - e, h_top - e, cz - rz, cx + rx, h_top, cz + rz, MAT_GRID_FRAME);
    }

    // Mare d'huile noire plein écran 16/9 étendu
    push_quad(&mut v, (-18.5, 0.0, -12.0), (-18.5, 0.0, 12.0), (18.5, 0.0, 12.0), (18.5, 0.0, -12.0), MAT_GRID_FLOOR);

    v
}

pub fn build_fullscreen_quad_geometry() -> Vec<f32> {
    let mut v = Vec::with_capacity(24);
    push_quad(&mut v, (-28.0, 0.0, -18.0), (-28.0, 0.0, 18.0), (28.0, 0.0, 18.0), (28.0, 0.0, -18.0), MAT_GRID_FLOOR);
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

#[derive(Clone, Debug)]
pub struct DetectedRom {
    pub title: String,
    pub path: String,
    pub system: &'static str,
    pub is_wad: bool,
    pub size_kb: u64,
}

pub fn classify_rom_ext(ext: &str) -> Option<(&'static str, bool)> {
    match ext.to_ascii_lowercase().as_str() {
        "wad" => Some(("DOOM / WAD", true)),
        "nes" => Some(("NES", false)),
        "sfc" | "smc" => Some(("SNES", false)),
        "gba" => Some(("GBA", false)),
        "gbc" | "gb" => Some(("GameBoy", false)),
        "md" | "gen" => Some(("Genesis", false)),
        "iso" | "chd" | "pbp" | "cue" => Some(("PS1 / ISO", false)),
        "zip" | "7z" => Some(("Arcade", false)),
        _ => None,
    }
}

pub fn scan_rom_dirs(dirs: &[&str]) -> Vec<DetectedRom> {
    let mut found = Vec::new();
    let mut seen_names: Vec<String> = Vec::new();
    fn visit(dir: &std::path::Path, depth: u8, out: &mut Vec<DetectedRom>, seen: &mut Vec<String>) {
        if depth > 2 || out.len() >= 128 { return; }
        let Ok(entries) = std::fs::read_dir(dir) else { return; };
        for ent in entries.flatten() {
            if out.len() >= 128 { break; }
            let p = ent.path();
            if p.is_dir() {
                visit(&p, depth + 1, out, seen);
                continue;
            }
            let Some(ext) = p.extension().and_then(|s| s.to_str()) else { continue; };
            let Some((system, is_wad)) = classify_rom_ext(ext) else { continue; };
            let Some(fname) = p.file_name().and_then(|s| s.to_str()) else { continue; };
            let key = fname.to_ascii_lowercase();
            if seen.contains(&key) { continue; }
            seen.push(key);
            let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or(fname).replace(['_', '-'], " ");
            let size_kb = ent.metadata().map(|m| m.len() / 1024).unwrap_or(0);
            out.push(DetectedRom {
                title,
                path: p.to_string_lossy().into_owned(),
                system,
                is_wad,
                size_kb,
            });
        }
    }
    for &d in dirs {
        visit(std::path::Path::new(d), 0, &mut found, &mut seen_names);
    }
    found
}

pub fn scan_tv_roms() -> Vec<DetectedRom> {
    let mut dirs: Vec<String> = vec![
        "/data/data/org.gaiatv.gaia/files/wads".to_string(),
        "/sdcard/Android/data/org.gaiatv.gaia/files/wads".to_string(),
        "/sdcard/ROMs".to_string(),
        "/sdcard/Download".to_string(),
    ];
    if let Ok(entries) = std::fs::read_dir("/storage") {
        for ent in entries.flatten() {
            let name = ent.file_name().to_string_lossy().into_owned();
            if name != "emulated" && name != "self" {
                dirs.push(format!("/storage/{}/ROMs", name));
                dirs.push(format!("/storage/{}/wads", name));
            }
        }
    }
    let refs: Vec<&str> = dirs.iter().map(|s| s.as_str()).collect();
    scan_rom_dirs(&refs)
}

pub fn libretro_thumbnail_url(system: &str, title: &str) -> String {
    let sys_dir = match system {
        "NES" => "Nintendo_-_Nintendo_Entertainment_System",
        "SNES" => "Nintendo_-_Super_Nintendo_Entertainment_System",
        "GBA" => "Nintendo_-_Game_Boy_Advance",
        "GameBoy" => "Nintendo_-_Game_Boy",
        "Genesis" => "Sega_-_Mega_Drive_-_Genesis",
        "PS1 / ISO" => "Sony_-_PlayStation",
        "Arcade" => "FBNeo_-_Arcade_Games",
        _ => return String::new(),
    };
    let clean = title.trim().replace(' ', "%20");
    format!("https://thumbnails.libretro.com/{}/Named_Boxarts/{}.png", sys_dir, clean)
}

pub fn roms_json() -> String {
    let roms = scan_tv_roms();
    let mut out = String::with_capacity(512);
    out.push('[');
    for (i, r) in roms.iter().enumerate() {
        if i > 0 { out.push(','); }
        let safe_title = r.title.replace('"', "'");
        let safe_path = r.path.replace('\\', "/").replace('"', "'");
        let thumb = libretro_thumbnail_url(r.system, &safe_title);
        out.push_str(&format!(
            "{{\"title\":\"{}\",\"path\":\"{}\",\"system\":\"{}\",\"is_wad\":{},\"size_kb\":{},\"thumb\":\"{}\"}}",
            safe_title, safe_path, r.system, r.is_wad, r.size_kb, thumb
        ));
    }
    out.push(']');
    out
}

pub fn is_app_installed(pkg: &str) -> bool {
    let p = pkg.trim();
    if p.is_empty() { return false; }
    let path = if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/installed_apps.txt"
    } else {
        "installed_apps.txt"
    };
    std::fs::read_to_string(path)
        .map(|raw| raw.lines().any(|l| l.split('|').next().map(|k| k.trim() == p).unwrap_or(false)))
        .unwrap_or(false)
}

pub fn installed_apps_json() -> String {
    let path = if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/installed_apps.txt"
    } else {
        "installed_apps.txt"
    };
    let entries: Vec<String> = std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (pkg, lbl) = l.split_once('|')?;
            Some(format!("{{\"pkg\":\"{}\",\"label\":\"{}\"}}", pkg.trim().replace('"', "'"), lbl.trim().replace('"', "'")))
        })
        .collect();
    format!("[{}]", entries.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rom_scanner_and_classification() {
        assert_eq!(classify_rom_ext("WAD"), Some(("DOOM / WAD", true)));
        assert_eq!(classify_rom_ext("sfc"), Some(("SNES", false)));
        assert_eq!(classify_rom_ext("txt"), None);

        let dir = std::env::temp_dir().join("gaia_rom_scan_test");
        let _ = std::fs::create_dir_all(&dir);
        let wad = dir.join("DOOM_TEST.WAD");
        let snes = dir.join("Super_Mario.sfc");
        let _ = std::fs::write(&wad, b"PWADtest");
        let _ = std::fs::write(&snes, b"SNES");
        let res = scan_rom_dirs(&[dir.to_string_lossy().as_ref()]);
        assert_eq!(res.len(), 2);
        let _ = std::fs::remove_file(&wad);
        let _ = std::fs::remove_file(&snes);
        let _ = std::fs::remove_dir(&dir);
    }
}
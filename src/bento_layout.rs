//! GAIA-TV OS — Grille Bento Espacée & Translucide (1920x1080)
//! Espace élargi entre les cartes pour maximiser la visibilité du cycle solaire en arrière-plan.

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TileId {
    Videos,
    Games,
    TvInputs,
    Calendar,
    WeatherQuebec,
    GaiaModules,
    Settings,
    Apps,
}

#[derive(Copy, Clone, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Self { x, y, w, h } }
    pub fn cx(&self) -> f32 { self.x + self.w * 0.5 }
    pub fn cy(&self) -> f32 { self.y + self.h * 0.5 }
}

#[derive(Copy, Clone)]
pub struct BentoTile {
    pub id: TileId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub rect: Rect,
    pub radius: f32,
}

pub const BENTO_TILES: [BentoTile; 8] = [
    // Dock haut-gauche sous le logo GAIA-TV OS (rangée 1 : y=104, 124×124)
    BentoTile { id: TileId::Videos,        title: "Vidéos",       subtitle: "Cinéma & Séries",        rect: Rect::new(36.0,   104.0, 124.0, 124.0), radius: 16.0 },
    BentoTile { id: TileId::Games,         title: "Jeux",         subtitle: "Rétro · Détectés",       rect: Rect::new(174.0,  104.0, 124.0, 124.0), radius: 16.0 },
    BentoTile { id: TileId::TvInputs,      title: "Sources TV",   subtitle: "HDMI 1 · 2 · 3",         rect: Rect::new(312.0,  104.0, 124.0, 124.0), radius: 16.0 },

    // Bas-gauche : Calendrier doublé en hauteur (1428×368)
    BentoTile { id: TileId::Calendar,      title: "Calendrier",   subtitle: "julien.dlh@gmail.com",   rect: Rect::new(36.0,   676.0, 1428.0, 368.0), radius: 18.0 },

    // Haut-droit spacieux (x: 1560..1884, y: 104..258) — Météo Québec Open-Meteo
    BentoTile { id: TileId::WeatherQuebec, title: "Météo Québec", subtitle: "En direct · Open-Meteo", rect: Rect::new(1560.0, 104.0, 324.0, 154.0), radius: 16.0 },

    // 2e rangée haut-gauche (y=242, 124×124) : GAIA Modules, Paramètres, Apps & Store
    BentoTile { id: TileId::GaiaModules,   title: "GAIA Modules", subtitle: "Maison & Réseau",        rect: Rect::new(36.0,   242.0, 124.0, 124.0), radius: 16.0 },
    BentoTile { id: TileId::Settings,      title: "Paramètres",   subtitle: "Système & Affichage",    rect: Rect::new(174.0,  242.0, 124.0, 124.0), radius: 16.0 },
    BentoTile { id: TileId::Apps,          title: "Apps",         subtitle: "Android & Store",        rect: Rect::new(312.0,  242.0, 124.0, 124.0), radius: 16.0 },
];

pub const TOP_BANNER_RECT: Rect = Rect::new(0.0, 0.0, 1920.0, 84.0);

/// 2 sous-cartes empilées dans GAIA Modules carré (x: 44..152, y: 270..360)
pub const MODULE_SUBTILES: [Rect; 2] = [
    Rect::new(44.0, 270.0, 108.0, 40.0), // Smart Home (haut)
    Rect::new(44.0, 316.0, 108.0, 40.0), // Wi-Fi 6 (bas)
];

/// 4 vignettes vidéo en grille 2×2 dans le carré Vidéos (36, 104, 124×124)
pub const VIDEO_THUMBS: [Rect; 4] = [
    Rect::new(52.0,  134.0, 42.0, 42.0),
    Rect::new(102.0, 134.0, 42.0, 42.0),
    Rect::new(52.0,  180.0, 42.0, 42.0),
    Rect::new(102.0, 180.0, 42.0, 42.0),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Dir { Up, Down, Left, Right }

pub fn navigate_bento(current: usize, dir: Dir) -> usize {
    let cur = BENTO_TILES[current.min(BENTO_TILES.len() - 1)].rect;
    let (cx, cy) = (cur.cx(), cur.cy());
    let (dx_dir, dy_dir) = match dir {
        Dir::Up    => ( 0.0, -1.0),
        Dir::Down  => ( 0.0,  1.0),
        Dir::Left  => (-1.0,  0.0),
        Dir::Right => ( 1.0,  0.0),
    };

    let mut best_idx = current;
    let mut best_score = f32::MAX;

    for (i, tile) in BENTO_TILES.iter().enumerate() {
        if i == current { continue; }
        let vx = tile.rect.cx() - cx;
        let vy = tile.rect.cy() - cy;
        let along = vx * dx_dir + vy * dy_dir;
        if along <= 20.0 { continue; }

        let perp = (vx * dy_dir - vy * dx_dir).abs();
        let score = along + perp * 2.4;
        if score < best_score {
            best_score = score;
            best_idx = i;
        }
    }
    best_idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bento_tiles_non_overlapping_and_navigable() {
        for (i, a) in BENTO_TILES.iter().enumerate() {
            assert!(a.rect.x >= 0.0 && a.rect.y >= 84.0);
            assert!(a.rect.x + a.rect.w <= 1920.0 && a.rect.y + a.rect.h <= 1080.0);
            for (j, b) in BENTO_TILES.iter().enumerate() {
                if i >= j { continue; }
                let overlap_x = a.rect.x < b.rect.x + b.rect.w && a.rect.x + a.rect.w > b.rect.x;
                let overlap_y = a.rect.y < b.rect.y + b.rect.h && a.rect.y + a.rect.h > b.rect.y;
                assert!(!(overlap_x && overlap_y), "Tiles {} and {} overlap!", i, j);
            }
        }
        // Navigation D-Pad cohérente en haut-gauche
        assert_eq!(navigate_bento(0, Dir::Right), 1); // Vidéos -> Jeux
        assert_eq!(navigate_bento(1, Dir::Right), 2); // Jeux -> Sources TV
        assert_eq!(navigate_bento(0, Dir::Down), 5);  // Vidéos -> GAIA Modules
        assert_eq!(navigate_bento(1, Dir::Down), 6);  // Jeux -> Paramètres
        assert_eq!(navigate_bento(2, Dir::Down), 7);  // Sources TV -> Apps
        assert_eq!(navigate_bento(5, Dir::Right), 6); // GAIA Modules -> Paramètres
        assert_eq!(navigate_bento(6, Dir::Right), 7); // Paramètres -> Apps
        assert_eq!(navigate_bento(2, Dir::Right), 4); // Sources TV -> Météo Québec
        assert_eq!(navigate_bento(5, Dir::Down), 3);  // GAIA Modules -> Calendrier
    }
}
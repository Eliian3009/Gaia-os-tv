//! GAIA-TV OS — Gestion des Dossiers & Transitions (Grand Écran TCL)
//! 0 allocation dynamique par frame, animations bornées et anti-dérive.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CategoryFolder {
    Games,
    Vod,
    Music,
    Sources,
    InstalledApps,
    FoldersUsb,
    Settings,
    GaiaTools,
}

pub const ALL_CATEGORIES: [CategoryFolder; 8] = [
    CategoryFolder::Games,
    CategoryFolder::Vod,
    CategoryFolder::Music,
    CategoryFolder::Sources,
    CategoryFolder::InstalledApps,
    CategoryFolder::FoldersUsb,
    CategoryFolder::Settings,
    CategoryFolder::GaiaTools,
];

impl CategoryFolder {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Games => "JEUX · WADS & RÉTRO",
            Self::Vod => "VIDÉOS & STREAMING",
            Self::Music => "MUSIQUE & AUDIO",
            Self::Sources => "SOURCES TV · HDMI",
            Self::InstalledApps => "APPS INSTALLÉES",
            Self::FoldersUsb => "DOSSIERS & STOCKAGE USB",
            Self::Settings => "PARAMÈTRES SYSTÈME",
            Self::GaiaTools => "GAIA TOOLS & TÉLÉMÉTRIE",
        }
    }

    pub const fn badge_color(self) -> [f32; 4] {
        match self {
            Self::Games => [0.92, 0.40, 0.25, 1.0],
            Self::Vod => [0.22, 0.62, 0.96, 1.0],
            Self::Music => [0.20, 0.85, 0.65, 1.0],
            Self::Sources => [0.95, 0.65, 0.20, 1.0],
            Self::InstalledApps => [0.58, 0.45, 0.95, 1.0],
            Self::FoldersUsb => [0.35, 0.78, 0.88, 1.0],
            Self::Settings => [0.72, 0.76, 0.85, 1.0],
            Self::GaiaTools => [0.20, 0.90, 0.70, 1.0],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FolderAction {
    None,
    CloseFolder,
    OpenCategory(CategoryFolder),
    LaunchItem {
        folder: CategoryFolder,
        index: usize,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct FolderTransition {
    pub progress: f32, // 0.0 = fermé, 1.0 = ouvert
    pub target: f32,
}

impl FolderTransition {
    pub const fn new() -> Self {
        Self { progress: 0.0, target: 0.0 }
    }

    pub fn set_open(&mut self, open: bool) {
        self.target = if open { 1.0 } else { 0.0 };
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let speed = 8.0; // Transition ~125-160 ms sans saut sur pic de dt
        let diff = self.target - self.progress;
        let max_step = speed * dt;
        if diff.abs() <= max_step {
            self.progress = self.target;
        } else {
            self.progress += diff.signum() * max_step;
        }
    }

    pub fn eased(&self) -> f32 {
        let t = self.progress.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn is_visible(&self) -> bool {
        self.progress > 0.005
    }
}

impl Default for FolderTransition {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FolderNavigationState {
    pub active_folder: Option<CategoryFolder>,
    pub category_idx: usize,
    pub selected_idx: usize,
    pub transition: FolderTransition,
    pub input_cooldown: f32,
}

impl Default for FolderNavigationState {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderNavigationState {
    pub const fn new() -> Self {
        Self {
            active_folder: None,
            category_idx: 0,
            selected_idx: 0,
            transition: FolderTransition::new(),
            input_cooldown: 0.0,
        }
    }

    pub fn open_folder(&mut self, folder: CategoryFolder) {
        self.active_folder = Some(folder);
        let mut i = 0;
        while i < ALL_CATEGORIES.len() {
            if ALL_CATEGORIES[i] == folder {
                self.category_idx = i;
                break;
            }
            i += 1;
        }
        self.selected_idx = 0;
        self.input_cooldown = 0.08;
        self.transition.set_open(true);
    }

    pub fn close_folder(&mut self) {
        self.active_folder = None;
        self.input_cooldown = 0.08;
        self.transition.set_open(false);
    }

    pub fn is_interactive(&self) -> bool {
        self.active_folder.is_some()
    }

    pub fn should_render(&self) -> bool {
        self.active_folder.is_some() || self.transition.is_visible()
    }

    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if self.input_cooldown > 0.0 {
            self.input_cooldown = (self.input_cooldown - dt).max(0.0);
        }
        self.transition.step(dt);
    }

    /// Navigation horizontale entre catégories (onglets du dossier) et verticale dans la liste
    pub fn move_focus(&mut self, d_cat: isize, d_item: isize, item_count: usize) {
        if self.input_cooldown > 0.0 || self.active_folder.is_none() {
            return;
        }

        if d_cat != 0 {
            let len = ALL_CATEGORIES.len() as isize;
            let next_cat = (self.category_idx as isize + d_cat).rem_euclid(len) as usize;
            self.category_idx = next_cat;
            self.active_folder = Some(ALL_CATEGORIES[next_cat]);
            self.selected_idx = 0;
            self.input_cooldown = 0.12;
        }

        if d_item != 0 && item_count > 0 {
            let len = item_count as isize;
            let next_item = (self.selected_idx as isize + d_item).rem_euclid(len) as usize;
            self.selected_idx = next_item;
            self.input_cooldown = 0.10;
        }
    }

    pub fn confirm(&mut self) -> FolderAction {
        if self.input_cooldown > 0.0 {
            return FolderAction::None;
        }
        match self.active_folder {
            Some(folder) => {
                self.input_cooldown = 0.14;
                FolderAction::LaunchItem {
                    folder,
                    index: self.selected_idx,
                }
            }
            None => FolderAction::None,
        }
    }

    pub fn back(&mut self) -> FolderAction {
        if self.active_folder.is_some() {
            self.close_folder();
            FolderAction::CloseFolder
        } else {
            FolderAction::None
        }
    }
}

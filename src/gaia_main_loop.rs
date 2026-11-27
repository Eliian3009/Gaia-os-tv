//! GAIA-TV OS — Boucle Principale & Contrôleur d'Application (gaia_main_loop.rs)
//! Zéro allocation par frame, 60 FPS constants, gestion des transitions et lancements externes.

use crate::folder_catalog::{catalog_slice, fill_folder_views};
use crate::folder_navigation::{CategoryFolder, FolderAction};
use crate::folder_view_renderer::{render_folder_interior, FolderEntryView, QuadBatcher2D};
use std::time::{Duration, Instant};

pub const MAX_FOLDER_VIEW_ROWS: usize = 12;

// ─── GAIARUNTIMELOOP : ROUTAGE PRIORITAIRE B/RETOUR ET 0 ALLOCATION ──────────

/// Identifiants d'action unifiés pour la navigation et le lancement
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GaiaAction {
    None,
    CloseOverlay,
    OpenGameHub,
    OpenFreeLibrary,
    LaunchDoomWad(&'static str),
    LaunchPath,
}

/// État unifié 0-allocation de la boucle principale
pub struct GaiaRuntimeLoop {
    pub active_chalkboard: bool,
    pub detail_open: bool,
    pub selected_news_idx: usize,
    pub free_lib_open: bool,
    pub radial_active: bool,
    pub in_game: bool,
    pub last_input_at: Instant,
    pub idle_timeout_secs: f32,
}

impl GaiaRuntimeLoop {
    pub fn new(idle_timeout_secs: f32) -> Self {
        Self {
            active_chalkboard: false,
            detail_open: false,
            selected_news_idx: 0,
            free_lib_open: false,
            radial_active: false,
            in_game: false,
            last_input_at: Instant::now(),
            idle_timeout_secs,
        }
    }

    /// Appelé à chaque frame : vérifie la veille auto et avance les animations
    pub fn tick_frame(&mut self, now: Instant, dt_secs: f32) {
        let _dt = dt_secs.clamp(0.001, 0.05);
        let idle_secs = now.saturating_duration_since(self.last_input_at).as_secs_f32();
        if !self.in_game && !self.active_chalkboard && idle_secs >= self.idle_timeout_secs {
            self.active_chalkboard = true;
            self.detail_open = false;
        }
    }

    /// Routage prioritaire des touches télécommande / Xbox Elite Series 2
    /// Retour / B (4 / 97 / 111) est évalué en priorité pour éviter tout blocage.
    pub fn route_key(&mut self, key_code: i32, pressed: bool) -> GaiaAction {
        if !pressed {
            return GaiaAction::None;
        }
        self.last_input_at = Instant::now();

        // Priorité 1 : Mode veille tableau à la craie
        if self.active_chalkboard {
            return match key_code {
                4 | 97 | 111 => {
                    if self.detail_open {
                        self.detail_open = false;
                    } else {
                        self.active_chalkboard = false;
                    }
                    GaiaAction::CloseOverlay
                }
                23 | 66 | 96 => {
                    self.detail_open = !self.detail_open;
                    GaiaAction::None
                }
                19 => {
                    self.selected_news_idx = self.selected_news_idx.saturating_sub(1);
                    GaiaAction::None
                }
                20 => {
                    self.selected_news_idx = (self.selected_news_idx + 1).min(44);
                    GaiaAction::None
                }
                _ => GaiaAction::None,
            };
        }

        // Priorité 2 : Bibliothèque libre-service (ROMs / WADs)
        if self.free_lib_open {
            return match key_code {
                4 | 97 | 111 => {
                    self.free_lib_open = false;
                    GaiaAction::CloseOverlay
                }
                23 | 66 | 96 => {
                    self.free_lib_open = false;
                    GaiaAction::LaunchPath
                }
                _ => GaiaAction::None,
            };
        }

        // Priorité 3 : Sélecteur radial / actions rapides
        if self.radial_active {
            return match key_code {
                4 | 97 | 111 => {
                    self.radial_active = false;
                    GaiaAction::CloseOverlay
                }
                23 | 66 | 96 => {
                    self.radial_active = false;
                    GaiaAction::OpenGameHub
                }
                _ => GaiaAction::None,
            };
        }

        GaiaAction::None
    }

    /// Rendu d'un panneau semi-transparent en GL_BLEND (0 discard pour PowerVR TBDR)
    pub unsafe fn draw_dim_panel(
        &self,
        gl: &glow::Context,
        draw_quad: impl FnOnce(&glow::Context, [f32; 4]),
    ) {
        use glow::HasContext;
        if !self.active_chalkboard && !self.free_lib_open {
            return;
        }
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        draw_quad(gl, [0.04, 0.06, 0.10, 0.80]);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RemoteKey {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    OpenFolder(CategoryFolder),
}

pub struct GaiaAppController {
    pub folders: crate::folder_navigation::FolderNavigationState,
    pub last_tick: Instant,
    pub paused_for_external_app: bool,
}

impl Default for GaiaAppController {
    fn default() -> Self {
        Self::new()
    }
}

impl GaiaAppController {
    pub fn new() -> Self {
        Self {
            folders: crate::folder_navigation::FolderNavigationState::new(),
            last_tick: Instant::now(),
            paused_for_external_app: false,
        }
    }

    pub fn active_folder_len(&self) -> usize {
        self.folders
            .active_folder
            .map(|f| catalog_slice(f).len())
            .unwrap_or(0)
    }

    pub fn compute_clamped_dt(&mut self) -> f32 {
        let now = Instant::now();
        let raw_dt = now.saturating_duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        raw_dt.clamp(0.001, 0.05)
    }

    /// Exécute une action de dossier à partir de l'identifiant cible (`target_id`)
    pub fn handle_key<FExecuteTarget>(
        &mut self,
        key: RemoteKey,
        mut on_execute_target: FExecuteTarget,
    ) where
        FExecuteTarget: FnMut(CategoryFolder, usize, &'static str),
    {
        let item_count = self.active_folder_len();
        match key {
            RemoteKey::OpenFolder(cat) => {
                self.folders.open_folder(cat);
            }
            RemoteKey::Back => {
                if let FolderAction::CloseFolder = self.folders.back() {
                    // Retour propre sur l'interface principale
                }
            }
            RemoteKey::Up => {
                if self.folders.is_interactive() {
                    self.folders.move_focus(0, -1, item_count);
                }
            }
            RemoteKey::Down => {
                if self.folders.is_interactive() {
                    self.folders.move_focus(0, 1, item_count);
                }
            }
            RemoteKey::Left => {
                if self.folders.is_interactive() {
                    self.folders.move_focus(-1, 0, item_count);
                }
            }
            RemoteKey::Right => {
                if self.folders.is_interactive() {
                    self.folders.move_focus(1, 0, item_count);
                }
            }
            RemoteKey::Ok => {
                if let FolderAction::LaunchItem { folder, index } = self.folders.confirm() {
                    let slice = catalog_slice(folder);
                    if let Some(item) = slice.get(index) {
                        if !item.target_id.starts_with("cfg:") && !item.target_id.starts_with("tool:") {
                            self.paused_for_external_app = true;
                        }
                        on_execute_target(folder, index, item.target_id);
                    }
                }
            }
        }
    }

    pub unsafe fn step_and_render_frame<B, FScene, FText>(
        &mut self,
        gl: &glow::Context,
        batcher: &mut B,
        vp_w: f32,
        vp_h: f32,
        mut render_base_scene: FScene,
        draw_text: FText,
    ) where
        B: QuadBatcher2D,
        FScene: FnMut(&glow::Context, f32),
        FText: FnMut(&str, f32, f32, f32, [f32; 4]),
    {
        let dt = self.compute_clamped_dt();
        self.folders.tick(dt);

        render_base_scene(gl, dt);

        if let Some(folder) = self.folders.active_folder {
            let mut slot_buf: [Option<FolderEntryView<'_>>; MAX_FOLDER_VIEW_ROWS] =
                [None; MAX_FOLDER_VIEW_ROWS];
            let mut count = 0usize;
            fill_folder_views(folder, &mut slot_buf, &mut count);

            // Compacte en tranche contiguë sur la pile sans allocation heap
            let mut dense: [FolderEntryView<'_>; MAX_FOLDER_VIEW_ROWS] = [FolderEntryView {
                title: "",
                subtitle: "",
                meta_tag: "",
                accent_rgb: [0.7, 0.7, 0.8],
            }; MAX_FOLDER_VIEW_ROWS];
            for i in 0..count {
                if let Some(v) = slot_buf[i].take() {
                    dense[i] = v;
                }
            }

            render_folder_interior(
                gl,
                batcher,
                &self.folders,
                &dense[..count],
                vp_w,
                vp_h,
                draw_text,
            );
        }

        let elapsed = Instant::now().saturating_duration_since(self.last_tick);
        let budget = Duration::from_millis(16);
        if elapsed < budget {
            std::thread::sleep(budget - elapsed);
        }
    }

    pub fn resume_from_external_app(&mut self) {
        self.paused_for_external_app = false;
        self.last_tick = Instant::now();
        self.folders.input_cooldown = 0.15;
    }
}

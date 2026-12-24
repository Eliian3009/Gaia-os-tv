//! GAIA-TV OS — Renderer 3D Hardware OpenGL ES 3.0 Natif (`src/doom_3d.rs`, Étape 2 GAIA-GZDoom).
//! Affiche les vraies cartes WAD (`E1M1`..`MAP32`) en 1080p60 3D natif sur le PowerVR SGX :
//! - Géométrie triangulée (murs, sols, plafonds) texturée depuis `DoomWadTextureManager`
//! - Vrai Freelook vertical 3D (±65° sans Y-shearing), FOV réglable 65..115°
//! - 8 lumières dynamiques temps réel (torches, barils, flash de tir joueur)
//! - Brouillard sectoriel, ciel 360°, caustiques liquides, ACES tonemapping
//! - Collision glissante contre les linedefs + contrôle manette/D-Pad fluide 60 FPS

use gaia_retro::doom_config;
use gaia_retro::wad_entities::{self, Doom3dEntity, BILLBOARD_STRIDE_FLOATS};
use gaia_retro::wad_map::{self, Doom3dMap, VERTEX_STRIDE_FLOATS};
use glow::HasContext;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const WORLD_VS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/doom_3d_world.vert.glsl"));
const WORLD_FS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/doom_3d_world.frag.glsl"));
const SPRITE_VS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/doom_3d_sprite.vert.glsl"));
const SPRITE_FS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/doom_3d_sprite.frag.glsl"));

/// État d'entrée temps réel partagé pour le mode 3D Hardware (bitmask D-Pad/manette + flash tir).
static INPUT_BITS: AtomicU32 = AtomicU32::new(0);
static PULSE_FRAMES: [AtomicU32; 9] = [const { AtomicU32::new(0) }; 9];
static MUZZLE_FLASH_TICKS: AtomicU32 = AtomicU32::new(0);
static USE_REQUESTED: AtomicBool = AtomicBool::new(false);
static FIRE_REQUESTED: AtomicBool = AtomicBool::new(false);
static STAT_HEALTH: AtomicU32 = AtomicU32::new(100);
static STAT_AMMO: AtomicU32 = AtomicU32::new(50);
static STAT_KILLS: AtomicU32 = AtomicU32::new(0);
static STAT_PICKUPS: AtomicU32 = AtomicU32::new(0);

pub fn trigger_use_3d() {
    USE_REQUESTED.store(true, Ordering::Relaxed);
}

pub fn trigger_fire_3d() {
    FIRE_REQUESTED.store(true, Ordering::Relaxed);
    trigger_muzzle_flash();
}

pub fn stats_snapshot() -> (i32, i32, u32, u32) {
    (
        STAT_HEALTH.load(Ordering::Relaxed) as i32,
        STAT_AMMO.load(Ordering::Relaxed) as i32,
        STAT_KILLS.load(Ordering::Relaxed),
        STAT_PICKUPS.load(Ordering::Relaxed),
    )
}

pub const BIT_FWD: u32 = 1 << 0;
pub const BIT_BACK: u32 = 1 << 1;
pub const BIT_TURN_L: u32 = 1 << 2;
pub const BIT_TURN_R: u32 = 1 << 3;
pub const BIT_STRAFE_L: u32 = 1 << 4;
pub const BIT_STRAFE_R: u32 = 1 << 5;
pub const BIT_LOOK_UP: u32 = 1 << 6;
pub const BIT_LOOK_DOWN: u32 = 1 << 7;
pub const BIT_SPRINT: u32 = 1 << 8;

pub fn set_input_bit(bit: u32, pressed: bool) {
    if pressed {
        INPUT_BITS.fetch_or(bit, Ordering::Relaxed);
    } else {
        INPUT_BITS.fetch_and(!bit, Ordering::Relaxed);
    }
}

pub fn pulse_input_bit(bit: u32, frames: u32) {
    let idx = bit.trailing_zeros() as usize;
    if idx < PULSE_FRAMES.len() {
        PULSE_FRAMES[idx].store(frames, Ordering::Relaxed);
    }
}

pub fn clear_inputs() {
    INPUT_BITS.store(0, Ordering::Relaxed);
    for p in &PULSE_FRAMES {
        p.store(0, Ordering::Relaxed);
    }
}

pub fn trigger_muzzle_flash() {
    MUZZLE_FLASH_TICKS.store(12, Ordering::Relaxed);
}

fn mat4_perspective(fov_y_rad: f32, aspect: f32, z_near: f32, z_far: f32) -> [f32; 16] {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    let nf = 1.0 / (z_near - z_far);
    [
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (z_far + z_near) * nf, -1.0,
        0.0, 0.0, 2.0 * z_far * z_near * nf, 0.0,
    ]
}

fn mat4_look_dir(eye: [f32; 3], yaw: f32, pitch: f32) -> [f32; 16] {
    let cp = pitch.cos();
    let fx = yaw.cos() * cp;
    let fy = pitch.sin();
    let fz = yaw.sin() * cp;
    let f_len = (fx * fx + fy * fy + fz * fz).sqrt().max(1e-6);
    let f = [fx / f_len, fy / f_len, fz / f_len];

    // right = normalize(cross(f, up))
    let rx = -f[2];
    let ry = 0.0;
    let rz = f[0];
    let r_len = (rx * rx + rz * rz).sqrt().max(1e-6);
    let r = [rx / r_len, ry, rz / r_len];

    // up = cross(r, f)
    let u = [
        r[1] * f[2] - r[2] * f[1],
        r[2] * f[0] - r[0] * f[2],
        r[0] * f[1] - r[1] * f[0],
    ];

    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    [
        r[0], u[0], -f[0], 0.0,
        r[1], u[1], -f[1], 0.0,
        r[2], u[2], -f[2], 0.0,
        -dot(r, eye), -dot(u, eye), dot(f, eye), 1.0,
    ]
}

fn mat4_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = a[row] * b[col * 4]
                + a[4 + row] * b[col * 4 + 1]
                + a[8 + row] * b[col * 4 + 2]
                + a[12 + row] * b[col * 4 + 3];
        }
    }
    out
}

pub struct Doom3dRenderer {
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_view_proj: Option<glow::UniformLocation>,
    u_cam_pos: Option<glow::UniformLocation>,
    u_time: Option<glow::UniformLocation>,
    u_render_opts: Option<glow::UniformLocation>,
    u_light_pos: [Option<glow::UniformLocation>; 8],
    u_light_col: [Option<glow::UniformLocation>; 8],
    sprite_prog: glow::Program,
    sprite_vao: glow::VertexArray,
    sprite_vbo: glow::Buffer,
    u_sp_view_proj: Option<glow::UniformLocation>,
    u_sp_cam_pos: Option<glow::UniformLocation>,
    u_sp_time: Option<glow::UniformLocation>,
    u_sp_render_opts: Option<glow::UniformLocation>,
    entities: Vec<Doom3dEntity>,
    sprite_verts: Vec<f32>,
    sprite_order: Vec<(f32, usize)>,
    pickup_count: u32,
    doors_opened: u32,
    health: i32,
    ammo: i32,
    kills: u32,
    map: Doom3dMap,
    loaded_wad: Option<String>,
    cam_pos: [f32; 3],
    cam_yaw: f32,
    cam_pitch: f32,
    last_time: f32,
    gpu_uploaded: bool,
}

impl Doom3dRenderer {
    /// Initialise le pipeline GLES 3.0 3D natif (monde triangulé + billboards d'entités).
    ///
    /// # Safety
    /// Le contexte OpenGL ES 3.0 `gl` doit être courant sur le thread appelant.
    pub unsafe fn new(gl: &glow::Context) -> Self {
        let vs = gl.create_shader(glow::VERTEX_SHADER).expect("doom3d vs");
        gl.shader_source(vs, WORLD_VS);
        gl.compile_shader(vs);
        if !gl.get_shader_compile_status(vs) {
            log::error!("GAIA-DOOM-3D world VS: {}", gl.get_shader_info_log(vs));
        }
        let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("doom3d fs");
        gl.shader_source(fs, WORLD_FS);
        gl.compile_shader(fs);
        if !gl.get_shader_compile_status(fs) {
            log::error!("GAIA-DOOM-3D world FS: {}", gl.get_shader_info_log(fs));
        }
        let program = gl.create_program().expect("doom3d prog");
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        gl.use_program(Some(program));
        if let Some(loc) = gl.get_uniform_location(program, "u_wad_atlas") {
            gl.uniform_1_i32(Some(&loc), 0);
        }
        let u_view_proj = gl.get_uniform_location(program, "u_view_proj");
        let u_cam_pos = gl.get_uniform_location(program, "u_cam_pos");
        let u_time = gl.get_uniform_location(program, "u_time");
        let u_render_opts = gl.get_uniform_location(program, "u_render_opts");
        let u_light_pos = std::array::from_fn(|i| {
            gl.get_uniform_location(program, &format!("u_light_pos_rad[{}]", i))
        });
        let u_light_col = std::array::from_fn(|i| {
            gl.get_uniform_location(program, &format!("u_light_col[{}]", i))
        });

        let vao = gl.create_vertex_array().expect("doom3d vao");
        let vbo = gl.create_buffer().expect("doom3d vbo");
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let stride = (VERTEX_STRIDE_FLOATS * std::mem::size_of::<f32>()) as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 3 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 5 * 4);
        gl.bind_vertex_array(None);

        // Pipeline billboards d'entités 3D (torches, barils, ennemis, items, décors)
        let svs = gl.create_shader(glow::VERTEX_SHADER).expect("doom3d sprite vs");
        gl.shader_source(svs, SPRITE_VS);
        gl.compile_shader(svs);
        if !gl.get_shader_compile_status(svs) {
            log::error!("GAIA-DOOM-3D sprite VS: {}", gl.get_shader_info_log(svs));
        }
        let sfs = gl.create_shader(glow::FRAGMENT_SHADER).expect("doom3d sprite fs");
        gl.shader_source(sfs, SPRITE_FS);
        gl.compile_shader(sfs);
        if !gl.get_shader_compile_status(sfs) {
            log::error!("GAIA-DOOM-3D sprite FS: {}", gl.get_shader_info_log(sfs));
        }
        let sprite_prog = gl.create_program().expect("doom3d sprite prog");
        gl.attach_shader(sprite_prog, svs);
        gl.attach_shader(sprite_prog, sfs);
        gl.link_program(sprite_prog);
        if !gl.get_program_link_status(sprite_prog) {
            log::error!("GAIA-DOOM-3D sprite link: {}", gl.get_program_info_log(sprite_prog));
        }
        gl.delete_shader(svs);
        gl.delete_shader(sfs);

        let u_sp_view_proj = gl.get_uniform_location(sprite_prog, "u_view_proj");
        let u_sp_cam_pos = gl.get_uniform_location(sprite_prog, "u_cam_pos");
        let u_sp_time = gl.get_uniform_location(sprite_prog, "u_time");
        let u_sp_render_opts = gl.get_uniform_location(sprite_prog, "u_render_opts");

        let sprite_vao = gl.create_vertex_array().expect("doom3d sprite vao");
        let sprite_vbo = gl.create_buffer().expect("doom3d sprite vbo");
        gl.bind_vertex_array(Some(sprite_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(sprite_vbo));
        let sp_stride = (BILLBOARD_STRIDE_FLOATS * std::mem::size_of::<f32>()) as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, sp_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, sp_stride, 3 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 3, glow::FLOAT, false, sp_stride, 5 * 4);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 2, glow::FLOAT, false, sp_stride, 8 * 4);
        gl.bind_vertex_array(None);

        let map = wad_map::build_procedural_hangar_map();
        let entities = wad_entities::build_procedural_hangar_entities();
        let cam_pos = map.spawn_pos;
        let cam_yaw = map.spawn_yaw;

        Self {
            program,
            vao,
            vbo,
            u_view_proj,
            u_cam_pos,
            u_time,
            u_render_opts,
            u_light_pos,
            u_light_col,
            sprite_prog,
            sprite_vao,
            sprite_vbo,
            u_sp_view_proj,
            u_sp_cam_pos,
            u_sp_time,
            u_sp_render_opts,
            entities,
            sprite_verts: Vec::with_capacity(64 * 6 * BILLBOARD_STRIDE_FLOATS),
            sprite_order: Vec::with_capacity(64),
            pickup_count: 0,
            doors_opened: 0,
            health: 100,
            ammo: 50,
            kills: 0,
            map,
            loaded_wad: None,
            cam_pos,
            cam_yaw,
            cam_pitch: 0.0,
            last_time: 0.0,
            gpu_uploaded: false,
        }
    }

    /// Charge une carte WAD (ou bascule vers une nouvelle map demandée) et téléverse son VBO GPU.
    ///
    /// # Safety
    /// Le contexte OpenGL ES 3.0 `gl` doit être courant.
    pub unsafe fn ensure_map_loaded(
        &mut self,
        gl: &glow::Context,
        wad_tex_array: glow::Texture,
        wad_path: Option<&str>,
        name_to_layer: &mut HashMap<String, u8>,
    ) {
        let pending_map = doom_config::take_pending_3d_map();
        let wad_changed = wad_path.is_some() && self.loaded_wad.as_deref() != wad_path;

        if pending_map.is_some() || wad_changed || !self.gpu_uploaded {
            if let Some(wp) = wad_path {
                if pending_map.is_some() || wad_changed {
                    crate::wad_textures::DoomWadTextureManager::reload_wad_atlas_for_map(
                        gl,
                        wad_tex_array,
                        wp,
                        pending_map.as_deref(),
                        name_to_layer,
                    );
                }
                match wad_map::load_wad_3d_map(Path::new(wp), pending_map.as_deref(), name_to_layer) {
                    Ok(loaded) => {
                        let fallback_y = loaded.floor_tris.first().map(|t| t.y).unwrap_or(0.0);
                        let entities = wad_entities::load_wad_entities_for_map(
                            Path::new(wp),
                            &loaded.map_name,
                            |x, z| loaded.floor_height_at(x, z).unwrap_or(fallback_y),
                        )
                        .unwrap_or_else(|e| {
                            log::warn!("GAIA-DOOM-3D : Entités WAD indisponibles ({}), repli vide", e);
                            Vec::new()
                        });
                        log::info!(
                            "GAIA-DOOM-3D : Carte '{}' chargée ({} sommets, {} secteurs, {} lumières dynamiques, {} entités 3D)",
                            loaded.map_name,
                            loaded.vertex_count,
                            loaded.sector_count,
                            loaded.lights.len(),
                            entities.len()
                        );
                        doom_config::set_active_map_label(&loaded.map_name);
                        self.cam_pos = loaded.spawn_pos;
                        self.cam_yaw = loaded.spawn_yaw;
                        self.cam_pitch = 0.0;
                        self.map = loaded;
                        self.entities = entities;
                        self.pickup_count = 0;
                        self.doors_opened = 0;
                        self.health = 100;
                        self.ammo = 50;
                        self.kills = 0;
                        STAT_HEALTH.store(100, Ordering::Relaxed);
                        STAT_AMMO.store(50, Ordering::Relaxed);
                        STAT_KILLS.store(0, Ordering::Relaxed);
                        STAT_PICKUPS.store(0, Ordering::Relaxed);
                        self.loaded_wad = Some(wp.to_string());
                    }
                    Err(e) => {
                        log::warn!("GAIA-DOOM-3D : Repli arène Hangar 3D ({})", e);
                        if !self.gpu_uploaded {
                            self.map = wad_map::build_procedural_hangar_map();
                            self.entities = wad_entities::build_procedural_hangar_entities();
                            self.pickup_count = 0;
                            self.doors_opened = 0;
                            self.health = 100;
                            self.ammo = 50;
                            self.kills = 0;
                            self.cam_pos = self.map.spawn_pos;
                            self.cam_yaw = self.map.spawn_yaw;
                        }
                    }
                }
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            let byte_slice = std::slice::from_raw_parts(
                self.map.vertices.as_ptr() as *const u8,
                self.map.vertices.len() * std::mem::size_of::<f32>(),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, byte_slice, glow::STATIC_DRAW);
            self.gpu_uploaded = true;
        }
    }

    fn step_camera(&mut self, dt: f32) {
        let mut bits = INPUT_BITS.load(Ordering::Relaxed);
        for (i, pf) in PULSE_FRAMES.iter().enumerate() {
            let rem = pf.load(Ordering::Relaxed);
            if rem > 0 {
                bits |= 1u32 << i;
                pf.store(rem - 1, Ordering::Relaxed);
            }
        }
        let speed = if (bits & BIT_SPRINT) != 0 { 9.5 } else { 5.8 };
        let turn_speed = 2.25;

        if (bits & BIT_TURN_L) != 0 {
            self.cam_yaw -= turn_speed * dt;
        }
        if (bits & BIT_TURN_R) != 0 {
            self.cam_yaw += turn_speed * dt;
        }
        if doom_config::is_freelook() {
            if (bits & BIT_LOOK_UP) != 0 {
                self.cam_pitch = (self.cam_pitch + 1.65 * dt).clamp(-1.12, 1.12);
            }
            if (bits & BIT_LOOK_DOWN) != 0 {
                self.cam_pitch = (self.cam_pitch - 1.65 * dt).clamp(-1.12, 1.12);
            }
        } else {
            self.cam_pitch *= 0.85;
        }

        let fx = self.cam_yaw.cos();
        let fz = self.cam_yaw.sin();
        let rx = -fz;
        let rz = fx;
        let mut mx = 0.0f32;
        let mut mz = 0.0f32;
        if (bits & BIT_FWD) != 0 {
            mx += fx;
            mz += fz;
        }
        if (bits & BIT_BACK) != 0 {
            mx -= fx;
            mz -= fz;
        }
        if (bits & BIT_STRAFE_R) != 0 {
            mx += rx;
            mz += rz;
        }
        if (bits & BIT_STRAFE_L) != 0 {
            mx -= rx;
            mz -= rz;
        }
        let len = (mx * mx + mz * mz).sqrt();
        if len > 0.01 {
            let nx = self.cam_pos[0] + (mx / len) * speed * dt;
            let nz = self.cam_pos[2] + (mz / len) * speed * dt;
            if !self.collides(nx, self.cam_pos[2]) {
                self.cam_pos[0] = nx;
            }
            if !self.collides(self.cam_pos[0], nz) {
                self.cam_pos[2] = nz;
            }
        }
        // Suivi fluide de la hauteur réelle du secteur sous la caméra (escaliers/plateformes)
        if let Some(fy) = self.map.floor_height_at(self.cam_pos[0], self.cam_pos[2]) {
            let target_y = fy + 41.0 * gaia_retro::wad_map::DOOM_SCALE;
            self.cam_pos[1] += (target_y - self.cam_pos[1]) * (dt * 12.0).min(1.0);
        }
        // Collecte automatique des pickups 3D proches (rayon < 0.95 m)
        let (cx, cz) = (self.cam_pos[0], self.cam_pos[2]);
        for ent in &mut self.entities {
            if !ent.collected && ent.kind.is_pickup() {
                let dx = cx - ent.pos[0];
                let dz = cz - ent.pos[2];
                if dx * dx + dz * dz < 0.95 * 0.95 {
                    ent.collected = true;
                    self.pickup_count = self.pickup_count.saturating_add(1);
                    match ent.kind {
                        wad_entities::EntityKind::PickupHealth | wad_entities::EntityKind::PickupArmor => {
                            self.health = (self.health + 25).min(200);
                        }
                        wad_entities::EntityKind::PickupAmmo | wad_entities::EntityKind::PickupWeapon => {
                            self.ammo = (self.ammo + 12).min(200);
                        }
                        _ => {}
                    }
                    STAT_HEALTH.store(self.health.max(0) as u32, Ordering::Relaxed);
                    STAT_AMMO.store(self.ammo.max(0) as u32, Ordering::Relaxed);
                    STAT_PICKUPS.store(self.pickup_count, Ordering::Relaxed);
                    let _ = crate::doom_sfx::play("DSITEMUP", 0.70);
                    crate::notif_toast::push(
                        &format!("[GZDoom] Santé {} · Mun. {} ({})", self.health, self.ammo, self.pickup_count),
                        crate::notif_toast::NotifKind::Success,
                    );
                }
            }
        }
        // Tir hitscan 3D (ennemis & barils explosifs avec splash)
        if FIRE_REQUESTED.swap(false, Ordering::Relaxed) {
            if self.ammo > 0 {
                self.ammo -= 1;
                STAT_AMMO.store(self.ammo.max(0) as u32, Ordering::Relaxed);
                let _ = crate::doom_sfx::play("DSPISTOL", 0.80);
                if let Some(res) = wad_entities::fire_hitscan_3d(&mut self.entities, self.cam_pos, self.cam_yaw, 15) {
                    if res.destroyed {
                        if res.kind == wad_entities::EntityKind::Barrel {
                            let _ = crate::doom_sfx::play("DSBAREXP", 0.90);
                            self.kills = self.kills.saturating_add(res.splash_kills);
                            crate::notif_toast::push(
                                &format!("[GZDoom] Baril explosé ! +{} kill(s)", res.splash_kills),
                                crate::notif_toast::NotifKind::Success,
                            );
                        } else {
                            self.kills = self.kills.saturating_add(1);
                            let _ = crate::doom_sfx::play("DSPODTH1", 0.80);
                            crate::notif_toast::push(
                                &format!("[GZDoom] Ennemi vaincu ({})", self.kills),
                                crate::notif_toast::NotifKind::Success,
                            );
                        }
                        STAT_KILLS.store(self.kills, Ordering::Relaxed);
                    } else {
                        let _ = crate::doom_sfx::play("DSPOPAIN", 0.65);
                    }
                }
            } else {
                crate::notif_toast::push("[GZDoom] Munitions vides", crate::notif_toast::NotifKind::Warning);
            }
        }
        wad_entities::step_entity_feedback(&mut self.entities, dt);
        // Interaction porte USE en 3D (ouvre le linedef porte bloquant le plus proche <= 3.0 m)
        if USE_REQUESTED.swap(false, Ordering::Relaxed) {
            let mut best: Option<(f32, usize)> = None;
            for (i, w) in self.map.walls.iter().enumerate() {
                if !w.blocking || !w.is_door {
                    continue;
                }
                let vx = w.x2 - w.x1;
                let vz = w.z2 - w.z1;
                let l2 = vx * vx + vz * vz;
                let t = if l2 < 1e-6 { 0.0 } else { (((cx - w.x1) * vx + (cz - w.z1) * vz) / l2).clamp(0.0, 1.0) };
                let dx = cx - (w.x1 + t * vx);
                let dz = cz - (w.z1 + t * vz);
                let d2 = dx * dx + dz * dz;
                if d2 < 9.0 && best.is_none_or(|(bd, _)| d2 < bd) {
                    best = Some((d2, i));
                }
            }
            if let Some((_, idx)) = best {
                self.map.walls[idx].blocking = false;
                self.doors_opened = self.doors_opened.saturating_add(1);
                let _ = crate::doom_sfx::play("DSDOROPN", 0.80);
                crate::notif_toast::push(
                    &format!("[GZDoom] Porte ouverte ({})", self.doors_opened),
                    crate::notif_toast::NotifKind::Success,
                );
            }
        }
    }

    fn collides(&self, x: f32, z: f32) -> bool {
        let r2 = 0.48 * 0.48;
        for w in &self.map.walls {
            if !w.blocking {
                continue;
            }
            let vx = w.x2 - w.x1;
            let vz = w.z2 - w.z1;
            let l2 = vx * vx + vz * vz;
            if l2 < 1e-6 {
                continue;
            }
            let t = (((x - w.x1) * vx + (z - w.z1) * vz) / l2).clamp(0.0, 1.0);
            let px = w.x1 + t * vx;
            let pz = w.z1 + t * vz;
            let dx = x - px;
            let dz = z - pz;
            if dx * dx + dz * dz < r2 {
                return true;
            }
        }
        false
    }

    /// Rend la scène 3D complète en 1920×1080 OpenGL ES 3.0.
    ///
    /// # Safety
    /// Le contexte OpenGL ES 3.0 `gl` doit être courant.
    pub unsafe fn draw_3d_frame(
        &mut self,
        gl: &glow::Context,
        time: f32,
        wad_tex_array: glow::Texture,
        wad_path: Option<&str>,
        name_to_layer: &mut HashMap<String, u8>,
    ) {
        self.ensure_map_loaded(gl, wad_tex_array, wad_path, name_to_layer);

        let dt = if self.last_time > 0.0 {
            (time - self.last_time).clamp(0.001, 0.05)
        } else {
            1.0 / 60.0
        };
        self.last_time = time;
        self.step_camera(dt);

        let cfg = doom_config::snapshot();
        let fov_rad = (cfg.fov_deg as f32).to_radians();
        let aspect = if cfg.widescreen { 16.0 / 9.0 } else { 4.0 / 3.0 };
        let proj = mat4_perspective(fov_rad, aspect, 0.12, 180.0);
        let view = mat4_look_dir(self.cam_pos, self.cam_yaw, self.cam_pitch);
        let vp = mat4_mul(&proj, &view);

        gl.viewport(0, 0, 1920, 1080);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LESS);
        gl.clear_color(0.03, 0.035, 0.05, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

        gl.use_program(Some(self.program));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(wad_tex_array));

        if let Some(loc) = &self.u_view_proj {
            gl.uniform_matrix_4_f32_slice(Some(loc), false, &vp);
        }
        if let Some(loc) = &self.u_cam_pos {
            gl.uniform_3_f32(Some(loc), self.cam_pos[0], self.cam_pos[1], self.cam_pos[2]);
        }
        if let Some(loc) = &self.u_time {
            gl.uniform_1_f32(Some(loc), time);
        }
        if let Some(loc) = &self.u_render_opts {
            gl.uniform_4_f32(
                Some(loc),
                cfg.bloom_pct as f32 / 100.0,
                cfg.gamma_pct as f32 / 100.0,
                if cfg.dyn_lights { 1.0 } else { 0.0 },
                if cfg.fog { 1.0 } else { 0.0 },
            );
        }

        // Sélectionne jusqu'à 7 lumières proches du joueur + slot 7 réservé au flash de tir dynamique.
        let mut sorted: Vec<(f32, usize)> = self
            .map
            .lights
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let dx = l.pos[0] - self.cam_pos[0];
                let dz = l.pos[2] - self.cam_pos[2];
                (dx * dx + dz * dz, i)
            })
            .collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

        for slot in 0..7 {
            if let Some(&(_, idx)) = sorted.get(slot) {
                let l = &self.map.lights[idx];
                let flicker = 0.86 + 0.14 * (time * 8.5 + l.flicker_phase).sin();
                if let Some(loc) = &self.u_light_pos[slot] {
                    gl.uniform_4_f32(Some(loc), l.pos[0], l.pos[1], l.pos[2], l.radius);
                }
                if let Some(loc) = &self.u_light_col[slot] {
                    gl.uniform_4_f32(Some(loc), l.color[0], l.color[1], l.color[2], flicker);
                }
            } else if let Some(loc) = &self.u_light_pos[slot] {
                gl.uniform_4_f32(Some(loc), 0.0, 0.0, 0.0, 0.0);
            }
        }

        // Slot 7 : flash dynamique de l'arme du joueur
        let flash = MUZZLE_FLASH_TICKS.load(Ordering::Relaxed);
        if flash > 0 {
            MUZZLE_FLASH_TICKS.store(flash - 1, Ordering::Relaxed);
            let intensity = (flash as f32 / 12.0) * 1.4;
            let fx = self.cam_pos[0] + self.cam_yaw.cos() * 0.8;
            let fz = self.cam_pos[2] + self.cam_yaw.sin() * 0.8;
            if let Some(loc) = &self.u_light_pos[7] {
                gl.uniform_4_f32(Some(loc), fx, self.cam_pos[1] - 0.15, fz, 9.5);
            }
            if let Some(loc) = &self.u_light_col[7] {
                gl.uniform_4_f32(Some(loc), 1.0, 0.72, 0.28, intensity);
            }
        } else if let Some(loc) = &self.u_light_pos[7] {
            gl.uniform_4_f32(Some(loc), 0.0, 0.0, 0.0, 0.0);
        }

        gl.bind_vertex_array(Some(self.vao));
        gl.draw_arrays(glow::TRIANGLES, 0, self.map.vertex_count as i32);
        gl.bind_vertex_array(None);

        // Passe billboards 3D (entités triées back-to-front, alpha blending sans discard)
        let sp_count = wad_entities::build_billboard_vertices(
            &self.entities,
            self.cam_pos,
            self.cam_yaw,
            time,
            &mut self.sprite_verts,
            &mut self.sprite_order,
        );
        if sp_count > 0 {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.use_program(Some(self.sprite_prog));
            if let Some(loc) = &self.u_sp_view_proj {
                gl.uniform_matrix_4_f32_slice(Some(loc), false, &vp);
            }
            if let Some(loc) = &self.u_sp_cam_pos {
                gl.uniform_3_f32(Some(loc), self.cam_pos[0], self.cam_pos[1], self.cam_pos[2]);
            }
            if let Some(loc) = &self.u_sp_time {
                gl.uniform_1_f32(Some(loc), time);
            }
            if let Some(loc) = &self.u_sp_render_opts {
                gl.uniform_4_f32(
                    Some(loc),
                    cfg.bloom_pct as f32 / 100.0,
                    cfg.gamma_pct as f32 / 100.0,
                    if cfg.dyn_lights { 1.0 } else { 0.0 },
                    if cfg.fog { 1.0 } else { 0.0 },
                );
            }
            gl.bind_vertex_array(Some(self.sprite_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.sprite_vbo));
            let sp_bytes = std::slice::from_raw_parts(
                self.sprite_verts.as_ptr() as *const u8,
                self.sprite_verts.len() * std::mem::size_of::<f32>(),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, sp_bytes, glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, sp_count as i32);
            gl.bind_vertex_array(None);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
        }
    }
}

/// Dessine le HUD 3D intégré (viseur central + bandeau bas Santé/Mun./Kills/Objets/Carte) en 0-alloc.
///
/// # Safety
/// Le contexte OpenGL ES 3.0 `gl` doit être courant sur le thread appelant.
pub unsafe fn draw_3d_hud(
    gl: &glow::Context,
    batcher: &mut crate::renderer::ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    vp_w: f32,
    vp_h: f32,
) {
    let cfg = doom_config::snapshot();
    let (health, ammo, kills, pickups) = stats_snapshot();
    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;

    gl.disable(glow::DEPTH_TEST);
    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    batcher.begin();

    // 1. Viseur 3D central (crosshair 1=croix verte, 2=point cyan, 3=réticule ambre)
    let cx = vp_w * 0.5;
    let cy = vp_h * 0.5;
    match cfg.crosshair {
        1 => {
            let col = [0.22, 0.96, 0.42, 0.92];
            let arm = 10.0 * sx;
            let gap = 4.0 * sx;
            let th = 2.0 * sy;
            batcher.push_px_quad(cx - gap - arm, cy - th * 0.5, arm, th, vp_w, vp_h, col);
            batcher.push_px_quad(cx + gap, cy - th * 0.5, arm, th, vp_w, vp_h, col);
            batcher.push_px_quad(cx - th * 0.5, cy - gap - arm, th, arm, vp_w, vp_h, col);
            batcher.push_px_quad(cx - th * 0.5, cy + gap, th, arm, vp_w, vp_h, col);
        }
        2 => {
            let s = 6.0 * sx;
            batcher.push_px_quad(cx - s * 0.5, cy - s * 0.5, s, s, vp_w, vp_h, [0.25, 0.92, 1.0, 0.95]);
        }
        3 => {
            let col = [0.98, 0.78, 0.24, 0.90];
            let r = 14.0 * sx;
            let th = 2.0 * sy;
            batcher.push_px_quad(cx - r, cy - r, r * 2.0, th, vp_w, vp_h, col);
            batcher.push_px_quad(cx - r, cy + r - th, r * 2.0, th, vp_w, vp_h, col);
            batcher.push_px_quad(cx - r, cy - r, th, r * 2.0, vp_w, vp_h, col);
            batcher.push_px_quad(cx + r - th, cy - r, th, r * 2.0, vp_w, vp_h, col);
        }
        _ => {}
    }

    // 2. Bandeau HUD bas translucide + liseré supérieur accent
    let bar_h = 68.0 * sy;
    let bar_y = vp_h - bar_h - 18.0 * sy;
    let bar_x = 40.0 * sx;
    let bar_w = vp_w - 80.0 * sx;
    batcher.push_px_quad(bar_x, bar_y, bar_w, bar_h, vp_w, vp_h, [0.03, 0.045, 0.08, 0.80]);
    batcher.push_px_quad(bar_x, bar_y, bar_w, 2.0 * sy, vp_w, vp_h, [0.92, 0.44, 0.22, 0.90]);
    batcher.flush(gl);

    // 3. Compteurs 0-alloc
    let hp_col = if health >= 50 {
        [0.34, 0.96, 0.54, 1.0]
    } else if health >= 25 {
        [0.98, 0.78, 0.26, 1.0]
    } else {
        [0.98, 0.34, 0.28, 1.0]
    };
    let mut b_hp = [0u8; 32];
    let mut b_ammo = [0u8; 32];
    let mut b_kills = [0u8; 32];
    let mut b_pick = [0u8; 32];
    let mut b_map = [0u8; 40];
    let t_hp = crate::renderer::fmt_stack_str(&mut b_hp, format_args!("SANTÉ {}%", health));
    let t_ammo = crate::renderer::fmt_stack_str(&mut b_ammo, format_args!("MUN. {}", ammo));
    let t_kills = crate::renderer::fmt_stack_str(&mut b_kills, format_args!("KILLS {}", kills));
    let t_pick = crate::renderer::fmt_stack_str(&mut b_pick, format_args!("OBJETS {}", pickups));
    let t_map = crate::renderer::fmt_stack_str(&mut b_map, format_args!("CARTE : {}", cfg.active_map));

    fonts.begin();
    let ty = bar_y + 20.0 * sy;
    fonts.queue_text(t_hp, bar_x + 28.0 * sx, ty, 24.0 * sy, vp_w, vp_h, hp_col);
    fonts.queue_text(t_ammo, bar_x + 230.0 * sx, ty, 24.0 * sy, vp_w, vp_h, [0.98, 0.86, 0.42, 1.0]);
    fonts.queue_text(t_kills, bar_x + 410.0 * sx, ty, 24.0 * sy, vp_w, vp_h, [0.98, 0.56, 0.36, 1.0]);
    fonts.queue_text(t_pick, bar_x + 590.0 * sx, ty, 24.0 * sy, vp_w, vp_h, [0.48, 0.88, 1.0, 1.0]);
    fonts.queue_text(t_map, bar_x + 810.0 * sx, ty + 2.0 * sy, 20.0 * sy, vp_w, vp_h, [0.92, 0.94, 0.98, 0.94]);
    let hint = "[D-PAD] Bouger · [OK] Porte · [X/RT] Tir · [B] Quitter";
    let hw = fonts.measure_text(hint, 16.0 * sy);
    fonts.queue_text(hint, bar_x + bar_w - hw - 26.0 * sx, ty + 4.0 * sy, 16.0 * sy, vp_w, vp_h, [0.76, 0.82, 0.92, 0.88]);
    fonts.flush(gl);

    gl.enable(glow::DEPTH_TEST);
}

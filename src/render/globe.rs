//! GAIA-TV OS — Rendu OpenGL ES 3.2 du Globe Solaire & Planétarium (`src/render/globe.rs`, Lot 10.8)
//! Séparé des calculs astronomiques purs (`crate::astro::ephemeris`).

use crate::astro::ephemeris::*;
use glow::HasContext;
use std::fs::File;
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SOLAR_GLOBE_VERT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/solar_globe.vert.glsl"));

/// Fragment shader GLSL ES 3.2 sans `discard` (compatible HSR PowerVR BXE-4-32).
/// Utilise une texture ETC2 optionnelle (`u_has_earth_tex`) avec repli procédural léger.
pub const SOLAR_GLOBE_FRAG: &str = SOLAR_WORLDMAP_FRAG;

/// Fragment shader GLSL ES 3.2 haute fidélité (0 discard, HSR PowerVR préservé).
/// Relief par bump-mapping temps réel, océans spéculaires, nuages FBM avec ombres portées,
/// atmosphère de Rayleigh + terminateur ambré, aurores polaires, Lune Lommel-Seeliger avec cratères,
/// morphing fluide Globe 3D <-> Mappemonde plate (6 continents), et tone-mapping ACES Filmic.
pub const SOLAR_WORLDMAP_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/solar_worldmap.frag.glsl"));


pub const SOLAR_SYSTEM_FRAG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/solar_system.frag.glsl"));

pub struct SolarGlobeRenderer {
    program: glow::Program,
    sys_program: glow::Program,
    earth_day_tex: glow::Texture,
    earth_night_tex: glow::Texture,
    owns_earth_textures: bool,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_earth_day: Option<glow::UniformLocation>,
    u_earth_night: Option<glow::UniformLocation>,
    u_aspect: Option<glow::UniformLocation>,
    u_time: Option<glow::UniformLocation>,
    u_cam_pos: Option<glow::UniformLocation>,
    u_forward: Option<glow::UniformLocation>,
    u_right: Option<glow::UniformLocation>,
    u_up: Option<glow::UniformLocation>,
    u_cam_lat: Option<glow::UniformLocation>,
    u_cam_lon: Option<glow::UniformLocation>,
    u_cam_dist: Option<glow::UniformLocation>,
    u_map_morph: Option<glow::UniformLocation>,
    u_sun_dir: Option<glow::UniformLocation>,
    u_moon_pos: Option<glow::UniformLocation>,
    sys_u_aspect: Option<glow::UniformLocation>,
    sys_u_time: Option<glow::UniformLocation>,
    sys_u_cam_pos: Option<glow::UniformLocation>,
    sys_u_forward: Option<glow::UniformLocation>,
    sys_u_right: Option<glow::UniformLocation>,
    sys_u_up: Option<glow::UniformLocation>,
    sys_u_planets: Option<glow::UniformLocation>,
    sys_u_night_dim: Option<glow::UniformLocation>,
    u_solar_mode: Option<glow::UniformLocation>,
    u_planets: Option<glow::UniformLocation>,
    u_beacon_latlon: Option<glow::UniformLocation>,
    u_beacon_color: Option<glow::UniformLocation>,
    u_shockwave_t: Option<glow::UniformLocation>,
    u_night_dim: Option<glow::UniformLocation>,
    u_prev_gps: Option<glow::UniformLocation>,
    u_arc_progress: Option<glow::UniformLocation>,
    u_target_gps: Option<glow::UniformLocation>,
}

/// Charge une texture ETC2 RGB8 (ex: 1024x512 = 262_144 octets) si présente sur le stockage.
/// Retourne `true` si la texture compressée a été envoyée au GPU.
pub unsafe fn upload_etc2_texture(
    gl: &glow::Context,
    texture: glow::Texture,
    width: i32,
    height: i32,
    expected_bytes: usize,
    paths: &[&str],
    scratch: &mut [u8],
) -> bool {
    if scratch.len() < expected_bytes {
        return false;
    }

    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

    for &p in paths {
        if let Ok(mut f) = File::open(p) {
            if let Ok(read_n) = f.read(&mut scratch[..expected_bytes]) {
                if read_n == expected_bytes {
                    gl.compressed_tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::COMPRESSED_RGB8_ETC2 as i32,
                        width,
                        height,
                        0,
                        expected_bytes as i32,
                        &scratch[..expected_bytes],
                    );
                    log::info!("GAIA-ETC2 : Texture chargée avec succès depuis {}", p);
                    return true;
                }
            }
        }
    }
    false
}

impl SolarGlobeRenderer {
    unsafe fn load_rgb_tex(gl: &glow::Context, tex: glow::Texture, candidates: &[&str]) {
        const RGB_1K: usize = 1024 * 512 * 3;
        const RGB_2K: usize = 2048 * 1024 * 3;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        for &p in candidates {
            if let Ok(bytes) = std::fs::read(p) {
                let (w, h, sz) = if bytes.len() >= RGB_2K {
                    (2048, 1024, RGB_2K)
                } else if bytes.len() >= RGB_1K {
                    (1024, 512, RGB_1K)
                } else {
                    continue;
                };
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGB8 as i32,
                    w,
                    h,
                    0,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    Some(&bytes[..sz]),
                );
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                log::info!("GAIA-SOLAR-RGB : Texture {}x{} chargée depuis {}", w, h, p);
                return;
            }
        }
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        let dummy = vec![12u8; RGB_1K];
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB8 as i32, 1024, 512, 0, glow::RGB, glow::UNSIGNED_BYTE, Some(&dummy));
    }

    unsafe fn load_etc2_tex(gl: &glow::Context, tex: glow::Texture, candidates: &[&str], scratch: &mut [u8]) {
        let loaded = upload_etc2_texture(gl, tex, 1024, 512, EARTH_ETC2_BYTES, candidates, scratch);
        if !loaded {
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.compressed_tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::COMPRESSED_RGB8_ETC2 as i32,
                1024,
                512,
                0,
                EARTH_ETC2_BYTES as i32,
                scratch,
            );
        }
    }

    /// Initialise le shader en réutilisant les textures Terre déjà en VRAM (0 doublon).
    pub unsafe fn new_with_shared_textures(
        gl: &glow::Context,
        earth_day_tex: glow::Texture,
        earth_night_tex: glow::Texture,
    ) -> Result<Self, String> {
        Self::new_inner(gl, Some((earth_day_tex, earth_night_tex)))
    }

    /// Initialise le shader et charge les textures ETC2 Jour & Nuit
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        Self::new_inner(gl, None)
    }

    unsafe fn new_inner(
        gl: &glow::Context,
        shared_earth: Option<(glow::Texture, glow::Texture)>,
    ) -> Result<Self, String> {
        let program = crate::shader_cache::load_or_compile_cached_program(
            gl,
            "solar_worldmap_live",
            SOLAR_GLOBE_VERT,
            SOLAR_WORLDMAP_FRAG,
        );
        let sys_program = crate::shader_cache::load_or_compile_cached_program(
            gl,
            "solar_system_3d",
            SOLAR_GLOBE_VERT,
            SOLAR_SYSTEM_FRAG,
        );

        let owns_earth_textures = shared_earth.is_none();
        let (earth_day_tex, earth_night_tex) = if let Some((d, n)) = shared_earth {
            log::info!("GAIA-SOLAR-GLOBE : Textures Terre partagées avec EarthScreensaver (0 doublon VRAM)");
            (d, n)
        } else {
            let d = gl.create_texture()?;
            let n = gl.create_texture()?;
            let mut scratch = vec![0u8; EARTH_ETC2_BYTES];

            if cfg!(target_os = "android") {
                Self::load_etc2_tex(
                    gl,
                    d,
                    &[
                        crate::paths::EARTH_DAY_ETC2,
                        "/sdcard/Android/data/org.gaiatv.gaia/files/earth_day_1024x512.etc2",
                        "/sdcard/Download/earth_day_1024x512.etc2",
                        "src/earth_day_1024x512.etc2",
                    ],
                    &mut scratch,
                );
                scratch.fill(0);
                Self::load_etc2_tex(
                    gl,
                    n,
                    &[
                        crate::paths::EARTH_NIGHT_ETC2,
                        "/sdcard/Android/data/org.gaiatv.gaia/files/earth_night_1024x512.etc2",
                        "/sdcard/Download/earth_night_1024x512.etc2",
                        "src/earth_night_1024x512.etc2",
                    ],
                    &mut scratch,
                );
            } else {
                Self::load_rgb_tex(
                    gl,
                    d,
                    &[
                        "assets/earth_day_2048x1024.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_day_2048x1024.raw_rgb",
                        "assets/earth_day_1024x512.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_day_1024x512.raw_rgb",
                    ],
                );
                Self::load_rgb_tex(
                    gl,
                    n,
                    &[
                        "assets/earth_night_2048x1024.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_night_2048x1024.raw_rgb",
                        "assets/earth_night_1024x512.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_night_1024x512.raw_rgb",
                    ],
                );
            }
            (d, n)
        };

        gl.bind_texture(glow::TEXTURE_2D, None);

        let quad: [f32; 24] = [
            -1.0, -1.0, 0.0, 0.0,
             1.0, -1.0, 1.0, 0.0,
             1.0,  1.0, 1.0, 1.0,
            -1.0, -1.0, 0.0, 0.0,
             1.0,  1.0, 1.0, 1.0,
            -1.0,  1.0, 0.0, 1.0,
        ];

        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(quad.as_ptr() as *const u8, quad.len() * 4);
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        gl.bind_vertex_array(None);

        Ok(Self {
            u_earth_day: gl.get_uniform_location(program, "u_earth_day"),
            u_earth_night: gl.get_uniform_location(program, "u_earth_night"),
            u_aspect: gl.get_uniform_location(program, "u_aspect"),
            u_time: gl.get_uniform_location(program, "u_time"),
            u_cam_pos: gl.get_uniform_location(program, "u_cam_pos"),
            u_forward: gl.get_uniform_location(program, "u_forward"),
            u_right: gl.get_uniform_location(program, "u_right"),
            u_up: gl.get_uniform_location(program, "u_up"),
            u_cam_lat: gl.get_uniform_location(program, "u_cam_lat"),
            u_cam_lon: gl.get_uniform_location(program, "u_cam_lon"),
            u_cam_dist: gl.get_uniform_location(program, "u_cam_dist"),
            u_map_morph: gl.get_uniform_location(program, "u_map_morph"),
            u_sun_dir: gl.get_uniform_location(program, "u_sun_dir"),
            u_moon_pos: gl.get_uniform_location(program, "u_moon_pos"),
            u_solar_mode: None,
            u_planets: None,
            sys_u_aspect: gl.get_uniform_location(sys_program, "u_aspect"),
            sys_u_time: gl.get_uniform_location(sys_program, "u_time"),
            sys_u_cam_pos: gl.get_uniform_location(sys_program, "u_cam_pos"),
            sys_u_forward: gl.get_uniform_location(sys_program, "u_forward"),
            sys_u_right: gl.get_uniform_location(sys_program, "u_right"),
            sys_u_up: gl.get_uniform_location(sys_program, "u_up"),
            sys_u_planets: gl.get_uniform_location(sys_program, "u_planets"),
            sys_u_night_dim: gl.get_uniform_location(sys_program, "u_night_dim"),
            u_beacon_latlon: gl.get_uniform_location(program, "u_beacon_latlon"),
            u_beacon_color: gl.get_uniform_location(program, "u_beacon_color"),
            u_shockwave_t: gl.get_uniform_location(program, "u_shockwave_t"),
            u_night_dim: gl.get_uniform_location(program, "u_night_dim"),
            u_prev_gps: gl.get_uniform_location(program, "u_prev_gps"),
            u_arc_progress: gl.get_uniform_location(program, "u_arc_progress"),
            u_target_gps: gl.get_uniform_location(program, "u_target_gps"),
            program,
            sys_program,
            earth_day_tex,
            earth_night_tex,
            owns_earth_textures,
            vao,
            vbo,
        })
    }

    /// Rendu en un seul appel GPU sans allocation par frame
    pub unsafe fn render(
        &self,
        gl: &glow::Context,
        state: &SolarGlobeState,
        aspect: f32,
        elapsed_secs: f32,
    ) {
        let ephem = state.compute_ephemeris();

        gl.disable(glow::DEPTH_TEST);
        gl.use_program(Some(self.program));

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.earth_day_tex));
        if let Some(l) = self.u_earth_day.as_ref() { gl.uniform_1_i32(Some(l), 0); }

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.earth_night_tex));
        if let Some(l) = self.u_earth_night.as_ref() { gl.uniform_1_i32(Some(l), 1); }

        if let Some(l) = self.u_aspect.as_ref() { gl.uniform_1_f32(Some(l), aspect.max(0.1)); }
        if let Some(l) = self.u_time.as_ref() { gl.uniform_1_f32(Some(l), elapsed_secs); }

        let clat = state.pitch.cos();
        let slat = state.pitch.sin();
        let cam_lon = std::f32::consts::FRAC_PI_2 - state.yaw;
        let clon = cam_lon.cos();
        let slon = cam_lon.sin();

        let cam_pos = [
            clat * clon * state.cam_dist,
            slat * state.cam_dist,
            clat * slon * state.cam_dist,
        ];
        let norm_cp = (cam_pos[0] * cam_pos[0] + cam_pos[1] * cam_pos[1] + cam_pos[2] * cam_pos[2]).sqrt().max(0.001);
        let forward = [-cam_pos[0] / norm_cp, -cam_pos[1] / norm_cp, -cam_pos[2] / norm_cp];
        let up_ref = if forward[1].abs() < 0.99 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let right = [
            up_ref[1] * forward[2] - up_ref[2] * forward[1],
            up_ref[2] * forward[0] - up_ref[0] * forward[2],
            up_ref[0] * forward[1] - up_ref[1] * forward[0],
        ];
        let norm_r = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(0.001);
        let right = [right[0] / norm_r, right[1] / norm_r, right[2] / norm_r];
        let up = [
            forward[1] * right[2] - forward[2] * right[1],
            forward[2] * right[0] - forward[0] * right[2],
            forward[0] * right[1] - forward[1] * right[0],
        ];

        if let Some(l) = self.u_cam_pos.as_ref() {
            gl.uniform_3_f32(Some(l), cam_pos[0], cam_pos[1], cam_pos[2]);
        }
        if let Some(l) = self.u_forward.as_ref() {
            gl.uniform_3_f32(Some(l), forward[0], forward[1], forward[2]);
        }
        if let Some(l) = self.u_right.as_ref() {
            gl.uniform_3_f32(Some(l), right[0], right[1], right[2]);
        }
        if let Some(l) = self.u_up.as_ref() {
            gl.uniform_3_f32(Some(l), up[0], up[1], up[2]);
        }

        if matches!(state.mode, SolarViewMode::SolarSystem) {
            gl.use_program(Some(self.sys_program));
            if let Some(l) = self.sys_u_aspect.as_ref() { gl.uniform_1_f32(Some(l), aspect.max(0.1)); }
            if let Some(l) = self.sys_u_time.as_ref() { gl.uniform_1_f32(Some(l), elapsed_secs); }
            if let Some(l) = self.sys_u_cam_pos.as_ref() { gl.uniform_3_f32(Some(l), cam_pos[0], cam_pos[1], cam_pos[2]); }
            if let Some(l) = self.sys_u_forward.as_ref() { gl.uniform_3_f32(Some(l), forward[0], forward[1], forward[2]); }
            if let Some(l) = self.sys_u_right.as_ref() { gl.uniform_3_f32(Some(l), right[0], right[1], right[2]); }
            if let Some(l) = self.sys_u_up.as_ref() { gl.uniform_3_f32(Some(l), up[0], up[1], up[2]); }
            if let Some(l) = self.sys_u_planets.as_ref() {
                let p8 = compute_solar_system_3d(ephem.days_since_j2000);
                let flat: &[f32] = bytemuck::cast_slice(&p8);
                gl.uniform_4_f32_slice(Some(l), flat);
            }
            if let Some(l) = self.sys_u_night_dim.as_ref() { gl.uniform_1_f32(Some(l), state.night_dim); }
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.bind_vertex_array(None);
            return;
        }

        if let Some(l) = self.u_cam_lat.as_ref() { gl.uniform_1_f32(Some(l), state.pitch); }
        if let Some(l) = self.u_cam_lon.as_ref() { gl.uniform_1_f32(Some(l), cam_lon); }
        if let Some(l) = self.u_cam_dist.as_ref() { gl.uniform_1_f32(Some(l), state.cam_dist); }
        if let Some(l) = self.u_map_morph.as_ref() { gl.uniform_1_f32(Some(l), state.map_morph); }
        if let Some(l) = self.u_sun_dir.as_ref() {
            gl.uniform_3_f32(Some(l), ephem.sun_dir[0], ephem.sun_dir[1], ephem.sun_dir[2]);
        }
        if let Some(l) = self.u_moon_pos.as_ref() {
            gl.uniform_3_f32(Some(l), ephem.moon_pos[0], ephem.moon_pos[1], ephem.moon_pos[2]);
        }
        if let Some(l) = self.u_solar_mode.as_ref() {
            let m = if matches!(state.mode, SolarViewMode::SolarSystem) { 1.0 } else { 0.0 };
            gl.uniform_1_f32(Some(l), m);
        }
        if let Some(l) = self.u_planets.as_ref() {
            let p8 = compute_solar_system_3d(ephem.days_since_j2000);
            let flat: &[f32] = bytemuck::cast_slice(&p8);
            gl.uniform_4_f32_slice(Some(l), flat);
        }
        if let Some(l) = self.u_beacon_latlon.as_ref() {
            gl.uniform_2_f32(Some(l), state.beacon_lat_rad, state.beacon_lon_rad);
        }
        if let Some(l) = self.u_beacon_color.as_ref() {
            gl.uniform_3_f32(Some(l), state.beacon_color[0], state.beacon_color[1], state.beacon_color[2]);
        }
        if let Some(l) = self.u_shockwave_t.as_ref() {
            gl.uniform_1_f32(Some(l), state.shockwave_t);
        }
        if let Some(l) = self.u_night_dim.as_ref() {
            gl.uniform_1_f32(Some(l), state.night_dim);
        }
        if let Some(l) = self.u_prev_gps.as_ref() {
            gl.uniform_2_f32(Some(l), state.prev_gps_rad[0], state.prev_gps_rad[1]);
        }
        if let Some(l) = self.u_arc_progress.as_ref() {
            gl.uniform_1_f32(Some(l), state.arc_progress);
        }
        if let Some(l) = self.u_target_gps.as_ref() {
            gl.uniform_2_f32(Some(l), state.beacon_lat_rad, state.beacon_lon_rad);
        }

        gl.bind_vertex_array(Some(self.vao));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
        gl.bind_vertex_array(None);

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_program(self.program);
        gl.delete_program(self.sys_program);
        if self.owns_earth_textures {
            gl.delete_texture(self.earth_day_tex);
            gl.delete_texture(self.earth_night_tex);
        }
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
    }
}

#[derive(Default)]
pub struct SolarGlobeHost {
    pub state: SolarGlobeState,
    pub hud_buf: SolarHudBannerBuf,
    pub renderer: Option<SolarGlobeRenderer>,
}


impl SolarGlobeHost {
    /// À appeler une fois lors de l'initialisation OpenGL ES 3.2
    pub unsafe fn init_gl(&mut self, gl: &glow::Context) {
        if self.renderer.is_none() {
            match SolarGlobeRenderer::new(gl) {
                Ok(r) => self.renderer = Some(r),
                Err(e) => log::error!("SOLAR_GLOBE init error: {}", e),
            }
        }
    }

    /// À appeler à chaque frame dans la boucle principale (0 allocation)
    pub unsafe fn render_and_queue_hud<FText>(
        &mut self,
        gl: &glow::Context,
        dt_secs: f32,
        elapsed_secs: f32,
        vp_w: f32,
        vp_h: f32,
        mut draw_text_fn: FText,
    ) where
        FText: FnMut(&str, f32, f32, f32, [f32; 4]),
    {
        if !self.state.active {
            return;
        }
        let Some(ref renderer) = self.renderer else {
            return;
        };

        self.state.tick(dt_secs);
        let ephem = self.state.compute_ephemeris();
        self.hud_buf.sync(&self.state, &ephem);

        let aspect = if vp_h > 1.0 { vp_w / vp_h } else { 16.0 / 9.0 };
        renderer.render(gl, &self.state, aspect, elapsed_secs);

        // Bandeau HUD léger en mélange alpha standard (0 discard, HSR préservé)
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        draw_text_fn(
            self.hud_buf.top_line(),
            vp_w * 0.05,
            vp_h * 0.06,
            1.15,
            [0.96, 0.94, 0.88, 0.98],
        );
        draw_text_fn(
            self.hud_buf.sub_line(),
            vp_w * 0.05,
            vp_h * 0.11,
            0.90,
            [0.92, 0.72, 0.34, 0.95],
        );
    }

    pub unsafe fn cleanup_gl(&mut self, gl: &glow::Context) {
        if let Some(r) = self.renderer.take() {
            r.destroy(gl);
        }
    }
}

pub unsafe fn render_solar_hud<FText>(
    gl: &glow::Context,
    batcher: &mut crate::renderer::ZeroAllocUiBatcher,
    state: &SolarGlobeState,
    hud_banner: &mut SolarHudBannerBuf,
    vp_w: f32,
    vp_h: f32,
    mut draw_text_fn: FText,
) where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    use core::fmt::Write;
    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;
    let country = &COUNTRIES[state.selected_country_idx % COUNTRIES.len()];
    let ephem = state.compute_ephemeris();
    hud_banner.sync(state, &ephem);

    batcher.begin();

    // 1. Carte en verre en haut à gauche (Aérospatial VisionOS Cyan/Or)
    let card_x = 48.0 * sx;
    let card_y = 48.0 * sy;
    let card_w = 540.0 * sx;
    let card_h = 302.0 * sy;
    // Fond verre nocturne éthéré avec liseré cyan céleste
    batcher.push_px_quad(card_x, card_y, card_w, card_h, vp_w, vp_h, [0.012, 0.022, 0.045, 0.84]);
    batcher.push_px_quad(card_x, card_y, card_w, 2.0 * sy, vp_w, vp_h, [0.35, 0.82, 1.0, 0.88]);
    batcher.push_px_quad(card_x, card_y + card_h - 1.5 * sy, card_w, 1.5 * sy, vp_w, vp_h, [0.18, 0.45, 0.70, 0.35]);
    batcher.push_px_quad(card_x, card_y, 1.5 * sx, card_h, vp_w, vp_h, [0.22, 0.52, 0.78, 0.50]);
    batcher.push_px_quad(card_x + card_w - 1.5 * sx, card_y, 1.5 * sx, card_h, vp_w, vp_h, [0.22, 0.52, 0.78, 0.50]);

    // 2. Réticule central aérospatial élégant (Viseur orbital avec fenêtre centrale libre)
    let cx = vp_w * 0.5;
    let cy = vp_h * 0.5;
    let reticle_r = 22.0 * sy;
    let th = 1.8 * sy;
    let gap = 7.0 * sy;
    batcher.push_px_quad(cx - reticle_r, cy - th * 0.5, reticle_r - gap, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);
    batcher.push_px_quad(cx + gap, cy - th * 0.5, reticle_r - gap, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);
    batcher.push_px_quad(cx - th * 0.5, cy - reticle_r, th, reticle_r - gap, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);
    batcher.push_px_quad(cx - th * 0.5, cy + gap, th, reticle_r - gap, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);

    // 3. Barre de commandes en bas
    let bar_h = 44.0 * sy;
    let bar_y = vp_h - bar_h - 28.0 * sy;
    let bar_w = 1140.0 * sx;
    let bar_x = (vp_w - bar_w) * 0.5;
    batcher.push_px_quad(bar_x, bar_y, bar_w, bar_h, vp_w, vp_h, [0.012, 0.022, 0.045, 0.80]);
    batcher.push_px_quad(bar_x, bar_y, bar_w, 1.5 * sy, vp_w, vp_h, [0.30, 0.75, 1.0, 0.65]);

    // 3b. Panneau droit : Planètes visibles dans le ciel de Québec ce soir
    let rc_w = 310.0 * sx;
    let rc_h = 204.0 * sy;
    let rc_x = vp_w - rc_w - 48.0 * sx;
    let rc_y = 48.0 * sy;
    batcher.push_px_quad(rc_x, rc_y, rc_w, rc_h, vp_w, vp_h, [0.012, 0.022, 0.045, 0.80]);
    batcher.push_px_quad(rc_x, rc_y, rc_w, 2.0 * sy, vp_w, vp_h, [0.96, 0.78, 0.36, 0.82]);

    batcher.flush(gl);

    // Textes HUD (zéro allocation via SolarHudBannerBuf + SolarStackBuf)
    draw_text_fn(hud_banner.sub_line(), card_x + 24.0 * sx, card_y + 24.0 * sy, 0.90, [0.92, 0.72, 0.34, 0.95]);

    // Nom du pays & capitale via top_line ou nom direct
    draw_text_fn(country.name, card_x + 24.0 * sx, card_y + 58.0 * sy, 1.4, [1.0, 1.0, 1.0, 0.98]);

    // Ligne top_line complète synchronisée
    draw_text_fn(hud_banner.top_line(), card_x + 24.0 * sx, card_y + 104.0 * sy, 0.95, [0.80, 0.84, 0.92, 0.88]);

    // Coordonnées GPS formatées
    let lat_s = if country.lat_deg >= 0.0 { 'N' } else { 'S' };
    let lon_s = if country.lon_deg >= 0.0 { 'E' } else { 'O' };
    let mut gps_buf = SolarStackBuf::<64>::new();
    let _ = write!(gps_buf, "Repère : {:.2}°{}, {:.2}°{}", country.lat_deg.abs(), lat_s, country.lon_deg.abs(), lon_s);
    draw_text_fn(gps_buf.as_str(), card_x + 24.0 * sx, card_y + 138.0 * sy, 0.95, [0.70, 0.75, 0.85, 0.80]);

    // Heure locale estimée
    let unix_secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let local_secs = unix_secs + (country.utc_offset_hours as i64 * 3600);
    let hour = ((local_secs / 3600) % 24).rem_euclid(24);
    let min = ((local_secs / 60) % 60).rem_euclid(60);
    let mut time_buf = SolarStackBuf::<64>::new();
    let _ = write!(time_buf, "Heure locale : {:02}h{:02} (UTC{:+})", hour, min, country.utc_offset_hours);
    draw_text_fn(time_buf.as_str(), card_x + 24.0 * sx, card_y + 172.0 * sy, 0.95, [0.4, 0.9, 0.6, 0.90]);

    // Distance et zoom
    let mut zoom_buf = SolarStackBuf::<64>::new();
    let _ = write!(zoom_buf, "Caméra : {:.2} R · Pays : {}/{}", state.cam_dist, state.selected_country_idx + 1, COUNTRIES.len());
    draw_text_fn(zoom_buf.as_str(), card_x + 24.0 * sx, card_y + 204.0 * sy, 0.85, [0.55, 0.60, 0.70, 0.75]);

    // Télémétrie ISS & Phase Lunaire en direct
    let iss_lat = ephem.iss_dir[1].clamp(-1.0, 1.0).asin().to_degrees();
    let iss_lon = ephem.iss_dir[2].atan2(ephem.iss_dir[0]).to_degrees();
    let iss_ns = if iss_lat >= 0.0 { 'N' } else { 'S' };
    let iss_ew = if iss_lon >= 0.0 { 'E' } else { 'O' };
    let mut iss_buf = SolarStackBuf::<80>::new();
    let _ = write!(iss_buf, "ISS : {:.1}°{}, {:.1}°{} · Lune : {:.0}%", iss_lat.abs(), iss_ns, iss_lon.abs(), iss_ew, ephem.moon_illumination * 100.0);
    draw_text_fn(iss_buf.as_str(), card_x + 24.0 * sx, card_y + 234.0 * sy, 0.85, [0.45, 0.85, 1.0, 0.88]);

    // Planète la plus haute dans le ciel de Québec ce soir (éphéméride J2000 réelle) + prochain passage ISS
    let h_utc = ((unix_secs % 86_400) as f64) / 3600.0;
    let planets = compute_planets_quebec(ephem.days_since_j2000, h_utc);
    let (iss_next_min, iss_next_el) = predict_next_iss_pass_quebec(ephem.days_since_j2000);
    let mut best_p = planets[3]; // Jupiter par défaut
    for &pl in &planets {
        if pl.alt_quebec_deg > best_p.alt_quebec_deg {
            best_p = pl;
        }
    }
    let city_cfg = crate::city_config::get();
    let mut sky_buf = SolarStackBuf::<96>::new();
    if best_p.visible_above_horizon {
        let _ = write!(sky_buf, "Ciel {} : {} ({:.0}°) · ISS +{}m ({:.0}°)", city_cfg.name(), best_p.name, best_p.alt_quebec_deg, iss_next_min, iss_next_el);
    } else {
        let _ = write!(sky_buf, "Ciel {} : {} ({:.2} UA) · ISS +{}m ({:.0}°)", city_cfg.name(), best_p.name, best_p.dist_au, iss_next_min, iss_next_el);
    }
    draw_text_fn(sky_buf.as_str(), card_x + 24.0 * sx, card_y + 266.0 * sy, 0.85, [1.0, 0.88, 0.52, 0.92]);

    // Panneau droit : Top planètes observables pour la ville active ce soir
    let mut hdr_buf = SolarStackBuf::<64>::new();
    let _ = write!(hdr_buf, "CIEL {} · PLANETES", city_cfg.name().to_uppercase());
    draw_text_fn(hdr_buf.as_str(), rc_x + 18.0 * sx, rc_y + 22.0 * sy, 0.85, [0.96, 0.78, 0.36, 0.95]);
    for (row_i, &pl) in planets.iter().enumerate().take(5) {
        let mut pbuf = SolarStackBuf::<64>::new();
        let st_txt = if pl.visible_above_horizon { "VIS" } else { "---" };
        let _ = write!(pbuf, "{:<8} {:>4.0} deg  {:.2} UA  {}", pl.name, pl.alt_quebec_deg, pl.dist_au, st_txt);
        let pcol = if pl.visible_above_horizon { [0.55, 0.95, 0.75, 0.95] } else { [0.65, 0.70, 0.80, 0.65] };
        draw_text_fn(pbuf.as_str(), rc_x + 18.0 * sx, rc_y + (54.0 + (row_i as f32) * 28.0) * sy, 0.82, pcol);
    }

    // Légende de commandes en bas
    let legend = "D-Pad : Pivoter · LT / RT : Zoom · LB / RB : Pays Précédent / Suivant · RETOUR : Quitter";
    draw_text_fn(legend, bar_x + 36.0 * sx, bar_y + 16.0 * sy, 0.95, [0.85, 0.88, 0.95, 0.90]);

    // --- 4. Projection 3D et affichage des Capitales Mondiales visibles sur l'hémisphère face caméra ---
    let aspect = if vp_h > 1.0 { vp_w / vp_h } else { 16.0 / 9.0 };
    let cam_lat = state.pitch;
    let cam_lon = std::f32::consts::FRAC_PI_2 - state.yaw;
    let clat = cam_lat.cos();
    let slat = cam_lat.sin();
    let clon = cam_lon.cos();
    let slon = cam_lon.sin();

    let cam_pos = [
        clat * clon * state.cam_dist,
        slat * state.cam_dist,
        clat * slon * state.cam_dist,
    ];

    let norm_cp = (cam_pos[0] * cam_pos[0] + cam_pos[1] * cam_pos[1] + cam_pos[2] * cam_pos[2]).sqrt().max(0.001);
    let forward = [-cam_pos[0] / norm_cp, -cam_pos[1] / norm_cp, -cam_pos[2] / norm_cp];

    let up_ref = if forward[1].abs() < 0.99 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };

    let right = [
        up_ref[1] * forward[2] - up_ref[2] * forward[1],
        up_ref[2] * forward[0] - up_ref[0] * forward[2],
        up_ref[0] * forward[1] - up_ref[1] * forward[0],
    ];
    let norm_r = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(0.001);
    let right = [right[0] / norm_r, right[1] / norm_r, right[2] / norm_r];

    let up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];

    #[derive(Clone, Copy)]
    struct VisCity {
        sx: f32,
        sy: f32,
        is_sel: bool,
        name: &'static str,
        facing: f32,
    }
    let mut vis_cities = [VisCity { sx: 0.0, sy: 0.0, is_sel: false, name: "", facing: 0.0 }; 24];
    let mut vis_cnt = 0usize;
    let sel_idx = state.selected_country_idx % COUNTRIES.len();
    let is_flat_map = state.map_morph > 0.5;

    for (i, c) in COUNTRIES.iter().enumerate() {
        if is_flat_map {
            // Positionnement exact sur le planisphère équirectangulaire
            let map_uv_x = (c.lon_deg + 180.0) / 360.0;
            let map_uv_y = (90.0 - c.lat_deg) / 180.0;
            let sx_pos = (0.06 + map_uv_x * 0.88) * vp_w;
            let sy_pos = (0.12 + map_uv_y * 0.76) * vp_h;

            let inside_bar = sy_pos > bar_y;

            if !inside_bar && sx_pos >= 40.0 * sx && sx_pos <= (vp_w - 80.0 * sx) && sy_pos >= 40.0 * sy && sy_pos <= (vp_h - 40.0 * sy) {
                vis_cities[vis_cnt] = VisCity {
                    sx: sx_pos,
                    sy: sy_pos,
                    is_sel: i == sel_idx,
                    name: c.short_capital(),
                    facing: 1.0,
                };
                vis_cnt += 1;
            }
        } else {
            let lat_r = c.lat_deg.to_radians();
            let lon_r = c.lon_deg.to_radians();
            let cl = lat_r.cos();
            let p = [cl * lon_r.cos(), lat_r.sin(), cl * lon_r.sin()];

            let to_cam = [cam_pos[0] - p[0], cam_pos[1] - p[1], cam_pos[2] - p[2]];
            let dot_face = p[0] * to_cam[0] + p[1] * to_cam[1] + p[2] * to_cam[2];

            if dot_face > 0.18 {
                let v = [p[0] - cam_pos[0], p[1] - cam_pos[1], p[2] - cam_pos[2]];
                let depth = v[0] * forward[0] + v[1] * forward[1] + v[2] * forward[2];
                if depth > 0.1 {
                    let vx = v[0] * right[0] + v[1] * right[1] + v[2] * right[2];
                    let vy = v[0] * up[0] + v[1] * up[1] + v[2] * up[2];
                    let px = (vx / depth) * 1.85;
                    let py = (vy / depth) * 1.85;

                    let ndc_x = px / aspect;
                    let ndc_y = py;

                    let sx_pos = (ndc_x * 0.5 + 0.5) * vp_w;
                    let sy_pos = (0.5 - ndc_y * 0.5) * vp_h;

                    let inside_hud_card = sx_pos < (card_x + card_w + 20.0 * sx) && sy_pos < (card_y + card_h + 20.0 * sy);
                    let inside_bar = sy_pos > bar_y;

                    if !inside_hud_card && !inside_bar && sx_pos >= 40.0 * sx && sx_pos <= (vp_w - 140.0 * sx) && sy_pos >= 40.0 * sy && sy_pos <= (vp_h - 40.0 * sy) {
                        vis_cities[vis_cnt] = VisCity {
                            sx: sx_pos,
                            sy: sy_pos,
                            is_sel: i == sel_idx,
                            name: c.short_capital(),
                            facing: dot_face,
                        };
                        vis_cnt += 1;
                    }
                }
            }
        }
    }

    if vis_cnt > 0 {
        batcher.begin();
        for city in &vis_cities[..vis_cnt] {
            let alpha = (((city.facing.clamp(0.20, 0.70) - 0.20) / 0.50).clamp(0.0, 1.0)).max(0.55);
            if city.is_sel {
                let s = 16.0 * sy;
                let th = 1.6 * sy;
                // Anneau orbital cyan/or autour de la capitale cible
                batcher.push_px_quad(city.sx - s * 0.5, city.sy - s * 0.5, s, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                batcher.push_px_quad(city.sx - s * 0.5, city.sy + s * 0.5 - th, s, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                batcher.push_px_quad(city.sx - s * 0.5, city.sy - s * 0.5, th, s, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                batcher.push_px_quad(city.sx + s * 0.5 - th, city.sy - s * 0.5, th, s, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                // Point central doré lumineux
                let c_sz = 5.0 * sy;
                batcher.push_px_quad(city.sx - c_sz * 0.5, city.sy - c_sz * 0.5, c_sz, c_sz, vp_w, vp_h, [1.0, 0.90, 0.40, 1.0 * alpha]);
            } else {
                let s = 6.0 * sy;
                batcher.push_px_quad(city.sx - s * 0.5 + 1.0, city.sy - s * 0.5 + 1.0, s, s, vp_w, vp_h, [0.0, 0.0, 0.0, 0.70 * alpha]);
                batcher.push_px_quad(city.sx - s * 0.5, city.sy - s * 0.5, s, s, vp_w, vp_h, [0.85, 0.92, 1.0, 0.95 * alpha]);
                let c_sz = 2.5 * sy;
                batcher.push_px_quad(city.sx - c_sz * 0.5, city.sy - c_sz * 0.5, c_sz, c_sz, vp_w, vp_h, [1.0, 1.0, 1.0, 1.0 * alpha]);
            }
        }
        batcher.flush(gl);

        if is_flat_map {
            let iss_d = compute_iss_unit_dir(ephem.days_since_j2000);
            let iss_lat = iss_d[1].clamp(-1.0, 1.0).asin().to_degrees();
            let iss_lon = iss_d[2].atan2(iss_d[0]).to_degrees();
            let ix = (0.06 + ((iss_lon + 180.0) / 360.0) * 0.88) * vp_w;
            let iy = (0.12 + ((90.0 - iss_lat) / 180.0) * 0.76) * vp_h;
            batcher.begin();
            let sz = 12.0 * sy;
            batcher.push_px_quad(ix - sz * 0.5, iy - sz * 0.5, sz, sz, vp_w, vp_h, [0.35, 0.96, 0.78, 0.95]);
            batcher.flush(gl);
            draw_text_fn("ISS", ix + 10.0 * sx, iy - 8.0 * sy, 0.78, [0.40, 0.98, 0.82, 0.98]);
        }

        let mut placed = [(0.0f32, 0.0f32); 24];
        let mut placed_cnt = 0usize;
        for city in vis_cities.iter().take(vis_cnt) {
            let alpha = (((city.facing.clamp(0.20, 0.70) - 0.20) / 0.50).clamp(0.0, 1.0)).max(0.55);
            let mut tx = city.sx + 8.0 * sx;
            let mut ty = city.sy - 8.0 * sy;
            let candidates = [
                (city.sx + 8.0 * sx, city.sy - 8.0 * sy),
                (city.sx + 8.0 * sx, city.sy + 14.0 * sy),
                (city.sx - 68.0 * sx, city.sy - 8.0 * sy),
                (city.sx + 8.0 * sx, city.sy - 26.0 * sy),
                (city.sx + 8.0 * sx, city.sy + 30.0 * sy),
            ];
            for &(cx_t, cy_t) in &candidates {
                let mut collides = false;
                for &(px_t, py_t) in &placed[..placed_cnt] {
                    if (cx_t - px_t).abs() < 84.0 * sx && (cy_t - py_t).abs() < 20.0 * sy {
                        collides = true;
                        break;
                    }
                }
                if !collides {
                    tx = cx_t;
                    ty = cy_t;
                    break;
                }
            }
            if placed_cnt < placed.len() {
                placed[placed_cnt] = (tx, ty);
                placed_cnt += 1;
            }
            draw_text_fn(city.name, tx + 1.5 * sx, ty + 1.5 * sy, 0.80, [0.0, 0.0, 0.0, 0.90 * alpha]);
            let col = if city.is_sel {
                [1.0, 0.90, 0.35, 1.0 * alpha]
            } else {
                [0.96, 0.94, 0.88, 0.92 * alpha]
            };
            draw_text_fn(city.name, tx, ty, 0.80, col);
        }
    }
}

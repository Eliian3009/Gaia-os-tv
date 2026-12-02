//! GAIA-TV OS — Écran de Veille 3D Terre Interactive & Système Solaire (Ray-Sphere Analytique)
//! Raymarching analytique unitaire : zéro vertex buffer lourd (1 quad 2 triangles plein écran)
//! Shaders GLSL #version 300 es avec dérivées continues et zéro instruction discard (PowerVR HSR préservé)
//! Textures ETC2_RGB 1024x512 : Earth Day (256 Ko) + Earth Night (256 Ko) = 512 Ko VRAM totale.
//! Support de la rotation 3D continue (Yaw/Pitch), zoom orbital, diffusion Rayleigh et balise GPS pulsante.

use glow::HasContext;
use std::fs::File;
use std::io::Read;

pub const EARTH_ETC2_SIZE: usize = 262144; // 256 * 128 blocs * 8 octets = 1024x512 ETC2

pub const EARTH_SPHERE_VERT: &str = r#"#version 300 es
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;

out vec2 v_uv;

void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

pub const EARTH_SPHERE_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_earth_day;
uniform sampler2D u_earth_night;
uniform mat3      u_earth_rot;     // Matrice de rotation 3D de la Terre (Pitch & Yaw)
uniform vec3      u_sun_dir;       // Direction normalisée du Soleil (éphéméride astronomique)
uniform vec3      u_cam_pos;       // Position caméra 3D avec zoom continu
uniform float     u_aspect;        // Aspect ratio (16.0 / 9.0)
uniform float     u_center_x;      // Décalage horizontal (0.35 si volet droit actif, 0.50 plein écran)
uniform float     u_time;          // Temps continu pour les animations de balise GPS
uniform vec2      u_target_gps;    // Coordonnées GPS (lat_rad, lon_rad), ex Québec (0.8168, -1.2427)

const vec2 PI2 = vec2(6.2831853, 3.14159265);

// Lancer de rayon analytique rayon-sphère unitaire (0 vertex lourd)
vec2 intersect_sphere(vec3 ro, vec3 rd, float rad) {
    float b = dot(ro, rd);
    float c = dot(ro, ro) - rad * rad;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    h = sqrt(h);
    return vec2(-b - h, -b + h);
}

vec3 gpsToVec3(float lat, float lon) {
    float cl = cos(lat);
    return vec3(cl * cos(lon), sin(lat), cl * sin(lon));
}

void main() {
    // Calcul du rayon caméra perspective centré sur (u_center_x, 0.50)
    vec2 p = (v_uv - vec2(u_center_x, 0.50)) * vec2(u_aspect, 1.0);
    vec3 rd = normalize(vec3(p, -1.8));
    vec3 ro = u_cam_pos;

    // Intersection analytique avec la sphère terrestre (rayon = 1.0)
    vec2 hit = intersect_sphere(ro, rd, 1.0);

    // Halo atmosphérique externe continu (0 discard pour préserver le HSR du PowerVR)
    float dist_center = length(cross(ro, rd));
    mediump float outer_halo = exp(-max(dist_center - 1.0, 0.0) * 16.0) * 0.42;
    mediump float sun_facing = max(dot(u_sun_dir, -rd), 0.0);
    mediump vec3 sky_glow = vec3(0.18, 0.48, 0.95) * outer_halo * (0.35 + 0.65 * sun_facing);

    mediump vec3 col = sky_glow;
    mediump float alpha = outer_halo;

    if (hit.x > 0.0) {
        vec3 pos = ro + rd * hit.x;
        vec3 normal = normalize(pos);
        vec3 local_p = u_earth_rot * normal;

        // Conversion coordonnées 3D -> Équirectangulaire (UV) en highp strict
        float u = atan(local_p.z, local_p.x) / PI2.x + 0.5;
        float v = asin(clamp(local_p.y, -1.0, 1.0)) / PI2.y + 0.5;

        // Échantillonnage textures ETC2 Day & Night & ombrage en mediump (FP16 PowerVR)
        mediump vec3 day_tex = texture(u_earth_day, vec2(u, v)).rgb;
        mediump vec3 night_tex = texture(u_earth_night, vec2(u, v)).rgb;

        // Terminateur jour / nuit selon le Soleil réel
        mediump float ndotl = dot(normal, u_sun_dir);
        mediump float day = smoothstep(-0.08, 0.16, ndotl);

        // Détection Océan vs Terre (sur la texture jour, l'océan a une dominante bleue)
        mediump float is_ocean = step(day_tex.r + day_tex.g * 0.85, day_tex.b * 1.15);

        // Reflet spéculaire sur les océans (Blinn-Phong sans pow SFU)
        mediump vec3 half_vec = normalize(u_sun_dir - rd);
        mediump float nh = max(dot(normal, half_vec), 0.0);
        mediump float nh2 = nh * nh;
        mediump float nh4 = nh2 * nh2;
        mediump float nh8 = nh4 * nh4;
        mediump float nh16 = nh8 * nh8;
        mediump float spec = (nh16 * nh16) * is_ocean * day;
        mediump vec3 spec_glow = vec3(0.85, 0.92, 1.0) * spec * 0.85;

        // Villes éclairées sur la face nocturne
        mediump vec3 night_glow = night_tex * (1.0 - day) * 1.45;

        // Surface combinée
        mediump vec3 surface = mix(night_glow, day_tex * (0.15 + 0.95 * max(ndotl, 0.0)), day) + spec_glow;

        // Diffusion Rayleigh & halo de bordure atmosphérique (Fresnel)
        mediump float fresnel = pow(1.0 - max(dot(normal, -rd), 0.0), 3.2);
        mediump vec3 atmo_rim = vec3(0.25, 0.58, 1.0) * fresnel * (0.30 + 0.70 * day);
        surface += atmo_rim;

        // Balise GPS pulsante (sans acos SFU : theta ~= sqrt(2*(1-cos(theta))))
        vec3 target_vec = gpsToVec3(u_target_gps.x, u_target_gps.y);
        mediump float dist_target = sqrt(max(0.0, 2.0 * (1.0 - dot(local_p, target_vec))));
        mediump float pin_core = smoothstep(0.028, 0.010, dist_target);
        mediump float pulse = fract(u_time * 0.70);
        mediump float pin_ring = smoothstep(0.012, 0.0, abs(dist_target - pulse * 0.10)) * (1.0 - pulse);
        surface += vec3(1.0, 0.38, 0.22) * (pin_core * 1.6 + pin_ring * 0.9);

        col = surface;
        alpha = 1.0;
    }

    fragColor = vec4(col, alpha);
}
"#;

pub struct EarthScreensaver {
    pub prog: glow::Program,
    pub tex_day: glow::Texture,
    pub tex_night: glow::Texture,
    pub u_day: Option<glow::UniformLocation>,
    pub u_night: Option<glow::UniformLocation>,
    pub u_rot: Option<glow::UniformLocation>,
    pub u_sun_dir: Option<glow::UniformLocation>,
    pub u_cam_pos: Option<glow::UniformLocation>,
    pub u_aspect: Option<glow::UniformLocation>,
    pub u_center_x: Option<glow::UniformLocation>,
    pub u_time: Option<glow::UniformLocation>,
    pub u_target_gps: Option<glow::UniformLocation>,
    // Navigation inertielle Spring-Damper
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub target_yaw: f32,
    pub target_pitch: f32,
    pub target_zoom: f32,
}

impl EarthScreensaver {
    pub unsafe fn new(gl: &glow::Context) -> Self {
        let prog = crate::shader_cache::load_or_compile_cached_program(
            gl,
            "earth_screensaver_3d",
            EARTH_SPHERE_VERT,
            EARTH_SPHERE_FRAG,
        );

        let u_day = gl.get_uniform_location(prog, "u_earth_day");
        let u_night = gl.get_uniform_location(prog, "u_earth_night");
        let u_rot = gl.get_uniform_location(prog, "u_earth_rot");
        let u_sun_dir = gl.get_uniform_location(prog, "u_sun_dir");
        let u_cam_pos = gl.get_uniform_location(prog, "u_cam_pos");
        let u_aspect = gl.get_uniform_location(prog, "u_aspect");
        let u_center_x = gl.get_uniform_location(prog, "u_center_x");
        let u_time = gl.get_uniform_location(prog, "u_time");
        let u_target_gps = gl.get_uniform_location(prog, "u_target_gps");

        let tex_day = gl.create_texture().expect("tex_earth_day");
        let tex_night = gl.create_texture().expect("tex_earth_night");

        let mut scratch = vec![0u8; EARTH_ETC2_SIZE];

        // 1. Initialisation Earth Day (1024x512 ETC2 sur Android / RGB8 sur PC)
        gl.bind_texture(glow::TEXTURE_2D, Some(tex_day));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        if cfg!(target_os = "android") {
            Self::load_etc2_file(
                gl,
                &[
                    "/data/data/org.gaiatv.gaia/files/earth_day_1024x512.etc2",
                    "/sdcard/Download/earth_day_1024x512.etc2",
                    "src/earth_day_1024x512.etc2",
                ],
                &mut scratch,
                include_bytes!("earth_day_1024x512.etc2"),
            );
        } else {
            Self::load_rgb_file(
                gl,
                &[
                    "assets/earth_day_1024x512.raw_rgb",
                    "C:/GAIA-TV/gaia-native/assets/earth_day_1024x512.raw_rgb",
                ],
            );
        }

        // 2. Initialisation Earth Night (1024x512 ETC2 sur Android / RGB8 sur PC)
        gl.bind_texture(glow::TEXTURE_2D, Some(tex_night));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        if cfg!(target_os = "android") {
            Self::load_etc2_file(
                gl,
                &[
                    "/data/data/org.gaiatv.gaia/files/earth_night_1024x512.etc2",
                    "/sdcard/Download/earth_night_1024x512.etc2",
                    "src/earth_night_1024x512.etc2",
                ],
                &mut scratch,
                include_bytes!("earth_night_1024x512.etc2"),
            );
        } else {
            Self::load_rgb_file(
                gl,
                &[
                    "assets/earth_night_1024x512.raw_rgb",
                    "C:/GAIA-TV/gaia-native/assets/earth_night_1024x512.raw_rgb",
                ],
            );
        }

        gl.bind_texture(glow::TEXTURE_2D, None);

        Self {
            prog,
            tex_day,
            tex_night,
            u_day,
            u_night,
            u_rot,
            u_sun_dir,
            u_cam_pos,
            u_aspect,
            u_center_x,
            u_time,
            u_target_gps,
            yaw: 0.0,
            pitch: 0.0,
            zoom: 2.8,
            target_yaw: 0.0,
            target_pitch: 0.0,
            target_zoom: 2.8,
        }
    }

    unsafe fn load_rgb_file(gl: &glow::Context, paths: &[&str]) {
        const RGB_SIZE: usize = 1024 * 512 * 3;
        for path in paths {
            if let Ok(bytes) = std::fs::read(path) {
                if bytes.len() >= RGB_SIZE {
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGB8 as i32,
                        1024,
                        512,
                        0,
                        glow::RGB,
                        glow::UNSIGNED_BYTE,
                        Some(&bytes[..RGB_SIZE]),
                    );
                    log::info!("GAIA-EARTH-OK : Texture RGB8 chargée ({})", path);
                    return;
                }
            }
        }
        let dummy = vec![12u8; RGB_SIZE];
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGB8 as i32,
            1024,
            512,
            0,
            glow::RGB,
            glow::UNSIGNED_BYTE,
            Some(&dummy),
        );
    }

    unsafe fn load_etc2_file(gl: &glow::Context, paths: &[&str], scratch: &mut [u8], embedded_fallback: &[u8]) {
        for path in paths {
            if let Ok(mut f) = File::open(path) {
                if let Ok(n) = f.read(scratch) {
                    if n == EARTH_ETC2_SIZE {
                        gl.compressed_tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::COMPRESSED_RGB8_ETC2 as i32,
                            1024,
                            512,
                            0,
                            EARTH_ETC2_SIZE as i32,
                            scratch,
                        );
                        log::info!("GAIA-EARTH-OK : Texture ETC2 chargée ({})", path);
                        return;
                    }
                }
            }
        }
        // Fallback embarqué garanti (évite toute planète noire sur une nouvelle TV)
        let data = if embedded_fallback.len() == EARTH_ETC2_SIZE { embedded_fallback } else { scratch };
        gl.compressed_tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::COMPRESSED_RGB8_ETC2 as i32,
            1024,
            512,
            0,
            EARTH_ETC2_SIZE as i32,
            data,
        );
        log::info!("GAIA-EARTH-OK : Texture ETC2 embarquée chargée (fallback)");
    }

    pub fn update(&mut self, dt: f32) {
        let speed = (dt * 6.0).clamp(0.0, 1.0);
        self.yaw += (self.target_yaw - self.yaw) * speed;
        self.pitch += (self.target_pitch - self.pitch) * speed;
        self.zoom += (self.target_zoom - self.zoom) * speed;
    }

    pub fn handle_nav(&mut self, d_yaw: f32, d_pitch: f32, d_zoom: f32) {
        self.target_yaw += d_yaw;
        self.target_pitch = (self.target_pitch + d_pitch).clamp(-1.25, 1.25);
        self.target_zoom = (self.target_zoom + d_zoom).clamp(1.4, 6.5);
    }

    /// Conversion mathématique du viseur central en coordonnées GPS (latitude, longitude en degrés)
    pub fn raycast_crosshair(&self, utc_hours: f32) -> (f32, f32) {
        let auto_yaw = (utc_hours / 24.0) * std::f32::consts::TAU;
        let total_yaw = auto_yaw + self.yaw;
        let rot_y = glam::Mat3::from_rotation_y(total_yaw);
        let rot_x = glam::Mat3::from_rotation_x(self.pitch);
        let rot = rot_x * rot_y;

        let normal = glam::Vec3::new(0.0, 0.0, 1.0);
        let local_p = rot * normal;

        let lat_deg = local_p.y.clamp(-1.0, 1.0).asin().to_degrees();
        let lon_deg = local_p.z.atan2(local_p.x).to_degrees();
        (lat_deg, lon_deg)
    }

    pub unsafe fn render(
        &mut self,
        gl: &glow::Context,
        quad_vao: glow::VertexArray,
        t: f32,
        utc_hours: f32,
        sun_dir: [f32; 3],
        gps_lat_lon: [f32; 2],
        center_x: f32,
    ) {
        // Rotation continue de la Terre : heure UTC + contrôle utilisateur
        let auto_yaw = (utc_hours / 24.0) * std::f32::consts::TAU;
        let total_yaw = auto_yaw + self.yaw;
        let total_pitch = self.pitch;

        // Matrice de rotation 3D glam::Mat3 (Pitch autour de X, Yaw autour de Y)
        let rot_y = glam::Mat3::from_rotation_y(total_yaw);
        let rot_x = glam::Mat3::from_rotation_x(total_pitch);
        let rot = rot_x * rot_y;
        let rot_cols = rot.to_cols_array();

        // Caméra sur l'axe Z selon le niveau de zoom
        let cam_pos = [0.0f32, 0.0, self.zoom];

        gl.use_program(Some(self.prog));

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_day));
        if let Some(l) = self.u_day.as_ref() { gl.uniform_1_i32(Some(l), 0); }

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_night));
        if let Some(l) = self.u_night.as_ref() { gl.uniform_1_i32(Some(l), 1); }

        if let Some(l) = self.u_rot.as_ref() {
            gl.uniform_matrix_3_f32_slice(Some(l), false, &rot_cols);
        }
        if let Some(l) = self.u_sun_dir.as_ref() {
            gl.uniform_3_f32(Some(l), sun_dir[0], sun_dir[1], sun_dir[2]);
        }
        if let Some(l) = self.u_cam_pos.as_ref() {
            gl.uniform_3_f32(Some(l), cam_pos[0], cam_pos[1], cam_pos[2]);
        }
        if let Some(l) = self.u_aspect.as_ref() {
            gl.uniform_1_f32(Some(l), 16.0 / 9.0);
        }
        if let Some(l) = self.u_center_x.as_ref() {
            gl.uniform_1_f32(Some(l), center_x);
        }
        if let Some(l) = self.u_time.as_ref() {
            gl.uniform_1_f32(Some(l), t);
        }
        if let Some(l) = self.u_target_gps.as_ref() {
            gl.uniform_2_f32(Some(l), gps_lat_lon[0], gps_lat_lon[1]);
        }

        gl.bind_vertex_array(Some(quad_vao));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
        gl.bind_vertex_array(None);
    }
}

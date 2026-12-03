import re

# 1. Update src/solar_globe.rs
with open(r'C:\GAIA-TV\gaia-native\src\solar_globe.rs', 'r', encoding='utf-8') as f:
    sg = f.read()

# Add night_dim to SolarGlobeState
sg = sg.replace(
'''    pub shockwave_t: f32,
    pub beacon_color: [f32; 3],
}''',
'''    pub shockwave_t: f32,
    pub beacon_color: [f32; 3],
    pub night_dim: f32,
}'''
)

sg = sg.replace(
'''            shockwave_t: 1.0,
            beacon_color: [0.30, 0.90, 0.55],
        }
    }
}''',
'''            shockwave_t: 1.0,
            beacon_color: [0.30, 0.90, 0.55],
            night_dim: 1.0,
        }
    }
}'''
)

# Replace SOLAR_GLOBE_FRAG with SOLAR_WORLDMAP_FRAG
new_frag_and_renderer = '''pub const SOLAR_GLOBE_FRAG: &str = SOLAR_WORLDMAP_FRAG;

/// Fragment shader GLSL ES 3.2 haute fidélité (0 discard, HSR PowerVR préservé).
/// Relief par bump-mapping temps réel, océans spéculaires, nuages FBM avec ombres portées,
/// atmosphère de Rayleigh + terminateur ambré, aurores polaires, Lune Lommel-Seeliger avec cratères,
/// morphing fluide Globe 3D <-> Mappemonde plate (6 continents), et tone-mapping ACES Filmic.
pub const SOLAR_WORLDMAP_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_earth_day;    // 1024x512 COMPRESSED_RGB8_ETC2
uniform sampler2D u_earth_night;  // 1024x512 COMPRESSED_RGB8_ETC2

uniform float u_aspect;           // 1920.0 / 1080.0
uniform float u_time;
uniform float u_cam_lat;          // Latitude caméra en radians
uniform float u_cam_lon;          // Longitude caméra en radians
uniform float u_cam_dist;         // Distance caméra
uniform float u_map_morph;        // 0.0 = Globe 3D, 1.0 = Mappemonde plate

uniform vec3  u_sun_dir;          // Direction normalisée du Soleil
uniform vec3  u_moon_pos;         // Position 3D de la Lune en orbite
uniform vec2  u_beacon_latlon;    // (lat_rad, lon_rad) du continent actif
uniform vec3  u_beacon_color;     // Couleur RGB du continent actif
uniform float u_shockwave_t;      // 0.0 -> 1.0 (onde de choc sur le continent)
uniform float u_night_dim;        // 1.0 = Jour, 0.72 = Confort nuit salon

const float PI  = 3.14159265;
const float TAU = 6.28318530;

// --- Bruits légers 3D / 2D (PowerVR friendly, 0 texture supplémentaire) ---
float hash31(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
    vec3 i = floor(x);
    vec3 f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    float n000 = hash31(i + vec3(0.0, 0.0, 0.0));
    float n100 = hash31(i + vec3(1.0, 0.0, 0.0));
    float n010 = hash31(i + vec3(0.0, 1.0, 0.0));
    float n110 = hash31(i + vec3(1.0, 1.0, 0.0));
    float n001 = hash31(i + vec3(0.0, 0.0, 1.0));
    float n101 = hash31(i + vec3(1.0, 0.0, 1.0));
    float n011 = hash31(i + vec3(0.0, 1.0, 1.0));
    float n111 = hash31(i + vec3(1.0, 1.0, 1.0));
    return mix(
        mix(mix(n000, n100, f.x), mix(n010, n110, f.x), f.y),
        mix(mix(n001, n101, f.x), mix(n011, n111, f.x), f.y),
        f.z
    );
}

float fbm3(vec3 p) {
    float v = 0.0;
    float a = 0.52;
    for (int i = 0; i < 3; i++) {
        v += a * noise3(p);
        p = p * 2.07 + vec3(13.1, 7.7, 5.3);
        a *= 0.48;
    }
    return v;
}

// 1) Aurores polaires réalistes (côté nuit, latitudes 64°..78°)
vec3 earth_aurora(vec3 n, float night_mask, float time) {
    float abs_lat = abs(asin(clamp(n.y, -1.0, 1.0)));
    float belt = exp(-pow((abs_lat - 1.22) * 9.5, 2.0));
    float lon = atan(n.z, n.x);
    float curtain = sin(lon * 7.0 + time * 0.45 + sin(lon * 3.0 - time * 0.25) * 2.2);
    float ribbons = smoothstep(0.15, 0.92, curtain * 0.5 + 0.5) * fbm3(n * 8.0 + vec3(0.0, time * 0.12, 0.0));
    vec3 col = mix(vec3(0.10, 0.95, 0.55), vec3(0.55, 0.22, 0.95), smoothstep(1.18, 1.32, abs_lat));
    return col * belt * ribbons * night_mask * 0.85;
}

// 2) Tone-Mapping ACES Filmic (couleurs cinéma sans brûler les blancs sur dalle 4K)
vec3 aces_filmic(vec3 x) {
    const float a = 2.51, b = 0.03, c = 2.43, d = 0.59, e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

// --- Intersection analytique rayon-sphère ---
vec2 intersect_sphere(vec3 ro, vec3 rd, vec3 center, float radius) {
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - radius * radius;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}

// --- Conversion direction 3D <-> UV équirectangulaires ---
vec2 dir_to_uv(vec3 n) {
    float lon = atan(n.z, n.x);
    float lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2(lon / TAU + 0.5, 0.5 - lat / PI);
}

vec3 latlon_to_dir(float lat, float lon) {
    float cl = cos(lat);
    return vec3(cl * cos(lon), sin(lat), cl * sin(lon));
}

// --- Ombres, relief, océans, nuages et balise continentale de la Terre ---
vec3 shade_earth(vec3 n, vec3 view_dir, vec3 sun_dir, bool is_flat) {
    vec2 uv = dir_to_uv(n);

    vec3 day_tex   = texture(u_earth_day, uv).rgb;
    vec3 night_tex = texture(u_earth_night, uv).rgb;

    // Détection océan vs continent (les océans ont un canal bleu dominant)
    float ocean_mask = smoothstep(0.03, 0.14, day_tex.b - max(day_tex.r, day_tex.g) * 0.92);
    float land_mask  = 1.0 - ocean_mask;

    // Micro-relief (Bump Mapping par différences finies sur la texture jour, 0 VRAM)
    vec2 eps = vec2(1.0 / 1024.0, 1.0 / 512.0);
    float h_c = dot(day_tex, vec3(0.299, 0.587, 0.114));
    float h_x = dot(texture(u_earth_day, uv + vec2(eps.x, 0.0)).rgb, vec3(0.299, 0.587, 0.114));
    float h_y = dot(texture(u_earth_day, uv + vec2(0.0, eps.y)).rgb, vec3(0.299, 0.587, 0.114));

    vec3 up_ref = abs(n.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(up_ref, n));
    vec3 bitangent = cross(n, tangent);
    float bump_strength = land_mask * 2.2;
    vec3 n_bumped = normalize(n + (tangent * (h_c - h_x) + bitangent * (h_c - h_y)) * bump_strength);

    // Enrichissement subtil des continents
    vec3 day_rich = mix(day_tex * vec3(1.06, 1.04, 1.02), day_tex * vec3(0.86, 0.95, 1.12), ocean_mask);

    // Couche nuageuse animée + ombre portée sur la surface
    vec3 cloud_p = n * 4.2 + vec3(u_time * 0.008, 0.0, -u_time * 0.005);
    float c_raw = fbm3(cloud_p);
    float clouds = smoothstep(0.46, 0.74, c_raw);
    float cloud_shadow = smoothstep(0.48, 0.72, fbm3(cloud_p - sun_dir * 0.045));

    // Éclairage solaire + bande crépusculaire réaliste
    float ndl_geo = dot(n, sun_dir);
    float ndl_lit = max(dot(n_bumped, sun_dir), 0.0);
    float day_factor = smoothstep(-0.12, 0.18, ndl_geo);
    float twilight = exp(-pow((ndl_geo + 0.02) * 7.5, 2.0));

    // Reflet spéculaire solaire uniquement sur les océans
    vec3 half_vec = normalize(sun_dir + view_dir);
    float spec_ocean = pow(max(dot(n, half_vec), 0.0), 48.0) * ocean_mask * (1.0 - clouds * 0.85);
    vec3 ocean_glint = vec3(1.0, 0.93, 0.82) * spec_ocean * 0.75 * day_factor;

    // Composition Jour + Ombre des nuages + Nuages blancs
    vec3 lit_surface = day_rich * (0.04 + 0.96 * ndl_lit) * (1.0 - cloud_shadow * 0.32);
    lit_surface += ocean_glint;
    vec3 cloud_col = vec3(0.95, 0.97, 1.0) * (0.08 + 0.92 * max(ndl_geo, 0.0));
    lit_surface = mix(lit_surface, cloud_col, clouds * 0.78);

    // Côté nuit : villes illuminées (atténuées par les nuages) + lueur bleutée lunaire
    float night_mask = smoothstep(0.10, -0.18, ndl_geo);
    vec3 city_lights = pow(night_tex, vec3(1.15)) * vec3(1.25, 0.95, 0.62) * 1.45 * (1.0 - clouds * 0.65);
    vec3 night_ambient = day_rich * vec3(0.025, 0.038, 0.065);
    vec3 col = mix(night_ambient + city_lights * night_mask, lit_surface, day_factor);

    // Teinte orangée du coucher de soleil sur le terminateur
    col += vec3(0.45, 0.18, 0.06) * twilight * (0.45 + 0.55 * clouds);

    // Atmosphère de Rayleigh sur le limbe (mode Globe 3D)
    if (!is_flat) {
        float fresnel = pow(1.0 - max(dot(n, view_dir), 0.0), 3.2);
        vec3 atmo_col = mix(vec3(0.18, 0.48, 0.98), vec3(0.95, 0.45, 0.22), twilight * 0.65);
        col += atmo_col * fresnel * (0.28 + 0.72 * day_factor);
    }

    // Aurores polaires réalistes sur le côté nuit
    col += earth_aurora(n, night_mask, u_time);

    // Balise GPS du continent actif + Onde de choc radiale
    vec3 beacon_dir = latlon_to_dir(u_beacon_latlon.x, u_beacon_latlon.y);
    float ang = acos(clamp(dot(n, beacon_dir), -1.0, 1.0));
    float core_dot = smoothstep(0.045, 0.015, ang);
    float pulse_r = 0.04 + 0.05 * fract(u_time * 0.65);
    float pulse_ring = smoothstep(0.014, 0.0, abs(ang - pulse_r)) * (1.0 - fract(u_time * 0.65));

    float shock_r = u_shockwave_t * 0.48;
    float shock_ring = smoothstep(0.024, 0.0, abs(ang - shock_r)) * (1.0 - u_shockwave_t);

    col += u_beacon_color * (core_dot * 1.35 + pulse_ring * 0.85 + shock_ring * 1.40);
    return col;
}

// --- Texture & éclairage réalistes de la Lune (Mers, Cratères & Régolithe) ---
float moon_height(vec3 p) {
    float maria = fbm3(p * 2.1 + vec3(4.2, -1.7, 2.8));
    float c1 = abs(noise3(p * 9.5) - 0.5) * 2.0;
    float crater_large = smoothstep(0.12, 0.36, c1) - 0.18 * smoothstep(0.30, 0.38, c1);
    float crater_small = smoothstep(0.18, 0.42, abs(noise3(p * 26.0) - 0.5) * 2.0);
    return maria * 0.45 + crater_large * 0.38 + crater_small * 0.17;
}

vec3 shade_moon(vec3 n, vec3 view_dir, vec3 sun_dir) {
    float h0 = moon_height(n);
    float eps = 0.012;
    float hx = moon_height(normalize(n + vec3(eps, 0.0, 0.0)));
    float hy = moon_height(normalize(n + vec3(0.0, eps, 0.0)));
    float hz = moon_height(normalize(n + vec3(0.0, 0.0, eps)));

    vec3 grad = vec3(hx - h0, hy - h0, hz - h0) / eps;
    vec3 n_crater = normalize(n - grad * 0.22);

    float maria_mask = smoothstep(0.38, 0.56, fbm3(n * 2.1 + vec3(4.2, -1.7, 2.8)));
    vec3 albedo = mix(vec3(0.32, 0.33, 0.35), vec3(0.70, 0.69, 0.66), maria_mask);
    albedo *= 0.82 + 0.36 * h0;

    float ndl = max(dot(n_crater, sun_dir), 0.0);
    float ndv = max(dot(n_crater, view_dir), 0.05);
    float lommel = (ndl / (ndl + ndv + 0.12)) * 1.85;
    float phase_mask = smoothstep(-0.04, 0.08, dot(n, sun_dir));

    vec3 earthshine = albedo * vec3(0.03, 0.045, 0.07);
    return earthshine + albedo * lommel * phase_mask * vec3(1.0, 0.98, 0.94);
}

// --- Fond étoilé fin (sans pixelisation) ---
vec3 starfield(vec2 uv) {
    vec2 g = floor(uv * vec2(420.0, 236.0));
    vec2 f = fract(uv * vec2(420.0, 236.0)) - 0.5;
    float r = hash31(vec3(g, 1.7));
    float star = step(0.994, r) * smoothstep(0.38, 0.02, length(f));
    float twinkle = 0.72 + 0.28 * sin(u_time * 2.4 + r * 90.0);
    vec3 star_col = mix(vec3(0.75, 0.86, 1.0), vec3(1.0, 0.90, 0.76), fract(r * 17.3));
    return vec3(0.006, 0.010, 0.022) + star_col * star * twinkle * 1.15;
}

void main() {
    vec2 p = (v_uv * 2.0 - 1.0);
    p.x *= u_aspect;

    vec3 sun_dir = normalize(u_sun_dir);
    vec3 bg = starfield(v_uv);

    // --- 1) Rendu Globe 3D + Lune ---
    float clat = cos(u_cam_lat), slat = sin(u_cam_lat);
    float clon = cos(u_cam_lon), slon = sin(u_cam_lon);

    vec3 cam_pos = vec3(clat * clon, slat, clat * slon) * u_cam_dist;
    vec3 forward = normalize(-cam_pos);
    vec3 up_ref = abs(forward.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
    vec3 right   = normalize(cross(forward, up_ref));
    vec3 up      = cross(right, forward);
    vec3 rd      = normalize(forward * 1.85 + right * p.x + up * p.y);

    vec3 col_3d = bg;
    float best_t = 1e6;

    // Halo atmosphérique externe autour de la Terre (0 discard)
    float b_earth = dot(cam_pos, rd);
    vec3 closest = cam_pos - rd * b_earth;
    float dist_axis = length(closest);
    float outer_halo = exp(-max(dist_axis - 1.0, 0.0) * 14.0) * step(0.0, -b_earth);
    col_3d += vec3(0.16, 0.45, 0.96) * outer_halo * 0.42;

    // Intersection Terre (rayon 1.0)
    vec2 hit_e = intersect_sphere(cam_pos, rd, vec3(0.0), 1.0);
    if (hit_e.x > 0.0) {
        best_t = hit_e.x;
        vec3 hit_p = cam_pos + rd * hit_e.x;
        col_3d = shade_earth(normalize(hit_p), -rd, sun_dir, false);
    }

    // Intersection Lune (rayon 0.273)
    vec2 hit_m = intersect_sphere(cam_pos, rd, u_moon_pos, 0.273);
    if (hit_m.x > 0.0 && hit_m.x < best_t) {
        vec3 hit_p = cam_pos + rd * hit_m.x;
        vec3 n_m = normalize(hit_p - u_moon_pos);
        col_3d = shade_moon(n_m, -rd, sun_dir);
    }

    // --- 2) Rendu Mappemonde Plate Interactive (Projection Équirectangulaire) ---
    vec3 col_2d = bg;
    vec2 map_uv = (v_uv - vec2(0.06, 0.12)) / vec2(0.88, 0.76);
    float in_map = step(0.0, map_uv.x) * step(map_uv.x, 1.0) * step(0.0, map_uv.y) * step(map_uv.y, 1.0);
    if (in_map > 0.5) {
        float lon = (map_uv.x - 0.5) * TAU + u_cam_lon;
        float lat = (0.5 - map_uv.y) * PI;
        vec3 n_flat = latlon_to_dir(lat, lon);
        vec3 flat_earth = shade_earth(n_flat, n_flat, sun_dir, true);

        // Grille latitude / longitude subtile (tous les 30°)
        float gx = smoothstep(0.015, 0.0, abs(fract(lon / (PI / 6.0)) - 0.5));
        float gy = smoothstep(0.015, 0.0, abs(fract(lat / (PI / 6.0)) - 0.5));
        flat_earth = mix(flat_earth, vec3(0.28, 0.65, 0.92), max(gx, gy) * 0.14);

        // Cadre fin cuivré autour de la mappemonde
        float border = max(
            smoothstep(0.006, 0.0, min(map_uv.x, 1.0 - map_uv.x)),
            smoothstep(0.008, 0.0, min(map_uv.y, 1.0 - map_uv.y))
        );
        col_2d = mix(flat_earth, vec3(0.85, 0.58, 0.30), border * 0.75);
    }

    // Morphing cubique fluide Globe 3D <-> Mappemonde plate (0 discard)
    float m = clamp(u_map_morph, 0.0, 1.0);
    float morph_s = m * m * (3.0 - 2.0 * m);
    vec3 final_col = mix(col_3d, col_2d, morph_s) * u_night_dim;

    frag_color = vec4(aces_filmic(final_col), 1.0);
}
"#;

pub struct SolarGlobeRenderer {
    program: glow::Program,
    earth_day_tex: glow::Texture,
    earth_night_tex: glow::Texture,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_earth_day: Option<glow::UniformLocation>,
    u_earth_night: Option<glow::UniformLocation>,
    u_aspect: Option<glow::UniformLocation>,
    u_time: Option<glow::UniformLocation>,
    u_cam_lat: Option<glow::UniformLocation>,
    u_cam_lon: Option<glow::UniformLocation>,
    u_cam_dist: Option<glow::UniformLocation>,
    u_map_morph: Option<glow::UniformLocation>,
    u_sun_dir: Option<glow::UniformLocation>,
    u_moon_pos: Option<glow::UniformLocation>,
    u_beacon_latlon: Option<glow::UniformLocation>,
    u_beacon_color: Option<glow::UniformLocation>,
    u_shockwave_t: Option<glow::UniformLocation>,
    u_night_dim: Option<glow::UniformLocation>,
}

impl SolarGlobeRenderer {
    unsafe fn load_etc2_tex(gl: &glow::Context, tex: glow::Texture, candidates: &[&str], scratch: &mut [u8]) {
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        let mut loaded = false;
        for path in candidates {
            if let Ok(mut f) = File::open(path) {
                if let Ok(n) = f.read(scratch) {
                    if n == EARTH_ETC2_BYTES {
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
                        log::info!("GAIA-SOLAR-GLOBE : Texture ETC2 chargée ({})", path);
                        loaded = true;
                        break;
                    }
                }
            }
        }
        if !loaded {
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

    /// Initialise le shader et charge les textures ETC2 Jour & Nuit
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let program = crate::shader_cache::load_or_compile_cached_program(
            gl,
            "solar_worldmap_live",
            SOLAR_GLOBE_VERT,
            SOLAR_WORLDMAP_FRAG,
        );

        let earth_day_tex = gl.create_texture()?;
        let earth_night_tex = gl.create_texture()?;
        let mut scratch = vec![0u8; EARTH_ETC2_BYTES];

        Self::load_etc2_tex(
            gl,
            earth_day_tex,
            &[
                "/data/data/org.gaiatv.gaia/files/earth_day_1024x512.etc2",
                "/sdcard/Download/earth_day_1024x512.etc2",
                "/sdcard/Android/data/com.alienware.jarvistv/files/earth_day_1024x512.etc2",
                "src/earth_day_1024x512.etc2",
            ],
            &mut scratch,
        );

        Self::load_etc2_tex(
            gl,
            earth_night_tex,
            &[
                "/data/data/org.gaiatv.gaia/files/earth_night_1024x512.etc2",
                "/sdcard/Download/earth_night_1024x512.etc2",
                "/sdcard/Android/data/com.alienware.jarvistv/files/earth_night_1024x512.etc2",
                "src/earth_night_1024x512.etc2",
            ],
            &mut scratch,
        );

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
            u_cam_lat: gl.get_uniform_location(program, "u_cam_lat"),
            u_cam_lon: gl.get_uniform_location(program, "u_cam_lon"),
            u_cam_dist: gl.get_uniform_location(program, "u_cam_dist"),
            u_map_morph: gl.get_uniform_location(program, "u_map_morph"),
            u_sun_dir: gl.get_uniform_location(program, "u_sun_dir"),
            u_moon_pos: gl.get_uniform_location(program, "u_moon_pos"),
            u_beacon_latlon: gl.get_uniform_location(program, "u_beacon_latlon"),
            u_beacon_color: gl.get_uniform_location(program, "u_beacon_color"),
            u_shockwave_t: gl.get_uniform_location(program, "u_shockwave_t"),
            u_night_dim: gl.get_uniform_location(program, "u_night_dim"),
            program,
            earth_day_tex,
            earth_night_tex,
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

        gl.use_program(Some(self.program));

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.earth_day_tex));
        if let Some(l) = self.u_earth_day.as_ref() { gl.uniform_1_i32(Some(l), 0); }

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.earth_night_tex));
        if let Some(l) = self.u_earth_night.as_ref() { gl.uniform_1_i32(Some(l), 1); }

        if let Some(l) = self.u_aspect.as_ref() { gl.uniform_1_f32(Some(l), aspect.max(0.1)); }
        if let Some(l) = self.u_time.as_ref() { gl.uniform_1_f32(Some(l), elapsed_secs); }
        if let Some(l) = self.u_cam_lat.as_ref() { gl.uniform_1_f32(Some(l), state.pitch); }
        if let Some(l) = self.u_cam_lon.as_ref() { gl.uniform_1_f32(Some(l), state.yaw); }
        if let Some(l) = self.u_cam_dist.as_ref() { gl.uniform_1_f32(Some(l), state.cam_dist); }
        if let Some(l) = self.u_map_morph.as_ref() { gl.uniform_1_f32(Some(l), state.map_morph); }
        if let Some(l) = self.u_sun_dir.as_ref() {
            gl.uniform_3_f32(Some(l), ephem.sun_dir[0], ephem.sun_dir[1], ephem.sun_dir[2]);
        }
        if let Some(l) = self.u_moon_pos.as_ref() {
            gl.uniform_3_f32(Some(l), ephem.moon_pos[0], ephem.moon_pos[1], ephem.moon_pos[2]);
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
        gl.delete_texture(self.earth_day_tex);
        gl.delete_texture(self.earth_night_tex);
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
    }
}'''

# Replace from `pub const SOLAR_GLOBE_FRAG` up to `#[derive(Clone, Copy)]\npub struct SolarHudBannerBuf`
pattern = r'pub const SOLAR_GLOBE_FRAG: &str = r#\"#version 300 es.*?pub unsafe fn destroy\(.*?\}\s*\}'
new_sg, count = re.subn(pattern, new_frag_and_renderer, sg, flags=re.DOTALL)
print(f'Replaced shader and renderer block: {count} occurrence(s)')
assert count == 1, 'Failed to replace shader block!'

with open(r'C:\GAIA-TV\gaia-native\src\solar_globe.rs', 'w', encoding='utf-8') as f:
    f.write(new_sg)
print('Updated src/solar_globe.rs successfully')

# 2. Update src/lib.rs: Invert D-pad UP (19) and DOWN (20) for the Globe
with open(r'C:\GAIA-TV\gaia-native\src\lib.rs', 'r', encoding='utf-8') as f:
    lib = f.read()

# Invert lines 1929-1930
old_globe_keys = '''                19 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.5, 0.0, 0.05); self.refresh_hud_buffers(); }
                20 => { self.shell.solar.apply_stick_or_dpad(0.0, -0.5, 0.0, 0.05); self.refresh_hud_buffers(); }'''

new_globe_keys = '''                19 => { self.shell.solar.apply_stick_or_dpad(0.0, -0.5, 0.0, 0.05); self.refresh_hud_buffers(); } // HAUT inversé
                20 => { self.shell.solar.apply_stick_or_dpad(0.0, 0.5, 0.0, 0.05); self.refresh_hud_buffers(); }  // BAS inversé'''

assert old_globe_keys in lib, 'Failed to find old globe keys in lib.rs!'
lib = lib.replace(old_globe_keys, new_globe_keys)

# Also update night_dim in lib.rs around line 2370
old_sync = '''        self.shell.solar.beacon_lat_rad = c_pin.lat_deg.to_radians();
        self.shell.solar.beacon_lon_rad = c_pin.lon_deg.to_radians();
        self.shell.solar.beacon_color = c_pin.beacon_rgb;'''

new_sync = '''        self.shell.solar.beacon_lat_rad = c_pin.lat_deg.to_radians();
        self.shell.solar.beacon_lon_rad = c_pin.lon_deg.to_radians();
        self.shell.solar.beacon_color = c_pin.beacon_rgb;
        self.shell.solar.night_dim = if self.night_mode { 0.72 } else { 1.0 };'''

assert old_sync in lib, 'Failed to find old sync in lib.rs!'
lib = lib.replace(old_sync, new_sync)

with open(r'C:\GAIA-TV\gaia-native\src\lib.rs', 'w', encoding='utf-8') as f:
    f.write(lib)
print('Updated src/lib.rs successfully')

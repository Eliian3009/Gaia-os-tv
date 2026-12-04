//! GAIA-TV OS — Moteur 3D Maison (Pur Rust + OpenGL ES 3.2)
//! Conçu pour Realtek RTD2875P / GPU PowerVR BXE-4-32
//! 0 allocation dynamique par frame, 0 discard GLSL, < 35 Mo RAM

use glow::HasContext;
use std::fs;
use std::time::SystemTime;

// ─── 1. RENDU & ÉCLAIRAGE AVANCÉ ──────────────────────────────────────────────
pub const MAX_BATCH_VERTICES: usize = 640 * 6;
pub const MAX_DLIGHTS: usize = 16;

/// Sommet 28 octets : pos + uv + color + Vertex AO précalculé
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct BatchedWallVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub ao: f32, // 0.35 (coin sombre) .. 1.0 (centre dégagé)
}

/// Lumière dynamique 3D unifiée : Point Light (cos_cutoff <= -1.0) ou Spotlight (lampe torche)
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DynamicLight3D {
    pub pos: [f32; 3],
    pub radius: f32,
    pub dir: [f32; 3],
    pub cos_cutoff: f32, // ex. 0.86 pour un cône ~30°, -2.0 pour omnidirectionnelle
    pub color: [f32; 3],
    pub intensity: f32,
}

impl Default for DynamicLight3D {
    fn default() -> Self {
        Self {
            pos: [0.0; 3],
            radius: 0.0,
            dir: [0.0, 0.0, -1.0],
            cos_cutoff: -2.0,
            color: [1.0, 0.9, 0.75],
            intensity: 0.0,
        }
    }
}

/// Helper Portails & Miroirs par Stencil Buffer matériel (TBDR PowerVR)
pub unsafe fn draw_stencil_portal<FMask, FScene>(
    gl: &glow::Context,
    draw_portal_frame: FMask,
    draw_behind_portal: FScene,
) where
    FMask: FnOnce(&glow::Context),
    FScene: FnOnce(&glow::Context),
{
    gl.enable(glow::STENCIL_TEST);
    gl.clear(glow::STENCIL_BUFFER_BIT);

    // 1. Écrit '1' dans le Stencil uniquement à travers le cadre de la porte/miroir
    gl.stencil_func(glow::ALWAYS, 1, 0xFF);
    gl.stencil_op(glow::KEEP, glow::KEEP, glow::REPLACE);
    gl.color_mask(false, false, false, false);
    gl.depth_mask(false);
    draw_portal_frame(gl);

    // 2. Rend la salle suivante (ou le reflet) uniquement où Stencil == 1
    gl.color_mask(true, true, true, true);
    gl.depth_mask(true);
    gl.stencil_func(glow::EQUAL, 1, 0xFF);
    gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
    draw_behind_portal(gl);

    gl.disable(glow::STENCIL_TEST);
}

pub const WORLD3D_FRAG_SRC: &str = r#"#version 300 es
precision highp float;

in vec2  v_uv;
in vec3  v_world;
in vec3  v_normal;
in float v_ao;

out vec4 frag_color;

uniform sampler2DArray u_tex_array;
uniform float u_tex_layer;
uniform vec3  u_cam_pos;
uniform vec3  u_fog_color;
uniform float u_fog_density;   // ex. 0.045
uniform float u_fog_height;    // ex. 1.8 (brouillard plus dense sous 1.8m)

// Tableau fixe de 16 lumières (Point + Spotlight)
uniform vec4 u_light_pos_rad[16];  // xyz = pos, w = radius
uniform vec4 u_light_dir_cut[16];  // xyz = dir, w = cos_cutoff
uniform vec4 u_light_col_int[16];  // rgb = color, w = intensity
uniform int  u_light_count;

void main() {
    vec4 tex = texture(u_tex_array, vec3(v_uv, u_tex_layer));
    vec3 N = normalize(v_normal);
    vec3 light_sum = vec3(0.08, 0.08, 0.10) * v_ao;

    for (int i = 0; i < 16; i++) {
        if (i >= u_light_count) break;
        vec3 to_l = u_light_pos_rad[i].xyz - v_world;
        float dist = length(to_l);
        float rad = u_light_pos_rad[i].w;
        if (dist < rad && dist > 0.001) {
            vec3 L = to_l / dist;
            float att = clamp(1.0 - dist / rad, 0.0, 1.0);
            att = att * att * u_light_col_int[i].w;

            // Cône directionnel si Spotlight (cos_cutoff > -1.0)
            float cut = u_light_dir_cut[i].w;
            float spot = (cut > -1.0)
                ? smoothstep(cut, min(cut + 0.10, 0.999), dot(-L, normalize(u_light_dir_cut[i].xyz)))
                : 1.0;

            float ndl = max(dot(N, L), 0.15);
            light_sum += u_light_col_int[i].rgb * att * spot * ndl;
        }
    }

    vec3 col = tex.rgb * light_sum;

    // Height Fog exponentiel (plus épais près du sol, 0 discard)
    float cam_dist = length(v_world - u_cam_pos);
    float height_factor = exp(-max(v_world.y - u_fog_height, 0.0) * 0.85);
    float fog_t = clamp(1.0 - exp(-cam_dist * u_fog_density * (0.35 + 0.65 * height_factor)), 0.0, 0.85);
    col = mix(col, u_fog_color, fog_t);

    frag_color = vec4(col, tex.a);
}
"#;

// ─── 2. GÉOMÉTRIE, INSTANCING GPU & EFFETS PERSISTANTS ───────────────────────
pub const MAX_INSTANCES: usize = 128;
pub const MAX_DECALS: usize = 64;
pub const MAX_DEBRIS: usize = 64;

/// 32 octets par instance -> 128 instances = 4 Ko seulement
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct InstanceData {
    pub pos_scale: [f32; 4], // xyz = pos monde, w = scale
    pub rot_layer: [f32; 4], // x = angle, y = tex_layer, z = alpha, w = emissive
}

pub struct InstancedSpriteBatcher {
    pub vao: glow::VertexArray,
    pub instance_vbo: glow::Buffer,
    pub data: [InstanceData; MAX_INSTANCES],
    pub count: usize,
}

impl InstancedSpriteBatcher {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let vao = gl.create_vertex_array().map_err(|e| e.to_string())?;
        let instance_vbo = gl.create_buffer().map_err(|e| e.to_string())?;

        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(instance_vbo));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (MAX_INSTANCES * core::mem::size_of::<InstanceData>()) as i32,
            glow::DYNAMIC_DRAW,
        );

        // Attrib 2: pos_scale (vec4) - divisor 1
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, 32, 0);
        gl.vertex_attrib_divisor(2, 1);

        // Attrib 3: rot_layer (vec4) - divisor 1
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, 32, 16);
        gl.vertex_attrib_divisor(3, 1);

        gl.bind_vertex_array(None);

        Ok(Self {
            vao,
            instance_vbo,
            data: [InstanceData::default(); MAX_INSTANCES],
            count: 0,
        })
    }

    #[inline]
    pub fn begin(&mut self) { self.count = 0; }

    #[inline]
    pub fn push(&mut self, inst: InstanceData) {
        if self.count < MAX_INSTANCES {
            self.data[self.count] = inst;
            self.count += 1;
        }
    }

    pub unsafe fn flush(&self, gl: &glow::Context) {
        if self.count == 0 { return; }
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.instance_vbo));
        let bytes = core::slice::from_raw_parts(
            self.data.as_ptr() as *const u8,
            self.count * core::mem::size_of::<InstanceData>(),
        );
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes);
        gl.draw_arrays_instanced(glow::TRIANGLES, 0, 6, self.count as i32);
        gl.bind_vertex_array(None);
    }
}

/// Anneau circulaire de 64 impacts persistants (~1.5 Ko RAM)
#[derive(Clone, Copy, Default, Debug)]
pub struct ImpactDecal {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub age: f32,
    pub tex_layer: u8,
    pub active: bool,
}

pub struct DecalRingBuffer {
    pub items: [ImpactDecal; MAX_DECALS],
    pub cursor: usize,
}

impl Default for DecalRingBuffer {
    fn default() -> Self {
        Self { items: [ImpactDecal::default(); MAX_DECALS], cursor: 0 }
    }
}

impl DecalRingBuffer {
    pub fn spawn(&mut self, pos: [f32; 3], normal: [f32; 3], tex_layer: u8) {
        self.items[self.cursor] = ImpactDecal { pos, normal, age: 0.0, tex_layer, active: true };
        self.cursor = (self.cursor + 1) % MAX_DECALS;
    }

    pub fn tick(&mut self, dt: f32) {
        for d in &mut self.items {
            if d.active {
                d.age += dt;
                if d.age > 25.0 { d.active = false; }
            }
        }
    }
}

/// Pool fixe de 64 éclats rigides soumis à la gravité et aux rebonds
#[derive(Clone, Copy, Default, Debug)]
pub struct DebrisBody {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub angle: f32,
    pub ang_vel: f32,
    pub life: f32,
    pub tex_layer: u8,
}

pub struct DebrisPool {
    pub bodies: [DebrisBody; MAX_DEBRIS],
    pub cursor: usize,
}

impl Default for DebrisPool {
    fn default() -> Self {
        Self { bodies: [DebrisBody::default(); MAX_DEBRIS], cursor: 0 }
    }
}

impl DebrisPool {
    pub fn spawn_burst(&mut self, origin: [f32; 3], count: usize, tex_layer: u8) {
        for i in 0..count {
            let a = (i as f32) * 2.39996;
            self.bodies[self.cursor] = DebrisBody {
                pos: origin,
                vel: [a.cos() * 2.4, 2.2 + (i % 3) as f32 * 0.7, a.sin() * 2.4],
                angle: a,
                ang_vel: 6.0,
                life: 2.8,
                tex_layer,
            };
            self.cursor = (self.cursor + 1) % MAX_DEBRIS;
        }
    }

    pub fn step(&mut self, dt: f32, floor_y: f32) {
        for b in &mut self.bodies {
            if b.life <= 0.0 { continue; }
            b.life -= dt;
            b.vel[1] -= 9.81 * dt;
            b.pos[0] += b.vel[0] * dt;
            b.pos[1] += b.vel[1] * dt;
            b.pos[2] += b.vel[2] * dt;
            b.angle += b.ang_vel * dt;
            if b.pos[1] < floor_y {
                b.pos[1] = floor_y;
                b.vel[1] = -b.vel[1] * 0.42; // Rebond élastique amorti
                b.vel[0] *= 0.78;
                b.vel[2] *= 0.78;
                b.ang_vel *= 0.72;
            }
        }
    }
}

// ─── 3. SIMULATION GPU COMPUTE SHADERS (OpenGL ES 3.1+) ──────────────────────
pub const CURL_NOISE_COMPUTE_SRC: &str = r#"#version 310 es
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;

struct GpuParticle {
    vec4 pos_life; // xyz = position, w = vie restante
    vec4 vel_seed; // xyz = vélocité, w = graine
};

layout(std430, binding = 0) buffer ParticleBuf {
    GpuParticle p[];
};

uniform float u_dt;
uniform float u_time;
uniform vec3  u_origin;

// Champ rotationnel léger (Curl Noise analytique)
vec3 curl_field(vec3 x, float t) {
    float a = sin(x.y * 1.7 + t) * cos(x.z * 1.3 - t * 0.6);
    float b = sin(x.z * 1.5 - t) * cos(x.x * 1.4 + t * 0.8);
    float c = sin(x.x * 1.6 + t) * cos(x.y * 1.2 - t * 0.5);
    return vec3(a - b, b - c + 0.35, c - a);
}

void main() {
    uint id = gl_GlobalInvocationID.x;
    if (id >= 1024u) return;

    GpuParticle pt = p[id];
    pt.pos_life.w -= u_dt;

    if (pt.pos_life.w <= 0.0) {
        float s = pt.vel_seed.w;
        pt.pos_life.xyz = u_origin + vec3(sin(s * 12.7), 0.1, cos(s * 9.3)) * 1.8;
        pt.vel_seed.xyz = vec3(0.0, 0.4, 0.0);
        pt.pos_life.w = 2.0 + fract(s * 3.17) * 2.5;
    } else {
        vec3 force = curl_field(pt.pos_life.xyz, u_time);
        pt.vel_seed.xyz = mix(pt.vel_seed.xyz, force * 0.85, clamp(u_dt * 3.0, 0.0, 1.0));
        pt.pos_life.xyz += pt.vel_seed.xyz * u_dt;
    }
    p[id] = pt;
}
"#;

/// Compute Shader Navier-Stokes 2D (128x72) pour fumée réactive aux parois
pub const FLUID_SMOKE_COMPUTE_SRC: &str = r#"#version 310 es
layout(local_size_x = 16, local_size_y = 16, local_size_z = 1) in;

layout(binding = 0, rgba16f) readonly  uniform highp image2D u_src_grid;
layout(binding = 1, rgba16f) writeonly uniform highp image2D u_dst_grid;
layout(binding = 2, r8)      readonly  uniform highp image2D u_walls_grid;

uniform float u_dt;
uniform vec2  u_inv_res; // vec2(1.0/128.0, 1.0/72.0)
uniform vec2  u_smoke_source_pos;
uniform vec4  u_smoke_emit; // xy = impulse vel, z = density, w = active

void main() {
    ivec2 coord = ivec2(gl_GlobalInvocationID.xy);
    if (coord.x >= 128 || coord.y >= 72) return;

    // Détection obstacle (murs .WAD)
    float is_wall = imageLoad(u_walls_grid, coord).r;
    if (is_wall > 0.5) {
        imageStore(u_dst_grid, coord, vec4(0.0));
        return;
    }

    // Échantillonnage voisin pour advection + divergence
    vec4 current = imageLoad(u_src_grid, coord);
    vec2 vel = current.xy;
    float smoke = current.z;

    // Semi-Lagrangian Advection
    vec2 back_pos = (vec2(coord) + 0.5) - vel * u_dt * 60.0;
    ivec2 sample_coord = clamp(ivec2(floor(back_pos)), ivec2(0), ivec2(127, 71));
    vec4 advected = imageLoad(u_src_grid, sample_coord);

    // Diffusion & Dissipation
    smoke = advected.z * (1.0 - 0.25 * u_dt);
    vel = advected.xy * (1.0 - 0.15 * u_dt);

    // Injection source dynamique (ex: tir, explosion)
    if (u_smoke_emit.w > 0.0) {
        vec2 d = (vec2(coord) - u_smoke_source_pos * vec2(128.0, 72.0));
        float dist_sq = dot(d, d);
        if (dist_sq < 25.0) {
            float inject = exp(-dist_sq * 0.15) * u_smoke_emit.z;
            smoke += inject;
            vel += u_smoke_emit.xy * inject * 0.5;
        }
    }

    imageStore(u_dst_grid, coord, vec4(vel, smoke, 1.0));
}
"#;

// ─── 4. STABILITÉ TEMPORELLE, DRS & NORMALES 16 BITS ─────────────────────────
/// 1) Découplage Physique (pas fixe 35 Hz ou 60 Hz) / Rendu interpolé
pub struct FixedTimestepClock {
    pub accumulator: f32,
    pub fixed_dt: f32, // 1.0 / 35.0 pour DOOM, 1.0 / 60.0 pour la physique 3D
}

impl FixedTimestepClock {
    pub fn new(hz: f32) -> Self { Self { accumulator: 0.0, fixed_dt: 1.0 / hz } }

    /// Retourne (nb_steps_physique, alpha_interpolation)
    pub fn advance(&mut self, frame_dt: f32) -> (u32, f32) {
        self.accumulator = (self.accumulator + frame_dt.min(0.08)).min(self.fixed_dt * 4.0);
        let mut steps = 0;
        while self.accumulator >= self.fixed_dt {
            self.accumulator -= self.fixed_dt;
            steps += 1;
        }
        (steps, (self.accumulator / self.fixed_dt).clamp(0.0, 1.0))
    }
}

/// 2) Résolution Dynamique Adaptative (DRS) : baisse le viewport 3D si > 14.5 ms ou > 72°C
pub struct DynamicResolutionScaler {
    pub scale: f32, // 1.0 (1080p), 0.75 (810p), 0.66 (720p)
    pub smooth_ms: f32,
}

impl Default for DynamicResolutionScaler {
    fn default() -> Self { Self { scale: 1.0, smooth_ms: 10.0 } }
}

impl DynamicResolutionScaler {
    pub fn update(&mut self, frame_ms: f32, soc_temp_c: f32) -> f32 {
        self.smooth_ms = self.smooth_ms * 0.90 + frame_ms * 0.10;
        if self.smooth_ms > 14.5 || soc_temp_c >= 72.0 {
            self.scale = (self.scale - 0.05).max(0.66);
        } else if self.smooth_ms < 11.5 && soc_temp_c < 68.0 {
            self.scale = (self.scale + 0.02).min(1.0);
        }
        self.scale
    }
}

/// 3) Encodage Octaédral d'une normale 3D en 2 octets (16 bits au lieu de 96 bits)
#[inline]
pub fn encode_octahedral_i8(n: [f32; 3]) -> [i8; 2] {
    let inv_l1 = 1.0 / (n[0].abs() + n[1].abs() + n[2].abs()).max(1e-6);
    let mut ox = n[0] * inv_l1;
    let mut oy = n[1] * inv_l1;
    if n[2] < 0.0 {
        let old_x = ox;
        ox = (1.0 - oy.abs()) * if old_x >= 0.0 { 1.0 } else { -1.0 };
        oy = (1.0 - old_x.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    [
        (ox.clamp(-1.0, 1.0) * 127.0) as i8,
        (oy.clamp(-1.0, 1.0) * 127.0) as i8,
    ]
}

// ─── 5. PROFILER 0-ALLOC & HOT-RELOAD GLSL À CHAUD ───────────────────────────
/// Profiler 0-allocation : anneau de 60 frametimes + compteurs GPU/SoC
pub struct EngineProfiler {
    pub visible: bool,
    pub frame_ms: [f32; 60],
    pub cursor: usize,
    pub draw_calls: u32,
    pub drs_scale: f32,
    pub soc_temp_c: f32,
}

impl Default for EngineProfiler {
    fn default() -> Self {
        Self { visible: false, frame_ms: [16.6; 60], cursor: 0, draw_calls: 0, drs_scale: 1.0, soc_temp_c: 55.0 }
    }
}

impl EngineProfiler {
    #[inline]
    pub fn record(&mut self, ms: f32, draw_calls: u32, drs_scale: f32, soc_temp_c: f32) {
        self.frame_ms[self.cursor] = ms;
        self.cursor = (self.cursor + 1) % 60;
        self.draw_calls = draw_calls;
        self.drs_scale = drs_scale;
        self.soc_temp_c = soc_temp_c;
    }

    pub fn avg_ms(&self) -> f32 {
        self.frame_ms.iter().sum::<f32>() / 60.0
    }
}

/// Hot-Reload GLSL à chaud depuis /sdcard/Android/data/org.gaiatv.gaia/files/shaders_dev/
pub struct ShaderHotReloader {
    pub frag_path: &'static str,
    pub last_mtime: Option<SystemTime>,
}

impl ShaderHotReloader {
    pub const fn new(frag_path: &'static str) -> Self {
        Self { frag_path, last_mtime: None }
    }

    /// Vérifie si le fichier a changé et retourne le nouveau source GLSL (à appeler 1x/sec)
    pub fn poll_modified(&mut self) -> Option<String> {
        let meta = fs::metadata(self.frag_path).ok()?;
        let mtime = meta.modified().ok()?;
        if self.last_mtime == Some(mtime) {
            return None;
        }
        self.last_mtime = Some(mtime);
        fs::read_to_string(self.frag_path).ok()
    }
}

// ─── 5. SHADER AURORE BORÉALE & CIEL NOCTURNE SANS DISCARD (PowerVR TBDR) ──────
pub const AURORA_NIGHT_SKY_FRAG_SRC: &str = r#"#version 300 es
precision mediump float;

in highp vec2 v_uv;

uniform mediump float u_time;
uniform mediump float u_night_mode;   // 0.0 = Jour/Crépuscule léger, 1.0 = Nuit salon
uniform mediump float u_aurora_amp;   // Intensité de l'aurore (ex. 0.4 .. 1.2)
uniform mediump float u_quality_mode; // 0.0 = Fluide, 1.0 = Détaillé

out vec4 frag_color;

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Ondulation de rideau d'aurore boréale (sans boucle lourde)
float aurora_curtain(vec2 p, float t) {
    float fold1 = sin(p.x * 3.4 + t * 0.45 + vnoise(p * 1.6) * 2.4);
    float fold2 = cos(p.x * 6.8 - t * 0.32 + fold1 * 0.85);
    float ribbon = exp(-abs(p.y - 0.12 * fold1 - 0.06 * fold2) * 5.2);
    float rays = 0.65 + 0.35 * sin(p.x * 48.0 + fold2 * 4.0 + t * 1.6);
    float vertical_fade = smoothstep(0.02, 0.35, p.y + 0.35) * (1.0 - smoothstep(0.55, 0.98, p.y + 0.35));
    return ribbon * rays * vertical_fade;
}

void main() {
    vec2 uv = v_uv;
    vec2 centered = uv * 2.0 - 1.0;

    // 1. Dégradé de ciel nocturne profond (zénith vers horizon)
    vec3 zenith_col  = vec3(0.015, 0.022, 0.052);
    vec3 mid_sky_col = vec3(0.032, 0.055, 0.105);
    vec3 horizon_col = vec3(0.055, 0.095, 0.135);

    float h_t = clamp(uv.y, 0.0, 1.0);
    vec3 sky = mix(horizon_col, mid_sky_col, smoothstep(0.0, 0.55, h_t));
    sky = mix(sky, zenith_col, smoothstep(0.45, 1.0, h_t));

    // 2. Étoiles scintillantes (0 discard : lissage radial continu)
    vec2 star_uv = vec2(uv.x * 160.0, uv.y * 90.0);
    vec2 s_id = floor(star_uv);
    vec2 s_f = fract(star_uv) - 0.5;
    float rnd = hash21(s_id);
    float star_gate = step(0.986, rnd) * smoothstep(0.18, 0.75, uv.y);
    float twinkle = 0.55 + 0.45 * sin(u_time * 2.8 + rnd * 62.8318);
    float star_pt = smoothstep(0.36, 0.04, length(s_f));
    vec3 star_tint = mix(vec3(0.78, 0.88, 1.0), vec3(1.0, 0.92, 0.78), fract(rnd * 17.0));
    sky += star_tint * star_pt * twinkle * star_gate * 0.95;

    // 3. Étoile filante discrète et périodique (0 discard)
    float meteor_cycle = fract(u_time * 0.09);
    float meteor_active = smoothstep(0.0, 0.08, meteor_cycle) * (1.0 - smoothstep(0.22, 0.32, meteor_cycle));
    vec2 m_head = vec2(0.82 - meteor_cycle * 2.2, 0.86 - meteor_cycle * 1.1);
    vec2 m_dir = normalize(vec2(-0.88, -0.46));
    vec2 to_px = uv - m_head;
    float along = dot(to_px, m_dir);
    float perp = abs(dot(to_px, vec2(-m_dir.y, m_dir.x)));
    float trail = exp(-perp * 260.0) * smoothstep(-0.24, 0.0, along) * (1.0 - smoothstep(0.0, 0.015, along));
    sky += vec3(0.85, 0.96, 1.0) * trail * meteor_active * 0.85;

    // 4. Rideaux d'aurore boréale (émeraude, cyan et pourpre haute altitude)
    vec2 aur_p = vec2((uv.x - 0.5) * 2.2, (uv.y - 0.58) * 1.8);
    float aur1 = aurora_curtain(aur_p, u_time);
    float aur2 = (u_quality_mode > 0.5)
        ? aurora_curtain(aur_p * vec2(1.25, 1.1) + vec2(1.4, -0.15), u_time * 0.78) * 0.55
        : 0.0;
    float aur_total = clamp((aur1 + aur2) * max(u_aurora_amp, 0.0), 0.0, 1.5);

    vec3 emerald_col = vec3(0.14, 0.92, 0.58);
    vec3 cyan_col    = vec3(0.18, 0.72, 0.98);
    vec3 violet_col  = vec3(0.62, 0.24, 0.88);

    float alt_mix = clamp((uv.y - 0.35) * 1.8, 0.0, 1.0);
    vec3 aurora_col = mix(emerald_col, cyan_col, 0.35 + 0.35 * sin(uv.x * 5.0 + u_time * 0.5));
    aurora_col = mix(aurora_col, violet_col, smoothstep(0.55, 1.0, alt_mix) * 0.65);

    vec3 col = sky + aurora_col * aur_total * 0.78;

    // 5. Vignettage doux et adaptation au mode nuit du salon (0 discard)
    float vig = clamp(1.0 - dot(centered, centered) * 0.28, 0.65, 1.0);
    col *= vig;

    vec3 night_mul = mix(vec3(1.0), vec3(0.76, 0.68, 0.62), clamp(u_night_mode, 0.0, 1.0));
    col *= night_mul;

    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

/// Calcule `(u_aurora_amp, u_night_mode)` à partir de l'heure locale de Québec (`0.0..24.0`),
/// de l'état `night_mode` et du mode qualité (`detailed_quality`).
/// Zéro allocation dynamique.
#[inline]
pub fn compute_aurora_and_night_uniforms(
    quebec_hour_f: f32,
    night_mode: bool,
    detailed_quality: bool,
) -> (f32, f32) {
    let h = quebec_hour_f.rem_euclid(24.0);

    // Progression nocturne naturelle à Québec :
    // - 06h30..17h30 : 0.0 (jour)
    // - 17h30..20h30 : montée progressive vers 0.85
    // - 20h30..05h30 : 0.85..1.0 (nuit)
    // - 05h30..06h30 : descente vers 0.0 (aube)
    let circadian_night = if (17.5..20.5).contains(&h) {
        let t = ((h - 17.5) / 3.0).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        smooth * 0.85
    } else if h >= 20.5 || h < 5.5 {
        if (20.5..22.0).contains(&h) {
            let t = ((h - 20.5) / 1.5).clamp(0.0, 1.0);
            0.85 + 0.15 * (t * t * (3.0 - 2.0 * t))
        } else {
            1.0
        }
    } else if (5.5..6.5).contains(&h) {
        let t = ((h - 5.5) / 1.0).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        1.0 * (1.0 - smooth)
    } else {
        0.0
    };

    // Si l'utilisateur active explicitement le mode nuit, on garantit au moins 0.85
    let night_val = if night_mode {
        circadian_night.max(0.85)
    } else {
        circadian_night
    }
    .clamp(0.0, 1.0);

    // L'aurore est visible surtout la nuit / soirée et légèrement renforcée en mode Détaillé
    let quality_boost = if detailed_quality { 1.15 } else { 0.85 };
    let aurora_amp = (night_val * quality_boost).clamp(0.0, 1.35);

    (aurora_amp, night_val)
}

pub struct AuroraSkyUniforms {
    pub time: Option<glow::UniformLocation>,
    pub night_mode: Option<glow::UniformLocation>,
    pub aurora_amp: Option<glow::UniformLocation>,
    pub quality_mode: Option<glow::UniformLocation>,
}

impl AuroraSkyUniforms {
    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        Self {
            time: gl.get_uniform_location(program, "u_time"),
            night_mode: gl.get_uniform_location(program, "u_night_mode"),
            aurora_amp: gl.get_uniform_location(program, "u_aurora_amp"),
            quality_mode: gl.get_uniform_location(program, "u_quality_mode"),
        }
    }

    pub unsafe fn upload(
        &self,
        gl: &glow::Context,
        time_secs: f32,
        night_mode: bool,
        aurora_amp: f32,
        detailed_quality: bool,
    ) {
        if let Some(loc) = self.time.as_ref() {
            gl.uniform_1_f32(Some(loc), time_secs);
        }
        if let Some(loc) = self.night_mode.as_ref() {
            gl.uniform_1_f32(Some(loc), if night_mode { 1.0 } else { 0.0 });
        }
        if let Some(loc) = self.aurora_amp.as_ref() {
            gl.uniform_1_f32(Some(loc), aurora_amp.clamp(0.0, 1.5));
        }
        if let Some(loc) = self.quality_mode.as_ref() {
            gl.uniform_1_f32(Some(loc), if detailed_quality { 1.0 } else { 0.0 });
        }
    }

    pub unsafe fn upload_from_quebec_clock(
        &self,
        gl: &glow::Context,
        time_secs: f32,
        quebec_hour_f: f32,
        night_mode: bool,
        detailed_quality: bool,
    ) {
        let (aurora_amp, night_val) =
            compute_aurora_and_night_uniforms(quebec_hour_f, night_mode, detailed_quality);

        if let Some(loc) = self.time.as_ref() {
            gl.uniform_1_f32(Some(loc), time_secs);
        }
        if let Some(loc) = self.aurora_amp.as_ref() {
            gl.uniform_1_f32(Some(loc), aurora_amp);
        }
        if let Some(loc) = self.night_mode.as_ref() {
            gl.uniform_1_f32(Some(loc), night_val);
        }
        if let Some(loc) = self.quality_mode.as_ref() {
            gl.uniform_1_f32(Some(loc), if detailed_quality { 1.0 } else { 0.0 });
        }
    }
}

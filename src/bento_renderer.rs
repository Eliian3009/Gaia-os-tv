//! GAIA-TV OS — Bento Renderer VisionOS GLSL 300 es (PowerVR BXE-4-32, 1080p, 60 FPS)
//! Module autonome, zéro-allocation par frame, calibré pour OpenGL ES 3.0 via glow.
//! - Ressort amorti critique (Spring1D / Spring2D) sur la caméra parallaxe et le focus des cartes.
//! - Fond diurne en ping-pong ETC2_RGB (13 phases KTX) + interpolation cubique d'Hermite S(t) = 3t^2 - 2t^3.
//! - Flou Dual Kawase 480x270 en cache (calculé uniquement en cas de mouvement caméra ou de variation horaire).
//! - Rendu Glassmorphism (GLASS_CARD_VERT + GLASS_CARD_FRAG) 0 discard, liseré spéculaire et ombre portée SDF.

use glow::HasContext;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiurnalTheme {
    MontFuji = 0,
    DanDaDan = 1,
    DanDaDanV2 = 2,
}

impl DiurnalTheme {
    pub const fn label(self) -> &'static str {
        match self {
            Self::MontFuji => "Thème : Mont Fuji",
            Self::DanDaDan => "Thème : Dan Da Dan",
            Self::DanDaDanV2 => "Thème : Dan Da Dan V2",
        }
    }

    pub const fn pc_dir(self) -> &'static str {
        match self {
            Self::MontFuji => "diurnal_pc",
            Self::DanDaDan => "diurnal_dandadan_pc",
            Self::DanDaDanV2 => "diurnal_dandadan_v2_ktx_4k",
        }
    }

    pub const fn android_dir(self) -> &'static str {
        match self {
            Self::MontFuji => "diurnal",
            Self::DanDaDan => "diurnal_dandadan",
            Self::DanDaDanV2 => "diurnal_dandadan_v2",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::MontFuji => Self::DanDaDan,
            Self::DanDaDan => Self::DanDaDanV2,
            Self::DanDaDanV2 => Self::MontFuji,
        }
    }
}

static ACTIVE_DIURNAL_THEME: AtomicU32 = AtomicU32::new(0);

#[inline]
pub fn set_diurnal_theme(t: DiurnalTheme) {
    ACTIVE_DIURNAL_THEME.store(t as u32, Ordering::Relaxed);
}

#[inline]
pub fn get_diurnal_theme() -> DiurnalTheme {
    match ACTIVE_DIURNAL_THEME.load(Ordering::Relaxed) {
        1 => DiurnalTheme::DanDaDan,
        2 => DiurnalTheme::DanDaDanV2,
        _ => DiurnalTheme::MontFuji,
    }
}

// ─── Constantes 1080p Viewport & KTX ETC2 4K ──────────────────────────────────
pub const SCREEN_W: i32 = 1920;
pub const SCREEN_H: i32 = 1080;
pub const BG_W: i32 = 3840;
pub const BG_H: i32 = 2160;
pub const PC_BG_W: i32 = 3840;
pub const PC_BG_H: i32 = 2160;
pub const PC_BG_BYTES: usize = (PC_BG_W * PC_BG_H * 3) as usize; // 24 883 200 octets (4K Ultra-HD)
pub const BLUR_W: i32 = 480;
pub const BLUR_H: i32 = 270;
pub const KTX_ETC2_4K_BYTES: usize = ((BG_W / 4) * (BG_H / 4) * 8) as usize; // 4 147 200 octets (4K Ultra-HD)

#[inline]
const fn bg_cache_dims() -> (i32, i32) {
    if cfg!(target_os = "android") {
        // M0.2 : 1280x720 au lieu de 1920x1080 — gain ~4,4 Mo de FBO RGBA8.
        (1280, 720)
    } else {
        (PC_BG_W, PC_BG_H)
    }
}

// ─── Ressorts physiques (0 allocation) ──────────────────────────────────────────
#[derive(Copy, Clone, Default)]
pub struct Spring1D {
    pub pos: f32,
    pub vel: f32,
}

impl Spring1D {
    pub fn step(&mut self, target: f32, omega: f32, dt: f32) {
        let dt = dt.min(0.05);
        let f = 1.0 + 2.0 * dt * omega;
        let oo = omega * omega;
        let hoo = dt * oo;
        let hhoo = dt * hoo;
        let det_inv = 1.0 / (f + hhoo);
        self.pos = (f * self.pos + dt * self.vel + hhoo * target) * det_inv;
        self.vel = (self.vel + hoo * (target - self.pos)) * det_inv;
    }
}

#[derive(Copy, Clone, Default)]
pub struct Spring2D {
    pub x: Spring1D,
    pub y: Spring1D,
}

impl Spring2D {
    pub fn pos(&self) -> [f32; 2] {
        [self.x.pos, self.y.pos]
    }
    pub fn step(&mut self, target: [f32; 2], omega: f32, dt: f32) {
        self.x.step(target[0], omega, dt);
        self.y.step(target[1], omega, dt);
    }
}

// ─── 13 Phases Diurnes + Hermite S(t) = 3t^2 - 2t^3 ──────────────────────────
pub struct DiurnalSlot {
    pub hour: f32,
    pub file: &'static str,
    pub tint_rgb: [f32; 3],
    pub tint_alpha: f32,
    pub sun_pos: [f32; 2],
}

pub const DIURNAL_PHASES: [DiurnalSlot; 52] = [
    DiurnalSlot { hour:  1.50, file: "00_01h30.ktx", tint_rgb: [0.10, 0.14, 0.24], tint_alpha: 0.24, sun_pos: [0.50, 0.15] },
    DiurnalSlot { hour:  2.12, file: "00a.ktx", tint_rgb: [0.11, 0.15, 0.26], tint_alpha: 0.23, sun_pos: [0.44, 0.17] },
    DiurnalSlot { hour:  2.75, file: "00b_02h45.ktx", tint_rgb: [0.12, 0.16, 0.27], tint_alpha: 0.23, sun_pos: [0.38, 0.20] },
    DiurnalSlot { hour:  3.38, file: "00c.ktx", tint_rgb: [0.13, 0.17, 0.28], tint_alpha: 0.23, sun_pos: [0.31, 0.23] },
    DiurnalSlot { hour:  4.00, file: "01_04h00.ktx", tint_rgb: [0.14, 0.18, 0.30], tint_alpha: 0.22, sun_pos: [0.25, 0.25] },
    DiurnalSlot { hour:  4.50, file: "01a.ktx", tint_rgb: [0.34, 0.35, 0.43], tint_alpha: 0.21, sun_pos: [0.23, 0.28] },
    DiurnalSlot { hour:  5.00, file: "01b_05h00.ktx", tint_rgb: [0.55, 0.52, 0.57], tint_alpha: 0.19, sun_pos: [0.22, 0.30] },
    DiurnalSlot { hour:  5.50, file: "01c.ktx", tint_rgb: [0.76, 0.69, 0.71], tint_alpha: 0.17, sun_pos: [0.20, 0.32] },
    DiurnalSlot { hour:  6.00, file: "02_06h00.ktx", tint_rgb: [0.96, 0.86, 0.84], tint_alpha: 0.16, sun_pos: [0.18, 0.35] },
    DiurnalSlot { hour:  6.38, file: "02a.ktx", tint_rgb: [0.96, 0.87, 0.84], tint_alpha: 0.16, sun_pos: [0.20, 0.32] },
    DiurnalSlot { hour:  6.75, file: "02b_06h45.ktx", tint_rgb: [0.96, 0.88, 0.84], tint_alpha: 0.16, sun_pos: [0.22, 0.30] },
    DiurnalSlot { hour:  7.12, file: "02c.ktx", tint_rgb: [0.96, 0.89, 0.84], tint_alpha: 0.15, sun_pos: [0.23, 0.28] },
    DiurnalSlot { hour:  7.50, file: "03_07h30.ktx", tint_rgb: [0.96, 0.90, 0.84], tint_alpha: 0.15, sun_pos: [0.25, 0.25] },
    DiurnalSlot { hour:  7.88, file: "03a.ktx", tint_rgb: [0.95, 0.92, 0.88], tint_alpha: 0.15, sun_pos: [0.28, 0.22] },
    DiurnalSlot { hour:  8.25, file: "03b_08h15.ktx", tint_rgb: [0.95, 0.94, 0.92], tint_alpha: 0.15, sun_pos: [0.30, 0.18] },
    DiurnalSlot { hour:  8.62, file: "03c.ktx", tint_rgb: [0.94, 0.95, 0.96], tint_alpha: 0.14, sun_pos: [0.32, 0.15] },
    DiurnalSlot { hour:  9.00, file: "04_09h00.ktx", tint_rgb: [0.94, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.35, 0.12] },
    DiurnalSlot { hour:  9.75, file: "04a.ktx", tint_rgb: [0.94, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.39, 0.10] },
    DiurnalSlot { hour: 10.50, file: "04b_10h30.ktx", tint_rgb: [0.94, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.42, 0.08] },
    DiurnalSlot { hour: 11.25, file: "04c.ktx", tint_rgb: [0.94, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.46, 0.07] },
    DiurnalSlot { hour: 12.00, file: "05_12h00.ktx", tint_rgb: [0.94, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.50, 0.05] },
    DiurnalSlot { hour: 12.56, file: "05a.ktx", tint_rgb: [0.94, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.54, 0.07] },
    DiurnalSlot { hour: 13.13, file: "05b_13h08.ktx", tint_rgb: [0.95, 0.97, 1.00], tint_alpha: 0.14, sun_pos: [0.58, 0.08] },
    DiurnalSlot { hour: 13.69, file: "05c.ktx", tint_rgb: [0.95, 0.96, 0.99], tint_alpha: 0.14, sun_pos: [0.61, 0.10] },
    DiurnalSlot { hour: 14.25, file: "06_14h15.ktx", tint_rgb: [0.95, 0.96, 0.99], tint_alpha: 0.14, sun_pos: [0.65, 0.12] },
    DiurnalSlot { hour: 14.81, file: "06a.ktx", tint_rgb: [0.96, 0.94, 0.94], tint_alpha: 0.15, sun_pos: [0.68, 0.15] },
    DiurnalSlot { hour: 15.38, file: "06b_15h22.ktx", tint_rgb: [0.97, 0.93, 0.88], tint_alpha: 0.15, sun_pos: [0.72, 0.18] },
    DiurnalSlot { hour: 15.94, file: "06c.ktx", tint_rgb: [0.97, 0.92, 0.83], tint_alpha: 0.15, sun_pos: [0.75, 0.22] },
    DiurnalSlot { hour: 16.50, file: "07_16h30.ktx", tint_rgb: [0.98, 0.90, 0.78], tint_alpha: 0.16, sun_pos: [0.78, 0.25] },
    DiurnalSlot { hour: 16.81, file: "07a.ktx", tint_rgb: [0.98, 0.89, 0.77], tint_alpha: 0.16, sun_pos: [0.80, 0.28] },
    DiurnalSlot { hour: 17.13, file: "07b_17h08.ktx", tint_rgb: [0.98, 0.87, 0.75], tint_alpha: 0.17, sun_pos: [0.82, 0.30] },
    DiurnalSlot { hour: 17.44, file: "07c.ktx", tint_rgb: [0.97, 0.85, 0.73], tint_alpha: 0.17, sun_pos: [0.83, 0.32] },
    DiurnalSlot { hour: 17.75, file: "08_17h45.ktx", tint_rgb: [0.97, 0.84, 0.72], tint_alpha: 0.17, sun_pos: [0.85, 0.35] },
    DiurnalSlot { hour: 18.00, file: "08a.ktx", tint_rgb: [0.96, 0.82, 0.71], tint_alpha: 0.17, sun_pos: [0.86, 0.37] },
    DiurnalSlot { hour: 18.25, file: "08b_18h15.ktx", tint_rgb: [0.96, 0.81, 0.70], tint_alpha: 0.18, sun_pos: [0.87, 0.39] },
    DiurnalSlot { hour: 18.50, file: "08c.ktx", tint_rgb: [0.95, 0.80, 0.69], tint_alpha: 0.18, sun_pos: [0.87, 0.40] },
    DiurnalSlot { hour: 18.75, file: "09_18h45.ktx", tint_rgb: [0.95, 0.78, 0.68], tint_alpha: 0.18, sun_pos: [0.88, 0.42] },
    DiurnalSlot { hour: 18.94, file: "09a.ktx", tint_rgb: [0.80, 0.67, 0.64], tint_alpha: 0.18, sun_pos: [0.86, 0.39] },
    DiurnalSlot { hour: 19.13, file: "09b_19h08.ktx", tint_rgb: [0.65, 0.56, 0.60], tint_alpha: 0.19, sun_pos: [0.85, 0.35] },
    DiurnalSlot { hour: 19.31, file: "09c.ktx", tint_rgb: [0.50, 0.45, 0.56], tint_alpha: 0.20, sun_pos: [0.83, 0.32] },
    DiurnalSlot { hour: 19.50, file: "10_19h30.ktx", tint_rgb: [0.35, 0.34, 0.52], tint_alpha: 0.20, sun_pos: [0.82, 0.28] },
    DiurnalSlot { hour: 19.75, file: "10a.ktx", tint_rgb: [0.30, 0.30, 0.47], tint_alpha: 0.21, sun_pos: [0.78, 0.26] },
    DiurnalSlot { hour: 20.00, file: "10b_20h00.ktx", tint_rgb: [0.24, 0.26, 0.42], tint_alpha: 0.21, sun_pos: [0.74, 0.23] },
    DiurnalSlot { hour: 20.25, file: "10c.ktx", tint_rgb: [0.19, 0.22, 0.37], tint_alpha: 0.21, sun_pos: [0.69, 0.21] },
    DiurnalSlot { hour: 20.50, file: "11_20h30.ktx", tint_rgb: [0.14, 0.18, 0.32], tint_alpha: 0.22, sun_pos: [0.65, 0.18] },
    DiurnalSlot { hour: 21.25, file: "11a.ktx", tint_rgb: [0.13, 0.16, 0.29], tint_alpha: 0.23, sun_pos: [0.61, 0.16] },
    DiurnalSlot { hour: 22.00, file: "11b_22h00.ktx", tint_rgb: [0.12, 0.15, 0.27], tint_alpha: 0.23, sun_pos: [0.58, 0.15] },
    DiurnalSlot { hour: 22.75, file: "11c.ktx", tint_rgb: [0.10, 0.14, 0.24], tint_alpha: 0.23, sun_pos: [0.54, 0.14] },
    DiurnalSlot { hour: 23.50, file: "12_23h30.ktx", tint_rgb: [0.09, 0.12, 0.22], tint_alpha: 0.24, sun_pos: [0.50, 0.12] },
    DiurnalSlot { hour:  0.00, file: "12a.ktx", tint_rgb: [0.09, 0.12, 0.23], tint_alpha: 0.24, sun_pos: [0.50, 0.13] },
    DiurnalSlot { hour:  0.50, file: "12b_00h30.ktx", tint_rgb: [0.10, 0.13, 0.23], tint_alpha: 0.24, sun_pos: [0.50, 0.14] },
    DiurnalSlot { hour:  1.00, file: "12c.ktx", tint_rgb: [0.10, 0.14, 0.23], tint_alpha: 0.24, sun_pos: [0.50, 0.14] },
];

pub fn compute_diurnal_blend(hour_f: f32) -> (usize, usize, f32) {
    let h = hour_f.rem_euclid(24.0);
    let n = DIURNAL_PHASES.len();
    let mut a = n - 1;
    for i in 0..n {
        let ha = DIURNAL_PHASES[i].hour;
        let mut hb = DIURNAL_PHASES[(i + 1) % n].hour;
        let mut hc = h;
        if hb <= ha {
            hb += 24.0;
            if hc < ha { hc += 24.0; }
        }
        if hc >= ha && hc < hb {
            a = i;
            break;
        }
    }
    let b = (a + 1) % n;
    let ha = DIURNAL_PHASES[a].hour;
    let mut hb = DIURNAL_PHASES[b].hour;
    let mut hc = h;
    if hb <= ha {
        hb += 24.0;
        if hc < ha { hc += 24.0; }
    }
    let t = ((hc - ha) / (hb - ha)).clamp(0.0, 1.0);
    let hermite = t * t * (3.0 - 2.0 * t);
    (a, b, hermite)
}

// ─── Grille Bento 1920x1080 ──────────────────────────────────────────────────
#[derive(Copy, Clone)]
pub struct BentoCardSpec {
    pub center: [f32; 2],
    pub half: [f32; 2],
    pub radius: f32,
    pub is_subtile: bool,
}

pub const TOP_BAR_SPEC: BentoCardSpec = BentoCardSpec {
    center: [960.0, 42.0],
    half: [960.0, 42.0],
    radius: 0.0,
    is_subtile: false,
};

pub const MAIN_CARDS: [BentoCardSpec; 8] = [
    // 0: Vidéos carré (36, 104, 152, 152)
    BentoCardSpec { center: [112.0, 180.0], half: [76.0, 76.0], radius: 18.0, is_subtile: false },
    // 1: Jeux carré (204, 104, 152, 152)
    BentoCardSpec { center: [280.0, 180.0], half: [76.0, 76.0], radius: 18.0, is_subtile: false },
    // 2: Sources TV carré (372, 104, 152, 152)
    BentoCardSpec { center: [448.0, 180.0], half: [76.0, 76.0], radius: 18.0, is_subtile: false },
    // 3: Calendrier & Rendez-vous droite-bas (1384, 428, 500, 616)
    BentoCardSpec { center: [1634.0, 736.0], half: [250.0, 308.0], radius: 18.0, is_subtile: false },
    // 4: Météo Québec droite-haut (1384, 104, 500, 308)
    BentoCardSpec { center: [1634.0, 258.0], half: [250.0, 154.0], radius: 18.0, is_subtile: false },
    // 5: GAIA Modules carré (36, 272, 152, 152)
    BentoCardSpec { center: [112.0, 348.0], half: [76.0, 76.0], radius: 18.0, is_subtile: false },
    // 6: Paramètres carré (204, 272, 152, 152)
    BentoCardSpec { center: [280.0, 348.0], half: [76.0, 76.0], radius: 18.0, is_subtile: false },
    // 7: Apps & Store carré (372, 272, 152, 152)
    BentoCardSpec { center: [448.0, 348.0], half: [76.0, 76.0], radius: 18.0, is_subtile: false },
];

pub const SUB_CARDS: [BentoCardSpec; 2] = [
    BentoCardSpec { center: [112.0, 329.0], half: [66.0, 25.0], radius: 9.0, is_subtile: true },
    BentoCardSpec { center: [112.0, 387.0], half: [66.0, 25.0], radius: 9.0, is_subtile: true },
];

// ─── Shaders GLSL 300 es ──────────────────────────────────────────────────────
const FULLSCREEN_VERT: &str = r#"#version 300 es
layout(location = 0) in vec2 a_pos;
out vec2 v_uv;
void main() {
    v_uv = a_pos * 0.5 + 0.5;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const DIURNAL_BG_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_bg_a;
uniform sampler2D u_bg_b;
uniform highp float     u_weight;
uniform highp vec2      u_cam;
uniform highp float u_time;
uniform highp float     u_snow_intensity;
uniform highp float     u_rain_intensity;
uniform highp float     u_cloud_cover;
uniform highp float     u_insolation;
uniform highp float     u_exposure;
uniform highp float     u_star_alpha;
uniform highp float     u_has_tex;
uniform highp vec3      u_sky_top;
uniform highp vec3      u_sky_horizon;
uniform highp vec3      u_sun_color;
uniform highp vec2      u_sun_pos;
uniform sampler2D u_torii_tex;
uniform sampler2D u_weather_tex;
uniform sampler2D u_depth_tex;
uniform float u_diffuse_nits;
uniform float u_peak_nits;
uniform float u_hdr_threshold;
uniform float u_is_hdr;
uniform float u_crt_mode;
uniform float u_mire_mode;

const mat3 REC709_TO_REC2020 = mat3(
    0.6274040, 0.0690970, 0.0163916,
    0.3292820, 0.9195400, 0.0880132,
    0.0433136, 0.0113612, 0.8955950
);

vec3 linearToPQ(vec3 linearNits) {
    const float m1 = 0.1593017578125;
    const float m2 = 78.84375;
    const float c1 = 0.8359375;
    const float c2 = 18.8515625;
    const float c3 = 18.6875;
    vec3 Y = clamp(linearNits / 10000.0, 0.0, 1.0);
    vec3 Ym1 = pow(Y, vec3(m1));
    return pow((c1 + c2 * Ym1) / (1.0 + c3 * Ym1), vec3(m2));
}

vec3 applyDither10Bit(vec3 color, vec2 fragCoord) {
    vec3 magic = vec3(0.06711056, 0.00583715, 52.9829189);
    float n1 = fract(magic.z * fract(dot(fragCoord, magic.xy)));
    float n2 = fract(magic.z * fract(dot(fragCoord + vec2(1.0, 1.0), magic.xy)));
    return clamp(color + vec3((n1 - n2) / 1023.0), 0.0, 1.0);
}

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
        mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x),
        u.y
    );
}

float fuji_profile(float x) {
    float dx = abs(x - 0.32);
    if (dx > 0.25) return 0.0;
    float taper = max(0.0001, (0.25 - dx) / 0.25);
    float cone = 0.32 * pow(taper, 1.45);
    float crater = smoothstep(0.012, 0.0, dx) * 0.006;
    return max(0.0, cone - crater);
}

vec3 eval_procedural_scene(vec2 uv, float horizon_y) {
    float sky_t = clamp((uv.y - horizon_y) / (1.0 - horizon_y), 0.0, 1.0);
    vec3 mid_sky = mix(u_sky_horizon, u_sky_top, 0.48) + vec3(0.04, 0.02, 0.06) * (1.0 - sky_t);
    vec3 col = mix(u_sky_horizon, mid_sky, smoothstep(0.0, 0.38, sky_t));
    col = mix(col, u_sky_top, smoothstep(0.30, 1.0, sky_t));

    // Rayons crépusculaires subtils
    if (u_star_alpha < 0.65 && sky_t > 0.0 && abs(u_sun_pos.y - horizon_y) < 0.45) {
        vec2 ray_p = (uv - u_sun_pos) * vec2(1.7778, 1.0);
        float ray_ang = atan(ray_p.y, ray_p.x);
        float ray_dist = length(ray_p);
        float ray_pat = pow(sin(ray_ang * 9.0 + u_time * 0.08) * 0.5 + 0.5, 3.0);
        float ray_fade = exp(-ray_dist * 2.8) * smoothstep(0.0, 0.35, sky_t);
        col += u_sun_color * ray_pat * ray_fade * 0.18 * (1.0 - u_cloud_cover * 0.7);
    }

    float sun_az = exp(-abs(uv.x - u_sun_pos.x) * 2.6);
    float horizon_glow = exp(-sky_t * 5.5) * (0.35 + 0.45 * sun_az);
    col += mix(u_sky_horizon, u_sun_color, 0.5) * horizon_glow * 0.45;

    // Étoiles scintillantes si nuit astronomique
    if (u_star_alpha > 0.02 && sky_t > 0.20) {
        vec2 s_grid = floor(uv * vec2(380.0, 210.0));
        float r = hash21(s_grid);
        if (r > 0.993) {
            vec2 s_local = fract(uv * vec2(380.0, 210.0)) - 0.5;
            float star_pt = smoothstep(0.32, 0.05, length(s_local));
            float tw = 0.65 + 0.35 * sin(u_time * 2.2 + r * 60.0);
            col += vec3(0.94, 0.96, 1.0) * star_pt * tw * u_star_alpha * smoothstep(0.18, 0.60, sky_t) * (1.0 - u_cloud_cover * 0.6);
        }
    }

    // Soleil / Lune
    vec2 d_ast = (uv - u_sun_pos) * vec2(1.7778, 1.0);
    float r_ast = length(d_ast);
    if (u_star_alpha > 0.35) {
        float moon_a = smoothstep(0.024, 0.020, r_ast);
        float moon_b = smoothstep(0.022, 0.018, length(d_ast - vec2(0.0075, 0.0045)));
        float crescent = clamp(moon_a - moon_b, 0.0, 1.0);
        col += u_sun_color * (crescent * 1.05 + exp(-r_ast * 16.0) * 0.16);
    } else {
        float disc = smoothstep(0.038, 0.028, r_ast);
        col += u_sun_color * (disc * 0.95 + exp(-r_ast * 8.0) * 0.32);
    }

    // Nuages volumétriques en dérive
    if (sky_t > 0.04) {
        float persp = 1.0 / (sky_t + 0.24);
        vec2 cl_uv = vec2((uv.x - 0.5) * persp * 1.45 + u_time * 0.008 + u_cam.x * 0.04, persp * 0.55);
        float c_val = vnoise(cl_uv) * 0.68 + vnoise(cl_uv * 2.15 + vec2(1.2, 0.8)) * 0.32;
        float c_lo = mix(0.62, 0.30, clamp(u_cloud_cover, 0.0, 1.0));
        float cloud_mask = smoothstep(c_lo, 0.78, c_val) * smoothstep(0.04, 0.22, sky_t) * (1.0 - smoothstep(0.72, 0.98, sky_t));
        vec3 cloud_dark = mix(u_sky_top * 0.75, u_sky_horizon * 0.65, 0.4);
        vec3 cloud_lit  = mix(u_sky_horizon * 1.15, u_sun_color, 0.42);
        vec3 cloud_col  = mix(cloud_dark, cloud_lit, smoothstep(0.42, 0.76, c_val) * (1.0 - sky_t * 0.55));
        col = mix(col, cloud_col, cloud_mask * (0.45 + 0.35 * u_cloud_cover));
    }

    // Collines lointaines
    float ridge_back = horizon_y + 0.055 + 0.048 * vnoise(vec2((uv.x - u_cam.x * 0.012) * 6.5 + 1.2, 2.0)) + 0.022 * sin(uv.x * 11.0);
    float mask_back = smoothstep(ridge_back + 0.004, ridge_back - 0.004, uv.y);
    col = mix(col, mix(u_sky_top * 0.42, u_sky_horizon * 0.58, 0.48), mask_back * 0.90);

    // Silhouette du Mont Fuji avec ravines et calotte neigeuse
    float fuji_x = uv.x - u_cam.x * 0.022;
    float fp = fuji_profile(fuji_x);
    if (fp > 0.0001 && uv.y >= horizon_y) {
        float fuji_y = horizon_y + fp;
        float fuji_mask = smoothstep(fuji_y + 0.003, fuji_y - 0.003, uv.y);
        if (fuji_mask > 0.001) {
            float height_rel = clamp((uv.y - horizon_y) / 0.32, 0.0, 1.0);
            float slope_side = sign(fuji_x - 0.32) * sign(u_sun_pos.x - 0.32);
            float shade = 0.72 + 0.28 * smoothstep(-0.2, 0.6, slope_side * (1.0 - abs(fuji_x - 0.32) * 2.5));
            vec3 rock_base = mix(u_sky_top * 0.30, u_sky_horizon * 0.38, (1.0 - height_rel) * 0.55) * shade;

            float ravine = vnoise(vec2((fuji_x - 0.32) * 45.0, height_rel * 6.0));
            float snow_edge = 0.65 - 0.12 * ravine;
            float snow_mask = smoothstep(snow_edge - 0.03, snow_edge + 0.03, height_rel);
            vec3 snow_col = mix(vec3(0.82, 0.85, 0.95), u_sun_color * 0.95, 0.28) * (0.80 + 0.20 * shade);

            vec3 fuji_col = mix(rock_base, snow_col, snow_mask);
            fuji_col = mix(u_sky_horizon * 0.55, fuji_col, smoothstep(0.0, 0.22, height_rel));
            col = mix(col, fuji_col, fuji_mask);
        }
    }

    float shore_h = horizon_y + 0.014 + 0.012 * vnoise(vec2(uv.x * 48.0, 7.0));
    float shore_mask = smoothstep(shore_h + 0.003, shore_h - 0.003, uv.y);
    col = mix(col, u_sky_top * 0.22, shore_mask);

    return col;
}

vec3 eval_procedural_landscape(vec2 uv) {
    float horizon_y = 0.26;
    vec3 col;

    if (uv.y >= horizon_y) {
        col = eval_procedural_scene(uv, horizon_y);
    } else {
        float depth = clamp((horizon_y - uv.y) / horizon_y, 0.0, 1.0);
        float z_persp = 1.0 / (depth + 0.08);
        vec2 wave_uv = vec2(uv.x * 48.0, z_persp * 5.5 - mod(u_time, 628.3185) * 0.65);
        float w_x = (vnoise(wave_uv) - 0.5) * 0.008 * smoothstep(0.0, 0.35, depth);

        vec3 refl_sky = mix(u_sky_horizon, u_sky_top, clamp((horizon_y - uv.y) * 1.5, 0.0, 1.0));
        float fuji_rx = uv.x + w_x - u_cam.x * 0.022;
        float fp_refl = fuji_profile(fuji_rx);
        float refl_fuji_y = horizon_y - fp_refl * 0.85;
        if (fp_refl > 0.001 && uv.y >= refl_fuji_y) {
            float refl_mask = smoothstep(refl_fuji_y - 0.01, refl_fuji_y + 0.01, uv.y);
            vec3 refl_fuji_col = mix(u_sky_top * 0.35, vec3(0.80, 0.84, 0.94), 0.55);
            refl_sky = mix(refl_sky, refl_fuji_col, refl_mask * 0.85);
        }

        vec3 deep_water = mix(u_sky_top * 0.34, u_sky_horizon * 0.28, 0.50) + vec3(0.018, 0.028, 0.052);
        float fresnel = mix(0.66, 0.34, pow(max(depth, 0.001), 0.65));
        col = mix(deep_water, refl_sky * 0.80, fresnel);

        float glint = exp(-abs(uv.x - u_sun_pos.x + w_x * 4.0) * 12.0) * (0.6 + 0.4 * sin(wave_uv.y * 3.0));
        col += u_sun_color * glint * 0.25 * (1.0 - depth * 0.4);
    }

    // Branche de cerisier japonais (Sakura)
    if (uv.x > 0.64 && uv.y > 0.12 && uv.y < 0.88) {
        float sway = sin(u_time * 0.75 + uv.y * 3.5) * 0.006 * (uv.x - 0.64);
        vec2 bp = vec2(uv.x + sway - u_cam.x * 0.048, uv.y - u_cam.y * 0.025);

        float branch_y = 0.58 - 0.24 * pow(max(0.0, 1.0 - bp.x) * 2.8, 1.3) + 0.02 * sin(bp.x * 22.0);
        float dist_b1 = abs(bp.y - branch_y);
        float branch_y2 = 0.72 - 0.18 * pow(max(0.0, 1.0 - bp.x) * 3.2, 1.2) + 0.015 * cos(bp.x * 30.0);
        float dist_b2 = abs(bp.y - branch_y2);
        float branch_y3 = 0.38 - 0.22 * pow(max(0.0, 1.0 - bp.x) * 2.6, 1.4) + 0.018 * sin(bp.x * 25.0 + 1.2);
        float dist_b3 = abs(bp.y - branch_y3);

        float bark1 = smoothstep(0.010, 0.003, dist_b1) * smoothstep(0.68, 0.78, bp.x);
        float bark2 = smoothstep(0.007, 0.002, dist_b2) * smoothstep(0.74, 0.84, bp.x);
        float bark3 = smoothstep(0.008, 0.002, dist_b3) * smoothstep(0.72, 0.82, bp.x);
        float bark = max(bark1, max(bark2, bark3));
        col = mix(col, vec3(0.09, 0.05, 0.07), bark * 0.90);

        float cluster_zone1 = smoothstep(0.18, 0.01, dist_b1) * smoothstep(0.62, 0.82, bp.x);
        float cluster_zone2 = smoothstep(0.16, 0.01, dist_b2) * smoothstep(0.68, 0.88, bp.x);
        float cluster_zone3 = smoothstep(0.15, 0.01, dist_b3) * smoothstep(0.66, 0.86, bp.x);
        float cluster_zone = max(cluster_zone1, max(cluster_zone2, cluster_zone3));

        float petals = vnoise(bp * vec2(78.0, 54.0) + vec2(0.0, sway * 12.0));
        float blossom = smoothstep(0.49, 0.72, petals) * cluster_zone;
        vec3 petal_col = mix(vec3(0.98, 0.78, 0.85), vec3(0.95, 0.55, 0.70), petals);
        col = mix(col, petal_col, blossom * 0.88);
    }

    col *= u_exposure;
    return col;
}

float weather_snow_layer(vec2 uv, float scale, float speed, float wind, float t, float seed) {
    vec2 p = vec2(uv.x * 1.7778, uv.y) * scale;
    p.x += sin(t * 0.75 + p.y * 0.45 + seed) * wind + t * speed * 0.14;
    p.y += t * speed;
    vec2 id = floor(p);
    vec2 f = fract(p) - 0.5;
    float h1 = fract(sin(dot(id + seed, vec2(127.1, 311.7))) * 43758.5453);
    float h2 = fract(sin(dot(id + seed, vec2(269.5, 183.3))) * 19341.1234);
    if (h1 < 0.38) return 0.0;
    vec2 off = vec2(h1 - 0.5, h2 - 0.5) * 0.42;
    float r = mix(0.07, 0.16, fract(h1 * 13.7));
    float d = length(f - off);
    return smoothstep(r, r * 0.18, d) * mix(0.55, 1.0, h2);
}

float weather_rain_layer(vec2 uv, vec2 scale, float speed, float slant, float t, float seed) {
    vec2 p = vec2((uv.x + uv.y * slant) * 1.7778, uv.y) * scale;
    p.y += t * speed;
    vec2 id = floor(p);
    vec2 f = fract(p);
    float h = fract(sin(dot(id + seed, vec2(127.1, 311.7))) * 43758.5453);
    if (h < 0.25) return 0.0;
    float jx = 0.2 + fract(h * 17.3) * 0.6;
    float dx = abs(f.x - jx);
    float dy = fract(f.y + h);
    float streak = smoothstep(0.055, 0.0, dx) * smoothstep(0.0, 0.22, dy) * smoothstep(1.0, 0.40, dy);
    return streak * mix(0.5, 1.0, fract(h * 7.1));
}

void main() {
    vec3 col;
    bool used_real_photo = false;
    if (u_has_tex > 0.5) {
        vec2 uv_flipped = vec2(v_uv.x, 1.0 - v_uv.y);
        float depth = texture(u_depth_tex, uv_flipped).r;
        // Parallaxe multi-plans : ciel infini (0.008) -> Mont Fuji (0.025) -> premier plan Torii/Pagode (0.044)
        float parallax_scale = mix(0.008, 0.044, depth);
        vec2 uv = clamp((uv_flipped - 0.5) * 0.96 + 0.5 + vec2(u_cam.x, -u_cam.y) * parallax_scale, 0.002, 0.998);
        // Mélange en espace linéaire approximatif (c*c -> mix -> sqrt) + CAS sur pas exact 4K (1/3840, 1/2160)
        vec2 tx = vec2(1.0 / 3840.0, 1.0 / 2160.0);
        vec3 c_a = texture(u_bg_a, uv).rgb;
        vec3 n_a = texture(u_bg_a, uv + vec2(0.0, tx.y)).rgb;
        vec3 s_a = texture(u_bg_a, uv - vec2(0.0, tx.y)).rgb;
        vec3 e_a = texture(u_bg_a, uv + vec2(tx.x, 0.0)).rgb;
        vec3 w_a = texture(u_bg_a, uv - vec2(tx.x, 0.0)).rgb;

        vec3 c_b = texture(u_bg_b, uv).rgb;
        vec3 n_b = texture(u_bg_b, uv + vec2(0.0, tx.y)).rgb;
        vec3 s_b = texture(u_bg_b, uv - vec2(0.0, tx.y)).rgb;
        vec3 e_b = texture(u_bg_b, uv + vec2(tx.x, 0.0)).rgb;
        vec3 w_b = texture(u_bg_b, uv - vec2(tx.x, 0.0)).rgb;

        // Transition continue Hermite S(t)=3t^2-2t^3 en lumière linéaire
        float w_h = u_weight * u_weight * (3.0 - 2.0 * u_weight);
        vec3 c = sqrt(mix(c_a * c_a, c_b * c_b, w_h));
        vec3 n = sqrt(mix(n_a * n_a, n_b * n_b, w_h));
        vec3 s = sqrt(mix(s_a * s_a, s_b * s_b, w_h));
        vec3 e = sqrt(mix(e_a * e_a, e_b * e_b, w_h));
        vec3 w = sqrt(mix(w_a * w_a, w_b * w_b, w_h));

        vec3 mn = min(c, min(min(n, s), min(e, w)));
        vec3 mx = max(c, max(max(n, s), max(e, w)));
        vec3 amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.0001)), 0.0, 1.0);
        vec3 w_cas = -0.08 * sqrt(amp);
        col = clamp((c + (n + s + e + w) * w_cas) / (1.0 + 4.0 * w_cas), mn, mx);
        used_real_photo = true;
        // Transition homogène et continue entre les 52 photos diurnes alignées
        vec3 sun_tint = mix(vec3(0.96, 0.97, 1.00), vec3(1.02, 1.01, 0.99), clamp(u_insolation, 0.0, 1.0));
        float exp_t = clamp((u_exposure - 0.55) / 0.60, 0.0, 1.0);
        float photo_exp = mix(0.93, 1.03, exp_t);
        col = col * sun_tint * photo_exp;

        // Perspective atmosphérique nocturne pilotée par la phase nocturne astronomique (indépendante des nuages)
        float night_amt = smoothstep(0.05, 0.70, u_star_alpha);
        float sky_mask = 1.0 - smoothstep(0.02, 0.34, depth);
        float horizon_band = smoothstep(0.45, 0.68, uv_flipped.y) * smoothstep(0.85, 0.55, uv_flipped.y);
        float ridge_halo = smoothstep(0.02, 0.28, depth) * smoothstep(0.55, 0.25, depth);
        col = mix(col, col * 0.95 + vec3(0.012, 0.022, 0.048), sky_mask * night_amt * 0.30);
        col += vec3(0.09, 0.15, 0.28) * (horizon_band * sky_mask * 0.55 + ridge_halo * 0.35) * night_amt * 0.18;
        // Avant-plan (Torii, Pagode, Pins) subtilement densifié sans amplifier les blocs ETC2
        float fg_mask = smoothstep(0.58, 0.95, depth);
        col = mix(col, max(col * 1.04 - vec3(0.008), vec3(0.0)), fg_mask * 0.35);

        // Ondulations & reflets Fresnel subtils sur le lac (masqués par la profondeur pour épargner le Torii/lanterne)
        float water_mask = smoothstep(0.56, 0.64, uv_flipped.y) * (1.0 - smoothstep(0.42, 0.66, depth));
        float rip1 = sin(uv_flipped.x * 95.0 + u_time * 1.15 + sin(uv_flipped.y * 140.0 - u_time * 0.8));
        float rip2 = cos(uv_flipped.y * 210.0 - u_time * 1.45 + uv_flipped.x * 40.0);
        float glint = smoothstep(0.55, 0.98, 0.5 + 0.30 * rip1 + 0.20 * rip2) * exp(-abs(v_uv.x - u_sun_pos.x) * 4.5);
        col += u_sun_color * glint * water_mask * (0.04 + 0.08 * clamp(u_insolation, 0.0, 1.0));
    } else {
        col = eval_procedural_landscape(v_uv);
    }

    // 0. Torii Gate uniquement sur le paysage procédural de secours (déjà intégré dans les photos diurnes)
    if (!used_real_photo) {
        vec2 torii_uv = clamp(vec2(v_uv.x, 1.0 - v_uv.y) + vec2(u_cam.x * 0.035, -u_cam.y * 0.025), 0.001, 0.999);
        vec4 torii = texture(u_torii_tex, torii_uv);
        if (torii.a > 0.02) {
            col = mix(col, torii.rgb * (0.85 + 0.25 * u_insolation) * u_exposure, torii.a);
        }
    }

    // 1. Brume atmosphérique et nébulosité dynamique (Québec Open-Meteo)
    if (u_cloud_cover > 0.02) {
        float mist = smoothstep(0.35, 0.75, v_uv.y) * u_cloud_cover * 0.25;
        col = mix(col, vec3(0.78, 0.82, 0.90), mist);
    }

    // Occlusion de profondeur pour les particules météo lointaines (passent derrière le Torii/Pagode/Lanterne)
    float w_depth = texture(u_depth_tex, vec2(v_uv.x, 1.0 - v_uv.y)).r;
    float far_weather_occ = 1.0 - smoothstep(0.68, 0.92, w_depth) * 0.65;
    // Zone libre sur l'escalier central : on épargne uniquement la colonne droite (Calendrier/Météo)
    float cal_clear = (v_uv.x > 0.72 && v_uv.y < 0.61) ? 0.0 : 1.0;

    // 1b. Brouillard de vallée multi-strates animé (WMO 45/48 ou très forte nébulosité)
    if (u_cloud_cover > 0.85) {
        float fog_t = clamp((u_cloud_cover - 0.85) / 0.15, 0.0, 1.0);
        float drift1 = 0.60 + 0.40 * sin(v_uv.x * 4.2 + u_time * 0.16 + sin(v_uv.y * 5.5));
        float drift2 = 0.60 + 0.40 * cos(v_uv.x * 7.8 - u_time * 0.11 + cos(v_uv.y * 3.0));
        float low_band = smoothstep(0.88, 0.12, v_uv.y) * (1.0 - smoothstep(0.52, 0.94, w_depth));
        float luma_f = dot(col, vec3(0.299, 0.587, 0.114));
        col = mix(col, vec3(luma_f) * vec3(0.88, 0.92, 0.97), fog_t * 0.35);
        col = mix(col, vec3(0.76, 0.82, 0.88), low_band * fog_t * (drift1 * 0.58 + drift2 * 0.42) * 0.68);
    }

    // 1c. Aurore / Halo OVNI nocturne par nuit claire (Open-Meteo u_cloud_cover < 0.35)
    if (u_star_alpha > 0.35 && u_cloud_cover < 0.35) {
        float clear_n = smoothstep(0.35, 0.75, u_star_alpha) * (1.0 - u_cloud_cover / 0.35);
        float sky_up = smoothstep(0.54, 0.94, v_uv.y) * (1.0 - smoothstep(0.04, 0.38, w_depth));
        float wave = 0.5 + 0.5 * sin(v_uv.x * 9.0 + u_time * 0.42 + sin(v_uv.y * 12.0 - u_time * 0.25));
        vec3 aurora_col = mix(vec3(0.10, 0.82, 0.72), vec3(0.28, 0.55, 0.98), wave);
        col += aurora_col * sky_up * clear_n * wave * 0.12;
    }

    // 1d. Éclairs d'orage double-pulse + assombrissement orageux (WMO 95..=99 -> u_rain_intensity > 0.96)
    if (u_rain_intensity > 0.96) {
        float sky_mask = 1.0 - smoothstep(0.06, 0.62, w_depth);
        col *= mix(0.82, 0.50, sky_mask);
        col = mix(col, col * vec3(0.78, 0.84, 1.04), 0.45);
        float f1 = pow(max(sin(u_time * 2.1 + sin(u_time * 4.7)), 0.0), 14.0);
        float f2 = pow(max(sin((u_time - 0.18) * 2.1 + sin((u_time - 0.18) * 4.7)), 0.0), 20.0) * 0.70;
        float sky_flash = sky_mask * smoothstep(0.22, 0.88, v_uv.y);
        // Lueur électrique continue dans les nuages d'orage + flashs double-pulse
        float cloud_glow = (0.14 + (f1 + f2) * 0.95) * sky_flash;
        col += vec3(0.60, 0.76, 1.0) * cloud_glow;
    }

    // 2. Neige procédurale 3 couches avec dérive sinusoïdale du vent (sans dépendance texture externe)
    if (u_snow_intensity > 0.02) {
        float snow_grade = clamp(u_snow_intensity, 0.0, 1.0) * 0.35;
        col = mix(col, col * vec3(0.84, 0.90, 0.98), snow_grade);

        float s1 = weather_snow_layer(v_uv, 9.0, 0.14, 0.32, u_time, 1.3);
        float s2 = weather_snow_layer(v_uv, 16.0, 0.21, 0.25, u_time, 7.9);
        float s3 = weather_snow_layer(v_uv, 26.0, 0.28, 0.18, u_time, 19.4);

        float snow_mask = (s1 * 0.95 + s2 * 0.72 * far_weather_occ + s3 * 0.50 * far_weather_occ) * u_snow_intensity * cal_clear;
        col = mix(col, vec3(0.95, 0.98, 1.0), clamp(snow_mask * 0.85, 0.0, 0.92));
    }

    // 3. Pluie procédurale 2 couches inclinées par le vent + ciel ardoise humide
    if (u_rain_intensity > 0.02) {
        float rain_grade = clamp(u_rain_intensity, 0.0, 1.0) * 0.40;
        col = mix(col, col * vec3(0.72, 0.78, 0.88), rain_grade);

        float r1 = weather_rain_layer(v_uv, vec2(30.0, 4.5), 2.4, 0.14, u_time, 3.1);
        float r2 = weather_rain_layer(v_uv, vec2(48.0, 7.0), 1.8, 0.12, u_time, 11.7);

        float rain_mask = (r1 * 0.85 + r2 * 0.55 * far_weather_occ) * u_rain_intensity * cal_clear;
        col += vec3(0.70, 0.82, 0.98) * rain_mask * 0.58;
    }

    // 4. Simulateur CRT / PVM léger (Module #47 / gaia_crt)
    if (u_crt_mode > 0.5) {
        float scan = 0.88 + 0.12 * sin(gl_FragCoord.y * 1.5707963);
        float grille = 0.96 + 0.04 * cos(gl_FragCoord.x * 2.0943951);
        col *= scan * grille;
    }

    // 5. Mire de Calibrage 4K & Overscan 4% (Module #76 / gaia_mire)
    if (u_mire_mode > 0.5) {
        vec2 d_edge = min(v_uv, 1.0 - v_uv);
        bool border_4 = (d_edge.x > 0.039 && d_edge.x < 0.041) || (d_edge.y > 0.039 && d_edge.y < 0.041);
        bool cross = (abs(v_uv.x - 0.5) < 0.0012 && abs(v_uv.y - 0.5) < 0.08) || (abs(v_uv.y - 0.5) < 0.002 && abs(v_uv.x - 0.5) < 0.045);
        if (border_4 || cross) {
            col = vec3(0.25, 0.92, 1.0);
        } else if (v_uv.y > 0.12 && v_uv.y < 0.20 && v_uv.x > 0.20 && v_uv.x < 0.80) {
            float step10 = floor((v_uv.x - 0.20) / 0.06) / 9.0;
            col = vec3(clamp(step10, 0.0, 1.0));
        } else if (v_uv.y > 0.22 && v_uv.y < 0.28 && v_uv.x > 0.20 && v_uv.x < 0.80) {
            int bar = int(floor((v_uv.x - 0.20) / 0.10));
            if (bar == 0) col = vec3(1.0, 0.0, 0.0);
            else if (bar == 1) col = vec3(0.0, 1.0, 0.0);
            else if (bar == 2) col = vec3(0.0, 0.0, 1.0);
            else if (bar == 3) col = vec3(0.0, 1.0, 1.0);
            else if (bar == 4) col = vec3(1.0, 0.0, 1.0);
            else col = vec3(1.0, 1.0, 0.0);
        }
    }

    // Tone-Mapping ACES Filmic + Accentuation Couleurs (Vibrance / Saturation / Contraste) + Micro-dithering IGN
    vec3 col_v2 = col * col;
    col = mix(col, (col_v2 * 2.51 + col * 0.12) / (col_v2 * 2.43 + col * 0.59 + 0.14), 0.42);
    float bg_luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
    float max_c = max(col.r, max(col.g, col.b));
    float min_c = min(col.r, min(col.g, col.b));
    float sat = max_c - min_c;
    float vibrance = 1.24 + (1.0 - clamp(sat * 1.5, 0.0, 1.0)) * 0.24;
    col = clamp(mix(vec3(bg_luma), col, vibrance), 0.0, 1.0);
    col = clamp((col - 0.5) * 1.08 + 0.5, 0.0, 1.0);
    if (u_is_hdr > 0.5) {
        // Plancher de noir >= 0.008 linéaire (~1-1.5 nit) : évite pompage local-dimming & banding 8-bit
        vec3 lin709 = max(pow(max(col, vec3(0.0)), vec3(2.2)), vec3(0.008));
        float luma = dot(lin709, vec3(0.2126, 0.7152, 0.0722));
        float highlightMask = smoothstep(u_hdr_threshold, 1.0, luma);
        float targetNits = mix(u_diffuse_nits, u_peak_nits, highlightMask * highlightMask);
        vec3 linNits2020 = max(REC709_TO_REC2020 * (lin709 * targetNits), vec3(0.0));
        vec3 pqColor = applyDither10Bit(linearToPQ(linNits2020), gl_FragCoord.xy);
        fragColor = vec4(pqColor, 1.0);
        return;
    }
    float ign = fract(52.9829189 * fract(dot(gl_FragCoord.xy + vec2(fract(u_time) * 17.0, 0.0), vec2(0.06711056, 0.00583715))));
    col += (ign - 0.5) / 255.0;
    fragColor = vec4(col, 1.0);
}
"#;

const BG_BLIT_FRAG: &str = r#"#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_src;

void main() {
    fragColor = vec4(texture(u_src, v_uv).rgb, 1.0);
}
"#;

const KAWASE_DOWN_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_src;
uniform vec2 u_halfpixel;
uniform float u_offset;

void main() {
    vec2 o = u_halfpixel * u_offset;
    vec3 sum = texture(u_src, v_uv).rgb * 4.0;
    sum += texture(u_src, v_uv - o).rgb;
    sum += texture(u_src, v_uv + o).rgb;
    sum += texture(u_src, v_uv + vec2( o.x, -o.y)).rgb;
    sum += texture(u_src, v_uv + vec2(-o.x,  o.y)).rgb;
    fragColor = vec4(sum * 0.125, 1.0);
}
"#;

const KAWASE_UP_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_src;
uniform vec2 u_halfpixel;
uniform float u_offset;

void main() {
    vec2 o = u_halfpixel * u_offset;
    vec3 sum = vec3(0.0);
    sum += texture(u_src, v_uv + vec2(-o.x * 2.0,  0.0)).rgb;
    sum += texture(u_src, v_uv + vec2(-o.x,        o.y)).rgb * 2.0;
    sum += texture(u_src, v_uv + vec2( 0.0,        o.y * 2.0)).rgb;
    sum += texture(u_src, v_uv + vec2( o.x,        o.y)).rgb * 2.0;
    sum += texture(u_src, v_uv + vec2( o.x * 2.0,  0.0)).rgb;
    sum += texture(u_src, v_uv + vec2( o.x,       -o.y)).rgb * 2.0;
    sum += texture(u_src, v_uv + vec2( 0.0,       -o.y * 2.0)).rgb;
    sum += texture(u_src, v_uv + vec2(-o.x,       -o.y)).rgb * 2.0;
    fragColor = vec4(sum / 12.0, 1.0);
}
"#;

const GLASS_CARD_VERT: &str = r#"#version 300 es
precision highp float;
layout(location = 0) in vec2 a_unit; // [-1..+1]

uniform vec2  u_viewport;
uniform vec2  u_card_center;
uniform vec2  u_card_half;
uniform float u_pad;
uniform float u_focus;
uniform vec2  u_tilt;

out vec2 v_local_px;

void main() {
    float scale = 1.0 + 0.03 * u_focus;
    vec2 local = a_unit * (u_card_half + vec2(u_pad)) * scale;
    v_local_px = local / scale;

    vec3 p = vec3(local, 0.0);
    float cx = cos(u_tilt.x), sx = sin(u_tilt.x);
    float cy = cos(u_tilt.y), sy = sin(u_tilt.y);
    p = vec3(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);
    p = vec3(p.x, p.y * cx - p.z * sx,  p.y * sx + p.z * cx);

    float persp = 2200.0 / (2200.0 - p.z);
    vec2 screen_px = u_card_center + p.xy * persp;
    vec2 ndc = (screen_px / u_viewport) * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
}
"#;

const GLASS_CARD_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_local_px;
out vec4 fragColor;

uniform sampler2D u_blur_tex;
uniform highp vec2      u_inv_screen;
uniform highp vec2      u_card_half;
uniform highp float     u_radius;
uniform highp vec2      u_sun_pos;
uniform highp vec3      u_tint_rgb;
uniform highp float     u_tint_alpha;
uniform highp float     u_focus;

float sdRoundedBox(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float ign(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

void main() {
    float d = sdRoundedBox(v_local_px, u_card_half, u_radius);

    // Ombre portée SDF douce (0 multipass, 0 discard)
    float d_sh = sdRoundedBox(v_local_px - vec2(0.0, 9.0), u_card_half, u_radius);
    float shadow_a = smoothstep(26.0, -4.0, d_sh) * (0.24 + 0.16 * u_focus);

    float mask = smoothstep(0.85, -0.85, d);

    // Réfraction Snell-Descartes & Dispersion Chromatique R/G/B sur la bordure
    vec2 grad = normalize(vec2(dFdx(d), dFdy(d)) + 1e-5);
    float edge_band = smoothstep(-14.0, 0.0, d) * mask;
    vec2 screen_uv = gl_FragCoord.xy * u_inv_screen;
    vec2 disp = grad * edge_band;
    vec2 uv_r = clamp(screen_uv - disp * 0.0054, 0.002, 0.998);
    vec2 uv_g = clamp(screen_uv - disp * 0.0045, 0.002, 0.998);
    vec2 uv_b = clamp(screen_uv - disp * 0.0036, 0.002, 0.998);
    vec3 bg = vec3(
        texture(u_blur_tex, uv_r).r,
        texture(u_blur_tex, uv_g).g,
        texture(u_blur_tex, uv_b).b
    );

    // Vibrancy / Contraste sombre style VisionOS (évite l'aspect laiteux)
    float luma = dot(bg, vec3(0.2126, 0.7152, 0.0722));
    vec3 vibrant = mix(vec3(luma), bg, 1.18) * 0.92;

    float grain = (ign(gl_FragCoord.xy) - 0.5) * 0.010;
    vec3 glass = mix(vibrant, u_tint_rgb, u_tint_alpha) + grain;

    // Liseré spéculaire directionnel & Anneau de focus néon VisionOS 4K
    vec2 light_dir = normalize(u_sun_pos - screen_uv);
    float rim = smoothstep(-1.8, -0.2, d) * mask;
    float spec = pow(max(dot(-grad, light_dir), 0.0), 2.5);
    glass += vec3(1.0, 0.99, 0.97) * (0.32 + 0.40 * spec) * rim;

    // Halo lumineux, Color Bleeding & Onde tactile circulaire amortie sur focus
    vec3 focus_glow = mix(vec3(0.35, 0.85, 1.0), vec3(1.0, 0.82, 0.42), 0.35);
    float r_norm = length(v_local_px / max(u_card_half, vec2(1.0)));
    float ripple_wave = exp(-r_norm * 2.2) * sin(r_norm * 14.0 - u_focus * 6.2831853) * 0.08 * u_focus;
    float focus_rim = smoothstep(-3.0, 0.0, d) * mask;
    float focus_halo = smoothstep(16.0, 0.0, d_sh) * (1.0 - mask);
    glass += focus_glow * (focus_rim * 1.45 + spec * 0.40 + max(ripple_wave, 0.0)) * u_focus;
    glass += u_tint_rgb * edge_band * 0.18;

    // Ombre douce combinée au halo volumétrique extérieur
    vec3 shadow_color = mix(vec3(0.0), focus_glow * 0.70, u_focus);
    float shadow_total = (shadow_a + focus_halo * 0.50 * u_focus) * (1.0 - mask);
    vec4 out_shadow = vec4(shadow_color * shadow_total, shadow_total);

    // Verre cristallin épuré : 38% d'opacité (jusqu'à 62% en focus)
    float card_alpha = mix(0.38, 0.62, u_focus) * mask;
    vec4 out_card   = vec4(glass * card_alpha, card_alpha);
    fragColor = out_card + out_shadow;
}
"#;

// ─── Cache des UniformLocation (Gain CPU sur ARMv7) ───────────────────────────
pub struct BgUniforms {
    pub u_bg_a: Option<glow::UniformLocation>,
    pub u_bg_b: Option<glow::UniformLocation>,
    pub u_weight: Option<glow::UniformLocation>,
    pub u_cam: Option<glow::UniformLocation>,
    pub u_time: Option<glow::UniformLocation>,
    pub u_snow_intensity: Option<glow::UniformLocation>,
    pub u_rain_intensity: Option<glow::UniformLocation>,
    pub u_cloud_cover: Option<glow::UniformLocation>,
    pub u_insolation: Option<glow::UniformLocation>,
    pub u_exposure: Option<glow::UniformLocation>,
    pub u_star_alpha: Option<glow::UniformLocation>,
    pub u_has_tex: Option<glow::UniformLocation>,
    pub u_sky_top: Option<glow::UniformLocation>,
    pub u_sky_horizon: Option<glow::UniformLocation>,
    pub u_sun_color: Option<glow::UniformLocation>,
    pub u_sun_pos: Option<glow::UniformLocation>,
    pub u_torii_tex: Option<glow::UniformLocation>,
    pub u_weather_tex: Option<glow::UniformLocation>,
    pub u_depth_tex: Option<glow::UniformLocation>,
    pub u_diffuse_nits: Option<glow::UniformLocation>,
    pub u_peak_nits: Option<glow::UniformLocation>,
    pub u_hdr_threshold: Option<glow::UniformLocation>,
    pub u_is_hdr: Option<glow::UniformLocation>,
    pub u_crt_mode: Option<glow::UniformLocation>,
    pub u_mire_mode: Option<glow::UniformLocation>,
}

pub struct KawaseUniforms {
    pub u_src: Option<glow::UniformLocation>,
    pub u_halfpixel: Option<glow::UniformLocation>,
    pub u_offset: Option<glow::UniformLocation>,
}

pub struct GlassUniforms {
    pub u_blur_tex: Option<glow::UniformLocation>,
    pub u_viewport: Option<glow::UniformLocation>,
    pub u_inv_screen: Option<glow::UniformLocation>,
    pub u_card_center: Option<glow::UniformLocation>,
    pub u_card_half: Option<glow::UniformLocation>,
    pub u_pad: Option<glow::UniformLocation>,
    pub u_radius: Option<glow::UniformLocation>,
    pub u_focus: Option<glow::UniformLocation>,
    pub u_tilt: Option<glow::UniformLocation>,
    pub u_sun_pos: Option<glow::UniformLocation>,
    pub u_tint_rgb: Option<glow::UniformLocation>,
    pub u_tint_alpha: Option<glow::UniformLocation>,
}

// ─── Renderer Bento Complet ──────────────────────────────────────────────────
type PreloadSlot = std::sync::Arc<std::sync::Mutex<Option<(String, Vec<u8>)>>>;

pub struct BentoRenderer {
    base_dir: String,
    bg_tex: [glow::Texture; 2],
    loaded_idx: [usize; 2],
    failed_idx: [usize; 2],
    failed_at: [Option<std::time::Instant>; 2],
    loaded_theme: DiurnalTheme,
    pub has_textures: bool,
    blur_fbo: [glow::Framebuffer; 2],
    pub blur_tex: [glow::Texture; 2],
    bg_cache_fbo: glow::Framebuffer,
    bg_cache_tex: glow::Texture,
    last_blur_weight: f32,
    last_blur_exposure: f32,
    last_blur_cam: [f32; 2],
    prog_bg: glow::Program,
    prog_blit: glow::Program,
    prog_down: glow::Program,
    prog_up: glow::Program,
    prog_glass: glow::Program,
    pub torii_tex: glow::Texture,
    pub weather_tex: glow::Texture,
    pub depth_tex: glow::Texture,
    u_bg: BgUniforms,
    u_blit_src: Option<glow::UniformLocation>,
    u_down: KawaseUniforms,
    u_up: KawaseUniforms,
    u_glass: GlassUniforms,
    quad_vao: glow::VertexArray,
    pub shared_ubo: glow::Buffer,
    _quad_vbo: glow::Buffer,
    focus_springs: [Spring1D; 8],
    pub cam_spring: Spring2D,
    last_fx_sig: [f32; 6],
    preload_slot: PreloadSlot,
    preload_target: std::sync::Arc<std::sync::Mutex<String>>,
}

impl BentoRenderer {
    pub unsafe fn new(gl: &glow::Context, base_dir: &str) -> Result<Self, String> {
        let t0 = gl.create_texture().map_err(|e| format!("Tex0: {}", e))?;
        let t1 = gl.create_texture().map_err(|e| format!("Tex1: {}", e))?;
        let bg_tex = [t0, t1];
        let is_android = cfg!(target_os = "android");
        for &id in &bg_tex {
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            if is_android {
                gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::COMPRESSED_RGB8_ETC2, BG_W, BG_H);
                let err = gl.get_error();
                if err != glow::NO_ERROR {
                    log::error!("BENTO-INIT: Erreur OpenGL après tex_storage_2d ETC2: 0x{:04X}", err);
                }
            } else {
                let black_pixel: [u8; 4] = [0, 0, 0, 255];
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    1,
                    1,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    Some(&black_pixel),
                );
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        }

        let fbo0 = gl.create_framebuffer().map_err(|e| format!("Fbo0: {}", e))?;
        let fbo1 = gl.create_framebuffer().map_err(|e| format!("Fbo1: {}", e))?;
        let blur_fbo = [fbo0, fbo1];

        let bt0 = gl.create_texture().map_err(|e| format!("BTex0: {}", e))?;
        let bt1 = gl.create_texture().map_err(|e| format!("BTex1: {}", e))?;
        let blur_tex = [bt0, bt1];

        for i in 0..2 {
            let (bw, bh) = if i == 1 { (BLUR_W / 2, BLUR_H / 2) } else { (BLUR_W, BLUR_H) };
            gl.bind_texture(glow::TEXTURE_2D, Some(blur_tex[i]));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, bw, bh);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(blur_fbo[i]));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(blur_tex[i]), 0);
        }
        let (bg_cache_w, bg_cache_h) = bg_cache_dims();
        let bg_cache_fbo = gl.create_framebuffer().map_err(|e| format!("BgCacheFbo: {}", e))?;
        let bg_cache_tex = gl.create_texture().map_err(|e| format!("BgCacheTex: {}", e))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(bg_cache_tex));
        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGB10_A2, bg_cache_w, bg_cache_h);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(bg_cache_fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(bg_cache_tex), 0);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);

        let unit_verts: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
        let quad_vao = gl.create_vertex_array().map_err(|e| format!("Quad VAO: {}", e))?;
        let quad_vbo = gl.create_buffer().map_err(|e| format!("Quad VBO: {}", e))?;
        gl.bind_vertex_array(Some(quad_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad_vbo));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            bytemuck::cast_slice(&unit_verts),
            glow::STATIC_DRAW,
        );
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
        gl.bind_vertex_array(None);

        let prog_bg = link_program(gl, FULLSCREEN_VERT, DIURNAL_BG_FRAG)?;
        let prog_blit = link_program(gl, FULLSCREEN_VERT, BG_BLIT_FRAG)?;
        let prog_down = link_program(gl, FULLSCREEN_VERT, KAWASE_DOWN_FRAG)?;
        let prog_up = link_program(gl, FULLSCREEN_VERT, KAWASE_UP_FRAG)?;
        let prog_glass = link_program(gl, GLASS_CARD_VERT, GLASS_CARD_FRAG)?;
        let u_blit_src = gl.get_uniform_location(prog_blit, "u_src");

        // Cache des UniformLocation dans des structures (Gain CPU ARMv7)
        let u_bg = BgUniforms {
            u_bg_a: gl.get_uniform_location(prog_bg, "u_bg_a"),
            u_bg_b: gl.get_uniform_location(prog_bg, "u_bg_b"),
            u_weight: gl.get_uniform_location(prog_bg, "u_weight"),
            u_cam: gl.get_uniform_location(prog_bg, "u_cam"),
            u_time: gl.get_uniform_location(prog_bg, "u_time"),
            u_snow_intensity: gl.get_uniform_location(prog_bg, "u_snow_intensity"),
            u_rain_intensity: gl.get_uniform_location(prog_bg, "u_rain_intensity"),
            u_cloud_cover: gl.get_uniform_location(prog_bg, "u_cloud_cover"),
            u_insolation: gl.get_uniform_location(prog_bg, "u_insolation"),
            u_exposure: gl.get_uniform_location(prog_bg, "u_exposure"),
            u_star_alpha: gl.get_uniform_location(prog_bg, "u_star_alpha"),
            u_has_tex: gl.get_uniform_location(prog_bg, "u_has_tex"),
            u_sky_top: gl.get_uniform_location(prog_bg, "u_sky_top"),
            u_sky_horizon: gl.get_uniform_location(prog_bg, "u_sky_horizon"),
            u_sun_color: gl.get_uniform_location(prog_bg, "u_sun_color"),
            u_sun_pos: gl.get_uniform_location(prog_bg, "u_sun_pos"),
            u_torii_tex: gl.get_uniform_location(prog_bg, "u_torii_tex"),
            u_weather_tex: gl.get_uniform_location(prog_bg, "u_weather_tex"),
            u_depth_tex: gl.get_uniform_location(prog_bg, "u_depth_tex"),
            u_diffuse_nits: gl.get_uniform_location(prog_bg, "u_diffuse_nits"),
            u_peak_nits: gl.get_uniform_location(prog_bg, "u_peak_nits"),
            u_hdr_threshold: gl.get_uniform_location(prog_bg, "u_hdr_threshold"),
            u_is_hdr: gl.get_uniform_location(prog_bg, "u_is_hdr"),
            u_crt_mode: gl.get_uniform_location(prog_bg, "u_crt_mode"),
            u_mire_mode: gl.get_uniform_location(prog_bg, "u_mire_mode"),
        };
        let u_down = KawaseUniforms {
            u_src: gl.get_uniform_location(prog_down, "u_src"),
            u_halfpixel: gl.get_uniform_location(prog_down, "u_halfpixel"),
            u_offset: gl.get_uniform_location(prog_down, "u_offset"),
        };
        let u_up = KawaseUniforms {
            u_src: gl.get_uniform_location(prog_up, "u_src"),
            u_halfpixel: gl.get_uniform_location(prog_up, "u_halfpixel"),
            u_offset: gl.get_uniform_location(prog_up, "u_offset"),
        };
        let u_glass = GlassUniforms {
            u_blur_tex: gl.get_uniform_location(prog_glass, "u_blur_tex"),
            u_viewport: gl.get_uniform_location(prog_glass, "u_viewport"),
            u_inv_screen: gl.get_uniform_location(prog_glass, "u_inv_screen"),
            u_card_center: gl.get_uniform_location(prog_glass, "u_card_center"),
            u_card_half: gl.get_uniform_location(prog_glass, "u_card_half"),
            u_pad: gl.get_uniform_location(prog_glass, "u_pad"),
            u_radius: gl.get_uniform_location(prog_glass, "u_radius"),
            u_focus: gl.get_uniform_location(prog_glass, "u_focus"),
            u_tilt: gl.get_uniform_location(prog_glass, "u_tilt"),
            u_sun_pos: gl.get_uniform_location(prog_glass, "u_sun_pos"),
            u_tint_rgb: gl.get_uniform_location(prog_glass, "u_tint_rgb"),
            u_tint_alpha: gl.get_uniform_location(prog_glass, "u_tint_alpha"),
        };

        let torii_tex = load_rgba_texture(
            gl,
            &[
                "assets/diurnal_pc/torii_fg.raw_rgba",
                "C:/GAIA-TV/gaia-native/assets/diurnal_pc/torii_fg.raw_rgba",
                "assets/diurnal/torii_fg.raw_rgba",
                "C:/GAIA-TV/gaia-native/assets/diurnal/torii_fg.raw_rgba",
                "/sdcard/Android/data/org.gaiatv.gaia/files/assets/diurnal/torii_fg.raw_rgba",
            ],
            960,
            540,
            false,
        );

        let weather_tex = load_rgba_texture(
            gl,
            &[
                "assets/weather_particles.raw_rgba",
                "C:/GAIA-TV/gaia-native/assets/weather_particles.raw_rgba",
                "/sdcard/Android/data/org.gaiatv.gaia/files/assets/weather_particles.raw_rgba",
            ],
            256,
            256,
            true,
        );

        let depth_bytes = include_bytes!("../assets/diurnal_depth_512x288.raw_r8");
        let depth_tex = gl.create_texture().map_err(|e| format!("DepthTex: {}", e))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(depth_tex));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::R8 as i32,
            512,
            288,
            0,
            glow::RED,
            glow::UNSIGNED_BYTE,
            Some(depth_bytes),
        );
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        let shared_ubo = gl.create_buffer().map_err(|e| format!("SharedUbo: {}", e))?;
        let init_ubo = crate::render_advanced::GaiaSharedUbo {
            resolution: [SCREEN_W as f32, SCREEN_H as f32],
            sun_uv: [0.5, 0.2],
            time_sec: 0.0,
            night_dim: 1.0,
            exposure: 1.0,
            drs_scale: 1.0,
            colorblind_mode: 0,
            thermal_tier: 0,
            hour_f: 12.0,
            pad0: 0.0,
        };
        gl.bind_buffer(glow::UNIFORM_BUFFER, Some(shared_ubo));
        gl.buffer_data_u8_slice(glow::UNIFORM_BUFFER, bytemuck::bytes_of(&init_ubo), glow::DYNAMIC_DRAW);
        gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(shared_ubo));

        Ok(Self {
            base_dir: base_dir.to_owned(),
            bg_tex,
            loaded_idx: [usize::MAX, usize::MAX],
            failed_idx: [usize::MAX, usize::MAX],
            failed_at: [None, None],
            loaded_theme: DiurnalTheme::MontFuji,
            has_textures: false,
            blur_fbo,
            blur_tex,
            bg_cache_fbo,
            bg_cache_tex,
            last_blur_weight: -999.0,
            last_blur_exposure: -999.0,
            last_blur_cam: [999.0, 999.0],
            last_fx_sig: [-1.0; 6],
            prog_bg,
            prog_blit,
            prog_down,
            prog_up,
            prog_glass,
            torii_tex,
            weather_tex,
            depth_tex,
            u_bg,
            u_blit_src,
            u_down,
            u_up,
            u_glass,
            quad_vao,
            shared_ubo,
            _quad_vbo: quad_vbo,
            focus_springs: [Spring1D::default(); 8],
            cam_spring: Spring2D::default(),
            preload_slot: std::sync::Arc::new(std::sync::Mutex::new(None)),
            preload_target: std::sync::Arc::new(std::sync::Mutex::new(String::new())),
        })
    }

    unsafe fn upload_bg_uniforms(
        &self,
        gl: &glow::Context,
        atmo: &crate::day_cycle::DayAtmosphere,
        cam: [f32; 2],
        time: f32,
        snow: f32,
        rain: f32,
        cloud: f32,
    ) {
        if let Some(l) = self.u_bg.u_bg_a.as_ref() { gl.uniform_1_i32(Some(l), 0); }
        if let Some(l) = self.u_bg.u_bg_b.as_ref() { gl.uniform_1_i32(Some(l), 1); }
        if let Some(l) = self.u_bg.u_weight.as_ref() { gl.uniform_1_f32(Some(l), atmo.blend_t); }
        if let Some(l) = self.u_bg.u_cam.as_ref() { gl.uniform_2_f32(Some(l), cam[0], cam[1]); }
        if let Some(l) = self.u_bg.u_time.as_ref() { gl.uniform_1_f32(Some(l), time); }
        if let Some(l) = self.u_bg.u_snow_intensity.as_ref() { gl.uniform_1_f32(Some(l), snow); }
        if let Some(l) = self.u_bg.u_rain_intensity.as_ref() { gl.uniform_1_f32(Some(l), rain); }
        if let Some(l) = self.u_bg.u_cloud_cover.as_ref() { gl.uniform_1_f32(Some(l), cloud); }
        if let Some(l) = self.u_bg.u_insolation.as_ref() { gl.uniform_1_f32(Some(l), atmo.insolation_factor); }
        if let Some(l) = self.u_bg.u_exposure.as_ref() { gl.uniform_1_f32(Some(l), atmo.exposure); }
        if let Some(l) = self.u_bg.u_star_alpha.as_ref() { gl.uniform_1_f32(Some(l), atmo.star_alpha); }
        if let Some(l) = self.u_bg.u_has_tex.as_ref() { gl.uniform_1_f32(Some(l), if self.has_textures { 1.0 } else { 0.0 }); }
        if let Some(l) = self.u_bg.u_sky_top.as_ref() { gl.uniform_3_f32(Some(l), atmo.sky_top[0], atmo.sky_top[1], atmo.sky_top[2]); }
        if let Some(l) = self.u_bg.u_sky_horizon.as_ref() { gl.uniform_3_f32(Some(l), atmo.sky_horizon[0], atmo.sky_horizon[1], atmo.sky_horizon[2]); }
        if let Some(l) = self.u_bg.u_sun_color.as_ref() { gl.uniform_3_f32(Some(l), atmo.sun_color[0], atmo.sun_color[1], atmo.sun_color[2]); }
        if let Some(l) = self.u_bg.u_sun_pos.as_ref() { gl.uniform_2_f32(Some(l), atmo.sun_pos_uv[0], atmo.sun_pos_uv[1]); }
        if let Some(l) = self.u_bg.u_torii_tex.as_ref() { gl.uniform_1_i32(Some(l), 2); }
        if let Some(l) = self.u_bg.u_weather_tex.as_ref() { gl.uniform_1_i32(Some(l), 3); }
        if let Some(l) = self.u_bg.u_depth_tex.as_ref() { gl.uniform_1_i32(Some(l), 4); }
        let hdr_on = if crate::convars::is_hdr10_enabled() { 1.0 } else { 0.0 };
        let diff_nits = 15.0 + atmo.insolation_factor.clamp(0.0, 1.0) * 185.0;
        let peak_nits = 350.0 + (1.0 - atmo.insolation_factor.clamp(0.0, 1.0)) * 450.0;
        if let Some(l) = self.u_bg.u_diffuse_nits.as_ref() { gl.uniform_1_f32(Some(l), diff_nits); }
        if let Some(l) = self.u_bg.u_peak_nits.as_ref() { gl.uniform_1_f32(Some(l), peak_nits); }
        if let Some(l) = self.u_bg.u_hdr_threshold.as_ref() { gl.uniform_1_f32(Some(l), 0.70); }
        if let Some(l) = self.u_bg.u_is_hdr.as_ref() { gl.uniform_1_f32(Some(l), hdr_on); }
        let crt_on = if crate::convars::is_crt_enabled() { 1.0 } else { 0.0 };
        let mire_on = if crate::convars::is_mire_enabled() { 1.0 } else { 0.0 };
        if let Some(l) = self.u_bg.u_crt_mode.as_ref() { gl.uniform_1_f32(Some(l), crt_on); }
        if let Some(l) = self.u_bg.u_mire_mode.as_ref() { gl.uniform_1_f32(Some(l), mire_on); }
    }

    pub unsafe fn render(
        &mut self,
        gl: &glow::Context,
        atmo: &crate::day_cycle::DayAtmosphere,
        focused_idx: usize,
        dpad_dir: [f32; 2],
        dt: f32,
        time: f32,
        snow: f32,
        rain: f32,
        cloud: f32,
        vp_w: i32,
        vp_h: i32,
    ) {
        for (i, sp) in self.focus_springs.iter_mut().enumerate() {
            let target = if i == focused_idx { 1.0 } else { 0.0 };
            sp.step(target, 16.0, dt);
        }
        let _ = (focused_idx, dpad_dir);
        self.cam_spring.step([0.0, 0.0], 10.5, dt);
        let cam = [0.0f32, 0.0f32];

        let idx_a = atmo.idx_a;
        let idx_b = atmo.idx_b;
        let weight = atmo.blend_t;
        let exposure = atmo.exposure;

        let cur_theme = get_diurnal_theme();
        if cur_theme != self.loaded_theme {
            self.loaded_theme = cur_theme;
            self.loaded_idx = [usize::MAX, usize::MAX];
            self.failed_idx = [usize::MAX, usize::MAX];
            self.failed_at = [None, None];
            self.last_blur_weight = -999.0;
        }

        let mut tex_changed = false;
        let skip_a = self.failed_idx[0] == idx_a
            && self.failed_at[0].map(|t0| t0.elapsed().as_secs() < 10).unwrap_or(false);
        if idx_a != self.loaded_idx[0] && !skip_a {
            if self.upload_ktx(gl, self.bg_tex[0], DIURNAL_PHASES[idx_a].file).is_ok() {
                self.loaded_idx[0] = idx_a;
                self.failed_idx[0] = usize::MAX;
                self.failed_at[0] = None;
                tex_changed = true;
            } else {
                self.failed_idx[0] = idx_a;
                self.failed_at[0] = Some(std::time::Instant::now());
            }
        }
        if weight < 0.02 && cfg!(target_os = "android") {
            if self.loaded_idx[1] != usize::MAX {
                let tiny_etc2 = [0u8; 8];
                gl.bind_texture(glow::TEXTURE_2D, Some(self.bg_tex[1]));
                gl.compressed_tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::COMPRESSED_RGB8_ETC2 as i32,
                    4, 4, 0, 8,
                    &tiny_etc2,
                );
                self.loaded_idx[1] = usize::MAX;
            }
        } else {
            let skip_b = self.failed_idx[1] == idx_b
                && self.failed_at[1].map(|t1| t1.elapsed().as_secs() < 10).unwrap_or(false);
            if idx_b != self.loaded_idx[1] && !skip_b {
                if self.upload_ktx(gl, self.bg_tex[1], DIURNAL_PHASES[idx_b].file).is_ok() {
                    self.loaded_idx[1] = idx_b;
                    self.failed_idx[1] = usize::MAX;
                    self.failed_at[1] = None;
                    tex_changed = true;
                } else {
                    self.failed_idx[1] = idx_b;
                    self.failed_at[1] = Some(std::time::Instant::now());
                }
            }
        }
        if !cfg!(target_os = "android") {
            let next_idx = (idx_b + 1) % DIURNAL_PHASES.len();
            self.trigger_preload_async(DIURNAL_PHASES[next_idx].file);
        }
        gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(self.shared_ubo));

        // 1. Fond diurne 1080p en cache (bg_cache_fbo) + Dual Kawase pyramide (240x135 -> 480x270)
        let fx_sig = [
            snow,
            rain,
            cloud,
            if crate::convars::is_crt_enabled() { 1.0 } else { 0.0 },
            if crate::convars::is_mire_enabled() { 1.0 } else { 0.0 },
            if crate::convars::is_hdr10_enabled() { 1.0 } else { 0.0 },
        ];
        let fx_changed = fx_sig.iter().zip(self.last_fx_sig.iter()).any(|(a, b)| (a - b).abs() > 0.005);
        let fx_animated = snow > 0.02 || rain > 0.02 || cloud > 0.85 || (atmo.star_alpha > 0.35 && cloud < 0.35);
        let need_bg = tex_changed
            || fx_changed
            || fx_animated
            || (weight - self.last_blur_weight).abs() > 0.005
            || (exposure - self.last_blur_exposure).abs() > 0.01
            || (cam[0] - self.last_blur_cam[0]).abs() > 0.005
            || (cam[1] - self.last_blur_cam[1]).abs() > 0.005;

        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.disable(glow::SCISSOR_TEST);
        gl.color_mask(true, true, true, true);
        gl.depth_mask(false);

        let (bg_cache_w, bg_cache_h) = bg_cache_dims();
        if need_bg {
            self.last_blur_weight = weight;
            self.last_blur_exposure = exposure;
            self.last_blur_cam = cam;
            self.last_fx_sig = fx_sig;

            gl.disable(glow::BLEND);
            gl.viewport(0, 0, bg_cache_w, bg_cache_h);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.bg_cache_fbo));
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.prog_bg));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.bg_tex[0]));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.bg_tex[1]));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.torii_tex));
            gl.active_texture(glow::TEXTURE3);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.weather_tex));
            gl.active_texture(glow::TEXTURE4);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.depth_tex));

            self.upload_bg_uniforms(gl, atmo, cam, time, snow, rain, cloud);

            gl.bind_vertex_array(Some(self.quad_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

            // Passe Dual Kawase (1 downsample 240x135 depuis bg_cache_tex -> 1 upsample 480x270)
            let dw = BLUR_W / 2;
            let dh = BLUR_H / 2;
            gl.viewport(0, 0, dw, dh);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.blur_fbo[1]));
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.prog_down));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.bg_cache_tex));
            if let Some(l) = self.u_down.u_src.as_ref() { gl.uniform_1_i32(Some(l), 0); }
            if let Some(l) = self.u_down.u_halfpixel.as_ref() {
                gl.uniform_2_f32(Some(l), 0.5 / dw as f32, 0.5 / dh as f32);
            }
            if let Some(l) = self.u_down.u_offset.as_ref() { gl.uniform_1_f32(Some(l), 1.5); }
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

            gl.viewport(0, 0, BLUR_W, BLUR_H);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.blur_fbo[0]));
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.prog_up));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.blur_tex[1]));
            if let Some(l) = self.u_up.u_src.as_ref() { gl.uniform_1_i32(Some(l), 0); }
            if let Some(l) = self.u_up.u_halfpixel.as_ref() {
                gl.uniform_2_f32(Some(l), 0.5 / BLUR_W as f32, 0.5 / BLUR_H as f32);
            }
            if let Some(l) = self.u_up.u_offset.as_ref() { gl.uniform_1_f32(Some(l), 2.0); }
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }

        // 2. Affichage du fond en cache (2K 2560x1440 sur PC -> supersampling LINEAR sans conflit MSAA)
        let out_w = vp_w.max(1);
        let out_h = vp_h.max(1);
        gl.disable(glow::BLEND);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.viewport(0, 0, out_w, out_h);
        gl.use_program(Some(self.prog_blit));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.bg_cache_tex));
        if let Some(l) = self.u_blit_src.as_ref() {
            gl.uniform_1_i32(Some(l), 0);
        }
        gl.bind_vertex_array(Some(self.quad_vao));
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

        // 3. Cartes Glassmorphism (blending prémultiplié, 0 discard)
        let tint = [atmo.glass_tint[0], atmo.glass_tint[1], atmo.glass_tint[2]];
        let alpha = atmo.glass_tint[3];
        let sun = atmo.sun_pos_uv;

        gl.enable(glow::BLEND);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(self.prog_glass));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.blur_tex[0]));

        if let Some(l) = self.u_glass.u_blur_tex.as_ref() { gl.uniform_1_i32(Some(l), 0); }
        if let Some(l) = self.u_glass.u_viewport.as_ref() { gl.uniform_2_f32(Some(l), out_w as f32, out_h as f32); }
        if let Some(l) = self.u_glass.u_inv_screen.as_ref() { gl.uniform_2_f32(Some(l), 1.0 / out_w as f32, 1.0 / out_h as f32); }
        if let Some(l) = self.u_glass.u_pad.as_ref() { gl.uniform_1_f32(Some(l), 32.0); }
        if let Some(l) = self.u_glass.u_sun_pos.as_ref() { gl.uniform_2_f32(Some(l), sun[0], sun[1]); }
        if let Some(l) = self.u_glass.u_tint_rgb.as_ref() { gl.uniform_3_f32(Some(l), tint[0], tint[1], tint[2]); }

        if crate::convars::is_zen_mode() {
            gl.disable(glow::BLEND);
            return;
        }
        gl.bind_vertex_array(Some(self.quad_vao));
        self.draw_card(gl, &TOP_BAR_SPEC, 0.0, [0.0, 0.0], alpha);

        for (i, base_spec) in MAIN_CARDS.iter().enumerate() {
            if crate::tile_config::is_hidden(i) { continue; }
            let er = crate::tile_config::effective_rect(i);
            let spec = BentoCardSpec {
                center: [er.cx(), er.cy()],
                half: [er.w * 0.5, er.h * 0.5],
                radius: base_spec.radius,
                is_subtile: base_spec.is_subtile,
            };
            let f = self.focus_springs[i].pos.clamp(0.0, 1.0);
            let tilt = [-dpad_dir[1] * 0.06 * f, dpad_dir[0] * 0.06 * f];
            self.draw_card(gl, &spec, f, tilt, alpha);
        }

        if !crate::tile_config::is_hidden(5) {
            let mod_r = crate::tile_config::effective_rect(5);
            let sub_hw = mod_r.w * 0.5 - 12.0;
            let sub0 = BentoCardSpec { center: [mod_r.x + mod_r.w * 0.5, mod_r.y + 76.0], half: [sub_hw, 34.0], radius: 12.0, is_subtile: true };
            let sub1 = BentoCardSpec { center: [mod_r.x + mod_r.w * 0.5, mod_r.y + 154.0], half: [sub_hw, 34.0], radius: 12.0, is_subtile: true };
            self.draw_card(gl, &sub0, 0.0, [0.0, 0.0], (alpha + 0.07).min(0.32));
            self.draw_card(gl, &sub1, 0.0, [0.0, 0.0], (alpha + 0.07).min(0.32));
        }

        gl.bind_vertex_array(None);
        gl.disable(glow::BLEND);
    }

    unsafe fn draw_card(&self, gl: &glow::Context, spec: &BentoCardSpec, focus: f32, tilt: [f32; 2], alpha: f32) {
        if let Some(l) = self.u_glass.u_card_center.as_ref() {
            gl.uniform_2_f32(Some(l), spec.center[0], spec.center[1]);
        }
        if let Some(l) = self.u_glass.u_card_half.as_ref() {
            gl.uniform_2_f32(Some(l), spec.half[0], spec.half[1]);
        }
        if let Some(l) = self.u_glass.u_radius.as_ref() {
            gl.uniform_1_f32(Some(l), spec.radius);
        }
        if let Some(l) = self.u_glass.u_focus.as_ref() {
            gl.uniform_1_f32(Some(l), focus);
        }
        if let Some(l) = self.u_glass.u_tilt.as_ref() {
            gl.uniform_2_f32(Some(l), tilt[0], tilt[1]);
        }
        if let Some(l) = self.u_glass.u_tint_alpha.as_ref() {
            gl.uniform_1_f32(Some(l), alpha);
        }
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
    }

    fn trigger_preload_async(&self, filename: &str) {
        let raw_name = filename.replace(".ktx", ".raw_rgb");
        if let Ok(mut tgt) = self.preload_target.lock() {
            if *tgt == raw_name {
                return;
            }
            *tgt = raw_name.clone();
        } else {
            return;
        }
        let slot = std::sync::Arc::clone(&self.preload_slot);
        let tgt_arc = std::sync::Arc::clone(&self.preload_target);
        let pc_dir = get_diurnal_theme().pc_dir();
        std::thread::spawn(move || {
            let candidates = [
                format!("assets/{}/{}", pc_dir, raw_name),
                format!("C:/GAIA-TV/gaia-native/assets/{}/{}", pc_dir, raw_name),
                format!("../assets/{}/{}", pc_dir, raw_name),
            ];
            for path in &candidates {
                if let Ok(mut f) = File::open(path) {
                    let mut buf = vec![0u8; PC_BG_BYTES];
                    if f.read_exact(&mut buf).is_ok() {
                        if let Ok(tgt) = tgt_arc.lock() {
                            if *tgt == raw_name {
                                if let Ok(mut guard) = slot.lock() {
                                    *guard = Some((raw_name, buf));
                                }
                            }
                        }
                        return;
                    }
                }
            }
        });
    }

    unsafe fn upload_ktx(&mut self, gl: &glow::Context, tex_id: glow::Texture, filename: &str) -> std::io::Result<()> {
        if !cfg!(target_os = "android") {
            let raw_name = filename.replace(".ktx", ".raw_rgb");
            let preloaded = self.preload_slot.lock().ok().and_then(|mut g| {
                if g.as_ref().map(|(n, _)| n == &raw_name).unwrap_or(false) {
                    g.take().map(|(_, b)| b)
                } else {
                    None
                }
            });
            if let Some(buf) = preloaded {
                gl.bind_texture(glow::TEXTURE_2D, Some(tex_id));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGB8 as i32,
                    PC_BG_W,
                    PC_BG_H,
                    0,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    Some(&buf[..PC_BG_BYTES]),
                );
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                self.has_textures = true;
                return Ok(());
            }
            let pc_dir = get_diurnal_theme().pc_dir();
            let candidates = [
                format!("assets/{}/{}", pc_dir, raw_name),
                format!("C:/GAIA-TV/gaia-native/assets/{}/{}", pc_dir, raw_name),
                format!("../assets/{}/{}", pc_dir, raw_name),
            ];
            for path in &candidates {
                if let Ok(mut f) = File::open(path) {
                    let mut tmp = vec![0u8; PC_BG_BYTES];
                    if f.read_exact(&mut tmp).is_ok() {
                        gl.bind_texture(glow::TEXTURE_2D, Some(tex_id));
                        gl.tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::RGB8 as i32,
                            PC_BG_W,
                            PC_BG_H,
                            0,
                            glow::RGB,
                            glow::UNSIGNED_BYTE,
                            Some(&tmp),
                        );
                        gl.generate_mipmap(glow::TEXTURE_2D);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                        self.has_textures = true;
                        log::info!("BENTO-PC: Texture diurne 4K chargée -> {} (3840x2160 RGB + Mipmaps)", path);
                        return Ok(());
                    }
                }
            }
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Desktop diurnal raw_rgb non trouvé"));
        }
        let fallback_name = match filename {
            "00a.ktx" | "00b_02h45.ktx" | "00c.ktx" => "00_01h30.ktx",
            "01a.ktx" | "01b_05h00.ktx" | "01c.ktx" => "01_04h00.ktx",
            "02a.ktx" | "02b_06h45.ktx" | "02c.ktx" => "02_06h00.ktx",
            "03a.ktx" | "03b_08h15.ktx" | "03c.ktx" => "03_07h30.ktx",
            "04a.ktx" | "04b_10h30.ktx" | "04c.ktx" => "04_09h00.ktx",
            "05a.ktx" | "05b_13h08.ktx" | "05c.ktx" => "05_12h00.ktx",
            "06a.ktx" | "06b_15h22.ktx" | "06c.ktx" => "06_14h15.ktx",
            "07a.ktx" | "07b_17h08.ktx" | "07c.ktx" => "07_16h30.ktx",
            "08a.ktx" | "08b_18h15.ktx" | "08c.ktx" => "08_17h45.ktx",
            "09a.ktx" | "09b_19h08.ktx" | "09c.ktx" => "09_18h45.ktx",
            "10a.ktx" | "10b_20h00.ktx" | "10c.ktx" => "10_19h30.ktx",
            "11a.ktx" | "11b_22h00.ktx" | "11c.ktx" => "11_20h30.ktx",
            "12a.ktx" | "12b_00h30.ktx" | "12c.ktx" => "12_23h30.ktx",
            other => other,
        };
        let theme = get_diurnal_theme();
        let adir = theme.android_dir();
        let candidates = if theme == DiurnalTheme::MontFuji {
            [
                format!("/sdcard/Android/data/org.gaiatv.gaia/files/{}/{}", adir, filename),
                format!("{}/{}", self.base_dir, filename),
                format!("/data/data/org.gaiatv.gaia/files/{}/{}", adir, filename),
                format!("/sdcard/Android/data/org.gaiatv.gaia/files/{}/{}", adir, fallback_name),
                format!("{}/{}", self.base_dir, fallback_name),
                format!("/data/data/org.gaiatv.gaia/files/{}/{}", adir, fallback_name),
            ]
        } else {
            // DanDaDan : memes replis que MontFuji (base_dir + stockage prive).
            // Sans base_dir, un dossier KTX absent met le fond en HS silencieux.
            [
                format!("/sdcard/Android/data/org.gaiatv.gaia/files/{}/{}", adir, filename),
                format!("{}/{}", self.base_dir, filename),
                format!("/data/data/org.gaiatv.gaia/files/{}/{}", adir, filename),
                format!("/sdcard/Android/data/org.gaiatv.gaia/files/{}/{}", adir, fallback_name),
                format!("{}/{}", self.base_dir, fallback_name),
                format!("/data/data/org.gaiatv.gaia/files/{}/{}", adir, fallback_name),
            ]
        };
        let mut opened = None;
        for p in &candidates {
            if let Ok(file) = File::open(p) {
                opened = Some((p.clone(), file));
                break;
            }
        }
        let (_found_path, mut f) = match opened {
            Some(pair) => pair,
            None => {
                let err = std::io::Error::new(std::io::ErrorKind::NotFound, "KTX introuvable");
                log::warn!("BENTO-KTX: Échec ouverture {} dans les chemins Android", filename);
                return Err(err);
            }
        };
        let mut hdr = [0u8; 64];
        f.read_exact(&mut hdr)?;
        let ktx_w = u32::from_le_bytes([hdr[36], hdr[37], hdr[38], hdr[39]]) as i32;
        let ktx_h = u32::from_le_bytes([hdr[40], hdr[41], hdr[42], hdr[43]]) as i32;
        let kv_len = u32::from_le_bytes([hdr[60], hdr[61], hdr[62], hdr[63]]) as u64;
        let w = if ktx_w > 0 { ktx_w } else { BG_W };
        let h = if ktx_h > 0 { ktx_h } else { BG_H };
        let mut sz_buf = [0u8; 4];
        f.seek(SeekFrom::Start(64 + kv_len))?;
        f.read_exact(&mut sz_buf)?;
        let raw_sz = u32::from_le_bytes(sz_buf) as usize;
        let expected_etc2 = (((w / 4).max(1)) * ((h / 4).max(1)) * 8) as usize;
        let img_len = if raw_sz > 0 && raw_sz <= KTX_ETC2_4K_BYTES { raw_sz } else { expected_etc2 };
        let mut ktx_buf = vec![0u8; img_len];
        f.read_exact(&mut ktx_buf)?;

        gl.bind_texture(glow::TEXTURE_2D, Some(tex_id));
        if w == BG_W && h == BG_H && img_len == KTX_ETC2_4K_BYTES {
            gl.compressed_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0, 0, 0,
                w, h,
                glow::COMPRESSED_RGB8_ETC2,
                glow::CompressedPixelUnpackData::Slice(&ktx_buf),
            );
        } else {
            gl.compressed_tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::COMPRESSED_RGB8_ETC2 as i32,
                w, h,
                0,
                img_len as i32,
                &ktx_buf,
            );
        }
        drop(ktx_buf);
        let err = gl.get_error();
        if err != glow::NO_ERROR {
            log::error!("BENTO-KTX: Erreur OpenGL après upload ETC2 ({}x{}): 0x{:04X}", w, h, err);
        } else {
            self.has_textures = true;
            log::info!("BENTO-KTX: Texture chargée avec succès -> {} ({}x{} ETC2)", filename, w, h);
        }
        Ok(())
    }

    #[inline]
    pub fn blur_tex(&self) -> glow::Texture {
        self.blur_tex[0]
    }

    pub unsafe fn blit_tex(&self, gl: &glow::Context, tex: glow::Texture, vp_w: i32, vp_h: i32) {
        gl.disable(glow::BLEND);
        gl.disable(glow::DEPTH_TEST);
        gl.viewport(0, 0, vp_w, vp_h);
        gl.use_program(Some(self.prog_blit));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        if let Some(l) = self.u_blit_src.as_ref() {
            gl.uniform_1_i32(Some(l), 0);
        }
        gl.bind_vertex_array(Some(self.quad_vao));
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
    }
}

unsafe fn load_rgba_texture(
    gl: &glow::Context,
    paths: &[&str],
    w: i32,
    h: i32,
    repeat: bool,
) -> glow::Texture {
    let tex = gl.create_texture().expect("create_texture");
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    let expected_len = (w * h * 4) as usize;
    let mut loaded = false;
    for &path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() >= expected_len {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    Some(&bytes[..expected_len]),
                );
                loaded = true;
                log::info!("BENTO-TEX: Chargé {} ({}x{} RGBA) -> GPU", path, w, h);
                break;
            }
        }
    }
    if !loaded {
        let dummy = vec![0u8; expected_len];
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            w,
            h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            Some(&dummy),
        );
    }
    let wrap = if repeat { glow::REPEAT as i32 } else { glow::CLAMP_TO_EDGE as i32 };
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, wrap);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, wrap);
    tex
}

fn to_desktop_glsl(src: &str) -> String {
    let mut s = src.replace("#version 300 es", "#version 330 core");
    s = s.replace("precision highp float;\n", "");
    s = s.replace("precision mediump float;\n", "");
    s = s.replace("precision lowp float;\n", "");
    s = s.replace("precision highp int;\n", "");
    s = s.replace("precision mediump int;\n", "");
    s = s.replace("precision highp float;", "");
    s = s.replace("precision mediump float;", "");
    s = s.replace("precision lowp float;", "");
    s = s.replace("precision highp int;", "");
    s = s.replace("precision mediump int;", "");
    s = s.replace("highp ", "");
    s = s.replace("mediump ", "");
    s = s.replace("lowp ", "");
    s
}

unsafe fn compile_shader(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, String> {
    let id = gl.create_shader(kind).map_err(|e| format!("CreateShader: {}", e))?;
    let adapted = if cfg!(target_os = "android") {
        src.to_string()
    } else {
        to_desktop_glsl(src)
    };
    gl.shader_source(id, &adapted);
    gl.compile_shader(id);
    if !gl.get_shader_compile_status(id) {
        let log = gl.get_shader_info_log(id);
        gl.delete_shader(id);
        return Err(log);
    }
    Ok(id)
}

unsafe fn link_program(gl: &glow::Context, vs_src: &str, fs_src: &str) -> Result<glow::Program, String> {
    let vs = compile_shader(gl, glow::VERTEX_SHADER, vs_src)?;
    let fs = match compile_shader(gl, glow::FRAGMENT_SHADER, fs_src) {
        Ok(fs) => fs,
        Err(e) => {
            gl.delete_shader(vs);
            return Err(e);
        }
    };
    let prog = match gl.create_program() {
        Ok(p) => p,
        Err(e) => {
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            return Err(format!("CreateProgram: {}", e));
        }
    };
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !gl.get_program_link_status(prog) {
        let log = gl.get_program_info_log(prog);
        gl.delete_program(prog);
        return Err(format!("Échec liaison programme GLSL: {}", log));
    }
    Ok(prog)
}

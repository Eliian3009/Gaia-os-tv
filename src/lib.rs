//! GAIA-TV OS : Le Couloir de l'Hotel Lugubre (Overlook Shell 3D)
//! - Couloir Overlook : Moquette hexagonale Hicks, boiseries acajou, papier peint damasse, 4 neons, tableaux
//! - 6 Chambres detaillees (101-106) : HDMI 1/2/3, Parametres TV, Stockage 11 Go, Applications & SoC
//! - Ascenseur ouvert (+Z = +5.0 -> +6.8) : Panneau tactile 9 applications + Acces DOOM
//! - Grande salle de banquet (50 m2) avec fenetres enneigees et 2 grands lustres
//! - Protection EGL PowerVR BXE-4-32 (anti-SIGSEGV KEGLGetDrawableParameters)

mod audio;
mod audio_music;
mod doom_wad;
mod doom_physics;
mod doom_bridge;
mod wad_textures;
mod second_screen;
mod affinity;
mod camera_dynamics;
mod app_grid;
mod hd_textures;
use app_grid::{AppGridState, GridAction, APPS};
use hd_textures::build_or_load_hd_texture_array;
use wad_textures::DoomWadTextureManager;

use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::HotelAudioEngine;
use doom_physics::PlayerMotionPhysics;
use camera_dynamics::SecondOrderDynamics;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey, NativeKeyCode, PhysicalKey};
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::window::{Window, WindowId};
#[cfg(target_os = "android")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use glow::HasContext;
use glam::{Mat4, Vec3};

const EGL_NONE: i32 = 0x3038;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_WINDOW_BIT: i32 = 0x0004;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_OPENGL_ES3_BIT: i32 = 0x0040;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_DEPTH_SIZE: i32 = 0x3025;
const EGL_CONTEXT_MAJOR_VERSION: i32 = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: i32 = 0x30FB;
const EGL_OPENGL_ES_API: u32 = 0x30A0;

const TARGET_FPS: u64 = 30; // plafond demandé : 30 Hz (V-Sync matériel ÷2 sur dalle 60 Hz)
const FRAME_BUDGET: Duration = Duration::from_nanos(1_000_000_000 / TARGET_FPS);
const DEADZONE: f32 = 0.16;
const EYE_HEIGHT: f32 = 1.72;

// Palette de materiaux proceduraux haute precision
const MAT_SHINING_CARPET: f32  = 0.0;
const MAT_OVERLOOK_WALL: f32   = 1.0;
const MAT_DARK_WOOD_CEIL: f32  = 2.0;
const MAT_PARQUET_FLOOR: f32   = 3.0;
const MAT_DARK_WOOD: f32       = 4.0;
const MAT_LINEN_CLOTH: f32     = 5.0;
const MAT_AGED_BRASS: f32      = 6.0;
const MAT_CANDLE_FLAME: f32    = 7.0;
const MAT_ELEVATOR_RED: f32    = 8.0;
const MAT_DOOR_PANEL: f32      = 9.0;
const MAT_DOOR_PLAQUE: f32     = 10.0;
const MAT_MINT_TILE: f32       = 11.0;
const MAT_NEON_TUBE: f32       = 12.0;
const MAT_VELVET_RED: f32      = 13.0;
const MAT_PAINTING_ART: f32    = 14.0;
const MAT_SNOW_WINDOW: f32     = 15.0;
const MAT_APP_NETFLIX: f32     = 16.0;
const MAT_APP_YOUTUBE: f32     = 17.0;
const MAT_APP_PRIME: f32       = 18.0;
const MAT_APP_DOOM: f32        = 19.0; // ex-DISNEY -> DOOM I (present sur TV)
const MAT_APP_MEDIA: f32       = 20.0;
const MAT_APP_SAMBA: f32       = 21.0; // ex-PLEX -> partage reseau
const MAT_APP_TVPLUS: f32      = 22.0; // ex-SPOTIFY -> TV Plus TCL
const MAT_APP_FILES: f32       = 23.0;
const MAT_APP_HOME: f32        = 24.0;
// Matériaux procéduraux festifs (Slots 25..29)
const MAT_XMAS_PINE: f32       = 25.0; // Aiguilles de pin vert profond & baies de houx
const MAT_XMAS_GOLD_STAR: f32  = 26.0; // Étoile dorée de Bethléem & ornements
const MAT_XMAS_GIFT_RED: f32   = 27.0; // Papier cadeau velours carmin
const MAT_XMAS_GIFT_GOLD: f32  = 28.0; // Paquets cadeaux or brossé
const MAT_FROSTED_GLASS: f32   = 29.0; // Vitrail givré + chute de neige extérieure

#[derive(Clone, Copy)]
struct InteractiveTarget {
    x: f32,
    _y: f32,
    z: f32,
    max_dist: f32,
    label: &'static str,
    action_cmd: &'static str,
}

const INTERACTIVE_TARGETS: [InteractiveTarget; 15] = [
    // --- 6 PORTES DES CHAMBRES (MATERIEL TV & SYSTEME) ---
    InteractiveTarget {
        x: -3.20, _y: 1.40, z: 2.00, max_dist: 2.35,
        label: "CHAMBRE 101 (SUITE ROYALE) - SOURCE HDMI 1",
        action_cmd: "am start -a android.intent.action.VIEW -d content://android.media.tv/passthrough/com.droidlogic.tvinput%2F.services.Hdmi1InputService%2FHW5 || am start -a android.intent.action.VIEW -d content://android.media.tv/passthrough/com.mediatek.tvinput%2F.hdmi.HDMI1InputService%2FHW5",
    },
    InteractiveTarget {
        x: -3.20, _y: 1.40, z: -9.00, max_dist: 2.35,
        label: "CHAMBRE 102 (BUREAU ECRIVAIN) - SOURCE HDMI 2",
        action_cmd: "am start -a android.intent.action.VIEW -d content://android.media.tv/passthrough/com.droidlogic.tvinput%2F.services.Hdmi2InputService%2FHW6 || am start -a android.intent.action.VIEW -d content://android.media.tv/passthrough/com.mediatek.tvinput%2F.hdmi.HDMI2InputService%2FHW6",
    },
    InteractiveTarget {
        x: -3.20, _y: 1.40, z: -20.00, max_dist: 2.35,
        label: "CHAMBRE 237 (SALLE DE BAIN) - SOURCE HDMI 3",
        action_cmd: "am start -a android.intent.action.VIEW -d content://android.media.tv/passthrough/com.droidlogic.tvinput%2F.services.Hdmi3InputService%2FHW7 || am start -a android.intent.action.VIEW -d content://android.media.tv/passthrough/com.mediatek.tvinput%2F.hdmi.HDMI3InputService%2FHW7",
    },
    InteractiveTarget {
        x: 3.20, _y: 1.40, z: 2.00, max_dist: 2.35,
        label: "CHAMBRE 104 (SALON LECTURE) - PARAMETRES ANDROID TV",
        action_cmd: "am start -a android.settings.SETTINGS",
    },
    InteractiveTarget {
        x: 3.20, _y: 1.40, z: -9.00, max_dist: 2.35,
        label: "CHAMBRE 105 (ARCHIVES) - STOCKAGE & QUOTA 11 GO",
        action_cmd: "am start -a android.settings.INTERNAL_STORAGE_SETTINGS || am start -a android.settings.MEMORY_CARD_SETTINGS",
    },
    InteractiveTarget {
        x: 3.20, _y: 1.40, z: -20.00, max_dist: 2.35,
        label: "CHAMBRE 106 (ATELIER) - APPLICATIONS & SOC",
        action_cmd: "am start -a android.settings.MANAGE_APPLICATIONS_SETTINGS",
    },
    // --- 9 DALLES TACTILES DANS LA CABINE D'ASCENSEUR (APPLICATIONS) ---
    InteractiveTarget {
        x: -0.90, _y: 1.55, z: 10.55, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> NETFLIX",
        action_cmd: "am start -n com.netflix.ninja/.MainActivity",
    },
    InteractiveTarget {
        x: -0.90, _y: 1.55, z: 11.00, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> YOUTUBE TV",
        action_cmd: "am start -n com.google.android.youtube.tv/com.google.android.apps.youtube.tv.activity.ShellActivity",
    },
    InteractiveTarget {
        x: -0.90, _y: 1.55, z: 11.45, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> PRIME VIDEO",
        action_cmd: "am start -n com.amazon.amazonvideo.livingroom/com.amazon.ignition.IgnitionActivity",
    },
    InteractiveTarget {
        x: -0.45, _y: 1.55, z: 13.85, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> DOOM I (LUGUBRE)",
        action_cmd: "am start -n org.gaiatv.doom/.MainActivity",
    },
    InteractiveTarget {
        x: 0.00, _y: 1.55, z: 13.85, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> KODI / LECTEUR MEDIA",
        action_cmd: "am start -a android.intent.action.VIEW -d content://com.android.externalstorage.documents/root/primary || am start -n com.android.tv.settings/.MainSettings",
    },
    InteractiveTarget {
        x: 0.45, _y: 1.55, z: 13.85, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> REGLAGES TV",
        action_cmd: "am start -a android.settings.SETTINGS",
    },
    InteractiveTarget {
        x: 0.90, _y: 1.55, z: 11.45, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> TV PLUS TCL",
        action_cmd: "am start -n com.tcl.tv.plus/com.tcl.waterfall.overseas.main.MainActivity",
    },
    InteractiveTarget {
        x: 0.90, _y: 1.55, z: 11.00, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> EXPLORATEUR FICHIERS / USB",
        action_cmd: "am start -a android.intent.action.VIEW -d content://com.android.externalstorage.documents/root/primary || monkey -p com.android.documentsui 1",
    },
    InteractiveTarget {
        x: 0.90, _y: 1.55, z: 10.55, max_dist: 1.85,
        label: "ASCENSEUR TACTILE -> ACCUEIL SYSTEME ANDROID",
        action_cmd: "am start -a android.intent.action.MAIN -c android.intent.category.HOME",
    },
];

#[derive(Default)]
struct InputState {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    stick_x: f32,
    stick_y: f32,
    sprint: bool,
    slow: bool,
    action_ok: bool,
    action_ok_prev: bool,
    touch_active: bool,
}

impl InputState {
    fn compute_axes(&self) -> (f32, f32, bool, bool) {
        let mut forward = 0.0f32;
        if self.up { forward += 1.0; }
        if self.down { forward -= 1.0; }
        if forward == 0.0 && self.stick_y.abs() > DEADZONE {
            forward = -self.stick_y;
        }

        let mut turn = 0.0f32;
        if self.left { turn -= 1.0; }
        if self.right { turn += 1.0; }
        if turn == 0.0 && self.stick_x.abs() > DEADZONE {
            turn = self.stick_x;
        }

        (forward.clamp(-1.0, 1.0), turn.clamp(-1.0, 1.0), self.sprint, self.slow)
    }

    fn consume_ok_just_pressed(&mut self) -> bool {
        let triggered = self.action_ok && !self.action_ok_prev;
        self.action_ok_prev = self.action_ok;
        triggered
    }
}

const VERTEX_SHADER_SRC: &str = r#"#version 300 es
layout(location = 0) in vec3 a_pos;
layout(location = 1) in float a_surface;
uniform mat4 u_view_proj;
uniform float u_time;
uniform vec2 u_selected_coords;
uniform float u_shock;       // 0 = repos, 0.001..1.0 = propagation
uniform vec2 u_shock_pos;    // point d'impact (monde XZ)
uniform vec2 u_cursor_vel;   // vitesse instantanée du curseur lissé (vx, vz)
out vec3 v_world;
out float v_surface;
void main() {
    vec3 pos = a_pos;
    // Dynamique de choc : impulsion verticale qui s'eloigne de l'impact et s'etouffe.
    if (u_shock > 0.0001) {
        float sd = length(pos.xz - u_shock_pos);
        float front = exp(-pow((sd - u_shock * 11.0) * 1.6, 2.0));
        pos.y += sin(sd * 4.0 - u_shock * 16.0) * front * exp(-u_shock * 2.2) * 0.1375;
    }
    // Lévitation du cube sélectionné (matériaux damier > 30.5).
    if (a_surface > 30.5) {
        // Flottaison d'Archimède : houle lente déphasée + roulis/tangage dans l'huile.
        vec2 cell = floor(vec2(pos.x / 5.0 + 0.5, pos.z / 3.4 + 0.5));
        vec2 ctr = vec2((cell.x - 2.0) * 5.0, (cell.y - 1.0) * 3.4);
        vec2 local = pos.xz - ctr;
        float px = ctr.x * 0.55 + u_time * 1.15;
        float pz = ctr.y * 0.55 - u_time * 0.92;
        pos.y += 0.045 * sin(px) * cos(pz)
               + local.x * 0.022 * cos(px) + local.y * 0.022 * sin(pz);

        float d = length(pos.xz - u_selected_coords);
        // arg 1/2 : demi-diagonale 0.813 -> rayon 0.95, lévitation réduite
        // cube r=0.85 : demi-diagonale 1.202 < 1.40 < paroi voisin 2.55
        // cube 4,50 x 2,90 : demi-diagonale 2,68 -> rayon 2,70 < paroi X 2,75.
        if (d < 2.70) {
            float mask = smoothstep(2.70, 0.30, d);
            pos.y += (0.075 + 0.0175 * sin(u_time * 3.6)) * mask;
            // Inclinaison inertielle : le cube s'incline dans le sens de l'élan.
            pos.y += dot(pos.xz - u_selected_coords, u_cursor_vel) * 0.01375 * mask;
        }
    }
    v_world = pos;
    v_surface = a_surface;
    gl_Position = u_view_proj * vec4(pos, 1.0);
}
"#;

const FRAGMENT_SHADER_SRC: &str = r#"#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray u_hd_atlas;
uniform sampler2DArray u_wad_atlas;
in vec3 v_world;
in float v_surface;
uniform float u_time;
uniform vec2 u_resolution;
uniform vec2 u_grid_cursor; // (col, row) du damier 8x5 — bandeau HUD
uniform vec3 u_focused_door;
uniform float u_slash;
uniform vec2 u_selected_coords;
uniform vec2 u_cursor_vel;   // vélocité du ressort — impact frame / slash cut
uniform float u_shock;
uniform vec2 u_shock_pos;
out vec4 frag_color;
// --- Mare d'huile noire visqueuse : ecoulement par domain warping (0 texture) ---
float oil_fbm(vec2 p) {
    // VRAIE TEXTURE : heightmap Alpha de l'atlas HD (couche 5 = bronze oxide).
    return texture(u_hd_atlas, vec3(fract(p * 0.09), 5.0)).a;
}

// --- SDF officiels de marque adaptes a la grille 5x4 (20 apps) ---
float sd_box(vec2 p, vec2 b) { vec2 d = abs(p) - b; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0); }
float sd_segment(vec2 p, vec2 a, vec2 b, float r) {
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

// --- PACK MANGA CINEMATIQUE : onomatopee ゴ, ferrofluide, impact/slash ---
float sd_manga_gogogo(vec2 p) {
    float top_bar = sd_box(p - vec2(0.0, -0.28), vec2(0.32, 0.065));
    float right_v = sd_box(p - vec2(0.26, 0.0),  vec2(0.065, 0.34));
    float bot_bar = sd_box(p - vec2(0.0,  0.28), vec2(0.32, 0.065));
    float dak1 = sd_box(p - vec2(0.44, -0.34), vec2(0.035, 0.09));
    float dak2 = sd_box(p - vec2(0.56, -0.34), vec2(0.035, 0.09));
    return min(min(min(top_bar, right_v), bot_bar), min(dak1, dak2));
}

// Couronne d'epines de Rosensweig sous le cube en levitation (12 pics radiaux).
float ferrofluid_spikes(vec2 p, vec2 sel_center, float t) {
    vec2 rel = p - sel_center;
    float r = length(rel);
    float a = atan(rel.y, rel.x);
    float crown = pow(max(0.0, cos(a * 12.0 + t * 2.5) * cos(r * 9.0 - t * 4.0)), 3.0);
    return crown * smoothstep(1.25, 0.65, r) * smoothstep(0.35, 0.62, r) * 0.85;
}

// Impact frame N&B + slash cut diagonal quand le curseur file (vite).
vec3 apply_anime_impact_slash(vec3 col, vec2 screen_uv, vec2 vel, vec3 theme_col) {
    float speed = length(vel);
    if (speed > 6.5) {
        float slash_d = abs((screen_uv.x - 0.5) * 0.7 + (screen_uv.y - 0.5) - 0.02);
        float slash_glow = smoothstep(0.018, 0.0, slash_d) * clamp((speed - 6.5) * 0.25, 0.0, 1.0);
        col = mix(col, vec3(1.0, 0.98, 0.92), slash_glow);
        float luma = dot(col, vec3(0.299, 0.587, 0.114));
        vec3 impact_bw = (luma > 0.38) ? vec3(1.0) : (theme_col * 0.15);
        col = mix(col, impact_bw, clamp((speed - 11.0) * 0.12, 0.0, 0.65));
    }
    return col;
}

float viscous_oil_height(vec2 p, float t) {
    vec2 f1 = p * 0.16 + vec2(t * 0.022, -t * 0.016);
    vec2 warp = vec2(oil_fbm(f1), oil_fbm(f1 + 5.3)) - 0.5;
    vec2 f2 = p * 0.30 + warp * 0.65 + vec2(-t * 0.018, t * 0.014);
    float h = oil_fbm(f2) - 0.5;
    // Menisque capillaire autour de chaque cube (grille 5x4, pas 5.0/3.4).
    vec2 lc = (fract(vec2(p.x / 3.8 + 0.5, p.y / 3.8 + 0.5)) - 0.5) * vec2(3.8, 3.8);
    float dc = max(abs(lc.x), abs(lc.y)) - 0.85;
    float meniscus = exp(-max(dc, 0.0) * 3.2) * 0.22;
    float bob = sin(dc * 8.0 - t * 2.2) * exp(-max(dc, 0.0) * 2.0) * 0.045;
    // Sillage visqueux du curseur.
    float ds = length(p - u_selected_coords);
    float wake = sin(ds * 4.0 - t * 3.4) * exp(-ds * 0.50) * 0.055;
    // Onde d'impact lourde (u_shock = phase 0..1).
    float sr = length(p - u_shock_pos);
    float wf = sr - u_shock * 11.0;
    float shock = sin(wf * 2.2) * exp(-0.45 * sr - 2.0 * u_shock)
                * smoothstep(2.4, 0.0, abs(wf)) * 0.10;
    return h * 0.35 + meniscus + bob + wake + shock;
}

vec3 render_viscous_oil_sea(vec2 p, vec3 theme_col, float halo, float pulse) {
    const float eps = 0.035;
    float h0 = viscous_oil_height(p, u_time);
    float hx = viscous_oil_height(p + vec2(eps, 0.0), u_time) - h0;
    float hz = viscous_oil_height(p + vec2(0.0, eps), u_time) - h0;
    vec3 n = normalize(vec3(-hx * 7.5, 1.0, -hz * 7.5));
    vec3 v = normalize(vec3(0.0, 15.0, 0.0) - vec3(p.x, 0.0, p.y));
    vec3 lz = normalize(vec3(0.25, 1.0, -0.35));
    vec3 hzdir = normalize(lz + v);
    vec3 ls = normalize(vec3(u_selected_coords.x - p.x, 2.2, u_selected_coords.y - p.y));
    vec3 hs = normalize(ls + v);

    // Albedo abyssal + irisation en couche mince.
    float ndotv = clamp(dot(n, v), 0.0, 1.0);
    float fres = 0.08 + 0.92 * pow(1.0 - ndotv, 3.5);
    float film = h0 * 14.0 + ndotv * 6.28318 + u_time * 0.35;
    vec3 iri = 0.5 + 0.5 * cos(film + vec3(0.0, 2.094, 4.188));
    iri = mix(iri, theme_col, 0.45);

    float spec_z = pow(max(dot(n, hzdir), 0.0), 84.0);
    float spec_s = pow(max(dot(n, hs), 0.0), 48.0);
    vec3 col = vec3(0.015, 0.016, 0.022);
    // VRAIES TEXTURES DOOM.WAD (banque de donnees) melangees a l'irisation petrole.
    vec3 real_wad = texture(u_wad_atlas, vec3(p * 0.10, 1.0)).rgb;
    col = mix(col, col * 0.65 + real_wad * 0.30, 0.50);
    col += iri * fres * (0.55 + 0.85 * halo * pulse);
    col += vec3(0.75, 0.82, 0.95) * spec_z * 1.40;
    col += theme_col * spec_s * (1.20 + 1.80 * halo * pulse);

    // Anneau capillaire luisant au pied de chaque cube flottant.
    vec2 lc = (fract(vec2(p.x / 3.8 + 0.5, p.y / 3.8 + 0.5)) - 0.5) * vec2(3.8, 3.8);
    float dc = max(abs(lc.x), abs(lc.y)) - 0.85;
    float rim = smoothstep(0.22, 0.0, abs(dc - 0.04));
    col += mix(vec3(0.35, 0.25, 0.14), theme_col, 0.5 + 0.5 * halo) * rim * (0.22 + 0.65 * spec_z);
    col += theme_col * halo * pulse * (0.55 + 0.45 * h0);
    // INSTABILITE DE ROSENSWEIG : 12 pics de ferrofluide sous le cube en levitation.
    float spikes = ferrofluid_spikes(p, u_selected_coords, u_time);
    col += mix(vec3(0.03, 0.035, 0.045), theme_col * 0.85, 0.45) * spikes * (1.2 + 2.0 * halo);
    return col * 0.55;
}

float tube_flicker(float t, float seed) {
    float p = t * (11.0 + seed * 3.1) + seed * 5.7;
    float w = sin(p) * cos(p * 2.13);
    if (seed > 1.5 && seed < 2.5) {
        return (w > 0.72) ? 0.35 : (0.93 + 0.07 * w);
    }
    return 0.96 + 0.04 * sin(t * 7.0 + seed * 2.0);
}

float natural_falloff(float dist, float radius) {
    float x = clamp(1.0 - (dist / radius), 0.0, 1.0);
    float smooth_x = x * x * (3.0 - 2.0 * x);
    return smooth_x / (1.0 + dist * dist * 0.22);
}

// Identite chromatique par rangee (16=Streaming, 17=WAD, 18=Medias, 19=HDMI, 20=Systeme).
vec3 row_theme_color(int row) {
    if (row == 0) return vec3(0.96, 0.22, 0.18); // Rubis — Streaming
    if (row == 1) return vec3(1.00, 0.48, 0.12); // Ambre — WAD/Gaming
    if (row == 2) return vec3(0.18, 0.88, 0.52); // Emeraude — Medias
    if (row == 3) return vec3(0.18, 0.72, 1.00); // Cyan — Entrees TV
    return vec3(0.95, 0.78, 0.36);               // Or — Systeme
}

// Identifiant de l'app sous le fragment, déduit de sa position dans la grille 5x4.
int grid_app_id() {
    int c = clamp(int(floor(v_world.x / 3.80 + 2.5)), 0, 4);
    int r = clamp(int(floor(v_world.z / 3.80 + 2.0)), 0, 3);
    return r * 5 + c;
}

// Couleur principale de l'application : teinte de rangée + variation par colonne.
vec3 app_accent_color(int app_id) {
    int row = app_id / 5;
    int col = app_id - row * 5;
    vec3 theme = row_theme_color(row);
    float t = float(col) / 4.0;
    vec3 shift = vec3(0.85 + 0.30 * t, 0.80 + 0.32 * (1.0 - t), 0.90 + 0.18 * t);

    return clamp(theme * shift, 0.0, 1.0);
}

// d < 0 = interieur du logo. brand_col = couleur officielle, layer_h = hauteur d'extrusion.
// Echantillonnage des VRAIES textures PBR + cel-shading manga (definition avant usage).
vec3 sample_real_pbr_cel(vec2 uv, float layer, vec3 light_dir, out vec3 out_n) {
    const float eps = 1.0 / 512.0;
    vec4 c0 = texture(u_hd_atlas, vec3(uv, layer));
    float hx = texture(u_hd_atlas, vec3(uv + vec2(eps, 0.0), layer)).a - c0.a;
    float hz = texture(u_hd_atlas, vec3(uv + vec2(0.0, eps), layer)).a - c0.a;
    out_n = normalize(vec3(-hx * 6.0, 1.0, -hz * 6.0));
    float ndotl = clamp(dot(out_n, normalize(light_dir)), 0.0, 1.0);
    float cel = (ndotl > 0.68) ? 1.25 : ((ndotl > 0.32) ? 0.85 : 0.42);
    return c0.rgb * cel;
}

float eval_official_logo_sdf(int app_id, vec2 p, out vec3 brand_col, out float layer_h) {
    brand_col = app_accent_color(app_id);
    layer_h = 1.0;
    float d = 1.0;

    if (app_id == 0) { // NETFLIX : 2 futts + ruban diagonal
        float dl = sd_box(p - vec2(-0.32, 0.0), vec2(0.11, 0.56));
        float dr = sd_box(p - vec2( 0.32, 0.0), vec2(0.11, 0.56));
        float dg = sd_segment(p, vec2(-0.32, -0.52), vec2(0.32, 0.52), 0.115);
        d = min(min(dl, dr), dg);
        brand_col = (dg <= min(dl, dr) + 0.02) ? vec3(0.96, 0.04, 0.08) : vec3(0.62, 0.02, 0.04);
        layer_h = (dg <= min(dl, dr) + 0.02) ? 1.35 : 0.85;
    } else if (app_id == 1) { // YOUTUBE : cartouche + triangle Play
        float pill = sd_box(p, vec2(0.62, 0.42)) - 0.12;
        float tri = max(abs(p.y) * 1.55 + p.x * 0.85 - 0.24, -p.x - 0.18);
        d = min(pill, tri);
        brand_col = (tri < 0.02) ? vec3(1.0) : vec3(1.0, 0.02, 0.02);
        layer_h = (tri < 0.02) ? 1.45 : 0.80;
    } else if (app_id == 2) { // PRIME : sourire + fleche + 'prime'
        vec2 sp = p - vec2(-0.04, 0.22);
        float smile = max(abs(sp.y - (0.38 * sp.x * sp.x - 0.10)) - 0.075, abs(sp.x) - 0.56);
        float arrow = sd_segment(p, vec2(0.36, 0.28), vec2(0.56, 0.16), 0.065);
        float p1 = sd_box(p - vec2(-0.36, -0.22), vec2(0.08, 0.22));
        float pv = min(sd_segment(p, vec2(0.10, -0.38), vec2(0.24, -0.08), 0.055),
                       sd_segment(p, vec2(0.38, -0.38), vec2(0.24, -0.08), 0.055));
        d = min(min(smile, arrow), min(p1, pv));
        bool top = (min(smile, arrow) <= d + 0.01);
        brand_col = top ? vec3(0.00, 0.76, 1.00) : vec3(0.95, 0.98, 1.00);
        layer_h = top ? 1.35 : 1.0;
    } else if (app_id == 3) { // DISNEY+ : arche + D + croix
        float arc = max(abs(length(p - vec2(-0.05, 0.28)) - 0.68) - 0.045, p.y - 0.22);
        float d1 = sd_box(p - vec2(-0.26, 0.06), vec2(0.075, 0.34));
        float d2 = max(abs(length(p - vec2(-0.22, 0.06)) - 0.28) - 0.07, -(p.x + 0.22));
        float plus = min(sd_box(p - vec2(0.42, 0.02), vec2(0.18, 0.055)),
                         sd_box(p - vec2(0.42, 0.02), vec2(0.055, 0.18)));
        d = min(min(arc, plus), min(d1, d2));
        brand_col = (arc <= d + 0.01 || plus <= d + 0.01) ? vec3(0.45, 0.88, 1.00) : vec3(0.12, 0.48, 0.98);
        layer_h = (plus <= d + 0.01) ? 1.40 : 1.05;
    } else if (app_id == 4) { // TV PLUS : chevron dore
        d = min(sd_segment(p, vec2(-0.26, -0.48), vec2(0.28, 0.0), 0.13),
                sd_segment(p, vec2(-0.26,  0.48), vec2(0.28, 0.0), 0.13));
        brand_col = vec3(0.98, 0.68, 0.04);
        layer_h = 1.30;
    } else if (app_id >= 5 && app_id <= 9) { // DOOM I/II/ATTACK/BLACKTWR/BLOODSEA — vrai lettrage D-O-O-M
        float tw = 0.62 - p.y * 0.14;
        // D : montant + demi-cercle cote droit
        float d_D = min(
            sd_box(p - vec2(-0.47, 0.0), vec2(0.048, 0.29)),
            max(abs(length(p - vec2(-0.32, 0.0)) - 0.155) - 0.048, -p.x - 0.32));
        // O et O : deux anneaux
        float d_O1 = abs(length(p - vec2(-0.10, 0.0)) - 0.145) - 0.048;
        float d_O2 = abs(length(p - vec2( 0.13, 0.0)) - 0.145) - 0.048;
        // M : deux montants + V central
        float d_M = min(
            min(sd_box(p - vec2(0.35, 0.0), vec2(0.042, 0.29)),
                sd_box(p - vec2(0.55, 0.0), vec2(0.042, 0.29))),
            min(sd_segment(p, vec2(0.35, 0.27), vec2(0.45, -0.04), 0.042),
                sd_segment(p, vec2(0.45, -0.04), vec2(0.55, 0.27), 0.042)));
        float letters = min(min(d_D, d_O1), min(d_O2, d_M));
        d = max(letters, abs(p.x) - tw);
        brand_col = (p.y < -0.02)
            ? mix(vec3(0.45, 0.62, 0.85), vec3(0.85, 0.92, 1.00), clamp(-p.y * 2.2, 0.0, 1.0))
            : mix(vec3(1.00, 0.78, 0.15), vec3(0.92, 0.18, 0.04), clamp(p.y * 2.2, 0.0, 1.0));
        layer_h = 1.40;
    } else if (app_id == 10) { // VLC : cone orange + bandes blanches
        float cw = 0.14 + (p.y + 0.48) * 0.34;
        float cone = max(abs(p.x) - cw, abs(p.y + 0.04) - 0.44);
        float base = sd_box(p - vec2(0.0, 0.46), vec2(0.52, 0.08));
        d = min(cone, base);
        bool white = (abs(p.y + 0.16) < 0.08 || abs(p.y - 0.14) < 0.08) && cone < 0.02;
        brand_col = white ? vec3(0.98) : vec3(1.00, 0.46, 0.02);
        layer_h = white ? 1.38 : 1.15;
    } else if (app_id == 11) { // KODI : losange fendu
        vec2 rp = vec2(p.x + p.y, p.x - p.y) * 0.7071;
        float dia = sd_box(rp, vec2(0.46, 0.46)) - 0.04;
        float split = min(abs(p.x) - 0.045, abs(p.y) - 0.045);
        d = max(dia, -split);
        brand_col = vec3(0.09, 0.70, 0.92);
        layer_h = 1.30;
    } else if (app_id == 12) { // PARTAGE : pignon + bielle (Steam Link)
        float big = abs(length(p - vec2(0.24, -0.20)) - 0.24) - 0.075;
        float rod = sd_segment(p, vec2(0.24, -0.20), vec2(-0.26, 0.24), 0.085);
        float sml = length(p - vec2(-0.26, 0.24)) - 0.18;
        d = min(min(big, rod), sml);
        brand_col = vec3(0.22, 0.68, 0.98);
        layer_h = 1.30;
    } else if (app_id == 9) { // FICHIERS : dossier + 3 barres
        float folder = sd_box(p - vec2(0.0, -0.08), vec2(0.54, 0.34));
        float tab = sd_box(p - vec2(-0.24, 0.30), vec2(0.22, 0.10));
        float bars = 1.0;
        for (int k = 0; k < 3; k++) {
            bars = min(bars, sd_box(p - vec2(0.0, float(k) * 0.16 - 0.16), vec2(0.34, 0.035)));
        }
        d = min(min(folder, tab), bars);
        brand_col = vec3(0.95, 0.78, 0.36);
    } else if (app_id == 14) { // COFFRE : anneau + noyau + axes
        d = min(min(abs(length(p) - 0.44) - 0.075, length(p) - 0.20),
                min(sd_box(p, vec2(0.58, 0.055)), sd_box(p, vec2(0.055, 0.58))));
        layer_h = (length(p) - 0.20 <= d + 0.01) ? 1.40 : 1.15;
    } else if (app_id == 15 || app_id == 10) { // HDMI 1 / 2
        float trap = max(abs(p.x) - (0.60 - p.y * 0.25), abs(p.y) - 0.30);
        float shell = abs(trap) - 0.065;
        float rail = sd_box(p, vec2(0.36, 0.055));
        float num = 1.0;
        int n = (app_id == 15) ? 1 : 2;
        for (int k = 0; k < 2; k++) {
            if (k < n) {
                float ox = (float(k) - float(n - 1) * 0.5) * 0.18;
                num = min(num, sd_box(p - vec2(ox, -0.50), vec2(0.045, 0.11)));
            }
        }
        d = min(min(shell, rail), num);
        brand_col = (rail <= d + 0.01 || num <= d + 0.01) ? vec3(1.00, 0.84, 0.28) : vec3(0.16, 0.76, 1.00);
        layer_h = 1.35;
    } else if (app_id == 11) { // TNT : antenne parabolique
        float dish = abs(length(p - vec2(0.0, 0.12)) - 0.52) - 0.06;
        float mast = sd_box(p - vec2(0.0, -0.32), vec2(0.045, 0.24));
        float feed = sd_box(p - vec2(0.0, -0.10), vec2(0.10, 0.045));
        d = min(min(dish, mast), feed);
        brand_col = vec3(0.18, 0.72, 1.00);
        layer_h = 1.25;
    } else if (app_id == 12) { // PARAMETRES : engrenage 8 dents
        float ring = abs(length(p) - 0.38) - 0.11;
        float teeth = 1.0;
        for (int k = 0; k < 8; k++) {
            float a = float(k) * 0.7854;
            teeth = min(teeth, sd_box(vec2(p.x * cos(a) + p.y * sin(a), -p.x * sin(a) + p.y * cos(a)) - vec2(0.0, 0.46), vec2(0.09, 0.10)));
        }
        d = min(ring, teeth);
        brand_col = vec3(0.72, 0.78, 0.86);
    } else { // GAIA : oeil/global
        float globe = length(p) - 0.54;
        float meridian = abs(sin(atan(p.y, p.x) * 3.0)) - 0.10;
        float iris = length(p) - 0.20;
        d = min(globe, max(meridian * 0.54, iris));
        brand_col = vec3(0.95, 0.78, 0.36);
        layer_h = 1.35;
    }
    return d;
}

// Ombre portee + parallaxe + chanfrein 3D + PBR (adapte du document officiel, grille 5x4)
vec3 render_official_logo_25d(int app_id, vec2 uv, float halo, float mesh_top) {
    int row = app_id / 5;
    vec3 accent = app_accent_color(app_id);

    // Fond de stèle : marbre sombre + cadre cuivre respire avec la sélection.
    vec3 base_plate = texture(u_hd_atlas, vec3(uv * 0.5 + 0.5, 6.0)).rgb * 0.95;
    base_plate += accent * 0.06;
    float box_d = max(abs(uv.x), abs(uv.y));
    float bevel_frame = smoothstep(0.96, 0.88, box_d) - smoothstep(0.86, 0.78, box_d);
    base_plate += accent * bevel_frame * (0.55 + 0.55 * halo);

    // Ombre portée 2.5D dense, légèrement floutée (deux échantillons) sur la stèle.
    vec3 dc; float dh;
    float d_shadow = eval_official_logo_sdf(app_id, uv - vec2(-0.11, 0.14), dc, dh);
    float d_shadow2 = eval_official_logo_sdf(app_id, uv - vec2(-0.05, 0.07), dc, dh);
    float shadow = max(smoothstep(0.09, -0.05, d_shadow), 0.55 * smoothstep(0.06, -0.03, d_shadow2));
    base_plate *= (1.0 - 0.82 * shadow);

    // Parallaxe renforcée : le relief se déplace avec le point de vue.
    vec3 vdir = normalize(vec3(u_selected_coords.x - v_world.x, 15.0, u_selected_coords.y - v_world.z) - v_world);
    vec2 p = uv - vdir.xz * (0.10 + 0.06 * mesh_top);

    vec3 brand_col; float layer_h;
    float d0 = eval_official_logo_sdf(app_id, p, brand_col, layer_h);
    if (d0 < 0.075) {
        // Flanc d'extrusion : l'anneau externe simule l'épaisseur du logo hors de la dalle.
        float side = smoothstep(0.075, 0.015, d0) * step(0.012, d0);
        base_plate *= (1.0 - 0.55 * side);
        base_plate += brand_col * side * 0.18;

        const float eps = 0.018;
        vec3 cx; float hx;
        float dx = eval_official_logo_sdf(app_id, p + vec2(eps, 0.0), cx, hx) - d0;
        float dz = eval_official_logo_sdf(app_id, p + vec2(0.0, eps), cx, hx) - d0;
        float profile = smoothstep(0.05, -0.12, d0) * layer_h;
        vec3 n = normalize(vec3(-dx * 30.0, 1.0, -dz * 30.0));
        vec3 l = normalize(vec3(0.45, 1.15, -0.55));
        vec3 h = normalize(l + vec3(0.0, 1.0, 0.0));
        float diff = max(dot(n, l), 0.28);
        float spec = pow(max(dot(n, h), 0.0), 56.0);
        float rim = smoothstep(-0.10, 0.01, d0) * smoothstep(0.055, -0.01, d0);
        vec3 lit = brand_col * (0.72 + 0.78 * diff * profile);
        lit += vec3(1.0, 0.95, 0.85) * spec * 0.95;
        lit += mix(brand_col, vec3(1.0, 0.88, 0.55), 0.5) * rim * 0.75;
        // Chatoyance conservée mais atténuée pour ne pas noyer le relief.
        float tw = texture(u_hd_atlas, vec3(fract(uv * 0.85 + floor(u_time * 4.0) * 0.03), 7.0)).r;
        lit += smoothstep(0.92, 1.0, tw) * 0.40;
        float aa = smoothstep(0.055, 0.005, d0);
        return mix(base_plate, lit * (1.18 + 0.42 * halo), aa);
    }
    return base_plate;
}

// --- Vrais logos vectoriels SDF : app_id 0..19 (row*5+col), uv dans [-1,1] ---
vec3 draw_cube_logo_sdf(int app_id, vec2 uv, float halo, float top_relief) {
    int row = app_id / 5;
    int col = app_id - row * 5;
    vec3 accent = row_theme_color(row);
    vec3 bg = mix(vec3(0.035, 0.028, 0.022), accent * 0.20, halo);
    float box_d = max(abs(uv.x), abs(uv.y));
    float border = smoothstep(0.95, 0.88, box_d) - smoothstep(0.84, 0.76, box_d);
    float glyph = 0.0;
    vec3 glyph_col = accent;
    if (col == 0) {
        if (row == 0) { // NETFLIX : N rubis
            glyph_col = vec3(0.95, 0.08, 0.10);
            float l = step(abs(uv.x + 0.34), 0.13) * step(abs(uv.y), 0.58);
            float r = step(abs(uv.x - 0.34), 0.13) * step(abs(uv.y), 0.58);
            float d = step(abs(uv.x - uv.y * 0.60), 0.13) * step(abs(uv.y), 0.58);
            glyph = clamp(l + r + d, 0.0, 1.0);
        } else if (row == 1) { // DOOM : visiere + anneau
            glyph_col = vec3(1.0, 0.38, 0.08);
            float ring = smoothstep(0.10, 0.02, abs(length(uv) - 0.52));
            float visor = step(abs(uv.y + 0.06), 0.15) * step(abs(uv.x), 0.44);
            float horns = step(abs(abs(uv.x) - 0.36), 0.10) * step(abs(uv.y - 0.18), 0.26);
            glyph = clamp(ring + visor + horns, 0.0, 1.0);
        } else if (row == 2) { // SPOTIFY : 3 ondes
            glyph_col = vec3(0.12, 0.88, 0.42);
            float w1 = smoothstep(0.08, 0.02, abs(uv.y + 0.24 - 0.25 * uv.x * uv.x)) * step(abs(uv.x), 0.48);
            float w2 = smoothstep(0.08, 0.02, abs(uv.y - 0.25 * uv.x * uv.x)) * step(abs(uv.x), 0.40);
            float w3 = smoothstep(0.08, 0.02, abs(uv.y - 0.24 - 0.25 * uv.x * uv.x)) * step(abs(uv.x), 0.30);
            glyph = clamp(w1 + w2 + w3, 0.0, 1.0);
        } else { // HDMI / FICHIERS : connecteur
            float trap = step(abs(uv.x), 0.54 - uv.y * 0.22) * step(abs(uv.y), 0.34);
            float pins = step(abs(uv.y), 0.07) * step(abs(uv.x), 0.36);
            glyph = clamp(trap - pins * 0.7, 0.0, 1.0);
        }
    } else if (col == 1) {
        if (row == 2) { // VLC : cone
            glyph_col = vec3(1.0, 0.48, 0.05);
            float cone = step(abs(uv.x), (0.48 + uv.y * 0.45) * 0.72) * step(abs(uv.y), 0.56);
            float base_c = step(abs(uv.y - 0.50), 0.09) * step(abs(uv.x), 0.54);
            glyph = clamp(cone + base_c, 0.0, 1.0);
        } else { // Triangle Play
            glyph = step(-0.36, uv.x) * step(uv.x, 0.48) * step(abs(uv.y), (0.48 - uv.x) * 0.70);
        }
    } else if (col == 2) {
        if (row == 0) { // PRIME : sourire
            glyph_col = vec3(0.08, 0.72, 0.98);
            float smile = smoothstep(0.11, 0.03, abs(uv.y - 0.18 + 0.42 * uv.x * uv.x)) * step(abs(uv.x), 0.56);
            float p_bar = step(abs(uv.x + 0.22), 0.10) * step(abs(uv.y + 0.16), 0.26);
            glyph = clamp(smile + p_bar, 0.0, 1.0);
        } else { // Croix
            glyph = clamp(step(abs(uv.y), 0.16) * step(abs(uv.x), 0.58) +
                          step(abs(uv.x), 0.16) * step(abs(uv.y), 0.58), 0.0, 1.0);
        }
    } else if (col == 3) { // Arche + etoile
        float arc = smoothstep(0.10, 0.02, abs(length(uv - vec2(0.0, 0.18)) - 0.54)) * step(uv.y, 0.18);
        float ph = step(abs(uv.y - 0.12), 0.07) * step(abs(uv.x), 0.36);
        float pv = step(abs(uv.x), 0.07) * step(abs(uv.y - 0.12), 0.36);
        glyph = clamp(arc + ph + pv, 0.0, 1.0);
    } else if (col == 4) {
        if (row == 3) { // XBOX : sphere + X
            float sph = smoothstep(0.58, 0.52, length(uv));
            float x_cut = smoothstep(0.12, 0.03, min(abs(uv.x - uv.y), abs(uv.x + uv.y)));
            glyph = sph * x_cut;
        } else { // Chevron
            glyph = smoothstep(0.15, 0.04, abs((uv.x - 0.12) + abs(uv.y) * 0.85)) * step(abs(uv.y), 0.56);
        }
    } else if (col == 5) { // Anneau + noyau
        glyph = clamp(smoothstep(0.10, 0.02, abs(length(uv) - 0.48)) +
                      smoothstep(0.24, 0.16, length(uv)), 0.0, 1.0);
    } else if (col == 6) { // 3 barres egaliseur
        glyph = clamp(step(abs(uv.x + 0.36), 0.12) * step(abs(uv.y), 0.46) +
                      step(abs(uv.x), 0.12) * step(abs(uv.y), 0.60) +
                      step(abs(uv.x - 0.36), 0.12) * step(abs(uv.y), 0.38), 0.0, 1.0);
    } else { // Croissant / cible
        float outer_c = smoothstep(0.54, 0.46, length(uv));
        float inner_c = smoothstep(0.40, 0.34, length(uv - vec2(0.18, -0.10)));
        glyph = clamp(outer_c - inner_c * 0.85, 0.0, 1.0);
    }
    // Scintillement propre a chaque glyphe + cadre qui respire (anime, palette or/cuivre).
    float tw = texture(u_hd_atlas, vec3(fract(uv * 0.85 + floor(u_time * 4.0) * 0.03), 7.0)).r;
    float sparkle = smoothstep(0.90, 1.0, tw) * glyph;
    vec3 col_out = bg + accent * border * (0.80 + 0.65 * halo + 0.18 * sin(u_time * 2.2));
    vec3 bright = mix(glyph_col, vec3(1.0, 0.96, 0.86), 0.35 * top_relief + 0.25 * halo);
    bright += vec3(1.0, 0.92, 0.62) * sparkle * 0.45;
    return mix(col_out, bright * (1.34 + 0.50 * halo), glyph);
}

void main() {
    vec3 base = vec3(0.0);
    bool emissive = false;
    float dist_sel = length(v_world.xz - u_selected_coords);
    float halo = smoothstep(2.15, 0.22, dist_sel);
    float pulse = 0.88 + 0.12 * sin(u_time * 5.0);
    vec3 theme_col = row_theme_color(int(u_grid_cursor.y + 0.5));
    vec3 light_dir = normalize(vec3(u_selected_coords.x - v_world.x, 4.5, u_selected_coords.y - v_world.z));

if (v_surface < 30.5) {
        // MAT_GRID_FLOOR (30) : CHENE SCULPTE en relief — texture procedurelle, 0 octet.
        // Meme veinage que le chateau (mat 4) : ondes longitudinales + bruit noise2.
        // MARE D'HUILE NOIRE VISQUEUSE (ferrofluide irisé) — 1 seul draw call, 0 discard.
        base = render_viscous_oil_sea(v_world.xz, theme_col, halo, pulse);
    } else if (v_surface < 31.5) {
        // MAT_GLASS (31) : VRAIE texture PBR Ice003 (couche 5) + reflet de l'app.
        vec3 acol = app_accent_color(grid_app_id());
        vec3 n_glass;
        vec3 ice = sample_real_pbr_cel(v_world.xz * 0.75 + v_world.y * 0.25, 5.0, light_dir, n_glass);
        vec3 vdir = normalize(vec3(0.0, 13.0, 0.0) - v_world);
        vec3 nrm = normalize(cross(dFdx(v_world), dFdy(v_world)));
        float fres = pow(1.0 - max(dot(nrm, vdir), 0.0), 3.0);
        bool hover = length(v_world.xz - u_selected_coords) < 2.70;
        base = ice * (0.85 + 0.40 * fres) + acol * (hover ? 0.42 : 0.10);
        float wet = smoothstep(0.30, 0.02, v_world.y);
        base *= (1.0 - 0.55 * wet);
    } else if (v_surface < 32.5) {
        // MAT_EDGE (32) : VRAIE texture PBR Metal032 (couche 3) en cel-shading.
        vec3 n_metal;
        vec3 metal = sample_real_pbr_cel(vec2(v_world.x + v_world.z, v_world.y) * 0.70, 3.0, light_dir, n_metal);
        float coat = smoothstep(0.28, 0.02, v_world.y);
        base = metal * vec3(1.15, 0.80, 0.42) * (1.0 - 0.60 * coat);
    } else if (v_surface < 33.5) {
        // MAT_LOGO_BASE (33) : VRAIE texture PBR Rock035 (couche 2) + teinte d'app.
        vec3 n_rock;
        vec3 rock = sample_real_pbr_cel(v_world.xz * 0.85, 2.0, light_dir, n_rock);
        vec3 acol = app_accent_color(grid_app_id());
        base = mix(rock * 0.85, rock * 0.65 + acol * 0.35, 0.55);
    } else if (v_surface >= 99.5) {
        // Dalle porte-logo : 100+i -> vrai logo vectoriel de l'app.
        int app_id = clamp(int(floor(v_surface + 0.5)) - 100, 0, 19);
        int c_col = app_id - (app_id / 5) * 5;
        int c_row = app_id / 5;
        vec2 center_xz = vec2((float(c_col) - 2.0) * 3.80, (float(c_row) - 1.5) * 3.80);
        vec2 uv = clamp((v_world.xz - center_xz) / 0.65, -1.0, 1.0);
        float top_relief = (v_world.y > 1.10) ? 1.0 : 0.0;
        base = render_official_logo_25d(app_id, uv, halo, top_relief);
        emissive = true;
    } else {
        int app_id = int(floor(v_surface + 0.5));
        // Identité chromatique par RANGEE (16=Streaming, 17=WAD, 18=Medias, 19=HDMI, 20=Systeme).
        int app_row = clamp(app_id - 16, 0, 4);
        vec3 app_col = vec3(0.95, 0.78, 0.36);
        if (app_row == 0) app_col = vec3(0.96, 0.22, 0.18);      // Rubis — Streaming
        else if (app_row == 1) app_col = vec3(1.00, 0.48, 0.12); // Ambre fusion — WAD/Gaming
        else if (app_row == 2) app_col = vec3(0.18, 0.88, 0.52); // Emeraude — Medias
        else if (app_row == 3) app_col = vec3(0.18, 0.72, 1.00); // Cyan — Entrees TV

        float d_center = length(vec2(v_world.y - 1.15, 0.0));
        float glow = 0.82 + 0.18 * sin(u_time * 4.5 + float(app_id));
        if (u_focused_door.z > 0.5 && length(v_world.xz - u_focused_door.xy) < 0.28) {
            glow = 1.35 + 0.25 * sin(u_time * 9.0);
        }
        base = app_col * glow * (1.0 - d_center * 0.8);
        emissive = true;
    }

    if (!emissive) {
        vec3 light_sum = vec3(0.06, 0.055, 0.05);

        // Éclairage dédié au damier (zone centrale Y<6, |Z|<16) : lumière zénithale cuivrée.
        // Ne touche PAS l'hôtel (couloir Z>5 et salles Z<-20).
        if (v_world.y < 6.0 && abs(v_world.z) < 16.0 && abs(v_world.x) < 16.0) {
            vec3 key_pos = vec3(2.0, 9.0, 3.0);
            vec3 kd = key_pos - v_world;
            float kdist = length(kd);
            vec3 kn = kd / max(kdist, 0.001);
            float kdiff = max(kn.y, 0.25);
            light_sum += vec3(1.05, 0.86, 0.55) * (kdiff / (1.0 + kdist * 0.035 + kdist * kdist * 0.006));
            // Second projecteur froid pour contraste manga.
            vec3 fill_pos = vec3(-5.0, 7.0, -4.0);
            vec3 fd = fill_pos - v_world;
            float fdist = length(fd);
            light_sum += vec3(0.35, 0.48, 0.72) * (0.55 / (1.0 + fdist * 0.06 + fdist * fdist * 0.01));
        }

        if (abs(v_world.x) <= 1.36 && v_world.z > -14.2) {
            for (int i = 0; i < 4; i++) {
                float nz = 2.5 - float(i) * 4.5;
                vec3 npos = vec3(0.0, 3.08, nz);
                float d = length(v_world - npos);
                float flick = tube_flicker(u_time, float(i));
                vec3 neon_tint = (i == 1) ? vec3(0.82, 0.94, 0.88) :
                                 (i == 2) ? vec3(0.92, 0.95, 0.86) : vec3(0.86, 0.93, 0.94);
                light_sum += neon_tint * natural_falloff(d, 5.2) * 1.45 * flick;
            }
            float d_elev = length(v_world - vec3(0.0, 2.35, 5.9));
            light_sum += vec3(1.0, 0.62, 0.24) * natural_falloff(d_elev, 4.2) * 1.75;
        }

        if (v_world.x < -1.25 && v_world.z > -11.0 && v_world.z < 4.0) {
            if (v_world.z > -1.0) {
                float d = length(v_world - vec3(-2.90, 2.35, 1.50));
                light_sum += vec3(1.0, 0.74, 0.36) * natural_falloff(d, 4.0) * 1.85;
            } else if (v_world.z > -6.0) {
                float d = length(v_world - vec3(-2.90, 2.35, -3.50));
                light_sum += vec3(1.0, 0.68, 0.28) * natural_falloff(d, 3.8) * 1.75;
            } else {
                float d = length(v_world - vec3(-2.90, 2.35, -8.50));
                light_sum += vec3(0.68, 0.94, 0.84) * natural_falloff(d, 3.9) * 1.80;
            }
        } else if (v_world.x > 1.25 && v_world.z > -11.0 && v_world.z < 4.0) {
            if (v_world.z > -1.0) {
                float d = length(v_world - vec3(2.90, 2.35, 1.50));
                light_sum += vec3(1.0, 0.70, 0.34) * natural_falloff(d, 4.0) * 1.80;
            } else if (v_world.z > -6.0) {
                float d = length(v_world - vec3(2.90, 2.35, -3.50));
                light_sum += vec3(0.95, 0.76, 0.42) * natural_falloff(d, 3.8) * 1.90;
            } else {
                float d = length(v_world - vec3(2.90, 2.35, -8.50));
                light_sum += vec3(0.94, 0.92, 0.84) * natural_falloff(d, 4.0) * 1.85;
            }
        }

        if (v_world.z <= -13.6) {
            float d_l1 = length(v_world - vec3(-2.30, 2.85, -16.50));
            float f1 = 0.94 + 0.06 * sin(u_time * 12.0);
            light_sum += vec3(1.0, 0.78, 0.40) * natural_falloff(d_l1, 6.8) * 2.35 * f1;

            float d_l2 = length(v_world - vec3(2.30, 2.85, -16.50));
            float f2 = 0.94 + 0.06 * cos(u_time * 10.5);
            light_sum += vec3(1.0, 0.75, 0.36) * natural_falloff(d_l2, 6.8) * 2.35 * f2;

            float d_win = abs(v_world.z - (-18.9));
            light_sum += vec3(0.16, 0.24, 0.36) * natural_falloff(d_win, 4.5) * 0.85;

            // Braises vivantes de la cheminée monumentale (fond du banquet).
            if (v_world.z < -17.0 && v_world.y < 1.20 && abs(v_world.x) < 1.40) {
                float ember = sin(u_time * 9.5 + v_world.x * 4.0) * 0.20
                            + sin(u_time * 19.0 + v_world.y * 6.0) * 0.15 + 0.65;
                light_sum += vec3(1.0, 0.42, 0.05) * ember * 0.80;
            }
        }

        base *= light_sum;
    }

    vec2 screen_uv = gl_FragCoord.xy / max(u_resolution, vec2(1.0));
    vec2 centered = screen_uv - 0.5;
    float vignette = clamp(1.0 - dot(centered, centered) * 1.05, 0.36, 1.0);
    // Grain tire de la VRAIE texture (couche 0 = moquette Hicks) au lieu du hash CPU.
    float grain = (texture(u_hd_atlas, vec3(fract(gl_FragCoord.xy / 512.0), 0.0)).r - 0.5) * 0.055;

    vec3 manga_col = clamp((base + grain) * vignette, 0.0, 1.0);

    // --- MANGA ANIME : trait G-Pen franc + cel 4 bandes + trame screentone ---
    vec3 nrm = normalize(cross(dFdx(v_world), dFdy(v_world)));
    float edge = length(fwidth(nrm)) * 0.80 + length(fwidth(v_world)) * 0.14;
    float ink = smoothstep(0.10, 0.42, edge);
    float luma = dot(manga_col, vec3(0.299, 0.587, 0.114));
    // Trame screentone : points reguliers (pas du dither CRT).
    vec2 tone_uv = gl_FragCoord.xy / 5.0;
    float dots = smoothstep(0.36, 0.14, length(fract(tone_uv) - 0.5));

    bool is_oil = (v_surface > 29.5 && v_surface < 30.5);
    vec3 shaded;
    if (is_oil) {
        // Huile : l'irisation petrole reste intacte, simple lavis manga leger.
        shaded = manga_col * (1.0 - dots * 0.10);
        shaded += vec3(0.020, 0.014, 0.030) * dots * (1.0 - luma);
    } else {
        // Cel-shading 4 bandes anime + saturation poussee.
        float cel = (luma > 0.75) ? 1.25 : ((luma > 0.50) ? 1.00 : ((luma > 0.25) ? 0.72 : 0.45));
        vec3 flat_col = mix(vec3(luma), manga_col, 1.35) * cel;
        vec2 hu = v_world.xz * 6.0 + v_world.y * 2.0;
        float aa = 0.05 + fwidth((hu.x + hu.y) * 6.283) * 0.5;
        float h1 = smoothstep(-aa, aa, sin((hu.x + hu.y) * 6.283));
        float hatch = (luma < 0.40) ? (1.0 - h1) * 0.30 : 0.0;
        vec3 vdir = normalize(vec3(0.0, 2.0, 4.0) - v_world);
        float rim = smoothstep(0.55, 0.88, 1.0 - abs(dot(nrm, vdir)));
        shaded = flat_col + rim * vec3(0.45, 0.30, 0.12);
        // Encre noire franche sur contours + hachures + trame.
        shaded = mix(shaded, vec3(0.015, 0.012, 0.020), clamp(ink + hatch + dots * 0.10, 0.0, 1.0));
    }
    float ang = atan(centered.y, centered.x);
    float sumi = smoothstep(0.45, 0.72 + 0.03 * sin(ang * 24.0), length(centered));
    vec3 final_col = clamp(mix(shaded, vec3(0.030, 0.020, 0.040), sumi * 0.35), 0.0, 1.0);

    // ONOMATOPEE MANGA ゴゴゴ : emergent de l'huile autour du cube actif (lignes 0/1).
    if (is_oil && halo > 0.30) {
        vec2 gp = (v_world.xz - u_selected_coords) * vec2(1.25, 1.25);
        float tremble = sin(u_time * 48.0) * 0.018;
        float dg = sd_manga_gogogo(gp + vec2(tremble, -tremble) - vec2(0.0, 1.05));
        float gmask = smoothstep(0.022, 0.004, dg);
        vec3 gcol = mix(vec3(0.01), theme_col, smoothstep(0.012, 0.0, abs(dg)));
        final_col = mix(final_col, gcol, gmask * 0.95);
    }

    // IMPACT FRAME + SLASH CUT sur deplacements rapides du curseur.
    final_col = apply_anime_impact_slash(final_col, screen_uv, u_cursor_vel, theme_col);
    frag_color = vec4(clamp(final_col, 0.0, 1.0), 1.0);

    // --- HUD DAMIER 8x5 : bandeau de position colonne (0 allocation, 0 draw call) ---
    {
        vec2 hud_uv = gl_FragCoord.xy / max(u_resolution, vec2(1.0));
        if (hud_uv.y > 0.935 && hud_uv.y < 0.985 && abs(hud_uv.x - 0.5) < 0.20) {
            float slot_x = (hud_uv.x - 0.32) / 0.36 * 5.0;
            int slot = int(floor(slot_x));
            float cell = fract(slot_x);
            if (slot >= 0 && slot < 5 && cell > 0.12 && cell < 0.88) {
                int rw = int(u_grid_cursor.y + 0.5);
                vec3 th = vec3(0.95, 0.78, 0.36);
                if (rw == 0) th = vec3(0.96, 0.22, 0.18);
                else if (rw == 1) th = vec3(1.00, 0.48, 0.12);
                else if (rw == 2) th = vec3(0.18, 0.88, 0.52);
                else if (rw == 3) th = vec3(0.18, 0.72, 1.00);
                bool cur = (slot == int(u_grid_cursor.x + 0.5));
                frag_color.rgb = mix(frag_color.rgb, th * (cur ? 1.15 : 0.30), cur ? 0.92 : 0.55);
            }
        }
    }

    // --- ESTAMPE KURENAI-E (transition 450 ms au clic) ---
    // u_slash : 0.0 au repos, 0.0001..1.0 pendant la transition.
    if (u_slash > 0.0) {
        // Estampe rouge sang / or / encre noire, derivee de la luminosite de base.
        float luma0 = dot(base, vec3(0.299, 0.587, 0.114));
        vec3 kurenai_bg = mix(vec3(0.72, 0.03, 0.06), vec3(1.0, 0.82, 0.22), smoothstep(0.30, 0.72, luma0));
        vec3 kurenai = clamp(kurenai_bg * (0.85 + 0.15 * vignette), 0.0, 1.0);
        // Coup de pinceau diagonal qui balaie l'ecran de gauche a droite.
        float diag = (screen_uv.x * 0.75 + screen_uv.y * 0.65) - (u_slash * 1.8 - 0.35);
        float brush_noise = sin(screen_uv.x * 42.0 - screen_uv.y * 35.0) * 0.04;
        float slash_core = smoothstep(0.16 + brush_noise, 0.02, abs(diag));
        float slash_wake = smoothstep(-0.04, 0.22, -diag); // zone deja balayee
        vec3 estamped = mix(frag_color.rgb, kurenai, clamp(slash_wake + u_slash * 0.55, 0.0, 1.0));
        estamped = mix(estamped, vec3(1.0, 0.94, 0.68), slash_core); // trait d'or du pinceau
        frag_color = vec4(clamp(estamped, 0.0, 1.0), 1.0);
    }

    // --- CHATOYANCE CUIVRE (0 allocation, 0 draw call) ---
    // Reflet balayant + scintillements + irisation or/ambre : uniquement sur les zones deja lumineuses.
    // Insere en fin de chaine pour respecter manga, HUD et estampe ; exclus pendant le clic.
    if (u_slash < 0.5 && screen_uv.y < 0.93 && !is_oil) {
        float lum0 = dot(frag_color.rgb, vec3(0.299, 0.587, 0.114));
        float sweep = fract(u_time * 0.11);
        float band = abs((screen_uv.x * 0.72 + screen_uv.y * 0.28) - sweep);
        float sheen = smoothstep(0.17, 0.0, band) * smoothstep(0.18, 0.52, lum0);
        float irid = 0.5 + 0.5 * sin(u_time * 1.3 + screen_uv.x * 9.0 + screen_uv.y * 5.0);
        vec3 shimmer = mix(vec3(1.00, 0.84, 0.40), vec3(1.00, 0.47, 0.16), irid);
        frag_color.rgb += shimmer * sheen * 0.12;

        // Etincelles : cellules de 7 px, eclair bref et anime.
        vec2 sc = floor(gl_FragCoord.xy / 7.0);
        float sp = texture(u_hd_atlas, vec3(fract(sc / 64.0 + floor(u_time * 3.0) * 0.017), 7.0)).r;
        float spark = smoothstep(0.965, 1.0, sp) * smoothstep(0.26, 0.60, lum0);
        frag_color.rgb += vec3(1.0, 0.91, 0.64) * spark * 0.22;

        // Bloom dore leger sur les points les plus lumineux (logos et reflets).
        float bloom = smoothstep(0.72, 1.0, lum0) * 0.06;
        frag_color.rgb += vec3(1.0, 0.79, 0.36) * bloom;

        // Rechauffe legerement le cube selectionne.
        frag_color.rgb = mix(frag_color.rgb, frag_color.rgb * vec3(1.06, 1.02, 0.96), halo * 0.25);
        frag_color.rgb = clamp(frag_color.rgb, 0.0, 1.0);
    }

    // Onde de choc : anneau dore qui se propage depuis l'impact.
    if (u_shock > 0.0001) {
        float sd = length(v_world.xz - u_shock_pos);
        float ring = exp(-pow((sd - u_shock * 11.0) * 1.9, 2.0)) * exp(-u_shock * 1.8);
        frag_color.rgb += vec3(1.0, 0.84, 0.42) * ring * 0.175;
        frag_color.rgb = clamp(frag_color.rgb, 0.0, 1.0);
    }
}
"#;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("GAIA"),
    );
    // Panic hook FIRST apres le logger : sans ca, un panic dans init_gl sort
    // silencieusement le thread Rust -> ANativeActivity_finish ->
    // wm_finish_activity(app-request) et le launcher reprend (ecran gris).
    std::panic::set_hook(Box::new(|info| {
        log::error!("GAIA PANIC FFI: {}", info);
    }));
    log::info!("GAIA-HOTEL : Demarrage du Couloir de l'Hotel Lugubre (EGL/PowerVR protege)");

    // Verrouillage d'affinité CPU : rendu sur cœur 2, audio sur cœur 3.
    if let Some(cores) = affinity::CpuAffinity::allowed_cores() {
        log::info!("GAIA-AFFINITY cœurs autorisés par le noyau : {}", cores);
    }
    affinity::CpuAffinity::pin_render_and_audio();

    // Serveur second écran (smartphone) sur :8080 — thread dédié, non bloquant.
    std::thread::Builder::new()
        .name("gaia-second-screen".into())
        .spawn(|| { let _ = crate::second_screen::start(); })
        .ok();

    let audio = HotelAudioEngine::start();

    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .expect("EventLoop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let grid_init = AppGridState::default();
    let (cx0, cz0) = grid_init.current_world_coords();
    let mut a = GaiaApp {
        state: None,
        window: None,
        input: InputState::default(),
        physics: PlayerMotionPhysics::new(Vec3::new(0.0, EYE_HEIGHT, 2.2)),
        // Attention : initialiser a la MEME position que physics (sinon xd geant = boulet de canon).
        cam_dyn: SecondOrderDynamics::new(2.8, 0.72, 0.4, Vec3::new(0.0, EYE_HEIGHT, 2.2)),
        audio,
        focused_target_idx: None,
        pending_cmd: None,
        slash_progress: 0.0,
        grid_state: grid_init,
        shock_time: 0.0,
        cursor_spring: CriticallyDampedSpring2D::new(cx0, cz0),
        last_frame: Instant::now(),
        frame: 0,
        start_time: Instant::now(),
    };
    event_loop.run_app(&mut a).expect("run_app");
}

/// Ressort 2D a amortissement critique analytique (0 allocation, Pade d'ordre 3 pour exp).
#[derive(Clone, Copy, Default)]
struct CriticallyDampedSpring2D { pos: [f32; 2], vel: [f32; 2] }
impl CriticallyDampedSpring2D {
    fn new(x: f32, z: f32) -> Self { Self { pos: [x, z], vel: [0.0, 0.0] } }
    #[inline]
    fn update(&mut self, target: [f32; 2], omega: f32, dt: f32) -> ([f32; 2], [f32; 2]) {
        let dt = dt.clamp(0.001, 0.050);
        let u = omega * dt;
        let e = 1.0 / (1.0 + u + 0.48 * u * u + 0.235 * u * u * u);
        for i in 0..2 {
            let x0 = self.pos[i] - target[i];
            let v0 = self.vel[i];
            let tmp = (v0 + omega * x0) * dt;
            self.pos[i] = target[i] + (x0 + tmp) * e;
            self.vel[i] = (v0 - omega * tmp) * e;
        }
        (self.pos, self.vel)
    }
}

struct GaiaApp {
    state: Option<GaiaState>,
    window: Option<Arc<Window>>,
    input: InputState,
    physics: PlayerMotionPhysics,
    cam_dyn: SecondOrderDynamics,
    audio: HotelAudioEngine,
    focused_target_idx: Option<usize>,
    // Transition estampe Kurenai-e : commande en attente + progression 0.0..1.0 (450 ms).
    pending_cmd: Option<&'static str>,
    slash_progress: f32,
    // Damier des applications : sélection D-Pad/manette.
    grid_state: AppGridState,
    // Dynamique de choc : 0 = repos, 0.001..1.0 = propagation de l'onde.
    shock_time: f32,
    cursor_spring: CriticallyDampedSpring2D,
    last_frame: Instant,
    frame: u64,
    start_time: Instant,
}

struct GaiaState {
    gl: Arc<glow::Context>,
    egl: khronos_egl::DynamicInstance<khronos_egl::EGL1_5>,
    egl_display: khronos_egl::Display,
    egl_surface: khronos_egl::Surface,
    egl_context: khronos_egl::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    vertex_count: i32,
    sel_coords_loc: Option<glow::UniformLocation>,
    view_proj_loc: Option<glow::UniformLocation>,
    time_loc: Option<glow::UniformLocation>,
    res_loc: Option<glow::UniformLocation>,
    cursor_loc: Option<glow::UniformLocation>,
    focus_loc: Option<glow::UniformLocation>,
    slash_loc: Option<glow::UniformLocation>,
    shock_loc: Option<glow::UniformLocation>,
    shock_pos_loc: Option<glow::UniformLocation>,
    cursor_vel_loc: Option<glow::UniformLocation>,
    hd_tex: Option<glow::Texture>,
    wad_tex: Option<glow::Texture>,
}

unsafe fn compile_shader(gl: &glow::Context, src: &str, ty: u32) -> glow::Shader {
    let s = gl.create_shader(ty).expect("create_shader");
    gl.shader_source(s, src);
    gl.compile_shader(s);
    if !gl.get_shader_compile_status(s) {
        panic!("shader: {}", gl.get_shader_info_log(s));
    }
    s
}

fn push_quad(v: &mut Vec<f32>, a: (f32,f32,f32), b: (f32,f32,f32), c: (f32,f32,f32), d: (f32,f32,f32), surf: f32) {
    v.extend_from_slice(&[a.0, a.1, a.2, surf]);
    v.extend_from_slice(&[b.0, b.1, b.2, surf]);
    v.extend_from_slice(&[c.0, c.1, c.2, surf]);
    v.extend_from_slice(&[a.0, a.1, a.2, surf]);
    v.extend_from_slice(&[c.0, c.1, c.2, surf]);
    v.extend_from_slice(&[d.0, d.1, d.2, surf]);
}

fn push_tri(v: &mut Vec<f32>, a: (f32,f32,f32), b: (f32,f32,f32), c: (f32,f32,f32), surf: f32) {
    v.extend_from_slice(&[a.0, a.1, a.2, surf]);
    v.extend_from_slice(&[b.0, b.1, b.2, surf]);
    v.extend_from_slice(&[c.0, c.1, c.2, surf]);
}

fn push_box(v: &mut Vec<f32>, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, surf: f32) {
    push_quad(v, (x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1), surf);
    push_quad(v, (x0, y0, z1), (x1, y0, z1), (x1, y0, z0), (x0, y0, z0), surf);
    push_quad(v, (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), surf);
    push_quad(v, (x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0), surf);
    push_quad(v, (x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0), surf);
    push_quad(v, (x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1), surf);
}

fn push_chair(v: &mut Vec<f32>, cx: f32, cz: f32, dir_x: f32, dir_z: f32) {
    let hw = 0.21;
    push_box(v, cx - hw, 0.42, cz - hw, cx + hw, 0.47, cz + hw, MAT_DARK_WOOD);
    for &px in &[-0.17, 0.17] {
        for &pz in &[-0.17, 0.17] {
            push_box(v, cx + px - 0.025, 0.0, cz + pz - 0.025, cx + px + 0.025, 0.42, cz + pz + 0.025, MAT_DARK_WOOD);
        }
    }
    let bx0 = if dir_x != 0.0 { cx - dir_x * 0.18 - 0.03 } else { cx - hw };
    let bx1 = if dir_x != 0.0 { cx - dir_x * 0.18 + 0.03 } else { cx + hw };
    let bz0 = if dir_z != 0.0 { cz - dir_z * 0.18 - 0.03 } else { cz - hw };
    let bz1 = if dir_z != 0.0 { cz - dir_z * 0.18 + 0.03 } else { cz + hw };
    push_box(v, bx0, 0.47, bz0, bx1, 1.06, bz1, MAT_DARK_WOOD);
}

fn push_mini_chandelier(v: &mut Vec<f32>, cx: f32, ceil_y: f32, cz: f32) {
    let drop_y = ceil_y - 0.48;
    push_box(v, cx - 0.015, drop_y, cz - 0.015, cx + 0.015, ceil_y, cz + 0.015, MAT_AGED_BRASS);
    push_box(v, cx - 0.28, drop_y, cz - 0.03, cx + 0.28, drop_y + 0.04, cz + 0.03, MAT_AGED_BRASS);
    push_box(v, cx - 0.03, drop_y, cz - 0.28, cx + 0.03, drop_y + 0.04, cz + 0.28, MAT_AGED_BRASS);
    for &(ox, oz) in &[(0.26, 0.0), (-0.26, 0.0), (0.0, 0.26), (0.0, -0.26)] {
        push_box(v, cx + ox - 0.02, drop_y + 0.04, cz + oz - 0.02, cx + ox + 0.02, drop_y + 0.12, cz + oz + 0.02, MAT_CANDLE_FLAME);
    }
}

fn push_grand_chandelier(v: &mut Vec<f32>, cx: f32, ceil_y: f32, cz: f32) {
    let drop_y = ceil_y - 1.32;
    push_box(v, cx - 0.03, drop_y, cz - 0.03, cx + 0.03, ceil_y, cz + 0.03, MAT_AGED_BRASS);
    push_box(v, cx - 0.72, drop_y, cz - 0.06, cx + 0.72, drop_y + 0.08, cz + 0.06, MAT_AGED_BRASS);
    push_box(v, cx - 0.06, drop_y, cz - 0.72, cx + 0.06, drop_y + 0.08, cz + 0.72, MAT_AGED_BRASS);
    push_box(v, cx - 0.50, drop_y, cz - 0.50, cx + 0.50, drop_y + 0.07, cz + 0.50, MAT_AGED_BRASS);
    let offsets = [
        (0.68, 0.0), (-0.68, 0.0), (0.0, 0.68), (0.0, -0.68),
        (0.48, 0.48), (-0.48, 0.48), (0.48, -0.48), (-0.48, -0.48),
    ];
    for &(ox, oz) in &offsets {
        push_box(v, cx + ox - 0.04, drop_y + 0.08, cz + oz - 0.04, cx + ox + 0.04, drop_y + 0.18, cz + oz + 0.04, MAT_AGED_BRASS);
        push_box(v, cx + ox - 0.025, drop_y + 0.18, cz + oz - 0.025, cx + ox + 0.025, drop_y + 0.27, cz + oz + 0.025, MAT_CANDLE_FLAME);
    }
}

fn push_banquet_table(v: &mut Vec<f32>, t_cx: f32, t_cz: f32) {
    push_box(v, t_cx - 0.60, 0.72, t_cz - 1.40, t_cx + 0.60, 0.80, t_cz + 1.40, MAT_DARK_WOOD);
    push_box(v, t_cx - 0.62, 0.74, t_cz - 1.42, t_cx + 0.62, 0.806, t_cz + 1.42, MAT_LINEN_CLOTH);
    for &lx in &[-0.48, 0.48] {
        for &lz in &[-1.25, 1.25] {
            push_box(v, t_cx + lx - 0.05, 0.0, t_cz + lz - 0.05, t_cx + lx + 0.05, 0.72, t_cz + lz + 0.05, MAT_DARK_WOOD);
        }
    }
    for &oz in &[-0.85, 0.0, 0.85] {
        push_chair(v, t_cx - 0.76, t_cz + oz,  1.0, 0.0);
        push_chair(v, t_cx + 0.76, t_cz + oz, -1.0, 0.0);
        push_box(v, t_cx - 0.42, 0.806, t_cz + oz - 0.11, t_cx - 0.24, 0.822, t_cz + oz + 0.11, MAT_LINEN_CLOTH);
        push_box(v, t_cx + 0.24, 0.806, t_cz + oz - 0.11, t_cx + 0.42, 0.822, t_cz + oz + 0.11, MAT_LINEN_CLOTH);
    }
    push_box(v, t_cx - 0.04, 0.806, t_cz - 0.04, t_cx + 0.04, 1.02, t_cz + 0.04, MAT_AGED_BRASS);
    push_box(v, t_cx - 0.02, 1.02, t_cz - 0.02, t_cx + 0.02, 1.09, t_cz + 0.02, MAT_CANDLE_FLAME);

    push_chair(v, t_cx, t_cz - 1.58, 0.0,  1.0);
    push_chair(v, t_cx, t_cz + 1.58, 0.0, -1.0);
}

/// Grand sapin victorien à 4 étages coniques + étoile + cadeaux.
fn push_christmas_tree(v: &mut Vec<f32>, cx: f32, cz: f32) {
    const TIERS: usize = 4;
    let tier_heights = [1.10f32, 0.90, 0.70, 0.55];
    let tier_radii   = [1.05f32, 0.80, 0.55, 0.30];
    let mut current_y = 0.0f32;
    for tier in 0..TIERS {
        let h = tier_heights[tier];
        let r = tier_radii[tier];
        let top_y = current_y + h;
        const SEGMENTS: usize = 8;
        for i in 0..SEGMENTS {
            let a1 = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
            let a2 = ((i + 1) as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
            let apex  = (cx, top_y, cz);
            let base1 = (cx + r * a1.cos(), current_y, cz + r * a1.sin());
            let base2 = (cx + r * a2.cos(), current_y, cz + r * a2.sin());
            push_tri(v, apex, base1, base2, MAT_XMAS_PINE);
        }
        current_y += h * 0.62;
    }
    // Étoile de Bethléem (3 barres croisées en laiton)
    let star_y = current_y + 0.12;
    let s = 0.15;
    push_box(v, cx - s, star_y - s, cz - 0.02, cx + s, star_y + s, cz + 0.02, MAT_XMAS_GOLD_STAR);
    push_box(v, cx - 0.02, star_y - s * 1.35, cz - 0.02, cx + 0.02, star_y + s * 1.35, cz + 0.02, MAT_XMAS_GOLD_STAR);
    push_box(v, cx - s * 1.35, star_y - 0.02, cz - 0.02, cx + s * 1.35, star_y + 0.02, cz + 0.02, MAT_XMAS_GOLD_STAR);
    // Cadeaux au pied
    push_box(v, cx - 0.65, 0.0, cz - 0.55, cx - 0.25, 0.35, cz - 0.15, MAT_XMAS_GIFT_RED);
    push_box(v, cx - 0.47, 0.0, cz - 0.56, cx - 0.51, 0.36, cz - 0.14, MAT_XMAS_GOLD_STAR);
    push_box(v, cx + 0.25, 0.0, cz - 0.45, cx + 0.60, 0.30, cz - 0.10, MAT_XMAS_GIFT_GOLD);
    push_box(v, cx + 0.41, 0.0, cz - 0.46, cx + 0.44, 0.31, cz - 0.09, MAT_DARK_WOOD);
    push_box(v, cx - 0.58, 0.35, cz - 0.48, cx - 0.32, 0.55, cz - 0.22, MAT_XMAS_GIFT_RED);
}

/// Couronne de houx fixée sur un vantail de porte.
fn push_door_wreath(v: &mut Vec<f32>, wx: f32, wz: f32, dir: f32) {
    let r = 0.24;
    let wy = 1.62;
    let zc = wz + 0.26;
    push_box(v, wx - dir * 0.08, wy - r, zc - r, wx - dir * 0.03, wy + r, zc + r, MAT_XMAS_PINE);
    push_box(v, wx - dir * 0.10, wy + r - 0.04, zc - 0.08, wx - dir * 0.02, wy + r + 0.08, zc + 0.08, MAT_VELVET_RED);
}

/// Festons de guirlandes sous les corniches.
fn push_cornice_garland(v: &mut Vec<f32>, side_x: f32, z_start: f32, z_end: f32, ceil_y: f32) {
    const NUM_SWAGS: usize = 5;
    let step_z = (z_end - z_start) / NUM_SWAGS as f32;
    for s in 0..NUM_SWAGS {
        let z0 = z_start + s as f32 * step_z;
        let mid_z = z0 + step_z * 0.5;
        let swag_drop = ceil_y - 0.24;
        push_box(v, side_x - 0.04, ceil_y - 0.08, z0 - 0.04, side_x + 0.04, ceil_y, z0 + 0.04, MAT_XMAS_PINE);
        push_box(v, side_x - 0.035, swag_drop, mid_z - 0.12, side_x + 0.035, swag_drop + 0.08, mid_z + 0.12, MAT_XMAS_PINE);
        push_box(v, side_x - 0.05, ceil_y - 0.12, z0 - 0.05, side_x + 0.05, ceil_y - 0.02, z0 + 0.05, MAT_VELVET_RED);
    }
}

/// Grand Sapin Royal de Cintra — 7 etages, ~8.5m, couronne d'etoile, cadeaux.
/// Pur push_tri/push_box sur le VBO existant (0 allocation dans la boucle).
fn push_grand_royal_tree(v: &mut Vec<f32>, cx: f32, cz: f32) {
    // Socle octogonal marbre/laiton (simule par 4 boites croisees).
    push_box(v, cx - 1.45, 0.0, cz - 1.45, cx + 1.45, 0.28, cz + 1.45, MAT_AGED_BRASS);
    push_box(v, cx - 1.25, 0.28, cz - 1.25, cx + 1.25, 0.36, cz + 1.25, MAT_XMAS_GIFT_RED);
    // Tronc.
    push_box(v, cx - 0.34, 0.36, cz - 0.34, cx + 0.34, 1.90, cz + 0.34, MAT_DARK_WOOD);

    const TIERS: usize = 7;
    const SEG: usize = 8;
    let heights = [1.65f32, 1.45, 1.25, 1.05, 0.90, 0.75, 0.60];
    let radii  = [3.10f32, 2.70, 2.30, 1.90, 1.50, 1.10, 0.70];
    let mut y = 1.10f32;
    for t in 0..TIERS {
        let h = heights[t];
        let r = radii[t];
        let top = y + h;
        for i in 0..SEG {
            let a1 = (i as f32 / SEG as f32) * std::f32::consts::TAU;
            let a2 = ((i + 1) as f32 / SEG as f32) * std::f32::consts::TAU;
            let apex  = (cx, top, cz);
            let base1 = (cx + r * a1.cos(), y, cz + r * a1.sin());
            let base2 = (cx + r * a2.cos(), y, cz + r * a2.sin());
            push_tri(v, apex, base1, base2, MAT_XMAS_PINE);
            // Boule d'or a chaque pointe (alternance or/rouge).
            let bx = cx + r * a1.cos();
            let bz = cz + r * a1.sin();
            let bm = if (i + t) % 2 == 0 { MAT_XMAS_GOLD_STAR } else { MAT_XMAS_GIFT_RED };
            push_box(v, bx - 0.09, y - 0.12, bz - 0.09, bx + 0.09, y + 0.06, bz + 0.09, bm);
        }
        y += h * 0.52;
    }
    // Etoile faitiere (3 barres croisees).
    let sy = y + 0.25;
    let s = 0.42;
    push_box(v, cx - s, sy - s, cz - 0.05, cx + s, sy + s, cz + 0.05, MAT_XMAS_GOLD_STAR);
    push_box(v, cx - 0.05, sy - s * 1.5, cz - 0.05, cx + 0.05, sy + s * 1.5, cz + 0.05, MAT_XMAS_GOLD_STAR);
    push_box(v, cx - s * 1.5, sy - 0.05, cz - 0.05, cx + s * 1.5, sy + 0.05, cz + 0.05, MAT_XMAS_GOLD_STAR);
    // Montagne de cadeaux au pied.
    for &(gx, gz, gs, gm) in &[
        (-1.90f32, -0.60f32, 0.55f32, MAT_XMAS_GIFT_RED),
        ( 1.85f32, -0.70f32, 0.60f32, MAT_XMAS_GIFT_GOLD),
        (-1.20f32,  1.75f32, 0.50f32, MAT_XMAS_GIFT_GOLD),
        ( 1.30f32,  1.65f32, 0.52f32, MAT_XMAS_GIFT_RED),
    ] {
        push_box(v, cx + gx - gs, 0.36, cz + gz - gs, cx + gx + gs, 0.36 + gs * 1.3, cz + gz + gs, gm);
    }
}

fn build_hotel_geometry() -> Vec<f32> {
    let mut v: Vec<f32> = Vec::with_capacity(24576);

    let cw = 3.20;
    let ch = 5.20;
    let cz_far = -30.0;
    let cz_near = 10.0;

    push_quad(&mut v, (-cw, 0.0, cz_far), ( cw, 0.0, cz_far), ( cw, 0.0, cz_near), (-cw, 0.0, cz_near), MAT_SHINING_CARPET);
    push_quad(&mut v, (-cw, ch, cz_near), ( cw, ch, cz_near), ( cw, ch, cz_far), (-cw, ch, cz_far), MAT_DARK_WOOD_CEIL);

    for i in 0..4 {
        let nz = 2.5 - (i as f32) * 4.5;
        push_box(&mut v, -0.62, ch - 0.08, nz - 0.08, 0.62, ch, nz + 0.08, MAT_AGED_BRASS);
        push_box(&mut v, -0.56, ch - 0.14, nz - 0.035, 0.56, ch - 0.08, nz + 0.035, MAT_NEON_TUBE);
        push_box(&mut v, -0.60, ch - 0.15, nz - 0.05, -0.56, ch - 0.07, nz + 0.05, MAT_AGED_BRASS);
        push_box(&mut v,  0.56, ch - 0.15, nz - 0.05,  0.60, ch - 0.07, nz + 0.05, MAT_AGED_BRASS);
        let beam_z = nz - 2.25;
        if beam_z > cz_far {
            push_box(&mut v, -cw, ch - 0.16, beam_z - 0.11, cw, ch, beam_z + 0.11, MAT_DARK_WOOD);
        }
    }

    let ew = 1.90;
    let eh = 3.90;
    push_quad(&mut v, (-cw, 0.0, cz_near), (-cw, ch, cz_near), (-ew, ch, cz_near), (-ew, 0.0, cz_near), MAT_OVERLOOK_WALL);
    push_quad(&mut v, ( ew, 0.0, cz_near), ( ew, ch, cz_near), ( cw, ch, cz_near), ( cw, 0.0, cz_near), MAT_OVERLOOK_WALL);
    push_quad(&mut v, (-ew, eh,  cz_near), (-ew, ch, cz_near), ( ew, ch, cz_near), ( ew, eh,  cz_near), MAT_OVERLOOK_WALL);
    push_box(&mut v, -ew - 0.06, 0.0, cz_near - 0.04, -ew, eh + 0.06, cz_near + 0.06, MAT_AGED_BRASS);
    push_box(&mut v,  ew, 0.0, cz_near - 0.04,  ew + 0.06, eh + 0.06, cz_near + 0.06, MAT_AGED_BRASS);
    push_box(&mut v, -ew - 0.06, eh, cz_near - 0.04,  ew + 0.06, eh + 0.08, cz_near + 0.06, MAT_AGED_BRASS);
    push_box(&mut v, -ew, 0.0, cz_near + 0.02, -ew + 0.14, eh, cz_near + 0.12, MAT_ELEVATOR_RED);
    push_box(&mut v,  ew - 0.14, 0.0, cz_near + 0.02, ew, eh, cz_near + 0.12, MAT_ELEVATOR_RED);

    let ez_back = 14.00;
    push_quad(&mut v, (-ew, 0.0, cz_near), ( ew, 0.0, cz_near), ( ew, 0.0, ez_back), (-ew, 0.0, ez_back), MAT_SHINING_CARPET);
    push_quad(&mut v, (-ew, eh,  ez_back), ( ew, eh,  ez_back), ( ew, eh,  cz_near), (-ew, eh,  cz_near), MAT_DARK_WOOD_CEIL);
    push_quad(&mut v, (-ew, 0.0, ez_back), (-ew, eh,  ez_back), ( ew, eh,  ez_back), ( ew, 0.0, ez_back), MAT_ELEVATOR_RED);
    push_quad(&mut v, (-ew, 0.0, ez_back), (-ew, eh,  ez_back), (-ew, eh,  cz_near), (-ew, 0.0, cz_near), MAT_ELEVATOR_RED);
    push_quad(&mut v, ( ew, 0.0, cz_near), ( ew, eh,  cz_near), ( ew, eh,  ez_back), ( ew, 0.0, ez_back), MAT_ELEVATOR_RED);
    push_box(&mut v, -ew + 0.03, 0.92, ez_back - 0.07, ew - 0.03, 0.97, ez_back - 0.02, MAT_AGED_BRASS);
    push_box(&mut v, -ew + 0.02, 0.92, cz_near + 0.25, -ew + 0.07, 0.97, ez_back - 0.02, MAT_AGED_BRASS);
    push_box(&mut v,  ew - 0.07, 0.92, cz_near + 0.25,  ew - 0.02, 0.97, ez_back - 0.02, MAT_AGED_BRASS);
    push_box(&mut v, -0.24, eh - 0.06, 5.70, 0.24, eh, 6.10, MAT_CANDLE_FLAME);

    let left_apps = [(10.55f32, MAT_APP_NETFLIX), (11.00, MAT_APP_YOUTUBE), (11.45, MAT_APP_PRIME)];
    for &(az, mat) in &left_apps {
        push_box(&mut v, -ew, 1.36, az - 0.16, -ew + 0.02, 1.74, az + 0.16, MAT_AGED_BRASS);
        push_box(&mut v, -ew + 0.01, 1.39, az - 0.13, -ew + 0.03, 1.71, az + 0.13, mat);
    }
    let back_apps = [(-0.45f32, MAT_APP_DOOM), (0.00, MAT_APP_MEDIA), (0.45, MAT_APP_SAMBA)];
    for &(ax, mat) in &back_apps {
        push_box(&mut v, ax - 0.16, 1.36, ez_back - 0.02, ax + 0.16, 1.74, ez_back, MAT_AGED_BRASS);
        push_box(&mut v, ax - 0.13, 1.39, ez_back - 0.03, ax + 0.13, 1.71, ez_back - 0.01, mat);
    }
    let right_apps = [(11.45f32, MAT_APP_TVPLUS), (11.00, MAT_APP_FILES), (10.55, MAT_APP_HOME)];
    for &(az, mat) in &right_apps {
        push_box(&mut v, ew - 0.02, 1.36, az - 0.16, ew, 1.74, az + 0.16, MAT_AGED_BRASS);
        push_box(&mut v, ew - 0.03, 1.39, az - 0.13, ew - 0.01, 1.71, az + 0.13, mat);
    }

    let door_zs = [2.00f32, -9.00, -20.00];
    let mut z_cursor = cz_near;
    for &dz in &door_zs {
        let z_top = dz + 0.52;
        let z_bot = dz - 0.52;
        push_quad(&mut v, (-cw, 0.0, z_top), (-cw, ch, z_top), (-cw, ch, z_cursor), (-cw, 0.0, z_cursor), MAT_OVERLOOK_WALL);
        push_quad(&mut v, ( cw, 0.0, z_cursor), ( cw, ch, z_cursor), ( cw, ch, z_top), ( cw, 0.0, z_top), MAT_OVERLOOK_WALL);

        if (z_cursor - z_top) > 0.30 {
            let mz0 = z_top + 0.12;
            let mz1 = z_cursor - 0.12;
            let mid_z = (mz0 + mz1) * 0.5;
            for &side in &[-1.0f32, 1.0f32] {
                let wx = side * cw;
                let in_x = wx - side * 0.045;
                let (x0, x1) = if wx < in_x { (wx, in_x) } else { (in_x, wx) };
                push_box(&mut v, x0, 0.0, mz0 - 0.12, x1, 0.18, mz1 + 0.12, MAT_DARK_WOOD);
                push_box(&mut v, x0, 1.05, mz0 - 0.12, x1, 1.14, mz1 + 0.12, MAT_DARK_WOOD);
                push_box(&mut v, x0, 3.05, mz0 - 0.12, x1, 3.20, mz1 + 0.12, MAT_DARK_WOOD);
                push_box(&mut v, x0, 1.32, mz0, x1, 1.37, mz1, MAT_DARK_WOOD);
                push_box(&mut v, x0, 2.79, mz0, x1, 2.84, mz1, MAT_DARK_WOOD);
                push_box(&mut v, x0, 1.32, mz0, x1, 2.84, mz0 + 0.05, MAT_DARK_WOOD);
                push_box(&mut v, x0, 1.32, mz1 - 0.05, x1, 2.84, mz1, MAT_DARK_WOOD);
                push_box(&mut v, x0, 1.62, mid_z - 0.42, x1, 2.48, mid_z + 0.42, MAT_AGED_BRASS);
                let art_x = wx - side * 0.052;
                let (ax0, ax1) = if x0 < art_x { (x0, art_x) } else { (art_x, x1) };
                push_box(&mut v, ax0, 1.67, mid_z - 0.37, ax1, 2.43, mid_z + 0.37, MAT_PAINTING_ART);
            }
        }
        push_quad(&mut v, (-cw, 2.24, z_bot), (-cw, ch, z_bot), (-cw, ch, z_top), (-cw, 2.24, z_top), MAT_OVERLOOK_WALL);
        push_quad(&mut v, ( cw, 2.24, z_top), ( cw, ch, z_top), ( cw, ch, z_bot), ( cw, 2.24, z_bot), MAT_OVERLOOK_WALL);
        z_cursor = z_bot;
    }

    push_quad(&mut v, (-cw, 0.0, cz_far), (-cw, ch, cz_far), (-cw, ch, z_cursor), (-cw, 0.0, z_cursor), MAT_OVERLOOK_WALL);
    push_quad(&mut v, ( cw, 0.0, z_cursor), ( cw, ch, z_cursor), ( cw, ch, cz_far), ( cw, 0.0, cz_far), MAT_OVERLOOK_WALL);
    for &side in &[-1.0f32, 1.0f32] {
        let wx = side * cw;
        let in_x = wx - side * 0.045;
        let (x0, x1) = if wx < in_x { (wx, in_x) } else { (in_x, wx) };
        push_box(&mut v, x0, 0.0, cz_far, x1, 0.18, z_cursor, MAT_DARK_WOOD);
        push_box(&mut v, x0, 1.05, cz_far, x1, 1.14, z_cursor, MAT_DARK_WOOD);
        push_box(&mut v, x0, 3.05, cz_far, x1, 3.20, z_cursor, MAT_DARK_WOOD);
        for &(mz0, mz1) in &[(-13.6, -11.6), (-11.2, -9.3)] {
            push_box(&mut v, x0, 1.32, mz0, x1, 1.37, mz1, MAT_DARK_WOOD);
            push_box(&mut v, x0, 2.79, mz0, x1, 2.84, mz1, MAT_DARK_WOOD);
            push_box(&mut v, x0, 1.32, mz0, x1, 2.84, mz0 + 0.05, MAT_DARK_WOOD);
            push_box(&mut v, x0, 1.32, mz1 - 0.05, x1, 2.84, mz1, MAT_DARK_WOOD);
        }
    }

    for idx in 0..6 {
        let door = &INTERACTIVE_TARGETS[idx];
        let dir = if door.x < 0.0 { 1.0f32 } else { -1.0f32 };
        let wall_x = if dir > 0.0 { -cw } else { cw };
        let back_x = wall_x - dir * 8.00;
        let z0 = door.z - 0.52;
        let z1 = door.z + 0.52;
        let rz0 = door.z - 3.00;
        let rz1 = door.z + 3.00;
        let rh = 4.50;

        push_box(&mut v, wall_x, 0.0, z0 - 0.08, wall_x + dir * 0.06, 2.32, z0, MAT_AGED_BRASS);
        push_box(&mut v, wall_x, 0.0, z1,        wall_x + dir * 0.06, 2.32, z1 + 0.08, MAT_AGED_BRASS);
        push_box(&mut v, wall_x, 2.24, z0 - 0.08, wall_x + dir * 0.06, 2.34, z1 + 0.08, MAT_AGED_BRASS);

        let tip_x = wall_x - dir * 0.62;
        let tip_z = z0 + 0.82;
        push_quad(&mut v, (wall_x, 0.02, z0), (tip_x, 0.02, tip_z), (tip_x, 2.24, tip_z), (wall_x, 2.24, z0), MAT_DOOR_PANEL);
        push_box(&mut v, wall_x + dir * 0.04, 1.62, z1 + 0.12, wall_x + dir * 0.07, 1.76, z1 + 0.36, MAT_DOOR_PLAQUE);

        let (x_min, x_max) = if wall_x < back_x { (wall_x, back_x) } else { (back_x, wall_x) };
        let wall_mat = match idx {
            2 => MAT_MINT_TILE,
            0 | 3 => MAT_VELVET_RED,
            _ => MAT_OVERLOOK_WALL,
        };
        let floor_mat = if idx == 2 { MAT_MINT_TILE } else { MAT_PARQUET_FLOOR };

        push_quad(&mut v, (x_min, 0.0, rz0), (x_max, 0.0, rz0), (x_max, 0.0, rz1), (x_min, 0.0, rz1), floor_mat);
        push_quad(&mut v, (x_min, rh, rz1), (x_max, rh, rz1), (x_max, rh, rz0), (x_min, rh, rz0), MAT_DARK_WOOD_CEIL);
        push_quad(&mut v, (back_x, 0.0, rz0), (back_x, rh, rz0), (back_x, rh, rz1), (back_x, 0.0, rz1), wall_mat);
        push_quad(&mut v, (x_min, 0.0, rz0), (x_max, 0.0, rz0), (x_max, rh, rz0), (x_min, rh, rz0), wall_mat);
        push_quad(&mut v, (x_max, 0.0, rz1), (x_min, 0.0, rz1), (x_min, rh, rz1), (x_max, rh, rz1), wall_mat);

        let mid_x = (wall_x + back_x) * 0.5;
        push_mini_chandelier(&mut v, mid_x, rh, door.z);

        match idx {
            0 => {
                push_box(&mut v, mid_x - 0.72, 0.0, door.z - 0.88, mid_x + 0.72, 0.48, door.z + 0.88, MAT_DARK_WOOD);
                push_box(&mut v, mid_x - 0.68, 0.48, door.z - 0.84, mid_x + 0.68, 0.66, door.z + 0.84, MAT_LINEN_CLOTH);
                push_box(&mut v, mid_x - 0.25, 0.66, door.z - 0.84, mid_x + 0.25, 0.69, door.z + 0.84, MAT_VELVET_RED);
                push_box(&mut v, back_x + dir * 0.25, 0.66, door.z - 0.62, back_x + dir * 0.55, 0.78, door.z - 0.12, MAT_LINEN_CLOTH);
                push_box(&mut v, back_x + dir * 0.25, 0.66, door.z + 0.12, back_x + dir * 0.55, 0.78, door.z + 0.62, MAT_LINEN_CLOTH);
                for &px in &[-0.68, 0.68] {
                    for &pz in &[-0.84, 0.84] {
                        push_box(&mut v, mid_x + px - 0.04, 0.48, door.z + pz - 0.04, mid_x + px + 0.04, 2.25, door.z + pz + 0.04, MAT_DARK_WOOD);
                    }
                }
                push_box(&mut v, mid_x - 0.72, 2.22, door.z - 0.88, mid_x + 0.72, 2.30, door.z + 0.88, MAT_VELVET_RED);
            }
            1 => {
                push_box(&mut v, mid_x - 0.48, 0.0, door.z - 0.90, mid_x + 0.48, 0.76, door.z + 0.90, MAT_DARK_WOOD);
                push_box(&mut v, mid_x - 0.18, 0.76, door.z - 0.20, mid_x + 0.18, 0.92, door.z + 0.20, MAT_AGED_BRASS);
                push_box(&mut v, mid_x - 0.06, 0.92, door.z - 0.24, mid_x + 0.06, 0.97, door.z + 0.24, MAT_DARK_WOOD);
                push_box(&mut v, mid_x - 0.12, 0.90, door.z - 0.14, mid_x + 0.05, 1.12, door.z + 0.14, MAT_LINEN_CLOTH);
                push_box(&mut v, mid_x - 0.18, 0.76, door.z + 0.38, mid_x + 0.18, 0.94, door.z + 0.68, MAT_LINEN_CLOTH);
                push_box(&mut v, mid_x - 0.16, 0.76, door.z - 0.65, mid_x + 0.16, 0.88, door.z - 0.38, MAT_LINEN_CLOTH);
                push_chair(&mut v, mid_x - dir * 0.65, door.z, dir, 0.0);
            }
            2 => {
                push_box(&mut v, mid_x - 0.44, 0.0, door.z - 0.98, mid_x + 0.44, 0.60, door.z + 0.98, MAT_LINEN_CLOTH);
                push_box(&mut v, mid_x - 0.35, 0.18, door.z - 0.88, mid_x + 0.35, 0.61, door.z + 0.88, MAT_MINT_TILE);
                push_box(&mut v, mid_x - 0.05, 0.60, door.z + 0.88, mid_x + 0.05, 0.82, door.z + 0.96, MAT_AGED_BRASS);
                let sink_x = back_x + dir * 0.28;
                let (sx0, sx1) = if sink_x < back_x { (sink_x, back_x) } else { (back_x, sink_x) };
                push_box(&mut v, sx0, 0.0, door.z - 0.25, sx1, 0.84, door.z + 0.25, MAT_LINEN_CLOTH);
            }
            3 => {
                push_box(&mut v, mid_x - 0.38, 0.0, door.z - 0.55, mid_x + 0.38, 0.46, door.z + 0.55, MAT_DARK_WOOD);
                push_box(&mut v, mid_x - 0.32, 0.0, door.z - 1.15, mid_x + 0.32, 0.82, door.z - 0.75, MAT_VELVET_RED);
                push_box(&mut v, mid_x - 0.32, 0.0, door.z + 0.75, mid_x + 0.32, 0.82, door.z + 1.15, MAT_VELVET_RED);
                let lib_x = back_x + dir * 0.26;
                let (lx0, lx1) = if lib_x < back_x { (lib_x, back_x) } else { (back_x, lib_x) };
                push_box(&mut v, lx0, 0.0, door.z - 1.20, lx1, 2.25, door.z + 1.20, MAT_DARK_WOOD);
            }
            4 => {
                for &sz in &[-1.10f32, 1.10] {
                    push_box(&mut v, x_min + 0.25, 0.0, door.z + sz - 0.22, x_max - 0.25, 2.35, door.z + sz + 0.22, MAT_DARK_WOOD);
                    for level in 0..4 {
                        let ly = 0.35 + (level as f32) * 0.52;
                        push_box(&mut v, x_min + 0.35, ly, door.z + sz - 0.18, x_max - 0.35, ly + 0.26, door.z + sz + 0.18, MAT_LINEN_CLOTH);
                    }
                }
            }
            _ => {
                push_box(&mut v, mid_x - 0.42, 0.0, door.z - 1.05, mid_x + 0.42, 0.86, door.z + 1.05, MAT_DARK_WOOD);
                push_box(&mut v, mid_x - 0.22, 0.86, door.z - 0.65, mid_x + 0.22, 1.18, door.z - 0.25, MAT_AGED_BRASS);
                push_box(&mut v, mid_x - 0.20, 0.86, door.z + 0.25, mid_x + 0.20, 1.10, door.z + 0.65, MAT_AGED_BRASS);
                let clk_x = back_x + dir * 0.30;
                let (cx0, cx1) = if clk_x < back_x { (clk_x, back_x) } else { (back_x, clk_x) };
                push_box(&mut v, cx0, 0.0, door.z - 0.24, cx1, 2.20, door.z + 0.24, MAT_DARK_WOOD);
                push_box(&mut v, cx0, 1.65, door.z - 0.16, cx1, 2.02, door.z + 0.16, MAT_AGED_BRASS);
            }
        }
    }

    let rw = 14.00;
    let rh = 11.50;
    let rz_near = -30.0;
    let rz_far  = -58.0;

    push_quad(&mut v, (-rw, 0.0, rz_far), ( rw, 0.0, rz_far), ( rw, 0.0, rz_near), (-rw, 0.0, rz_near), MAT_PARQUET_FLOOR);
    push_quad(&mut v, (-rw, rh, rz_near), ( rw, rh, rz_near), ( rw, rh, rz_far), (-rw, rh, rz_far), MAT_DARK_WOOD_CEIL);
    push_quad(&mut v, (-rw, 0.0, rz_far), (-rw, rh, rz_far), (-rw, rh, rz_near), (-rw, 0.0, rz_near), MAT_OVERLOOK_WALL);
    push_quad(&mut v, ( rw, 0.0, rz_near), ( rw, rh, rz_near), ( rw, rh, rz_far), ( rw, 0.0, rz_far), MAT_OVERLOOK_WALL);
    push_quad(&mut v, ( rw, 0.0, rz_far), ( rw, rh, rz_far), (-rw, rh, rz_far), (-rw, 0.0, rz_far), MAT_OVERLOOK_WALL);

    for &wx in &[-2.80f32, 0.0, 2.80] {
        push_box(&mut v, wx - 0.85, 0.85, rz_far, wx + 0.85, 3.45, rz_far + 0.06, MAT_DARK_WOOD);
        push_box(&mut v, wx - 0.78, 0.92, rz_far + 0.02, wx + 0.78, 3.38, rz_far + 0.08, MAT_FROSTED_GLASS);
    }

    push_quad(&mut v, (-cw, 0.0, rz_near), (-cw, rh, rz_near), (-rw, rh, rz_near), (-rw, 0.0, rz_near), MAT_OVERLOOK_WALL);
    push_quad(&mut v, ( rw, 0.0, rz_near), ( rw, rh, rz_near), ( cw, rh, rz_near), ( cw, 0.0, rz_near), MAT_OVERLOOK_WALL);
    push_quad(&mut v, ( cw, ch,  rz_near), ( cw, rh, rz_near), (-cw, rh, rz_near), (-cw, ch,  rz_near), MAT_OVERLOOK_WALL);
    push_box(&mut v, -cw - 0.25, 0.0, rz_near - 0.25, -cw + 0.05, rh, rz_near + 0.05, MAT_DARK_WOOD);
    push_box(&mut v,  cw - 0.05, 0.0, rz_near - 0.25,  cw + 0.25, rh, rz_near + 0.05, MAT_DARK_WOOD);

    push_banquet_table(&mut v, -5.60, -37.50);
    push_banquet_table(&mut v,  5.60, -37.50);
    push_banquet_table(&mut v, -5.60, -44.00);
    push_banquet_table(&mut v,  5.60, -44.00);
    push_banquet_table(&mut v, -5.60, -50.50);
    push_banquet_table(&mut v,  5.60, -50.50);
    push_grand_chandelier(&mut v, -5.60, rh, -37.50);
    push_grand_chandelier(&mut v,  5.60, rh, -37.50);
    push_grand_chandelier(&mut v, -5.60, rh, -44.00);
    push_grand_chandelier(&mut v,  5.60, rh, -44.00);
    push_grand_chandelier(&mut v, -5.60, rh, -50.50);
    push_grand_chandelier(&mut v,  5.60, rh, -50.50);
    push_grand_chandelier(&mut v,  0.00, rh, -36.50);
    push_grand_chandelier(&mut v,  0.00, rh, -51.50);

    // GRAND SAPIN ROYAL DE CINTRA — centre nef (0, -44), ~8.5m, 7 etages.
    push_grand_royal_tree(&mut v, 0.0, -44.0);

    // ====================================================================
    // DÉCOR DE NOËL VICTORIEN (sapin hall, couronnes portes, guirlandes,
    // registre réception, chaussettes cheminée)
    // ====================================================================
    push_christmas_tree(&mut v, 0.0, 8.65); // hall face nouvel ascenseur (Z=10)
    for idx in 0..6 {
        let door = &INTERACTIVE_TARGETS[idx];
        let dir = if door.x < 0.0 { 1.0f32 } else { -1.0f32 };
        let wall_x = if dir > 0.0 { -cw } else { cw };
        push_door_wreath(&mut v, wall_x, door.z, dir);
    }
    push_cornice_garland(&mut v, -cw + 0.04, cz_near, cz_far, ch);
    push_cornice_garland(&mut v,  cw - 0.04, cz_near, cz_far, ch);
    // Registre des visiteurs sur le comptoir réception (chambre 104)
    push_box(&mut v, 2.22, 1.02, -0.38, 2.58, 1.05, -0.02, MAT_XMAS_PINE);
    push_box(&mut v, 2.24, 1.05, -0.36, 2.56, 1.07, -0.04, MAT_LINEN_CLOTH);
    push_box(&mut v, 2.38, 1.02, 0.15, 2.42, 1.32, 0.19, MAT_AGED_BRASS);
    push_box(&mut v, 2.30, 1.20, 0.15, 2.50, 1.24, 0.19, MAT_AGED_BRASS);
    push_box(&mut v, 2.29, 1.24, 0.16, 2.33, 1.36, 0.18, MAT_VELVET_RED);
    push_box(&mut v, 2.38, 1.32, 0.16, 2.42, 1.44, 0.18, MAT_VELVET_RED);
    push_box(&mut v, 2.47, 1.24, 0.16, 2.51, 1.36, 0.18, MAT_VELVET_RED);
    // Chaussettes de Noël au manteau de la cheminée du banquet
    for &sock_x in &[-0.60f32, -0.20, 0.20, 0.60] {
        push_box(&mut v, sock_x - 0.07, 1.15, -57.96, sock_x + 0.07, 1.55, -18.88, MAT_VELVET_RED);
        push_box(&mut v, sock_x - 0.08, 1.48, -57.97, sock_x + 0.08, 1.58, -18.87, MAT_LINEN_CLOTH);
    }

    v
}

impl GaiaApp {
    fn init_gl(&mut self, window: &Arc<Window>) -> Option<GaiaState> {
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return None;
        }
        let handle = window.window_handle().ok()?;
        let native_ptr = match handle.as_raw() {
            RawWindowHandle::AndroidNdk(h) => h.a_native_window.as_ptr(),
            _ => return None,
        };
        if native_ptr.is_null() {
            return None;
        }

        let egl = unsafe { khronos_egl::DynamicInstance::<khronos_egl::EGL1_5>::load_required().ok()? };
        let egl_display = unsafe { egl.get_display(khronos_egl::DEFAULT_DISPLAY) }?;
        egl.initialize(egl_display).ok()?;
        egl.bind_api(EGL_OPENGL_ES_API).ok()?;

        let cfg_attrs: [i32; 13] = [
            EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
            EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
            EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
            EGL_DEPTH_SIZE, 24, EGL_NONE,
        ];
        let config = egl.choose_first_config(egl_display, &cfg_attrs).ok()??;

        let ctx_attrs: [i32; 5] = [
            // GLES 3.0 (universel PowerVR/Android TV), pas 3.2 : evite eglCreateContext
            // EGL_BAD_CONTEXT sur les firmwares TCL qui n'exposent que 3.0/3.1.
            EGL_CONTEXT_MAJOR_VERSION, 3, EGL_CONTEXT_MINOR_VERSION, 0, EGL_NONE,
        ];
        let context = egl.create_context(egl_display, config, None, &ctx_attrs).ok()?;
        let surface = unsafe {
            egl.create_window_surface(egl_display, config, native_ptr, Some(&[EGL_NONE]))
        }.ok()?;
        egl.make_current(egl_display, Some(surface), Some(surface), Some(context)).ok()?;
        // V-Sync : present calé sur le rafraîchissement de la dalle (avec le
        // budget 35 Hz appliqué dans render()). Évite le free-run >200 FPS et
        // la surchauffe thermique du Cortex-A53.
        // Plafond 30 fps : swap sur 2 V-Blank d'une dalle 60 Hz = 30 Hz matériel, sans jitter.
        let _ = egl.swap_interval(egl_display, 2);

        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function(|s| {
                egl.get_proc_address(s).map(|f| f as *const _).unwrap_or(std::ptr::null())
            })
        });

        let (program, vao, vbo, vertex_count, vpl, tloc, rloc, floc, sloc, seloc, cloc, shloc, shploc, cvloc, hd_tex, wad_tex) = unsafe {
            gl.viewport(0, 0, size.width as i32, size.height as i32);
            gl.clear_color(0.01, 0.005, 0.005, 1.0);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.disable(glow::CULL_FACE);

            let vs = compile_shader(&gl, VERTEX_SHADER_SRC, glow::VERTEX_SHADER);
            let fs = compile_shader(&gl, FRAGMENT_SHADER_SRC, glow::FRAGMENT_SHADER);
            let program = gl.create_program().ok()?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                panic!("link: {}", gl.get_program_info_log(program));
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);

            // Plus d'hôtel : le seul maillage est le damier des applications.
            let verts = app_grid::build_app_grid_geometry();
            let v_count = (verts.len() / 4) as i32;
            let vbo = gl.create_buffer().ok()?;
            let vao = gl.create_vertex_array().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&verts), glow::STATIC_DRAW);

            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, 16, 12);

            let vpl  = gl.get_uniform_location(program, "u_view_proj");
            let tloc = gl.get_uniform_location(program, "u_time");
            let rloc = gl.get_uniform_location(program, "u_resolution");
            let floc = gl.get_uniform_location(program, "u_focused_door");
            let sloc = gl.get_uniform_location(program, "u_slash");
            let seloc = gl.get_uniform_location(program, "u_selected_coords");
            let cloc = gl.get_uniform_location(program, "u_grid_cursor");
            let shloc = gl.get_uniform_location(program, "u_shock");
            let shploc = gl.get_uniform_location(program, "u_shock_pos");
            let cvloc = gl.get_uniform_location(program, "u_cursor_vel");

            // VRAIES TEXTURES (banque de donnees) : atlas HD 512x512x8 + atlas DOOM.WAD 128x128x64.
            let hd_tex = build_or_load_hd_texture_array(&gl);
            let wad_mgr = DoomWadTextureManager::new(&gl);
            let wad_tex = Some(wad_mgr.gl_tex_array);
            gl.use_program(Some(program));
            if let Some(l) = gl.get_uniform_location(program, "u_hd_atlas") { gl.uniform_1_i32(Some(&l), 0); }
            if let Some(l) = gl.get_uniform_location(program, "u_wad_atlas") { gl.uniform_1_i32(Some(&l), 1); }

            (program, vao, vbo, v_count, vpl, tloc, rloc, floc, sloc, seloc, cloc, shloc, shploc, cvloc, hd_tex, wad_tex)
        };

        Some(GaiaState {
            gl, egl, egl_display, egl_surface: surface, egl_context: context,
            program, vao, _vbo: vbo, vertex_count,
            sel_coords_loc: seloc,
            view_proj_loc: vpl, time_loc: tloc, res_loc: rloc, cursor_loc: cloc, focus_loc: floc,
            slash_loc: sloc,
            shock_loc: shloc,
            shock_pos_loc: shploc,
            cursor_vel_loc: cvloc,
            hd_tex, wad_tex,
        })
    }

    fn find_focused_target(&self, pos: Vec3) -> Option<usize> {
        let fwd = Vec3::new(self.physics.yaw.sin(), 0.0, -self.physics.yaw.cos()).normalize();
        let mut best_idx = None;
        let mut best_score = 0.0f32;

        for (i, target) in INTERACTIVE_TARGETS.iter().enumerate() {
            let to_target = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z);
            let dist = to_target.length();
            if dist < target.max_dist && dist > 0.08 {
                let dir_to_target = to_target / dist;
                let align = fwd.dot(dir_to_target);
                let threshold = if i >= 6 { 0.72 } else { 0.52 };
                if align > threshold && align > best_score {
                    best_score = align;
                    best_idx = Some(i);
                }
            }
        }
        best_idx
    }

    fn activate_target(&mut self, target: &InteractiveTarget) {
        log::info!("GAIA-ACTION ARMEE (estampe 450ms) -> {}", target.label);
        // On differe la commande de 450 ms : l'estampe Kurenai-e masque le gel Android.
        self.pending_cmd = Some(target.action_cmd);
        self.slash_progress = 0.0001; // declenche l'animation
    }
}

impl ApplicationHandler for GaiaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            // Ne PAS paniquer si la surface n'est pas encore prete sur Android TV :
            // un .expect() ici declenche un panic -> finish(app-request) -> ecran gris.
            match event_loop.create_window(
                Window::default_attributes()
                    .with_title("GAIA")
                    .with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)))
            ) {
                Ok(w) => {
                    let w = Arc::new(w);
                    self.window = Some(w.clone());
                    self.state = self.init_gl(&w);
                }
                Err(e) => {
                    #[cfg(target_os = "android")]
                    log::warn!("GAIA create_window differe (surface pas prete): {}", e);
                    #[cfg(not(target_os = "android"))]
                    eprintln!("create_window: {}", e);
                    // On reessaiera au prochain resumed() (APP_CMD_INIT_WINDOW).
                }
            }
        } else if self.state.is_none() {
            let w = self.window.clone().unwrap();
            self.state = self.init_gl(&w);
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        if let Some(s) = self.state.take() {
            let _ = s.egl.make_current(s.egl_display, None, None, None);
            let _ = s.egl.destroy_surface(s.egl_display, s.egl_surface);
            let _ = s.egl.destroy_context(s.egl_display, s.egl_context);
        }
        self.window = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            // Sur Android TV, un CloseRequested peut arriver pendant la creation
            // de la surface EGL (surfaceDestroyed transitoire). NE PAS quitter :
            // quitter declenche finish(app-request) et le launcher reprend (ecran gris).
            WindowEvent::CloseRequested => {
                #[cfg(not(target_os = "android"))]
                event_loop.exit();
                #[cfg(target_os = "android")]
                log::warn!("GAIA CloseRequested ignore (surface transitoire Android TV)");
            },
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    if self.state.is_none() {
                        if let Some(w) = self.window.clone() {
                            self.state = self.init_gl(&w);
                        }
                    } else if let Some(s) = &self.state {
                        if s.egl.make_current(s.egl_display, Some(s.egl_surface), Some(s.egl_surface), Some(s.egl_context)).is_ok() {
                            unsafe { s.gl.viewport(0, 0, size.width as i32, size.height as i32); }
                        }
                    }
                }
            }
            WindowEvent::KeyboardInput { event: key_ev, .. } => {
                let is_down = key_ev.state == ElementState::Pressed;
                match &key_ev.logical_key {
                    Key::Named(NamedKey::ArrowUp) => self.input.up = is_down,
                    Key::Named(NamedKey::ArrowDown) => self.input.down = is_down,
                    Key::Named(NamedKey::ArrowLeft) => self.input.left = is_down,
                    Key::Named(NamedKey::ArrowRight) => self.input.right = is_down,
                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select) => {
                        self.input.action_ok = is_down;
                    }
                    _ => {}
                }
                if let PhysicalKey::Unidentified(NativeKeyCode::Android(code)) = key_ev.physical_key {
                    match code {
                        19 => self.input.up = is_down,
                        20 => self.input.down = is_down,
                        21 => self.input.left = is_down,
                        22 => self.input.right = is_down,
                        23 | 96 => self.input.action_ok = is_down,
                        102 | 104 => self.input.slow = is_down,
                        103 | 105 | 97 => self.input.sprint = is_down,
                        _ => {}
                    }
                }
            }
            WindowEvent::Touch(touch) => {
                match touch.phase {
                    TouchPhase::Started => self.input.touch_active = true,
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        self.input.touch_active = false;
                        self.input.stick_x = 0.0;
                        self.input.stick_y = 0.0;
                    }
                    TouchPhase::Moved => {
                        if !self.input.touch_active {
                            self.input.stick_x = (touch.location.x as f32).clamp(-1.0, 1.0);
                            self.input.stick_y = (touch.location.y as f32).clamp(-1.0, 1.0);
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        // PAS de create_window ici : avant APP_CMD_INIT_WINDOW l'ANativeWindow
        // est NULL -> eglCreateWindowSurface(EGL_BAD_NATIVE_WINDOW) -> panic.
        // La fenetre est creee UNIQUEMENT dans resumed() (surface prete).
        if self.window.is_some() && self.state.is_some() {
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
    }
}

impl GaiaApp {
    fn render(&mut self) {
        let Some(w) = &self.window else { return; };
        let size = w.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }

        if self.state.is_none() {
            let w_clone = w.clone();
            self.state = self.init_gl(&w_clone);
        }

        let frame_start = Instant::now();

        let (forward_in, turn_in, sprint, slow) = self.input.compute_axes();

        // Navigation 8x5 (fronts montants) — carillon discret au changement de case.
        let mut nav_changed = false;
        if self.input.up { nav_changed |= self.grid_state.move_selection(0, -1); }
        if self.input.down { nav_changed |= self.grid_state.move_selection(0, 1); }
        if self.input.left { nav_changed |= self.grid_state.move_selection(-1, 0); }
        if self.input.right { nav_changed |= self.grid_state.move_selection(1, 0); }
        if nav_changed {
            self.audio.trigger_chime();
            self.shock_time = 0.001;
            let idx = self.grid_state.current_app_idx();
            log::info!("GAIA-GRID -> case {:02} ({})", idx, APPS[idx].title);
        }

        // Validation : lance l'app de la case active.
        if self.input.consume_ok_just_pressed() {
            let idx = self.grid_state.current_app_idx();
            let app = &APPS[idx];
            log::info!("GAIA-LAUNCH -> case {} : {}", idx, app.title);
            // Pont IPC vers MainActivity.java (contourne le blocage SELinux de monkey sur Android 12).
            // Stockage INTERNE de l'app : accessible en ecriture, contrairement a /sdcard/Android/data.
            let ipc = "/data/user/0/org.gaiatv.gaia/files/launch_cmd.txt";
            let pkg = app_pkg(&app.action);
            let cmd = if pkg.to_ascii_lowercase().ends_with(".wad") {
                // D-A.1 : lancement du moteur C natif deja lie (libdoom1993.so).
                // Le WAD reste dans le dossier prive de l'app : aucune copie, aucun shell.
                let map = match app.action {
                    GridAction::InternalWad(_, m) => m,
                    _ => "E1M1",
                };
                let lower = pkg.to_ascii_lowercase();
                let is_doom2 = lower.contains("doom2") || lower.contains("plutonia");
                log::info!("GAIA-DOOM activation WAD={} map={} doom2={}", pkg, map, is_doom2);

                if let Ok(mut guard) = DOOM_ENGINE.lock() {
                    if guard.is_none() {
                        let mut engine = doom_bridge::DoomEngine::new();
                        if engine.launch(pkg, is_doom2, 0, 0, true) {
                            log::info!("GAIA-DOOM moteur C lance (launch OK)");
                            *guard = Some(engine);
                        } else {
                            log::error!("GAIA-DOOM echec launch (CString invalide)");
                        }
                    } else {
                        log::info!("GAIA-DOOM moteur deja actif (relance ignoree)");
                    }
                    // Preuve de rendu : dimensions du framebuffer expose par le moteur C.
                    if let Some(ref e) = *guard {
                        match e.get_frame() {
                            Some((_pixels, w, h)) => log::info!("GAIA-DOOM framebuffer {}x{}", w, h),
                            None => log::warn!("GAIA-DOOM framebuffer indisponible (pas encore de tick)"),
                        }
                    }
                } else {
                    log::error!("GAIA-DOOM mutex empoisonne");
                }
                // Aucune commande IPC : le moteur C tourne dans le processus, pas d'APK externe.
                String::new()
            } else if pkg.starts_with("HDMI") || pkg.contains("tcl.tv") {
                format!("HDMI:{}\n", pkg)
            } else if pkg.contains("android.") || pkg.contains("settings") {
                "SETTINGS:TV\n".to_string()
            } else {
                format!("APP:{}\n", pkg)
            };
            if !cmd.is_empty() {
                match std::fs::write(ipc, cmd.as_bytes()) {
                    Ok(_) => log::info!("GAIA-IPC ecrit -> {}", cmd.trim()),
                    Err(e) => log::error!("GAIA-IPC echec ecriture '{}' : {}", ipc, e),
                }
            }
        }

        let Some(s) = &mut self.state else { return; };
        if s.egl.make_current(s.egl_display, Some(s.egl_surface), Some(s.egl_surface), Some(s.egl_context)).is_err() {
            return;
        }

        let now_frame = Instant::now();
        let dt = (now_frame - self.last_frame).as_secs_f32();
        self.last_frame = now_frame;
        let elapsed_total = self.start_time.elapsed().as_secs_f32();
        // Caméra plein écran 8x5 (26,10 x 15,90 unités) — calculs Argon vérifiés.
        // Damier 5x4 (25,0 x 13,6) : eye (0, 12.0, 3.6), cible (0,0,0.2), FOV 60° -> plein écran.
        // Orbit volontairement minime pour ne jamais sortir du frustum.
        let orbit = turn_in * 0.12;
        // Vue zenithale stricte : camera pile au-dessus de l'origine, up = -Z.
        // Recul 12 -> 15 : la grille occupe ~81% X / 78% Z, le fond chene reste visible.
        let eye = Vec3::new(0.0, 12.60, 0.001);
        let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0));
        let vp = Mat4::perspective_rh(60_f32.to_radians(), size.width as f32 / size.height.max(1) as f32, 0.1, 100.0) * view;
        let (tgt_x, tgt_z) = self.grid_state.current_world_coords();
        let ([sel_x, sel_z], cursor_vel) = self.cursor_spring.update([tgt_x, tgt_z], 14.0, dt);

        unsafe {
            s.gl.viewport(0, 0, size.width as i32, size.height as i32);
            s.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            s.gl.use_program(Some(s.program));
            // VRAIES TEXTURES : atlas HD sur TEXTURE0, atlas DOOM.WAD sur TEXTURE1.
            if let Some(t) = &s.hd_tex {
                s.gl.active_texture(glow::TEXTURE0);
                s.gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(*t));
            }
            if let Some(t) = &s.wad_tex {
                s.gl.active_texture(glow::TEXTURE1);
                s.gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(*t));
            }
            if let Some(loc) = &s.view_proj_loc {
                s.gl.uniform_matrix_4_f32_slice(Some(loc), false, &vp.to_cols_array());
            }
            if let Some(loc) = &s.time_loc { s.gl.uniform_1_f32(Some(loc), elapsed_total); }
            if let Some(loc) = &s.res_loc { s.gl.uniform_2_f32(Some(loc), size.width as f32, size.height as f32); }
            if let Some(loc) = &s.sel_coords_loc { s.gl.uniform_2_f32(Some(loc), sel_x, sel_z); }
            if let Some(loc) = &s.cursor_vel_loc { s.gl.uniform_2_f32(Some(loc), cursor_vel[0], cursor_vel[1]); }
            if let Some(loc) = &s.cursor_loc {
                s.gl.uniform_2_f32(Some(loc), self.grid_state.col as f32, self.grid_state.row as f32);
            }
            if self.shock_time > 0.0 {
                self.shock_time += dt * 1.23;
                if self.shock_time > 1.0 { self.shock_time = 0.0; }
            }
            if let Some(loc) = &s.shock_loc { s.gl.uniform_1_f32(Some(loc), self.shock_time); }
            if let Some(loc) = &s.shock_pos_loc { s.gl.uniform_2_f32(Some(loc), sel_x, sel_z); }
            if let Some(loc) = &s.focus_loc { s.gl.uniform_3_f32(Some(loc), sel_x, sel_z, 1.0); }
            s.gl.bind_vertex_array(Some(s.vao));
            s.gl.draw_arrays(glow::TRIANGLES, 0, s.vertex_count);
        }

        if s.egl.swap_buffers(s.egl_display, s.egl_surface).is_err() {
            self.state = None;
            return;
        }

        self.frame += 1;
        log_telemetry(self.frame);
        let work_time = frame_start.elapsed();
        if work_time < FRAME_BUDGET {
            std::thread::sleep(FRAME_BUDGET - work_time);
        }
    }
}

fn build_vp(pos: Vec3, yaw: f32, pitch: f32, roll: f32, w: f32, h: f32) -> Mat4 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let fwd = Vec3::new(sy * cp, sp, -cy * cp).normalize();
    let right = Vec3::new(cy, 0.0, sy).normalize();
    let up_base = right.cross(fwd).normalize();
    let (sr, cr) = roll.sin_cos();
    let up = (up_base * cr + right * sr).normalize();
    let view = Mat4::look_at_rh(pos, pos + fwd, up);
    let aspect = w / h.max(1.0);
    Mat4::perspective_rh(70_f32.to_radians(), aspect, 0.1, 200.0) * view
}
// ============================================================
// JNI ? input manette (phase 2)
// ============================================================
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
static IN_LX: AtomicI32 = AtomicI32::new(0);
static IN_LY: AtomicI32 = AtomicI32::new(0);
static IN_RX: AtomicI32 = AtomicI32::new(0);
static IN_RY: AtomicI32 = AtomicI32::new(0);
static IN_LT: AtomicU32 = AtomicU32::new(0);
static IN_RT: AtomicU32 = AtomicU32::new(0);
static K_UP: AtomicBool = AtomicBool::new(false);
static K_DN: AtomicBool = AtomicBool::new(false);
static K_LF: AtomicBool = AtomicBool::new(false);
static K_RT: AtomicBool = AtomicBool::new(false);
// État joueur publié au serveur second écran (fixes, zéro allocation).
pub(crate) static GAIA_PLAYER_X: AtomicI32 = AtomicI32::new(0); // ×1000
pub(crate) static GAIA_PLAYER_Z: AtomicI32 = AtomicI32::new(0); // ×1000
pub(crate) static GAIA_PLAYER_YAW: AtomicI32 = AtomicI32::new(0); // ×1000 rad

#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeMotionEvent(
    _e: jni::JNIEnv, _c: jni::objects::JClass,
    lx: jni::sys::jfloat, ly: jni::sys::jfloat,
    rx: jni::sys::jfloat, ry: jni::sys::jfloat,
    lt: jni::sys::jfloat, rt: jni::sys::jfloat) {
    IN_LX.store((lx * 10000.0) as i32, Ordering::Relaxed);
    IN_LY.store((ly * 10000.0) as i32, Ordering::Relaxed);
    IN_RX.store((rx * 10000.0) as i32, Ordering::Relaxed);
    IN_RY.store((ry * 10000.0) as i32, Ordering::Relaxed);
    IN_LT.store((lt * 10000.0) as u32, Ordering::Relaxed);
    IN_RT.store((rt * 10000.0) as u32, Ordering::Relaxed);
}

#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeKeyState(
    _e: jni::JNIEnv, _c: jni::objects::JClass,
    idx: jni::sys::jint, pressed: jni::sys::jboolean) {
    let v = pressed != 0;
    match idx {
        0 => K_UP.store(v, Ordering::Relaxed),
        1 => K_DN.store(v, Ordering::Relaxed),
        2 => K_LF.store(v, Ordering::Relaxed),
        3 => K_RT.store(v, Ordering::Relaxed),
        _ => {}
    }
    log::info!("GAIA Phase2 key idx={} pressed={}", idx, v);
}

fn app_pkg(action: &GridAction) -> &'static str {
    match action {
        GridAction::AndroidApp(p) => p,
        GridAction::InternalWad(p, _) => p,
        GridAction::TvInput(p) => p,
        GridAction::GaiaTool(p) => p,
    }
}

// D-A.1 — moteur C DOOM (doom_bridge) partage entre les cubes WAD.
// Mutex statique : évite de modifier la structure GaiaApp (risque d'ecran gris).
static DOOM_ENGINE: std::sync::Mutex<Option<doom_bridge::DoomEngine>> = std::sync::Mutex::new(None);

// ============================================================
// JNI ? launchApp (phase 5) ? nom exact pour ?viter Undefined Symbol
// ============================================================
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_launchApp(
    mut env: jni::JNIEnv, _c: jni::objects::JClass,
    package: jni::objects::JString,
    activity: jni::objects::JString) {

    let pkg: String = env.get_string(&package).map(|s| s.into()).unwrap_or_default();
    let act: String = env.get_string(&activity).map(|s| s.into()).unwrap_or_default();
    if pkg.is_empty() { return; }

    let activity_class = match env.find_class("org/gaiatv/gaia/MainActivity") {
        Ok(c) => c,
        Err(_) => { log::error!("MainActivity class not found"); return; }
    };

    let current = match env.call_static_method(
        activity_class, "getCurrentActivity",
        "()Landroid/app/Activity;", &[]
    ) {
        Ok(v) => match v.l() { Ok(o) => o, Err(_) => return },
        Err(_) => { log::error!("getCurrentActivity failed"); return; }
    };

    let intent_class = env.find_class("android/content/Intent").unwrap();
    let action = env.new_string("android.intent.action.MAIN").unwrap();
    let intent = env.new_object(intent_class, "(Ljava/lang/String;)V", &[(&action).into()]).unwrap();

    if act.is_empty() {
        let pkg_str = env.new_string(&pkg).unwrap();
        let _ = env.call_method(&intent, "setPackage",
            "(Ljava/lang/String;)Landroid/content/Intent;", &[(&pkg_str).into()]);
    } else {
        let pkg_str = env.new_string(&pkg).unwrap();
        let act_str = env.new_string(&act).unwrap();
        let _ = env.call_method(&intent, "setClassName",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[(&pkg_str).into(), (&act_str).into()]);
    }

    let _ = env.call_method(&intent, "addFlags",
        "(I)Landroid/content/Intent;", &[0x10000000i32.into()]);
    let _ = env.call_method(&current, "startActivity",
        "(Landroid/content/Intent;)V", &[(&intent).into()]);
    log::info!("GAIA launchApp pkg={} act={}", pkg, act);
}

// ============================================================
// T?l?m?trie (phase 8)
// ============================================================
fn read_cpu_temp() -> Option<f32> {
    for p in &["/sys/class/thermal/thermal_zone0/temp", "/sys/class/thermal/thermal_zone1/temp"] {
        if let Ok(s) = std::fs::read_to_string(p) {
            if let Ok(v) = s.trim().parse::<i32>() { return Some(v as f32 / 1000.0); }
        }
    }
    None
}
fn read_mem_kb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/meminfo").ok()?;
    for line in s.lines() {
        if line.starts_with("MemAvailable:") {
            return line.split_whitespace().nth(1).and_then(|v| v.parse().ok());
        }
    }
    None
}
fn log_telemetry(frame: u64) {
    if frame % 60 != 0 { return; }
    log::info!("GAIA telemetry temp={:.1}C mem={}MB",
        read_cpu_temp().unwrap_or(0.0), read_mem_kb().unwrap_or(0) / 1024);
}

#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Root   = "C:\GAIA-TV\gaia-native",
    [string]$Tv     = "192.168.2.16:5555",
    [string]$Pkg    = "org.gaiatv.gaia",
    [string]$Gradle = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat",
    [switch]$Deploy
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
function Write-Utf8NoBom {
    param([string]$Path, [string]$Content)
    [System.IO.File]::WriteAllText($Path, $Content, $Utf8NoBom)
}

if (-not (Test-Path $Root)) { throw "Dossier projet introuvable : $Root" }
Set-Location $Root

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$env:NDK_HOME         = $Ndk
$env:ANDROID_NDK_HOME = $Ndk

# ==============================================================================
# [1/5] Ensoleillement réel (saisons + cycle solaire Québec + nuages Open-Meteo)
# ==============================================================================
Write-Host "=== [1/5] Mise à jour cycle solaire réel & saisons Québec (src/day_cycle.rs) ===" -ForegroundColor Cyan

$dayCycleCode = @'
//! GAIA-TV OS — Cycle Solaire Réel & Saisons sur Québec (46.8139° N, -71.2080° W)
//! Utilise l'heure système réelle, l'éphéméride solaire saisonnière et la couverture nuageuse Open-Meteo.
//! Zéro simulation, zéro allocation dynamique par frame.

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPhase {
    Dawn = 0,
    Morning = 1,
    Zenith = 2,
    GoldenHour = 3,
    Sunset = 4,
    BlueHour = 5,
    MidnightStar = 6,
    DeepNight = 7,
}

#[derive(Clone, Copy, Debug)]
pub struct DayAtmosphere {
    pub idx_a: usize,
    pub idx_b: usize,
    pub phase: DayPhase,
    pub next_phase: DayPhase,
    pub blend_t: f32,
    pub hour_f: f32,
    pub day_of_year: u16,
    pub solar_elevation_deg: f32,
    pub insolation_factor: f32,
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_pos_uv: [f32; 2],
    pub star_alpha: f32,
    pub glass_tint: [f32; 4],
    pub glass_border: [f32; 3],
    pub exposure: f32,
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

#[inline]
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
        lerp(a[3], b[3], t),
    ]
}

#[derive(Clone, Copy)]
pub struct DiurnalSlot {
    pub hour: f32,
    pub file: &'static str,
    pub label: &'static str,
    pub glass_tint: [f32; 4],
    pub sun_pos_uv: [f32; 2],
    pub sun_color: [f32; 3],
    pub exposure: f32,
}

// Voile léger (alpha 0.10..0.18) pour maximiser la visibilité des images diurnes en arrière-plan
pub const DIURNAL_PHASES: [DiurnalSlot; 13] = [
    DiurnalSlot { hour: 1.50,  file: "00_01h30.ktx", label: "01h30 · Nuit Québec",        glass_tint: [0.06, 0.08, 0.14, 0.16], sun_pos_uv: [0.45, 0.82], sun_color: [0.85, 0.90, 1.00], exposure: 0.65 },
    DiurnalSlot { hour: 4.00,  file: "01_04h00.ktx", label: "04h00 · Fin de Nuit",        glass_tint: [0.08, 0.10, 0.18, 0.15], sun_pos_uv: [0.30, 0.70], sun_color: [0.90, 0.88, 0.80], exposure: 0.72 },
    DiurnalSlot { hour: 6.00,  file: "02_06h00.ktx", label: "06h00 · Aube Québec",        glass_tint: [0.16, 0.14, 0.22, 0.12], sun_pos_uv: [0.20, 0.56], sun_color: [1.00, 0.76, 0.54], exposure: 0.92 },
    DiurnalSlot { hour: 7.50,  file: "03_07h30.ktx", label: "07h30 · Lever Solaire",      glass_tint: [0.14, 0.15, 0.22, 0.11], sun_pos_uv: [0.28, 0.68], sun_color: [1.00, 0.86, 0.65], exposure: 0.98 },
    DiurnalSlot { hour: 9.00,  file: "04_09h00.ktx", label: "09h00 · Matinée Québec",     glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.38, 0.78], sun_color: [1.00, 0.95, 0.82], exposure: 1.04 },
    DiurnalSlot { hour: 12.00, file: "05_12h00.ktx", label: "12h00 · Zénith Solaire",     glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.50, 0.88], sun_color: [1.00, 0.98, 0.92], exposure: 1.12 },
    DiurnalSlot { hour: 14.25, file: "06_14h15.ktx", label: "14h15 · Après-Midi Québec",  glass_tint: [0.12, 0.14, 0.20, 0.10], sun_pos_uv: [0.62, 0.80], sun_color: [1.00, 0.92, 0.78], exposure: 1.06 },
    DiurnalSlot { hour: 16.50, file: "07_16h30.ktx", label: "16h30 · Lumière Basse",      glass_tint: [0.15, 0.14, 0.20, 0.12], sun_pos_uv: [0.72, 0.68], sun_color: [1.00, 0.82, 0.45], exposure: 0.98 },
    DiurnalSlot { hour: 17.75, file: "08_17h45.ktx", label: "17h45 · Déclin Solaire",     glass_tint: [0.17, 0.14, 0.22, 0.13], sun_pos_uv: [0.78, 0.60], sun_color: [1.00, 0.68, 0.38], exposure: 0.90 },
    DiurnalSlot { hour: 18.75, file: "09_18h45.ktx", label: "18h45 · Crépuscule",         glass_tint: [0.18, 0.14, 0.22, 0.14], sun_pos_uv: [0.82, 0.54], sun_color: [0.98, 0.55, 0.32], exposure: 0.82 },
    DiurnalSlot { hour: 19.50, file: "10_19h30.ktx", label: "19h30 · Fin de Jour",        glass_tint: [0.14, 0.13, 0.20, 0.15], sun_pos_uv: [0.78, 0.62], sun_color: [0.92, 0.60, 0.48], exposure: 0.76 },
    DiurnalSlot { hour: 20.50, file: "11_20h30.ktx", label: "20h30 · Crépuscule Tardif",  glass_tint: [0.10, 0.12, 0.18, 0.16], sun_pos_uv: [0.68, 0.72], sun_color: [0.90, 0.85, 0.95], exposure: 0.70 },
    DiurnalSlot { hour: 23.50, file: "12_23h30.ktx", label: "23h30 · Nuit Étoilée",       glass_tint: [0.06, 0.08, 0.14, 0.17], sun_pos_uv: [0.55, 0.82], sun_color: [0.85, 0.92, 1.00], exposure: 0.64 },
];

/// Calcule l'élévation solaire réelle, le jour de l'année et l'indice d'ensoleillement saisonnier à Québec
pub fn compute_quebec_solar_cycle(secs: i64) -> (usize, usize, f32, f32, u16, f32) {
    let total_days = secs.div_euclid(86_400);
    let utc_sec = secs.rem_euclid(86_400);
    let utc_hour_f = (utc_sec as f32) / 3600.0;

    let z = total_days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy_mar = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy_mar + 2) / 153;
    let d = (doy_mar - (153 * mp + 2) / 5 + 1) as i32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if m <= 2 { y + 1 } else { y };
    let is_leap = if (yr % 4 == 0 && yr % 100 != 0) || (yr % 400 == 0) { 1 } else { 0 };
    let days_before = [0, 31, 59 + is_leap, 90 + is_leap, 120 + is_leap, 151 + is_leap, 181 + is_leap, 212 + is_leap, 243 + is_leap, 273 + is_leap, 304 + is_leap, 334 + is_leap];
    let doy_u16 = (days_before[(m - 1).clamp(0, 11) as usize] + d).clamp(1, 366) as u16;
    let doy = doy_u16 as f32;

    let lat_rad = 46.8139f32.to_radians();
    let lon_deg = -71.2080f32;

    let b_rad = 2.0 * std::f32::consts::PI * (doy - 81.0) / 365.0;
    let eot_min = 9.87 * (2.0 * b_rad).sin() - 7.53 * b_rad.cos() - 1.5 * b_rad.sin();
    let decl_rad = (23.44 * b_rad.sin()).to_radians();

    let solar_time = (utc_hour_f + lon_deg / 15.0 + eot_min / 60.0).rem_euclid(24.0);
    let ha_rad = ((solar_time - 12.0) * 15.0).to_radians();
    let sin_alpha = lat_rad.sin() * decl_rad.sin() + lat_rad.cos() * decl_rad.cos() * ha_rad.cos();
    let alpha_deg = sin_alpha.clamp(-1.0, 1.0).asin().to_degrees();

    let cos_h0 = ((-0.8333f32).to_radians().sin() - lat_rad.sin() * decl_rad.sin()) / (lat_rad.cos() * decl_rad.cos());
    let h0 = cos_h0.clamp(-1.0, 1.0).acos().to_degrees() / 15.0;

    let sunrise = 12.0 - h0;
    let sunset = 12.0 + h0;
    let civil_t = 0.55;
    let naut_t = 1.15;
    let astro_t = 1.85;

    let milestones: [(f32, usize); 14] = [
        (0.0, 0),
        (sunrise - astro_t, 1),
        (sunrise - naut_t, 2),
        (sunrise - civil_t, 3),
        (sunrise, 3),
        (sunrise + h0 * 0.40, 4),
        (12.0, 5),
        (12.0 + h0 * 0.45, 6),
        (sunset - 0.75, 7),
        (sunset, 8),
        (sunset + civil_t, 9),
        (sunset + naut_t, 10),
        (sunset + astro_t, 11),
        (24.0, 12),
    ];

    let mut a = 0usize;
    let mut b = 1usize;
    let mut t_blend = 0.0f32;

    for i in 0..(milestones.len() - 1) {
        let t0 = milestones[i].0;
        let t1 = milestones[i + 1].0;
        if solar_time >= t0 && solar_time <= t1 {
            a = milestones[i].1;
            b = milestones[i + 1].1;
            let ratio = if (t1 - t0) > 1e-4 { (solar_time - t0) / (t1 - t0) } else { 0.0 };
            t_blend = ratio.clamp(0.0, 1.0);
            break;
        }
    }
    if solar_time > milestones[milestones.len() - 1].0 {
        a = 12;
        b = 0;
        t_blend = 0.0;
    }

    let hermite = t_blend * t_blend * (3.0 - 2.0 * t_blend);
    let insolation = if alpha_deg > 0.0 {
        (sin_alpha.max(0.0) * 0.85 + 0.15).clamp(0.15, 1.0)
    } else {
        0.0
    };

    (a, b, hermite, alpha_deg, doy_u16, insolation)
}

pub fn compute_diurnal_blend(_hour_f: f32) -> (usize, usize, f32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (a, b, w, _, _, _) = compute_quebec_solar_cycle(secs);
    (a, b, w)
}

pub fn compute_real_day_atmosphere(utc_offset_hours: i64, cloud_cover_0_1: f32) -> DayAtmosphere {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local_secs = (secs + utc_offset_hours * 3600).rem_euclid(86_400);
    let hour_f = (local_secs as f32) / 3600.0;

    let (idx_a, idx_b, hermite_w, alpha_deg, day_of_year, base_insolation) = compute_quebec_solar_cycle(secs);
    let sa = &DIURNAL_PHASES[idx_a];
    let sb = &DIURNAL_PHASES[idx_b];

    let cloud_attenuation = (1.0 - cloud_cover_0_1.clamp(0.0, 1.0) * 0.65).clamp(0.35, 1.0);
    let insolation_factor = base_insolation * cloud_attenuation;

    let star_alpha = if alpha_deg < -6.0 {
        (((-alpha_deg - 6.0) / 12.0) * (1.0 - cloud_cover_0_1.clamp(0.0, 1.0) * 0.75)).clamp(0.0, 0.95)
    } else {
        0.0
    };

    let base_exp = lerp(sa.exposure, sb.exposure, hermite_w);
    let exposure = (base_exp * (0.65 + 0.45 * insolation_factor)).clamp(0.45, 1.25);

    DayAtmosphere {
        idx_a,
        idx_b,
        phase: DayPhase::Dawn,
        next_phase: DayPhase::Morning,
        blend_t: hermite_w,
        hour_f,
        day_of_year,
        solar_elevation_deg: alpha_deg,
        insolation_factor,
        sky_top: [0.10, 0.40, 0.80],
        sky_horizon: [0.60, 0.75, 0.90],
        sun_color: lerp3(sa.sun_color, sb.sun_color, hermite_w),
        sun_pos_uv: [
            lerp(sa.sun_pos_uv[0], sb.sun_pos_uv[0], hermite_w),
            lerp(sa.sun_pos_uv[1], sb.sun_pos_uv[1], hermite_w),
        ],
        star_alpha,
        glass_tint: lerp4(sa.glass_tint, sb.glass_tint, hermite_w),
        glass_border: [0.92, 0.96, 1.00],
        exposure,
    }
}
'@
Write-Utf8NoBom (Join-Path $Root "src\day_cycle.rs") $dayCycleCode
Write-Host "  [OK] src/day_cycle.rs mis à jour." -ForegroundColor Green

# ==============================================================================
# [2/5] Espacement des tuiles & transparence arrière-plan (src/bento_layout.rs & src/bento_renderer.rs)
# ==============================================================================
Write-Host "`n=== [2/5] Réajustement de l'espace des tuiles & transparence fond ===" -ForegroundColor Cyan

$layoutCode = @'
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

pub const BENTO_TILES: [BentoTile; 7] = [
    // Colonne gauche espacée (largeur 308, écart vertical 32 px)
    BentoTile { id: TileId::Videos,        title: "Vidéos",       subtitle: "Cinéma & Séries",         rect: Rect::new(48.0,   128.0, 308.0, 144.0), radius: 22.0 },
    BentoTile { id: TileId::Games,         title: "Jeux",         subtitle: "Rétro Gaming (36 Titres)",rect: Rect::new(48.0,   304.0, 308.0, 144.0), radius: 22.0 },
    BentoTile { id: TileId::TvInputs,      title: "Sources TV",   subtitle: "HDMI 1 · 2 · 3",          rect: Rect::new(48.0,   480.0, 308.0, 136.0), radius: 22.0 },

    // Centre bas (Calendrier réel)
    BentoTile { id: TileId::Calendar,      title: "Calendrier",   subtitle: "julien.dlh@gmail.com",    rect: Rect::new(660.0,  560.0, 600.0, 410.0), radius: 24.0 },

    // Haut centre-droit (Météo Québec réelle Open-Meteo)
    BentoTile { id: TileId::WeatherQuebec, title: "Météo Québec", subtitle: "En direct · Open-Meteo",  rect: Rect::new(1040.0, 128.0, 430.0, 330.0), radius: 24.0 },

    // Colonne droite espacée (largeur 324, écart vertical 32 px)
    BentoTile { id: TileId::GaiaModules,   title: "GAIA Modules", subtitle: "",                        rect: Rect::new(1548.0, 128.0, 324.0, 172.0), radius: 22.0 },
    BentoTile { id: TileId::Settings,      title: "Paramètres",   subtitle: "Système & Affichage",     rect: Rect::new(1548.0, 332.0, 324.0, 166.0), radius: 22.0 },
];

pub const TOP_BANNER_RECT: Rect = Rect::new(0.0, 0.0, 1920.0, 84.0);

pub const MODULE_SUBTILES: [Rect; 2] = [
    Rect::new(1564.0, 192.0, 142.0, 92.0),
    Rect::new(1716.0, 192.0, 142.0, 92.0),
];

pub const VIDEO_THUMBS: [Rect; 4] = [
    Rect::new(60.0,  176.0, 64.0, 80.0),
    Rect::new(134.0, 176.0, 64.0, 80.0),
    Rect::new(208.0, 176.0, 64.0, 80.0),
    Rect::new(282.0, 176.0, 64.0, 80.0),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Dir { Up, Down, Left, Right }

pub fn navigate_bento(current: usize, dir: Dir) -> usize {
    let cur = BENTO_TILES[current].rect;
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
'@
Write-Utf8NoBom (Join-Path $Root "src\bento_layout.rs") $layoutCode

$bentoPath = Join-Path $Root "src\bento_renderer.rs"
Copy-Item $bentoPath "$bentoPath.bak_solar_open" -Force
$bentoCode = [System.IO.File]::ReadAllText($bentoPath, $Utf8NoBom)
$bentoCode = [regex]::Replace(
    $bentoCode,
    '(?s)pub const MAIN_CARDS: \[BentoCardSpec; 7\] = \[.*?\n\];',
    @'
pub const MAIN_CARDS: [BentoCardSpec; 7] = [
    BentoCardSpec { center: [202.0,  200.0], half: [154.0,  72.0], radius: 22.0, is_subtile: false },
    BentoCardSpec { center: [202.0,  376.0], half: [154.0,  72.0], radius: 22.0, is_subtile: false },
    BentoCardSpec { center: [202.0,  548.0], half: [154.0,  68.0], radius: 22.0, is_subtile: false },
    BentoCardSpec { center: [960.0,  765.0], half: [300.0, 205.0], radius: 24.0, is_subtile: false },
    BentoCardSpec { center: [1255.0, 293.0], half: [215.0, 165.0], radius: 24.0, is_subtile: false },
    BentoCardSpec { center: [1710.0, 214.0], half: [162.0,  86.0], radius: 22.0, is_subtile: false },
    BentoCardSpec { center: [1710.0, 415.0], half: [162.0,  83.0], radius: 22.0, is_subtile: false },
];
'@
)
$bentoCode = [regex]::Replace(
    $bentoCode,
    '(?s)pub const SUB_CARDS: \[BentoCardSpec; 2\] = \[.*?\n\];',
    @'
pub const SUB_CARDS: [BentoCardSpec; 2] = [
    BentoCardSpec { center: [1635.0, 238.0], half: [71.0, 46.0], radius: 12.0, is_subtile: true },
    BentoCardSpec { center: [1787.0, 238.0], half: [71.0, 46.0], radius: 12.0, is_subtile: true },
];
'@
)
# Transparence accrue (0.52 au repos, 0.72 en focus) pour laisser voir le fond diurne
$bentoCode = $bentoCode.Replace(
    "float card_alpha = mix(0.72, 0.88, u_focus) * mask;",
    "float card_alpha = mix(0.52, 0.72, u_focus) * mask;"
)
Write-Utf8NoBom $bentoPath $bentoCode
Write-Host "  [OK] Espacement & transparence des tuiles mis à jour." -ForegroundColor Green

# ==============================================================================
# [3/5] Effet Verre Forgé / Sculpté Noir & Rouge dans ICON_FRAG (src/hud_overlay.rs)
# ==============================================================================
Write-Host "`n=== [3/5] Effet Verre Forgé Noir & Rouge dans src/hud_overlay.rs ===" -ForegroundColor Cyan
$hudOverlayPath = Join-Path $Root "src\hud_overlay.rs"
Copy-Item $hudOverlayPath "$hudOverlayPath.bak_forged" -Force
$hudCode = [System.IO.File]::ReadAllText($hudOverlayPath, $Utf8NoBom)

$forgedFrag = @'
const ICON_FRAG: &str = r#"#version 300 es
precision mediump float;

in vec2 v_uv;
in vec4 v_col;
out vec4 fragColor;

uniform sampler2D u_icon_tex;

void main() {
    if (v_uv.x < 0.0) {
        float a = float(v_col.a) / 255.0;
        fragColor = vec4(v_col.rgb * a, a);
        return;
    }

    vec4 tex = texture(u_icon_tex, v_uv);
    vec4 base = (v_col.a > 0.004) ? (tex * v_col) : tex;

    // Effet Verre Forgé Sculpté : biseau supérieur lumineux + liseré rubis/obsidienne (0 discard)
    vec2 centered = v_uv * 2.0 - 1.0;
    float edge_dist = max(abs(centered.x), abs(centered.y));
    float bevel_rim = smoothstep(0.72, 0.96, edge_dist) * (1.0 - smoothstep(0.96, 1.0, edge_dist));
    float top_glint = smoothstep(0.15, -0.85, centered.y) * smoothstep(0.65, 0.0, abs(centered.x)) * 0.22;

    // Préserve le code couleur noir et rouge tout en sculptant le relief vitré
    vec3 forged_rgb = base.rgb * (0.92 + top_glint) + vec3(0.85, 0.22, 0.24) * bevel_rim * 0.35;
    float out_a = clamp(base.a + bevel_rim * 0.18, 0.0, 1.0);
    fragColor = vec4(forged_rgb * out_a, out_a);
}
"#;
'@

$hudCode = [regex]::Replace($hudCode, '(?s)const ICON_FRAG: &str = r#".*?"#;', $forgedFrag)
Write-Utf8NoBom $hudOverlayPath $hudCode
Write-Host "  [OK] Effet verre forgé injecté dans src/hud_overlay.rs." -ForegroundColor Green

# ==============================================================================
# [4/5] Liaison atmo réel + prévisions météo dans src/renderer.rs
# ==============================================================================
Write-Host "`n=== [4/5] Liaison atmo réel & prévisions météo dans src/renderer.rs ===" -ForegroundColor Cyan
$rendPath = Join-Path $Root "src\renderer.rs"
Copy-Item $rendPath "$rendPath.bak_real_solar" -Force
$rendCode = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)

$rendCode = $rendCode.Replace(
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5);",
    "let w_snap = crate::live_weather::read_live_weather_snapshot(); let (_, _, w_cloud_01) = if w_snap.ready { crate::renderer::wmo_to_weather_fx(w_snap.current_wmo) } else { (0.0, 0.0, 0.0) }; let atmo = crate::day_cycle::compute_real_day_atmosphere(-5, w_cloud_01);"
)
$rendCode = $rendCode.Replace(
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5); // Québec UTC-5",
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0); // Québec UTC-5"
)
Write-Utf8NoBom $rendPath $rendCode
Write-Host "  [OK] src/renderer.rs synchronisé avec l'ensoleillement réel." -ForegroundColor Green

# ==============================================================================
# [5/5] Suppression saison figée dans src/lib.rs + Build / Deploy
# ==============================================================================
Write-Host "`n=== [5/5] Nettoyage saison simulée dans src/lib.rs ===" -ForegroundColor Cyan
$libPath = Join-Path $Root "src\lib.rs"
Copy-Item $libPath "$libPath.bak_real_solar" -Force
$libCode = [System.IO.File]::ReadAllText($libPath, $Utf8NoBom)
$libCode = $libCode.Replace(
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5); // Québec UTC-5",
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0); // Québec UTC-5"
)
$libCode = $libCode.Replace(
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5);",
    "let atmo = crate::day_cycle::compute_real_day_atmosphere(-5, 0.0);"
)
Write-Utf8NoBom $libPath $libCode

cargo check --target armv7-linux-androideabi --lib
if ($LASTEXITCODE -ne 0) { throw "Échec cargo check armv7-linux-androideabi." }

if ($Deploy) {
    Write-Host "`n=== Compilation Rust ARMv7 & Déploiement sur TV TCL ($Tv) ===" -ForegroundColor Cyan
    cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
    if ($LASTEXITCODE -ne 0) { throw "Échec compilation release ARMv7." }

    if (Test-Path (Join-Path $Root "fast_package_apk.py")) {
        python (Join-Path $Root "fast_package_apk.py")
        if ($LASTEXITCODE -ne 0) { throw "Échec packaging fast APK." }
    } elseif (Test-Path $Gradle) {
        & $Gradle assembleDebug --no-daemon
        if ($LASTEXITCODE -ne 0) { throw "Échec Gradle assembleDebug." }
    } elseif (Test-Path (Join-Path $Root "gradlew.bat")) {
        & (Join-Path $Root "gradlew.bat") assembleDebug --no-daemon
        if ($LASTEXITCODE -ne 0) { throw "Échec Gradle." }
    }

    $Apk = Get-ChildItem (Join-Path $Root "app\build\outputs\apk\debug\*.apk") |
           Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
    Write-Host "  [OK] APK généré : $Apk" -ForegroundColor Green

    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv shell "run-as $Pkg rm -rf files/shader_cache/*"
    adb -s $Tv install -r -t $Apk | Out-Null
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
    Start-Sleep -Seconds 3
    $pidRaw = adb -s $Tv shell pidof $Pkg 2>$null
    $pidVal = if ($pidRaw) { ($pidRaw -join " ").Trim() } else { "" }
    Write-Host "  [SUCCÈS] GAIA-TV OS actif avec ensoleillement réel (PID: $pidVal)" -ForegroundColor Green
    adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS:|Code:|Native Heap:"
    adb -s $Tv logcat -d | Select-String "GAIA-PERF|GAIA-WEATHER|FATAL" | Select-Object -Last 8
}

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

if (-not (Test-Path $Root)) {
    throw "Dossier projet introuvable : $Root"
}
Set-Location $Root

# Configuration SDK / NDK Android
$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$env:NDK_HOME         = $Ndk
$env:ANDROID_NDK_HOME = $Ndk

# ==============================================================================
# [1/5] Création de src/day_cycle.rs (Cycle réel 6 phases Québec UTC-5, 0 alloc)
# ==============================================================================
Write-Host "=== [1/5] Création de src/day_cycle.rs ===" -ForegroundColor Cyan

$dayCycleRs = @'
//! GAIA-TV OS — Cycle Jour/Nuit Réel en 6 Phases (Québec UTC-5)
//! Zéro allocation dynamique par frame.

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPhase {
    Dawn = 0,      // 05:00 - 07:00
    Morning = 1,   // 07:00 - 11:00
    Noon = 2,      // 11:00 - 15:00
    Afternoon = 3, // 15:00 - 18:00
    Dusk = 4,      // 18:00 - 21:00
    Night = 5,     // 21:00 - 05:00
}

#[derive(Clone, Copy, Debug)]
pub struct DayAtmosphere {
    pub phase: DayPhase,
    pub hour_f: f32,
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_pos_uv: [f32; 2],
    pub star_alpha: f32,
    pub glass_tint: [f32; 4],
    pub glass_border: [f32; 3],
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

struct PhasePalette {
    sky_top: [f32; 3],
    sky_horizon: [f32; 3],
    sun_color: [f32; 3],
    star_alpha: f32,
    glass_tint: [f32; 4],
    glass_border: [f32; 3],
}

const PALETTES: [PhasePalette; 6] = [
    // 0: Aube (05h)
    PhasePalette {
        sky_top: [0.16, 0.18, 0.36],
        sky_horizon: [0.88, 0.52, 0.38],
        sun_color: [1.00, 0.72, 0.45],
        star_alpha: 0.25,
        glass_tint: [0.22, 0.20, 0.30, 0.46],
        glass_border: [0.95, 0.78, 0.68],
    },
    // 1: Matin (07h)
    PhasePalette {
        sky_top: [0.18, 0.42, 0.72],
        sky_horizon: [0.68, 0.80, 0.90],
        sun_color: [1.00, 0.94, 0.80],
        star_alpha: 0.0,
        glass_tint: [0.14, 0.20, 0.28, 0.44],
        glass_border: [0.85, 0.92, 1.00],
    },
    // 2: Midi (11h)
    PhasePalette {
        sky_top: [0.12, 0.38, 0.78],
        sky_horizon: [0.55, 0.78, 0.95],
        sun_color: [1.00, 0.98, 0.92],
        star_alpha: 0.0,
        glass_tint: [0.10, 0.16, 0.26, 0.46],
        glass_border: [0.90, 0.96, 1.00],
    },
    // 3: Après-midi (15h)
    PhasePalette {
        sky_top: [0.18, 0.34, 0.62],
        sky_horizon: [0.92, 0.68, 0.46],
        sun_color: [1.00, 0.82, 0.52],
        star_alpha: 0.0,
        glass_tint: [0.18, 0.18, 0.26, 0.48],
        glass_border: [0.98, 0.86, 0.70],
    },
    // 4: Crépuscule (18h)
    PhasePalette {
        sky_top: [0.13, 0.15, 0.32],
        sky_horizon: [0.82, 0.44, 0.32],
        sun_color: [0.96, 0.92, 0.86],
        star_alpha: 0.55,
        glass_tint: [0.22, 0.21, 0.30, 0.48],
        glass_border: [0.86, 0.84, 0.92],
    },
    // 5: Nuit (21h)
    PhasePalette {
        sky_top: [0.03, 0.05, 0.12],
        sky_horizon: [0.09, 0.13, 0.24],
        sun_color: [0.88, 0.92, 1.00],
        star_alpha: 1.0,
        glass_tint: [0.07, 0.09, 0.15, 0.56],
        glass_border: [0.65, 0.75, 0.92],
    },
];

pub fn compute_real_day_atmosphere(utc_offset_hours: i64) -> DayAtmosphere {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local_secs = (secs + utc_offset_hours * 3600).rem_euclid(86_400);
    let hour_f = (local_secs as f32) / 3600.0;

    let (idx_a, idx_b, t) = if hour_f >= 5.0 && hour_f < 7.0 {
        (0, 1, (hour_f - 5.0) / 2.0)
    } else if hour_f >= 7.0 && hour_f < 11.0 {
        (1, 2, (hour_f - 7.0) / 4.0)
    } else if hour_f >= 11.0 && hour_f < 15.0 {
        (2, 3, (hour_f - 11.0) / 4.0)
    } else if hour_f >= 15.0 && hour_f < 18.0 {
        (3, 4, (hour_f - 15.0) / 3.0)
    } else if hour_f >= 18.0 && hour_f < 21.0 {
        (4, 5, (hour_f - 18.0) / 3.0)
    } else {
        let night_h = if hour_f >= 21.0 { hour_f - 21.0 } else { hour_f + 3.0 };
        (5, 0, (night_h / 8.0).powi(3))
    };

    let pa = &PALETTES[idx_a];
    let pb = &PALETTES[idx_b];

    let phase = match idx_a {
        0 => DayPhase::Dawn,
        1 => DayPhase::Morning,
        2 => DayPhase::Noon,
        3 => DayPhase::Afternoon,
        4 => DayPhase::Dusk,
        _ => DayPhase::Night,
    };

    let arc_t = if hour_f >= 6.0 && hour_f <= 18.0 {
        (hour_f - 6.0) / 12.0
    } else {
        let nh = if hour_f > 18.0 { hour_f - 18.0 } else { hour_f + 6.0 };
        nh / 12.0
    };
    let sun_x = lerp(0.18, 0.82, arc_t);
    let sun_y = 0.54 + (arc_t * core::f32::consts::PI).sin() * 0.34;

    DayAtmosphere {
        phase,
        hour_f,
        sky_top: lerp3(pa.sky_top, pb.sky_top, t),
        sky_horizon: lerp3(pa.sky_horizon, pb.sky_horizon, t),
        sun_color: lerp3(pa.sun_color, pb.sun_color, t),
        sun_pos_uv: [sun_x, sun_y],
        star_alpha: lerp(pa.star_alpha, pb.star_alpha, t),
        glass_tint: lerp4(pa.glass_tint, pb.glass_tint, t),
        glass_border: lerp3(pa.glass_border, pb.glass_border, t),
    }
}
'@

Write-Utf8NoBom (Join-Path $Root "src\day_cycle.rs") $dayCycleRs
Write-Host "  [OK] src/day_cycle.rs écrit." -ForegroundColor Green

# Déclaration de `pub mod day_cycle;` dans src/lib.rs
$libPath = Join-Path $Root "src\lib.rs"
Copy-Item $libPath "$libPath.bak_daycycle" -Force
$libCode = [System.IO.File]::ReadAllText($libPath, $Utf8NoBom)
if ($libCode -notmatch "pub mod day_cycle;") {
    $libCode = $libCode -replace "(pub mod app_shell;)", "`$1`r`npub mod day_cycle;"
    Write-Utf8NoBom $libPath $libCode
    Write-Host "  [OK] pub mod day_cycle; ajouté à src/lib.rs." -ForegroundColor Green
}

# ==============================================================================
# [2/5] Mise à jour de src/app_shell.rs (Animation physique des 8 cartes)
# ==============================================================================
Write-Host "`n=== [2/5] Mise à jour de src/app_shell.rs ===" -ForegroundColor Cyan

$shellPath = Join-Path $Root "src\app_shell.rs"
Copy-Item $shellPath "$shellPath.bak_daycycle" -Force
$shellCode = [System.IO.File]::ReadAllText($shellPath, $Utf8NoBom)

if ($shellCode -notmatch "pub card_anim:") {
    $shellCode = $shellCode -replace "(pub calendar_weather: CalendarWeatherState,)", "`$1`r`n    pub card_anim: [f32; 8],"
    $shellCode = $shellCode -replace "(calendar_weather: CalendarWeatherState::default\(\),)", "`$1`r`n            card_anim: [0.0; 8],"

    $animTick = @'
        self.focus_energy = (self.focus_energy + (1.0 - self.focus_energy) * 8.0 * dt).clamp(0.0, 1.0);
        let dt_c = dt.clamp(0.001, 0.05);
        for i in 0..8 {
            let target = if self.view_mode == ViewMode::HomeGrid && self.selected_tile == i { 1.0 } else { 0.0 };
            self.card_anim[i] += (target - self.card_anim[i]) * (12.0 * dt_c).min(1.0);
        }
'@
    $shellCode = $shellCode -replace "self\.focus_energy = \(self\.focus_energy \+ \(1\.0 - self\.focus_energy\) \* 8\.0 \* dt\)\.clamp\(0\.0, 1\.0\);", $animTick
    Write-Utf8NoBom $shellPath $shellCode
    Write-Host "  [OK] card_anim: [f32; 8] intégré dans src/app_shell.rs." -ForegroundColor Green
} else {
    Write-Host "  [INFO] card_anim déjà présent dans src/app_shell.rs." -ForegroundColor Yellow
}

# ==============================================================================
# [3/5] Mise à jour de src/renderer.rs (Shaders Paysage Vivant + Glassmorphism)
# ==============================================================================
Write-Host "`n=== [3/5] Mise à jour de src/renderer.rs ===" -ForegroundColor Cyan

$rendPath = Join-Path $Root "src\renderer.rs"
Copy-Item $rendPath "$rendPath.bak_daycycle" -Force
$rendCode = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)

$rendererAppend = @'

// ============================================================================
// SHADERS VIVANTS 6 PHASES & CARTES EN VERRE DÉPOLI (0 DISCARD / POWERVR HSR)
// ============================================================================

pub const LIVE_LANDSCAPE_FRAG: &str = r#"#version 300 es
precision mediump float;

in highp vec2 v_uv;

uniform mediump float u_time;
uniform mediump vec3  u_sky_top;
uniform mediump vec3  u_sky_horizon;
uniform mediump vec3  u_sun_color;
uniform highp   vec2  u_sun_pos;
uniform mediump float u_star_alpha;

out vec4 frag_color;

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

void main() {
    vec2 uv = v_uv;
    float horizon_y = 0.28;

    float sky_t = smoothstep(horizon_y, 1.0, uv.y);
    vec3 col = mix(u_sky_horizon, u_sky_top, pow(sky_t, 0.72));

    if (u_star_alpha > 0.01 && uv.y > horizon_y + 0.08) {
        vec2 grid = floor(uv * vec2(140.0, 80.0));
        float rnd = hash21(grid);
        if (rnd > 0.992) {
            float twinkle = 0.6 + 0.4 * sin(u_time * 2.5 + rnd * 50.0);
            col += vec3(0.92, 0.95, 1.0) * twinkle * u_star_alpha * sky_t;
        }
    }

    vec2 d_ast = (uv - u_sun_pos) * vec2(1.7778, 1.0);
    float r_ast = length(d_ast);
    if (u_star_alpha > 0.4) {
        float moon_body = smoothstep(0.024, 0.020, r_ast);
        float moon_cut  = smoothstep(0.022, 0.018, length(d_ast - vec2(0.008, 0.004)));
        float crescent  = clamp(moon_body - moon_cut, 0.0, 1.0);
        col += u_sun_color * (crescent * 0.95 + exp(-r_ast * 14.0) * 0.18);
    } else {
        float sun_disc = smoothstep(0.038, 0.028, r_ast);
        col += u_sun_color * (sun_disc * 0.9 + exp(-r_ast * 7.5) * 0.35);
    }

    float fuji_x = abs(uv.x - 0.50);
    float fuji_h = horizon_y + 0.34 * exp(-fuji_x * fuji_x * 26.0);
    float fuji_mask = smoothstep(fuji_h + 0.004, fuji_h - 0.004, uv.y) * step(horizon_y, uv.y);
    float snow_line = fuji_h - 0.065 + 0.012 * sin(uv.x * 75.0);
    float snow_mask = smoothstep(snow_line - 0.01, snow_line + 0.01, uv.y);
    vec3 mountain_col = mix(u_sky_top * 0.45, vec3(0.88, 0.86, 0.92) * mix(0.65, 1.0, 1.0 - u_star_alpha * 0.4), snow_mask);
    col = mix(col, mountain_col, fuji_mask);

    if (uv.y < horizon_y) {
        float depth = (horizon_y - uv.y) / horizon_y;
        float ripple = sin(uv.y * 190.0 - u_time * 2.2 + sin(uv.x * 28.0) * 1.5) * 0.006 * depth;
        vec3 water_base = mix(u_sky_horizon * 0.72, u_sky_top * 0.42, pow(depth, 0.6));
        float sun_reflect = exp(-abs(uv.x - u_sun_pos.x + ripple * 4.0) * 12.0) * (1.0 - depth * 0.5);
        col = water_base + u_sun_color * sun_reflect * 0.22;
    }

    vec2 c = uv - 0.5;
    col *= clamp(1.0 - dot(c, c) * 0.32, 0.72, 1.0);
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

pub const GLASS_CARD_FRAG: &str = r#"#version 300 es
precision mediump float;

in vec2 v_uv;
in vec4 v_tint;

uniform mediump float u_time;
uniform mediump float u_is_focused;
uniform mediump vec3  u_border_col;
uniform mediump vec2  u_card_aspect;

out vec4 frag_color;

float sd_rounded_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

void main() {
    vec2 p = (v_uv * 2.0 - 1.0) * u_card_aspect;
    vec2 half_ext = u_card_aspect - vec2(0.02);
    float d = sd_rounded_box(p, half_ext, 0.14);

    float shape_alpha = 1.0 - smoothstep(-0.012, 0.012, d);
    float border_mask = (1.0 - smoothstep(0.0, 0.024, abs(d))) * shape_alpha;

    float top_sheen = smoothstep(0.35, 1.0, v_uv.y) * 0.14;
    float focus_pulse = 0.85 + 0.15 * sin(u_time * 3.2);

    vec3 rgb = v_tint.rgb + vec3(top_sheen);
    vec3 rim = mix(u_border_col * 0.55, vec3(1.0, 0.88, 0.68) * focus_pulse, u_is_focused);
    rgb = mix(rgb, rim, border_mask * (0.55 + 0.45 * u_is_focused));

    float final_alpha = shape_alpha * clamp(v_tint.a + u_is_focused * 0.12 + border_mask * 0.35, 0.0, 0.92);
    frag_color = vec4(clamp(rgb, 0.0, 1.0), final_alpha);
}
"#;

pub struct LiveLandscapeUniforms {
    pub time: Option<glow::UniformLocation>,
    pub sky_top: Option<glow::UniformLocation>,
    pub sky_horizon: Option<glow::UniformLocation>,
    pub sun_color: Option<glow::UniformLocation>,
    pub sun_pos: Option<glow::UniformLocation>,
    pub star_alpha: Option<glow::UniformLocation>,
}

impl LiveLandscapeUniforms {
    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        use glow::HasContext;
        Self {
            time: gl.get_uniform_location(program, "u_time"),
            sky_top: gl.get_uniform_location(program, "u_sky_top"),
            sky_horizon: gl.get_uniform_location(program, "u_sky_horizon"),
            sun_color: gl.get_uniform_location(program, "u_sun_color"),
            sun_pos: gl.get_uniform_location(program, "u_sun_pos"),
            star_alpha: gl.get_uniform_location(program, "u_star_alpha"),
        }
    }

    pub unsafe fn upload(&self, gl: &glow::Context, t: f32, atmo: &crate::day_cycle::DayAtmosphere) {
        use glow::HasContext;
        if let Some(l) = self.time.as_ref()        { gl.uniform_1_f32(Some(l), t); }
        if let Some(l) = self.sky_top.as_ref()     { gl.uniform_3_f32(Some(l), atmo.sky_top[0], atmo.sky_top[1], atmo.sky_top[2]); }
        if let Some(l) = self.sky_horizon.as_ref() { gl.uniform_3_f32(Some(l), atmo.sky_horizon[0], atmo.sky_horizon[1], atmo.sky_horizon[2]); }
        if let Some(l) = self.sun_color.as_ref()   { gl.uniform_3_f32(Some(l), atmo.sun_color[0], atmo.sun_color[1], atmo.sun_color[2]); }
        if let Some(l) = self.sun_pos.as_ref()     { gl.uniform_2_f32(Some(l), atmo.sun_pos_uv[0], atmo.sun_pos_uv[1]); }
        if let Some(l) = self.star_alpha.as_ref()  { gl.uniform_1_f32(Some(l), atmo.star_alpha); }
    }
}

pub struct GlassCardUniforms {
    pub time: Option<glow::UniformLocation>,
    pub is_focused: Option<glow::UniformLocation>,
    pub border_col: Option<glow::UniformLocation>,
    pub card_aspect: Option<glow::UniformLocation>,
}

impl GlassCardUniforms {
    pub unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        use glow::HasContext;
        Self {
            time: gl.get_uniform_location(program, "u_time"),
            is_focused: gl.get_uniform_location(program, "u_is_focused"),
            border_col: gl.get_uniform_location(program, "u_border_col"),
            card_aspect: gl.get_uniform_location(program, "u_card_aspect"),
        }
    }

    pub unsafe fn upload(&self, gl: &glow::Context, t: f32, focused: f32, border: [f32; 3], aspect: f32) {
        use glow::HasContext;
        if let Some(l) = self.time.as_ref()        { gl.uniform_1_f32(Some(l), t); }
        if let Some(l) = self.is_focused.as_ref()  { gl.uniform_1_f32(Some(l), focused); }
        if let Some(l) = self.border_col.as_ref()  { gl.uniform_3_f32(Some(l), border[0], border[1], border[2]); }
        if let Some(l) = self.card_aspect.as_ref() { gl.uniform_2_f32(Some(l), aspect, 1.0); }
    }
}
'@

if ($rendCode -notmatch "pub const LIVE_LANDSCAPE_FRAG") {
    $rendCode = "$rendCode`r`n$rendererAppend`r`n"
    Write-Utf8NoBom $rendPath $rendCode
    Write-Host "  [OK] Shaders vivants + uniforms ajoutés à src/renderer.rs." -ForegroundColor Green
} else {
    Write-Host "  [INFO] LIVE_LANDSCAPE_FRAG déjà présent dans src/renderer.rs." -ForegroundColor Yellow
}

# ==============================================================================
# [4/5] Compilation Rust ARMv7 (--lib uniquement) & Assemblage APK Gradle
# ==============================================================================
Write-Host "`n=== [4/5] Compilation Rust ARMv7 (armeabi-v7a Release) ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec de la compilation Rust ARMv7." }

$SoOut = Join-Path $Root "app\src\main\jniLibs\armeabi-v7a\libgaia.so"
if (Test-Path $SoOut) {
    $sizeKb = [math]::Round((Get-Item $SoOut).Length / 1KB, 1)
    Write-Host "  [OK] libgaia.so généré ($sizeKb Ko)." -ForegroundColor Green
}

Write-Host "`n=== [5/5] Assemblage APK Gradle ===" -ForegroundColor Cyan
if (Test-Path $Gradle) {
    & $Gradle assembleDebug --no-daemon
} elseif (Test-Path (Join-Path $Root "gradlew.bat")) {
    & (Join-Path $Root "gradlew.bat") assembleDebug --no-daemon
} else {
    gradle assembleDebug --no-daemon
}
if ($LASTEXITCODE -ne 0) { throw "Échec Gradle assembleDebug." }

$Apk = Get-ChildItem (Join-Path $Root "app\build\outputs\apk\debug\*.apk") |
       Sort-Object LastWriteTime -Descending |
       Select-Object -First 1 -ExpandProperty FullName
Write-Host "  [OK] APK prêt : $Apk" -ForegroundColor Green

# ==============================================================================
# Déploiement optionnel sur TV TCL (-Deploy)
# ==============================================================================
if ($Deploy) {
    Write-Host "`n=== Déploiement ADB sur TV TCL ($Tv) ===" -ForegroundColor Cyan
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv install -r -t $Apk
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity"
    Start-Sleep -Seconds 3

    $pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
    if ($pidVal) {
        Write-Host "  [SUCCÈS] GAIA-TV OS actif (PID: $pidVal)" -ForegroundColor Green
        adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS|Native Heap"
    } else {
        Write-Host "  [ERREUR] Processus arrêté — derniers logs :" -ForegroundColor Red
        adb -s $Tv logcat -d -t 40 | Select-String "GAIA|GLSL|FATAL|AndroidRuntime"
    }
} else {
    Write-Host "`nCompilation terminée. Relancez avec '-Deploy' pour installer sur $Tv." -ForegroundColor Cyan
}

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
function Write-Utf8NoBom { param([string]$Path, [string]$Content) [System.IO.File]::WriteAllText($Path, $Content, $Utf8NoBom) }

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
# [1/4] Création de src/live_weather.rs (Vraie météo Open-Meteo Québec, 0 alloc)
# ==============================================================================
Write-Host "=== [1/4] Création de src/live_weather.rs ===" -ForegroundColor Cyan

$liveWeatherRs = @'
//! GAIA-TV OS — Météo Réelle Open-Meteo (Québec 46.8139, -71.2080)
//! Zéro dépendance Cargo externe, zéro allocation dans la boucle de rendu.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct FixedStr24 {
    buf: [u8; 24],
    len: usize,
}

impl FixedStr24 {
    pub const fn from_str(s: &str) -> Self {
        let mut buf = [0u8; 24];
        let b = s.as_bytes();
        let n = if b.len() < 24 { b.len() } else { 24 };
        let mut i = 0;
        while i < n { buf[i] = b[i]; i += 1; }
        Self { buf, len: n }
    }

    pub fn set_temp_c(&mut self, val: i32) {
        use core::fmt::Write;
        struct W<'a>(&'a mut [u8], &'a mut usize);
        impl<'a> Write for W<'a> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let raw = s.as_bytes();
                let n = raw.len().min(self.0.len().saturating_sub(*self.1));
                self.0[*self.1..*self.1 + n].copy_from_slice(&raw[..n]);
                *self.1 += n;
                Ok(())
            }
        }
        self.buf.fill(0);
        let mut pos = 0;
        let _ = write!(W(&mut self.buf, &mut pos), "{}°C", val);
        self.len = pos;
    }

    pub fn set_str(&mut self, s: &str) {
        self.buf.fill(0);
        let b = s.as_bytes();
        let n = b.len().min(24);
        self.buf[..n].copy_from_slice(&b[..n]);
        self.len = n;
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy)]
pub struct LiveWeatherDay {
    pub label: &'static str,
    pub temp_text: FixedStr24,
    pub condition: &'static str,
    pub wmo_code: u16,
}

#[derive(Clone, Copy)]
pub struct LiveWeatherSnapshot {
    pub ready: bool,
    pub current_temp_text: FixedStr24,
    pub current_condition: &'static str,
    pub current_wmo: u16,
    pub days: [LiveWeatherDay; 3],
}

impl Default for LiveWeatherSnapshot {
    fn default() -> Self {
        Self {
            ready: false,
            current_temp_text: FixedStr24::from_str("--°C"),
            current_condition: "SYNCHRO...",
            current_wmo: 3,
            days: [
                LiveWeatherDay { label: "Aujourd'hui",  temp_text: FixedStr24::from_str("--°C"), condition: "...", wmo_code: 3 },
                LiveWeatherDay { label: "Demain",       temp_text: FixedStr24::from_str("--°C"), condition: "...", wmo_code: 3 },
                LiveWeatherDay { label: "Après-demain", temp_text: FixedStr24::from_str("--°C"), condition: "...", wmo_code: 3 },
            ],
        }
    }
}

static WEATHER_STATE: OnceLock<Mutex<LiveWeatherSnapshot>> = OnceLock::new();
static WORKER_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn wmo_to_label_and_icon(code: u16) -> (&'static str, usize, [f32; 4]) {
    use crate::font_renderer::{WEATHER_ICON_CLOUD, WEATHER_ICON_RAIN, WEATHER_ICON_SUN};
    match code {
        0 => ("Dégagé", WEATHER_ICON_SUN, [1.00, 0.80, 0.28, 1.0]),
        1 | 2 => ("Éclaircies", WEATHER_ICON_SUN, [0.96, 0.84, 0.45, 1.0]),
        3 | 45 | 48 => ("Nuageux", WEATHER_ICON_CLOUD, [0.88, 0.90, 0.95, 1.0]),
        51..=67 | 80..=82 | 95..=99 => ("Pluie", WEATHER_ICON_RAIN, [0.46, 0.76, 0.98, 1.0]),
        71..=77 | 85..=86 => ("Neige", WEATHER_ICON_RAIN, [0.84, 0.94, 1.00, 1.0]),
        _ => ("Variable", WEATHER_ICON_CLOUD, [0.86, 0.88, 0.92, 1.0]),
    }
}

fn extract_f32_after(src: &str, key: &str) -> Option<f32> {
    let idx = src.find(key)? + key.len();
    let rest = src[idx..].trim_start_matches(|c: char| c == ':' || c == ' ' || c == '[');
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(rest.len());
    rest[..end].parse::<f32>().ok()
}

fn extract_3_f32_array(src: &str, key: &str) -> Option<[f32; 3]> {
    let idx = src.find(key)? + key.len();
    let start = src[idx..].find('[')? + idx + 1;
    let end = src[start..].find(']')? + start;
    let mut vals = [0.0f32; 3];
    for (i, part) in src[start..end].split(',').take(3).enumerate() {
        vals[i] = part.trim().parse::<f32>().ok()?;
    }
    Some(vals)
}

pub fn parse_open_meteo_json(json: &str) -> Option<LiveWeatherSnapshot> {
    let cur_sec = json.find("\"current\":").map(|i| &json[i..])?;
    let cur_temp = extract_f32_after(cur_sec, "\"temperature_2m\"")?.round() as i32;
    let cur_wmo = extract_f32_after(cur_sec, "\"weather_code\"").unwrap_or(3.0).round().max(0.0) as u16;

    let daily_sec = json.find("\"daily\":").map(|i| &json[i..])?;
    let max_arr = extract_3_f32_array(daily_sec, "\"temperature_2m_max\"")?;
    let wmo_arr = extract_3_f32_array(daily_sec, "\"weather_code\"").unwrap_or([cur_wmo as f32; 3]);

    let mut snap = LiveWeatherSnapshot::default();
    snap.ready = true;
    snap.current_temp_text.set_temp_c(cur_temp);
    snap.current_wmo = cur_wmo;
    snap.current_condition = wmo_to_label_and_icon(cur_wmo).0;

    let labels = ["Aujourd'hui", "Demain", "Après-demain"];
    for i in 0..3 {
        let code = wmo_arr[i].round().max(0.0) as u16;
        snap.days[i].label = labels[i];
        snap.days[i].temp_text.set_temp_c(max_arr[i].round() as i32);
        snap.days[i].wmo_code = code;
        snap.days[i].condition = wmo_to_label_and_icon(code).0;
    }
    Some(snap)
}

/// Démarre le thread arrière-plan qui synchronise la vraie météo (Android: weather_live.txt / PC: curl HTTPS)
pub fn start_live_weather_sync() {
    if WORKER_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let store = WEATHER_STATE.get_or_init(|| Mutex::new(LiveWeatherSnapshot::default()));
    std::thread::Builder::new()
        .name("gaia-weather-reader".into())
        .spawn(move || {
            const URL: &str = "https://api.open-meteo.com/v1/forecast?latitude=46.8139&longitude=-71.2080&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=America%2FToronto&forecast_days=3";
            loop {
                let raw_json: Option<String> = if cfg!(target_os = "android") {
                    std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/weather_live.txt").ok()
                } else {
                    std::process::Command::new("curl")
                        .args(["-sS", "--max-time", "6", URL])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| String::from_utf8(o.stdout).ok())
                };

                if let Some(json) = raw_json {
                    if let Some(parsed) = parse_open_meteo_json(&json) {
                        if let Ok(mut guard) = store.lock() {
                            *guard = parsed;
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(if cfg!(target_os = "android") { 10 } else { 900 }));
            }
        })
        .ok();
}

/// Lecture non-bloquante (0 allocation) pour la boucle 60 FPS
#[inline]
pub fn read_live_weather_snapshot() -> LiveWeatherSnapshot {
    let store = WEATHER_STATE.get_or_init(|| Mutex::new(LiveWeatherSnapshot::default()));
    store.try_lock().map(|g| *g).unwrap_or_default()
}
'@

Write-Utf8NoBom (Join-Path $Root "src\live_weather.rs") $liveWeatherRs
Write-Host "  [OK] src/live_weather.rs créé." -ForegroundColor Green

# Déclaration dans src/lib.rs
$libPath = Join-Path $Root "src\lib.rs"
Copy-Item $libPath "$libPath.bak_weather" -Force
$libCode = [System.IO.File]::ReadAllText($libPath, $Utf8NoBom)
if ($libCode -notmatch "pub mod live_weather;") {
    $libCode = $libCode -replace "(pub mod day_cycle;)", "`$1`r`npub mod live_weather;"
    if ($libCode -notmatch "pub mod live_weather;") {
        $libCode = $libCode -replace "(pub mod app_shell;)", "`$1`r`npub mod live_weather;"
    }
    Write-Utf8NoBom $libPath $libCode
    Write-Host "  [OK] pub mod live_weather; ajouté à src/lib.rs." -ForegroundColor Green
}

# ==============================================================================
# [2/4] Ajout de render_live_home_ui(...) dans src/renderer.rs
#       3 Passes : Paysage 6 phases + 8 Cartes Verre + Agenda 3 lignes + Météo 3 cols
# ==============================================================================
Write-Host "`n=== [2/4] Ajout de render_live_home_ui dans src/renderer.rs ===" -ForegroundColor Cyan

$rendPath = Join-Path $Root "src\renderer.rs"
Copy-Item $rendPath "$rendPath.bak_weather" -Force
$rendCode = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)

$renderUiBlock = @'

/// Rendu complet 3 passes de l'accueil Glassmorphism (0 allocation/frame, 0 discard) :
/// 1. Paysage vivant 6 phases (LIVE_LANDSCAPE_FRAG)
/// 2. 8 Cartes translucides animées (GLASS_CARD_FRAG + GL_BLEND) + 3 barres Agenda
/// 3. Textes réels (Horloge, Agenda 3 lignes, Vraie Météo Open-Meteo 3 colonnes)
pub unsafe fn render_live_home_ui(
    gl: &glow::Context,
    landscape_prog: glow::Program,
    landscape_u: &LiveLandscapeUniforms,
    glass_prog: glow::Program,
    glass_u: &GlassCardUniforms,
    quad_vao: glow::VertexArray,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &mut crate::app_shell::AppShellState,
    t: f32,
    vp_w: f32,
    vp_h: f32,
) {
    use glow::HasContext;
    use crate::app_shell::HOME_TILES;
    use crate::calendar_weather::CALENDAR_EVENTS;

    shell.left_header.sync_datetime_if_changed();
    let atmo = crate::day_cycle::compute_real_day_atmosphere(-5); // Québec UTC-5
    let weather = crate::live_weather::read_live_weather_snapshot();

    // --- PASSE 1 : Paysage vivant 6 phases (Mont Fuji, lac animé, soleil/lune, étoiles) ---
    gl.disable(glow::DEPTH_TEST);
    gl.disable(glow::BLEND);
    gl.use_program(Some(landscape_prog));
    landscape_u.upload(gl, t, &atmo);
    gl.bind_vertex_array(Some(quad_vao));
    gl.draw_arrays(glow::TRIANGLES, 0, 6);
    gl.bind_vertex_array(None);

    // --- PASSE 2 : 8 Cartes en verre dépoli réelles (transparence + animation ressort) ---
    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(glass_prog));

    for (idx, tile) in HOME_TILES.iter().enumerate() {
        let anim = shell.card_anim[idx];
        let scale = 1.0 + anim * 0.032;
        let lift_y = anim * 7.0;
        let w = tile.uv_size[0] * vp_w * scale;
        let h = tile.uv_size[1] * vp_h * scale;
        let cx = tile.uv_center[0] * vp_w;
        let cy = (1.0 - tile.uv_center[1]) * vp_h - lift_y;

        glass_u.upload(gl, t, anim, atmo.glass_border, w / h.max(1.0));
        batcher.begin();
        batcher.push_px_quad(cx - w * 0.5, cy - h * 0.5, w, h, vp_w, vp_h, atmo.glass_tint);
        batcher.flush(gl);

        // Sous-barres colorées réelles dans la carte centrale AGENDA (index 0)
        if idx == 0 {
            let bar_colors = [
                [0.45, 0.68, 0.98, 0.85], // Bleu
                [0.36, 0.82, 0.54, 0.85], // Vert
                [0.95, 0.45, 0.42, 0.85], // Carmin
            ];
            let card_x0 = cx - w * 0.5;
            let card_y0 = cy - h * 0.5;
            for r in 0..3 {
                let ry = card_y0 + 78.0 + (r as f32) * 76.0;
                // Fond de ligne translucide
                glass_u.upload(gl, t, 0.0, atmo.glass_border, (w - 48.0) / 56.0);
                batcher.begin();
                batcher.push_px_quad(card_x0 + 24.0, ry, w - 48.0, 56.0, vp_w, vp_h, [0.95, 0.95, 0.98, 0.14]);
                // Puce verticale colorée à gauche de l'événement
                batcher.push_px_quad(card_x0 + 32.0, ry + 8.0, 6.0, 40.0, vp_w, vp_h, bar_colors[r]);
                batcher.flush(gl);
            }
        }
    }

    // --- PASSE 3 : Textes & Vraie Météo Open-Meteo (FontRenderer 0-alloc) ---
    fonts.begin();

    // Barre supérieure : Heure réelle | QUÉBEC Temp Condition
    let next_x = fonts.queue_text(shell.left_header.clock.as_str(), 48.0, 28.0, 26.0, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
    let next_x = fonts.queue_text(" | QUEBEC ", next_x, 28.0, 24.0, vp_w, vp_h, [0.92, 0.94, 0.98, 0.90]);
    let next_x = fonts.queue_text(weather.current_temp_text.as_str(), next_x, 28.0, 25.0, vp_w, vp_h, [1.0, 0.92, 0.72, 0.98]);
    fonts.queue_text(" ", next_x, 28.0, 24.0, vp_w, vp_h, [1.0, 1.0, 1.0, 0.9]);
    fonts.queue_text(weather.current_condition, next_x + 14.0, 28.0, 22.0, vp_w, vp_h, [0.90, 0.92, 0.96, 0.90]);

    for (idx, tile) in HOME_TILES.iter().enumerate() {
        let lift_y = shell.card_anim[idx] * 7.0;
        let w = tile.uv_size[0] * vp_w;
        let h = tile.uv_size[1] * vp_h;
        let x0 = tile.uv_center[0] * vp_w - w * 0.5;
        let y0 = (1.0 - tile.uv_center[1]) * vp_h - h * 0.5 - lift_y;

        match idx {
            // Carte 0 : AGENDA (julien.dlh@gmail.com + 3 événements réels)
            0 => {
                fonts.queue_text(shell.calendar_weather.account_email, x0 + 28.0, y0 + 24.0, 24.0, vp_w, vp_h, [1.0, 1.0, 1.0, 0.95]);
                for r in 0..3 {
                    let ev = CALENDAR_EVENTS[(shell.calendar_weather.selected_event_idx + r) % CALENDAR_EVENTS.len()];
                    let ry = y0 + 92.0 + (r as f32) * 76.0;
                    let tx = fonts.queue_text(ev.time_str, x0 + 50.0, ry, 22.0, vp_w, vp_h, [1.0, 0.96, 0.88, 0.98]);
                    let tx = fonts.queue_text(" - ", tx, ry, 22.0, vp_w, vp_h, [0.85, 0.88, 0.95, 0.85]);
                    fonts.queue_text(ev.title, tx, ry, 22.0, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
                }
            }
            // Carte 1 : METEO (Québec + 3 colonnes Open-Meteo réelles)
            1 => {
                fonts.queue_text("Quebec", x0 + 28.0, y0 + 22.0, 26.0, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
                fonts.queue_text("3-day", x0 + w - 108.0, y0 + 26.0, 20.0, vp_w, vp_h, [0.88, 0.90, 0.96, 0.85]);

                let col_w = (w - 40.0) / 3.0;
                for c in 0..3 {
                    let d = &weather.days[c];
                    let (_, icon_idx, icon_col) = crate::live_weather::wmo_to_label_and_icon(d.wmo_code);
                    let col_x = x0 + 28.0 + (c as f32) * col_w;
                    fonts.queue_text(d.label, col_x, y0 + 82.0, 19.0, vp_w, vp_h, [0.92, 0.94, 0.98, 0.92]);
                    fonts.queue_icon(icon_idx, col_x + 34.0, y0 + 136.0, 44.0, vp_w, vp_h, icon_col);
                    fonts.queue_text(d.temp_text.as_str(), col_x + 68.0, y0 + 124.0, 28.0, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                    fonts.queue_text(d.condition, col_x, y0 + 178.0, 18.0, vp_w, vp_h, [0.86, 0.90, 0.96, 0.88]);
                }
            }
            // Cartes latérales (VIDEOS, JEUX, TV INPUTS, GAIA, SETTINGS, PHOTOS / VEILLE)
            _ => {
                let title_size = if idx == 5 { 38.0 } else { 24.0 };
                fonts.queue_text(tile.title, x0 + 22.0, y0 + 22.0, title_size, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
                fonts.queue_text(tile.subtitle, x0 + 22.0, y0 + h - 42.0, 17.0, vp_w, vp_h, [0.88, 0.90, 0.96, 0.88]);
            }
        }
    }

    fonts.flush(gl);
    gl.enable(glow::DEPTH_TEST);
}
'@

if ($rendCode -notmatch "pub unsafe fn render_live_home_ui") {
    $rendCode = "$rendCode`r`n$renderUiBlock`r`n"
    Write-Utf8NoBom $rendPath $rendCode
    Write-Host "  [OK] render_live_home_ui ajouté à src/renderer.rs." -ForegroundColor Green
} else {
    Write-Host "  [INFO] render_live_home_ui déjà présent dans src/renderer.rs." -ForegroundColor Yellow
}

# ==============================================================================
# [3/4] Compilation Rust ARMv7 (--lib) & Assemblage APK Gradle
# ==============================================================================
Write-Host "`n=== [3/4] Compilation Rust ARMv7 (armeabi-v7a Release) ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust ARMv7." }

Write-Host "`n=== [4/4] Assemblage APK Gradle ===" -ForegroundColor Cyan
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
Write-Host "  [OK] APK généré : $Apk" -ForegroundColor Green

if ($Deploy) {
    Write-Host "`n=== Déploiement sur TV TCL ($Tv) ===" -ForegroundColor Cyan
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv install -r -t $Apk
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity"
    Start-Sleep -Seconds 3
    $pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
    Write-Host "  PID actif : $pidVal" -ForegroundColor Green
    adb -s $Tv logcat -d | Select-String "GAIA-WEATHER|GAIA|GLSL|FATAL" | Select-Object -Last 15
}

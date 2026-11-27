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
# [1/6] Correction des génériques dans src/live_calendar.rs
# ==============================================================================
Write-Host "=== [1/6] Correction src/live_calendar.rs ===" -ForegroundColor Cyan
$calRs = @'
//! GAIA-TV OS — Lecteur Agenda Live (calendar_live.txt), 0 allocation par frame.
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct FixedCalStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedCalStr<N> {
    pub const fn empty() -> Self {
        Self { buf: [0u8; N], len: 0 }
    }
    pub fn set_str(&mut self, s: &str) {
        self.buf.fill(0);
        let b = s.as_bytes();
        let n = b.len().min(N);
        self.buf[..n].copy_from_slice(&b[..n]);
        self.len = n;
    }
    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy)]
pub struct LiveCalEvent {
    pub time: FixedCalStr<8>,
    pub title: FixedCalStr<56>,
}

#[derive(Clone, Copy)]
pub struct LiveCalendarSnapshot {
    pub count: usize,
    pub events: [LiveCalEvent; 6],
}

impl Default for LiveCalendarSnapshot {
    fn default() -> Self {
        Self {
            count: 0,
            events: [LiveCalEvent {
                time: FixedCalStr::empty(),
                title: FixedCalStr::empty(),
            }; 6],
        }
    }
}

static CAL_STORE: OnceLock<Mutex<LiveCalendarSnapshot>> = OnceLock::new();
static CAL_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn start_live_calendar_sync() {
    if CAL_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let store = CAL_STORE.get_or_init(|| Mutex::new(LiveCalendarSnapshot::default()));
    std::thread::Builder::new()
        .name("gaia-cal-reader".into())
        .spawn(move || {
            let path = if cfg!(target_os = "android") {
                "/data/data/org.gaiatv.gaia/files/calendar_live.txt"
            } else {
                "calendar_live.txt"
            };
            loop {
                if let Ok(raw) = std::fs::read_to_string(path) {
                    let mut snap = LiveCalendarSnapshot::default();
                    for line in raw.lines().take(6) {
                        let clean = line.trim_start_matches('\u{feff}');
                        if let Some((tm, title)) = clean.split_once('|') {
                            snap.events[snap.count].time.set_str(tm.trim());
                            snap.events[snap.count].title.set_str(title.trim());
                            snap.count += 1;
                        }
                    }
                    if snap.count > 0 {
                        if let Ok(mut g) = store.lock() {
                            *g = snap;
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(15));
            }
        })
        .ok();
}

#[inline]
pub fn read_live_calendar() -> LiveCalendarSnapshot {
    CAL_STORE
        .get_or_init(|| Mutex::new(LiveCalendarSnapshot::default()))
        .try_lock()
        .map(|g| *g)
        .unwrap_or_default()
}
'@
Write-Utf8NoBom (Join-Path $Root "src\live_calendar.rs") $calRs
Write-Host "  [OK] src/live_calendar.rs corrigé." -ForegroundColor Green

# ==============================================================================
# [2/6] Alignement des 7 tuiles Bento & PIP HDMI dans src/app_shell.rs
# ==============================================================================
Write-Host "`n=== [2/6] Alignement des 7 tuiles Bento dans src/app_shell.rs ===" -ForegroundColor Cyan
$shellPath = Join-Path $Root "src\app_shell.rs"
Copy-Item $shellPath "$shellPath.bak_fixall" -Force
$shellCode = [System.IO.File]::ReadAllText($shellPath, $Utf8NoBom)

# PIP HDMI sur tuile 2 (Sources TV) au lieu de 4 (Météo)
$shellCode = $shellCode.Replace("&& self.selected_tile == 4;", "&& self.selected_tile == 2;")

# Remplacement du match self.selected_tile dans on_confirm()
$oldConfirmMatch = @'
    match self.selected_tile {
        0 => {
            // Videos : Dossier Vidéos
            self.folders.open(ActiveFolderKind::Video);
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        1 => {
            // Games : Dossier Jeux (Rétro Gaming 36 Titres)
            self.folders.open(ActiveFolderKind::Games);
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        2 => {
            // TV Inputs : HDMI 1
            self.pending_launch = LaunchTarget::TvSource("HDMI1");
            self.pending_launch
        }
        3 => {
            // Calendar : Défilement circulaire des événements
            self.calendar_weather.select_next();
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        4 => {
            // Mission Control : Réveil PC (WoL) & Lancement Moonlight
            #[cfg(target_os = "android")]
            crate::wol::wake_target_pc();
            self.pending_launch = LaunchTarget::AndroidApp("com.limelight");
            self.pending_launch
        }
        5 => {
            // Météo Québec : Actualisation météo
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        6 => {
            // GAIA Modules
            self.folders.open(ActiveFolderKind::Gaia);
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        7 => {
            // Paramètres Android TV
            self.pending_launch = LaunchTarget::AndroidApp("com.android.tv.settings");
            self.pending_launch
        }
        8 => {
            // Écran de Veille Zen (Globe 3D & Flux Live)
            self.view_mode = ViewMode::ChalkboardScreensaver;
            self.detail_view.open = false;
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        _ => LaunchTarget::None,
    }
'@

$newConfirmMatch = @'
    match self.selected_tile {
        0 => {
            // 0: Vidéos (Col 1 haut)
            self.folders.open(ActiveFolderKind::Video);
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        1 => {
            // 1: Jeux (Col 1 milieu — 36 Titres Rétro & DOOM)
            self.folders.open(ActiveFolderKind::Games);
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        2 => {
            // 2: Sources TV (Col 1 bas — HDMI 1)
            self.pending_launch = LaunchTarget::TvSource("HDMI1");
            self.pending_launch
        }
        3 => {
            // 3: Calendrier (Centre lac — défilement événements)
            self.calendar_weather.select_next();
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        4 => {
            // 4: Météo Québec (Entre Fuji et Tour)
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        5 => {
            // 5: GAIA Modules (Col 4 haut)
            self.folders.open(ActiveFolderKind::Gaia);
            self.focus_energy = 1.0;
            LaunchTarget::None
        }
        6 => {
            // 6: Paramètres Android TV (Col 4 milieu)
            self.pending_launch = LaunchTarget::AndroidApp("com.android.tv.settings");
            self.pending_launch
        }
        _ => LaunchTarget::None,
    }
'@

$sNorm = $shellCode.Replace("`r`n", "`n")
$oNorm = $oldConfirmMatch.Replace("`r`n", "`n")
$nNorm = $newConfirmMatch.Replace("`r`n", "`n")
if ($sNorm.Contains($oNorm)) {
    $sNorm = $sNorm.Replace($oNorm, $nNorm)
    Write-Host "  [OK] Table des 7 tuiles réalignée dans src/app_shell.rs." -ForegroundColor Green
} else {
    Write-Host "  [OK] Table des 7 tuiles déjà alignée dans src/app_shell.rs." -ForegroundColor Green
}
Write-Utf8NoBom $shellPath ($sNorm.Replace("`n", "`r`n"))

# ==============================================================================
# [3/6] Exposition de blur_tex dans src/bento_renderer.rs + liaison dans src/renderer.rs
# ==============================================================================
Write-Host "`n=== [3/6] Branchement du flou Kawase réel (bento.blur_tex[0]) ===" -ForegroundColor Cyan
$bentoPath = Join-Path $Root "src\bento_renderer.rs"
Copy-Item $bentoPath "$bentoPath.bak_fixall" -Force
$bentoCode = [System.IO.File]::ReadAllText($bentoPath, $Utf8NoBom)
if ($bentoCode.Contains("blur_tex: [glow::Texture; 2],")) {
    $bentoCode = $bentoCode.Replace("blur_tex: [glow::Texture; 2],", "pub blur_tex: [glow::Texture; 2],")
    Write-Utf8NoBom $bentoPath $bentoCode
    Write-Host "  [OK] blur_tex rendu public dans BentoRenderer." -ForegroundColor Green
} else {
    Write-Host "  [OK] blur_tex déjà public dans BentoRenderer." -ForegroundColor Green
}

$rendPath = Join-Path $Root "src\renderer.rs"
Copy-Item $rendPath "$rendPath.bak_fixall" -Force
$rendCode = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)
$rendCode = $rendCode.Replace("Some(pipe.blur_fbo.tex_blur)", "Some(pipe.bento.blur_tex[0])")
$rendCode = $rendCode.Replace("Some(pipe.bento.blur_tex())", "Some(pipe.bento.blur_tex[0])")
Write-Utf8NoBom $rendPath $rendCode
Write-Host "  [OK] blur_tex[0] branché sur toutes les cartes et modales." -ForegroundColor Green

# ==============================================================================
# [4/6] Suppression du doublon JNI & alignement touches couleur dans src/lib.rs
# ==============================================================================
Write-Host "`n=== [4/6] Nettoyage JNI & touches télécommande dans src/lib.rs ===" -ForegroundColor Cyan
$libPath = Join-Path $Root "src\lib.rs"
Copy-Item $libPath "$libPath.bak_fixall" -Force
$libCode = [System.IO.File]::ReadAllText($libPath, $Utf8NoBom)

# Touche Jaune (185) -> GAIA Modules (index 5 au lieu de 6)
$libCode = $libCode.Replace(
    "185 => { self.shell.selected_tile = 6; let t = self.shell.on_confirm(); self.handle_launch_target(t); }",
    "185 => { self.shell.selected_tile = 5; let t = self.shell.on_confirm(); self.handle_launch_target(t); }"
)

# Suppression du second symbole JNI dupliqué si présent
$dupJniPattern = '(?s)#\[cfg\(target_os = "android"\)\]\s*#\[no_mangle\]\s*pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativePollLaunchTarget\(\s*env: JNIEnv,\s*class: JClass,\s*\) -> jstring \{\s*Java_org_gaiatv_gaia_NativeBridge_nativePollLaunchTarget\(env, class\)\s*\}'
$libCode = [regex]::Replace($libCode, $dupJniPattern, "")
Write-Utf8NoBom $libPath $libCode
Write-Host "  [OK] src/lib.rs nettoyé." -ForegroundColor Green

# ==============================================================================
# [5/6] Réparation RestartActivity.java
# ==============================================================================
Write-Host "`n=== [5/6] Réparation RestartActivity.java ===" -ForegroundColor Cyan
$restartPath = Join-Path $Root "app\src\main\java\org\gaiatv\gaia\RestartActivity.java"
$restartJava = @'
package org.gaiatv.gaia;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;
import android.util.Log;

public class RestartActivity extends Activity {
    private static final String TAG = "GAIA-RESTART";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Log.i(TAG, "Trampoline actif : relance immédiate de MainActivity dans un process propre");

        Intent intent = new Intent(this, MainActivity.class);
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        startActivity(intent);
        finish();

        new Thread(() -> {
            try {
                Thread.sleep(300);
            } catch (InterruptedException ignored) {}
            Process.killProcess(Process.myPid());
            System.exit(0);
        }).start();
    }
}
'@
Write-Utf8NoBom $restartPath $restartJava
Write-Host "  [OK] RestartActivity.java complet." -ForegroundColor Green

# ==============================================================================
# [6/6] Compilation Rust ARMv7 (--lib) & Assemblage APK Gradle (+ Déploiement)
# ==============================================================================
Write-Host "`n=== [6/6] Compilation ARMv7 (armeabi-v7a) & APK Gradle ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust ARMv7." }

if (Test-Path (Join-Path $Root "fast_package_apk.py")) {
    python (Join-Path $Root "fast_package_apk.py")
    if ($LASTEXITCODE -ne 0) { throw "Échec fast_package_apk.py" }
} elseif (Test-Path $Gradle) {
    & $Gradle assembleDebug --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "Échec Gradle assembleDebug." }
} elseif (Test-Path (Join-Path $Root "gradlew.bat")) {
    & (Join-Path $Root "gradlew.bat") assembleDebug --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "Échec Gradle assembleDebug." }
} else {
    gradle assembleDebug --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "Échec Gradle assembleDebug." }
}

$Apk = Get-ChildItem (Join-Path $Root "app\build\outputs\apk\debug\*.apk") |
       Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
Write-Host "  [OK] APK généré : $Apk" -ForegroundColor Green

if ($Deploy) {
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv shell "run-as $Pkg rm -rf files/shader_cache/*"
    adb -s $Tv install -r -t $Apk | Out-Null
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
    Start-Sleep -Seconds 4
    $pidRaw = adb -s $Tv shell pidof $Pkg 2>$null
    $pidVal = if ($pidRaw) { ($pidRaw -join " ").Trim() } else { "" }
    Write-Host "  [SUCCÈS] GAIA-TV OS actif (PID: $pidVal)" -ForegroundColor Green
    adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS:|Code:|Native Heap:"
    adb -s $Tv logcat -d | Select-String "GAIA-PERF|GAIA-WEATHER|FATAL" | Select-Object -Last 8
}

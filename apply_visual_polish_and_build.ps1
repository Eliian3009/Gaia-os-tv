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
# [1/3] Mise à jour des proportions HOME_TILES dans src/app_shell.rs
# ==============================================================================
Write-Host "=== [1/3] Recalibrage 1920x1080 de HOME_TILES dans src/app_shell.rs ===" -ForegroundColor Cyan

$shellPath = Join-Path $Root "src\app_shell.rs"
Copy-Item $shellPath "$shellPath.bak_polish" -Force
$shellCode = [System.IO.File]::ReadAllText($shellPath, $Utf8NoBom)

$newTiles = @'
pub const HOME_TILES: [TileDef; 8] = [
    TileDef {
        kind: TileKind::Calendar,
        title: "AGENDA",
        subtitle: "julien.dlh@gmail.com",
        uv_center: [0.5000, 0.6750],
        uv_size: [0.4875, 0.4315],
        launch: LaunchTarget::SystemAction("toggle_calendar_detail"),
    },
    TileDef {
        kind: TileKind::Weather,
        title: "METEO",
        subtitle: "Québec · 3-day",
        uv_center: [0.5000, 0.2500],
        uv_size: [0.4875, 0.3481],
        launch: LaunchTarget::SystemAction("toggle_weather_detail"),
    },
    TileDef {
        kind: TileKind::Videos,
        title: "VIDEOS",
        subtitle: "Netflix · Prime · Disney+",
        uv_center: [0.1349, 0.7667],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("open_folder_video"),
    },
    TileDef {
        kind: TileKind::Games,
        title: "JEUX",
        subtitle: "36 Titres · DOOM · Rétro",
        uv_center: [0.1349, 0.4833],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("open_folder_games"),
    },
    TileDef {
        kind: TileKind::TvInputs,
        title: "TV INPUTS",
        subtitle: "HDMI 1   ·   HDMI 2",
        uv_center: [0.1349, 0.2000],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::TvSource("HDMI1"),
    },
    TileDef {
        kind: TileKind::Gaia,
        title: "GAIA",
        subtitle: "OS modules",
        uv_center: [0.8651, 0.7667],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("open_folder_gaia"),
    },
    TileDef {
        kind: TileKind::Settings,
        title: "SETTINGS",
        subtitle: "Paramètres TV",
        uv_center: [0.8651, 0.4833],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::AndroidApp("com.android.tv.settings"),
    },
    TileDef {
        kind: TileKind::Photos,
        title: "PHOTOS / VEILLE",
        subtitle: "Tableau Zen",
        uv_center: [0.8651, 0.2000],
        uv_size: [0.2031, 0.2481],
        launch: LaunchTarget::SystemAction("enter_screensaver"),
    },
];
'@

$shellCode = [regex]::Replace($shellCode, "(?s)pub const HOME_TILES:\s*\[TileDef;\s*8\]\s*=\s*\[.*?\];", $newTiles)
Write-Utf8NoBom $shellPath $shellCode
Write-Host "  [OK] HOME_TILES recalibré." -ForegroundColor Green

# ==============================================================================
# [2/3] Remplacement de la section Shaders Vivants + UI dans src/renderer.rs
# ==============================================================================
Write-Host "`n=== [2/3] Mise à jour cinématographique & typographique de src/renderer.rs ===" -ForegroundColor Cyan

$rendPath = Join-Path $Root "src\renderer.rs"
Copy-Item $rendPath "$rendPath.bak_polish" -Force
$rendCode = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)

# Vérifie si le fichier est déjà enrichi
if (-not $rendCode.Contains("ICON_GEAR")) {
    $marker = "// ============================================================================\r?\n// (?:SHADERS VIVANTS 6 PHASES|PIPELINE 3 PASSES)"
    $m = [regex]::Match($rendCode, $marker)
    if ($m.Success) {
        $rendCode = $rendCode.Substring(0, $m.Index).TrimEnd()
    }
    Write-Utf8NoBom $rendPath "$rendCode`r`n$polishedSection`r`n"
}
Write-Host "  [OK] src/renderer.rs validé et à jour." -ForegroundColor Green


# ==============================================================================
# [3/3] Compilation Rust ARMv7 (--lib) & APK Gradle (+ déploiement optionnel)
# ==============================================================================
Write-Host "`n=== [3/3] Compilation ARMv7 & Assemblage APK ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust ARMv7." }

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

if ($Deploy) {
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv install -r -t $Apk
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity"
    Start-Sleep -Seconds 3
    $pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
    Write-Host "  PID actif : $pidVal" -ForegroundColor Green
    adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS|Native Heap"
}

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

$rendPath = Join-Path $Root "src\renderer.rs"
if (-not (Test-Path $rendPath)) { throw "Fichier introuvable : $rendPath" }

Write-Host "=== [1/3] Affinage haute finesse du fond LIVE_LANDSCAPE_FRAG (0 discard) ===" -ForegroundColor Cyan
Copy-Item $rendPath "$rendPath.bak_antipixel" -Force
$rendCode = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)

# 1. Passe le tampon paysage de 480x270 à 960x540 (fini les gros pixels sur le fond)
$rendCode = [regex]::Replace($rendCode, 'pub const BLUR_W:\s*i32\s*=\s*\d+;', 'pub const BLUR_W: i32 = 960;')
$rendCode = [regex]::Replace($rendCode, 'pub const BLUR_H:\s*i32\s*=\s*\d+;', 'pub const BLUR_H: i32 = 540;')

# 2. Grille d'étoiles plus fine et douce
$rendCode = $rendCode.Replace(
    'vec2 s_grid = floor(uv * vec2(170.0, 95.0));',
    'vec2 s_grid = floor(uv * vec2(420.0, 236.0));'
)
$rendCode = $rendCode.Replace(
    'vec2 s_local = fract(uv * vec2(170.0, 95.0)) - 0.5;',
    'vec2 s_local = fract(uv * vec2(420.0, 236.0)) - 0.5;'
)

# 3. Ondulations d'eau plus fines (évite les grosses bandes d'eau)
$rendCode = $rendCode.Replace(
    'vec2 wave_uv = vec2(uv.x * 16.0, z_persp * 2.4 - u_time * 0.65);',
    'vec2 wave_uv = vec2(uv.x * 48.0, z_persp * 5.5 - u_time * 0.65);'
)
$rendCode = $rendCode.Replace(
    'float w_x = (vnoise(wave_uv) - 0.5) * 0.014 * smoothstep(0.0, 0.35, depth);',
    'float w_x = (vnoise(wave_uv) - 0.5) * 0.008 * smoothstep(0.0, 0.35, depth);'
)
$rendCode = $rendCode.Replace(
    'float w_y = (vnoise(wave_uv * 1.7 + vec2(3.1, u_time * 0.4)) - 0.5) * 0.018 * depth;',
    'float w_y = (vnoise(wave_uv * 1.7 + vec2(3.1, u_time * 0.4)) - 0.5) * 0.010 * depth;'
)

# 4. Pétales de sakura plus fins et plus détaillés
$rendCode = $rendCode.Replace(
    'float petals = fbm3(bp * vec2(38.0, 26.0) + vec2(0.0, sway * 10.0));',
    'float petals = fbm3(bp * vec2(78.0, 54.0) + vec2(0.0, sway * 12.0));'
)
$rendCode = $rendCode.Replace(
    'float blossom = smoothstep(0.46, 0.66, petals) * cluster_zone;',
    'float blossom = smoothstep(0.49, 0.72, petals) * cluster_zone;'
)

# 5. Neige plus fine (flocons plus petits et plus nombreux)
$rendCode = $rendCode.Replace(
    'float sc = (layer == 0) ? 26.0 : 42.0;',
    'float sc = (layer == 0) ? 58.0 : 92.0;'
)

Write-Utf8NoBom $rendPath $rendCode
Write-Host "  [OK] src/renderer.rs mis à jour (tampon 960x540 + détails fins)." -ForegroundColor Green

Write-Host "`n=== [2/3] Compilation Rust ARMv7 & APK Gradle ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust ARMv7." }

if (Test-Path (Join-Path $Root "fast_package_apk.py")) {
    python (Join-Path $Root "fast_package_apk.py")
    if ($LASTEXITCODE -ne 0) { throw "Échec packaging fast APK." }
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
    Write-Host "`n=== [3/3] Purge shader_cache & Déploiement sur TV TCL ($Tv) ===" -ForegroundColor Cyan
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv shell "run-as $Pkg rm -rf files/shader_cache/*"
    adb -s $Tv install -r -t $Apk | Out-Null
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
    Start-Sleep -Seconds 4
    adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS:|Code:|Native Heap:"
    adb -s $Tv logcat -d | Select-String "GAIA-PERF|GAIA-GLSL|FATAL" | Select-Object -Last 6
}

<#
.SYNOPSIS
    Compilation ARMv7 (NEON/VFPv4), build APK Android TV et déploiement ADB vers la TV TCL (Realtek RTD2875P).
#>
[CmdletBinding()]
param(
    [string]$TvIp = "192.168.2.16",
    [int]$AdbPort = 5555,
    [string]$PackageName = "org.gaiatv.gaia",
    [string]$MainActivity = "org.gaiatv.gaia.MainActivity"
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$RootDir = if ($PSScriptRoot) { $PSScriptRoot } else { Get-Location }

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName

$env:NDK_HOME         = $Ndk
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk

$TvTarget = "$TvIp`:$AdbPort"
$GradleBat = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat"
if (-not (Test-Path $GradleBat)) { $GradleBat = Join-Path $RootDir "gradlew.bat" }

Write-Host "`n=== [1/4] Compilation Rust ARMv7 (armv7-linux-androideabi) ===" -ForegroundColor Cyan
Set-Location $RootDir
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec de la compilation Rust release." }
Write-Host "  [OK] Compilation Rust terminée." -ForegroundColor Green

Write-Host "`n=== [2/4] Assemblage APK Android TV ===" -ForegroundColor Cyan
& $GradleBat assembleDebug --no-daemon
if ($LASTEXITCODE -ne 0) { throw "Échec de l'assemblage Gradle." }

$ApkFile = Get-ChildItem -Path (Join-Path $RootDir "app\build\outputs\apk\debug") -Filter "*.apk" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
if (-not $ApkFile) { throw "APK introuvable après build Gradle." }
Write-Host "  [OK] APK prêt : $($ApkFile.FullName)" -ForegroundColor Green

Write-Host "`n=== [3/4] Connexion ADB & Préparation Dossiers (Quota 11 Go) ===" -ForegroundColor Cyan
adb connect $TvTarget | Out-Null
adb -s $TvTarget wait-for-device
$RemoteBase = "/sdcard/Android/data/$PackageName/files"
adb -s $TvTarget shell "mkdir -p '$RemoteBase/wads' '$RemoteBase/saves' '$RemoteBase/cache'"

Write-Host "`n=== [4/4] Installation, Lancement & Vérification RAM (Budget < 35 Mo) ===" -ForegroundColor Cyan
adb -s $TvTarget shell "am force-stop $PackageName"
adb -s $TvTarget install -r $ApkFile.FullName
adb -s $TvTarget logcat -c
adb -s $TvTarget shell "am start -n '$PackageName/$MainActivity'"
Start-Sleep -Seconds 3

$pidVal = (adb -s $TvTarget shell "pidof $PackageName").Trim()
if ([string]::IsNullOrWhiteSpace($pidVal)) {
    Write-Warning "Le processus $PackageName n'est pas actif après démarrage."
} else {
    Write-Host "PID actif ($PackageName) : $pidVal" -ForegroundColor Green
}

adb -s $TvTarget shell "dumpsys meminfo $PackageName | grep -E 'TOTAL PSS|Native Heap' | head -n 5"
Write-Host "  [OK] Déploiement GAIA-TV OS Final terminé." -ForegroundColor Green

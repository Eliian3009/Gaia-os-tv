#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Root   = "C:\GAIA-TV\gaia-native",
    [string]$Tv     = "192.168.2.16:5555",
    [string]$Pkg    = "org.gaiatv.gaia",
    [string]$Gradle = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat",
    [string]$IcsUrl = "",
    [switch]$Deploy,
    [switch]$LockLauncher,
    [switch]$Debloat,
    [switch]$RestoreBloat
)

$ErrorActionPreference = "Continue"

if (-not (Test-Path $Root)) { throw "Dossier projet introuvable : $Root" }
Set-Location $Root

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$env:NDK_HOME         = $Ndk
$env:ANDROID_NDK_HOME = $Ndk

Write-Host "=== [1/3] Compilation Rust ARMv7 (armeabi-v7a) ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust ARMv7." }

Write-Host "`n=== [2/3] Assemblage APK Gradle ===" -ForegroundColor Cyan
if (Test-Path $Gradle) {
    & $Gradle -p $Root assembleDebug --no-daemon
} elseif (Test-Path (Join-Path $Root "gradlew.bat")) {
    & (Join-Path $Root "gradlew.bat") assembleDebug --no-daemon
} else {
    gradle -p $Root assembleDebug --no-daemon
}
if ($LASTEXITCODE -ne 0) { throw "Échec Gradle assembleDebug." }

$Apk = Get-ChildItem (Join-Path $Root "app\build\outputs\apk\debug\*.apk") |
       Sort-Object LastWriteTime -Descending |
       Select-Object -First 1 -ExpandProperty FullName
Write-Host "  [OK] APK prêt : $Apk" -ForegroundColor Green

# ==============================================================================
# [3/3] Déploiement, Verrouillage OS & Debloat Réversible sur TV TCL
# ==============================================================================
if ($Deploy -or $LockLauncher -or $Debloat -or $RestoreBloat) {
    Write-Host "`n=== [3/3] Connexion ADB à la TV TCL ($Tv) ===" -ForegroundColor Cyan
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device

    if ($Deploy) {
        adb -s $Tv shell am force-stop $Pkg
        adb -s $Tv install -r -t $Apk
        if ($IcsUrl -ne "") {
            adb -s $Tv shell "run-as $Pkg sh -c `"echo '$IcsUrl' > files/calendar_ics_url.txt`""
            adb -s $Tv shell "echo '$IcsUrl' > /sdcard/calendar_ics_url.txt"
            Write-Host "  [OK] URL Google Calendar (.ics) injectée." -ForegroundColor Green
        }
    }

    if ($LockLauncher) {
        Write-Host "  Verrouillage GAIA-TV OS au démarrage & performances Realtek..." -ForegroundColor Yellow
        adb -s $Tv shell "settings put global window_animation_scale 0"
        adb -s $Tv shell "settings put global transition_animation_scale 0"
        adb -s $Tv shell "settings put global animator_duration_scale 0"
        adb -s $Tv shell "cmd power set-fixed-performance-mode-enabled true 2>/dev/null"
        adb -s $Tv shell "pm disable-user --user 0 com.google.android.apps.tv.launcherx 2>/dev/null"
        adb -s $Tv shell "cmd package set-home-activity '$Pkg/.MainActivity' 2>/dev/null"
        adb -s $Tv shell "settings put secure enabled_accessibility_services '$Pkg/$Pkg.GaiaHomeInterceptorService'"
        adb -s $Tv shell "settings put secure accessibility_enabled 1"
    }

    $SafeBloatPkgs = @(
        "com.google.android.feedback",
        "com.google.android.marvin.talkback",
        "com.google.android.partnersetup",
        "com.tcl.tbrowser",
        "com.tcl.partnercustomizer"
    )
    if ($Debloat) {
        Write-Host "  Debloat TCL/Google réversible (libération RAM)..." -ForegroundColor Yellow
        foreach ($bp in $SafeBloatPkgs) {
            adb -s $Tv shell "pm disable-user --user 0 $bp 2>/dev/null" | Out-Null
        }
    }
    if ($RestoreBloat) {
        Write-Host "  Restauration des paquets système..." -ForegroundColor Yellow
        adb -s $Tv shell "pm enable com.google.android.apps.tv.launcherx 2>/dev/null" | Out-Null
        foreach ($bp in $SafeBloatPkgs) {
            adb -s $Tv shell "pm enable $bp 2>/dev/null" | Out-Null
        }
    }

    if ($Deploy -or $LockLauncher) {
        adb -s $Tv logcat -c
        adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
        Start-Sleep -Seconds 3
        $pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
        Write-Host "  PID actif : $pidVal" -ForegroundColor Green
        adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS|Native Heap"
    }
}

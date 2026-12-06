#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Root   = "C:\GAIA-TV\gaia-native",
    [string]$Tv     = "192.168.2.16:5555",
    [string]$Pkg    = "org.gaiatv.gaia",
    [string]$Gradle = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat",
    [switch]$Deploy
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

if ($Deploy) {
    Write-Host "`n=== [3/3] Déploiement et Vérification sur TV TCL ($Tv) ===" -ForegroundColor Cyan
    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv install -r -t $Apk
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity"
    Start-Sleep -Seconds 3
    $pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
    Write-Host "  [SUCCÈS] GAIA-TV OS actif (PID: $pidVal)" -ForegroundColor Green
    adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS|Native Heap"
    adb -s $Tv logcat -d | Select-String "GAIA-SHADER-CACHE|GAIA-APPS|GAIA|GLSL|FATAL" | Select-Object -Last 15
}

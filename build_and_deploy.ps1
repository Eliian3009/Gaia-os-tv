$ErrorActionPreference = "Stop"
$Root      = "C:\GAIA-TV\gaia-native"
$Tv        = "192.168.2.16:5555"
$Pkg       = "org.gaiatv.gaia"
$Gradle    = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat"

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$env:NDK_HOME         = $Ndk
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk

Set-Location $Root

foreach ($abi in @('armeabi-v7a','arm64-v8a')) {
    $target = if ($abi -eq 'armeabi-v7a') { 'armv7-linux-androideabi' } else { 'aarch64-linux-android' }
    Write-Host "=== [1/3] Compilation Rust $abi (Release) ===" -ForegroundColor Cyan
    Remove-Item "$Root\target\$target\release\libgaia.so" -Force -ErrorAction SilentlyContinue
    Remove-Item "$Root\app\src\main\jniLibs\$abi\libgaia.so" -Force -ErrorAction SilentlyContinue
    cargo ndk -t $abi -P 26 -o "app\src\main\jniLibs" build --release --lib
    if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust $abi." }
    if (-not (Test-Path "$Root\app\src\main\jniLibs\$abi\libgaia.so")) { throw "libgaia.so absent pour $abi." }
}

Write-Host "=== [2/3] Assemblage APK Gradle ===" -ForegroundColor Cyan
Remove-Item "$Root\app\build\outputs\apk\debug\*.apk" -Force -ErrorAction SilentlyContinue
& $Gradle assembleDebug --no-daemon --rerun-tasks
if ($LASTEXITCODE -ne 0) { throw "Échec Gradle." }
$apk = (Get-ChildItem "$Root\app\build\outputs\apk\debug\*.apk" | Select-Object -First 1).FullName

Write-Host "=== [3/3] Déploiement et Lancement TV ($Tv) ===" -ForegroundColor Cyan
adb connect $Tv | Out-Null
adb -s $Tv shell am force-stop $Pkg
adb -s $Tv install -r $apk | Out-Null
adb -s $Tv logcat -c
adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
Start-Sleep -Seconds 3

$pidRaw = adb -s $Tv shell pidof $Pkg
$pidVal = if ($pidRaw) { $pidRaw.Trim() } else { "" }
if ($pidVal) {
    Write-Host "[SUCCÈS] GAIA-TV OS actif sur TV — PID : $pidVal" -ForegroundColor Green
    $bootLogs = adb -s $Tv logcat -d --pid=$pidVal
    $hudOk = ($bootLogs | Select-String "GAIA-HUD-ETC2" | Measure-Object).Count -ge 2
    if ($hudOk) {
        Write-Host "[OK] Atlas HUD ETC2 chargés en VRAM" -ForegroundColor Green
    } else {
        Write-Host "[ATTENTION] Atlas HUD ETC2 non détectés dans les logs !" -ForegroundColor Yellow
    }
    $safeMode = $bootLogs | Select-String "GAIA-SAFE-MODE|GAIA-FAILSAFE-TRIGGERED|RecreationAttempt"
    if ($safeMode) {
        Write-Host "[ALERTE] Watchdog Safe Mode / RecreationAttempt détecté :" -ForegroundColor Red
        $safeMode | ForEach-Object { Write-Host "  $_" -ForegroundColor Red }
    }
    $fatalLogs = $bootLogs | Select-String "panic|GLSL|FATAL|AndroidRuntime|UnsatisfiedLinkError"
    if ($fatalLogs) {
        Write-Host "[ERREUR] Erreurs critiques détectées :" -ForegroundColor Red
        $fatalLogs | Select-Object -Last 10 | ForEach-Object { Write-Host "  $_" -ForegroundColor Red }
        throw "Déploiement instable : erreurs détectées dans logcat."
    }
} else {
    Write-Host "[ERREUR] L'application a planté — logs :" -ForegroundColor Red
    adb -s $Tv logcat -d | Select-String "panic|GLSL|FATAL|AndroidRuntime|UnsatisfiedLinkError" | Select-Object -Last 25
    throw "Échec lancement GAIA-TV OS sur TV."
}

param(
    [switch]$SkipC,
    [switch]$LockHome
)

$ErrorActionPreference = "Stop"
$Root   = "C:\GAIA-TV\gaia-native"
$Tv     = "192.168.2.16:5555"
$Pkg    = "org.gaiatv.gaia"
$Gradle = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat"

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$env:NDK_HOME         = $Ndk
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk

Set-Location $Root
New-Item -ItemType Directory -Force -Path "$Root\app\src\main\jniLibs\armeabi-v7a" | Out-Null

if (-not $SkipC -and (Test-Path "$Root\c_src\gaia_doom_bridge.c")) {
    Write-Host "`n=== [1/5] Compilation Couche C ARMv7 (libdoom1993.so) ===" -ForegroundColor Cyan
    $Clang = "$Ndk\toolchains\llvm\prebuilt\windows-x86_64\bin\armv7a-linux-androideabi26-clang.cmd"
    $cFiles = @(Get-ChildItem "$Root\c_src\doomgeneric\*.c" -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
    $cFiles += "$Root\c_src\gaia_doom_bridge.c"
    if (Test-Path "$Root\c_src\gaia_sys_c.c") { $cFiles += "$Root\c_src\gaia_sys_c.c" }

    & $Clang -O3 -shared -fPIC -std=c99 -DDOOMGENERIC_RESX=640 -DDOOMGENERIC_RESY=400 `
        -I"$Root\c_src\doomgeneric" @cFiles -lm `
        -o "$Root\app\src\main\jniLibs\armeabi-v7a\libdoom1993.so"
    if ($LASTEXITCODE -ne 0) { throw "Échec compilation C (libdoom1993.so)." }
}

Write-Host "`n=== [2/5] Compilation Cœur Rust ARMv7 (libgaia.so) ===" -ForegroundColor Cyan
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
cargo ndk -t armeabi-v7a -P 31 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec compilation Rust (libgaia.so)." }

Write-Host "`n=== [3/5] Assemblage APK via Gradle ===" -ForegroundColor Cyan
& $Gradle assembleDebug --no-daemon
if ($LASTEXITCODE -ne 0) { throw "Échec Gradle." }

# Fast-package pour alignement 4-octets mmap et signature propre
if (Test-Path "$Root\fast_package_apk.py") {
    python "$Root\fast_package_apk.py"
    $apk = "$Root\app\build\outputs\apk\debug\app-debug-fast.apk"
} else {
    $apk = (Get-ChildItem "$Root\app\build\outputs\apk\debug\*.apk" | Select-Object -First 1).FullName
}

Write-Host "`n=== [4/5] Déploiement ADB sur la TV TCL ($Tv) ===" -ForegroundColor Cyan
adb connect $Tv | Out-Null
adb -s $Tv shell am force-stop $Pkg
adb -s $Tv install -r $apk | Out-Null

if ($LockHome) {
    adb -s $Tv shell settings put secure enabled_accessibility_services "$Pkg/$Pkg.GaiaHomeInterceptorService"
    adb -s $Tv shell settings put secure accessibility_enabled 1
    adb -s $Tv shell cmd package set-home-activity "$Pkg/.MainActivity"
}

adb -s $Tv logcat -c
adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
Start-Sleep -Seconds 3

Write-Host "`n=== [5/5] Audit Matériel : PID, RAM (< 35 Mo), FPS & Logs ===" -ForegroundColor Green
$pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
Write-Host "PID actif : $pidVal" -ForegroundColor Yellow

adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS|Native Heap|GL mtrack"
adb -s $Tv shell dumpsys gfxinfo $Pkg | Select-String "Total frames|Janky|90th|95th"
adb -s $Tv logcat -d | Select-String "GAIA|SOLAR_GLOBE|GLSL|FATAL|panic" | Select-Object -Last 20

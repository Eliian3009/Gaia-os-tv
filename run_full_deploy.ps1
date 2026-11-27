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

Write-Host "`n=== [1/4] Compilation Rust Release ARMv7 (libgaia.so) ===" -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) { throw "Échec de la compilation Rust release." }

Write-Host "`n=== [2/4] Assemblage Rapide de l'APK (zipalign + apksigner) ===" -ForegroundColor Cyan
python "$Root\fast_package_apk.py"
if ($LASTEXITCODE -ne 0) { throw "Échec de l'assemblage de l'APK." }

$apk = "$Root\app\build\outputs\apk\debug\app-debug-fast.apk"

Write-Host "`n=== [3/4] Installation et lancement sur la TV ($Tv) ===" -ForegroundColor Cyan
adb connect $Tv | Out-Null
adb -s $Tv wait-for-device
adb -s $Tv shell am force-stop $Pkg
adb -s $Tv install -r -t $apk | Out-Null
adb -s $Tv logcat -c
adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
Start-Sleep -Seconds 3

Write-Host "`n=== [4/4] Vérification du processus et des logs ===" -ForegroundColor Cyan
$pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
if ([string]::IsNullOrWhiteSpace($pidVal)) {
    Write-Warning "Le processus $Pkg n'est pas actif après démarrage."
} else {
    Write-Host "PID actif ($Pkg) : $pidVal" -ForegroundColor Green
}

adb -s $Tv logcat -d | Select-String -Pattern "GAIA-|GLSL|doom|panic|FATAL|AndroidRuntime" | Select-Object -Last 40

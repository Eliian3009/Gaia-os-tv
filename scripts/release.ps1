param(
    [string]$TvIp = "192.168.2.16",
    [string]$AdbSerial = "192.168.2.16:5555",
    [string]$CaptureOut = "",
    [switch]$SkipTv,
    [switch]$SkipTests,
    [switch]$SkipNdk
)

[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Manifest = Join-Path $Root "Cargo.toml"
$Sdk = Join-Path $env:LOCALAPPDATA "Android\Sdk"
$Ndk = (Get-ChildItem (Join-Path $Sdk "ndk") -Directory | Sort-Object Name -Descending | Select-Object -First 1).FullName

$env:ANDROID_HOME = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$env:NDK_HOME = $Ndk

Push-Location $Root
try {
    $swTotal = [System.Diagnostics.Stopwatch]::StartNew()
    Write-Host "=== [1/6] Clippy Windows + Android NDK (-D warnings) ===" -ForegroundColor Cyan
    & cargo clippy --manifest-path $Manifest --workspace --lib -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "Échec Clippy Windows" }

    & cargo ndk -t armeabi-v7a -P 26 clippy --manifest-path $Manifest --workspace --lib -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "Échec Clippy Android NDK" }

    if (-not $SkipTests) {
        Write-Host "=== [2/6] Tests unitaires Rust + Golden + JVM CommandDispatcher ===" -ForegroundColor Cyan
        & cargo test --manifest-path $Manifest --workspace -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw "Échec cargo test" }

        $jout = Join-Path $env:TEMP "gaia_release_jvm_test"
        Remove-Item $jout -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Path $jout | Out-Null
        & javac -d $jout `
            (Join-Path $Root "app\src\main\java\org\gaiatv\gaia\GaiaCmd.java") `
            (Join-Path $Root "app\src\main\java\org\gaiatv\gaia\CommandDispatcher.java") `
            (Join-Path $Root "app\src\test\java\org\gaiatv\gaia\CommandDispatcherJvmTest.java")
        if ($LASTEXITCODE -ne 0) { throw "Échec compilation JVM test" }
        & java -cp $jout org.gaiatv.gaia.CommandDispatcherJvmTest
        if ($LASTEXITCODE -ne 0) { throw "Échec CommandDispatcherJvmTest" }
    }

    if (-not $SkipNdk) {
        Write-Host "=== [3/6] Compilation Rust multi-ABI (armeabi-v7a + arm64-v8a) ===" -ForegroundColor Cyan
        & cargo ndk -t armeabi-v7a -t arm64-v8a -P 26 -o (Join-Path $Root "app\src\main\jniLibs") build --manifest-path $Manifest --release --lib
        if ($LASTEXITCODE -ne 0) { throw "Échec cargo ndk build --release" }
    }

    Write-Host "=== [4/6] Packaging & Signature Release APK (R8) ===" -ForegroundColor Cyan
    & (Join-Path $Root "sign_release.ps1")
    if ($LASTEXITCODE -ne 0) { throw "Échec sign_release.ps1" }

    $apkSrc = Join-Path $Root "app\build\outputs\apk\release\app-release.apk"
    $apkDst = Join-Path $Root "dist\app-release.apk"
    Copy-Item -Force $apkSrc $apkDst
    $apkBytes = (Get-Item $apkDst).Length
    $apkHash = (Get-FileHash -Algorithm SHA256 $apkDst).Hash.ToLower()
    [System.IO.File]::WriteAllText(
        (Join-Path $Root "dist\SHA256SUMS"),
        "$apkHash  app-release.apk`n",
        [System.Text.UTF8Encoding]::new($false)
    )
    Write-Host "DIST APK: $apkDst ($apkBytes octets, SHA-256 $apkHash)" -ForegroundColor Green

    if (-not $SkipTv) {
        Write-Host "=== [5/6] Déploiement & Qualification Live TV ($AdbSerial) ===" -ForegroundColor Cyan
        & adb connect $AdbSerial
        & adb -s $AdbSerial install -r $apkSrc
        if ($LASTEXITCODE -ne 0) { throw "Échec adb install -r" }
        & adb -s $AdbSerial shell am force-stop org.gaiatv.gaia | Out-Null
        & adb -s $AdbSerial shell am start -n org.gaiatv.gaia/.MainActivity | Out-Null
        Start-Sleep -Seconds 6

        & (Join-Path $Root "scripts\tv_smoke.ps1") -TvIp $TvIp -AdbSerial $AdbSerial -FullMetrics
        if ($LASTEXITCODE -ne 0) { throw "Échec tv_smoke.ps1 -FullMetrics" }

        Write-Host "=== [6/6] Capture d'écran TV ===" -ForegroundColor Cyan
        $pngPath = if ($CaptureOut) { $CaptureOut } else { Join-Path $env:TEMP "gaia_release_verify.png" }
        & adb -s $AdbSerial shell screencap -p /data/local/tmp/gaia_release_verify.png
        & adb -s $AdbSerial pull /data/local/tmp/gaia_release_verify.png $pngPath
        & adb -s $AdbSerial shell rm -f /data/local/tmp/gaia_release_verify.png
        Write-Host "CAPTURE TV: $pngPath ($((Get-Item $pngPath).Length) octets)" -ForegroundColor Green
    }

    $swTotal.Stop()
    Write-Host "=== RELEASE PIPELINE SUCCÈS en $([math]::Round($swTotal.Elapsed.TotalSeconds, 1))s ===" -ForegroundColor Green
} finally {
    Pop-Location
}

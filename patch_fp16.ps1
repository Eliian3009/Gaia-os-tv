$ErrorActionPreference = "Continue"

$Root      = "C:\GAIA-TV\gaia-native"
$BentoPath = "$Root\src\bento_renderer.rs"
$RendPath  = "$Root\src\renderer.rs"
$Gradle    = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat"
$Apk       = "$Root\app\build\outputs\apk\debug\app-debug.apk"
$Tv        = "192.168.2.16:5555"
$Pkg       = "org.gaiatv.gaia"
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

Set-Location $Root

function Patch-FragMediump {
    param([string]$Path, [int[]]$TargetLines)
    if (-not (Test-Path "$Path.bak_fp16")) {
        Copy-Item $Path "$Path.bak_fp16" -Force
    }
    $lines = [System.IO.File]::ReadAllLines($Path, $Utf8NoBom)
    $patched = 0
    foreach ($ln in $TargetLines) {
        $idx = $ln - 1
        if ($idx -ge 0 -and $idx -lt $lines.Length -and $lines[$idx] -match 'precision highp float;') {
            $lines[$idx] = $lines[$idx] -replace 'precision highp float;', 'precision mediump float;'
            $patched++
            $maxJ = [Math]::Min($idx + 26, $lines.Length)
            for ($j = $idx + 1; $j -lt $maxJ; $j++) {
                if ($lines[$j] -match '^\s*uniform\s+float\s+u_time\s*;') {
                    $lines[$j] = $lines[$j] -replace 'uniform\s+float\s+u_time', 'uniform highp float u_time'
                    break
                }
            }
        }
    }
    [System.IO.File]::WriteAllLines($Path, $lines, $Utf8NoBom)
    return $patched
}

# 1. Passage en FP16 (mediump) sans perte visuelle
$p1 = Patch-FragMediump -Path $BentoPath -TargetLines @(267, 677)
$p2 = Patch-FragMediump -Path $RendPath -TargetLines @(1905)
Write-Host "[1/4] Shaders FP16 appliques : bento_renderer.rs ($p1), renderer.rs ($p2)." -ForegroundColor Green

# 2. Compilation release ARMv7
Write-Host "[2/4] Compilation Rust ARMv7 (libgaia.so)..." -ForegroundColor Cyan
cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERREUR] Echec compilation Rust." -ForegroundColor Red
    exit 1
}

# 3. Assemblage APK Gradle
Write-Host "[3/4] Assemblage APK Gradle..." -ForegroundColor Cyan
& $Gradle assembleDebug --no-daemon
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERREUR] Echec Gradle." -ForegroundColor Red
    exit 1
}

# 4. Purge du cache binaire PowerVR, deploiement et mesure FPS
Write-Host "[4/4] Deploiement et mesure GAIA-PERF sur $Tv..." -ForegroundColor Cyan
adb connect $Tv | Out-Null
adb -s $Tv shell am force-stop $Pkg
adb -s $Tv shell "run-as $Pkg rm -rf files/shader_cache/*" 2>$null
adb -s $Tv install -r $Apk
adb -s $Tv logcat -c
adb -s $Tv shell am start -W -n "$Pkg/.MainActivity"
Start-Sleep -Seconds 6

adb -s $Tv logcat -d | Select-String "GAIA-PERF|GLSL|ERROR" | Select-Object -Last 10
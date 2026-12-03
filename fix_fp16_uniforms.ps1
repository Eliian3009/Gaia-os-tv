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

function Align-ShaderUniformsHighp {
    param([string]$Path, [int[]]$ShaderStartLines)
    $lines = [System.IO.File]::ReadAllLines($Path, $Utf8NoBom)
    $count = 0
    foreach ($ln in $ShaderStartLines) {
        $startIdx = $ln - 1
        if ($startIdx -lt 0 -or $startIdx -ge $lines.Length) { continue }
        for ($j = $startIdx + 1; $j -lt $lines.Length; $j++) {
            # Arrêter dès l'entrée de main() ou la fin de la chaîne GLSL
            if ($lines[$j] -match '^\s*void\s+main\s*\(' -or $lines[$j] -match '^\s*"#;') {
                break
            }
            if ($lines[$j] -match '^\s*uniform\s+(float|vec2|vec3|vec4|mat2|mat3|mat4)\b') {
                $lines[$j] = $lines[$j] -replace 'uniform\s+(float|vec2|vec3|vec4|mat2|mat3|mat4)\b', 'uniform highp $1'
                $count++
            }
        }
    }
    [System.IO.File]::WriteAllLines($Path, $lines, $Utf8NoBom)
    return $count
}

# 1. Aligner les uniforms en highp dans les 3 fragment shaders mediump
$c1 = Align-ShaderUniformsHighp -Path $BentoPath -ShaderStartLines @(267, 677)
$c2 = Align-ShaderUniformsHighp -Path $RendPath  -ShaderStartLines @(1905)
Write-Host "[1/4] Uniforms alignes en highp : bento_renderer.rs ($c1), renderer.rs ($c2)." -ForegroundColor Green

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

# 4. Purge cache shader PowerVR, installation et mesure FPS
Write-Host "[4/4] Deploiement et mesure GAIA-PERF sur $Tv..." -ForegroundColor Cyan
adb connect $Tv | Out-Null
adb -s $Tv shell am force-stop $Pkg
adb -s $Tv shell "run-as $Pkg rm -rf files/shader_cache/*" 2>$null
adb -s $Tv logcat -c
adb -s $Tv install -r $Apk
adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
Start-Sleep -Seconds 8

Write-Host "`n=== Logs GLSL / GAIA-PERF ===" -ForegroundColor Cyan
adb -s $Tv logcat -d | Select-String "GAIA-PERF|GLSL|E GAIA" | Select-Object -Last 12
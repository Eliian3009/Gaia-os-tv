#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Root = "C:\GAIA-TV\gaia-native",
    [string]$Tv   = "192.168.2.16:5555",
    [string]$Pkg  = "org.gaiatv.gaia",
    [switch]$Deploy
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$rendPath = Join-Path $Root "src\renderer.rs"
if (-not (Test-Path $rendPath)) {
    throw "Fichier introuvable : $rendPath"
}

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$env:NDK_HOME         = $Ndk
$env:ANDROID_NDK_HOME = $Ndk

$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
Copy-Item $rendPath "$rendPath.bak_weather3d" -Force
$raw = [System.IO.File]::ReadAllText($rendPath, $Utf8NoBom)
$norm = $raw.Replace("`r`n", "`n")

$startMarker = "    // 4: Météo Québec (entre le Mont Fuji et la Tour — en direct Open-Meteo)"
$endMarker   = "    // 5: GAIA Modules (Col 4 haut, réduit)"

$sIdx = $norm.IndexOf($startMarker)
$eIdx = $norm.IndexOf($endMarker)
if ($sIdx -lt 0 -or $eIdx -le $sIdx) {
    throw "Impossible de localiser le bloc Météo Québec dans src/renderer.rs."
}

$replacement = @'
    // 4: Météo Québec (entre le Mont Fuji et la Tour — en direct Open-Meteo)
    {
        let r = &BENTO_TILES[4].rect;
        let x0 = r.x * sx;
        let y0 = r.y * sy;
        fonts.queue_text("Météo Québec", x0 + 28.0 * sx, y0 + 24.0 * sy, 32.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.96]);
        fonts.queue_text("En direct · Open-Meteo", x0 + 28.0 * sx, y0 + 58.0 * sy, 18.0 * sy, vp_w, vp_h, [0.82, 0.85, 0.92, 0.85]);

        fonts.queue_text(
            weather.current_temp_text.as_str(),
            x0 + 32.0 * sx,
            y0 + 104.0 * sy,
            68.0 * sy,
            vp_w,
            vp_h,
            [1.0, 1.0, 1.0, 0.98],
        );
        fonts.queue_text(
            weather.current_condition,
            x0 + 36.0 * sx,
            y0 + 182.0 * sy,
            22.0 * sy,
            vp_w,
            vp_h,
            [0.84, 0.88, 0.96, 0.90],
        );

        let col_w = (r.w - 48.0) / 3.0 * sx;
        for c in 0..3 {
            let day = &weather.days[c];
            let (cond_label, icon_idx, icon_col) = crate::live_weather::wmo_to_label_and_icon(day.wmo_code);
            let col_x = x0 + 24.0 * sx + (c as f32) * col_w;
            let center_x = col_x + col_w * 0.5;

            fonts.queue_text(
                day.label,
                center_x - 36.0 * sx,
                y0 + 218.0 * sy,
                18.0 * sy,
                vp_w,
                vp_h,
                [0.82, 0.86, 0.94, 0.88],
            );
            fonts.queue_icon(
                icon_idx,
                center_x,
                y0 + 276.0 * sy,
                34.0 * sy,
                vp_w,
                vp_h,
                icon_col,
            );
            fonts.queue_text(
                day.temp_text.as_str(),
                center_x - 22.0 * sx,
                y0 + 304.0 * sy,
                22.0 * sy,
                vp_w,
                vp_h,
                [1.0, 1.0, 1.0, 0.96],
            );
            let cond_txt = if weather.ready { day.condition } else { cond_label };
            fonts.queue_text(
                cond_txt,
                center_x - 30.0 * sx,
                y0 + 328.0 * sy,
                14.0 * sy,
                vp_w,
                vp_h,
                [0.76, 0.82, 0.92, 0.85],
            );
        }
    }

'@.Replace("`r`n", "`n")

$updated = $norm.Substring(0, $sIdx) + $replacement + $norm.Substring($eIdx)
[System.IO.File]::WriteAllText($rendPath, $updated.Replace("`n", "`r`n"), $Utf8NoBom)
Write-Host "[OK] Tuile Météo Québec reliée à live_weather.rs dans src/renderer.rs." -ForegroundColor Green

Set-Location $Root

if ($Deploy) {
    Write-Host "`n=== Compilation Rust ARMv7 & Déploiement sur TV TCL ($Tv) ===" -ForegroundColor Cyan
    cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
    if ($LASTEXITCODE -ne 0) { throw "Échec cargo ndk build." }

    if (Test-Path (Join-Path $Root "fast_package_apk.py")) {
        python (Join-Path $Root "fast_package_apk.py")
        if ($LASTEXITCODE -ne 0) { throw "Échec packaging fast APK." }
    } elseif (Test-Path (Join-Path $Root "gradlew.bat")) {
        & (Join-Path $Root "gradlew.bat") assembleDebug --no-daemon
        if ($LASTEXITCODE -ne 0) { throw "Échec Gradle." }
    }

    $Apk = Get-ChildItem (Join-Path $Root "app\build\outputs\apk\debug\*.apk") |
           Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
    Write-Host "  [OK] APK généré : $Apk" -ForegroundColor Green

    adb connect $Tv | Out-Null
    adb -s $Tv wait-for-device
    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv shell "run-as $Pkg rm -rf files/shader_cache/*"
    adb -s $Tv install -r -t $Apk | Out-Null
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
    Start-Sleep -Seconds 4
    $pidRaw = adb -s $Tv shell pidof $Pkg 2>$null
    $pidVal = if ($pidRaw) { ($pidRaw -join " ").Trim() } else { "" }
    Write-Host "  [SUCCÈS] GAIA-TV OS actif avec météo dynamique (PID: $pidVal)" -ForegroundColor Green
    adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS:|Code:|Native Heap:"
    adb -s $Tv logcat -d | Select-String "GAIA-PERF|GAIA-WEATHER|FATAL" | Select-Object -Last 8
}

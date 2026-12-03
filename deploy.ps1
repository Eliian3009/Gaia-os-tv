<#
.SYNOPSIS
    Workflow Maître de GAIA-TV OS — compilation, déploiement TV, sauvegarde Drive.
    Adapté aux noms REELS du projet (vérifié 2026-11-17).
    Cible : Smart TV TCL 4K (RTD2875P / ARMv7 / PowerVR BXE-4-32), package org.gaiatv.gaia.

.EXAMPLE
    .\deploy.ps1              # workflow complet
    .\deploy.ps1 -WhatIf      # dry-run : affiche les étapes sans compiler ni installer
#>
param(
    [switch]$WhatIf,
    [switch]$SkipBuild,
    [switch]$SkipBackup
)
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

# ------------------------------------------------------------------------------
# 0. CONFIGURATION (chemins vérifiés sur le disque)
# ------------------------------------------------------------------------------
$Root = if ($PSScriptRoot) { $PSScriptRoot } else { "C:\GAIA-TV\gaia-native" }
Set-Location $Root

$Tv        = "192.168.2.16:5555"
$Pkg       = "org.gaiatv.gaia"          # VERIFIÉ installé sur la TV (pas com.alienware.jarvistv)
$WadDst    = "/sdcard/Android/data/$Pkg/files/wads"
$Gradle    = "C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat"
$DgDir     = "$Root\doomgeneric_src"
$JniOut    = "$Root\app\src\main\jniLibs\armeabi-v7a"
$SteamBase = "E:\Steam\steamapps\common\Ultimate Doom\base"
$DriveTv   = "C:\Users\sangoku\Mon Drive\Jarvis-Gaia\tv"
$BinName   = "gaia-pc"                  # VERIFIÉ dans le Cargo.toml réel (pas gaia-desktop)

$Sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (-not (Test-Path $Sdk)) { $Sdk = "C:\Users\sangoku\AppData\Local\Android\Sdk" }
$Ndk   = Get-ChildItem "$Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
$Clang = "$Ndk\toolchains\llvm\prebuilt\windows-x86_64\bin\armv7a-linux-androideabi26-clang.cmd"

$env:NDK_HOME         = $Ndk
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

Write-Host "=== CONFIG ===" -ForegroundColor Cyan
Write-Host "  Root   : $Root"
Write-Host "  Tv     : $Tv  (pkg $Pkg)"
Write-Host "  NDK    : $Ndk"
Write-Host "  Drive  : $DriveTv"
if ($WhatIf) { Write-Host "  MODE DRY-RUN (-WhatIf)" -ForegroundColor Yellow }

New-Item -ItemType Directory -Force -Path "$Root\wads", $JniOut | Out-Null

# ------------------------------------------------------------------------------
# PHASE 1 : SYNCHRONISATION DES WADS (Steam / Drive -> local)
# ------------------------------------------------------------------------------
Write-Host "`n=== [1/7] Synchronisation des .WAD ===" -ForegroundColor Cyan
$WadSources = @(
    @{ Src = "$SteamBase\DOOM.WAD";                 Name = "DOOM.WAD" },
    @{ Src = "$SteamBase\doom2\DOOM2.WAD";          Name = "DOOM2.WAD" },
    @{ Src = "$SteamBase\plutonia\PLUTONIA.WAD";    Name = "PLUTONIA.WAD" },
    @{ Src = "$SteamBase\tnt\TNT.WAD";              Name = "TNT.WAD" },
    @{ Src = "$DriveTv\wads\DOOM.WAD";              Name = "DOOM.WAD" },
    @{ Src = "$DriveTv\wads\DOOM2.WAD";             Name = "DOOM2.WAD" }
)
foreach ($w in $WadSources) {
    $targetLocal = "$Root\wads\$($w.Name)"
    if ((Test-Path $w.Src) -and -not (Test-Path $targetLocal)) {
        if ($WhatIf) { Write-Host "  [DRY] copie $($w.Src) -> $targetLocal" -ForegroundColor Yellow }
        else { Copy-Item $w.Src $targetLocal -Force; Write-Host "  -> import $($w.Name)" -ForegroundColor Yellow }
    }
}

# ------------------------------------------------------------------------------
# PHASE 2 : CONNEXION ADB + ARBORESCENCE PRIVEE TV
# ------------------------------------------------------------------------------
Write-Host "`n=== [2/7] Connexion ADB & preparation TV ===" -ForegroundColor Cyan
if ($WhatIf) {
    Write-Host "  [DRY] adb connect $Tv + mkdir wads/doom_saves/cache/hotel_assets" -ForegroundColor Yellow
} else {
    adb connect $Tv | Out-Null
    $state = (adb -s $Tv get-state 2>&1).Trim()
    if ($state -ne "device") { throw "TV injoignable a $Tv (etat: $state)" }
    adb -s $Tv shell mkdir -p $WadDst
    adb -s $Tv shell mkdir -p "/sdcard/Android/data/$Pkg/files/doom_saves"
    adb -s $Tv shell mkdir -p "/sdcard/Android/data/$Pkg/files/cache"
    adb -s $Tv shell mkdir -p "/sdcard/Android/data/$Pkg/files/hotel_assets"

    Get-ChildItem "$Root\wads" -Filter "*.WAD" | ForEach-Object {
        $remoteFile = "$WadDst/$($_.Name)"
        $remoteSize = adb -s $Tv shell "stat -c %s '$remoteFile' 2>/dev/null"
        if (-not $remoteSize -or $remoteSize.Trim() -ne $_.Length.ToString()) {
            Write-Host "  -> push $($_.Name) ($([math]::Round($_.Length/1MB,2)) Mo)" -ForegroundColor Yellow
            adb -s $Tv push $_.FullName $remoteFile | Out-Null
        } else { Write-Host "  [OK] $($_.Name) a jour" -ForegroundColor Green }
    }
}

# ------------------------------------------------------------------------------
# PHASE 3 : COMPILATION C NATIVE (libdoom1993.so)
# ------------------------------------------------------------------------------
Write-Host "`n=== [3/7] Compilation C ARMv7 NEON (libdoom1993.so) ===" -ForegroundColor Cyan
if ($SkipBuild -or $WhatIf) {
    Write-Host "  [SKIP] compilation C (SkipBuild ou WhatIf)" -ForegroundColor Yellow
} elseif (Test-Path "$DgDir\doomgeneric") {
    $cFiles = Get-ChildItem "$DgDir\doomgeneric\*.c" | Where-Object {
        $_.Name -notmatch "sdl|xlib|x11|win|emscripten|allegro|soso|freebsd|linux|ascii"
    } | Select-Object -ExpandProperty FullName
    Remove-Item "$JniOut\libdoom1993.so" -Force -ErrorAction SilentlyContinue
    & $Clang -O3 -march=armv7-a -mfpu=neon -mfloat-abi=softfp -shared -fPIC -std=c99 `
        -DDOOMGENERIC_RESX=640 -DDOOMGENERIC_RESY=400 `
        -I"$DgDir\doomgeneric" $cFiles -lm -o "$JniOut\libdoom1993.so"
    if (Test-Path "$JniOut\libdoom1993.so") { Write-Host "  [OK] libdoom1993.so compile" -ForegroundColor Green }
    else { Write-Host "  [WARN] libdoom1993.so non genere" -ForegroundColor Yellow }
} else {
    Write-Host "  [INFO] sources doomgeneric absentes, binaire existant conserve" -ForegroundColor Gray
}

# ------------------------------------------------------------------------------
# PHASE 4 : COMPILATION RUST CROISEE (libgaia.so) — build.rs sauvegarde
# ------------------------------------------------------------------------------
Write-Host "`n=== [4/7] Compilation croisee Rust ARMv7 (libgaia.so) ===" -ForegroundColor Cyan
if ($SkipBuild -or $WhatIf) {
    Write-Host "  [SKIP] compilation Rust (SkipBuild ou WhatIf)" -ForegroundColor Yellow
} else {
    Remove-Item "$JniOut\libgaia.so" -Force -ErrorAction SilentlyContinue
    # build.rs est DEJA conditionnel (Android -> libdoom1993.so, PC -> lib Windows).
    # Ne PAS l'ecraser : l'ancienne version cassait le build Android (lie static=doom1993_win).
    if (-not (Test-Path "$Root\build.rs")) { throw "build.rs introuvable" }
    cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib
    $compiledSo = "$Root\target\armv7-linux-androideabi\release\libgaia.so"
    if (Test-Path $compiledSo) { Copy-Item $compiledSo "$JniOut\libgaia.so" -Force }
    if (-not (Test-Path "$JniOut\libgaia.so")) { throw "Echec generation libgaia.so (backup build.rs.bak disponible)" }
    Write-Host "  [OK] libgaia.so integre" -ForegroundColor Green
}

# ------------------------------------------------------------------------------
# PHASE 5 : ASSEMBLAGE APK
# ------------------------------------------------------------------------------
Write-Host "`n=== [5/7] Assemblage APK (Gradle) ===" -ForegroundColor Cyan
if ($SkipBuild -or $WhatIf) {
    Write-Host "  [SKIP] Gradle (SkipBuild ou WhatIf)" -ForegroundColor Yellow
} else {
    if (-not (Test-Path $Gradle)) { throw "Gradle introuvable: $Gradle" }
    & $Gradle assembleDebug --no-daemon
    $apk = (Get-ChildItem "$Root\app\build\outputs\apk\debug\*.apk" | Select-Object -First 1).FullName
    if (-not $apk -or -not (Test-Path $apk)) { throw "Aucun APK genere" }
    $apkSize = [math]::Round((Get-Item $apk).Length/1MB,2)
    Write-Host "  [OK] APK ($apkSize Mo)" -ForegroundColor Green
}

# ------------------------------------------------------------------------------
# PHASE 6 : DEPLOIEMENT + LANCEMENT TV
# ------------------------------------------------------------------------------
Write-Host "`n=== [6/7] Deploiement & lancement TV ===" -ForegroundColor Cyan
if ($WhatIf) {
    Write-Host "  [DRY] force-stop, install -r, animations off, am start .MainActivity" -ForegroundColor Yellow
} elseif ($SkipBuild) {
    Write-Host "  [SKIP] install APK (SkipBuild) — test simple du processus en cours" -ForegroundColor Yellow
    $pidVal = (adb -s $Tv shell pidof $Pkg)
    if ($pidVal) { Write-Host "  [OK] deja actif PID $($pidVal.Trim())" -ForegroundColor Green }
} else {
    # --- Verrouillage launcher PROPRE (JAMAIS pm disable-user sur setupwraith :
    #     sur cette TV c'est lui qui porte le serveur ADB -> le desactiver coupe ADB).
    #     set-home-activity designe GAIA comme launcher par defaut sans rien desactiver. ---
    Write-Host "  [HOME] Activation de GAIA comme launcher par defaut (set-home-activity)" -ForegroundColor Yellow
    $homeSet = adb -s $Tv shell "cmd package set-home-activity $Pkg/.MainActivity 2>&1"
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  [WARN] set-home-activity refuse (ROM TCL) — on tentera am start simple" -ForegroundColor Yellow
    }

    adb -s $Tv shell am force-stop $Pkg
    adb -s $Tv install -r $apk | Out-Null
    adb -s $Tv shell settings put global window_animation_scale 0
    adb -s $Tv shell settings put global transition_animation_scale 0
    adb -s $Tv shell settings put global animator_duration_scale 0
    adb -s $Tv shell cmd power set-fixed-performance-mode-enabled true 2>$null
    adb -s $Tv logcat -c
    adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
    Start-Sleep -Seconds 3

    # Verification RESELLEE : GAIA doit etre l'activite RESUMEE (pas un ecran gris setupwraith).
    $resumed = (adb -s $Tv shell "dumpsys activity activities 2>/dev/null | grep -i mResumedActivity | head -1")
    $pidVal = (adb -s $Tv shell pidof $Pkg)
    if ($pidVal) {
        Write-Host "  [SUCCES] GAIA-TV OS actif PID $($pidVal.Trim())" -ForegroundColor Green
        if ($resumed -match "setupwraith|RecoveryActivity") {
            Write-Host "  [WARN] ECRAN GRIS DETECTE : SetupWraith est au premier plan" -ForegroundColor Red
            Write-Host "  -> Relance ciblee :" -ForegroundColor Yellow
            adb -s $Tv shell am start -W -n "$Pkg/.MainActivity" | Out-Null
            Start-Sleep -Seconds 2
            adb -s $Tv shell "dumpsys activity activities 2>/dev/null | grep -i mResumedActivity | head -1"
        } else {
            Write-Host "  [OK] Activite au premier plan: $($resumed.Trim())" -ForegroundColor Green
        }
        adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS:|Native Heap:"
    } else {
        Write-Host "  [WARN] processus absent, crash logs:" -ForegroundColor Yellow
        adb -s $Tv logcat -b crash -d -t 30
    }
}

# ------------------------------------------------------------------------------
# PHASE 7 : SAUVEGARDE AUTOMATIQUE GOOGLE DRIVE (chaque deploiement)
# ------------------------------------------------------------------------------
if (-not $SkipBackup) {
    Write-Host "`n=== [7/7] Sauvegarde Google Drive ===" -ForegroundColor Cyan
    if ($WhatIf) {
        Write-Host "  [DRY] sync src/Cargo.toml/build.rs/deploy.ps1 vers $DriveTv + zip horodate" -ForegroundColor Yellow
    } elseif (Test-Path $DriveTv) {
        $SyncItems = @("src", "Cargo.toml", "build.rs", "deploy.ps1")
        foreach ($item in $SyncItems) {
            $srcPath = "$Root\$item"
            if (Test-Path $srcPath) { Copy-Item $srcPath "$DriveTv\$item" -Recurse -Force }
        }
        Write-Host "  [OK] sources synchronisees" -ForegroundColor Green

        $BackupDir = "$DriveTv\backups"
        New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null
        $timestamp = (Get-Date).ToString("yyyyMMdd_HHmmss")
        $zipPath = "$BackupDir\gaia_tv_backup_$timestamp.zip"

        # Archive avec PRESERVATION de l'arborescence : on passe les dossiers/fichiers
        # directement a Compress-Archive (PAS une liste de fichiers, qui aplatit tout).
        # Exclusion de target/, build/, .gradle/, .git/ via copie intermediaire propre.
        $stageDir = "$env:TEMP\gaia_tv_backup_stage_$timestamp"
        New-Item -ItemType Directory -Force -Path $stageDir | Out-Null
        foreach ($keep in @("src", "app\src\main\java", "app\src\main\AndroidManifest.xml", "app\src\main\assets", "Cargo.toml", "Cargo.lock", "build.rs", "deploy.ps1", "build.gradle", "settings.gradle", "gradle.properties")) {
            $sp = Join-Path $Root $keep
            if (Test-Path $sp) {
                $dp = Join-Path $stageDir $keep
                New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dp) | Out-Null
                Copy-Item $sp $dp -Recurse -Force
            }
        }
        # Compress-Archive sur les ENFANTS du stage : preserve l'arborescence
        # (src/, app/, Cargo.toml...) SANS inclure le dossier stage lui-meme.
        $stageChildren = @(Get-ChildItem -Path $stageDir -Force)
        Compress-Archive -Path $stageChildren.FullName -DestinationPath $zipPath -CompressionLevel Optimal -Force
        Remove-Item $stageDir -Recurse -Force -ErrorAction SilentlyContinue
        $zipSize = [math]::Round((Get-Item $zipPath).Length/1KB,1)
        Write-Host "  [OK] archive: gaia_tv_backup_$timestamp.zip ($zipSize Ko)" -ForegroundColor Green
    } else {
        Write-Host "  [INFO] Drive introuvable ($DriveTv), sauvegarde ignoree" -ForegroundColor Yellow
    }
}

Write-Host "`n=== TERMINE ===" -ForegroundColor Cyan

$ErrorActionPreference = "Stop"
$Tv       = "192.168.2.16:5555"
$Pkg      = "org.gaiatv.gaia"
$LocalRom = Join-Path $env:USERPROFILE "Desktop\rom"
$TvDst    = "/sdcard/Android/data/$Pkg/files/wads"

# 1. Création du dossier 'rom' sur le Bureau
if (-not (Test-Path $LocalRom)) {
    New-Item -ItemType Directory -Path $LocalRom -Force | Out-Null
    Write-Host "[OK] Dossier créé sur le Bureau : $LocalRom" -ForegroundColor Green
} else {
    Write-Host "[INFO] Le dossier existe déjà : $LocalRom" -ForegroundColor Cyan
}

# Création d'un pense-bête dans le dossier
$readmePath = Join-Path $LocalRom "LISEZ_MOI.txt"
if (-not (Test-Path $readmePath)) {
    "Placez ici vos fichiers .WAD (DOOM, Freedoom) ou vos ROMs (.ch8, .zip, etc.) puis relancez le script de synchronisation vers la TV." | Out-File -FilePath $readmePath -Encoding utf8
}

# 2. Connexion ADB et préparation du dossier sur la TV
Write-Host "Connexion à la TV ($Tv)..." -ForegroundColor Yellow
adb connect $Tv | Out-Null
adb -s $Tv shell "mkdir -p '$TvDst'"

# 3. Envoi des fichiers (hors LISEZ_MOI.txt)
$files = Get-ChildItem -Path $LocalRom -File | Where-Object { $_.Name -ne "LISEZ_MOI.txt" }

if ($files.Count -eq 0) {
    Write-Host "[INFO] Aucun jeu/ROM supplémentaire dans $LocalRom pour le moment. Déposez vos fichiers et relancez." -ForegroundColor Yellow
} else {
    foreach ($f in $files) {
        Write-Host "Envoi de $($f.Name) ($([math]::Round($f.Length / 1MB, 2)) Mo)..." -ForegroundColor Cyan
        adb -s $Tv push $f.FullName "$TvDst/$($f.Name)"
    }
    Write-Host "`n[OK] Synchronisation terminée. Fichiers présents sur la TV :" -ForegroundColor Green
}
adb -s $Tv shell "ls -lh '$TvDst'"

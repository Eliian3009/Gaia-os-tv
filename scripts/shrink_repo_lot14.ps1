# Lot 14 — Diagnostic et procédure d'allègement du dépôt Git (< 100 Mio)
# Par défaut en mode -DryRun (aucune opération destructive).
# Avec -Apply : exige confirmation explicite, crée d'abord un miroir de sauvegarde hors dépôt.
param(
    [string]$RepoRoot = "C:\GAIA-TV\gaia-native",
    [string]$BackupMirror = "C:\GAIA-TV\gaia-native-backup.git",
    [switch]$Apply
)
$ErrorActionPreference = "Stop"

Write-Host "=== Taille actuelle du dépôt ($RepoRoot) ===" -ForegroundColor Cyan
git -C $RepoRoot count-objects -vH

$targets = @(
    "assets/diurnal_dandadan_ktx_4k",
    "assets/diurnal_dandadan_v2_ktx_4k",
    "assets/diurnal_ktx",
    "assets/diurnal_ktx_4k"
)

Write-Host "`n=== Dossiers KTX candidats à l'externalisation en GitHub Releases ===" -ForegroundColor Cyan
$totalMb = 0
foreach ($t in $targets) {
    $full = Join-Path $RepoRoot $t
    if (Test-Path $full) {
        $bytes = (Get-ChildItem $full -Recurse -File | Measure-Object -Property Length -Sum).Sum
        $mb = [math]::Round($bytes / 1MB, 2)
        $totalMb += $mb
        Write-Host ("  {0,-38} : {1,7} Mo" -f $t, $mb)
    } else {
        Write-Host ("  {0,-38} : (absent du working tree)" -f $t)
    }
}
Write-Host ("  Total working tree KTX ciblés          : {0,7} Mo" -f [math]::Round($totalMb, 2)) -ForegroundColor Yellow

$ktxSums = Join-Path $RepoRoot "dist_release\SHA256SUMS_KTX.txt"
if (-not (Test-Path $ktxSums)) {
    Write-Warning "Archives KTX non générées : lancez d'abord scripts/package_ktx_release.ps1 et publiez-les sur GitHub Releases !"
}

if (-not $Apply) {
    Write-Host "`n[DRY-RUN] Aucune modification effectuée." -ForegroundColor Green
    Write-Host "Avant d'exécuter -Apply :"
    Write-Host "  1. Vérifier que les ZIP de dist_release/ sont publiés sur GitHub Releases."
    Write-Host "  2. Installer git-filter-repo (pip install git-filter-repo)."
    Write-Host "  3. Lancer : .\scripts\shrink_repo_lot14.ps1 -Apply"
    exit 0
}

Write-Host "`n=== [1/3] Sauvegarde miroir obligatoire : $BackupMirror ===" -ForegroundColor Cyan
if (Test-Path $BackupMirror) {
    throw "Le miroir de sauvegarde existe déjà : $BackupMirror (choisissez un autre chemin)."
}
git clone --mirror $RepoRoot $BackupMirror
if ($LASTEXITCODE -ne 0) { throw "Échec création miroir de sauvegarde." }

Write-Host "=== [2/3] Purge ciblée via git-filter-repo ===" -ForegroundColor Cyan
$argsList = @("filter-repo", "--force")
foreach ($t in $targets) {
    $argsList += "--invert-paths"
    $argsList += "--path"
    $argsList += $t
}
Write-Host ("Commande prête : git " + ($argsList -join " "))
Write-Warning "Opération destructive : réécrit tous les SHA. Exécutez manuellement la commande ci-dessus puis vérifiez git count-objects -vH avant tout push --force."

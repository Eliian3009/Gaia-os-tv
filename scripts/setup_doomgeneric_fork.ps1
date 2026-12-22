# Tâche 12.11 — Fork ozkl/doomgeneric -> Eliian3009/doomgeneric, applique docs/patches/doomgeneric-src.patch
# et met à jour .gitmodules vers le fork. Nécessite une session `gh auth login` valide.
param(
    [string]$RepoRoot = "C:\GAIA-TV\gaia-native",
    [string]$Owner = "Eliian3009",
    [string]$ForkRepo = "doomgeneric"
)
$ErrorActionPreference = "Stop"

Write-Host "=== [1/4] Vérification authentification GitHub CLI ===" -ForegroundColor Cyan
gh auth status
if ($LASTEXITCODE -ne 0) {
    throw "gh non authentifié. Exécutez d'abord : gh auth login"
}

$patchPath = Join-Path $RepoRoot "docs\patches\doomgeneric-src.patch"
if (-not (Test-Path $patchPath)) {
    throw "Patch introuvable : $patchPath"
}

Write-Host "=== [2/4] Création du fork $Owner/$ForkRepo depuis ozkl/doomgeneric ===" -ForegroundColor Cyan
gh repo fork ozkl/doomgeneric --clone=false --remote=false 2>&1 | Out-Host
$forkUrl = "https://github.com/$Owner/$ForkRepo.git"

$tmpDir = Join-Path $env:TEMP "gaia_doomgeneric_fork_work"
if (Test-Path $tmpDir) { Remove-Item $tmpDir -Recurse -Force }
git clone $forkUrl $tmpDir
if ($LASTEXITCODE -ne 0) { throw "Échec clone du fork $forkUrl" }

Write-Host "=== [3/4] Application du patch GAIA et push sur le fork ===" -ForegroundColor Cyan
Push-Location $tmpDir
git apply $patchPath
if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Échec git apply du patch" }
git add -A
git commit -m "chore(gaia): apply doomgeneric-src.patch for GAIA-TV OS"
git push origin HEAD
if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Échec push sur le fork" }
$forkSha = (git rev-parse HEAD).Trim()
Pop-Location

Write-Host "=== [4/4] Mise à jour .gitmodules (url -> $forkUrl) ===" -ForegroundColor Cyan
$gitmodulesPath = Join-Path $RepoRoot ".gitmodules"
$content = @"
[submodule "doomgeneric_src"]
	path = doomgeneric_src
	url = $forkUrl
"@
Set-Content -Path $gitmodulesPath -Value $content -Encoding UTF8
Write-Host "Terminé ! Fork prêt sur $forkUrl @ $forkSha." -ForegroundColor Green
Write-Host "Vérifiez `git -C $RepoRoot diff .gitmodules` puis mettez à jour le pointeur du submodule si souhaité."

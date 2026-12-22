# Package les 3 packs de textures 4K KTX pour publication sur GitHub Releases (Lot 14)
$ErrorActionPreference = "Stop"
$Root = "C:\GAIA-TV\gaia-native"
$OutDir = "$Root\dist_release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$packs = @(
    @{ Dir = "diurnal_ktx_4k"; Zip = "gaia_diurnal_montfuji_4k_ktx.zip" },
    @{ Dir = "diurnal_dandadan_ktx_4k"; Zip = "gaia_diurnal_dandadan_4k_ktx.zip" },
    @{ Dir = "diurnal_dandadan_v2_ktx_4k"; Zip = "gaia_diurnal_dandadan_v2_4k_ktx.zip" }
)

$checksums = @()
foreach ($p in $packs) {
    $src = Join-Path $Root "assets\$($p.Dir)"
    $dst = Join-Path $OutDir $p.Zip
    if (-not (Test-Path $src)) {
        Write-Warning "Pack absent : $src"
        continue
    }
    Write-Host "Packaging $($p.Dir) -> $($p.Zip)..." -ForegroundColor Cyan
    Compress-Archive -Path "$src\*.ktx" -DestinationPath $dst -Force
    $hash = (Get-FileHash $dst -Algorithm SHA256).Hash.ToLowerInvariant()
    $sizeMb = [math]::Round((Get-Item $dst).Length / 1MB, 2)
    $checksums += "$hash  $($p.Zip)"
    Write-Host "  OK: $sizeMb Mo | SHA-256: $hash"
}

$sumsPath = Join-Path $OutDir "SHA256SUMS_KTX.txt"
Set-Content -Path $sumsPath -Value ($checksums -join "`n") -Encoding UTF8
Write-Host "Checksums écrits : $sumsPath" -ForegroundColor Green
Get-ChildItem $OutDir | Format-Table Name, Length

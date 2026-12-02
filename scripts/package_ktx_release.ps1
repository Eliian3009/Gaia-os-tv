# Package les 52x2 textures 4K KTX pour publication sur GitHub Releases
$ErrorActionPreference = "Stop"
$Root = "C:\GAIA-TV\gaia-native"
$OutDir = "$Root\dist_release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "Packaging Mont Fuji KTX..." -ForegroundColor Cyan
Compress-Archive -Path "$Root\assets\diurnal_ktx_4k\*.ktx" -DestinationPath "$OutDir\gaia_diurnal_montfuji_4k_ktx.zip" -Force

Write-Host "Packaging Dan Da Dan KTX..." -ForegroundColor Cyan
Compress-Archive -Path "$Root\assets\diurnal_dandadan_ktx_4k\*.ktx" -DestinationPath "$OutDir\gaia_diurnal_dandadan_4k_ktx.zip" -Force

Get-ChildItem $OutDir | Format-Table Name, Length

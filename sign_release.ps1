[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$ErrorActionPreference = "Stop"
$Root  = "C:/GAIA-TV/gaia-native"
$Sdk   = "$env:LOCALAPPDATA/Android/Sdk"
$Ndk   = (Get-ChildItem "$Sdk/ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1).FullName
$env:NDK_HOME         = $Ndk
$env:ANDROID_HOME     = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk

# Le keystore release et ses mots de passe restent HORS dépôt
# (C:\Users\sangoku\Gaia-TV\release.keystore + release-secret.txt).
# Ce script ne contient aucun secret.
$secretFile = "C:/Users/sangoku/Gaia-TV/release-secret.txt"
if (-not (Test-Path $secretFile)) { throw "Secret introuvable: $secretFile (voir make_keystore.ps1)" }
foreach ($line in Get-Content $secretFile) {
    if ($line -match '^\s*#') { continue }
    $k, $v = $line -split '=', 2
    Set-Item -Path "env:$k" -Value $v
}

$Gradle = "C:/GAIA-TV/tools/gradle-8.7/bin/gradle.bat"
Write-Host "=== Build Release signé (multi-ABI) ===" -ForegroundColor Cyan
& $Gradle assembleRelease --no-daemon
if ($LASTEXITCODE -ne 0) { throw "Échec build Release." }

$apk = Get-ChildItem "$Root\app\build\outputs\apk\release\*.apk" | Select-Object -First 1
if (-not $apk) { throw "Aucun APK release produit." }
Write-Host "APK: $($apk.FullName)" -ForegroundColor Green

Write-Host "=== Vérification signature ===" -ForegroundColor Cyan
& "$Sdk\build-tools\34.0.0\apksigner.bat" verify --print-certs $apk.FullName
if ($LASTEXITCODE -ne 0) { throw "Signature invalide." }

Write-Host "=== Version / ABI ===" -ForegroundColor Cyan
& "$Sdk\build-tools\34.0.0\aapt.exe" dump badging $apk.FullName | Select-String -Pattern 'package:|native-code:'
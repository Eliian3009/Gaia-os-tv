$ErrorActionPreference = "Stop"
Write-Host "=== 1. Cargo Test (lib) ===" -ForegroundColor Cyan
cargo test --lib --manifest-path "C:\GAIA-TV\gaia-native\Cargo.toml" -- --test-threads=1
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 2. Cargo Check (ARMv7 Android via NDK) ===" -ForegroundColor Cyan
Push-Location "C:\GAIA-TV\gaia-native"
try {
    cargo ndk -t armeabi-v7a check --lib
} finally {
    Pop-Location
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== OK : Tests + ARMv7 Check passes ===" -ForegroundColor Green

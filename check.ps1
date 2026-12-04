$ErrorActionPreference = "Stop"
Write-Host "=== 1. Cargo Test (workspace lib) ===" -ForegroundColor Cyan
cargo test --workspace --lib --manifest-path "C:\GAIA-TV\gaia-native\Cargo.toml" -- --test-threads=1
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 2. Cargo Check (ARMv7 Android via NDK) ===" -ForegroundColor Cyan
Push-Location "C:\GAIA-TV\gaia-native"
try {
    cargo ndk -t armeabi-v7a check --lib
} finally {
    Pop-Location
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 3. Cargo Clippy (gaia-core, gaia-audio, gaia-companion, gaia-retro) ===" -ForegroundColor Cyan
cargo clippy -p gaia-core -p gaia-audio -p gaia-companion -p gaia-retro --lib --manifest-path "C:\GAIA-TV\gaia-native\Cargo.toml" -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== OK : Tests + ARMv7 Check passes ===" -ForegroundColor Green

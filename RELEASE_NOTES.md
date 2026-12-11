# ðŸ·ï¸ Release v2.1.0 â€” GAIA-TV OS

**Profil :** environnement TV natif (Rust + OpenGL ES + Android JNI) pour Google TV / Android TV.
**Cible vÃ©rifiÃ©e :** TCL Smart TV, Android 14 (`G10-user 14 UTT2.250416.001`), `rtd6748`, ARMv7, PowerVR SGX (GLES 3.2).
**APK Release multi-ABI (`armeabi-v7a` + `arm64-v8a`) :** [`dist/app-release.apk`](dist/app-release.apk) (`versionCode 20100`, SHA-256 `410ca67063bd95a6e829c67cff34349a327958360095efc6c89bbb9ee9d4c6b2`).

---

## âœ… Ce qui est inclus dans v2.1.0

### Moteur, rendu & ergonomie 10-foot
- CÅ“ur **Rust natif** (workspace 5 crates : `.`, `gaia-core`, `gaia-audio`, `gaia-companion`, `gaia-retro`) et **90 modules** intÃ©grÃ©s.
- Grille Bento avec tuiles gauche agrandies (`204Ã—204` px) et **patine visuelle GPU** (`TilePatina`), **52 phases diurnes** (KTX 4K), thÃ¨mes **Mont Fuji** et **Dan Da Dan**.
- Moteur **DOOM natif** (`doom_fps`), **Freedoom** Phase 1 & 2, **RetroArch** (9 cores, Save States `/api/saves`), validateur statique de shaders **PowerVR-safe** (`shader_guard.rs`).
- Calibration affichage **Overscan & Police** (`/api/display/calibration`).

### AirPlay, Audio Spatial & SouverainetÃ© Locale (S5â€“S15)
- **RÃ©cepteur AirPlay & RAOP** (`_airplay._tcp` + `_raop._tcp`, port `:7000` avec repli automatique `:7100`) : `VideoView` intÃ©grÃ©, `/play`, `/photo` avec purge EXIF en mÃ©moire, `/scrub`, `/rate`, `/stop` et historique unifiÃ© (`/api/cast/history`).
- **Audio spatial 48 kHz AAudio** : calibration sweep Karplus-Strong (`/api/audio/sweep`), dÃ©tecteur de silence zÃ©ro-allocation (`/api/audio/status`), EQ automatique par contenu (`/api/audio/content`) et **Night DRC global** Android (`DynamicsProcessing`).
- **Compagnon WebRemote `:8080` & Domotique** : WebSocket `< 15 ms` (`/ws`, `/gamepad`), dÃ©couverte & navigation **UPnP/DLNA** (`/api/dlna`), **Local Drop + purge EXIF** (`/api/drop`), parseur d'intentions vocales/texte hors cloud (`/api/intent`), rÃ¨gles locales automatiques (`DEFAULT_LOCAL_RULES`) et **Mode Kiosque / PIN** (`/api/kiosk`).

### StabilitÃ© & vÃ©rification
- `cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning**.
- `cargo test --workspace -- --test-threads=1` : **111/111 tests passÃ©s** (`46` + `18` + `12` + `31` + `4`).
- `cargo check --target armv7-linux-androideabi --lib` : **0 erreur**.
- APK release signÃ© multi-ABI (`armeabi-v7a` + `arm64-v8a`) vÃ©rifiÃ© sur TCL TV (`versionCode 20100`, **0 crash/ANR**).

---

## âš ï¸ Ce qui n'est PAS inclus

- **WAD commerciaux** (`DOOM.WAD`, `DOOM2.WAD`, `PLUTONIA`, `TNT`) : propriÃ©taires, usage personnel strict, **non commitÃ©s** (`wads/` ignorÃ©).
- **Secrets & stockage personnel** : keystores (`.jks`), `city_config.txt`, `gaia_pin.txt` et `gaia_state.bin` restent exclus de Git.

---

## ðŸ”§ Installation & Reconstruction

- **Installation directe** : installer [`dist/app-release.apk`](dist/app-release.apk) sur Android TV (`adb install -r dist/app-release.apk`) aprÃ¨s vÃ©rification de `dist/SHA256SUMS`.
- **Reconstruction depuis les sources** :
```bash
cargo ndk -t armeabi-v7a -t arm64-v8a -P 26 -o app/src/main/jniLibs build --release --lib
gradle assembleRelease --no-daemon
```

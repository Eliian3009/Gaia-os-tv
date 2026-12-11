# 🏷️ Release v2.1.0 — GAIA-TV OS

**Profil :** environnement TV natif (Rust + OpenGL ES + Android JNI) pour Google TV / Android TV.
**Cible vérifiée :** TCL Smart TV, Android 14 (`G10-user 14 UTT2.250416.001`), `rtd6748`, ARMv7, PowerVR SGX (GLES 3.2).
**APK Release multi-ABI (`armeabi-v7a` + `arm64-v8a`) :** [`dist/app-release.apk`](dist/app-release.apk) (`versionCode 20100`, SHA-256 `410ca67063bd95a6e829c67cff34349a327958360095efc6c89bbb9ee9d4c6b2`).

---

## ✅ Ce qui est inclus dans v2.1.0

### Moteur, rendu & ergonomie 10-foot
- Cœur **Rust natif** (workspace 5 crates : `.`, `gaia-core`, `gaia-audio`, `gaia-companion`, `gaia-retro`) et **90 modules** intégrés.
- Grille Bento avec tuiles gauche agrandies (`204×204` px) et **patine visuelle GPU** (`TilePatina`), **52 phases diurnes** (KTX 4K), thèmes **Mont Fuji** et **Dan Da Dan**.
- Moteur **DOOM natif** (`doom_fps`), **Freedoom** Phase 1 & 2, **RetroArch** (9 cores, Save States `/api/saves`), validateur statique de shaders **PowerVR-safe** (`shader_guard.rs`).
- Calibration affichage **Overscan & Police** (`/api/display/calibration`).

### AirPlay, Audio Spatial & Souveraineté Locale (S5–S15)
- **Récepteur AirPlay & RAOP** (`_airplay._tcp` + `_raop._tcp`, port `:7000` avec repli automatique `:7100`) : `VideoView` intégré, `/play`, `/photo` avec purge EXIF en mémoire, `/scrub`, `/rate`, `/stop` et historique unifié (`/api/cast/history`).
- **Audio spatial 48 kHz AAudio** : calibration sweep Karplus-Strong (`/api/audio/sweep`), détecteur de silence zéro-allocation (`/api/audio/status`), EQ automatique par contenu (`/api/audio/content`) et **Night DRC global** Android (`DynamicsProcessing`).
- **Compagnon WebRemote `:8080` & Domotique** : WebSocket `< 15 ms` (`/ws`, `/gamepad`), découverte & navigation **UPnP/DLNA** (`/api/dlna`), **Local Drop + purge EXIF** (`/api/drop`), parseur d'intentions vocales/texte hors cloud (`/api/intent`), règles locales automatiques (`DEFAULT_LOCAL_RULES`) et **Mode Kiosque / PIN** (`/api/kiosk`).

### Stabilité & vérification
- `cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning**.
- `cargo test --workspace -- --test-threads=1` : **111/111 tests passés** (`46` + `18` + `12` + `31` + `4`).
- `cargo check --target armv7-linux-androideabi --lib` : **0 erreur**.
- APK release signé multi-ABI (`armeabi-v7a` + `arm64-v8a`) vérifié sur TCL TV (`versionCode 20100`, **0 crash/ANR**).

---

## ⚠️ Ce qui n'est PAS inclus

- **WAD commerciaux** (`DOOM.WAD`, `DOOM2.WAD`, `PLUTONIA`, `TNT`) : propriétaires, usage personnel strict, **non commités** (`wads/` ignoré).
- **Secrets & stockage personnel** : keystores (`.jks`), `city_config.txt`, `gaia_pin.txt` et `gaia_state.bin` restent exclus de Git.

---

## 🔧 Installation & Reconstruction

- **Installation directe** : installer [`dist/app-release.apk`](dist/app-release.apk) sur Android TV (`adb install -r dist/app-release.apk`) après vérification de `dist/SHA256SUMS`.
- **Reconstruction depuis les sources** :
```bash
cargo ndk -t armeabi-v7a -t arm64-v8a -P 26 -o app/src/main/jniLibs build --release --lib
gradle assembleRelease --no-daemon
```

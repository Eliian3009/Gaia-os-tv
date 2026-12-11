# 🏷️ Release v2.1.0 — GAIA-TV OS

**Profil :** environnement TV natif (Rust + OpenGL ES + Android JNI) pour Google TV / Android TV.
**Cible vérifiée :** TCL Smart TV, Android 14 (`G10-user 14 UTT2.250416.001`), `rtd6748`, ARMv7, PowerVR SGX (GLES 3.2).
**APK Release multi-ABI (`armeabi-v7a` + `arm64-v8a`) :** [`dist/app-release.apk`](dist/app-release.apk) (`versionCode 20100`, `v2.2.0-dev` Lot 2, SHA-256 `17b2bf1fb2ef4746d08d19c6a701b96324a4ec844b99e6d5dcc39a8c3da8f98d`).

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
- `cargo test --workspace -- --test-threads=1` : **118/118 tests passés** (`50` + `18` + `14` + `31` + `5`).
- `cargo check --target armv7-linux-androideabi --lib` : **0 erreur**.
- APK release signé multi-ABI (`armeabi-v7a` + `arm64-v8a`) vérifié sur TCL TV (`versionCode 20100`, **0 crash/ANR**).

### ✨ Ajouts `v2.2.0-dev` — Lot 1 (fiabilité visuelle & quotidienne)
- **Fond procédural PowerVR-safe** (`bento_renderer.rs`) : enveloppement `mod(u_time, 628.3185)` et relèvement `deep_water` / `fresnel` pour supprimer l'écrasement noir en bande basse.
- **Persistance complète & Export Backup** (`gaia_persist.rs`, `convars.rs`, `http_server.rs`) : encodage de `font_scale`, `overscan_pct` et `kiosk_mode` dans `active_modules_hi` (format 32 octets intact) + route `GET /api/backup/export`.
- **Marge dynamique du bandeau supérieur** (`renderer.rs`) : adaptation proportionnelle jusqu'à `font_scale=1.35` sans chevauchement sur `> app: SmartTube`, badges ou `CA | FR`.
- **Contrôle D-Pad AirPlay** (`MainActivity.java`) : Play/Pause (`DPAD_CENTER`/`MEDIA_PLAY_PAUSE`), avance/recul ±10s (`DPAD_RIGHT`/`DPAD_LEFT`/`FAST_FORWARD`/`REWIND`) et fermeture (`BACK`) dans l'overlay `VideoView`.
- **Heure locale & calendrier multi-villes** (`renderer.rs`, `hud_data.rs`, `day_cycle.rs`, `city_config.rs`) : utilisation dynamique du fuseau et des coordonnées de `city_config`.

### ✨ Ajouts `v2.2.0-dev` — Lot 2 (sécurité LAN, file média, miniatures & intentions étendues)
- **Durcissement LAN & garde SSRF unifiée** (`http_server.rs`) : validation d'origine `Origin:` LAN (`is_allowed_lan_origin`, rejet `403` sur requêtes mutantes cross-site) et filtre `is_safe_cast_url` unifié (`/api/cast?` et `/api/queue/add?`).
- **Import Backup** (`http_server.rs`) : route `POST /api/backup/import` appliquant `theme`, `kiosk`, `overscan_pct` et `font_scale` avec persistance disque.
- **File de lecture unifiée** (`airplay.rs`, `http_server.rs`) : buffer FIFO `CAST_QUEUE` (max 16) + routes `/api/queue`, `/api/queue/add?`, `/api/queue/next`, `/api/queue/remove?`, `/api/queue/clear`.
- **Miniatures Save States** (`save_states.rs`, `http_server.rs`) : résolveur anti-traversal `resolve_default_save_thumbnail` + route `GET /api/saves/thumb?name=...` (`image/png` ou `404`).
- **Assistant local étendu** (`intent.rs`, `http_server.rs`) : intents `SetTheme(0..2)`, `SwitchHdmi(1..3)` et `ResumeLast` (+ décodage `+` en query string).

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

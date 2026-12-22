# PROTOCOLE_TV_2.3.0 — Qualification reproductible (GAIA-TV OS)

Date : **2026-12-21**  
Cible matérielle : **TCL Smart TV** (`rtd6748`, Android 14 `G10-user 14 UTT2.250416.001`, PowerVR SGX GLES 3.2, `192.168.2.16:5555`).

## 1. Build & Signature vérifiés
- **Version package :** `org.gaiatv.gaia` `versionName=2.3.0` (`versionCode=20300`, `minSdk=31`, `targetSdk=34`).
- **ABIs incluses :** `arm64-v8a` + `armeabi-v7a`.
- **Signature Release (`apksigner`) :** SHA-256 certificat `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0`.
- **APK (`dist/app-release.apk`) :** `12 268 939` octets, SHA-256 `ffefa660e7b589b8515eb6a6d132587973913d119489c32328e40cb155576400`.

## 2. Checks statiques & unitaires (hôte)
- `cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning** (Windows + Android NDK `armeabi-v7a` / `arm64-v8a`).
- `cargo test --workspace -- --test-threads=1` : **250/250 tests passés** (`93` `gaia` + `3` golden + `2` `parser_fuzz` + `30` `gaia-audio` + `47` `gaia-companion` + `63` `gaia-core` + `12` `gaia-retro`).
- Tests JVM `CommandDispatcher` : **43/43 routes**.

## 3. Smoke Test HTTP `:8080`, Mémoire PSS & Latence D-Pad
- **`scripts/tv_smoke.ps1 -FullMetrics` :** **42/42 vérifications passées**.
- **PSS médian (3 relevés) :** **`101 154 Ko`** (`112 665 / 101 154 / 101 068 Ko`, seuil strict ≤ `125 000 Ko`).
- **Latence D-Pad (5 appuis) :** **`12,2 ms`** (`12/13/12/13/11 ms`, seuil strict < `25 ms`).

## 4. Endurance 5 redémarrages consécutifs
- `PIDs` observés : `2688, 2829, 3063, 3264, 3348`.
- **Erreurs `FATAL EXCEPTION | ANR in | GAIA PANIC FFI` :** **`0`**.
- **PSS après stabilisation :** `109 833 Ko` (+4 s) → **`97 803 Ko`** (+7 s, `SWAP PSS: 352`).

## 5. Qualifications fonctionnelles live (Options A, B, C)
- **Option A — GAIA-GZDoom sur vrai WAD (`freedoom1.wad` v0.13.0, BSD, hors Git) :**
  - `GET /api/doom/mods` : détecte `freedoom1.wad` (`28 120 Ko`, `iwad`, `compat: "native_full"`, `maps: E1M1..E2M7`).
  - `GET /nav/doom1` (bug corrigé : sélectionnait index `0` = Game Pass au lieu de `id == "doom1"`) → charge **`sfx_loaded: 69`** lumps DMX `DS*`.
  - `GET /api/doom/map?name=E1M1&mode3d=1` : affiche la vraie carte `E1M1` en 3D GLES 3.0 ; déplacement D-Pad 3D (`/nav/up` ×3 + `/nav/right`) confirmé visuellement.
  - Limites observées honnêtement sur `E1M1` réel : trous de triangulation sur certains secteurs concaves/îlots et textures murales mappées par hash 64 couches.
- **Xbox Game Pass & S2.1 « Continuer » :**
  - Modale **JEUX DÉTECTÉS (6 COMPATIBLES)** vérifiée visuellement avec **Xbox Game Pass (Cloud)** en tuile n° 1 (badge `CLOUD`, accent vert Xbox).
  - Clic sur la tuile `0` ouvre `CloudGamingActivity` (catalogue Xbox Cloud Gaming 1080p affiché).
  - `GET /api/health` expose `last_target: "wad:/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad"`, `GET /api/recent` retourne `count: 4`.
- **Option C — Sous-titres SRT/VTT live & Libretro Rewind :**
  - `POST /api/subtitles/load` (`1` cue) → `GET /api/subtitles/cue?ms=1500` → `"Bonjour GAIA-TV 4K"` → `GET /api/subtitles/offset?ms=500` → `GET /api/subtitles/cue?ms=1000` → `"Bonjour GAIA-TV 4K"`.
  - `GET /api/retro/status` → `{"ok":true,"core_loaded":false,"api_version":1,"frames_run":0,"rewind_slots":0,"rewind_used_bytes":0,"rewind_requests":0}`.
  - Overlay `TextView` + polling 250 ms compilés dans `AirPlayController.java` (test visuel sur stream vidéo live restant à faire).
- **Option B — Industrialisation Lot 14 & `12.11` :**
  - 3 archives KTX packagées dans `dist_release/` (ignoré par `.gitignore`) : Mont Fuji (`26,07 Mo`), Dan Da Dan (`135,86 Mo`), Dan Da Dan V2 (`147,26 Mo`) + `SHA256SUMS_KTX.txt`.
  - Scripts prêts : `scripts/setup_doomgeneric_fork.ps1` (requiert `gh auth login`) et `scripts/shrink_repo_lot14.ps1` (`-DryRun` vérifié : `size-pack: 802.65 MiB`, `668,43 Mo` KTX ciblés).

## 6. Points encore ouverts (nécessitent action utilisateur ou matériel)
- Publication GitHub Release `v2.3.0` (`gh auth login` ou clic Web) + upload optionnel des 3 ZIP KTX.
- Exécution de `scripts/setup_doomgeneric_fork.ps1` (`12.11`, requiert `gh auth login`).
- Test iPhone physique AirPlay RAOP (`11.8`).
- Connexion réelle à un compte Microsoft Game Pass Ultimate + test manette.

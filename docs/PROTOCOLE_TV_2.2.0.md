# 📋 PROTOCOLE_TV_2.2.0 — Qualification reproductible (GAIA-TV OS)

Cible matérielle : **TCL Smart TV** (`rtd6748`, Android 14 `G10-user 14 UTT2.250416.001`, PowerVR SGX GLES 3.2, `192.168.2.16:5555`).

## 1. Build & Signature vérifiés
- **Version package :** `org.gaiatv.gaia` `versionName=2.2.0` (`versionCode=20200`, `minSdk=31`, `targetSdk=34`).
- **ABIs inclus :** `arm64-v8a` + `armeabi-v7a` (multi-ABI).
- **Signature Release (`apksigner verify`) :** SHA-256 certificat `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0` (`CN=Gaia TV OS, OU=Release, O=Gaia, C=FR`).
- **APK (`dist/app-release.apk`) SHA-256 :** `e3f2bdd01bd14fece78b41b4da3dd638503c90bdd057317bfe10cfd5b3324065`.

## 2. Checks statiques & unitaires (hôte)
- `cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning**.
- `cargo test --workspace -- --test-threads=1` : **128/128 tests passés** (`51` `gaia` + `20` `gaia-audio` + `19` `gaia-companion` + `33` `gaia-core` + `5` `gaia-retro`).
- `doomgeneric_src` : submodule propre (patches préservés dans `native/doom/` et `docs/patches/doomgeneric-src.patch`).

## 3. Endurance 20 cycles & Mémoire PSS (contexte propre)
Pré-condition : apps tierces arrêtées (`org.smarttube.stable`, `org.xbmc.kodi`, `com.netflix.ninja`, `com.google.android.youtube.tv`), `logcat -c`.

- **20/20 redémarrages consécutifs** (`am force-stop org.gaiatv.gaia` + `am start -n org.gaiatv.gaia/.MainActivity`, espacés de 3 s) :
  - `PIDs` observés : `7896, 8135, 385, 870, 1195, 1489, 1712, 1946, 2044, 2172, 2278, 2471, 2559, 2681, 2767, 2951, 3025, 3135, 3239, 3425`.
  - **20/20** démarrés sans exception ; focus confirmé sur `Window{28743d1 u0 org.gaiatv.gaia/org.gaiatv.gaia.MainActivity}`.
- **Logcat après 20 cycles (`FATAL|ANR|GAIA PANIC FFI`) :** **0 erreur**.
- **3 relevés `dumpsys meminfo org.gaiatv.gaia | grep "TOTAL PSS"`** (après stabilisation +7 s puis toutes les 3 s) :
  - Relevé 1 (réchauffement initial KTX) : `TOTAL PSS: 137105 Ko` (`TOTAL RSS: 187408`, `SWAP PSS: 1162`)
  - Relevé 2 (stabilisé) : **`TOTAL PSS: 114927 Ko`** (`TOTAL RSS: 165828`, `SWAP PSS: 371`)
  - Relevé 3 (stabilisé) : **`TOTAL PSS: 114706 Ko`** (`TOTAL RSS: 165696`, `SWAP PSS: 371`)

## 4. Endpoints HTTP, RTSP RAOP & Packs 4K
- `GET /api/backup/export` → `200 OK` (`version: "2.2.0"`, `theme: 2`, `font_scale: 1.18`).
- `GET /api/intent?q=theme+dan+da+dan+v2` → `200 OK` (`{"ok":true,"action":"theme:2"}`).
- `GET /api/themes/packs` (Lot 4) → **52/52 `.ktx`** sur les 3 packs (`Mont Fuji`, `Dan Da Dan`, `Dan Da Dan V2`, 205,7 Mo chacun) + `slate_ok: true`.
- Session **RTSP RAOP `:7100`** (Lot 5) : `OPTIONS` (`200 OK`) → `SETUP` (`server_port=53939`, `Session: 1`) → `TEARDOWN` (`0` erreur).
- Capture visuelle finale inspectée (`tv_v220_final.png`) : rendu Dan Da Dan V2 complet sans chevauchement.

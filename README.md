# ðŸŒ³ GAIA-TV OS

> **Environnement TV natif Rust + OpenGL ES 3.0 + Android JNI** pour Google TV / Android TV. TV de rÃ©fÃ©rence : **TCL Smart TV Â· Android 14 Â· build `G10-user 14 UTT2.250416.001` Â· plateforme `rtd6748` Â· ARMv7 Â· PowerVR SGX (OpenGL ES 3.2)**. EsthÃ©tique **Bento Liquid Glass / Washi Sumi-e**, tÃ©lÃ©commande Web `:8080`, planÃ©tarium J2000, console rÃ©tro unifiÃ©e et **GAIA Open Store**.

> âš ï¸ L'ancienne rÃ©fÃ©rence Â« RTD2875P Â· PowerVR BXE-4-32 Â· Android 12 Â» venait de l'historique du projet. Les valeurs ci-dessus sont les **vraies relevÃ©es sur la TV** (`getprop`, `dumpsys SurfaceFlinger`).

`cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning** Â· tests unitaires workspace : **111/111 passÃ©s** (`46 + 18 + 12 + 31 + 4`) Â· PSS mesurÃ© sur TV : **103 269 Ko (~100,8 Mo)**.

---

## ðŸ“¸ Captures rÃ©elles (TV `1920Ã—1080` & WebRemote `:8080`)

| Accueil Bento Â· Switch VPN `CA` actif (`104.28.212.176`) | Cycle Solaire 24h synchronisÃ© (`06h` Aube) |
| :---: | :---: |
| ![Accueil TV VPN CA](docs/screenshots/home_vpn_ca_live.png) | ![Tour Solaire 24h](docs/screenshots/home_solar_tour_06h.png) |

| VidÃ©os (Streaming) | Jeux RÃ©tro & DOOM (`libdoom1993.so`) |
| :---: | :---: |
| ![Modale VidÃ©os](docs/screenshots/modal_videos.png) | ![Modale Jeux](docs/screenshots/modal_jeux.png) |

| Sources HDMI & eARC | GAIA Â· Modules SystÃ¨me |
| :---: | :---: |
| ![Modale HDMI](docs/screenshots/modal_hdmi.png) | ![Modale Modules](docs/screenshots/modal_modules.png) |

| Observatoire MÃ©tÃ©o & Ã‰phÃ©mÃ©ride QuÃ©bec | Agenda Google Calendar |
| :---: | :---: |
| ![Modale MÃ©tÃ©o](docs/screenshots/modal_meteo.png) | ![Modale Calendrier](docs/screenshots/modal_calendrier.png) |

| Apps & GAIA Open Store | TÃ©lÃ©commande QR & WebRemote `:8080` |
| :---: | :---: |
| ![Modale Apps & Store](docs/screenshots/modal_apps_store.png) | ![Modale QR](docs/screenshots/modal_qr_webremote.png) |

| Globe 3D J2000 & Aurores BorÃ©ales | Veille Washi Sumi-e + Tableau des Nouvelles |
| :---: | :---: |
| ![Globe 3D](docs/screenshots/globe_3d_aurora.png) | ![Veille Washi Sumi-e](docs/screenshots/screensaver_washi_news.png) |

| TÃ©lÃ©commande `:8080` (Design matÃ©riel + D-Pad circulaire) | Toolbox, Open Store & 90 modules (`ON`/`OFF` vs `â–¶`) |
| :---: | :---: |
| ![TÃ©lÃ©commande :8080](docs/screenshots/webremote_new_ui.png) | ![WebRemote Store et Modules](docs/screenshots/webremote_store_modules90.png) |


---

## ðŸ“º CompatibilitÃ© TV

### âœ… ModÃ¨le validÃ© (un seul â€” toutes les mesures de ce README viennent de celui-ci)

| Champ | Valeur rÃ©elle (`getprop`) |
|---|---|
| Marque / modÃ¨le | **TCL Â· Smart TV** (`ro.product.brand=TCL`, `ro.product.model=Smart TV`) |
| Android | **14** (`ro.build.version.release=14`) |
| Build | `G10-user 14 UTT2.250416.001 AU12 release-keys` |
| Plateforme SoC | **`rtd6748`** (`ro.board.platform` / `ro.hardware`) |
| ABI | **armeabi-v7a** (32 bits) |
| GPU | **Imagination Technologies PowerVR SGX Â· OpenGL ES 3.2 build 23.2@6491706** |

Toutes les mesures (PSS, FPS, cycles de redÃ©marrage, latence, lancement WAD) ont Ã©tÃ© faites sur **cette TV uniquement**. Aucun autre modÃ¨le n'a Ã©tÃ© testÃ©.

### ðŸ§© CritÃ¨res techniques requis (dÃ©duits du code, pas validÃ©s sur d'autres TV)

| Exigence | Source dans le projet |
|---|---|
| Android TV / Google TV, **API â‰¥ 31** | `AndroidManifest.xml` : `minSdk 31`, `targetSdk 34`, `LEANBACK_LAUNCHER` |
| ABI **ARM 32 & 64 bits** (`armeabi-v7a`, `arm64-v8a`) | `app/build.gradle` : `abiFilters 'armeabi-v7a', 'arm64-v8a'` (CI multi-ABI) |
| **OpenGL ES 3.0+** | `AndroidManifest.xml` : `glEsVersion 0x00030002` ; shaders GLSL ES 3.0 |
| TÃ©lÃ©commande D-Pad / manette | `MainActivity.java` : `handleKey`, axes joystick |
| Stockage externe accessible | `/sdcard/Android/data/org.gaiatv.gaia/files/` (KTX, WAD) |
| ~125 Mo de PSS disponibles | Gate recalibrÃ© `scripts/check_memory_gate.sh` |

### âŒ Non validÃ© / Ã  ne pas supposer

- **Android 12, TCL RTD2875P, PowerVR BXE-4-32** : rÃ©fÃ©rences historiques, **plus prÃ©sentes sur la TV testÃ©e**. Le code ARMv7 reste compilable mais le rendu n'a pas Ã©tÃ© revÃ©rifiÃ© sur ce matÃ©riel.
- **Android 10/11, ARM64 (arm64-v8a), x86** : `arm64-v8a` est dÃ©sormais compilÃ© et packagÃ© en CI GitHub, mais n'a pas encore Ã©tÃ© mesurÃ© sur TV physique 64 bits.
- **Autres marques (Sony, Philips, Hisense, Samsungâ€¦)** : `HdmiController.java` utilise `TvInputManager` (label + index positionnel) et des profils constructeurs (`tcl`, `sony`, `philips`, `hisense`, `samsung`, `generic`), mais seul le matÃ©riel TCL a Ã©tÃ© validÃ© en rÃ©el.
- **TV sans stockage externe accessible ni ADB** : les 52 KTX du fond Ã©volutif doivent Ãªtre poussÃ©s manuellement ; sans eux, le fond retombe en mode dÃ©gradÃ© (d'oÃ¹ le fallback `base_dir` corrigÃ©).

> RÃ¨gle : un modÃ¨le n'est Â« compatible Â» que s'il a Ã©tÃ© rÃ©ellement dÃ©ployÃ© et mesurÃ©. Ici, **un seul l'est**.

---

## âœ… Ã‰tat vÃ©rifiÃ© (preuves de commande)

| ContrÃ´le | Valeur rÃ©elle |
|---|---|
| Modules Rust actifs | **76 dÃ©clarÃ©s**, 77 fichiers `.rs`, ~34 000 lignes |
| `cargo clippy --workspace --lib -- -D warnings` | **0 erreur, 0 warning** |
| `cargo test --workspace` | **93/93 passÃ©s**, 0 Ã©chec (`45 + 16 + 3 + 26 + 3`) |
| Nouveaux modules (`gaia-core` / `companion`) | **`i18n` (FR/EN)**, **`onboarding`**, **`dev_console` (Konami)**, **`stutter_guard`**, **`upnp_dlna`** |
| Endpoints `:8080` rÃ©cents | `/api/prefs`, `/api/cast` (+ PWA `share_target`), `/api/dlna`, `/api/diag`, `/diag`, `/gamepad` |
| Build release / APK | `BUILD SUCCESSFUL` (`build_and_deploy.ps1`) |
| StabilitÃ© FFI | **20/20 cycles** `am force-stop` + `am start`, 0 `GAIA PANIC FFI` |
| PSS mesurÃ© sur TV | **103 269 Ko (~100,8 Mo)** (`Native` 9,7 Mo Â· `Graphics` 60,5 Mo) |
| Latence D-Pad | **~45 ms** (33â€“53 ms, `ViewRootImpl` â†’ `GAIA-RUST-KEY`) |
| ThÃ¨me & Cycle Solaire | **Dan Da Dan V2** actif, 52/52 KTX chargÃ©s et synchronisÃ©s sur `hour_f` |
| VPN WireGuard natif | **`boringtun` + `GaiaVpnService`** (`CA \| FR` switch), changement d'IP rÃ©el vÃ©rifiÃ© |
| Jeux | **9 cores** RetroArch + **24 WAD** (63 Mo) |
| Reprise | `last_target` persistÃ©, `GET /resume` prouvÃ© aprÃ¨s reboot |
| DÃ©pÃ´t | propre, workspace modulaire (`crates/*`) |

---

## ðŸ—ï¸ Architecture

### 1. SystÃ¨me global

```mermaid
flowchart TD
    UI["Ã‰cran TV 1080p (OpenGL ES 3.0)"]
    WEB["TÃ©lÃ©commande Web :8080 (Liquid Glass)"]
    RUST["CÅ“ur Natif Rust (libgaia.so Â· multi-ABI v7a+arm64)"]
    JAVA["Pont Android Java (MainActivity.java)"]
    PERSIST["Persistance (gaia_state.bin 32 B + last_target.txt)"]
    DATA["Sources Live (Open-Meteo Â· Google Calendar Â· J2000 Â· USB)"]
    WEB -- "HTTP GET (:8080)" --> RUST
    RUST -- "Rendu 0-alloc + shaders GLSL" --> UI
    RUST -- "IPC launch_cmd.txt / stockage interne" --> JAVA
    JAVA -- "HDMI Â· AudioManager Â· RetroArch Â· APK/WAD DL" --> UI
    RUST <--> PERSIST
    DATA --> RUST
```

### 2. Pipeline graphique

```mermaid
flowchart LR
    BG["Fond 4K ETC2/KTX (52 phases)"] --> BENTO["BentoRenderer + Dual Kawase"]
    ASTRO["PlanÃ©tarium J2000 + aurores"] --> BENTO
    VEILLE["Veille Washi Sumi-e + 45 nouvelles"] --> BENTO
    BENTO --> TV["Dalle TV 60 Hz / ALLM"]
    AUDIO["DSP 0-alloc (EQ Â· DRC Â· V-Bass Â· Binaural Â· MOD)"] --> AAUDIO["AAudio / eARC"]
```

### 3. Cycle diurne
`DIURNAL_PHASES` contient **52 entrÃ©es** (13 horaires Ã— 4 variantes) de `01h30` Ã  `23h30`. Le shader applique `hermite` puis `smoothstep(0.47, 0.53)` pour Ã©viter le ghosting entre phases. Deux thÃ¨mes basculables : **Mont Fuji** et **Dan Da Dan** (`gaia_theme=1`).

---

## ðŸ—‚ï¸ Arborescence

> ðŸ“‹ Liste dÃ©taillÃ©e des **76 modules et de leurs fonctionnalitÃ©s** : [docs/MODULES.md](docs/MODULES.md).

```text
C:\GAIA-TV\gaia-native/
â”œâ”€â”€ Cargo.toml / Cargo.lock          # multi-ABI + LTO fat + panic=unwind
â”œâ”€â”€ .cargo/config.toml               # clang.exe NDK + cortex-a55 (versionnÃ©, 0 warning)
â”œâ”€â”€ .github/workflows/verify.yml     # CI : cargo check + build release ARM
â”œâ”€â”€ build_and_deploy.ps1             # Build Rust multi-ABI (v7a+arm64) + Gradle APK + deploy TV + check logcat
â”œâ”€â”€ check.ps1                        # VÃ©rification rapide locale
â”œâ”€â”€ README.md
â”œâ”€â”€ crates/
â”‚   â”œâ”€â”€ gaia-core/                   # Profiler, gouverneur thermique, Pomodoro, toasts, ring_log
â”‚   â”œâ”€â”€ gaia-audio/                  # DSP 0-alloc (EQ, DRC, V-Bass, binaural, musique gÃ©nÃ©rative)
â”‚   â”œâ”€â”€ gaia-companion/              # WebRemote HTML, mDNS, MQTT lite
â”‚   â””â”€â”€ gaia-retro/                  # Bridge libretro & scanner ROMs/WADs
â”œâ”€â”€ scripts/
â”‚   â”œâ”€â”€ legacy/                      # Anciens scripts de patch/migration archivÃ©s
â”‚   â”œâ”€â”€ check_memory_gate.sh         # PSS < 125 Mo + alerte dÃ©rive 5 %
â”‚   â”œâ”€â”€ verify_local.sh              # check + gate + git propre
â”‚   â”œâ”€â”€ measure_dpad.sh              # latence de touche
â”‚   â””â”€â”€ check_crossfade.sh           # contrÃ´le visuel du fond
â”œâ”€â”€ docs/
â”‚   â”œâ”€â”€ decisions/                   # 0001 (historique), 0002 (RetroArch), 0003 (panic)
â”‚   â”œâ”€â”€ CROISEMENT_GEMINI_V*.md      # vÃ©rification des rÃ©ponses externes
â”‚   â”œâ”€â”€ DECOMPOSITION_PSS.md
â”‚   â”œâ”€â”€ S2_ROADMAP_PRODUIT.md
â”‚   â””â”€â”€ screenshots/
â”œâ”€â”€ app/src/main/
â”‚   â”œâ”€â”€ AndroidManifest.xml
â”‚   â”œâ”€â”€ assets/                      # atlas & textures
â”‚   â”œâ”€â”€ jniLibs/armeabi-v7a/         # libgaia.so + libdoom1993.so
â”‚   â””â”€â”€ java/org/gaiatv/gaia/MainActivity.java   # pont JNI, HDMI, AudioManager, RetroArch
â”œâ”€â”€ assets/
â”‚   â”œâ”€â”€ diurnal_ktx_4k/              # Mont Fuji (52 KTX)
â”‚   â”œâ”€â”€ diurnal_dandadan_ktx_4k/     # Dan Da Dan (52 KTX)
â”‚   â””â”€â”€ earth_*.raw_rgb
â”œâ”€â”€ wads/                            # 24 WAD (usage personnel, NON versionnÃ©s)
â””â”€â”€ src/                             # 77 modules Rust
    â”œâ”€â”€ lib.rs                       # android_main, :8080, reprise, launchers
    â”œâ”€â”€ bento_renderer.rs / renderer.rs / app_shell.rs
    â”œâ”€â”€ solar_globe.rs / chalkboard_news.rs / live_weather.rs
    â”œâ”€â”€ doom_fps.rs                  # moteur DOOM natif (voie .WAD)
    â”œâ”€â”€ gaia_persist.rs              # 32 B + last_target.txt
    â””â”€â”€ ...
```

> Les anciens modules `doom1993.rs`, `doom_wad.rs`, `doom_bridge.rs` etc. sont archivÃ©s dans `backups/orphan_modules_20261129/` (non dÃ©clarÃ©s dans `lib.rs`). Le moteur actif est `doom_fps.rs`.

---

## ðŸŽ® Jeux â€” deux voies complÃ©mentaires

| Cible | Voie | Preuve |
|---|---|---|
| `.WAD` / DOOM I, II, Plutonia, TNT | **Moteur natif `doom_fps.rs`** dans `libgaia.so` | `GAIA-DOOM-FPS : Boot natif DOOM I ... sur DOOM.WAD` |
| PS1, SNES, Genesis, Arcade, DOS, NES, GBA, GB | **RetroArch** (`com.retroarch.ra32`) + cores | 9 cores dans `/sdcard/RetroArch/cores/` |

`MainActivity.java` choisit le core par extension (`.nes`â†’nestopia, `.gba`â†’mgba, `.gb`â†’gambatte, `.sfc`â†’snes9x, `.md`â†’genesis, `.zip`â†’fbneo, `.bin/.cue`â†’pcsx).

---

## ðŸŒ TÃ©lÃ©commande Web `:8080`

| Endpoint | Fonction |
|---|---|
| `/` | Interface Liquid Glass complÃ¨te |
| `/api/health` | `pid`, `vmrss_kb`, `theme_code`, `theme`, `ktx_dir`, `last_target` |
| `/api/city` | Ville courante : `name`, `lat`, `lon`, `tz`, `email` |
| `/city/set?name=&lat=&lon=&tz=&email=` | Choisir la ville (mÃ©tÃ©o + fuseau + courriel affichÃ©) |
| `/resume` | **Reprise en un clic** de la derniÃ¨re cible (`{"ok":true}`) |
| `/api/status`, `/api/toolbox/diag` | TempÃ©rature SoC, RAM, IP |
| `/api/convars`, `/convar?set=&val=` | Lecture/bascule des ConVars (`gaia_theme`, profilsâ€¦) |
| `/api/modules90`, `/api/modules90/toggle?id=` | 90 modules (6 familles Ã— 15) |
| `/api/solar/sky` | Ã‰phÃ©mÃ©rides J2000 QuÃ©bec |
| `/api/roms`, `/api/launch_path?path=` | ROMs/WADs et lancement direct |
| `/api/upload?name=` | Envoi ROM/WAD depuis tÃ©lÃ©phone |
| `/api/store`, `/api/store/dl?id=`, `/api/store/status` | GAIA Open Store |
| `/api/vpn/status`, `/api/vpn/switch`, `/api/vpn/config` | Ã‰tat, bascule `CA \| FR \| OFF` et upload `.conf` WireGuard |
| `/api/vol?pct=`, `/nav/hdmi/{1,2,3}`, `/api/wol` | Volume, HDMI, Wake-on-LAN |
| `/api/kbd?text=`, `/api/cast?url=` | Clavier et Cast |

---

## ðŸ’¾ Persistance

- `gaia_state.bin` : **32 octets**, magic `GAIA`, checksum FNV-1a, anti-bootloop (safe mode si â‰¥ 2 Ã©checs), modules + thÃ¨me + profils.
- `last_target.txt` : **fichier sÃ©parÃ©** (format `kind|value` + FNV-1a), ne touche pas au format 32 octets. Ã‰crit Ã  l'unique point de passage `doom_fps::launch_wad`. Relu par `/api/health` et utilisÃ© par `/resume`.
- `city_config.txt` : **fichier sÃ©parÃ©** (`nom|lat|lon|tz|email|checksum hexadÃ©cimal`), modifiable depuis la tÃ©lÃ©commande web. RechargÃ© au dÃ©marrage (`GAIA-CITY : configuration chargee`).

## ðŸ“ Choix de la ville (mÃ©tÃ©o Â· courriels Â· agenda)

La ville n'est plus figÃ©e sur QuÃ©bec. Le module `city_config.rs` expose une structure `Copy` Ã  buffers fixes (**0 allocation** dans la boucle 60 FPS).

| Action | Effet |
|---|---|
| TÃ©lÃ©commande web `:8080` â†’ Â« ðŸ“ Ville, mÃ©tÃ©o & agenda Â» | 7 villes prÃ©dÃ©finies (QuÃ©bec, Paris, MontrÃ©al, Lyon, Londres, Tokyo, New York) + champ courriel |
| `GET /city/set?name=â€¦&lat=â€¦&lon=â€¦&tz=â€¦&email=â€¦` | Applique et persiste (dÃ©codage percent-encoding UTF-8) |
| `GET /convar?set=gaia_city_set&val=nom,lat,lon,tz,email` | MÃªme action via ConVar |
| `GET /api/city` | Lecture de la configuration active |

**BranchÃ© sur** : URL Open-Meteo (forecast + qualitÃ© de l'air), cycle solaire (`day_cycle.rs`), Ã©phÃ©mÃ©rides (`astro_events.rs`), calculs J2000 (`lib.rs`, `solar_globe.rs`) et courriel affichÃ© dans la tuile Â« Rendez-vous Â». Le changement de ville (`/city/set`) recalibre automatiquement le fuseau horaire, l'Ã©lÃ©vation solaire et les passages ISS/planÃ¨tes.

---

## ðŸ”§ Build & dÃ©ploiement

```bash
# 1. VÃ©rification cible (0 erreur / 0 warning attendu)
cargo check --target armv7-linux-androideabi --lib

# 2. Build release (multi-ABI)
cargo build --release --lib --target armv7-linux-androideabi
cargo build --release --lib --target aarch64-linux-android
cp target/armv7-linux-androideabi/release/libgaia.so app/src/main/jniLibs/armeabi-v7a/
cp target/aarch64-linux-android/release/libgaia.so app/src/main/jniLibs/arm64-v8a/
# (ou build_and_deploy.ps1 qui fait les deux ABI)

# 3. APK (Gradle 8.7 local)
gradle.bat assembleDebug --no-daemon

# 4. DÃ©ploiement TV
adb -s <TV_IP>:5555 install -r app/build/outputs/apk/debug/app-debug.apk
adb shell am force-stop org.gaiatv.gaia
adb shell am start -n org.gaiatv.gaia/.MainActivity

# 5. VÃ©rification complÃ¨te
ADB=adb bash scripts/verify_local.sh
curl http://<TV_IP>:8080/api/health
```

âš ï¸ Le linker NDK est un `clang.exe` direct (pas le `.cmd` qui dupplait un guillon). La config est versionnÃ©e dans `.cargo/config.toml`.

---

## ðŸ“¥ Installation pour les utilisateurs (APK signÃ©)

> Installer Gaia-OS TV sur une TV sans builder le source : l'APK release **signÃ© multi-ABI** est publiÃ© dans les Releases GitHub / artifacts CI. RÃ©fÃ©rence : TCL Android 14 (`rtd6748`, ARMv7/PowerVR SGX).

### PrÃ©requis
- TV **Android TV / Google TV**, **Android 14 (API 31+)**.
- ABI **ARM 32 & 64** (`armeabi-v7a` + `arm64-v8a`) inclus dans l'APK (multi-ABI).
- ~125 Mo de PSS disponibles (gate mÃ©moire).

### TÃ©lÃ©chargement
- **Directement dans le dÃ©pÃ´t** : `dist/app-release.apk` (commitÃ©, multi-ABI, signÃ©) + `dist/SHA256SUMS` â€” SHA-256 `410ca67063bd95a6e829c67cff34349a327958360095efc6c89bbb9ee9d4c6b2`. **Aucune GitHub Release v2.1.0 n'est publiÃ©e Ã  ce jour** : utiliser `dist/` ou faire publier la Release.
- **Release GitHub v2.1.0** (Ã  publier) : https://github.com/Eliian3009/Gaia-os-tv/releases/tag/v2.1.0 â€” asset `app-release.apk`.
- Ou artifact CI `gaia-tv-universal-apk` (Actions).
- Empreinte de **certificat** (release) : SHA-256 `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0`.

### Installation
1. Sur la TV : autoriser l'installation depuis des sources inconnues (ParamÃ¨tres â†’ Applications â†’ Â« Installer des apps inconnues Â» / Ã©quivalent).
2. Ouvrir le gestionnaire de fichiers (ou l'APK) et sÃ©lectionner `app-release.apk` â†’ **Installer**. Si Play Protect avertit, Â« Installation quand mÃªme Â» (app signÃ©e, non rÃ©fÃ©rencÃ©e Play Store).
3. VÃ©rifier : l'app s'ouvre en version **2.1.0 / 20100** (About ou `adb shell dumpsys package org.gaiatv.gaia`).

> âš ï¸ **Signature** : la release est signÃ©e avec la **clÃ© release** (diffÃ©rente du debug). Si une version debug/ancienne signature est installÃ©e : sauvegarder `/data/data/org.gaiatv.gaia` puis dÃ©sinstaller avant d'installer la release (risque d'effacement des donnÃ©es privÃ©es). Une mise Ã  jour **releaseâ†’release** (mÃªme clÃ©) s'installe par-dessus sans perdre les donnÃ©es.

### Mise Ã  jour
- TÃ©lÃ©charger la nouvelle release signÃ©e et l'installer par-dessus (mÃªme clÃ© release) : donnÃ©es conservÃ©es.

---

## ðŸ§ª Tests & gates

| Outil | RÃ´le |
|---|---|
| `scripts/verify_local.sh` | check ARM + gate mÃ©moire + `git status` propre |
| `scripts/check_memory_gate.sh` | Ã©choue si PSS > 125 Mo ou dÃ©rive > 5 % vs baseline ; refuse de mesurer si GAIA n'est pas au premier plan |
| `scripts/measure_dpad.sh` | latence de touche |
| `scripts/check_crossfade.sh` | deux captures espacÃ©es de 180 s |
| `.github/workflows/verify.yml` | CI GitHub (`main` / `v*`) : `clippy` + `cargo test` + `cargo-ndk` (`armeabi-v7a` & `arm64-v8a`) + APK & Release |

---

## ðŸ“š DÃ©cisions archivÃ©es

| Document | Statut |
|---|---|
| `0001-doom-lancement.md` | **historique** (pont C abandonnÃ©) |
| `0002-retroarch.md` | **en vigueur** : DOOM natif pour `.WAD`, RetroArch pour les autres systÃ¨mes |
| `0003-panic-policy.md` | `panic="unwind"` + `catch_unwind` prouvÃ© sur 20 cycles |
| `CROISEMENT_GEMINI_V*.md` | vÃ©rification systÃ©matique des affirmations externes |

---

## ðŸš€ Roadmap S2 (usage quotidien)

| Phase | Contenu | Ã‰tat |
|---|---|---|
| **S2.1** | Persistance `last_target` + `GET /resume` | âœ… livrÃ© et vÃ©rifiÃ© |
| **S2.2** | Tampon fixe 5 actions rÃ©centes (`recent_targets.txt` + `/api/recent`) | âœ… livrÃ© et vÃ©rifiÃ© |
| **S2.3** | Bascule circadienne automatique (`gaia_auto_night` + `set_auto_night_active`) | âœ… livrÃ© et vÃ©rifiÃ© |
| **S2.4** | Test de disponibilitÃ© avant lancement (cube grisÃ© `ABSENT` via `PackageManager`) | âœ… livrÃ© et vÃ©rifiÃ© |
| **S2.5** | Indicateur PSS/temp discret dans le HUD (`read_hud_telemetry_cached`) | âœ… livrÃ© et vÃ©rifiÃ© |

La disposition actuelle des 8 tuiles `HOME_TILES` est **prÃ©servÃ©e**.

### ðŸš€ Roadmap S3 & S4 (Multi-TV, Rendu Vivant & SouverainetÃ© Locale)

| Phase | Contenu | Ã‰tat |
|---|---|---|
| S3.1 | Validation physique `arm64-v8a` & APK signÃ© (GitHub Secrets) | â¬œ |
| **S3.2** | Fallback GPU dynamique si `NUM_PROGRAM_BINARY_FORMATS == 0` (`shader_cache.rs`) | âœ… livrÃ© |
| **S3.3** | Save State Visualizer RetroArch (`crates/gaia-retro/src/save_states.rs`, `GET /api/saves`) | âœ… livrÃ© |
| **S3.4** | MÃ©tÃ©o shader dynamique pluie + neige (`upload_weather`) | âœ… livrÃ© |
| **S3.5** | Sonification Karplus-Strong pentatonique live sur D-Pad (`karplus.rs` + AAudio) | âœ… livrÃ© |
| **S4.1** | WebSocket temps rÃ©el `:8080/ws` (`ws_rfc6455.rs` + `/gamepad` < 15 ms + PIN) | âœ… livrÃ© |
| **S4.2** | Navigation UPnP/DLNA complÃ¨te (`dlna_browse.rs`, `/api/dlna/browse` + Cast) | âœ… livrÃ© |
| **S4.3** | Rituels locaux & Focus prÃ©dictif Markov 16Ã—16 (`rituals.rs`, `/api/ritual`) | âœ… livrÃ© |
| **S4.4** | RÃ©veil CEC depuis Standby (`AlarmManager` + `/api/alarm`) | âœ… livrÃ© |
| **S5.1â€“5.4** | Audio spatial : Sweep `/api/audio/sweep`, Silence 0-alloc, EQ contenu `/api/audio/content`, `DynamicsProcessing` global | âœ… livrÃ© |
| **S6â€“S9** | Patine `/api/patina`, Validateur shader `/api/shader/validate`, Local Drop+EXIF `/api/drop`, RÃ¨gles `/api/rules/eval`, Overscan `/api/display/calibration` | âœ… livrÃ© |
| **S10** | Mode Kiosque/PIN (`/api/kiosk`), CI Ã©mulateur `x86_64` + `arm64-v8a` | âœ… livrÃ© |
| **S12** | AirPlay (`_airplay._tcp` + `_raop._tcp`), `VideoView` intÃ©grÃ©, `/play`, `/photo` EXIF-scrubbed, `/api/cast/history` | âœ… livrÃ© |
| **S13â€“S15** | Tuiles gauche `204Ã—204` + patine GPU, Save States & Manette P2 WebRemote, `/api/intent`, rÃ¨gles auto 60s | âœ… livrÃ© |

---

## ðŸ—ºï¸ Roadmap 2026-12-09 â€” qualification release 2.1.0

> IntÃ©gration de `docs/ROADMAP_GAIA_2026-12-09.md` + `docs/PROTOCOLE_TV_2.1.0.md`. Cible : TCL TV (Android 14, `rtd6748`, ARMv7/PowerVR SGX). Release **2.1.0/20100** installÃ©e sur TV (`lastUpdateTime 2026-12-09 15:21:05`, sideload). Statut global : **qualification exÃ©cutÃ©e**, matrice interactive sÃ©mantique et dÃ©cision doomgeneric restent.

### RÃ©sultats de qualification (preuves rÃ©elles)

| ContrÃ´le | RÃ©sultat |
|---|---|
| Install release | Debug dÃ©sinstallÃ© â†’ release installÃ©e (2.1.0/20100, 15:21:05) ; `aapt` : minSdk 31 / target 34, **arm64-v8a + armeabi-v7a** (libgaia/libdoom1993/libboringtun) |
| Certificats | Debug `55361d07â€¦` vs release `6fd81e71â€¦` â†’ **clÃ©s diffÃ©rentes** ; backup `/data/data/org.gaiatv.gaia` tar vÃ©rifiÃ© (6 entrÃ©es : `gaia_state.bin`, `gaia_phases.cfg`â€¦) avant uninstall |
| CI | Run `48397579688` (8409fe4) **vert** : Clippy/Unit Tests + Multi-ABI APK success, smoke Ã©mulateur skip ; `e69f0d0` smoke API 34 vert |
| Cycles/switch | 3 redÃ©marrages stables (PIDs 6053/6237/6391), logcat propre ; SmartTubeâ†’Gaia tÃ¢che restaurÃ©e (PID 6391) ; captures `release-home/cycle1-3/switchback*.png` |
| PSS | Contexte propre (SmartTube/Kodi tuÃ©es, 3 relevÃ©s) : **95000 / 119031 / 103941 Ko** vs debug 122728 / baseline 118124 ; ~130k avec apps tiers en mÃ©moire (contexte, pas fuite) |
| EntrÃ©e ADB | DPAD_DOWN/OK x2 â†’ Ã©crans identiques ; BACK â†’ changement plein Ã©cran ; logcat propre ; PSS 112995 (sÃ©mantique non vÃ©rifiable sur renderer custom) |
| doomgeneric | Dirty sauvegardÃ© (`scratch/doombackup/`), patch `docs/patches/doomgeneric-src.patch` (`git apply --check` OK e257a09), vendor local commit `5a5040c` (5 fichiers/293 insertions) prÃªt Ã  pousser sur un fork |

### Bloquants â€” responsable / prochaine action

| Bloquant | Responsable | Prochaine action | Preuve attendue |
|---|---|---|---|
| Matrice interactive TCL (file browser/apps/installateur/permissions/thÃ¨mes) | Louis + Joanne + sangoku | Interaction manuelle TV ou automatisation niveau renderer (uiautomator ne voit pas les vues custom) | Parcours complets, captures, logcat |
| Push vendor doomgeneric `5a5040c` + pointer superprojet | propriÃ©taire (sangoku) | Pousser sur un fork, mettre Ã  jour le pointer, vÃ©rifier `--strict` Ã©ligible | Fork + `git status` propre + strict vert |
| Gate `--strict` local | Louis | Corriger le chemin clang PE/NDK (CI vert sur checkout propre) | Run `--strict` vert |
| S2.1 Â« Continuer Â» / appairage rÃ©seau / 20 redÃ©marrages | Joanne + Guye + Louis | SpÃ©cifier/implÃ©menter/valider sur release | Tests D-Pad, spec, 20 redÃ©marrages, logcat |

### Reste / prochaines Ã©tapes
- Matrice interactive sÃ©mantique (manuel/rendu) â€” principal gap fonctionnel.
- Push vendor doomgeneric + gate `--strict` local (outillage NDK).
- S2.1 Â« Continuer Â», appairage rÃ©seau, protocole 20 redÃ©marrages sur release.

DÃ©tails complets : [docs/ROADMAP_GAIA_2026-12-09.md](docs/ROADMAP_GAIA_2026-12-09.md) Â· protocole TV : [docs/PROTOCOLE_TV_2.1.0.md](docs/PROTOCOLE_TV_2.1.0.md) Â· patch doomgeneric : [docs/patches/doomgeneric-src.patch](docs/patches/doomgeneric-src.patch).

---

## âš–ï¸ Licence

- Code Rust / Java : **projet personnel**.
- `freedoom1.wad`, `freedoom2.wad` : BSD, redistribuables.
- `doom1.wad` (shareware v1.9) : redistribuable selon les termes historiques id Software.
- **`DOOM.WAD`, `DOOM2.WAD`, `PLUTONIA.WAD`, `TNT.WAD`** : propriÃ©taires (id Software / Bethesda) â€” **usage personnel strict**. Ne jamais committer ni embarquer dans un APK. Le dossier `wads/` est exclu par `.gitignore`.
- Cores RetroArch : tÃ©lÃ©chargÃ©s depuis `buildbot.libretro.com` (source officielle), non versionnÃ©s.

---

## ðŸ§  Analyse critique

**ThÃ¨se.** Un cÅ“ur natif Rust + OpenGL ES 3.0 Ã©vite la lourdeur des WebView sur un SoC TV ARMv7, tout en offrant Liquid Glass, un planÃ©tarium J2000 et des DSP sans allocation par frame. La TV reste Ã©purÃ©e pour le canapÃ© ; le tÃ©lÃ©phone `:8080` absorbe l'administration.

**AntithÃ¨se.** Le rendu GLSL Ã©crit Ã  la main et le pont Java demandent une discipline stricte. Les WAD commerciaux ne peuvent pas Ãªtre redistribuÃ©s. Le tableau des nouvelles est un corpus embarquÃ© (`CHALK_NEWS_45`) â€” fiable hors ligne mais non actualisÃ©. Le budget mÃ©moire rÃ©el (~112 Mo) est bien au-delÃ  des 35 Mo initiaux : le plafond a Ã©tÃ© recalibrÃ© Ã  125 Mo avec alerte de dÃ©rive, plutÃ´t que de sacrifier le rendu 4K.

**Conclusion.** AprÃ¨s stabilisation (`S1-stable`), le projet est un produit cohÃ©rent, testable et utilisable au quotidien : reprise en un clic, 9 cores, 24 WAD, deux thÃ¨mes diurnes, diagnostics accessibles depuis le tÃ©lÃ©phone. La prioritÃ© suivante n'est plus la technique mais la **dÃ©couvrabilitÃ©** des fonctions dÃ©jÃ  prÃ©sentes, sans toucher Ã  la disposition validÃ©e.

> Un document dÃ©crit une intention. Le disque et la TV dÃ©crivent la vÃ©ritÃ©. La vÃ©ritÃ© gagne.

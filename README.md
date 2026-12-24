# 🌳 GAIA-TV OS

> **Environnement TV natif Rust + OpenGL ES 3.0 + Android JNI** pour Google TV / Android TV. TV de référence : **TCL Smart TV · Android 14 · build `G10-user 14 UTT2.250416.001` · plateforme `rtd6748` · ARMv7 · PowerVR SGX (OpenGL ES 3.2)**. Esthétique **Bento Liquid Glass / Washi Sumi-e**, télécommande Web `:8080`, planétarium J2000, console rétro unifiée et **GAIA Open Store**.

> ⚠️ L'ancienne référence « RTD2875P · PowerVR BXE-4-32 · Android 12 » venait de l'historique du projet. Les valeurs ci-dessus sont les **vraies relevées sur la TV** (`getprop`, `dumpsys SurfaceFlinger`).

`cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning** (Windows + Android NDK) · tests workspace : **254/254 passés** (dont fuzzing 12 000 entrées `parser_fuzz`) + **43** routes JVM `CommandDispatcher` + **multi-manettes 1–4P** `GamepadSlotRegistryJvmTest` · **Moteur maison GAIA-GZDoom** (renderer 3D GLES 3.0 1080p60 + triangulation à trous Eberly + atlas **128 couches** priorisé carte + correctif `clip.w` PowerVR + **69 SFX DMX** vérifiés sur Freedoom1) · **Xbox Game Pass / Cloud Gaming** intégré · **WebRemote PWA v3** (Boîte Noire **D3.js v7** `/diag`, **Studio WebGL2** `/studio`, pavé tactile swipe D-Pad) · **Libretro `RetroRunner` + Rewind RLE** & sous-titres SRT/VTT live (daemon + pastille `26sp`) · plus gros fichier source : **1 470 lignes** (cible `< 1 500`) · Release APK multi-ABI R8 (**`2.3.0 / 20300`**) : `dist/app-release.apk`.

---

## 📸 Captures réelles (TV `1920×1080` & WebRemote `:8080`)

| Accueil Bento · Switch VPN `CA` actif (`104.28.212.176`) | Cycle Solaire 24h synchronisé (`06h` Aube) |
| :---: | :---: |
| ![Accueil TV VPN CA](docs/screenshots/home_vpn_ca_live.png) | ![Tour Solaire 24h](docs/screenshots/home_solar_tour_06h.png) |

| Vidéos (Streaming) | Jeux Rétro & DOOM (`libdoom1993.so`) |
| :---: | :---: |
| ![Modale Vidéos](docs/screenshots/modal_videos.png) | ![Modale Jeux](docs/screenshots/modal_jeux.png) |

| Sources HDMI & eARC | GAIA · Modules Système |
| :---: | :---: |
| ![Modale HDMI](docs/screenshots/modal_hdmi.png) | ![Modale Modules](docs/screenshots/modal_modules.png) |

| Observatoire Météo & Éphéméride Québec | Agenda Google Calendar |
| :---: | :---: |
| ![Modale Météo](docs/screenshots/modal_meteo.png) | ![Modale Calendrier](docs/screenshots/modal_calendrier.png) |

| Apps & GAIA Open Store | Télécommande QR & WebRemote `:8080` |
| :---: | :---: |
| ![Modale Apps & Store](docs/screenshots/modal_apps_store.png) | ![Modale QR](docs/screenshots/modal_qr_webremote.png) |

| Globe 3D J2000 & Aurores Boréales | Veille Washi Sumi-e + Tableau des Nouvelles |
| :---: | :---: |
| ![Globe 3D](docs/screenshots/globe_3d_aurora.png) | ![Veille Washi Sumi-e](docs/screenshots/screensaver_washi_news.png) |

| Télécommande `:8080` (Design matériel + D-Pad circulaire) | Toolbox, Open Store & 90 modules (`ON`/`OFF` vs `▶`) |
| :---: | :---: |
| ![Télécommande :8080](docs/screenshots/webremote_new_ui.png) | ![WebRemote Store et Modules](docs/screenshots/webremote_store_modules90.png) |


---

## 📺 Compatibilité TV

### ✅ Modèle validé (un seul — toutes les mesures de ce README viennent de celui-ci)

| Champ | Valeur réelle (`getprop`) |
|---|---|
| Marque / modèle | **TCL · Smart TV** (`ro.product.brand=TCL`, `ro.product.model=Smart TV`) |
| Android | **14** (`ro.build.version.release=14`) |
| Build | `G10-user 14 UTT2.250416.001 AU12 release-keys` |
| Plateforme SoC | **`rtd6748`** (`ro.board.platform` / `ro.hardware`) |
| ABI | **armeabi-v7a** (32 bits) |
| GPU | **Imagination Technologies PowerVR SGX · OpenGL ES 3.2 build 23.2@6491706** |

Toutes les mesures (PSS, FPS, cycles de redémarrage, latence, lancement WAD) ont été faites sur **cette TV uniquement**. Aucun autre modèle n'a été testé.

### 🧩 Critères techniques requis (déduits du code, pas validés sur d'autres TV)

| Exigence | Source dans le projet |
|---|---|
| Android TV / Google TV, **API ≥ 31** | `AndroidManifest.xml` : `minSdk 31`, `targetSdk 34`, `LEANBACK_LAUNCHER` |
| ABI **ARM 32 & 64 bits** (`armeabi-v7a`, `arm64-v8a`) | `app/build.gradle` : `abiFilters 'armeabi-v7a', 'arm64-v8a'` (CI multi-ABI) |
| **OpenGL ES 3.0+** | `AndroidManifest.xml` : `glEsVersion 0x00030002` ; shaders GLSL ES 3.0 |
| Télécommande D-Pad / manette | `MainActivity.java` : `handleKey`, axes joystick |
| Stockage externe accessible | `/sdcard/Android/data/org.gaiatv.gaia/files/` (KTX, WAD) |
| ~125 Mo de PSS disponibles | Gate recalibré `scripts/check_memory_gate.sh` |

### ❌ Non validé / à ne pas supposer

- **Android 12, TCL RTD2875P, PowerVR BXE-4-32** : références historiques, **plus présentes sur la TV testée**. Le code ARMv7 reste compilable mais le rendu n'a pas été revérifié sur ce matériel.
- **Android 10/11, ARM64 (arm64-v8a), x86** : `arm64-v8a` est désormais compilé et packagé en CI GitHub, mais n'a pas encore été mesuré sur TV physique 64 bits.
- **Autres marques (Sony, Philips, Hisense, Samsung…)** : `HdmiController.java` utilise `TvInputManager` (label + index positionnel) et des profils constructeurs (`tcl`, `sony`, `philips`, `hisense`, `samsung`, `generic`), mais seul le matériel TCL a été validé en réel.
- **TV sans stockage externe accessible ni ADB** : les 52 KTX du fond évolutif doivent être poussés manuellement ; sans eux, le fond retombe en mode dégradé (d'où le fallback `base_dir` corrigé).

> Règle : un modèle n'est « compatible » que s'il a été réellement déployé et mesuré. Ici, **un seul l'est**.

---

## ✅ État vérifié (preuves de commande)

| Contrôle | Valeur réelle |
|---|---|
| Fichiers sources Rust / Java | **156 fichiers `.rs`** ; **aucun fichier > 1 298 lignes** (Lot 10) |
| `cargo clippy --workspace --lib -- -D warnings` | **0 erreur, 0 warning** (Windows + Android NDK `armeabi-v7a`) ; 55/55 `unsafe` avec `// SAFETY:` |
| `cargo test --workspace -- --test-threads=1` | **170/170 passés**, 0 échec (`63 + 3 golden + 27 + 30 + 42 + 5`) + test JVM `CommandDispatcher` (42 routes) |
| AirPlay RAOP ALAC + AES (Lot 11.1–11.7) | Décodeur ALAC bit-exact pur Rust + RSA-2048 OAEP-SHA1 + AES-128-CBC + gigue 2 s + NTP `0x80 0xD3` + MAC `ANDROID_ID` (`62:A9:A3:B2:64:87`) + `raop_underruns: 0` vérifiés live TV |
| Release `2.3.0 / 20300` & R8 (Lot 12) | `minifyEnabled true` + `shrinkResources true` (`11 864 191` o), **20/20 cycles TV** (0 erreur JNI/crash), PSS médian **103 596 Ko**, D-Pad **11,6 ms**, persistance TLV v2 (`GAIA`), `scripts/release.ps1` + `deny.toml` |
| Golden Images & Shaders | **5 scènes PPM hors écran** (`home`, `slate`, `oled`, `slideshow`, `globe`, CI Mesa) · **25/25 shaders** `shaders/*.glsl` validés PowerVR |
| Nouveaux modules (`gaia-core` / `companion` / `audio`) | **`raop` + `raop_pcm`**, **`i18n` (FR/EN)**, **`onboarding`**, **`dev_console`**, **`stutter_guard`**, **`upnp_dlna`** |
| Endpoints `:8080` récents | `/api/auth/{status,login,logout}`, `/api/raop/{status,artwork}`, `/api/queue*`, `/api/rules*`, `/api/saves/thumb`, `/api/themes/packs`, `/api/backup/{export,import}` |
| Build release / APK | `BUILD SUCCESSFUL` (`cargo ndk` multi-ABI + `sign_release.ps1` -> `dist/app-release.apk`) |
| Stabilité FFI | **20/20 cycles** `am force-stop` + `am start`, 0 `GAIA PANIC FFI` (`docs/PROTOCOLE_TV_2.2.0.md`) |
| PSS mesuré sur TV | **114 927 / 114 706 Ko** stabilisé en contexte propre (pic initial KTX 137 105 Ko) |
| Latence D-Pad | **~45 ms** (33–53 ms, `ViewRootImpl` → `GAIA-RUST-KEY`) |
| Thème & Cycle Solaire | **Dan Da Dan V2** actif, 52/52 KTX chargés et synchronisés sur `hour_f` |
| VPN WireGuard natif | **`boringtun` + `GaiaVpnService`** (`CA \| FR` switch), changement d'IP réel vérifié |
| Jeux | **9 cores** RetroArch + **24 WAD** (63 Mo) |
| Reprise | `last_target` persisté, `GET /resume` prouvé après reboot |
| Dépôt | propre, workspace modulaire (`crates/*`) |

---

## 🏗️ Architecture

### 1. Système global

```mermaid
flowchart TD
    UI["Écran TV 1080p (OpenGL ES 3.0)"]
    WEB["Télécommande Web :8080 (Liquid Glass)"]
    RUST["Cœur Natif Rust (libgaia.so · multi-ABI v7a+arm64)"]
    JAVA["Pont Android Java (MainActivity.java)"]
    PERSIST["Persistance (gaia_state.bin 32 B + last_target.txt)"]
    DATA["Sources Live (Open-Meteo · Google Calendar · J2000 · USB)"]
    WEB -- "HTTP GET (:8080)" --> RUST
    RUST -- "Rendu 0-alloc + shaders GLSL" --> UI
    RUST -- "IPC launch_cmd.txt / stockage interne" --> JAVA
    JAVA -- "HDMI · AudioManager · RetroArch · APK/WAD DL" --> UI
    RUST <--> PERSIST
    DATA --> RUST
```

### 2. Pipeline graphique

```mermaid
flowchart LR
    BG["Fond 4K ETC2/KTX (52 phases)"] --> BENTO["BentoRenderer + Dual Kawase"]
    ASTRO["Planétarium J2000 + aurores"] --> BENTO
    VEILLE["Veille Washi Sumi-e + 45 nouvelles"] --> BENTO
    BENTO --> TV["Dalle TV 60 Hz / ALLM"]
    AUDIO["DSP 0-alloc (EQ · DRC · V-Bass · Binaural · MOD)"] --> AAUDIO["AAudio / eARC"]
```

### 3. Cycle diurne
`DIURNAL_PHASES` contient **52 entrées** (13 horaires × 4 variantes) de `01h30` à `23h30`. Le shader applique `hermite` puis `smoothstep(0.47, 0.53)` pour éviter le ghosting entre phases. Deux thèmes basculables : **Mont Fuji** et **Dan Da Dan** (`gaia_theme=1`).

---

## 🗂️ Arborescence

> 📋 Liste détaillée des **76 modules et de leurs fonctionnalités** : [docs/MODULES.md](docs/MODULES.md).

```text
C:\GAIA-TV\gaia-native/
├── Cargo.toml / Cargo.lock          # multi-ABI + LTO fat + panic=unwind
├── .cargo/config.toml               # clang.exe NDK + cortex-a55 (versionné, 0 warning)
├── .github/workflows/verify.yml     # CI : cargo check + build release ARM
├── build_and_deploy.ps1             # Build Rust multi-ABI (v7a+arm64) + Gradle APK + deploy TV + check logcat
├── check.ps1                        # Vérification rapide locale
├── README.md
├── crates/
│   ├── gaia-core/                   # Profiler, gouverneur thermique, Pomodoro, toasts, ring_log
│   ├── gaia-audio/                  # DSP 0-alloc (EQ, DRC, V-Bass, binaural, musique générative)
│   ├── gaia-companion/              # WebRemote HTML, mDNS, MQTT lite
│   └── gaia-retro/                  # Bridge libretro & scanner ROMs/WADs
├── scripts/
│   ├── legacy/                      # Anciens scripts de patch/migration archivés
│   ├── check_memory_gate.sh         # PSS < 125 Mo + alerte dérive 5 %
│   ├── verify_local.sh              # check + gate + git propre
│   ├── measure_dpad.sh              # latence de touche
│   └── check_crossfade.sh           # contrôle visuel du fond
├── docs/
│   ├── decisions/                   # 0001 (historique), 0002 (RetroArch), 0003 (panic)
│   ├── CROISEMENT_GEMINI_V*.md      # vérification des réponses externes
│   ├── DECOMPOSITION_PSS.md
│   ├── S2_ROADMAP_PRODUIT.md
│   └── screenshots/
├── app/src/main/
│   ├── AndroidManifest.xml
│   ├── assets/                      # atlas & textures
│   ├── jniLibs/armeabi-v7a/         # libgaia.so + libdoom1993.so
│   └── java/org/gaiatv/gaia/MainActivity.java   # pont JNI, HDMI, AudioManager, RetroArch
├── assets/
│   ├── diurnal_ktx_4k/              # Mont Fuji (52 KTX)
│   ├── diurnal_dandadan_ktx_4k/     # Dan Da Dan (52 KTX)
│   └── earth_*.raw_rgb
├── wads/                            # 24 WAD (usage personnel, NON versionnés)
└── src/                             # 77 modules Rust
    ├── lib.rs                       # android_main, :8080, reprise, launchers
    ├── bento_renderer.rs / renderer.rs / app_shell.rs
    ├── solar_globe.rs / chalkboard_news.rs / live_weather.rs
    ├── doom_fps.rs                  # moteur DOOM natif (voie .WAD)
    ├── gaia_persist.rs              # 32 B + last_target.txt
    └── ...
```

> Les anciens modules `doom1993.rs`, `doom_wad.rs`, `doom_bridge.rs` etc. sont archivés dans `backups/orphan_modules_20261129/` (non déclarés dans `lib.rs`). Le moteur actif est `doom_fps.rs`.

---

## 🎮 Jeux — deux voies complémentaires

| Cible | Voie | Preuve |
|---|---|---|
| `.WAD` / DOOM I, II, Plutonia, TNT | **Moteur natif `doom_fps.rs`** dans `libgaia.so` | `GAIA-DOOM-FPS : Boot natif DOOM I ... sur DOOM.WAD` |
| PS1, SNES, Genesis, Arcade, DOS, NES, GBA, GB | **RetroArch** (`com.retroarch.ra32`) + cores | 9 cores dans `/sdcard/RetroArch/cores/` |

`MainActivity.java` choisit le core par extension (`.nes`→nestopia, `.gba`→mgba, `.gb`→gambatte, `.sfc`→snes9x, `.md`→genesis, `.zip`→fbneo, `.bin/.cue`→pcsx).

---

## 🌐 Télécommande Web `:8080`

| Endpoint | Fonction |
|---|---|
| `/` | Interface Liquid Glass complète |
| `/api/health` | `pid`, `vmrss_kb`, `theme_code`, `theme`, `ktx_dir`, `last_target` |
| `/api/city` | Ville courante : `name`, `lat`, `lon`, `tz`, `email` |
| `/city/set?name=&lat=&lon=&tz=&email=` | Choisir la ville (météo + fuseau + courriel affiché) |
| `/resume` | **Reprise en un clic** de la dernière cible (`{"ok":true}`) |
| `/api/status`, `/api/toolbox/diag` | Température SoC, RAM, IP |
| `/api/convars`, `/convar?set=&val=` | Lecture/bascule des ConVars (`gaia_theme`, profils…) |
| `/api/modules90`, `/api/modules90/toggle?id=` | 90 modules (6 familles × 15) |
| `/api/solar/sky` | Éphémérides J2000 Québec |
| `/api/roms`, `/api/launch_path?path=` | ROMs/WADs et lancement direct |
| `/api/upload?name=` | Envoi ROM/WAD depuis téléphone |
| `/api/store`, `/api/store/dl?id=`, `/api/store/status` | GAIA Open Store |
| `/api/vpn/status`, `/api/vpn/switch`, `/api/vpn/config` | État, bascule `CA \| FR \| OFF` et upload `.conf` WireGuard |
| `/api/vol?pct=`, `/nav/hdmi/{1,2,3}`, `/api/wol` | Volume, HDMI, Wake-on-LAN |
| `/api/kbd?text=`, `/api/cast?url=` | Clavier et Cast |

---

## 💾 Persistance

- `gaia_state.bin` : **32 octets**, magic `GAIA`, checksum FNV-1a, anti-bootloop (safe mode si ≥ 2 échecs), modules + thème + profils.
- `last_target.txt` : **fichier séparé** (format `kind|value` + FNV-1a), ne touche pas au format 32 octets. Écrit à l'unique point de passage `doom_fps::launch_wad`. Relu par `/api/health` et utilisé par `/resume`.
- `city_config.txt` : **fichier séparé** (`nom|lat|lon|tz|email|checksum hexadécimal`), modifiable depuis la télécommande web. Rechargé au démarrage (`GAIA-CITY : configuration chargee`).

## 📍 Choix de la ville (météo · courriels · agenda)

La ville n'est plus figée sur Québec. Le module `city_config.rs` expose une structure `Copy` à buffers fixes (**0 allocation** dans la boucle 60 FPS).

| Action | Effet |
|---|---|
| Télécommande web `:8080` → « 📍 Ville, météo & agenda » | 7 villes prédéfinies (Québec, Paris, Montréal, Lyon, Londres, Tokyo, New York) + champ courriel |
| `GET /city/set?name=…&lat=…&lon=…&tz=…&email=…` | Applique et persiste (décodage percent-encoding UTF-8) |
| `GET /convar?set=gaia_city_set&val=nom,lat,lon,tz,email` | Même action via ConVar |
| `GET /api/city` | Lecture de la configuration active |

**Branché sur** : URL Open-Meteo (forecast + qualité de l'air), cycle solaire (`day_cycle.rs`), éphémérides (`astro_events.rs`), calculs J2000 (`lib.rs`, `solar_globe.rs`) et courriel affiché dans la tuile « Rendez-vous ». Le changement de ville (`/city/set`) recalibre automatiquement le fuseau horaire, l'élévation solaire et les passages ISS/planètes.

---

## 🔧 Build & déploiement

```bash
# 1. Vérification cible (0 erreur / 0 warning attendu)
cargo check --target armv7-linux-androideabi --lib

# 2. Build release (multi-ABI)
cargo build --release --lib --target armv7-linux-androideabi
cargo build --release --lib --target aarch64-linux-android
cp target/armv7-linux-androideabi/release/libgaia.so app/src/main/jniLibs/armeabi-v7a/
cp target/aarch64-linux-android/release/libgaia.so app/src/main/jniLibs/arm64-v8a/
# (ou build_and_deploy.ps1 qui fait les deux ABI)

# 3. APK (Gradle 8.7 local)
gradle.bat assembleDebug --no-daemon

# 4. Déploiement TV
adb -s <TV_IP>:5555 install -r app/build/outputs/apk/debug/app-debug.apk
adb shell am force-stop org.gaiatv.gaia
adb shell am start -n org.gaiatv.gaia/.MainActivity

# 5. Vérification complète
ADB=adb bash scripts/verify_local.sh
curl http://<TV_IP>:8080/api/health
```

⚠️ Le linker NDK est un `clang.exe` direct (pas le `.cmd` qui dupplait un guillon). La config est versionnée dans `.cargo/config.toml`.

---

## 📥 Installation pour les utilisateurs (APK signé)

> Installer Gaia-OS TV sur une TV sans builder le source : l'APK release **signé multi-ABI** est disponible dans `dist/` (commité) et les artifacts CI ; aucune Release GitHub taggée n'est encore publiée (secrets keystore à configurer). Référence : TCL Android 14 (`rtd6748`, ARMv7/PowerVR SGX).

### Prérequis
- TV **Android TV / Google TV**, **Android 14 (API 31+)**.
- ABI **ARM 32 & 64** (`armeabi-v7a` + `arm64-v8a`) inclus dans l'APK (multi-ABI).
- ~125 Mo de PSS disponibles (gate mémoire).

### Téléchargement
- **Directement dans le dépôt** : `dist/app-release.apk` (commité, multi-ABI, signé) + `dist/SHA256SUMS` — SHA-256 `5fce17a95e999200526a401c647a723f0280e1620606cbe16c420df357af6519` (**`v2.3.0 / 20300`**, `12 335 295` octets). **Aucune GitHub Release taggée n'est encore publiée** (secrets keystore Actions à configurer) : utiliser `dist/app-release.apk`.
- **Release GitHub v2.3.0** (à publier après ajout des secrets keystore) : https://github.com/Eliian3009/Gaia-os-tv/releases/tag/v2.3.0 — asset `app-release.apk`.
- Ou artifact CI `gaia-tv-universal-apk` (Actions).
- Empreinte de **certificat** (release) : SHA-256 `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0`.

### Installation
1. Sur la TV : autoriser l'installation depuis des sources inconnues (Paramètres → Applications → « Installer des apps inconnues » / équivalent).
2. Ouvrir le gestionnaire de fichiers (ou l'APK) et sélectionner `app-release.apk` → **Installer**. Si Play Protect avertit, « Installation quand même » (app signée, non référencée Play Store).
3. Vérifier : l'app s'ouvre en version **2.3.0 / 20300** (About ou `adb shell dumpsys package org.gaiatv.gaia`).

> ⚠️ **Signature** : la release est signée avec la **clé release** (différente du debug). Si une version debug/ancienne signature est installée : sauvegarder `/data/data/org.gaiatv.gaia` puis désinstaller avant d'installer la release (risque d'effacement des données privées). Une mise à jour **release→release** (même clé) s'installe par-dessus sans perdre les données.

### Mise à jour
- Télécharger la nouvelle release signée et l'installer par-dessus (même clé release) : données conservées.

---

## 🧪 Tests & gates

| Outil | Rôle |
|---|---|
| `scripts/verify_local.sh` | check ARM + gate mémoire + `git status` propre |
| `scripts/check_memory_gate.sh` | échoue si PSS > 125 Mo ou dérive > 5 % vs baseline ; refuse de mesurer si GAIA n'est pas au premier plan |
| `scripts/measure_dpad.sh` | latence de touche |
| `scripts/check_crossfade.sh` | deux captures espacées de 180 s |
| `.github/workflows/verify.yml` | CI GitHub (`main` / `v*`) : `clippy` + `cargo test` + `cargo-ndk` (`armeabi-v7a` & `arm64-v8a`) + APK & Release |

---

## 📚 Décisions archivées

| Document | Statut |
|---|---|
| `0001-doom-lancement.md` | **historique** (pont C abandonné) |
| `0002-retroarch.md` | **en vigueur** : DOOM natif pour `.WAD`, RetroArch pour les autres systèmes |
| `0003-panic-policy.md` | `panic="unwind"` + `catch_unwind` prouvé sur 20 cycles |
| `CROISEMENT_GEMINI_V*.md` | vérification systématique des affirmations externes |

---

## 🚀 Roadmap S2 (usage quotidien)

| Phase | Contenu | État |
|---|---|---|
| **S2.1** | Persistance `last_target` + `GET /resume` | ✅ livré et vérifié |
| **S2.2** | Tampon fixe 5 actions récentes (`recent_targets.txt` + `/api/recent`) | ✅ livré et vérifié |
| **S2.3** | Bascule circadienne automatique (`gaia_auto_night` + `set_auto_night_active`) | ✅ livré et vérifié |
| **S2.4** | Test de disponibilité avant lancement (cube grisé `ABSENT` via `PackageManager`) | ✅ livré et vérifié |
| **S2.5** | Indicateur PSS/temp discret dans le HUD (`read_hud_telemetry_cached`) | ✅ livré et vérifié |

La disposition actuelle des 8 tuiles `HOME_TILES` est **préservée**.

### 🚀 Roadmap S3 & S4 (Multi-TV, Rendu Vivant & Souveraineté Locale)

| Phase | Contenu | État |
|---|---|---|
| S3.1 | Validation physique `arm64-v8a` & APK signé (GitHub Secrets) | ⬜ |
| **S3.2** | Fallback GPU dynamique si `NUM_PROGRAM_BINARY_FORMATS == 0` (`shader_cache.rs`) | ✅ livré |
| **S3.3** | Save State Visualizer RetroArch (`crates/gaia-retro/src/save_states.rs`, `GET /api/saves`) | ✅ livré |
| **S3.4** | Météo shader dynamique pluie + neige (`upload_weather`) | ✅ livré |
| **S3.5** | Sonification Karplus-Strong pentatonique live sur D-Pad (`karplus.rs` + AAudio) | ✅ livré |
| **S4.1** | WebSocket temps réel `:8080/ws` (`ws_rfc6455.rs` + `/gamepad` < 15 ms + PIN) | ✅ livré |
| **S4.2** | Navigation UPnP/DLNA complète (`dlna_browse.rs`, `/api/dlna/browse` + Cast) | ✅ livré |
| **S4.3** | Rituels locaux & Focus prédictif Markov 16×16 (`rituals.rs`, `/api/ritual`) | ✅ livré |
| **S4.4** | Réveil CEC depuis Standby (`AlarmManager` + `/api/alarm`) | ✅ livré |
| **S5.1–5.4** | Audio spatial : Sweep `/api/audio/sweep`, Silence 0-alloc, EQ contenu `/api/audio/content`, `DynamicsProcessing` global | ✅ livré |
| **S6–S9** | Patine `/api/patina`, Validateur shader `/api/shader/validate`, Local Drop+EXIF `/api/drop`, Règles `/api/rules/eval`, Overscan `/api/display/calibration` | ✅ livré |
| **S10** | Mode Kiosque/PIN (`/api/kiosk`), CI émulateur `x86_64` + `arm64-v8a` | ✅ livré |
| **S12** | AirPlay (`_airplay._tcp` + `_raop._tcp`), `VideoView` intégré, `/play`, `/photo` EXIF-scrubbed, `/api/cast/history` | ✅ livré |
| **S13–S15** | Tuiles gauche `204×204` + patine GPU, Save States & Manette P2 WebRemote, `/api/intent`, règles auto 60s | ✅ livré |

---

## 🗺️ Roadmap 2026-12-09 — qualification release 2.1.0

> Intégration de `docs/ROADMAP_GAIA_2026-12-09.md` + `docs/PROTOCOLE_TV_2.1.0.md`. Cible : TCL TV (Android 14, `rtd6748`, ARMv7/PowerVR SGX). Release **2.1.0/20100** installée sur TV (`lastUpdateTime 2026-12-09 15:21:05`, sideload). Statut global : **qualification exécutée**, matrice interactive sémantique et décision doomgeneric restent.

### Résultats de qualification (preuves réelles)

| Contrôle | Résultat |
|---|---|
| Install release | Debug désinstallé → release installée (2.1.0/20100, 15:21:05) ; `aapt` : minSdk 31 / target 34, **arm64-v8a + armeabi-v7a** (libgaia/libdoom1993/libboringtun) |
| Certificats | Debug `55361d07…` vs release `6fd81e71…` → **clés différentes** ; backup `/data/data/org.gaiatv.gaia` tar vérifié (6 entrées : `gaia_state.bin`, `gaia_phases.cfg`…) avant uninstall |
| CI | Run `48397579688` (8409fe4) **vert** : Clippy/Unit Tests + Multi-ABI APK success, smoke émulateur skip ; `e69f0d0` smoke API 34 vert |
| Cycles/switch | 3 redémarrages stables (PIDs 6053/6237/6391), logcat propre ; SmartTube→Gaia tâche restaurée (PID 6391) ; captures `release-home/cycle1-3/switchback*.png` |
| PSS | Contexte propre (SmartTube/Kodi tuées, 3 relevés) : **95000 / 119031 / 103941 Ko** vs debug 122728 / baseline 118124 ; ~130k avec apps tiers en mémoire (contexte, pas fuite) |
| Entrée ADB | DPAD_DOWN/OK x2 → écrans identiques ; BACK → changement plein écran ; logcat propre ; PSS 112995 (sémantique non vérifiable sur renderer custom) |
| doomgeneric | Dirty sauvegardé (`scratch/doombackup/`), patch `docs/patches/doomgeneric-src.patch` (`git apply --check` OK e257a09), vendor local commit `5a5040c` (5 fichiers/293 insertions) prêt à pousser sur un fork |

### Bloquants — responsable / prochaine action

| Bloquant | Responsable | Prochaine action | Preuve attendue |
|---|---|---|---|
| Matrice interactive TCL (file browser/apps/installateur/permissions/thèmes) | Louis + Joanne + sangoku | Interaction manuelle TV ou automatisation niveau renderer (uiautomator ne voit pas les vues custom) | Parcours complets, captures, logcat |
| Push vendor doomgeneric `5a5040c` + pointer superprojet | propriétaire (sangoku) | Pousser sur un fork, mettre à jour le pointer, vérifier `--strict` éligible | Fork + `git status` propre + strict vert |
| Gate `--strict` local | Louis | Corriger le chemin clang PE/NDK (CI vert sur checkout propre) | Run `--strict` vert |
| S2.1 « Continuer » / appairage réseau / 20 redémarrages | Joanne + Guye + Louis | Spécifier/implémenter/valider sur release | Tests D-Pad, spec, 20 redémarrages, logcat |

### Reste / prochaines étapes
- Matrice interactive sémantique (manuel/rendu) — principal gap fonctionnel.
- Push vendor doomgeneric + gate `--strict` local (outillage NDK).
- S2.1 « Continuer », appairage réseau, protocole 20 redémarrages sur release.

Détails complets : [docs/ROADMAP_GAIA_2026-12-12.md](docs/ROADMAP_GAIA_2026-12-12.md) (Lots 8 à 13, `v2.3.0` → `v3.0`) · historique 2.1.0 : [docs/ROADMAP_GAIA_2026-12-09.md](docs/ROADMAP_GAIA_2026-12-09.md) · protocole TV 2.2.0 : [docs/PROTOCOLE_TV_2.2.0.md](docs/PROTOCOLE_TV_2.2.0.md) · patch doomgeneric : [docs/patches/doomgeneric-src.patch](docs/patches/doomgeneric-src.patch).

---

## ⚖️ Licence

- Code Rust / Java : **projet personnel**.
- `freedoom1.wad`, `freedoom2.wad` : BSD, redistribuables.
- `doom1.wad` (shareware v1.9) : redistribuable selon les termes historiques id Software.
- **`DOOM.WAD`, `DOOM2.WAD`, `PLUTONIA.WAD`, `TNT.WAD`** : propriétaires (id Software / Bethesda) — **usage personnel strict**. Ne jamais committer ni embarquer dans un APK. Le dossier `wads/` est exclu par `.gitignore`.
- Cores RetroArch : téléchargés depuis `buildbot.libretro.com` (source officielle), non versionnés.

---

## 🧠 Analyse critique

**Thèse.** Un cœur natif Rust + OpenGL ES 3.0 évite la lourdeur des WebView sur un SoC TV ARMv7, tout en offrant Liquid Glass, un planétarium J2000 et des DSP sans allocation par frame. La TV reste épurée pour le canapé ; le téléphone `:8080` absorbe l'administration.

**Antithèse.** Le rendu GLSL écrit à la main et le pont Java demandent une discipline stricte. Les WAD commerciaux ne peuvent pas être redistribués. Le tableau des nouvelles est un corpus embarqué (`CHALK_NEWS_45`) — fiable hors ligne mais non actualisé. Le budget mémoire réel (~112 Mo) est bien au-delà des 35 Mo initiaux : le plafond a été recalibré à 125 Mo avec alerte de dérive, plutôt que de sacrifier le rendu 4K.

**Conclusion.** Après stabilisation (`S1-stable`), le projet est un produit cohérent, testable et utilisable au quotidien : reprise en un clic, 9 cores, 24 WAD, deux thèmes diurnes, diagnostics accessibles depuis le téléphone. La priorité suivante n'est plus la technique mais la **découvrabilité** des fonctions déjà présentes, sans toucher à la disposition validée.

> Un document décrit une intention. Le disque et la TV décrivent la vérité. La vérité gagne.

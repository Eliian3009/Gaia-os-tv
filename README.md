# 🌳 GAIA-TV OS

> **Environnement TV natif Rust + OpenGL ES 3.0 + Android JNI** conçu pour Google TV / Android TV (TV réelle : **Android 14 · build G10 UTT2.250416.001 · ARMv7** ; historique TCL Realtek RTD2875P · PowerVR BXE-4-32), alliant esthétique **VisionOS Liquid Glass / Washi Sumi-e**, télécommande Web `:8080`, planétarium J2000 temps réel, console rétro unifiée et **GAIA Open Store**.

---

## 📸 Captures d'écran réelles (TV & WebRemote `:8080`)

| Écran d'accueil TV (Bento Liquid Glass + Mont Fuji 4K) | Écran de veille Washi Sumi-e + Tableau des Nouvelles |
| :---: | :---: |
| ![Accueil TV Bento](docs/screenshots/home_bento_tv.png) | ![Veille Washi Sumi-e](docs/screenshots/screensaver_washi_news.png) |

| Télécommande `:8080` (D-Pad, Volume/HDMI, Cast URL, Système) | GAIA Toolbox, Open Store & 90 Modules (`ON`/`OFF` vs `▶`) |
| :---: | :---: |
| ![WebRemote Haut](docs/screenshots/webremote_top_dpad_cast.png) | ![WebRemote Store et Modules](docs/screenshots/webremote_store_modules90.png) |

---

## 🏗️ Architecture & Schémas

### 1. Architecture Système Globale

```mermaid
flowchart TD
    UI["Écran TV 1080p/4K (OpenGL ES 3.0)"]
    WEB["Télécommande Web :8080 (Liquid Glass)"]
    RUST["Cœur Natif Rust (libgaia.so · ARMv7)"]
    JAVA["Pont Android Java (MainActivity.java)"]
    PERSIST["Persistance Binaire (gaia_state.bin · modules90.bin)"]
    DATA["Sources Live (Open-Meteo · Google Calendar · J2000 · USB ROMs)"]

    WEB -- "HTTP GET/POST (:8080)" --> RUST
    RUST -- "Rendu 0-alloc + Shaders GLSL" --> UI
    RUST -- "Socket Abstrait @gaia_tv_ipc" --> JAVA
    JAVA -- "HDMI · AudioManager · RetroArch · APK/WAD DL" --> UI
    RUST <--> PERSIST
    DATA --> RUST
```

### 2. Flux d'Interaction Télécommande `:8080` → TV

```mermaid
sequenceDiagram
    participant U as Téléphone / Navigateur (:8080)
    participant S as Serveur HTTP Rust (:8080)
    participant R as Boucle Rendu & État (libgaia.so)
    participant J as MainActivity.java (@gaia_tv_ipc)

    U->>S: GET /api/store/dl?id=freedoom
    S->>J: IPC "STORE_DL:freedoom|url|freedoom.zip|1"
    J-->>S: Écriture progression -> store_status.json
    U->>S: GET /api/store/status (polling)
    S-->>U: {"state":"done","pct":100}
    U->>S: GET /api/launch_path?path=/sdcard/ROMs/mario.sfc
    S->>R: REMOTE_CUSTOM_ROM_PATH
    R->>J: IPC "ROM_PATH:/sdcard/ROMs/mario.sfc"
    J->>J: Sélection core snes9x2010 + RetroActivityFuture
```

### 3. Pipeline Graphique & Audio Temps Réel

```mermaid
flowchart LR
    BG["Fond Diurne 4K ETC2/KTX (13 créneaux)"] --> COMP["BentoRenderer + Dual Kawase"]
    ASTRO["Planétarium 3D J2000 + Aurores Boréales"] --> COMP
    VEILLE["Veille Washi Sumi-e + 45 Nouvelles"] --> COMP
    COMP --> DISP["Dalle TV 60Hz / ALLM"]

    DSP["Moteurs Audio 0-alloc (EQ · DRC · V-Bass · Binaural · MOD)"] --> AAUDIO["AAudio / eARC"]
```

---

## 🗂️ Arborescence du Projet (`gaia-native`)

```text
C:\GAIA-TV\gaia-native/
├── Cargo.toml                         # Manifeste Rust (ARMv7 + LTO)
├── README.md                          # Documentation complète & captures
├── deploy_and_verify.ps1              # Compilation, packaging APK & audit ADB TV
├── docs/
│   ├── decisions/
│   │   └── 0001-doom-lancement.md
│   └── screenshots/
│       ├── home_bento_tv.png
│       ├── screensaver_washi_news.png
│       ├── webremote_top_dpad_cast.png
│       └── webremote_store_modules90.png
├── app/src/main/
│   ├── AndroidManifest.xml            # Permissions TV, HOME Launcher, REQUEST_INSTALL_PACKAGES
│   ├── assets/                        # Textures raw_rgba & atlas
│   └── java/org/gaiatv/gaia/
│       ├── MainActivity.java          # Pont JNI, IPC @gaia_tv_ipc, HDMI, AudioManager, Store DL, RetroArch
│       ├── GaiaHomeInterceptorService.java
│       ├── BootReceiver.java
│       ├── NativeBridge.java
│       └── RestartActivity.java
├── assets/
│   ├── diurnal_ktx_4k/                # Mont Fuji 4K (13 créneaux ETC2/KTX)
│   ├── diurnal_dandadan_ktx_4k/       # Dan Da Dan 4K (13 créneaux ETC2/KTX)
│   └── earth_{day,night}_2048x1024.raw_rgb
└── src/
    ├── lib.rs                         # Point d'entrée android_main, serveur WebRemote :8080, Open Store
    ├── Noyau UI & Rendu 4K
    │   ├── app_shell.rs               # État shell, navigation, cycle diurne
    │   ├── bento_layout.rs            # Grille Bento 1920×1080 & navigation D-Pad
    │   ├── bento_renderer.rs          # Cartes Glassmorphism & thèmes 4K diurnes
    │   ├── renderer.rs                # Batcher UI 0-alloc, veille Washi Sumi-e, HUD
    │   ├── render_advanced.rs         # Dual Kawase, KTX2, UBO, TBDR
    │   ├── color_grading.rs           # CAS, dithering, daltonisme, DRS
    │   ├── font_renderer.rs           # Rendu texte atlas MSDF/bitmap
    │   ├── hud_data.rs / hud_overlay.rs
    │   ├── folders.rs / folder_*.rs   # Tiroirs & catalogues Bento
    │   └── pvs_culling.rs / spring2d.rs / camera_dynamics.rs
    ├── Astronomie, Météo & Veille
    │   ├── solar_globe.rs             # Globe 3D, Planétarium J2000, anneaux Saturne, ISS QC, aurores
    │   ├── astro_events.rs            # Phases lunaires & événements célestes
    │   ├── day_cycle.rs               # Cycle solaire Québec
    │   ├── earth_screensaver.rs       # Veille Terre 2K interactive
    │   ├── chalkboard_news.rs         # 45 dépêches & mode veille
    │   ├── live_weather.rs            # Synchro Open-Meteo Québec
    │   └── live_calendar.rs           # Synchro Google Calendar
    ├── Audio DSP & Bien-être
    │   ├── audio.rs / audio_music.rs / audio_spectrum.rs
    │   ├── room_acoustics.rs          # EQ, DRC nuit, Virtual Bass, Ducking
    │   ├── generative_music.rs / binaural_engine.rs / mod_tracker.rs
    │   └── breathing_zen.rs / pomodoro_focus.rs / sumie_physics.rs
    ├── Jeux, Émulateurs & Moteur DOOM
    │   ├── app_grid.rs                # Hub 36 jeux & scanner ROMs/WADs USB/local
    │   ├── libretro_bridge.rs         # Pont Libretro ARMv7
    │   ├── radial_ui.rs               # Menu radial & Biblio ROMs TV
    │   └── doom1993.rs / doom_fps.rs / doom_wad.rs / doom_physics.rs / wad_textures.rs
    └── Système, Réseau & Persistance
        ├── modules_90.rs              # 90 modules (6×15), persistance modules90.bin, WOL
        ├── convars.rs                 # Console ConVars live
        ├── gaia_persist.rs            # Persistance binaire bytemuck & SafeMode
        ├── ipc_ram.rs / jni_bridge.rs # IPC @gaia_tv_ipc & capacités JNI
        ├── powervr_cache.rs / thermal_governor.rs / frame_profiler.rs
        ├── mdns_responder.rs / mqtt_lite.rs / wol.rs
        └── profiles.rs / presence_habits.rs / ring_log.rs
```

---

## 📊 Tableaux Récapitulatifs

### A. Modules Principaux du Cœur Rust (`src/`)

| Module | Rôle Principal | Caractéristiques Techniques |
| :--- | :--- | :--- |
| [lib.rs](src/lib.rs) | Boucle `android_main`, serveur HTTP `:8080`, routage | Threads dédiés HTTP/IPC, atomiques lock-free |
| [bento_layout.rs](src/bento_layout.rs) | Grille Bento `1920×1080` et navigation D-Pad | 7 tuiles sans chevauchement, testé unitairement |
| [bento_renderer.rs](src/bento_renderer.rs) | Rendu cartes Glassmorphism & thèmes diurnes 4K | Mont Fuji 4K & Dan Da Dan 4K (ETC2/KTX) |
| [solar_globe.rs](src/solar_globe.rs) | Globe 3D, Planétarium J2000, ISS & Aurores | 8 planètes + anneaux de Saturne, prédiction passage QC |
| [chalkboard_news.rs](src/chalkboard_news.rs) | 45 dépêches & mode veille interactif | Rotation auto 12s intégrée à la veille Washi Sumi-e |
| [modules_90.rs](src/modules_90.rs) | Catalogue 90 modules (6 familles × 15) + WOL | Toggles `ON/OFF` vs Actions `▶`, persistance `modules90.bin` |
| [app_grid.rs](src/app_grid.rs) | Hub 36 jeux + Scanner ROMs/WADs USB & local | Scan `/sdcard/ROMs`, `wads/`, `/storage/*` |
| [gaia_persist.rs](src/gaia_persist.rs) | Persistance binaire zéro-copie (`bytemuck`) | `gaia_state.bin` (32B, CRC FNV-1a, anti-bootloop) |
| [convars.rs](src/convars.rs) | Variables live (`gaia_eq`, `gaia_drc`, `gaia_theme`…) | Modifiables à chaud via `:8080/convar` |
| [renderer.rs](src/renderer.rs) | Batcher UI 0-alloc, veille Washi, HUD | Compilation **0 warning** |

### B. Endpoints Principaux de la Télécommande `:8080`

| Endpoint | Méthode | Fonction |
| :--- | :--- | :--- |
| `/` | `GET` | Interface Web VisionOS Liquid Glass complète |
| `/api/status`, `/api/toolbox/diag` | `GET` | Télémétrie SoC (°C), RAM libre, IP, ROMs, `wol_mac` |
| `/api/convars`, `/convar?set=&val=` | `GET` | Lecture et bascule live des ConVars persistées |
| `/api/modules90`, `/api/modules90/toggle?id=` | `GET` | État & bascule des 90 modules (`kind`: Toggle / Action) |
| `/api/solar/sky` | `GET` | Éphémérides J2000 Québec (7 planètes, Lune %, passage ISS) |
| `/api/roms`, `/api/launch_path?path=` | `GET` | Liste ROMs/WADs USB+TV et lancement direct (DOOM/RetroArch) |
| `/api/upload?name=` | `POST` | Envoi direct de `.wad` / ROMs depuis téléphone/PC vers TV |
| `/api/store`, `/api/store/dl?id=`, `/api/store/status` | `GET` | GAIA Open Store (détection installée, DL HTTPS, install APK/WAD) |
| `/api/vol?pct=`, `/nav/hdmi/{1,2,3}`, `/api/wol` | `GET` | Volume Android réel, sources HDMI, Magic Packet WOL |
| `/api/kbd?text=`, `/api/cast?url=` | `GET` | Presse-papiers/Toast TV et Cast URL direct |

### C. Métriques Matérielles Mesurées (TCL Android TV ARMv7)

| Indicateur | Valeur Mesurée | Cible / Seuil |
| :--- | :--- | :--- |
| **Tests unitaires Rust** | **68 / 68 passés** (`0` échec, `0` warning) | 100 % |
| **Empreinte mémoire (`TOTAL PSS`)** | **~130,9 – 136,8 Mo** | < 150 Mo |
| **Fluidité mesurée (`GAIA-PERF`)** | **31 FPS** (stables en capture / idle) | ≥ 30 FPS |
| **Débordement WebRemote `:8080`** | **0 px** sur desktop & mobile | 0 px |

---

## ⚖️ Analyse Critique : Thèse, Antithèse, Conclusion

### 1. Thèse — Pourquoi une approche native Rust + WebRemote `:8080` surpasse les launchers classiques
- **Maîtrise totale des ressources** : Sur un SoC TV d'entrée/milieu de gamme (ARMv7, RAM limitée), un cœur natif Rust + OpenGL ES 3.0 évite la lourdeur des runtimes WebView/React Native tout en offrant un rendu **VisionOS Liquid Glass**, un **système solaire 3D raymarché** et des moteurs audio DSP sans aucune allocation dynamique par frame.
- **Souveraineté & zéro publicité** : Contrairement aux interfaces Google TV / constructeur saturées de recommandations sponsorisées et de télémétrie, GAIA-TV OS place l'utilisateur au centre : météo locale réelle, agenda personnel, dépêches hors-ligne, éphémérides astronomiques réelles et **Open Store** d'applications libres.
- **Ergonomie bicéphale TV + Mobile** : La TV reste épurée pour la navigation au D-Pad depuis le canapé, tandis que le téléphone (`:8080`) absorbe toute la complexité d'administration (recherche de jeux, saisie clavier, upload de ROMs/WADs, toggles des 90 modules, diagnostic système).

### 2. Antithèse — Limites, dettes et compromis de l'architecture actuelle
- **Couplage bas niveau GLSL / Java IPC** : Maintenir un renderer OpenGL ES 3.0 écrit à la main (`renderer.rs` > 4 700 lignes) et un pont socket abstrait Java/Rust demande une discipline stricte ; toute nouvelle carte ou animation nécessite du code Rust/GLSL dédié au lieu d'un simple composant déclaratif.
- **Dépendances Android externes pour certains usages** : Si DOOM tourne en natif dans GAIA, les autres consoles reposent encore sur **RetroArch** (cores `.so` préinstallés requis sur l'appareil), et l'installation d'APK depuis le **GAIA Open Store** reste soumise à la validation interactive du système Android (hors root) et à l'accès Internet de la TV.
- **Données partiellement statiques sur certains sous-modules** : Alors que la météo (Open-Meteo), l'agenda (Google Calendar) et les éphémérides (calcul J2000) sont réels, le **Tableau des Nouvelles** repose sur un corpus embarqué (`CHALK_NEWS_45`) pour garantir un fonctionnement hors-ligne instantané, et le **Wake-on-LAN** suppose un PC configuré sur le même sous-réseau avec l'adresse MAC renseignée.

### 3. Conclusion — Synthèse
GAIA-TV OS démontre qu'il est possible de transformer une TV Android grand public en **console rétro, station astronomique, tableau de bord familial et passerelle domotique** dans moins de **140 Mo de RAM**, avec une esthétique soignée et une administration locale transparente.  
La consolidation récente (lancement direct `ROM_PATH:`, volume système `AudioManager`, persistance `modules90.bin`, compilation zéro-warning et 68 tests unitaires) fait passer le projet du stade de prototype visuel à celui d'un **produit cohérent, testable et immédiatement utilisable au quotidien**, tout en laissant une base saine pour de futures briques (flux RSS en direct pour les nouvelles, scraping automatique de jaquettes ou synchronisation cloud des sauvegardes).

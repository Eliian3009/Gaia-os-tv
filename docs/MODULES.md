# 🧩 Modules & fonctionnalités — GAIA-TV OS

> Liste extraite de `src/lib.rs` (76 `mod` déclarés) et des en-têtes `//!` de chaque fichier. Aucune description inventée.

**Total : 76 modules actifs**, 77 fichiers `.rs` (dont `lib.rs`), ~34 000 lignes.


## UI & Rendu

| Module | Rôle (extrait du code) | Struct | Fn | Const |
|---|---|---:|---:|---:|
| `app_grid` | Damier plein écran 5x4 = 20 Gros Cubes — Proportions 16/9 (STEP_X=4.60, STEP_Z=3.40, 13 686 sommets) | 4 | 12 | 11 |
| `app_icons` | GAIA-TV OS — Atlas d'icônes d'applications (384x64 RGBA = 98 Ko, 0 discard) | 1 | 0 | 1 |
| `app_shell` | GAIA-TV OS — Architecture Unifiée Salon Sumi-e & Ardoise Zen (8 Tuiles Objectif) - Colonne Gauche (3 tuiles) : Vidéos, Jeux,  | 5 | 19 | 5 |
| `bento_layout` | GAIA-TV OS — Grille Bento Espacée & Translucide (1920x1080) Espace élargi entre les cartes pour maximiser la visibilité du cy | 2 | 3 | 5 |
| `bento_renderer` | GAIA-TV OS — Bento Renderer VisionOS GLSL 300 es (PowerVR BXE-4-32, 1080p, 60 FPS) Module autonome, zéro-allocation par frame | 8 | 7 | 18 |
| `color_grading` | Color Grading, Accessibility (Color-Blindness), Post-Processing GLSL Helpers & DRS. Zero-allocation, PowerVR BXE-4-32 TBDR fr | 1 | 4 | 12 |
| `engine3d_core` | GAIA-TV OS — Moteur 3D Maison (Pur Rust + OpenGL ES 3.2) Conçu pour Realtek RTD2875P / GPU PowerVR BXE-4-32 0 allocation dyna | 13 | 14 | 10 |
| `fallback_shader` | — | 0 | 0 | 2 |
| `folder_catalog` | GAIA-TV OS — Catalogue Réel Statique Sans Allocation (folder_catalog.rs) Catégories : Jeux/.WAD, VOD, Musique, Sources HDMI,  | 1 | 2 | 9 |
| `folder_navigation` | GAIA-TV OS — Gestion des Dossiers & Transitions (Grand Écran TCL) 0 allocation dynamique par frame, animations bornées et ant | 2 | 12 | 5 |
| `folder_view_renderer` | GAIA-TV OS — Rendu de la Vue Intérieure du Dossier (folder_view_renderer.rs) Onglets de catégories, liste dynamique sur grand | 1 | 0 | 0 |
| `folders` | GAIA-TV OS — Gestion des Dossiers Modaux et Interfaces de Deuxième Niveau 1. Dossier VIDÉO (Streaming & VOD : Netflix, SmartT | 6 | 17 | 4 |
| `font_renderer` | GAIA-TV OS — Rendu Typographique & Icônes Météo (0 allocation / frame, sans discard) Compatible GPU PowerVR BXE-4-32 (TBDR, H | 3 | 10 | 14 |
| `hd_textures` | Chargeur ultra-léger de l'atlas de textures PBR (0 allocation statique, économie de 8.38 Mo) Si un fichier externe gaia_real_ | 0 | 1 | 3 |
| `hud_data` | GAIA-TV OS — Atlas d'Icônes UI + Double-Buffer Météo 3 Jours & Agenda Zéro allocation dynamique par frame, synchronisation at | 5 | 6 | 5 |
| `hud_overlay` | GAIA-TV OS — Batcher d'Icônes UI, Posters Vidéo & Rectangles Vectoriels (GLSL 300 es, glow) 0 allocation dynamique par frame, | 2 | 4 | 2 |
| `phase_streamer` | GAIA-TV OS — PhaseStreamer Diurne Zéro-Allocation (TBDR PowerVR BXE-4-32) Gère le streaming Ping-Pong de 2 textures 1080p KTX | 1 | 0 | 1 |
| `procedural_art` | GAIA-TV OS — Générateur d'Art Procédural GPU (100% On-Device) Produit des visuels artistiques évolutifs en GLSL ES 3.0, rendu | 0 | 4 | 4 |
| `pvs_culling` | GAIA-TV OS — Culling PVS (Potentially Visible Set) & Statistiques Cache Shaders (inspiré Source / Source 2) - Bitmask statiqu | 1 | 5 | 2 |
| `radial_ui` | GAIA-TV OS — Interface 3D à Sélecteur Radial / Anneau Orbital Conçu pour un budget mémoire réduit (< 35 Mo) et zéro discard s | 5 | 21 | 6 |
| `render_advanced` | GAIA-TV OS — Briques Rendu & Assets Avancées (A3, A4, A5, C2, C3, F1, G7) - A3 : Dual Kawase Blur GLSL ES 3.0 (downsample/ups | 3 | 6 | 6 |
| `renderer` | — | 12 | 10 | 17 |
| `spatial_os` | GAIA-TV OS — Navigation Spatiale par Catégories & Machine d'État Gestion des 8 dossiers (Jeux, VOD, Musique, Sources, Apps, D | 6 | 11 | 9 |
| `spring2d` | GAIA-TV OS — Ressort à Amortissement Critique (Critically Damped Spring 2D) Converge le plus rapidement possible vers la cibl | 1 | 2 | 0 |
| `ui_textures` | GAIA-TV OS — Stub léger 1x1 (remplace les 16 Mo de textures statiques 1080p) Libère ~16 Mo de RAM PSS sur ARMv7 (cible < 35 M | 1 | 0 | 0 |
| `wad_textures` | — | 5 | 5 | 3 |

## Astronomie, temps & veille

| Module | Rôle (extrait du code) | Struct | Fn | Const |
|---|---|---:|---:|---:|
| `astro_events` | GAIA-TV OS — Prédicteur d'Événements Astronomiques Offline (100% On-Device) Calcule localement, sans aucun accès réseau, les  | 1 | 3 | 2 |
| `calendar_weather` | GAIA-TV OS — Module Calendrier Google (julien.dlh@gmail.com) & Météo Québec 3 Jours Zéro allocation dynamique par frame, buff | 3 | 3 | 2 |
| `chalkboard_news` | GAIA-TV OS — Mode Veille Tableau d'École Sombre ("Écrit à la Craie") 6 Continents · 45 Nouvelles Sélectionnables et Consultab | 5 | 29 | 5 |
| `day_cycle` | GAIA-TV OS — Cycle Solaire Réel & Saisons sur Québec (46.8139° N, -71.2080° W) Utilise l'heure système réelle, l'éphéméride s | 2 | 4 | 1 |
| `earth_screensaver` | GAIA-TV OS — Écran de Veille 3D Terre Interactive & Système Solaire (Ray-Sphere Analytique) Raymarching analytique unitaire : | 1 | 3 | 3 |
| `live_calendar` | GAIA-TV OS — Lecteur Agenda Live (calendar_live.txt), 0 allocation par frame. | 3 | 4 | 1 |
| `live_weather` | GAIA-TV OS — Météo Réelle Open-Meteo (Québec 46.8139, -71.2080) Zéro dépendance Cargo externe, zéro allocation dans la boucle | 3 | 8 | 1 |
| `solar_globe` | GAIA-TV OS — Système Solaire & Globe Terrestre Interactif (OpenGL ES 3.2) Cible : Smart TV TCL (Realtek RTD2875P / ARMv7 / Po | 8 | 19 | 8 |
| `sumie_physics` | GAIA-TV OS — Particules Saisonnières & Physique Tactile Sumi-e (100% On-Device) Pool statique SoA (Structure of Arrays) de 48 | 2 | 4 | 3 |
| `world_news_bridge` | Pont unifié 0-allocation : Physique (CriticalSpring) + Globe/Mappemonde + 45 Nouvelles (6 Continents) | 3 | 4 | 1 |

## Audio & bien-être

| Module | Rôle (extrait du code) | Struct | Fn | Const |
|---|---|---:|---:|---:|
| `audio` | GAIA-TV OS — Moteur Audio Zéro-Alloc (audio.rs) Mode Silencieux : Sons d'interface coupés et boucle de musique supprimée. 0 a | 1 | 21 | 0 |
| `audio_music` | GAIA-TV OS — Musique pure Rust (DMX .MUS + OPL2 FM + Orgue de cathédrale). Intégré dans le callback AAudio existant (audio.rs | 4 | 4 | 4 |
| `audio_spectrum` | GAIA-TV OS — Analyseur Spectre Audio 32 Bandes Temps Réel (#29, 0-Alloc) Calcule l'énergie de 32 bandes de fréquences (ou sou | 0 | 2 | 0 |
| `binaural_engine` | GAIA-TV OS — Moteur Binaural & Ondes Cérébrales (100% On-Device) Synthèse temps réel de battements binauraux via les haut-par | 1 | 4 | 3 |
| `breathing_zen` | GAIA-TV OS — Guide de Respiration & Cohérence Cardiaque (100% On-Device) Transforme l'écran 4K en guide visuel + audio synchr | 1 | 2 | 1 |
| `generative_music` | GAIA-TV OS — Moteur Musical Génératif Algorithmique (100% On-Device) Synthèse procédurale d'ambiances musicales évolutives ba | 1 | 2 | 0 |
| `mod_tracker` | GAIA-TV OS — Synthétiseur Tracker 4-Canaux (.MOD / Chiptune 0-Alloc, #31) Lecteur séquenceur 4 voies (Lead Pulse, Arpège, Bas | 1 | 1 | 0 |
| `pomodoro_focus` | GAIA-TV OS — Minuteur Pomodoro & Mode Focus (100% On-Device) Timer Pomodoro intégré avec ambiance sonore adaptée : - 25 min d | 1 | 5 | 3 |
| `room_acoustics` | GAIA-TV OS — Égaliseur Biquad RBJ 2ème Ordre, Virtual Bass, Ducking, DRC & Foley (#3 & #48) Traitement DSP temps réel 100% On | 2 | 12 | 6 |

## Jeux

| Module | Rôle (extrait du code) | Struct | Fn | Const |
|---|---|---:|---:|---:|
| `doom_fps` | DOOM I Natif Complet dans GAIA-TV OS : - Lancement authentique sur Écran-Titre & Menus (doomgeneric_Create + doomgeneric_Tick | 1 | 12 | 0 |
| `libretro_bridge` | GAIA-TV OS — Pont C-ABI Libretro dynamique via `dlsym` (C4, #44 / Hub Jeux) Même modèle sûr que `libdoom1993.so` : aucun lien | 3 | 2 | 0 |
| `qr_remote` | GAIA-TV OS — Encodeur QR Code ISO/IEC 18004 (Version 2-L, 25x25, Mode Byte, jusqu'à 32 octets) Zéro dépendance externe, 100%  | 0 | 2 | 0 |

## Système, réseau & persistance

| Module | Rôle (extrait du code) | Struct | Fn | Const |
|---|---|---:|---:|---:|
| `backup_usb` | GAIA-TV OS — Sauvegarde & Restauration Portable (Clé USB ou stockage interne) Copie config.gaia, gaia_phases.cfg, gaia_favori | 0 | 3 | 0 |
| `convars` | GAIA-TV OS — Système de ConVars & Console Live (inspiré Source / Source 2) Variables de configuration lock-free modifiables à | 0 | 4 | 0 |
| `diag_log` | — | 4 | 9 | 4 |
| `fail_safe` | GAIA-TV OS — Watchdog Anti-Bootloop, Raccourci de Secours Matériel & IPC 100% RAM - Watchdog : 3 crashs en < 10 s déclenchent | 4 | 7 | 7 |
| `file_browser` | GAIA-TV OS — Explorateur USB & Stockage Local Natif (0 allocation dans le rendu) Parcourt /mnt/media_rw, /storage et /sdcard/ | 2 | 6 | 0 |
| `frame_profiler` | GAIA-TV OS — Profiler Frame-Time & Jitter PowerVR TBDR (100% On-Device) Enregistre les 120 dernières frames dans un tampon ci | 1 | 2 | 1 |
| `gaia_future` | GAIA-TV OS — Architecture Phases 7 à 20 (gaia_future.rs) Module zéro-allocation par frame calibré sur les limites matérielles | 14 | 16 | 0 |
| `gaia_main_loop` | GAIA-TV OS — Boucle Principale & Contrôleur d'Application (gaia_main_loop.rs) Zéro allocation par frame, 60 FPS constants, ge | 2 | 8 | 1 |
| `gaia_persist` | GAIA-TV OS — Persistance Binaire Zéro-Copie (`bytemuck`, sans JSON) Sauvegarde et restaure instantanément les ConVars & préfé | 1 | 19 | 0 |
| `gaia_phases_1_20` | — | 1 | 20 | 1 |
| `gaia_phases_21_30` | — | 7 | 27 | 1 |
| `hardware` | GAIA-TV OS — Module Matériel & Télémétrie SoC Realtek RTD2875P Gestion de la température, du budget RAM (< 35 Mo) et du quota | 2 | 6 | 5 |
| `ipc_ram` | GAIA-TV OS — IPC 100% RAM Noyau sur Socket Unix Abstrait (@gaia_tv_ipc) 0 écriture disque, 0 inode flash, préservation eMMC a | 0 | 1 | 0 |
| `jni_bridge` | Pont JNI zéro-allocation en boucle pour MainActivity.java (org.gaiatv.gaia) | 3 | 10 | 2 |
| `mdns_responder` | GAIA-TV OS — Répondeur mDNS / Zeroconf Ultra-Léger (`gaia-tv.local`, UDP :5353) Permet au téléphone et au PC de découvrir aut | 0 | 3 | 0 |
| `media_oes` | GAIA-TV OS — Lecteur Vidéo Matériel MediaCodec / SurfaceTexture OES & IPTV .M3U (C1, #5, #58, #7) - Parseur .M3U zéro-allocat | 1 | 3 | 1 |
| `modules_90` | GAIA-TV OS — Architecture Complète des 90 Modules (6 Familles × 15 Modules) Calibré pour Realtek RTD2875P (ARMv7) + PowerVR B | 2 | 12 | 10 |
| `mqtt_lite` | GAIA-TV OS — Client MQTT v3.1.1 Zéro-Alloc (#8 Home Assistant & #81 Prises Consoles) Encode les paquets CONNECT et PUBLISH di | 0 | 3 | 0 |
| `powervr_cache` | Cache binaire GLSL ES 3.2 auto-invalidé par hash FNV-1a (PowerVR BXE-4-32) Réduit le démarrage sous 1 ms et protège la flash  | 0 | 2 | 0 |
| `presence_habits` | GAIA-TV OS — Détection de Présence & Apprentissage des Habitudes (100% On-Device) Analyse les patterns d'utilisation de la té | 2 | 4 | 0 |
| `profiles` | GAIA-TV OS — Multi-Profils & Contrôle Parental Matériel (#14, Phase E3) Profils locaux sans cloud : Adulte, Enfant (plafond v | 0 | 4 | 5 |
| `ring_log` | GAIA-TV OS — Journal Circulaire 0-Allocation (`RING_LOG`) Buffer statique de 64 entrées en RAM, sans allocation dynamique lor | 2 | 7 | 6 |
| `second_screen` | — | 1 | 6 | 1 |
| `shader_cache` | GAIA-TV OS — Cache Binaire Shaders PowerVR (GL ES 3.2) & Mode RAM-Only Lock Réduit le démarrage à froid sous 1 ms et protège  | 0 | 2 | 0 |
| `shader_hotreload` | GAIA-TV OS — Hot-Reload Réseau des Shaders GLSL (Mode Dev Zéro-Crash) Recompile à chaud les shaders sans interrompre la boucl | 1 | 1 | 0 |
| `thermal_governor` | GAIA-TV OS — Gouverneur Thermique Adaptatif (100% On-Device) Monitore la température SoC et ajuste dynamiquement la qualité d | 1 | 3 | 6 |
| `usb_scanner` | Moteur de règles locales autonomes & catalogue USB statique (0 alloc en rendu) | 2 | 2 | 1 |
| `wol` | GAIA-TV OS — Wake-on-LAN (WoL) Magic Packet & Sunshine Prober Zéro allocation dynamique. Réveille le PC hôte Windows 11 / RTX | 0 | 3 | 0 |

## Modules archivés (non déclarés)

`affinity`, `camera_dynamics` (ancien), `doom1993`, `doom1_catalog`, `doom_bridge`, `doom_console`, `doom_physics`, `doom_wad`, `trebuchet_bounds` → `backups/orphan_modules_20261129/`.

> Le moteur DOOM actif est `doom_fps.rs`. Les autres sont conservés à titre historique.

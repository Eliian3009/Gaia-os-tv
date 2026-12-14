# 🏷️ Release v2.3.0 — GAIA-TV OS

**Profil :** environnement TV natif (Rust + OpenGL ES + Android JNI) pour Google TV / Android TV.
**Cible vérifiée :** TCL Smart TV, Android 14 (`G10-user 14 UTT2.250416.001`), `rtd6748`, ARMv7, PowerVR SGX (GLES 3.2).
**APK Release multi-ABI R8 (`armeabi-v7a` + `arm64-v8a`) :** [`dist/app-release.apk`](dist/app-release.apk) (`versionName 2.3.0`, `versionCode 20300`, `11 965 735` octets, SHA-256 `6ec30e27ecea70fbb60db52e1c14d2c1cf0b0578c62f2cd7bd6232795b67fcfb`).

---

## ✅ Ce qui est inclus dans v2.2.0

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
- `cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning** (Windows + Android NDK).
- `cargo test --workspace -- --test-threads=1` : **220/220 tests passés** (`90` + `3 golden` + `27` + `42` + `52` + `6`) + test JVM `CommandDispatcher` (42 routes).
- `cargo ndk -t armeabi-v7a -t arm64-v8a` + `sign_release.ps1` (R8) : **0 erreur** (`versionName 2.3.0 / versionCode 20300`).
- Qualification TV TCL ([`docs/PROTOCOLE_TV_2.2.0.md`](docs/PROTOCOLE_TV_2.2.0.md)) : **20/20 cycles** de redémarrage sans crash/ANR, PSS stabilisé à **114,9 / 114,7 Mo** en contexte propre (pic initial KTX 137,1 Mo).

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

### ✨ Ajouts `v2.2.0-dev` — Lot 3 (modes veille OLED/Diaporama, règles éditables & profils manettes)
- **Sélecteur de mode veille** (`module_prefs.rs`, `renderer.rs`, `http_server.rs`) : modes `Slate` (`0`), `OledClock` (`1`, pixel-shift anti-marquage sur noir pur) et `PhotoSlideshow` (`2`, rotation sur photos locales + route `/api/screensaver/photos`), pilotables via `/api/module_prefs/set?ss=0|1|2`.
- **Règles locales éditables** (`rituals.rs`, `http_server.rs`) : magasin `CUSTOM_LOCAL_RULES`, validation `parse_rule_spec` et routes `/api/rules`, `/api/rules/add?`, `/api/rules/clear`, `/api/rules/eval`.
- **Profils manettes auto-détectés** (`MainActivity.java`) : classification `DualSense` / `Xbox` / `8BitDo` / `Switch Pro` + retour haptique et mapping `BUTTON_X`/`Y`/`START`.
- **Atlas toast propre** (`http_server.rs`) : remplacement des emojis 4 octets (`💾`, `⏭`) par `[OK]` et `>>` sans glyphe `?`.

### ✨ Ajouts `v2.2.0-dev` — Lot 4 (WebRemote unifié, Packs 4K & Outillage)
- **WebRemote `:8080` complet** (`web_remote_html.rs`) : file de lecture média (`/api/queue*`), miniatures Save States (`/api/saves/thumb`), statut des packs 4K (`/api/themes/packs`), export/import 1-clic (`/api/backup/export` + `/api/backup/import`), sélecteur veille (`mp-ss` : Ardoise Washi / Horloge OLED / Diaporama Photos) et éditeur de règles locales (`/api/rules*`).
- **Inspecteur Packs Thèmes 4K** (`http_server.rs`) : `scan_theme_pack_count` et route `GET /api/themes/packs` vérifiant les 3 dossiers `.ktx` et `slate_v1_1280x720.raw_rgba`.
- **Script local multi-plateforme** (`scripts/verify_local.sh`) : résolution automatique `ANDROID_HOME` / `NDK_HOME` sous MSYS/Windows.

### ✨ Ajouts `v2.2.0-dev` — Lot 5 (AirPlay Audio RAOP vers AAudio & i18n FR/EN HUD)
- **Tampon circulaire RAOP sans verrou** (`crates/gaia-audio/src/raop_pcm.rs`) : décodage PCM 16-bit big-endian stéréo 44.1 kHz, rééchantillonnage 48 kHz et mixage lock-free dans `src/audio.rs` (`fill_all_audio_samples`).
- **Serveur RTSP/RTP RAOP & DMAP** (`crates/gaia-companion/src/raop.rs`, `airplay.rs`, `http_server.rs`) : prise en charge `OPTIONS`, `ANNOUNCE`, `SETUP` (UDP RTP payload type 96), `RECORD`, `SET_PARAMETER` (DMAP `minm`/`asar`/`asal` + volume dB), `FLUSH`, `TEARDOWN`, affichage *Now Playing* et route `GET /api/raop/status`.
- **Internationalisation live FR / EN du HUD** (`i18n.rs`, `renderer.rs`) : traduction dynamique des tuiles `Vidéos`/`Videos`, `Jeux`/`Games`, `Modules`, `Paramètres`/`Settings`, `Rendez-vous`/`Events`, `Météo`/`Weather` et réseau/ville dans `Modules`.

### ✨ Ajouts `v2.2.0` — Lot 6 (Finalisation `2.2.0 / 20200`, J2000 & Qualification 20 cycles)
- **Planétarium J2000 multi-villes** (`solar_globe.rs`) : suppression des coordonnées et libellés Québec en dur (`prev_gps_rad`, `SOLEIL <ville>`, `Ciel <ville> :`, `CIEL <VILLE> · PLANETES`).
- **Persistance des règles personnalisées & Intents Apps** (`rituals.rs`, `lib.rs`, `intent.rs`, `http_server.rs`) : sauvegarde/chargement `gaia_custom_rules.txt` au démarrage + lancement direct par nom (`smarttube`, `youtube`, `netflix`, `kodi`, `jellyfin`, `vlc`, `plex`, `prime`, `retroarch`).
- **Submodule `doomgeneric_src` propre & version `2.2.0 / 20200`** (`Cargo.toml`, `app/build.gradle`) : working tree vierge (`native/doom/` et `docs/patches/doomgeneric-src.patch` conservés) + fiche de qualification [`docs/PROTOCOLE_TV_2.2.0.md`](docs/PROTOCOLE_TV_2.2.0.md).

### ✨ Ajouts `v2.3.0-dev` — Lot 7 (PIN Cookie `HttpOnly`, Pochette RAOP, Diaporama OpenGL & i18n WebRemote)
- **Authentification PIN par Cookie `HttpOnly`** (`http_server.rs`, `web_remote_html.rs`) : prise en charge `Cookie: gaia_pin=...` dans `has_valid_pin_credential` / `verify_pin_match`, nouvelles routes `GET /api/auth/status`, `POST /api/auth/login` (`Set-Cookie: gaia_pin=...; HttpOnly; SameSite=Strict; Path=/`) et `POST /api/auth/logout` (`Max-Age=0`), plus contrôles session PIN dans la WebRemote.
- **Pochette d'album RAOP** (`raop.rs`, `http_server.rs`, `web_remote_html.rs`) : réception `SET_PARAMETER` `image/jpeg` (scrub EXIF) / `image/png` (plafond 512 KiB, purge sur `TEARDOWN`), champ `"has_artwork"` dans `/api/raop/status`, route binaire `GET /api/raop/artwork` et miniature live sous `#raopstat`.
- **Rendu OpenGL plein écran du Diaporama Photos** (`MainActivity.java`, `http_server.rs`, `renderer.rs`) : décodage/crop `1280×720` RGBA via `PREP_PHOTO:` (déclenché depuis `AIRPLAY_PHOTO:` et `POST /api/drop`) vers `files/photos/*.raw_rgba` et affichage via une texture `GL_TEXTURE_2D` unique réutilisée (`tex_sub_image_2d`, zéro fuite VRAM) avec bandeau horloge/légende.
- **Correctif `POST` binaires `:8080` & i18n onglets** (`http_server.rs`, `web_remote_html.rs`) : correction du décodage d'en-tête (`String::from_utf8_lossy` + recherche d'octets `\r\n\r\n`) évitant la chute des uploads binaires (`/api/drop`, `/api/upload`) vers le fallback HTML, et synchronisation FR/EN des onglets WebRemote (`applyUiLang`).

### ✨ Ajouts `v2.3.0-dev` — Lot 8 (Sécurité sessions 128 bits, PIN SHA-256, `paths.rs` & Diaporama hors thread GL)
- **Sessions par jeton 128 bits, PIN SHA-256 salé & Rate-Limit** (`crates/gaia-core/src/auth_pin.rs`, `http_server.rs`, `web_remote_html.rs`) : cookie `gaia_session` aléatoire 128 bits (TTL 30 j, jamais le PIN), hachage `sha256$<sel>$<digest>` + comparaison en temps constant `ct_eq` + migration automatique d'un `gaia_pin.txt` en clair, limitation 5 échecs/min/IP (`429 Too Many Requests` au 6ᵉ essai), rejet `405` sur `GET /api/pin*` et mutation authentifiée via `POST /api/pin`.
- **Pipeline Photo anti-OOM, EXIF & LRU + Chargeur hors thread GL** (`MainActivity.java`, `crates/gaia-core/src/slideshow_loader.rs`, `renderer.rs`) : décodage 2 passes (`inJustDecodeBounds` + `inSampleSize`), rotation/miroir EXIF, éviction LRU à 32 fichiers `.raw_rgba`, préchargement asynchrone par le thread `gaia-photo-loader` (0 I/O disque sur le thread OpenGL), double texture GL avec fondu 600 ms (`u_alpha`) et mise à l'écart des fichiers corrompus après 2 échecs (journalisés une seule fois).
- **Centralisation `paths.rs`, Assainissement Toasts & `url_decode`** (`crates/gaia-core/src/paths.rs`, `src/paths.rs`, `notif_toast.rs`, `city_config.rs`) : regroupement des 149 chemins `/data/data/org.gaiatv.gaia` dans un seul fichier configurable (`GAIA_FILES_DIR`), conversion automatique des emojis/symboles hors atlas typographique dans `sanitize_hud_text`, et prise en charge de `+` → espace directement dans `city_config::url_decode`.

### ✨ Ajouts `v2.3.0-dev` — Lot 9 (Routeur HTTP `:8080` typé, Pools de workers bornés & Diffuseur SSE unique)
- **Architecture HTTP `:8080` typée & orientée octets** (`src/http/{request,response,router,middleware,mod}.rs`, `src/http/handlers/{auth,nav,media,files,system,mod}.rs`, `src/http_server.rs`) : remplacement du monolithe `if/else` de 3 232 lignes (`0` occurrence de `req_str.contains`) par une table statique `(Method, path)` + préfixes paramétrés (`154` routes typées), un lecteur `Content-Length` binaire en boucle insensible aux fragmentations TCP et aux charges contenant `GET /nav/...`, un middleware déclaratif `RouteMeta` (Origin LAN, session `gaia_session` 128 bits, rate-limit `429`, verrou Kiosque) et le retrait de `Access-Control-Allow-Origin: *` sur toutes les routes mutantes.
- **Pools de workers bornés réutilisables & arrêt propre** (`src/http/pool.rs`, `crates/gaia-companion/src/{airplay,raop}.rs`) : threads nommés réutilisés (`gaia-http-0..5`, `gaia-airplay-0..3`) avec `Condvar` + `AtomicBool` d'arrêt et jointure systématique du thread UDP `gaia-raop-rtp` sur `TEARDOWN` ou re-`SETUP` (`50–52` threads stables sur la TV).
- **Diffuseur SSE unique & suite de qualification live** (`src/http/handlers/system.rs`, `scripts/tv_smoke.ps1`) : multiplexage de tous les clients `GET /api/events` sur un unique thread `gaia-sse` (`Vec<TcpStream>`) au lieu d'un thread par client, validé en direct par `scripts/tv_smoke.ps1` (**30/30 vérifications vertes** sur `192.168.2.16:8080`).

### ✨ Ajouts `v2.3.0-dev` — Lot 10 (Découpage modulaire `< 1 500 l.`, Protocole IPC généré, Shaders & Golden Images)
- **Découpage complet des monolithes Rust & Java (plus gros fichier = `1 298` lignes)** :
  - `renderer.rs` (`5 547` → `985` l.) éclaté en `src/render/{hud,hud_cache,hud_widgets,modals,washi}.rs` + `src/render/screensaver/{mod,slate,oled,slideshow}.rs`.
  - `lib.rs` (`2 919` → `806` l.) éclaté en `src/app_state.rs`, `src/boot.rs` (+ correctif `libc::_exit(0)` supprimant les `SIGABRT` Bionic FORTIFY lors d'une recréation concurrente de `MainActivity`), `src/app_input.rs` et `src/jni_exports.rs`.
  - `MainActivity.java` (`2 331` → `1 022` l.) découpé en `CommandDispatcher` (`Map<String, Consumer<String>>`, 42 routes testées sur JVM), `AirPlayController`, `PhotoPipeline` (unifié avec `MediaHandoffHelper.showPhotoSlideshow`), `GamepadManager` et `AppLauncher`.
  - `solar_globe.rs` séparé en astronomie pure `src/astro/ephemeris.rs` (tests J2000 ±0,5°) et rendu GL `src/render/globe.rs` ; `gaia_phases_*`/`gaia_future.rs` renommés par domaine (`salon_hub.rs`, `salon_scenes.rs`, `cec.rs`, `allm.rs`).
- **Hygiène `unsafe`, Protocole IPC, WebRemote & Shaders externalisés** :
  - **55/55** blocs `unsafe` documentés avec `// SAFETY:` ; **48** `#[allow]` superflus supprimés et les **38** restants justifiés sous `clippy -D warnings` (Windows + Android NDK).
  - Protocole Rust → Java versionné (`PROTOCOL_VERSION = 1`) généré par `build.rs` (`GaiaCmd.java` + `gaia_cmd_gen.rs`).
  - WebRemote extrait dans `crates/gaia-companion/assets/remote.html` (`include_str!`, jetons `{{TOKEN}}`) et **25/25** shaders GLSL extraits dans `shaders/*.glsl` et validés par `gaia_core::shader_guard`.
- **Golden Images hors écran & Qualification TV live** (`crates/gaia-core/src/{clock,golden}.rs`, `tests/golden/*.ppm`, `tests/golden_images.rs`, `.github/workflows/verify.yml`) : 5 captures déterministes (`home`, `slate`, `oled`, `slideshow`, `globe`, `0,00 %` outliers), test de détection de régression volontaire et job CI Linux Mesa `llvmpipe` ; validé sur TCL Smart TV (**30/30** `tv_smoke.ps1`, **20/20 cycles** `force-stop`/`am start`, **0** crash/`GAIA PANIC FFI`/`SIGABRT`).

### ✨ Ajouts `v2.3.0-dev` — Lot 11 (`11.1`–`11.7` : AirPlay audio réel ALAC + RSA-OAEP + AES-128-CBC + Gigue 2 s + NTP)
- **Décodeur ALAC pur Rust zéro dépendance** (`crates/gaia-audio/src/alac.rs`) : `ID_SCE`/`ID_CPE`, mode verbatim, entropie Rice/Golomb adaptative (`dyn_decomp` + zero-run), prédicteur FIR adaptatif (`unpc_block`) et décorrélation stéréo (`unmix_stereo`), validé bit-à-bit sur 6 vecteurs FFmpeg ALAC 352 frames.
- **Cryptographie RAOP & SDP complet** (`crates/gaia-companion/src/{raop_crypto,raop}.rs`) : parsing `a=rsaaeskey`, `a=aesiv`, `a=fmtp`, déchiffrement RSA-2048 OAEP-SHA1 CRT (clé AirPort Express) et AES-128-CBC FIPS-197 conforme RAOP (octets finaux `< 16` en clair).
- **Tampon de gigue 2 s, retransmissions & synchro NTP** (`crates/gaia-companion/src/raop_jitter.rs`, `crates/gaia-audio/src/raop_pcm.rs`) : 3 ports UDP dédiés (`audio`, `control`, `timing`), tampon circulaire ordonné 256 paquets (~2,04 s) + ring SPSC 131 072 (~2,73 s @ 48 kHz), requêtes `0x80 0xD5` sur trou de séquence, `RTP-Info`/`progress`, répondeur timing NTP 64 bits `0x80 0xD3` et suivi de dérive EMA (`< 50 ms` sur 10 min).
- **MAC AirPlay dérivée d'`ANDROID_ID` & télémétrie underruns** (`crates/gaia-companion/src/airplay.rs`, `src/http/mod.rs`, `AirPlayController.java`, `src/audio.rs`, `src/http/handlers/media.rs`) : fin de `58:B6:23:00:A1:10` (SHA-256 local unicast bit `0x02` identique côté Rust et Java dès le premier boot : `62:A9:A3:B2:64:87` sur la TV TCL) et compteur `AtomicU64` `raop_underruns` exposé dans `/api/audio/status` (**0 underrun** en lecture live ALAC chiffrée sur TV).

### ✨ Ajouts `v2.3.0` — Lot 12 (Release `2.3.0 / 20300`, R8, Persistance TLV v2, `cargo-deny` & `scripts/release.ps1`)
- **Version `2.3.0 / 20300` & Minification R8** (`Cargo.toml`, `app/build.gradle`, `app/proguard-rules.pro`) : `minifyEnabled true` + `shrinkResources true` avec règles `-keep` JNI (`NativeBridge`, `GaiaCmd`, `MainActivity`, services, `native <methods>`) ; APK réduit de `11 877 135` → **`11 864 191` octets** (`-12,9 Ko`), qualifié **20/20 cycles** sur la TV TCL (**0** erreur JNI/crash).
- **Persistance binaire versionnée v2 TLV & migration v1→v2** (`src/gaia_persist.rs`, `crates/gaia-core/src/module_prefs.rs`) : format `[magic "GAIA"][version=2][TLV…][FNV-1a]` avec compatibilité ascendante (tags inconnus ignorés) et migration transparente des fichiers v1 existants sur disque (config `Dan Da Dan V2` préservée sur la TV).
- **Outillage Release & CI** (`scripts/release.ps1`, `scripts/tv_smoke.ps1`, `scripts/check_memory_gate.sh`, `sign_release.ps1`, `deny.toml`, `.github/workflows/verify.yml`) : pipeline unique `release.ps1` (Clippy → 220 tests + JVM → NDK → R8 signé → TV smoke `-FullMetrics` → capture), médiane sur **3 relevés PSS (`103 115` Ko)** + latence D-Pad (**`11,8 ms`**), sortie UTF-8 propre dans `sign_release.ps1`, audit `cargo-deny` en CI et archivage des 5 dossiers `.bak` hors du dépôt (`C:\GAIA-TV\_archives\`).

### ✨ Ajouts `v2.3.0` — Lot 13 (`13.1`–`13.21` : Backlog complet modules, 220 tests Rust & durcissement)
- **Cœur natif (`src/` & Java)** : ConVars déclaratives `enum Convar` (`define_convars!` + `convar_schema_json`), parité observable de tous les modules `Toggle` (`modules_90.rs`), validation WAD sans `unwrap` + repli Freedoom & toast `[DOOM] WAD invalide` (`wad_textures.rs`, `doom_fps.rs`), chiffrement WireGuard **Android Keystore AES-256-GCM** (`GaiaVpnService.java`) + enveloppe disque authentifiée (`vpn_tunnel.rs`), caches disque hors-ligne avec TTL + ancienneté FR (`"il y a 2 h"`) pour météo & agenda, parseur RSS/Atom sur liste blanche HTTPS avec repli local (`chalkboard_news.rs`), fixtures `/proc` & `/sys` (`tests/fixtures/`), machine à états `enum Screen` + `pop_screen` (`app_shell.rs`, corrigeant un bug `on_back` sur dossier en fermeture), résolveur anti-traversal partagé (`backup_usb.rs`, `usb_scanner.rs`, `file_browser.rs`), et logs `GAIA-HDMI` dans `HdmiController.java`.
- **Crates & WebRemote `:8080`** : 0 `unwrap` dans `binaural_engine.rs` et `save_states.rs`, dictionnaire `GET /api/i18n?lang=` (`data-i18n` FR/EN complet), WebSocket `/ws` RFC 6455 avec Ping/Pong/Close & timeout 30 s, pagination DLNA `Browse` (`StartingIndex`, jusqu'à 200 items), purge métadonnées PNG (`tEXt`/`iTXt`/`zTXt`/`eXIf`) dans `/api/drop` & RAOP artwork, tolérance aux fautes Levenshtein dans `/api/intent` (`"netflx"` → Netflix), appairage QR v3-L (`29×29`) à jeton unique `?pair=` ouvrant un cookie de session sans PIN, règles `shader_guard` PowerVR SGX (`for > 64`, `highp` fragment, `> 8` samplers), historique télémétrie 10 min (`600` points) dans `/api/telemetry` + graphique `<canvas id='telechart'>`, et validation ABI Libretro (`RETRO_API_VERSION = 1` + symboles requis).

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

# 🗺️ Roadmap GAIA-TV OS — 2026-12-12 → 2026-12-14 (v2.3.0 → v3.0)

**Base initiale :** `main @ 053e233` (Lot 7) · **État courant :** **Lots 8, 9, 10, 13 complets · Lot 11 (7/8) · Lot 12 (9/11, `v2.3.0 / 20300` R8 signé)** — **67 / 70 tâches** cochées.
**TV de référence :** TCL `rtd6748` (ARMv7, PowerVR SGX, Android 14).

> Règle inchangée : une tâche n'est cochée que si sa **vérification** a été observée (commande, test, capture TV ou logcat).

---

## 📊 Avancement mesuré

| Indicateur | Départ (2026-12-12) | Actuel (2026-12-14, `v2.3.0`) | Cible fin de roadmap |
|---|---|---|---|
| Plus gros fichiers | `renderer.rs` 6 644 l. · `http_server.rs` 3 135 · `lib.rs` 2 903 · `MainActivity.java` 2 251 | ✅ **max 1 338 l.** (`http/handlers/system.rs`) · `bento_renderer.rs` 1 298 · `renderer.rs` 985 · `MainActivity.java` 1 022 | aucun fichier > 1 500 l. |
| Routes `:8080` | 176 branches `contains/find` dans un seul `if/else` | ✅ **0 `contains`** ; table typée (`155` routes, `35/35` smoke+métriques TV) | 0 `contains` ; table de routage typée |
| Commandes Rust → Java | 39 préfixes texte | ✅ **42 routes** `CommandDispatcher` + `GaiaCmd.java` généré (`PROTOCOL_VERSION=1`) | dispatcher typé, constantes générées |
| Chemins `/data/data/org.gaiatv.gaia` en dur | 149 | ✅ **1 seul module** (`paths.rs`) | 1 seul module `paths.rs` |
| `thread::spawn` non bornés | 15 | ✅ **pools bornés** (`gaia-http-0..5`, `gaia-airplay-0..3`, `gaia-sse` unique) | pool borné + arrêt propre |
| Tests & golden images | 129 (0 dans `renderer.rs`, `lib.rs`, `bento_renderer.rs`) | ✅ **220 Rust + 42 routes JVM + 5 golden images PPM** (+ job CI Mesa + `cargo-deny`) | ≥ 220 + golden images |
| R8 / minification | non activée | ✅ **activée** (`minifyEnabled true`, `shrinkResources true`, `20/20` cycles TV sans erreur JNI) | activée |
| Version APK | `2.2.0 / 20200` | ✅ **`2.3.0 / 20300`** (`12 252 251` o signé, SHA-256 `93dca60e2b9b94458a46b2983dd0d36d3b10ba42f2b5797fd9623673faa1125e`, PSS médian `103 115` Ko, D-Pad `11,8 ms`) | `2.3.0 / 20300` puis `3.0.0` |
| AirPlay audio iPhone réel | non supporté (L16 en clair seulement) | 🔄 **ALAC bit-exact + RSA-2048 OAEP + AES-128-CBC + gigue 2 s + NTP + MAC `ANDROID_ID`** vérifiés live TV (reste essai iPhone `11.8`) | ALAC + AES, 10 min sans coupure |

```mermaid
flowchart LR
    L8["✅ Lot 8 : Sécurité et robustesse (11/11)"] --> L9["✅ Lot 9 : Router HTTP (8/8)"]
    L9 --> L10["✅ Lot 10 : Découpage et golden images (11/11)"]
    L10 --> L11["🔄 Lot 11 : RAOP réel ALAC + AES (7/8)"]
    L11 --> L12["🔄 Lot 12 : Release 2.3.0 signée et CI (9/11)"]
    L12 --> L13["✅ Lot 13 : Backlog modules (21/21)"]
```

---

## 🔐 Lot 8 — Sécurité & robustesse (≈ 2 j) · ✅ livré & vérifié

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 8.1 | [x] Sessions par **jeton aléatoire 128 bits** (cookie = jeton, jamais le PIN) avec expiration 30 j | `crates/gaia-core/src/auth_pin.rs`, `src/http_server.rs` | `/dev/urandom` + CSPRNG OS → 32 hex ; `HashMap<token, expiry>` ; `Set-Cookie: gaia_session=…; HttpOnly; SameSite=Strict; Max-Age=2592000` | ✅ test unitaire + live TV : `TOKEN_LEN=32`, `NOT_PIN=True`, mutation acceptée avec jeton, `401` sans |
| 8.2 | [x] **PIN haché** `sha256(sel ‖ pin)` + comparaison en temps constant | `crates/gaia-core/src/auth_pin.rs`, `src/http_server.rs` | `sha256$<salt_32hex>$<hash_64hex>` + `ct_eq` + migration auto de `gaia_pin.txt` au démarrage | ✅ tests NIST SHA-256 + migration fichier en clair → `sha256$…` |
| 8.3 | [x] **Limitation des essais** : 5 / minute / IP | `crates/gaia-core/src/auth_pin.rs`, `src/http_server.rs` | `AuthRateLimiter` `HashMap<IpAddr, (count, window)>` | ✅ test unitaire + live TV : `401,401,401,401,401,429` |
| 8.4 | [x] `GET /api/pin?set=` → `POST /api/pin` authentifié | `src/http_server.rs`, `web_remote_html.rs` | `GET /api/pin*` → `405`, `POST /api/pin` haché & protégé par session | ✅ live TV : `GET` → `405` ; `POST` sans session → `401` |
| 8.5 | [x] Photos : `inJustDecodeBounds` + `inSampleSize`, rotation EXIF | `MainActivity.java` | 2 passes `BitmapFactory.Options` ; `ExifInterface` (`Matrix` 90/180/270 + miroirs) | ✅ live TV : drop PNG 4K `3840×2160` → `inSampleSize=2`, 0 OOM |
| 8.6 | [x] Photos : plafond **LRU** (supprimer le plus ancien) au lieu du blocage silencieux à 32 | `MainActivity.java` | tri par `lastModified` + éviction `GAIA-PREP-PHOTO-LRU` | ✅ implémenté dans `preparePhotoForScreensaver` + `setLastModified` |
| 8.7 | [x] **Chargeur photo hors thread GL** + double tampon + fondu 600 ms | `crates/gaia-core/src/slideshow_loader.rs`, `src/renderer.rs` | thread `gaia-photo-loader` (`Condvar` + `Arc<Vec<u8>>`), double texture `SlideshowDoubleTex` + `u_alpha` 600 ms | ✅ live TV : `CHOREOGRAPHER_ZERO_SKIPPED_FRAMES` en veille Diaporama OpenGL |
| 8.8 | [x] `draw_slideshow_photo_rgba` : fichier corrompu journalisé une fois puis ignoré | `crates/gaia-core/src/slideshow_loader.rs` | `SlideshowFailureTracker` (`ring_log` code `808` 1 fois, ignoré après 2 échecs) | ✅ test unitaire `corrupt_raw_rgba_is_logged_once_and_skipped_to_next_valid_photo` |
| 8.9 | [x] Module **`paths.rs`** unique (149 chemins) | `crates/gaia-core/src/paths.rs`, `src/paths.rs` + 37 fichiers | `files_dir()` / `file_path()` configurables via `GAIA_FILES_DIR` + constantes `paths::*` | ✅ `Select-String '/data/data/org.gaiatv.gaia'` → 1 seul fichier (`paths.rs`) |
| 8.10 | [x] **Assainissement des toasts** (emojis 4 octets → ASCII) | `crates/gaia-core/src/notif_toast.rs`, `src/renderer.rs` | `sanitize_hud_text` + `is_supported_hud_glyph` aligné sur `font_renderer` | ✅ test unitaire `test_sanitize_hud_text_replaces_emojis_with_supported_glyphs` |
| 8.11 | [x] `url_decode` : `+` → espace **à la source** | `src/city_config.rs` | décodage `b'+' => b' '` dans `city_config::url_decode` | ✅ test unitaire `test_url_decode_handles_plus_and_utf8_percent` |

---

## 🌐 Lot 9 — Router HTTP `:8080` typé (≈ 3 j) · ✅ livré & vérifié

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 9.1 | [x] `Request` : ligne de requête + en-têtes insensibles à la casse + corps lu en boucle selon `Content-Length` (plafond par route) | `src/http/request.rs` | parsing octets, jamais `from_utf8` sur le corps | ✅ `parses_fragmented_binary_post_without_utf8_corruption` + live TV `POST /api/drop` PNG fragmenté |
| 9.2 | [x] `Router` : table `(Method, chemin) → handler`, préfixes paramétrés (`/nav/globe/country/{n}`) | `src/http/router.rs` | `HashMap` statique (150 routes) + 4 préfixes | ✅ `body_or_header_containing_get_nav_left_never_hijacks_route` + live TV anti-hijack |
| 9.3 | [x] `Response` : en-têtes centralisés ; **`Access-Control-Allow-Origin: *` retiré** sauf routes publiques en lecture | `src/http/response.rs` | builder (`public_cors: false` par défaut) | ✅ test unitaire + live TV : `ACAO: *` absent sur `/api/queue/clear`, `/api/drop`, `/api/auth/logout` |
| 9.4 | [x] Middleware : Origin LAN, session, kiosque ; `mutating` devient un attribut de route | `src/http/middleware.rs` | `RouteMeta` déclaratif (`enforce_middlewares`) | ✅ `middleware_enforces_origin_session_and_kiosk_attributes` + live TV `403` cross-site Origin |
| 9.5 | [x] Migration des **routes `:8080`** en handlers typés par domaine | `src/http/handlers/{nav,media,auth,system,files,mod}.rs` | dispatch exhaustif sur `enum RouteId` | ✅ `scripts/tv_smoke.ps1` : **30/30 vérifications vertes** sur `192.168.2.16:8080` |
| 9.6 | [x] Suppression finale de l'ancien `if/else` (`3 232` → `408` lignes) | `src/http_server.rs` | façade déléguant à `crate::http::spawn_http_server` | ✅ `Select-String 'req_str\.contains'` → **0 occurrence** |
| 9.7 | [x] Pool de workers borné réutilisé + arrêt propre (remplace les `thread::spawn` par requête) | `src/http/pool.rs`, `airplay.rs`, `raop.rs` | `BoundedWorkerPool` (`gaia-http-0..5`), `gaia-airplay-0..3`, `gaia-raop-rtp` joint sur `TEARDOWN` | ✅ test unitaire + live TV : `51,50,52,50,51` threads sur 5 cycles `force-stop` (`SPREAD=2`) |
| 9.8 | [x] SSE `/api/events` : un seul émetteur partagé (au lieu d'un thread par client) | `src/http/handlers/system.rs` | thread unique `gaia-sse` diffusant sur `Vec<TcpStream>` | ✅ live TV : 3 clients SSE simultanés recevant `data: {…}`, **1 seul thread `gaia-sse`** |

---

## 🧩 Lot 10 — Découpage des gros fichiers & golden images (≈ 4 j) · ✅ livré & vérifié

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 10.1 | [x] Découper `renderer.rs` → `render/{hud,hud_cache,hud_widgets,modals,washi}.rs`, `render/screensaver/{slate,oled,slideshow}.rs` | `src/render/*`, `src/renderer.rs` (`5 547` → `985` l.) | déplacements mécaniques, sans changement de comportement | ✅ 5 golden images `gaia-pc` (`0,00 %` outliers) + live TV `tv_lot10_verify.png` |
| 10.2 | [x] Découper `lib.rs` → `app_state.rs`, `boot.rs`, `app_input.rs`, `jni_exports.rs` | `src/*`, `src/lib.rs` (`2 919` → `806` l.) | + correctif `libc::_exit(0)` sur recréation `EventLoop` | ✅ **20/20 cycles TV**, **0** `GAIA PANIC FFI` / `SIGABRT` / `FORTIFY` |
| 10.3 | [x] `// SAFETY:` sur chaque `unsafe` ; suppression progressive des `#[allow]` | tous (`src/`, `crates/`) | 55/55 `unsafe` documentés ; 48 `#[allow]` superflus retirés, 38 restants justifiés | ✅ `clippy -D warnings` Windows + Android NDK : **0 warning** |
| 10.4 | [x] Découper `MainActivity.java` : `CommandDispatcher`, `AirPlayController`, `PhotoPipeline`, `GamepadManager`, `AppLauncher` | `app/src/main/java/...` (`2 331` → `1 022` l.) | `Map<String, Consumer<String>>` (42 routes) | ✅ `COMMAND_DISPATCHER_JVM_TEST_OK routes=42` ; **20/20 cycles TV** |
| 10.5 | [x] Protocole Rust → Java **versionné**, constantes générées par `build.rs` (`GaiaCmd.java`) | `build.rs`, `src/gaia_cmd.rs`, `GaiaCmd.java` | `PROTOCOL_VERSION = 1` (28 préfixes + 14 exactes) | ✅ `generated_protocol_validates_all_declared_commands_and_rejects_unknown` |
| 10.6 | [x] WebRemote : HTML dans `assets/remote.html` + `include_str!` + jetons `{{CLOCK}}` (fin des accolades doublées) | `crates/gaia-companion/assets/remote.html`, `web_remote_html.rs` | `replace()` sans `{{` résiduel | ✅ `test_remote_html_critical_dom_ids_exist` + live TV `GET /` `200 OK` |
| 10.7 | [x] Shaders dans `shaders/*.glsl` (`include_str!`) validés par `shader_guard` | `shaders/*.glsl` (25 shaders), `bento_renderer.rs`, `renderer.rs` | `strip_glsl_comments` + validation statique | ✅ `all_externalized_glsl_shaders_pass_powervr_shader_guard` (25/25) |
| 10.8 | [x] `solar_globe.rs` : astronomie pure (`astro/ephemeris.rs`) séparée du rendu GL | `src/astro/*`, `src/render/globe.rs` | `compute_ephemeris_at_unix` (0 GL) | ✅ `test_j2000_reference_equinox_and_solstices_within_half_degree` (±0,5°) |
| 10.9 | [x] **Golden images** `gaia-pc` hors écran (accueil, veille Slate/OLED/Diaporama, globe) | `tests/golden/*.ppm`, `tests/golden_images.rs`, `gaia-core/golden.rs`, `.github/workflows/verify.yml` | horloge figée `GAIA_FIXED_UNIX_SECS`, fond procédural déterministe, job CI Mesa `llvmpipe` | ✅ 5/5 `0,00 %` outliers + `golden_comparator_detects_intentional_pixel_regression` |
| 10.10 | [x] Renommer `gaia_phases_1_20.rs`, `gaia_phases_21_30.rs`, `gaia_future.rs` par domaine (`salon_hub.rs`, `salon_scenes.rs`, `cec.rs`, `allm.rs`) | `src/*` | réexports de compatibilité dans `src/lib.rs` | ✅ build Windows + NDK + **152/152 tests verts** |
| 10.11 | [x] `MediaHandoffHelper.showPhotoSlideshow` unifié avec la veille OpenGL (`PhotoPipeline`) | `PhotoPipeline.java`, `MediaHandoffHelper.java` | décodage 2 passes + EXIF + sync `.raw_rgba` LRU-32 | ✅ un seul chemin photo ; `:app:assembleRelease` vert |

---

## 🎵 Lot 11 — AirPlay audio réel (≈ 5 j) · 🔄 7/8 livrés & vérifiés TV (reste essai iPhone `11.8`)

> Les briques cryptographiques, ALAC, tampon de gigue 2 s, timing NTP, MAC `ANDROID_ID` et compteur d'underruns (`11.1`–`11.7`) sont livrées et qualifiées en direct sur la TV TCL avec un flux RTSP/RTP ALAC chiffré AES-128-CBC + RSA-2048 OAEP. Seul le test long de 10 min sur un **vrai iPhone** (`11.8`) reste à effectuer par l'utilisateur.

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 11.1 | [x] Décodeur **ALAC** en Rust pur (portage Apache-2.0) | `crates/gaia-audio/src/alac.rs` | BitReader + `ID_SCE`/`ID_CPE` + verbatim + `dyn_decomp` (Rice + zero-run) + `unpc_block` FIR + `unmix_stereo` | ✅ 6/6 tests unitaires **bit-exacts** contre vrais paquets FFmpeg ALAC 352 frames (stéréo chord, mid/side, sparse zero-run, mono SCE, verbatim, cookie/fmtp) |
| 11.2 | [x] Parser `a=rsaaeskey`, `a=aesiv`, `a=fmtp` dans le SDP | `crates/gaia-companion/src/raop.rs` | `parse_sdp_announce`, `parse_transport_client_ports`, Base64 tolérant sans `=` | ✅ `parses_real_iphone_sdp_with_fmtp_aesiv_and_transport` + live TV `ANNOUNCE` `AppleLossless` |
| 11.3 | [x] Déchiffrement RSA de la clé + **AES-128-CBC** par paquet | `crates/gaia-companion/src/raop_crypto.rs`, `raop.rs` | RSA-2048 OAEP-SHA1 CRT pur Rust (clé AirPort publique vérifiée) + AES-128-CBC FIPS-197 sans padding final | ✅ NIST FIPS-197 + RSA-OAEP CRT + `end_to_end_encrypted_alac_rtp_payload_to_bit_exact_pcm` + live TV (`encrypted: true`, `alac: true`, `40` paquets décodés) |
| 11.4 | [x] **Tampon de gigue 2 s** + gestion `RTP-Info`, `progress`, retransmissions | `crates/gaia-companion/src/raop_jitter.rs`, `raop.rs`, `crates/gaia-audio/src/raop_pcm.rs` | 256 slots `u16` (~2,04 s) + ring 131 072 (~2,73 s @ 48 kHz) + requête `0x80 0xD5` + `RTP-Info`/`progress` | ✅ tests unitaires + live TV : `seq=101` manquant → TV émet `0x80 0xD5` (`resend_requests: 1`), `progress_sec: 3.0 / duration_sec: 10.0` |
| 11.5 | [x] Synchro horaire (timing port NTP-like) | `crates/gaia-companion/src/raop_jitter.rs`, `raop.rs` | 3 ports UDP distincts (`audio`, `control`, `timing`) + réponse NTP 64 bits `0x80 0xD3` + EMA | ✅ simulation 10 min (200 cycles, 50 ppm) dérive `< 50 ms` + live TV : réponse `0x80 0xD3` 32 octets (`ntp_syncs: 1`) |
| 11.6 | [x] MAC AirPlay **dérivée de `ANDROID_ID`** (fin de `58:B6:23:00:A1:10` en dur) | `crates/gaia-companion/src/airplay.rs`, `src/http/mod.rs`, `AirPlayController.java`, `MainActivity.java` | SHA-256(`gaia-airplay-mac:<ANDROID_ID>`) → bit local unicast `0x02`, persisté avant `super.onCreate()` | ✅ 0 occurrence `58:B6:23` ; test unitaire 2 IDs distincts ; live TV : parité exacte Rust = Java = `62:A9:A3:B2:64:87` |
| 11.7 | [x] Compteur d'underruns dans `fill_all_audio_samples` exposé via `/api/audio/status` | `src/audio.rs`, `crates/gaia-audio/src/raop_pcm.rs`, `src/http/handlers/media.rs` | `AtomicU64` + amorçage `RAOP_PLAYBACK_PRIMED` (0 faux positif pré-buffering) | ✅ test unitaire + live TV `/api/audio/status` : `raop_underruns: 0`, `raop_active: true`, `raop_buffered_ms: 147` |
| 11.8 | [ ] **Test avec un vrai iPhone** : 10 min de lecture + pochette + métadonnées | — | nécessite iPhone physique sur le LAN | en attente d'un vrai iPhone |

---

## 🚀 Lot 12 — Release 2.3.0 signée & CI (≈ 1 j) · 🔄 9/11 livrés & vérifiés TV (reste secrets GitHub `12.4` & fork `12.11`)

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 12.1 | [x] Version **`2.3.0` / `20300`** | `Cargo.toml`, `app/build.gradle` | bump version workspace + Android | ✅ `aapt dump badging` : `versionCode='20300' versionName='2.3.0'` (`arm64-v8a` + `armeabi-v7a`) |
| 12.2 | [x] **R8** (`minifyEnabled true`, `shrinkResources true`) + règles `-keep` JNI | `app/build.gradle`, `app/proguard-rules.pro` | `-keep` `NativeBridge`, `GaiaCmd`, `MainActivity`, services + `native <methods>` | ✅ APK `11 877 135` → `11 864 191` o (`-12,9 Ko`) ; **20/20 cycles TV**, **0** erreur JNI/crash |
| 12.3 | [x] Persistance **versionnée** `[magic "GAIA"][version=2][TLV…]` + migration v1→v2 | `src/gaia_persist.rs`, `crates/gaia-core/src/module_prefs.rs` | lecture v1 (32 o / texte) + migration auto sur disque + tags futurs ignorés | ✅ `test_persist_v1_to_v2_tlv_migration_and_unknown_tag_skip` + live TV : config (`Dan Da Dan V2`) conservée |
| 12.4 | [ ] Job **release** sur tag `v*` (nécessite les 4 secrets `GAIA_KEYSTORE_B64`, `GAIA_STORE_PASS`, `GAIA_KEY_ALIAS`, `GAIA_KEY_PASS`) | `.github/workflows/verify.yml` | workflow déjà câblé (`assembleRelease` → `action-gh-release`) | en attente des 4 secrets GitHub Actions de l'utilisateur |
| 12.5 | [x] **`cargo deny`** (licences, avis de sécurité, sources) en CI | `.github/workflows/verify.yml`, `deny.toml` | job `cargo-deny` (`EmbarkStudios/cargo-deny-action@v2`) | ✅ `deny.toml` v2 + job CI ajouté dans `verify.yml` |
| 12.6 | [x] Script unique **`scripts/release.ps1`** : clippy → tests → ndk → gradle → install → smoke → capture | `scripts/release.ps1` | `--manifest-path`, `Push-Location`, UTF-8, 0 `cmd /c cd /d` | ✅ exécuté bout-en-bout (`RELEASE PIPELINE SUCCÈS en 29.5s` avec APK + `35/35` smoke + capture) |
| 12.7 | [x] **`scripts/tv_smoke.ps1`** (auth, RAOP, drop, queue, SSE, threads `/proc`) avec code de sortie | `scripts/tv_smoke.ps1` | requêtes TCP brutes + contrôle ADB `gaia-sse`/`gaia-http-*`/`gaia-airplay-*` | ✅ code 0 sur TV (`35/35` vérifications passées avec `-FullMetrics`) |
| 12.8 | [x] `check_memory_gate.sh` : médiane de 3 relevés PSS en contexte propre ; intégrer latence D-Pad & diurne au smoke | `scripts/check_memory_gate.sh`, `scripts/tv_smoke.ps1` | 3 relevés PSS (`sort -n`, médiane) + `-FullMetrics` dans `tv_smoke.ps1` | ✅ live TV : PSS médian **`103 596` Ko** (`118 682/103 596/103 516`), latence D-Pad **`11,6 ms`** (`12/10/12/13/11` ms) |
| 12.9 | [x] `sign_release.ps1` : sortie UTF-8 (`[Console]::OutputEncoding`) | `sign_release.ps1` | `[System.Text.UTF8Encoding]::new($false)` | ✅ observé : `=== Vérification signature ===` (zéro `signÃ©`) |
| 12.10 | [x] Déplacer `backups/` et `src.bak_full_hotel/` hors du dépôt | `C:\GAIA-TV\_archives\` | `Move-Item` des 5 dossiers d'archives non suivis (`backups`, `src.bak_full_hotel`, `backup_20261120_134201`, `archive_bak`, `_archive`) | ✅ 5/5 déplacés hors dépôt, 0 fichier suivi affecté |
| 12.11 | [ ] Submodule `doomgeneric_src` pointé vers un fork contenant le patch | `.gitmodules` | fork `Eliian3009/doomgeneric` | en attente `gh auth login` / création du fork par l'utilisateur (`git clone --recursive` déjà vert sur `ozkl/doomgeneric` + `native/doom/`) |

---

## 📦 Lot 13 — Backlog par module · ✅ 21/21 livrés & vérifiés (`220` tests Rust + live TV)

### Cœur natif (`src/`)

| ID | Module | Tâche | Méthode / vérification |
|---|---|---|---|
| 13.1 | [x] `convars.rs` | `enum Convar` + bornes déclaratives (`define_convars!`) + `convar_schema_json` | ✅ `test_declarative_convar_enum_bounds_and_schema_json` + `test_all_declared_convars_roundtrip_name_and_default_in_bounds` |
| 13.2 | [x] `modules_90.rs` | chaque module `Toggle` relié à un bit global observable (`is_module_globally_enabled`) | ✅ `every_toggle_module_flips_observable_state_bit` (tous les modules `Toggle` des 6 familles) |
| 13.3 | [x] `doom_fps.rs`, `wad_textures.rs` | `unwrap` → `Result<_, WadError>`, validation header/lumps + repli Freedoom + toast `[DOOM] WAD invalide` | ✅ `truncated_or_corrupt_wad_returns_error_without_panic`, `validate_wad_file_detects_truncation_bad_magic_and_valid_iwad`, `corrupt_wad_file_triggers_error_without_panic` |
| 13.4 | [x] `vpn_tunnel.rs` + `GaiaVpnService.java` | chiffrement **Android Keystore AES-256-GCM** (`GAIAKS1:`) + enveloppe authentifiée disque (`GAIAWG1:`) | ✅ `test_wg_conf_sealed_envelope_hides_private_key_and_verifies_mac` (`!contains("PrivateKey")`) + `:app:assembleRelease` R8 vert |
| 13.5 | [x] `live_weather.rs`, `live_calendar.rs` | cache disque horodaté avec TTL + `format_cache_age_fr` (« il y a 2 h » hors ligne) | ✅ `offline_weather_disk_cache_displays_age_and_respects_ttl` + `offline_calendar_disk_cache_displays_age_and_respects_ttl` |
| 13.6 | [x] `chalkboard_news.rs` | flux RSS/Atom optionnel sur liste blanche HTTPS (`RSS_ALLOWED_HOSTS`) + repli corpus `CHALK_NEWS_45` | ✅ `rss_whitelist_and_parser_with_local_corpus_fallback` + `parses_atom_entries_and_unescapes_html_entities` |
| 13.7 | [x] `hardware.rs`, `powervr_cache.rs`, `shader_cache.rs`, `fallback_shader.rs` | parseurs purs testés sur fixtures `/proc` et `/sys` (`tests/fixtures/{proc_meminfo,thermal_zone0_temp,proc_self_status}.txt`) | ✅ 4 suites fixture tests (`parses_proc_and_sys_fixtures_accurately`, `fnv1a_and_tv_vitals_parse_from_fixtures`, `shader_cache_key_*`, `fallback_shaders_pass_strict_powervr_sgx_guard`) |
| 13.8 | [x] `app_shell.rs` | machine à états de navigation unique (`enum Screen` + `active_screen`/`pop_screen`) + correctif `on_back` sur dossier en fermeture | ✅ `test_unified_screen_state_machine_dpad_sequence` |
| 13.9 | [x] `backup_usb.rs`, `usb_scanner.rs`, `file_browser.rs` | résolveur anti-traversal commun `gaia_retro::save_states::resolve_safe_child_path` | ✅ `backup_resolver_rejects_traversal_paths`, `usb_scanner_rejects_traversal_filenames`, `file_browser_rejects_path_traversal_entries` |
| 13.10 | [x] `HdmiController.java` | journalisation `Log.i("GAIA-HDMI", ...)` sur `TvInputManager` (match, `IndexFallback`, `CustomApp`, `TvContract.Channels`) | ✅ compilé & packagé dans APK R8 `2.3.0 / 20300` |

### Crates

| ID | Crate / module | Tâche | Méthode / vérification |
|---|---|---|---|
| 13.11 | [x] `gaia-audio/binaural_engine.rs` | 3 `.lock().unwrap()` → `.unwrap_or_else(\|e\| e.into_inner())` | ✅ 4/4 tests `binaural_engine` verts, 0 `unwrap` dans le fichier |
| 13.12 | [x] `gaia-companion` i18n WebRemote | `web_dictionary_json(Lang)` + `GET /api/i18n?lang=` + attributs `data-i18n` dans `remote.html` | ✅ test unitaire + live TV `GET /api/i18n?lang=en` (`sec_telemetry="Telemetry (10 min)"`, `btn_home="Home"`) |
| 13.13 | [x] `ws_rfc6455.rs` | `WS_IDLE_TIMEOUT_SECS=30`, `encode_ping/pong/close_frame`, `classify_client_frame` câblés dans `/ws` | ✅ `ping_pong_and_close_frames_conform_to_rfc6455` + `truncated_frames_return_none_and_control_payload_is_capped` |
| 13.14 | [x] `dlna_browse.rs`, `upnp_dlna.rs` | pagination SOAP `Browse` (`StartingIndex` / `NumberReturned` / `TotalMatches`, plafond 200) | ✅ `browse_paginated_fetches_more_than_20_items_via_starting_index` (`35` items sur 3 pages) |
| 13.15 | [x] `local_drop.rs` | `scrub_png_metadata` (purge `tEXt`, `iTXt`, `zTXt`, `eXIf`) câblé dans `/api/drop` et `raop::set_artwork` | ✅ `png_metadata_scrubber_strips_text_itxt_ztxt_exif_and_keeps_image_chunks` |
| 13.16 | [x] `intent.rs` | tolérance aux fautes par distance de Levenshtein (`fuzzy_match_intent`) | ✅ `fuzzy_levenshtein_matches_typos_and_rejects_unrelated_words` + live TV `GET /api/intent?q=netflx` → `app:com.netflix.ninja` |
| 13.17 | [x] `qr_remote.rs` + `auth_pin.rs` | QR v3-L (`29×29`, 53 o) + jeton usage unique `?pair=<12hex>` ouvrant cookie `gaia_session` 128 bits sans PIN | ✅ `pairing_token_is_single_use_and_mints_valid_session` + `rs_generator_matches_known_degree_10_and_encodes_v3_pairing_url` |
| 13.18 | [x] `gaia-core/shader_guard.rs` | règles `ExcessiveForLoop` (`> 64`), `FragmentHighpOnSgx` (`ShaderStage::Fragment`), `TooManySamplers` (`> 8`) | ✅ 5 tests unitaires + 25/25 shaders internes verts + live TV `POST /api/shader/validate` rejette `highp` et accepte `mediump` |
| 13.19 | [x] `thermal_governor.rs`, `stutter_guard.rs` | historique circulaire 10 min (`600` échantillons) exposé dans `/api/telemetry` (`history`) + graphique `<canvas id='telechart'>` WebRemote | ✅ `test_telemetry_history_600_ring_wraparound_and_json` + live TV `GET /api/telemetry` (`capacity: 600`) |
| 13.20 | [x] `gaia-retro/save_states.rs` | `SaveStateError` + `scan_save_states_checked` / `resolve_save_thumbnail_checked` / `resolve_safe_child_path` (0 `unwrap`) | ✅ `pairs_state_and_png_thumbnail` + `thumbnail_resolver_blocks_traversal_and_reads_png` |
| 13.21 | [x] `gaia-retro/libretro_bridge.rs` | validation ABI stricte (`RETRO_API_VERSION = 1` + symboles requis + `dlclose` sur échec) | ✅ `incompatible_core_abi_is_rejected_cleanly` |

---

## ⚠️ Décisions requises

1. **Secrets GitHub Actions** (`GAIA_KEYSTORE_B64`, `GAIA_STORE_PASS`, `GAIA_KEY_ALIAS`, `GAIA_KEY_PASS`) → débloque 12.4.
2. **iPhone de test disponible** → débloque 11.8.
3. **Ordre recommandé :** Lot 8 → 9 → 10 → 11 → 12 ; le Lot 13 avance en parallèle par petites tâches.

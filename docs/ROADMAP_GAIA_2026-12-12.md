# 🗺️ Roadmap GAIA-TV OS — 2026-12-12 (v2.3.0 → v3.0)

**Base :** `main @ 053e233` (Lot 7, `v2.3.0-dev`) · TV de référence TCL `rtd6748` (ARMv7, PowerVR SGX, Android 14).
**Source :** audit complet du 2026-12-12 (métriques mesurées sur le dépôt + constats des tests live des Lots 1 à 7).

> Règle inchangée : une tâche n'est cochée que si sa **vérification** a été observée (commande, test, capture TV ou logcat).

---

## 📊 Point de départ mesuré

| Indicateur | Valeur au 2026-12-12 | Cible fin de roadmap |
|---|---|---|
| Plus gros fichiers | `renderer.rs` 6 644 l. · `http_server.rs` 3 135 · `lib.rs` 2 903 · `MainActivity.java` 2 251 | aucun fichier > 1 500 l. |
| Routes `:8080` | 176 branches `contains/find` dans un seul `if/else` | 0 `contains` ; table de routage typée |
| Commandes Rust → Java | 39 préfixes texte | dispatcher typé, constantes générées |
| Chemins `/data/data/org.gaiatv.gaia` en dur | 149 | 1 seul module `paths.rs` |
| `thread::spawn` non bornés | 15 | pool borné + arrêt propre |
| Tests unitaires | 129 (0 dans `renderer.rs`, `lib.rs`, `bento_renderer.rs`) | ≥ 220 + golden images |
| R8 / minification | non activée | activée |
| Version APK | `2.2.0 / 20200` | `2.3.0 / 20300` puis `3.0.0` |
| AirPlay audio iPhone réel | non supporté (L16 en clair seulement) | ALAC + AES, 10 min sans coupure |

```mermaid
flowchart LR
    L8["Lot 8 : Sécurité et robustesse"] --> L9["Lot 9 : Router HTTP"]
    L9 --> L10["Lot 10 : Découpage et golden images"]
    L10 --> L11["Lot 11 : RAOP réel ALAC + AES"]
    L11 --> L12["Lot 12 : Release 2.3.0 signée et CI"]
    L12 --> L13["Lot 13 : Backlog modules"]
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

## 🧩 Lot 10 — Découpage des gros fichiers & golden images (≈ 4 j)

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 10.1 | [ ] Découper `renderer.rs` → `render/{hud,modals,washi}.rs`, `render/screensaver/{slate,oled,slideshow}.rs` | `src/render/*` | déplacements mécaniques, sans changement de comportement | captures `gaia-pc` identiques avant/après |
| 10.2 | [ ] Découper `lib.rs` → `app_state.rs` (statics → `struct AppState`), `jni_exports.rs`, `boot.rs` | `src/*` | — | 20 cycles TV, 0 `GAIA PANIC FFI` |
| 10.3 | [ ] `// SAFETY:` sur chaque `unsafe` ; suppression progressive des `#[allow]` (`lib.rs` 9, `modules_90.rs` 13) | tous | sous `clippy -D warnings` | `allow` restants justifiés en commentaire |
| 10.4 | [ ] Découper `MainActivity.java` : `CommandDispatcher`, `AirPlayController`, `PhotoPipeline`, `GamepadManager`, `AppLauncher` | `app/src/main/java/...` | `Map<String, Consumer<String>>` | test JVM du dispatcher ; 20 cycles TV |
| 10.5 | [ ] Protocole Rust → Java **versionné**, constantes générées par `build.rs` (`GaiaCmd.java`) | `build.rs`, Java | — | compilation échoue si une commande n'est pas déclarée |
| 10.6 | [ ] WebRemote : HTML dans `assets/remote.html` + `include_str!` + jetons `{{CLOCK}}` (fin des accolades doublées) | `gaia-companion/web_remote_html.rs` | `replace()` | test d'existence des IDs ; page identique visuellement |
| 10.7 | [ ] Shaders dans `shaders/*.glsl` (`include_str!`) validés par `shader_guard` | `bento_renderer.rs`, `renderer.rs` | — | test : chaque shader passe `validate_community_shader` |
| 10.8 | [ ] `solar_globe.rs` : astronomie pure (`astro/ephemeris.rs`) séparée du rendu GL | `src/astro/*`, `src/render/globe.rs` | — | tests positions de référence (±0,5°) |
| 10.9 | [ ] **Golden images** `gaia-pc` hors écran (accueil, veille Slate/OLED/Diaporama, globe) | `tests/golden/*`, CI | rendu logiciel Mesa sous Linux, tolérance par pixel | job CI vert ; régression volontaire détectée |
| 10.10 | [ ] Renommer `gaia_phases_1_20.rs`, `gaia_phases_21_30.rs`, `gaia_future.rs` par domaine (`cec.rs`, `allm.rs`…) | `src/*` | réexports temporaires | build + tests verts |
| 10.11 | [ ] `MediaHandoffHelper.showPhotoSlideshow` unifié avec la veille OpenGL (`PhotoPipeline`) | Java | — | un seul chemin photo |

---

## 🎵 Lot 11 — AirPlay audio réel (≈ 5 j)

> Les Lots 5 et 7 n'ont été validés qu'avec des requêtes RTSP synthétiques. Un iPhone envoie de l'ALAC chiffré.

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 11.1 | [ ] Décodeur **ALAC** en Rust pur (portage Apache-2.0) | `gaia-audio/src/alac.rs` | vecteurs de test `.m4a` de référence | tests unitaires bit-exacts |
| 11.2 | [ ] Parser `a=rsaaeskey`, `a=aesiv`, `a=fmtp` dans le SDP | `gaia-companion/src/raop.rs` | — | tests SDP réels |
| 11.3 | [ ] Déchiffrement RSA de la clé + **AES-128-CBC** par paquet | `raop.rs` | clé privée AirPort publique ; AES sans crate lourde | test paquet chiffré → PCM attendu |
| 11.4 | [ ] **Tampon de gigue 2 s** + gestion `RTP-Info`, `progress`, retransmissions | `raop.rs`, `raop_pcm.rs` | — | underruns comptés dans `/api/audio/status` |
| 11.5 | [ ] Synchro horaire (timing port NTP-like) | `raop.rs` | — | dérive < 50 ms sur 10 min |
| 11.6 | [ ] MAC AirPlay **dérivée de `ANDROID_ID`** (fin de `58:B6:23:00:A1:10` en dur) | `http_server.rs`, Java | hachage → MAC locale (bit `0x02`) | 2 TV différentes : MAC différentes, stables |
| 11.7 | [ ] Compteur d'underruns dans `fill_all_audio_samples` exposé via `/api/audio/status` | `src/audio.rs` | `AtomicU64` | valeur visible et à 0 en lecture normale |
| 11.8 | [ ] **Test avec un vrai iPhone** : 10 min de lecture + pochette + métadonnées | — | — | audio continu, pochette visible dans la WebRemote |

---

## 🚀 Lot 12 — Release 2.3.0 signée & CI (≈ 1 j)

| ID | Tâche | Fichiers | Méthode | Vérification |
|---|---|---|---|---|
| 12.1 | [ ] Version `2.3.0` / `20300` | `Cargo.toml`, `app/build.gradle` | — | `aapt dump badging` |
| 12.2 | [ ] **R8** (`minifyEnabled true`) + règles `-keep` JNI | `app/build.gradle`, `proguard-rules.pro` | `-keep class org.gaiatv.gaia.NativeBridge { *; }` | taille APK avant/après ; 20 cycles TV |
| 12.3 | [ ] Persistance **versionnée** `[magic "GAIA"][version][TLV…]` + migration v1→v2 | `src/gaia_persist.rs`, `gaia-core/module_prefs.rs` | lecture de l'ancien format conservée | test migration ; config conservée après mise à jour TV |
| 12.4 | [ ] Job **release** sur tag `v*` (nécessite les 4 secrets `GAIA_KEYSTORE_B64`, `GAIA_STORE_PASS`, `GAIA_KEY_ALIAS`, `GAIA_KEY_PASS`) | `.github/workflows/verify.yml` | `assembleRelease` → `gh release create` | APK installable depuis GitHub Releases |
| 12.5 | [ ] `cargo deny` (licences, avis de sécurité) en CI | `.github/workflows/verify.yml`, `deny.toml` | — | job vert |
| 12.6 | [ ] Script unique **`scripts/release.ps1`** : clippy → tests → ndk → gradle → install → smoke → capture (fin du contournement `cmd /c cd /d`) | `scripts/release.ps1` | `--manifest-path` partout, `Push-Location` | une commande produit APK + rapport |
| 12.7 | [x] **`scripts/tv_smoke.ps1`** (auth, RAOP, drop, queue, SSE, threads `/proc`) avec code de sortie | `scripts/tv_smoke.ps1` | requêtes TCP brutes + contrôle ADB `gaia-sse`/`gaia-http-*`/`gaia-airplay-*` | ✅ code 0 sur TV (`30/30` vérifications passées) |
| 12.8 | [ ] `check_memory_gate.sh` : médiane de 3 relevés PSS en contexte propre ; intégrer `measure_dpad.sh` et `check_crossfade.sh` au smoke | `scripts/` | — | rapport PSS + latence D-Pad |
| 12.9 | [ ] `sign_release.ps1` : sortie UTF-8 (`[Console]::OutputEncoding`) | `sign_release.ps1` | 1 ligne | plus de `signÃ©` |
| 12.10 | [ ] Déplacer `backups/` et `src.bak_full_hotel/` hors du dépôt | `C:\GAIA-TV\_archives\` | — | recherches sans doublons |
| 12.11 | [ ] Submodule `doomgeneric_src` pointé vers un fork contenant le patch | `.gitmodules` | fork `Eliian3009/doomgeneric` | `git clone --recursive` propre |

---

## 📦 Lot 13 — Backlog par module (au fil de l'eau)

### Cœur natif (`src/`)

| ID | Module | Tâche | Méthode / vérification |
|---|---|---|---|
| 13.1 | [ ] `convars.rs` | `enum Convar` + bornes déclaratives (macro `convar!`) | tests parsing/bornes/JSON |
| 13.2 | [ ] `modules_90.rs` | chaque module `Toggle` relié à un état observable | test par module |
| 13.3 | [ ] `doom_fps.rs`, `wad_textures.rs` | `unwrap` → `Result`, repli Freedoom + toast `[DOOM] WAD invalide` | WAD tronqué → pas de crash |
| 13.4 | [ ] `vpn_tunnel.rs` + `GaiaVpnService.java` | clés WireGuard chiffrées via **Android Keystore** (AES-GCM) | fichier `.conf` illisible en clair |
| 13.5 | [ ] `live_weather.rs`, `live_calendar.rs` | cache disque avec TTL + affichage « il y a 2 h » hors ligne | mode avion : données affichées |
| 13.6 | [ ] `chalkboard_news.rs` | flux RSS optionnel (liste blanche), corpus en repli | test parseur RSS |
| 13.7 | [ ] `hardware.rs`, `powervr_cache.rs`, `shader_cache.rs`, `fallback_shader.rs` | tests sur fixtures `/proc` et `/sys` | `tests/fixtures/` |
| 13.8 | [ ] `app_shell.rs`, `folders.rs`, `folder_*`, `panel_details.rs`, `radial_ui.rs`, `spatial_os.rs` *(à confirmer)* | machine à états de navigation unique (`enum Screen` + pile retour) | test D-Pad séquentiel |
| 13.9 | [ ] `backup_usb.rs`, `usb_scanner.rs`, `file_browser.rs` *(à confirmer)* | anti-traversal commun (résolveur de `save_states.rs`) | tests `../` refusés |
| 13.10 | [ ] `HdmiController.java` | journaliser l'entrée choisie par le repli `TvInputManager` | logs `GAIA-HDMI` |

### Crates

| ID | Crate / module | Tâche | Méthode / vérification |
|---|---|---|---|
| 13.11 | [ ] `gaia-audio/binaural_engine.rs` | 3 `unwrap` → valeurs par défaut | tests existants verts |
| 13.12 | [ ] `gaia-companion` i18n WebRemote | dictionnaire complet `data-i18n` alimenté par `/api/i18n?lang=` (clés de `gaia-core::i18n`) | page entièrement en EN |
| 13.13 | [ ] `ws_rfc6455.rs` | ping/pong + fermeture propre, timeout 30 s | client inactif déconnecté |
| 13.14 | [ ] `dlna_browse.rs`, `upnp_dlna.rs` | pagination `Browse` (`StartingIndex`) | > 20 éléments affichés |
| 13.15 | [ ] `local_drop.rs` | purge des chunks PNG `tEXt`, `iTXt`, `zTXt`, `eXIf` | test unitaire |
| 13.16 | [ ] `intent.rs` | tolérance aux fautes (distance de Levenshtein) | « netflx » → Netflix |
| 13.17 | [ ] `qr_remote.rs` | jeton d'appairage à usage unique dans le QR (`?pair=<token>` → cookie de session) | scan QR → session ouverte sans PIN |
| 13.18 | [ ] `gaia-core/shader_guard.rs` | règles : boucles `for` > 64, `highp` en fragment sur SGX, nombre de samplers | test par règle |
| 13.19 | [ ] `thermal_governor.rs`, `stutter_guard.rs` | historique 10 min (600 échantillons) dans `/api/telemetry` | graphique WebRemote |
| 13.20 | [ ] `gaia-retro/save_states.rs` | 8 `unwrap` → `Result` | tests verts |
| 13.21 | [ ] `gaia-retro/libretro_bridge.rs` | vérification de l'ABI au chargement d'un core | core incompatible refusé proprement |

---

## ⚠️ Décisions requises

1. **Secrets GitHub Actions** (`GAIA_KEYSTORE_B64`, `GAIA_STORE_PASS`, `GAIA_KEY_ALIAS`, `GAIA_KEY_PASS`) → débloque 12.4.
2. **iPhone de test disponible** → débloque 11.8.
3. **Ordre recommandé :** Lot 8 → 9 → 10 → 11 → 12 ; le Lot 13 avance en parallèle par petites tâches.

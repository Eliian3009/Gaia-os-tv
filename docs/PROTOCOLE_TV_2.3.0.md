# PROTOCOLE_TV_2.3.0 — Qualification reproductible (GAIA-TV OS)

Date : **2026-12-22**  
Cible matérielle : **TCL Smart TV** (`rtd6748`, Android 14 `G10-user 14 UTT2.250416.001`, PowerVR SGX GLES 3.2, `192.168.2.16:5555`).

## 1. Build & Signature vérifiés
- **Version package :** `org.gaiatv.gaia` `versionName=2.3.0` (`versionCode=20300`, `minSdk=31`, `targetSdk=34`).
- **ABIs incluses :** `arm64-v8a` + `armeabi-v7a`.
- **Signature Release (`apksigner`) :** SHA-256 certificat `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0`.
- **APK (`dist/app-release.apk`) :** `12 335 295` octets, SHA-256 `5fce17a95e999200526a401c647a723f0280e1620606cbe16c420df357af6519`.

## 2. Checks statiques & unitaires (hôte)
- `cargo clippy --workspace --lib -- -D warnings` : **0 erreur / 0 warning** (Windows + Android NDK `armeabi-v7a`).
- `cargo test --workspace -- --test-threads=1` : **254/254 tests passés** (`94` `gaia` + `3` golden + `2` `parser_fuzz` + `30` `gaia-audio` + `47` `gaia-companion` + `63` `gaia-core` + `15` `gaia-retro`).
- Tests JVM `CommandDispatcher` : **43/43 routes** + `GamepadSlotRegistryJvmTest` (`GAMEPAD_SLOT_REGISTRY_JVM_TEST_OK active=4`).
- `cargo deny check advisories licenses sources` : **`exit=0`** (`advisories ok, licenses ok, sources ok`).
- Taille max fichier `.rs` : **`1 470` lignes** (`crates/gaia-retro/src/wad_map.rs`, seuil `< 1 500`).

## 3. Smoke Test HTTP `:8080`, Mémoire PSS & Latence D-Pad
- **`scripts/tv_smoke.ps1 -FullMetrics` :** **42/42 vérifications passées**.
- **PSS médian (3 relevés) :** **`112 324 Ko`** (`132 165 / 112 324 / 112 156 Ko`, seuil strict ≤ `125 000 Ko`, avec atlas 128 couches = 8 Mio RGBA).
- **Latence D-Pad (5 appuis) :** **`11,8 ms`** (`12/12/11/12/12 ms`, seuil strict < `25 ms`).

## 4. Endurance 5 redémarrages consécutifs
- `PIDs` observés : `2688, 2829, 3063, 3264, 3348`.
- **Erreurs `FATAL EXCEPTION | ANR in | GAIA PANIC FFI` :** **`0`**.
- **PSS après stabilisation :** `109 833 Ko` (+4 s) → **`97 803 Ko`** (+7 s, `SWAP PSS: 352`).

## 5. Qualifications fonctionnelles live (Options A, B, C)
- **Option A — GAIA-GZDoom 3D Pro sur vrai WAD (`freedoom1.wad` v0.13.0, BSD, hors Git) :**
  - `GET /api/doom/mods` : détecte `freedoom1.wad` (`28 120 Ko`, `iwad`, `compat: "native_full"`, `maps: E1M1..E2M7`).
  - `GET /nav/doom1` → charge **`sfx_loaded: 69`** lumps DMX `DS*`.
  - Triangulation 3D avec trous (**Eberly hole bridging**), filtrage des linedefs auto-référencés, annulation d'arêtes opposées, suivi de virage minimal, hauteur réelle de spawn/lumières dynamiques (`wad_map.rs`, 4 tests unitaires dédiés dont pièce à pilier aire `15,0`).
  - Atlas **128 couches** priorisé carte (`94` murs + `32` sols authentiques chargés sur `E1M1`, dont `114` murs / `43` sols prioritaires détectés) + repli hash hors slots `M_DOOM` (`6..94`).
  - Correctif **clipper homogène PowerVR SGX (`clip.w` guard)** dans `shaders/doom_3d_world.vert.glsl` : élimine le triangle manquant `w == 0` sur sol et plafond dans `E1M1` (`tv_gzdoom_e1m1_v2_fixed.png` et `tv_gzdoom_e1m1_v2_moved.png`, `15 444` sommets, `182` secteurs, `31` lumières dynamiques).
- **Lot 16.3 — Multi-manettes 1–4 joueurs (`GamepadManager.SlotRegistry`) :**
  - Isolation par `InputDevice` ID des profils (`DualSense`, `Xbox`, `8BitDo`, `Switch Pro`) et de l'anti-rebond analogique 130 ms, réutilisation des slots détachés (`GAMEPAD_SLOT_REGISTRY_JVM_TEST_OK active=4`).
- **Xbox Game Pass & S2.1 « Continuer » :**
  - Modale **JEUX DÉTECTÉS (6 COMPATIBLES)** vérifiée visuellement avec **Xbox Game Pass (Cloud)** en tuile n° 1 (badge `CLOUD`, accent vert Xbox).
  - Clic sur la tuile `0` ouvre `CloudGamingActivity` (catalogue Xbox Cloud Gaming 1080p affiché).
  - `GET /api/health` expose `last_target: "wad:/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad"`, `GET /api/recent` retourne `count: 4`.
- **Option C — Sous-titres SRT/VTT live & Libretro Rewind :**
  - `android:usesCleartextTraffic="true"` ajouté dans `AndroidManifest.xml` (flux LAN HTTP AirPlay/DLNA + polling local `http://127.0.0.1:8080/api/subtitles/cue` sur Android 14).
  - `AirPlayController.java` : poller `subtitleThread` daemon unique (fin du spawn de threads toutes les 250 ms) + pastille `GradientDrawable` sombre arrondie `26sp` (`bringToFront()`).
  - API live confirmée : `GET /api/subtitles/status` (`format: "srt", cues: 1, offset_ms: 0`), `GET /api/subtitles/cue?ms=1500` (`"GAIA-TV OS 4K · Sous-titres SRT natifs actifs"`).
  - `GET /api/retro/status` → `{"ok":true,"core_loaded":false,"api_version":1,"frames_run":0,"rewind_slots":0,"rewind_used_bytes":0,"rewind_requests":0}`.
  - Note honnête capture vidéo live (`tv_subtitle_overlay_live.png`) : l'écran est resté noir (`11 263` o) car le pare-feu Windows bloque le port entrant `18081` vers le PC (`test_sub_demo.mp4`), et le flux HTTPS public `ForBiggerBlazes.mp4` a renvoyé `NuCachedSource2: source returned error -1` côté `NuPlayer` TCL (malgré `ping 8.8.8.8` OK à `8,7 ms`). Test visuel sur un serveur LAN/DLNA accessible à rejouer.
- **Option B — Industrialisation Lot 14 & `12.11` :**
  - 3 archives KTX packagées dans `dist_release/` (ignoré par `.gitignore`) : Mont Fuji (`26,07 Mo`), Dan Da Dan (`135,86 Mo`), Dan Da Dan V2 (`147,26 Mo`) + `SHA256SUMS_KTX.txt`.
  - Scripts prêts : `scripts/setup_doomgeneric_fork.ps1` (requiert `gh auth login`) et `scripts/shrink_repo_lot14.ps1` (`-DryRun` vérifié : `size-pack: 802.65 MiB`, `668,43 Mo` KTX ciblés).

## 6. Qualification WebRemote PWA v3 (Lot 17.3 — 2026-12-24)
- **Pages servies en direct (`192.168.2.16:8080`) :**
  - `GET /` (`71 692` o) : pavé tactile swipe D-Pad (`id='touchpad'`) + lien direct `/studio`.
  - `GET /diag` (`15 078` o) : Boîte Noire **D3.js v7** (fallback SVG pur hors-ligne) sur les 600 pts SoC/frame (`/api/diag/bundle` + `/api/telemetry`) + recherche `ring_log` + auto-refresh 3 s.
  - `GET /studio` (`8 675` o) : validateur `.gaiatheme` (swatch + contraste WCAG) + **aperçu WebGL2 GLSL ES 3.00 temps réel** + garde PowerVR SGX (`/api/shader/validate`).
- **`scripts/tv_smoke.ps1 -FullMetrics` :** **42/42**, PSS médian **`44 848 Ko`** (`60 965 / 44 848 / 44 820 Ko`), latence D-Pad **`11,6 ms`** (`12/10/11/13/12 ms`).

## 7. Qualification Lots 17.2, 18.4 & GAIA-GZDoom Étape 4 (`E1M2` — 2026-12-24)
- **Lot 17.2 (Profils isolés) :** `ProfilePolicy` (`Adulte` / `Enfant` / `Invité`), persistance `gaia_profile.txt`, sélecteur `prof-0/1/2` dans `remote.html`. Vérifié live TV : `gaia_profile=1` bloque `/nav/doom1` (`[Profil Enfant] Accès restreint (DOOM)`).
- **Lot 18.4 (Automations chaînées) :** `eval_chained_rules_bounded` (ET logique + déclenchement multi-saut + garde anti-boucle `visited` & `max_steps`, 3 nouveaux tests unitaires).
- **GAIA-GZDoom Étape 4 (Atlas dynamique 128 couches & portes `USE`) :**
  - `reload_wad_atlas_for_map` recharge à chaud les 128 couches (`glTexSubImage3D`, zéro fuite GPU) : vérifié live sur **`E1M2`** (`94` murs + `32` sols authentiques chargés, **`126` textures mappées**, `24 654` sommets, `380` secteurs, `34` lumières dynamiques, capture `tv_gzdoom_e1m2_dynamic_atlas.png`).
  - Interaction porte `USE` 3D (`trigger_use_3d` sur touches `23`/`66`/`96`/`99`, SFX `DSDOROPN`).
- **Tests & TV :** Clippy Win + NDK **`0` warning**, **`271/271`** tests Rust, **`43/43`** routes JVM, `cargo-deny` `exit=0`, `wad_map.rs` **`1 481`** lignes (`< 1 500`), `tv_smoke.ps1 -FullMetrics` **`42/42`**, PSS médian **`106 179 Ko`** (`102 934 / 106 179 / 106 662`), D-Pad **`11,8 ms`** (`12/12/12/11/12`).

## 8. Qualification Lots 18.1 (Voix locale), 16.1 (Libretro) & 17.4 (`GpuBackend` / KTX2 — 2026-12-24)
- **Lot 18.1 — Voix 100 % locale hors-cloud (`src/voice_local.rs`, `intent.rs`, `jni_exports.rs`, `MainActivity.java`) :**
  - `RecognizerIntent.EXTRA_PREFER_OFFLINE` + pont JNI direct `NativeBridge.nativeDispatchVoiceIntent` + route `GET /api/intent` unifiée.
  - Vérifié live TV (`192.168.2.16:8080`) :
    - `active dan da dan v2` → `{"ok":true,"action":"theme:2","latency_us":943,"offline":true,"engine":"gaia-intent-local-v1"}`
    - `profil enfant` → `{"ok":true,"action":"profile:1","latency_us":726,"offline":true}`
    - `lance doom` (Enfant) → `{"ok":false,"action":"blocked:kid_profile","latency_us":24,"offline":true}`
    - `volume 90` (Enfant) → `{"ok":true,"action":"volume:55","latency_us":20,"offline":true}` (plafond 55 %)
    - `profil adulte` → `{"ok":true,"action":"profile:0","latency_us":245,"offline":true}`
    - `ardoise` → `{"ok":true,"action":"nav:chalk","latency_us":11,"offline":true}`
- **Lot 16.1 — Runtime Libretro complet (`crates/gaia-retro/src/libretro_bridge.rs`) :**
  - Conversion vidéo `RGB565`/`XRGB8888`/`0RGB1555` → `RGBA8888` avec gestion du `pitch`, anneau audio borné `RetroAudioRing`, SRAM atomique anti-traversal `RetroSramStore`, trampolines C-ABI `dlsym`.
  - Vérifié live TV : `GET /api/retro/status` → `{"ok":true,"core_loaded":false,"api_version":1,"frames_run":0,"rewind_slots":0,"rewind_used_bytes":0,"rewind_requests":0,"pixel_format":"RGB565","video_w":0,"video_h":0,"audio_frames":0,"sram_bytes":0}`.
- **Lot 17.4 — Couche `GpuBackend`, profils GPU & parseur KTX2 (`src/render/backend.rs`, `tests/parser_fuzz.rs`) :**
  - `Gles32Backend` (défaut) + `Vulkan11PrototypeBackend`, profils `PowerVR`/`Adreno`/`Mali`/`Mesa`, parseur en-tête KTX2 (`BasisLZ`/`Zstd`) fuzzé dans `parser_fuzz.rs` (`0` panic).
- **Tests & TV :** Clippy Win + NDK **`0` warning**, **`278/278`** tests Rust, **`43/43`** routes JVM, `cargo-deny` `exit=0`, `wad_map.rs` **`1 481`** lignes (`< 1 500`), `tv_smoke.ps1 -FullMetrics` **`42/42`**, PSS médian **`105 447 Ko`** (`126 498 / 105 275 / 105 447`), D-Pad **`12,2 ms`** (`16/11/11/11/12`).

## 9. Qualification Lots 18.2 (HA WS), 19.1 (GAIA Mesh), 15.1 (Pont OES) & 19.2 (Matrice — 2026-12-24)
- **Lot 18.2 — Client WebSocket Home Assistant (`ws_rfc6455.rs`, `ha_ws.rs`) :** primitives client RFC 6455 (`build_client_upgrade_request`, `verify_server_upgrade_response`, `encode_masked_client_text_frame`, `decode_server_frame`), machine à états `HaWsSession`, garde LAN anti-SSRF, backoff `1s..60s` et client TCP `connect_and_pump_ha_ws_tcp` vérifié par test loopback TCP (`101` → `auth_required` → `auth_ok` → `subscribe_events` → `state_changed`).
- **Lot 19.1 — GAIA Mesh LAN & NTP (`mesh_sync.rs`) :** protocole filaire `GMSH1|` (`<= 1 400 o`), estimateur NTP 4-timestamps (`estimate_ntp_offset_ms`), nœud `GaiaMeshNode` (CRDT LWW Lamport + TTL pairs) vérifié par test loopback UDP (convergence de 2 nœuds + expiration TTL + rejet IP publique).
- **Lot 15.1 — Pont `SurfaceTexture` OES (`OesSurfaceBridge.java`, `media_oes.rs`, `jni_exports.rs`, `NativeBridge.java`) :** `SurfaceTexture`/`Surface`/`MediaPlayer` zéro-copie + `nativeNotifyOesFrame` + `OesSurfaceMatrix` + `OES_EXTERNAL_VERT`/`OES_EXTERNAL_FRAG` validé par `shader_guard` (`0 discard`).
- **Lot 19.2 — Matrice de compatibilité :** [COMPATIBILITY_MATRIX.md](COMPATIBILITY_MATRIX.md) créée (fiche mesurée TCL `rtd6748` + runner Mesa `llvmpipe` + profils `Adreno`/`Mali`/`PowerVR`).
- **Tests & TV :** Clippy Win + NDK **`0` warning**, **`285/285`** tests Rust (`100` `gaia` + `3` golden + `2` `parser_fuzz` + `30` `gaia-audio` + `65` `gaia-companion` + `67` `gaia-core` + `18` `gaia-retro`), **`43/43`** routes JVM, `cargo-deny` `exit 0`, `wad_map.rs` **`1 481`** lignes (`< 1 500`), R8 APK multi-ABI compilé (`OesSurfaceBridge.java`), `tv_smoke.ps1 -FullMetrics` **`42/42`**, PSS médian **`108 148 Ko`** (`130 459 / 108 148 / 107 942`), D-Pad **`12,4 ms`** (`16/10/12/12/12`), `vmrss_kb: 90488`.

## 10. Qualification GAIA-GZDoom Étape 5 (Billboards 3D), Lot 15.2 (DLNA D-Pad) & Polish Modales (2026-12-24)
- **GAIA-GZDoom Étape 5 (`wad_entities.rs`, `doom_3d.rs`, `shaders/doom_3d_sprite.{vert,frag}.glsl`) :**
  - Parseur `THINGS` autonome sans toucher `wad_map.rs` (`1 481` lignes inchangées) : torches, barils nukage, ennemis, soins, munitions, armures, armes, clés et décors (`MAX_ENTITIES = 256`, tri back-to-front zéro-alloc après warmup).
  - Shaders billboards **PowerVR SGX stricts** (`precision mediump float;`, `0 discard`, `0 highp` en fragment, `0 while`) validés par `shader_guard` (`doom_3d_sprite_shader_passes_strict_fragment_powervr_guard`) et fuzzés dans `parser_fuzz.rs`.
  - Collecte automatique des pickups (`< 0,95 m`, SFX `DSITEMUP`) + compteur de portes ouvertes `USE` (`DSDOROPN`).
- **Lot 15.2 — Navigateur DLNA natif au D-Pad (`src/dlna_tv.rs`, `folders.rs`, `panel_details.rs`, `modals.rs`, `intent.rs`, `voice_local.rs`) :**
  - Découverte SSDP asynchrone (`gaia-dlna-scan`) + navigation `ContentDirectory:Browse` (`gaia-dlna-browse`) avec fil d'Ariane 2×4 Liquid Glass, repli automatique depuis la tuile `Jellyfin / Plex` si absente, et intent vocal `"dlna"` / `"médiathèque"`.
- **Polish Modales (`src/render/modals.rs`) :** remplacement des invites `>> [OK] LANCER <<` / `>> [OK] GLOBE 3D <<` / `>> [OK] ROMS <<` / `>> [OK] OUVRIR <<` par `"Lancer · OK"`, `"Globe 3D · OK"`, `"ROMs · OK"`, `"Ouvrir · OK"`.
- **Tests & Build :** Clippy Win + NDK **`0` warning**, **`293/293`** tests Rust (`104` `gaia` + `3` golden + `3` `parser_fuzz` + `30` `gaia-audio` + `65` `gaia-companion` + `67` `gaia-core` + `21` `gaia-retro`), **`43/43`** routes JVM, `cargo-deny` `exit 0`, APK R8 multi-ABI signé (`12 685 263` octets, SHA-256 `2656f628bd3c5fe42bc6d21aec10977d7823f6f84de04caaaf1445f55ab5f7a0`), installé sur TV (`adb install -r` → `Success`).
- **Note honnête TV live :** `org.smarttube.stable` (`PlaybackActivity`) étant actif au premier plan pendant la vérification, `tv_smoke.ps1 -FullMetrics` et les captures visuelles live (`DLNA D-Pad` + `GZDoom E1M1 billboards`) n'ont pas été déclenchés pour ne pas interrompre la lecture en cours.

## 11. Finalisation NetStream (`ONVIF / RTSP / H.264 / :8080/netstream` — 2026-12-24)
- **Moteur pur Rust (`crates/gaia-companion/src/{netstream,netstream_auto,netstream_html}.rs`) :**
  - Encapsulation RTSP/RTP-over-TCP interleaved (RFC 2326 §10.12), dépaqueteur H.264 FU-A/NALU (RFC 6184), conversion Annex-B → AVCC, horloge RTP 90 kHz, découverte ONVIF WS-Discovery en lecture seule.
  - Durcissement réseau : `connect_with_timeout` (`ToSocketAddrs` + `TcpStream::connect_timeout`) dans `probe_rtsp_stream` et `RtspStreamReceiver::connect_and_play` (zéro blocage long du pool HTTP), rejet `rtsps://` propre et test `probe_rtsp_rejects_tls_and_fails_fast_on_closed_port`.
  - Protection anti-SSRF RFC 1918 sur `/api/netstream/probe` (`lan_rtsp_only`) + verrou single-flight `NETSTREAM_SCAN_BUSY` (`429 Too Many Requests` si un scan tourne déjà) sur `/api/netstream/scan`.
  - Action `tool:netstream` / `LaunchTarget::SystemAction("netstream")` câblée dans `folder_catalog.rs`, `spatial_os.rs` et `app_input.rs` (ouvre la modale QR + toast `:8080/netstream`).
- **Interface web (`assets/netstream.html` & `assets/remote.html`) :**
  - `unslop-anything` **`detect.js` : `13` → `0` findings** (et **`0` finding** sur `remote.html`), `record.js --check` **`100 %` intact** (`1/1` lien, `20/20` handlers, `36/36` ids).
  - Corrections : `:hover` isolés dans `@media (hover: hover)`, `:focus-visible`, `prefers-reduced-motion`, `aria-label` sur tous les champs, pastilles texte `.st-tag` (`OK` / `401` / `HS`), renommage inline (plus de `prompt()`), `aria-live="polite"`, gestion explicite `401` / `429`, et bouton **Caméras** ajouté dans `remote.html`.
- **Tests & Build :** Clippy Win + NDK **`0` warning**, **`294/294`** tests Rust (`104` `gaia`, `3` golden, `3` `parser_fuzz` couvrant désormais aussi NetStream binaire/texte, `30` `gaia-audio`, `66` `gaia-companion`, `67` `gaia-core`, `21` `gaia-retro`), **`43/43`** routes JVM, `cargo-deny` `exit 0`, APK R8 multi-ABI signé (`12 693 023` octets, SHA-256 `43fb29859064bac305cd4ecb3a47996ffdc286cb8d10c0bc1a6df4e796856e3c`) installé sur TV (`adb install -r` → `Success`).
- **Note honnête TV live :** **SmartTube** (`org.smarttube.stable/...PlaybackActivity`) étant resté actif au premier plan, GAIA n'a pas été relancé (`:8080` injoignable en arrière-plan) pour ne pas interrompre la lecture.

## 12. Qualification AirPlay 2 HAP Crypto RFC (Lot 15.3), GAIA-GZDoom Étape 6 & Cross-test Android (2026-12-24)
- **AirPlay 2 / HAP Crypto pure Rust (`crates/gaia-companion/src/airplay2_hap.rs`, 0 nouvelle crate) :**
  - **RFC 5869** HMAC-SHA-256 & HKDF-SHA-256 (Test Case 1 exact).
  - **RFC 7748** X25519 échelle de Montgomery temps constant (vecteurs §6.1 Alice/Bob exacts + rejet point tout-zéro).
  - **RFC 8439** ChaCha20-Poly1305 AEAD (vecteurs §2.8.2 exacts + rejet 1 bit altéré ; underflow debug `wrapping_sub` détecté et corrigé par `parser_fuzz.rs`).
  - `HapPairSession::handle_pair_verify` : chiffrement/authentification M1–M4 réels avec nonces `\0\0\0\0PV-Msg02` / `\0\0\0\0PV-Msg03` et rejet `HAP_ERR_AUTHENTICATION` sur M3 falsifié.
- **GAIA-GZDoom Étape 6 (`wad_entities.rs`, `doom_3d.rs`, `app_input.rs`) :**
  - Tir hitscan 3D (`fire_hitscan_3d`), flash d'impact `hit_flash`, explosion de barils nukage avec splash `<= 4,2 m` (réaction en chaîne bornée `max 16`), compteurs atomiques `health`/`ammo`/`kills`/`pickups`, SFX `DSPISTOL`/`DSBAREXP`/`DSPODTH1`/`DSPOPAIN`.
- **Cross-test Android (`voice_local.rs`) :** `get_pending_nav_cmd()` rend `cargo test --target armv7-linux-androideabi --lib --no-run` **100 % vert (`0` erreur)**, validant aussi `src/http/handlers/media.rs`.
- **Tests & Build :** Clippy Win + NDK **`0` warning**, **`298/298`** tests Rust (`104` `gaia`, `3` golden, `3` `parser_fuzz`, `30` `gaia-audio`, `69` `gaia-companion`, `67` `gaia-core`, `22` `gaia-retro`), **`43/43`** routes JVM, `cargo-deny` `exit 0`, APK R8 multi-ABI signé (`12 694 839` octets, SHA-256 `5117d384d9a1b725a90018dc2661db6ca6f3abb52eee1047937aa4da19eeb76a`).

## 13. Qualification AirPlay 2 SRP-6a 3072b (RFC 5054) & GAIA-GZDoom Étape 7 HUD 3D (2026-12-24)
- **AirPlay 2 `Pair-Setup` SRP-6a 3072 bits (`crates/gaia-companion/src/airplay2_srp.rs` & `airplay2_hap.rs`, 0 nouvelle crate) :**
  - **FIPS 180-4 SHA-512** (vecteur NIST `"abc"` exact) + **groupe sûr RFC 5054 3072 bits (`g = 5`)** (`p` et `(p-1)/2` premiers vérifiés).
  - `SrpServerSession` / `SrpClientSession` : `M1` / `M2` vérifiés en temps constant (`ct_eq_64`), dérivation `HKDF-SHA-256` de la clé `Pair-Setup-Encrypt-*`, rejet d'un mauvais PIN et de `A == 0`.
  - `handle_pair_setup` câblé sur le vrai SRP-6a (et `sha512` ajouté dans `parser_fuzz.rs`).
- **GAIA-GZDoom Étape 7 (`src/doom_3d.rs`, `src/lib.rs`, `src/http/handlers/doom.rs`) :**
  - `draw_3d_hud()` 0-alloc : viseur central (croix verte / point cyan / réticule ambre) + bandeau bas `SANTÉ %` (vert/ambre/rouge), `MUN.`, `KILLS`, `OBJETS`, `CARTE` et rappel touches.
  - `GET /api/doom/status` expose désormais `"health"`, `"ammo"`, `"kills"` et `"pickups"`.
- **Tests & Build :** Clippy Win + NDK **`0` warning**, `cargo test --target armv7-linux-androideabi --lib --no-run` **`0` erreur**, **`300/300`** tests Rust (`104` `gaia`, `3` golden, `3` `parser_fuzz`, `30` `gaia-audio`, `71` `gaia-companion`, `67` `gaia-core`, `22` `gaia-retro`), **`43/43`** routes JVM, `cargo-deny` `exit 0`, APK R8 multi-ABI signé (`12 703 127` octets, SHA-256 `1858c17c6f96fee8e21052f82d23147e90b08cb3b53d783e4d7090bda5d45be5`).

## 14. Câblage HTTP AirPlay 2 (`/pair-setup` & `/pair-verify`) & CI Desktop/HTPC `gaia-pc` (2026-12-24)
- **AirPlay 2 HTTP bout-en-bout (`crates/gaia-companion/src/airplay.rs`) :**
  - `POST /pair-setup` (SRP-6a 3072 bits) et `POST /pair-verify` (X25519 + HKDF-SHA-256 + ChaCha20-Poly1305) câblés sur une session partagée `HAP_SESSION`, avec champ `"hap_stage"` ajouté à `status_json()` (`/api/airplay/status`).
  - Test d'intégration TCP loopback `tcp_pair_setup_and_pair_verify_roundtrip_over_http` validant M1→M4 `Pair-Setup`, M1→M4 `Pair-Verify`, `"hap_stage":"verified"` et `400 Bad Request` sur TLV8 tronqué.
- **Lot 19.4 — Desktop/HTPC (`src/bin/gaia_pc.rs`, `.github/workflows/verify.yml`) :**
  - Drapeaux CLI `--version` / `-V` et `--help` / `-h` (sans serveur d'affichage).
  - Job CI matriciel `desktop-htpc` (`ubuntu-latest` + `windows-latest`) publiant `gaia-pc-linux-x86_64` et `gaia-pc-windows-x86_64.exe` en artefacts (et dans la Release GitHub sur tags `v*`).
- **Tests & Build :** Clippy Win + NDK **`0` warning**, `cargo test --target armv7-linux-androideabi --lib --no-run` **`0` erreur**, **`301/301`** tests Rust (`104` `gaia`, `3` golden, `3` `parser_fuzz`, `30` `gaia-audio`, `72` `gaia-companion`, `67` `gaia-core`, `22` `gaia-retro`), `gaia-pc --version` OK, **`43/43`** routes JVM, `cargo-deny` `exit 0`, APK R8 multi-ABI signé (`12 775 287` octets, SHA-256 `a6e31e7fa82fbb0b207fb30978d96102c6352793a1aee63e62fa8bf6739ed89a`).

## 15. Points encore ouverts (nécessitent action utilisateur ou matériel)
- Publication GitHub Release `v2.3.0` (`gh auth login` ou clic Web) + upload optionnel des 3 ZIP KTX.
- Exécution de `scripts/setup_doomgeneric_fork.ps1` (`12.11`, requiert `gh auth login`).
- Test iPhone physique AirPlay RAOP (`11.8`).
- Connexion réelle à un compte Microsoft Game Pass Ultimate + test manette.

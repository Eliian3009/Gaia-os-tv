# 🗺️ Roadmap Long Terme & Développement — GAIA-TV OS (`v2.4` → `v4.5` · Lots 14–20)

**Socle actuel vérifié :** `main @ v2.3.0+` (APK multi-ABI R8 signé, **67 / 70** tâches `v2.3` + **socles vérifiés Lots 14–20**)  
**Matériel de référence mesuré :** TCL Smart TV Android 14 (`rtd6748`, ARMv7, PowerVR SGX GLES 3.2) — **PSS médian `105,4 Mo`**, **latence D-Pad `12,2 ms`**, **301 tests Rust (dont fuzzing 12 000+ entrées) + 43 routes JVM + 3 golden**, **0 warning Clippy**, **max fichier `1 481` lignes**, **42 / 42** `tv_smoke.ps1 -FullMetrics`.

> **Principes directeurs immuables (v2 → v4)**
> 1. **100 % local & souverain par défaut** : zéro dépendance cloud obligatoire, zéro télémétrie sortante, secrets chiffrés matériellement (`AndroidKeyStore`).
> 2. **Budget matériel strict** : fluide 60 FPS sur TV ARMv7 entrée de gamme (`PSS < 125 Mo`, zéro allocation dans la boucle de rendu, zéro `discard` sur PowerVR TBDR).
> 3. **Qualité prouvée avant validation** : chaque lot passe `scripts/release.ps1` (Clippy Win/NDK `-D warnings`, tests unitaires + golden images, APK R8, smoke TV + capture).
> 4. **Architecture maintenable** : aucun fichier source `> 1 500` lignes, protocoles typés et versionnés, crates découplées (`gaia-core`, `gaia-audio`, `gaia-companion`, `gaia-retro`).

---

## 🔭 Vue d'ensemble par horizons

```mermaid
flowchart LR
    V23["✅ v2.3.0 Acquis\n67/70 · 220 tests · R8"] --> L14["Lot 14 (v2.3.x)\nRelease, Repo <100Mo & OTA"]
    L14 --> L15["Lot 15 (v2.4)\nAirPlay 2, OES Video & DLNA TV"]
    L15 --> L16["Lot 16 (v3.0)\nLibretro 60 FPS, Rewind & Netplay"]
    L16 --> L17["Lot 17 (v3.0)\nThèmes .gaiatheme, Widgets & PWA v3"]
    L17 --> L18["Lot 18 (v3.5)\nVoix Locale, PiP RTSP & HA/Matter"]
    L18 --> L19["Lot 19 (v4.0)\nMulti-TV LAN, ARM64 & Plugins WASM"]
    L19 --> L20["Lot 20 (v4.5)\nAccessibilité AAA, Studio, Kiosque Pro & Fuzzing"]
```

| Horizon | Version cible | Lots | Thème principal | Objectif clé mesurable |
|---|---|---|---|---|
| **Court terme (1–2 sem.)** | `v2.3.1` → `v2.4.0` | **Lot 14, Lot 15** | Finition Prod, Repo léger, Médias natifs & AirPlay 2 | Pack Git `< 100 Mio`, OTA vérifié SHA-256, audio R128 & sous-titres SRT/VTT |
| **Moyen terme (1–2 mois)** | `v3.0.0` | **Lot 16, Lot 17** | Console Libretro intégrée, Thèmes packagés & PWA v3 | `retro_run()` 60 FPS + Rewind 30 s + thèmes `.gaiatheme` 1-clic |
| **Long terme (3–6 mois)** | `v3.5.0` → `v4.0.0` | **Lot 18, Lot 19** | Voix offline, Domotique PiP, Multi-TV & SDK WASM | STT local `< 500 ms`, PiP RTSP matériel, multi-TV NTP, ARM64 certifié |
| **Très long terme (6+ mois)** | `v4.5.0` | **Lot 20** | Accessibilité AAA, Studio Créateur, Kiosque Pro & Fuzzing | TTS D-Pad complet, Studio `:8080/studio`, backup chiffré, soak 100 cycles & fuzzing |

---

## 📦 Horizon 1 — Court Terme (`v2.3.x` → `v2.4.0`)

### 🚀 Lot 14 — Industrialisation, Dépôt `< 100 Mio` & OTA Sécurisé (≈ 3–4 j)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 14.1 | Clore les 3 jalons utilisateur `v2.3.0` (`11.8` iPhone AirPlay 10 min, `12.4` secrets CI + tag `v2.3.0`, `12.11` fork `doomgeneric`) | `.github/workflows/verify.yml`, `.gitmodules` | Release `v2.3.0` publiée sur GitHub + 10 min AirPlay iPhone sans coupure |
| 14.2 | Externaliser les packs KTX 4K lourds vers GitHub Releases (`scripts/package_ktx_release.ps1` + téléchargement à la demande depuis la TV) | `assets/diurnal_*`, `scripts/`, `AppLauncher` / Store | Pack `.git` `< 100 Mio` ; `git clone --recursive` rapide + téléchargement KTX fonctionnel sur TV |
| 14.3 | [x] **Moteur OTA in-app sécurisé** : vérifie `SHA256SUMS` + ZIP `AndroidManifest.xml` + certificat signataire (`AppLauncher.java` + `POST /api/ota/verify`) | `crates/gaia-core/src/ota_verify.rs`, `AppLauncher.java`, `src/http/handlers/files.rs` | ✅ tests unitaires (tampering/cert/non-ZIP rejetés) + R8 APK vérifié |
| 14.4 | [x] **Dashboard Santé & Crash-Free** : export diagnostic complet anonymisé (`GET /api/diag/bundle`, 600 pts télémétrie, ring_log, sans PII) + bouton `/diag` | `crates/gaia-core/src/diag_bundle.rs`, `src/http/handlers/system.rs` | ✅ tests PII + live TV `GET /api/diag/bundle` (`pii_redacted: true`, `capacity: 600`) |
| 14.5 | [x] **Gates automatisés PSS / D-Pad stricts** : PSS médian `<= 125 000 Ko`, latence D-Pad `< 25 ms` verrouillés dans `tv_smoke.ps1` | `scripts/tv_smoke.ps1`, `scripts/check_memory_gate.sh` | ✅ live TV **42/42** : PSS médian **`102 353` Ko**, D-Pad **`12,0 ms`** |

### 🎬 Lot 15 — Médias Natifs, AirPlay 2 & Audio Hi-Fi (`v2.4.0`, ≈ 1–2 sem.)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 15.1 | [x] **Lecteur Vidéo / IPTV / AirPlay sur `SurfaceTexture` OES intégré** : pont `OesSurfaceBridge.java` + `nativeNotifyOesFrame`, `OesSurfaceMatrix` / `OES_EXTERNAL_VERT` & `OES_EXTERNAL_FRAG` validé par `shader_guard` (`0 discard`), `oes_status_json()` | `src/media_oes.rs`, `OesSurfaceBridge.java`, `src/jni_exports.rs`, `NativeBridge.java` | ✅ tests unitaires matrice OES + `shader_guard` + R8 APK compilé |
| 15.2 | [x] **Navigateur DLNA / SMB natif** : découverte SSDP + navigation dossiers/sous-dossiers avec fil d'Ariane au D-Pad (`src/dlna_tv.rs`, `ActiveFolderKind::DlnaBrowser`, repli carte Jellyfin + voix `"dlna"` / `"médiathèque"`) + pagination `GET /api/dlna/browse?start=&max=` | `crates/gaia-companion/src/dlna_browse.rs`, `src/dlna_tv.rs`, `src/panel_details.rs`, `src/folders.rs`, `src/render/modals.rs` | ✅ tests unitaires (serveur → dossier → sous-dossier → média → retour) + APK R8 installé (test visuel live différé : SmartTube en lecture) |
| 15.3 | [x] **AirPlay 2 Audio (HTTP `/pair-setup` & `/pair-verify` + SRP-6a + Crypto RFC)** : endpoints TCP `:7000` câblés (`hap_stage` exposé dans `/api/airplay/status`), TLV8 fragmenté `> 255` o, **RFC 5054 SRP-6a 3072b + SHA-512**, **RFC 5869 HKDF**, **RFC 7748 X25519**, **RFC 8439 ChaCha20-Poly1305** (reste test iPhone physique) | `crates/gaia-companion/src/{airplay,airplay2_hap,airplay2_srp}.rs` | ✅ test loopback TCP HTTP `/pair-setup` M1–M4 + `/pair-verify` M1–M4 + `400` sur TLV8 tronqué |
| 15.4 | [x] **Chaîne Audio Hi-Fi Stéréo réelle & EBU R128** : `fill_binaural_true_stereo` (L/R séparés) + filtre K-weighting ITU-R BS.1770-4 (`-16 LUFS`, true-peak `-1 dBFS`) | `crates/gaia-audio/src/{loudness_r128,binaural_engine}.rs` | ✅ 30/30 tests `gaia-audio` (séparation L/R + atténuation R128 + gate silence) |
| 15.5 | [x] **Sous-titres `.SRT` / `.VTT` natifs** : parseur pur Rust, strip HTML, `offset_ms`, recherche binaire `O(log n)`, routes `/api/subtitles/{load,offset,status,cue}` + poller daemon unique & pastille `26sp` dans `AirPlayController.java` (`usesCleartextTraffic="true"`) | `crates/gaia-core/src/subtitles.rs`, `src/http/handlers/media.rs`, `AirPlayController.java` | ✅ tests unitaires + API live (`cues=1`, `cue?ms=1500`) ; preuve vidéo live bloquée par pare-feu Windows `18081` / `NuCachedSource2 -1` |

---

## 🎮 Horizon 2 — Moyen Terme (`v3.0.0` · Architecture & Produit)

### 🕹️ Lot 16 — Console Rétro Libretro Native 60 FPS (`v3.0`, ≈ 2–3 sem.)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 16.1 | [x] **Runtime Libretro complet** : conversion vidéo `RGB565`/`XRGB8888`/`0RGB1555` → `RGBA8888` avec `pitch`, anneau audio stéréo borné zéro-alloc `RetroAudioRing`, SRAM atomique anti-traversal `RetroSramStore` et trampolines C-ABI `dlsym` (`retro_set_*`, `retro_load_game`, `retro_get_memory_*`) | `crates/gaia-retro/src/libretro_bridge.rs` | ✅ 18/18 tests `gaia-retro` + `/api/retro/status` enrichi (`pixel_format`, `video_w/h`, `audio_frames`, `sram_bytes`) |
| 16.2 | [x] **Rewind temps réel compressé RLE (`<= 16 Mo`)** : `RewindRingBuffer` borné + `rle_compress`/`rle_decompress` | `crates/gaia-retro/src/rewind.rs` | ✅ `rle_rewind_ring_enforces_memory_budget_and_restores_lifo` + fuzzé |
| 16.3 | [x] **Multi-manettes (1 à 4 joueurs)** : `GamepadManager.SlotRegistry` isolant profil & anti-rebond analogique 130 ms par `InputDevice` ID, réutilisation des slots détachés & `summaryJson()` | `GamepadManager.java`, `GamepadSlotRegistryJvmTest.java` | ✅ `GAMEPAD_SLOT_REGISTRY_JVM_TEST_OK active=4` (isolation P1/P2 + détachement/réattribution) |
| 16.4 | [x] **Shader Rétro CRT PowerVR SGX** : `retro_crt_sgx.frag.glsl` (`0 discard`, `mediump`) validé par `shader_guard` | `shaders/retro_crt_sgx.frag.glsl` | ✅ `retro_crt_sgx_shader_passes_strict_fragment_powervr_guard` |
| 16.5 | [x] **Protocole Netplay Co-op LAN rollback** : paquets 16 o `GNPL` + détection désynchro FNV-1a | `crates/gaia-retro/src/netplay.rs` | ✅ `netplay_packet_roundtrip_and_rollback_detection` + fuzzé |

### 🎨 Lot 17 — Studio de Thèmes `.gaiatheme`, Bento Modulaire & PWA v3 (`v3.0`, ≈ 2–3 sem.)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 17.1 | [x] **Format de pack `.gaiatheme` & validateur live** (`validate_theme_pack` anti-traversal + `shader_guard` + `POST /api/theme/validate`) | `crates/gaia-core/src/theme_pack.rs`, `src/http/handlers/files.rs` | ✅ tests unitaires + live TV `POST /api/theme/validate` (`ok: true`) |
| 17.2 | [x] **Éditeur visuel de grille Bento & Profils complets** : `ProfilePolicy` isolé (`Adulte` / `Enfant` 55 % vol + couvre-feu 21h–6h + blocage jeux matures DOOM / `Invité` 75 % vol), persistance disque, sélecteur `prof-0/1/2` dans `remote.html` | `crates/gaia-core/src/profiles.rs`, `src/convars.rs`, `src/doom_fps.rs`, `remote.html` | ✅ live TV : `gaia_profile=1` → `[Profil Enfant] Accès restreint (DOOM)` |
| 17.3 | [x] **WebRemote PWA v3** : `/diag` refondu en Boîte Noire **D3.js v7** (fallback SVG hors-ligne, 600 pts SoC/frame + filtre `ring_log`), `/studio` avec aperçu **WebGL2 GLSL ES 3.00** temps réel + badge WCAG `.gaiatheme`, pavé tactile swipe D-Pad dans `remote.html` | `crates/gaia-companion/assets/{diag,studio,remote}.html`, `web_remote_html.rs`, `handlers/{system,files}.rs` | ✅ vérifié live TV (`/` `71,7 Ko`, `/diag` `15,1 Ko`, `/studio` `8,7 Ko`, `tv_smoke.ps1` **42/42**, PSS **`44 848 Ko`**, D-Pad **`11,6 ms`**) |
| 17.4 | [x] **Migration texture KTX2 / Basis Universal + Backend GPU abstrait** : trait `GpuBackend` (`Gles32Backend` défaut + `Vulkan11PrototypeBackend`), détection profils GPU (`PowerVR`/`Adreno`/`Mali`/`Mesa`), parseur en-tête KTX2 pur Rust (`BasisLZ`/`Zstd`) fuzzé | `src/render/backend.rs`, `src/render/mod.rs`, `tests/parser_fuzz.rs` | ✅ tests unitaires profils GPU & KTX2 + fuzzing `12 000+` entrées (`0` panic) |

---

## 🌐 Horizon 3 — Long Terme (`v3.5` → `v4.0` · Intelligence Locale & Écosystème)

### 🧠 Lot 18 — Voix 100 % Locale, PiP Caméras & Domotique Temps Réel (`v3.5`, ≈ 3–4 sem.)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 18.1 | [x] **Commandes vocales hors-cloud** : `RecognizerIntent.EXTRA_PREFER_OFFLINE` + pont JNI direct (`nativeDispatchVoiceIntent`) + exécuteur `src/voice_local.rs` relié à `intent.rs` (Levenshtein + navigation + profils + respect contrôle parental Enfant) partagé avec `/api/intent` | `src/voice_local.rs`, `crates/gaia-companion/src/intent.rs`, `src/jni_exports.rs`, `MainActivity.java` | ✅ tests unitaires (`< 500 ms`, blocage DOOM & plafond vol 55 % en profil Enfant) + vérification live TV `/api/intent` |
| 18.2 | [x] **Home Assistant WebSocket bidirectionnel** : primitives client RFC 6455 (`build_client_upgrade_request`, `encode_masked_client_text_frame`, `decode_server_frame`), machine à états `HaWsSession`, garde LAN anti-SSRF, backoff `1s..60s` et client TCP `connect_and_pump_ha_ws_tcp` | `crates/gaia-companion/src/ha_ws.rs`, `crates/gaia-companion/src/ws_rfc6455.rs` | ✅ test d'intégration loopback TCP (upgrade `101`, `auth_required` → `auth_ok` → `subscribe_events` → `state_changed`) |
| 18.3 | [x] **Garde RTSP PiP Caméras LAN (`POST /api/pip/camera`) & NetStream (`/netstream`)** : anti-SSRF strict RFC 1918 / `.local`, découverte ONVIF/RTSP LAN bornée + dépaqueteur H.264 TCP + verrou single-flight `429` | `crates/gaia-companion/src/{ha_ws,netstream,netstream_auto}.rs`, `assets/netstream.html`, `src/http/handlers/media.rs` | ✅ tests unitaires + fuzzing `12 000+` entrées + `unslop-anything` `0` finding + live TV `rtsp://8.8.8.8/live` → `400 Bad Request` (`lan_rtsp_only`) |
| 18.4 | [x] **Moteur de scènes & automations chaînées** : `SceneContext` + `ScenePredicate` (ET logique) + `ChainedAction::TriggerRule` avec garde anti-boucle (`visited` + `max_steps`) | `crates/gaia-core/src/rituals.rs` | ✅ 3 nouveaux tests unitaires (ET logique, multi-saut, cycle `A→B→A` bloqué) |

### 🌍 Lot 19 — Multi-TV LAN, Certification ARM64 & Plugins WASM (`v4.0`, ≈ 1–2 mois)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 19.1 | [x] **Synchronisation Multi-TV LAN (GAIA Mesh)** : protocole filaire `GMSH1|` (`<= 1 400 o`), estimateur NTP 4-timestamps (`estimate_ntp_offset_ms`), nœud `GaiaMeshNode` (CRDT LWW Lamport + TTL pairs + garde RFC 1918) | `crates/gaia-companion/src/mesh_sync.rs` | ✅ test d'intégration loopback UDP (convergence 2 nœuds + expiration TTL + fuzzing) |
| 19.2 | 🔄 **Certification multi-matériel ARM64 & Matrix CI** : fiche mesurée TCL `rtd6748` + CI `llvmpipe` et profils GPU `PowerVR`/`Adreno`/`Mali`/`Mesa` documentés (box ARM64 physiques en attente) | `docs/COMPATIBILITY_MATRIX.md`, `src/render/backend.rs` | ✅ matrice documentée ; box physiques ARM64 à qualifier dès disponibilité |
| 19.3 | [x] **Sandbox de Plugins / Widgets à budget de fuel** : validation manifeste (`<= 4 Mo`, 0 `FsWrite`/`RawNetwork`) + micro-VM tuant toute boucle infinie (`FuelExhausted`) | `crates/gaia-core/src/plugin_sandbox.rs` | ✅ `sandbox_rejects_dangerous_permissions_and_halts_infinite_loop_by_fuel` |
| 19.4 | [x] **Édition Desktop / HTPC (`gaia-pc`) & CI multi-OS** : drapeaux `--version` / `--help` sans serveur d'affichage + matrice GitHub Actions `ubuntu-latest` & `windows-latest` compilant et publiant `gaia-pc` en artefact (et sur GitHub Release sur tags `v*`) | `src/bin/gaia_pc.rs`, `.github/workflows/verify.yml` | ✅ `gaia-pc --version` (`gaia-pc 2.3.0`) + job CI `desktop-htpc` Linux & Windows |

---

## 🏛️ Horizon 4 — Très Long Terme (`v4.5` · Souveraineté, Accessibilité & Studio)

### ♿ Lot 20 — Accessibilité AAA, Studio Créateur, Kiosque Pro & Fuzzing (`v4.5`, ≈ 1 mois)

| ID | Tâche | Modules / Fichiers | Critère de vérification |
|---|---|---|---|
| 20.1 | [x] **Accessibilité Universelle 10-foot (WCAG AAA)** : calcul contraste WCAG 2.1 (`>= 7:1` vérifié), palette haut contraste AAA, `AccessibilityPrefs` (`0.85..1.50`), `format_focus_tts` | `crates/gaia-core/src/accessibility.rs` | ✅ `high_contrast_palette_exceeds_wcag_aaa_7_to_1` + `focus_tts_and_font_scale_bounds` |
| 20.2 | [x] **Studio Créateur WebRemote (`:8080/studio`)** : interface interactive de validation `.gaiatheme` (`/api/theme/validate`) et shader fragment PowerVR SGX (`/api/shader/validate`) | `src/http/handlers/files.rs`, `src/http/router.rs` | ✅ live TV `GET /studio` → `200 OK` + `tv_smoke.ps1` 42/42 |
| 20.3 | [x] **Vault Backup Chiffré Authentifié (`GAIAVAULT1:`)** : KDF 256 tours + SHA-256 CTR + MAC 128 bits + endpoint `POST /api/vault/seal` | `crates/gaia-core/src/vault_backup.rs`, `src/http/handlers/files.rs` | ✅ tests unitaires (rejet 1 bit altéré) + live TV `POST /api/vault/seal` (`hides_plain=True`) |
| 20.4 | [x] **Fuzzing Déterministe Parseurs Réseau & Binaires (`12 000+` entrées)** : HTTP, WS, TLV8, WAD, OTA APK, RLE, Netplay, DLNA, RSS, SRT/VTT, GLSL, Vault, ThemePack, HA WS | `tests/parser_fuzz.rs` | ✅ `fuzz_all_network_and_binary_parsers_12000_inputs_zero_panic` (**0 panic**) |

---

## 🛡️ Garde-fous d'ingénierie (à maintenir sur tous les lots)

| Métrique | Seuil obligatoire | Outil de vérification |
|---|---|---|
| Warnings Clippy (Windows + Android NDK) | **0** (`-D warnings`) | `scripts/release.ps1` + CI `verify.yml` |
| Tests automatisés | **≥ 220** (objectif **350+** en `v3.0`, **500+** en `v4.0`) + golden PPM + JVM | `cargo test --workspace` + Mesa CI |
| Taille maximale d'un fichier source | **< 1 500 lignes** | audit automatique avant PR/commit |
| Mémoire TV (TCL 2 Go RAM, médiane 3 relevés) | **PSS < 125 Mo** (idéal `< 110 Mo`) | `scripts/tv_smoke.ps1 -FullMetrics` |
| Latence D-Pad & fluidité | **< 25 ms** D-Pad · **60 FPS** stable (0 frame drop en veille) | `tv_smoke.ps1` + `FrameProfiler` |
| Sécurité & vie privée | `cargo-deny` vert, 0 secret en clair sur disque, 0 `ACAO: *` sur route mutante | `verify.yml` + `tv_smoke.ps1` |

---

## 🎯 Par quoi commencer maintenant ?

1. **Actions rapides côté utilisateur (5–10 min)** pour sceller `v2.3.0` :
   - Ajouter les 4 secrets GitHub Actions (`GAIA_KEYSTORE_B64`, `GAIA_STORE_PASS`, `GAIA_KEY_ALIAS`, `GAIA_KEY_PASS`) puis tagger `v2.3.0`.
   - Faire le test de 10 min AirPlay audio avec un vrai iPhone sur la TV.
2. **Prochain lot dev autonome prêt à démarrer — Lot 14 (`14.2`–`14.5`)** :
   - OTA in-app avec vérification SHA-256 + signature APK (`14.3`), export diagnostic complet `/diag` anonymisé (`14.4`), verrouillage automatique des seuils PSS/D-Pad (`14.5`), et préparation de l'externalisation des packs KTX 4K (`14.2`).
3. **Ou sauter directement au Lot 15 (`v2.4`)** : lecteur vidéo OES intégré dans GAIA + navigateur DLNA natif dans l'interface TV + audio stéréo réel EBU R128.

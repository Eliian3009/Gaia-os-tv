# 📊 Rapport de compétences — Gaia-OS TV (équipe + projet)

> Périmètre : profils de l'équipe + compétences techniques du projet + état vérifié (preuves). Référence TV : TCL Android 14 (`rtd6748`, ARMv7/PowerVR SGX). Date : 2026-12-09.

## 1. Équipe — profils & compétences

| Profil | Rôle | Compétences clés | Livrables / qualité |
|---|---|---|---|
| Joanne 🟠 | Architecte UI/UX (cuivre) | C/C++/C#/Python/SQL/Rust, web (HTML/CSS/TS/React), Tauri, design system, accessibilité, palette cuivre/noir, FR | layouts logiques, cohérence visuelle, composants partagés |
| Guye 🛡️ | Architecture / sécurité infra (titane) | Rust/TS/Python/SQL, Linux/réseau, STRIDE, allowlist IPC/CSP/sandbox, secrets/supply chain, TLS/identité | décision + surface de menace + contrôle, TRUST=0, pas de secret en clair |
| Louis 🔧 | Diagnostic / debug | C/C++/C#/Python/SQL/Rust, web, Rust/Android, debugging systématique, normalisation repo, build/lint | cause racine + preuve + correction minimale + vérif réelle |
| Annie 📚 | Archiviste / doc / normes | docs Markdown, normes générales, inventaire, journal de bord | docs/équipe, conformité, pas de features |
| Coordinateur / implémenteur (moi) | Orchestration / vérification | terminal (bash/MSYS), adb, apksigner/aapt/keytool, cargo/rust, git (SSH push), GitHub API, Python (tarfile/PIL), docs | exécution réelle, commits/pushes, preuves, distinction « corrigé » vs « testé » |

## 2. Compétences techniques du projet

| Domaine | Technos / usage | État / couverture |
|---|---|---|
| Cœur natif | Rust (crates gaia-core/audio/companion/retro), 0 clippy warning, tests workspace | ✅ vérifié |
| Android TV / Google TV | minSdk 31 / targetSdk 34, LEANBACK_LAUNCHER, MainActivity JNI | ✅ build + install TV |
| Rendu | OpenGL ES 3.0/GLSL, BentoRenderer, planétarium J2000, DSP 0-alloc | ✅ rendu TV (custom, sans vues uiautomator) |
| Multi-ABI | armeabi-v7a + arm64-v8a, cargo ndk, APK release signé | ✅ aapt multi-ABI + dist APK |
| WebRemote :8080 | HTTP Rust, endpoints (health, modules, VPN, store, dlna, etc.) | ✅ implémenté |
| Persistance | `gaia_state.bin` 32 B + `last_target.txt` + `city_config.txt` | ✅ reprise/prouvée |
| Jeux | moteur DOOM natif (`doom_fps.rs`) + RetroArch (9 cores) | ✅ implémenté |
| Réseau/VPN | WireGuard/boringtun, switch CA/FR, mDNS/DLNA/upnp | ✅ implémenté |
| CI/CD | GitHub Actions verify (clippy/test/build multi-ABI/APK, release tag) | ✅ runs verts (smoke émulateur skip) |
| Mémoire/perf | gate PSS/dérive, mesure D-Pad, crossfade | ✅ mesures TV (PSS 95–130k contexte) |

## 3. État vérifié (preuves réelles, 2026-12-09)

- **CI** : run `48397579688` (8409fe4) vert — Clippy & Unit Tests + Build Multi-ABI APK success, smoke émulateur skip ; `e69f0d0` smoke API 34 vert.
- **Release** : 2.1.0/20100 installée sur TCL (15:21:05) ; `aapt` multi-ABI (v7a+arm64) ; debug `55361d07` vs release `6fd81e71` (clés différentes) ; backup tar vérifié avant uninstall.
- **PSS** : contexte propre (3 relevés) `95000 / 119031 / 103941` Ko vs debug 122728 / baseline 118124 ; ~130k avec apps tiers (contexte, pas fuite).
- **Cycles/switch** : 3 redémarrages stables (PIDs 6053/6237/6391), logcat propre ; SmartTube→Gaia tâche restaurée ; input ADB DPAD/OK (écrans identiques) / BACK (changement d'écran).
- **doomgeneric** : patch `docs/patches/doomgeneric-src.patch` (apply OK e257a09), vendor local `5a5040c` (5 fichiers/293 insertions).
- **Distribution** : `dist/app-release.apk` + `dist/SHA256SUMS` commités (SHA-256 `e79750ec…`) ; aucune GitHub Release v2.1.0 publiée à ce jour.

## 4. Couverture / lacunes / prochaines compétences à mobiliser

| Sujet | État | Compétence/action manquante |
|---|---|---|
| Matrice interactive sémantique (file browser/apps/installateur/permissions/thèmes) | partiel (ADB input, pas sémantique) | interaction manuelle TV ou automatisation niveau renderer (custom, sans vues uiautomator) |
| Gate `--strict` local | bloqué outillage (wrapper clang bash/NDK) | correction chemin clang PE/NDK (CI vert sur checkout propre) |
| doomgeneric | patch + vendor local prêt | push vendor + pointer superprojet (décision/remote propriétaire) |
| Distribution | `dist/` APK + SHA256 prêt | publier la Release GitHub v2.1.0 (aucune existante) |
| S2.1 « Continuer » / appairage réseau / 20 redémarrages | specs/à faire | spécification + implémentation + tests sur release |

## 5. Compétences du coordinateur / implémenteur (moi)

- **Exécution/vérification** : terminal bash/MSYS, adb (device TV), apksigner/aapt/keytool, cargo/rust, git (SSH push), GitHub API (runs/releases), Python (tarfile/PIL), tesseract (installé, OCR vide sur renderer custom).
- **Rigueur** : distinction « corrigé dans le code » vs « testé avec succès », preuves brutes (URL/run, sorties, dumpsys, logcat), documentation + commits/pushes, pas de fausse validation.
- **Limites** : vision bloquée (crédits), OCR inexploitable sur renderer custom, pas de token/gh pour créer une GitHub Release.

## 6. Synthèse

Compétences couvrant build, qualification, release et distribution de Gaia-OS TV. Lacunes principales : interaction sémantique du renderer custom, publication de la Release GitHub, push vendor doomgeneric, et gate `--strict` local (outillage). Le socle technique/CI/release est vérifié ; il reste l'interaction manuelle/renderer, la publication et les specs S2.1/appairage.
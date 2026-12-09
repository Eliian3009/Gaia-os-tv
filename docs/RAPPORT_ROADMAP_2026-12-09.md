# 📋 Rapport + Roadmap — GAIA-TV OS (9 décembre 2026)

> Document de synthèse. Aucun ✅ sans preuve. Statut TV : build debug 2.1.0 installé (multi-ABI), V2 (Dan Da Dan) lumineux ; release signée 2.1.0 produite. Fix CI `1e0cd33` (KVM fail-fast + dispatch manuel) commité/pushé ; ce doc est archivé en conséquence.

---

## 1. Rapport d'état

### 1.1 Versions / dépôt / TV

| Élément | État | Preuve |
|---|---|---|
| Dépôt | `main`, HEAD `1e0cd33` (2026-12-09, CI KVM fail-fast) | `git log` |
| Version buildée | **2.1.0** (versionCode 20100), debug (TV) + release signée | `app/build.gradle`, `dumpsys package` |
| Tags existants | `S1-stable`, `v1.0.0`, `v2.0.0`, `v2.1.0` | `git tag` |
| TV de référence | TCL Android 14, ARMv7, PowerVR SGX (GLES 3.2) | `README.md` |
| Build session | **BUILD SUCCESSFUL** — Rust release 21,9 s + Gradle 12 s | log `build_and_deploy.ps1` |
| APK installé | 2.1.0 debug, `lastUpdateTime=2026-12-09 14:32:19` | `dumpsys package` |

> ℹ️ État courant : multi-ABI (armeabi-v7a + arm64-v8a), version 2.1.0 (debug TV + release signée). Les mentions « ARMv7 seul / 0.1.0 / debug seulement » dans ce doc et le README sont historiques ou des exemples manuels ; l'état réel est multi-ABI 2.1.0.
| Tests workspace | 111/111 (46+18+12+31+4) — doc 29 nov | `README.md` / `RELEASE_NOTES.md` |
| Clippy | 0 erreur / 0 warning (doc 29 nov) | `README.md` |
| Warnings rustc (session) | 3 non bloquants (parenthèses, 2 fonctions mortes) | log Rust |

### 1.2 Travail de cette session (9 déc)

| Action | Résultat | Preuve |
|---|---|---|
| Rebuild + déploiement APK | BUILD SUCCESSFUL, installé, app lancée | script + `lastUpdateTime` |
| V2 (thème 2) | rendu **lumineux** (moy. 85,1 / 3,9 % noir / 16,9 % brillant) | capture analysée |
| KTX Mont Fuji | **52/52** dans `diurnal_fuji` **et** `diurnal`, md5 = repo (`assets/diurnal_ktx`) | `find` + `md5sum` |
| Thème 0 (Mont Fuji) | charge le dossier `diurnal`, rendu **lumineux** (moy. 127) | `/convar` + capture + logcat |
| Retour thème 2 | ⚠️ sombre **sans redémarrage** (moy. 25,9), lumineux **après restart** | observation + capture |
| HUD / stabilité | `GAIA-HUD-ETC2` chargés, aucun `AndroidRuntime`/`FATAL`/`panic` | logcat |

### 1.3 Écarts / risques

| # | Écart | Gravité | Impact | Route |
|---|---|---|---|---|
| 1 | Reload apres resume depuis SmartTube : **FIXÉ 9 déc** — `window.request_redraw()` ajoute dans `resumed()` (`suspended` detruisait la surface EGL) ; verifye meme PID 6759 : SmartTube bg+resume = 71.8 (avant 7.9), clean 0→2 toujours lumineux | ✅ fixé | deploye+verifie (PID 6759) ; commit/push | Louis |
| 2 | Version : **FIXÉ 9 déc** — `versionCode 20100` / `versionName 2.1.0` (aligné tag v2.1.0), vérifié via `dumpsys` | ✅ fixé | build affiche 2.1.0/20100, upgrade TV OK | Louis |
| 3 | Release signée : **FIXÉ 9 déc** — keystore hors dépôt, `app-release.apk` signé (apksigner v2 OK, SHA-256 6fd81e71…), 2.1.0/20100, 2 ABI | ✅ fixé | APK release signé produit/vérifié ; TV tourne debug (install release = uninstall, signature diff.) | Guye/Louis |
| 4 | ABI : **FIXÉ 9 déc** — build multi-ABI (armeabi-v7a + arm64-v8a) dans `build_and_deploy.ps1` ; APK contient les deux `libgaia.so`, TV v7a OK | ✅ fixé | APK 2 ABI, TV v7a bright | Louis |
| 5 | Sous-module `doomgeneric_src` **non initialisé** (`-` dans `submodule status`) + ` m` | 🟡 P2 | DOOM dépend des `.so` préemballés | Louis |
| 6 | Incohérence dossiers MontFuji : **patché working tree** (`modules_90.rs` → `diurnal`, aligne sur `bento_renderer.rs`) ; build/deploy inclus | 🟡 P1 → patché | un build cherche le bon dossier ; commit/push | Louis |
| 7 | 3 warnings rustc | 🟢 P3 | bruit de build | Louis |

*Note : le déploiement des KTX dans les deux dossiers a mitigé #6 sur la TV, mais l'incohérence de code reste.*

### 1.4 Validé / code / non fait

- ✅ **Validé TV (session)** : build/deploy, V2 lumineux, thème 0 lumineux, KTX 52/52, HUD ETC2, pas d'erreur fatale.
- 🟡 **Code appliqué, non prouvé** : reload thème (bug), release signée, arm64, alignement version.
- ⬜ **Non fait** : fix reload, release signée, multi-ABI, alignement version, nettoyage warnings.

---

## 2. Roadmap

### 🕰️ PASSÉ (validé)

- **S1-stable (29 nov)** : axes 1-5 — 20/20 cycles `force-stop`/`start`, `/api/health`, cross-fade, DOOM.WAD, D-Pad ~45 ms ; 9 cores RetroArch, 24 WADs, PSS ~112 Mo.
- **6-7 déc** : features s4-s15 (AirPlay, Cast, UPnP/DLNA, kiosk, local drop/EXIF, local rules, overscan/font, voice/intent, cast history, Save States/Gamepad P2, tuiles 204 px, etc.), CI (licences SDK, émulateur, clippy android-only), notes/release v1.0.0.
- **9 déc (session)** : rebuild/deploy debug, MontFuji 52/52 dans deux dossiers, vérif thèmes 0/2.

### 📍 PRÉSENT (sur la table)

| # | Tâche | Pourquoi | Effort | Preuve de clôture | Owner |
|---|---|---|---|---|---|
| P0 | Corriger le reload thème **0 → 2** (recharger KTX / éviter l'écran sombre) | bug observé, usage quotidien | 0,5-1 j | switch 0→2 → V2 lumineux **sans restart**, log BENTO nouveau | Louis |
| P1 | Aligner `versionName`/`versionCode` avec la tag de release — **fixé 2.1.0/20100** | éviter confusion/update | ✅ | `dumpsys` = 2.1.0/20100, upgrade TV OK | Louis |
| P1 | Produire un **APK release signé** + script — **fixé** (keystore hors dépôt, apksigner v2 OK) | distribution | ✅ | `app-release.apk` signé/vérifié, 2 ABI, 2.1.0 ; install TV = uninstall (signature diff.) | Guye/Louis |
| P1 | Corriger l'incohérence de dossiers MontFuji (`diurnal_fuji` vs `diurnal`) | un build ne cherche pas le bon dossier | 0,5 j | build + thème 0 charge le bon dossier, test | Louis |
| P2 | Build **multi-ABI** (arm64-v8a + v7a) — **fixé**, APK 2 ABI, TV v7a OK | compat | ✅ | APK contient les deux `libgaia.so`, TV v7a bright | Louis |
| P2 | Nettoyer les 3 warnings rustc / garder clippy 0 | qualité | 0,5 j | build 0 warning | Louis |

### 🚀 FUTUR (S2 — usage quotidien, depuis `docs/S2_ROADMAP_PRODUIT.md`)

| Tranche | Tâche | Bénéfice | Effort | Preuve |
|---|---|---|---|---|
| S2.1 | Persister `last_target` + tuile **« Continuer »** en tête | reprise en 1 appui | 1 j | après force-stop/start, « Continuer » relance la dernière cible | Louis + Joanne (placement) |
| S2.2 | Tampon 5 actions récentes (0 alloc/frame) | retour à une séance | 0,5 j | 5 entrées, ordre stable, 0 alloc/frame | Louis |
| S2.3 | Bascule circadienne auto (élévation solaire → nuit) | confort le soir | 1 j | `/api/convars` profil nuit après coucher (horloge simulée) | Louis |
| S2.4 | `is_app_installed` + repli propre avant lancement | éviter le clic mort | 0,5 j | cube grisé si absent, log `[MISS]` | Louis |
| S2.5 | Indicateur PSS/temp HUD via `u_sys_telemetry` | garde-fou santé TV | 0,5 j | valeur corrélée à `dumpsys meminfo`, 0 alloc/frame | Louis + Joanne |

### 🎯 Prochaines actions concrètes

1. **Louis** — reproduire/fixer le reload thème 0→2 (P0), avec test switch + capture.
2. **Guye** — keystore/release signing + aligner la version avec la tag (P1).
3. **Louis** — corriger l'incohérence de dossiers MontFuji + build multi-ABI (P1/P2).
4. **Joanne** — placement « Continuer » (S2.1) quand le moteur est prêt.
5. **Annie** — archiver ce rapport/roadmap dans `docs/` (le présent fichier peut servir de base).

### Notes

- TV laissée sur **V2 lumineux**, build **debug 0.1.0**, KTX Mont Fuji déployés dans les deux dossiers.
- Ce doc est archivé en commit (voir historique) ; il reflète l'état au 9 déc 2026.
- Le build est **debug** ; pour le quotidien/prod, une **release signée** est attendue.
- Le sous-module `doomgeneric_src` reste non initialisé ; le build actuel passe par les `.so` préemballés.

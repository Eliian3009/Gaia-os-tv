# 📋 PROTOCOLE_TV_2.1.0 — qualification reproductible (Gaia-OS TV)

> Brouillon pour revue (Annie/Louis). Cible : TV TCL, build **release 2.1.0/20100**, session du 2026-12-09.

## 1. Prérequis / état
- Build : release 2.1.0/20100, installée (`lastUpdateTime=2026-12-09 15:21:05`, sideload `installerPackageName=null`).
- Signature : `apksigner verify` v2, SHA-256 release `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0` ; debug `55361d079bf000a92eaad228d1d1546ba31129f94b961dd870ed8642a326fc43` → **clés différentes**.
- Sauvegarde : `/data/data/org.gaiatv.gaia` tar vérifié avant uninstall (6 entrées : `gaia_state.bin`, `gaia_phases.cfg`, etc.).
- Contexte PSS : SmartTube/Kodi tués (autres apps), TV/GAIA au premier plan, pas de screencap pendant la mesure.
- Outils : `adb`, `dumpsys`, `logcat` (tags `GAIA-SURFACE`/`BENTO-KTX`; filtres `FATAL|AndroidRuntime|GLSL|PAINEL|EGL|died`), `screencap`.

## 2. Protocole (étapes)
1. Backup vérifié (si réinstallation/release après clé différente) ; puis install/maj (même clé → `adb install -r` ; clé différente → backup + uninstall + install) ; vérifier `dumpsys` version/code/signature.
2. Démarrage : `am start -n org.gaiatv.gaia/.MainActivity`, attendre 8–12 s, vérifier PID / `mResumedActivity` / tâche visible.
3. Navigation D-Pad/tiles (thèmes, « Continuer », file browser, apps, installateur, permissions) — documenter via captures/UI. Note : le renderer est custom (OpenGL/Bento) ; `uiautomator` ne voit aucune vue native → utiliser manuel ou automatisation niveau renderer.
4. Transitions : thème, retour autre app (ex. SmartTube `SplashActivity` → Gaia), 20 redémarrages (`force-stop` + `launch`), vérifier pas d'écran noir/FATAL/ANR, PID stable, logcat propre.
5. PSS (contexte propre) : `force-stop` + launch, attendre 12 s, **3 relevés** `dumpsys meminfo <pkg> | grep 'TOTAL PSS'` ; baseline 118124, plafond 128000, build **release** (pas debug).
6. Captures : `screencap` avant/après chaque étape ; logcat filtrer ; noter PID/version.
7. Retrait permissions : seulement après tests réels (file browser, apps, installateur, ROM/médias/Store) ; matrice permission→fonction→test, sans régression.

## 3. Résultats actuels (2026-12-09, release)
- **Install** : 2.1.0/20100, 15:21:05, sideload ; cert release vs debug (clés différentes) ; backup tar vérifié avant uninstall.
- **Smoke/cycles** : 3 redémarrages stables (PIDs 6053/6237/6391), logcat sans FATAL/AndroidRuntime/GLSL/PAINEL/EGL/died ; SmartTube→Gaia : tâche restaurée, PID 6391 stable, logcat propre.
- **PSS contexte propre** (3 relevés) : **95000 / 119031 / 103941 Ko** ; chaud R2 ≈ baseline (+0,8 %) et < debug 122728. Le ~130k avec SmartTube/Kodi en mémoire est du contexte, pas une fuite Gaia.
- **CI** : run `48397579688` (8409fe4) vert — Clippy & Unit Tests success, Build Multi-ABI APK success, Smoke Emulator skipped ; `e69f0d0` smoke API 34 vert.
- **Limites** : `uiautomator` ne voit pas de vue native (renderer custom) → matrice interactive (file browser/apps/installateur/permissions) à faire via manuel/automatisation renderer ; inspection visuelle des captures bloquée (crédits vision), « pas d'écran noir » inféré processus/PID/PSS/logcat, pas vérifié visuellement.

## 4. Critères de sortie / prochaines étapes
- [ ] Matrice interactive complète (manuel ou automatisation renderer) : file browser, apps, installateur, permissions, thèmes, reprise.
- [ ] PSS formalisé en contexte propre (95000/119031/103941) — à versionner avec appareil/build.
- [ ] Gate `--strict` local (clang PE/NDK ; CI vert sur checkout propre) + décision `doomgeneric_src` (backup/worktree propre `f5c70da` prêts ; commit/vendor vs reset documenté).
- [ ] S2.1 « Continuer », appairage réseau, 20 redémarrages complets sur release.
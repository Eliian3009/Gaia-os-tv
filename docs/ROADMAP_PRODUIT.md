# 🗺️ Roadmap produit — GAIA-TV OS (29 novembre 2026)

## État des cinq axes demandés

| Axe | État | Preuve / détail |
|---|---|---|
| **1. Stabilité (panic policy)** | 🟡 **code appliqué, test TV reporté** | `catch_unwind` dans `android_main` + `panic="unwind"` (commit `0fb6d6c`) ; check ARM 0 erreur, build release RC=0, APK prêt. **Non déployé** : TV sur SmartTube. Test : 20 cycles, 0 panic non attrapé. |
| **2. Qualité du fond (cross-fade)** | 🟡 **correctif vérifié dans le code, contrôle visuel reporté** | Commit `781e0c1` (Gemini) : `smoothstep(0.47,0.53)` au lieu du fondu 50/50 permanent. Script `scripts/check_crossfade.sh` créé. Note : le « mélange » observé à 13h17 était le cross-fade normal entre phases, pas un ghosting. |
| **3. Observabilité** | 🟡 **code appliqué, test TV reporté** | `GET /api/health` ajouté au routeur `:8080` (commit `4ac0ddd`) : `pid`, `vmrss_kb`, `theme_code`, `theme`, `ktx_dir`. Check ARM 0 erreur. |
| **4. Contenu / RetroArch** | ⬜ **non fait** | Nécessite une session TV pour recenser les cores et valider les jeux du store (36 annoncés). Ne pas ajouter de ROM/package non vérifié (règle du projet). |
| **5. Performance perçue (D-Pad)** | ⬜ **non fait** | Nécessite une mesure de latence sur TV. Ne pas optimiser « au feeling ». |

## Pourquoi deux axes restent en attente
La TV est restée sur `org.smarttube.stable` pendant toute la session (choix de l'utilisateur, skill §40). Je ne déploie pas et je ne capture pas sans accord — interrompre la lecture serait une régression d'usage.

## Prochain déclenchement
Quand GAIA est au premier plan :
1. `bash scripts/verify_local.sh` → check + gate mémoire + git propre.
2. Déployer l'APK courant (contient axes 1 et 3) puis 20 cycles `am force-stop` + `am start`.
3. `curl http://192.168.2.16:8080/api/health` → vérifier le JSON.
4. `bash scripts/check_crossfade.sh` → comparer deux captures.
5. Alors seulement : axes 4 et 5, avec mesures.

> Aucun ✅ sans sortie de commande. Le code des axes 1 et 3 est compilé mais pas encore prouvé sur TV.

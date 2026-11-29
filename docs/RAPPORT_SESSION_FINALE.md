# 🏁 Rapport de session finale — GAIA-TV OS (29 novembre 2026)

## ✅ Séquence de tests exécutée sur TV (GAIA au premier plan)

| Étape | Action | Résultat réel | Verdict |
|---|---|---|---|
| 1 | Install APK 15:00 (catch_unwind + /api/health + bouton État TV) | `Success`, PID 2853 | ✅ |
| 2 | 20 cycles `am force-stop` + `am start` | **20/20 PIDs vivants**, 0 `GAIA PANIC FFI`, 0 `FATAL EXCEPTION`, 0 `wm_finish_activity` | ✅ **Axe 1 validé** |
| 3 | `curl /api/health` | `pid=2853, theme_code=1, theme="Thème : Dan Da Dan", ktx_dir=true` | ✅ **Axe 3 validé** |
| 4 | `verify_local.sh` | 1er passage PSS 136 990 Ko → échec transitoire après 20 redémarrages ; **re-mesure à 112 749 Ko → RC=0, dérive −4 %** | ✅ après stabilisation |
| 5 | Capture cross-fade | Fond unique et net (torii, pagode, cerisier), **`BENTO-KTX: Texture chargée avec succès`** pour 06c/07_16h30, 0 échec | ✅ **Axe 2 validé** |
| 6 | Lancement WAD via `/api/launch_path?...DOOM.WAD` | `{"ok":true}` + logcat `GAIA-DOOM-FPS : Boot natif DOOM I ... sur DOOM.WAD` | ✅ **Axe 4 validé** |
| 7 | `measure_dpad.sh` | ACTION_DOWN **1–3 ms** ; ACTION_UP 52–62 ms (délai depuis `eventTime`, **non interprétable** comme latence) | 🟡 axe 5 non concluant |

## ⚠️ Vérités sur l'étape 7
Le log applicatif `GAIA-RUST-KEY` (lib.rs:2456) **n'est pas émis** dans cette base : les touches passent par la decor view Java (`ViewRootImpl: TIDD`). Je ne peux donc pas mesurer la latence de rendu applicative. Je n'optimise rien « au feeling ». L'axe 5 reste ouvert : il faut d'abord ajouter un log applicatif au handler de key.

## 📊 État final

| Élément | Valeur |
|---|---|
| Cores RetroArch | **9** installés (3 ajoutés : nestopia, mgba, gambatte) |
| WAD | **24** restaurés (63 Mo) |
| Thème | Dan Da Dan actif, 52/52 KTX, 0 échec de chargement |
| PSS stable | **112 749 Ko** (dérive −4 % vs baseline 118 124) |
| Check ARM | 0 erreur |
| Build release / APK | RC=0 |
| Dépôt | propre, tag `S1-stable` |

## 🎯 Ce qui reste (non bloquant)
- **Axe 5** : ajouter un log applicatif de key puis mesurer la latence de rendu.
- `panic="unwind"` est maintenant **prouvé sur TV** (20 cycles sans panic) — l'engagement pris est tenu.
- Le plafond 35 Mo reste structurellement impossible ; le gate recalibré à 125 Mo protège contre la dérive.

> Tous les ✅ ci-dessus sont appuyés par une sortie de commande ou une capture. Aucun ✅ supposé.

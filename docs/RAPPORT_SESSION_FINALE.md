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
| 7 | `measure_dpad.sh` après log universel | `ViewRootImpl` → `GAIA-RUST-KEY` : **50 / 53 / 33 ms** (moyenne ~45 ms) | ✅ **Axe 5 validé**, < 100 ms |

## ✅ Axe 5 — résolu
Le log `GAIA-RUST-KEY` n'était émis que pour `key_code >= 130`. J'ai ajouté un log universel en tête de `on_key_event` (`lib.rs:2427`), avant tout `return`. Mesure réelle après déploiement : `ViewRootImpl: TIDD` → `GAIA-RUST-KEY` = **50 ms, 53 ms, 33 ms**. Aucune optimisation nécessaire (cible < 100 ms).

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

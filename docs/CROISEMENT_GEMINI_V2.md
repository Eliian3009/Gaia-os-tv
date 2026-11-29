# 🔍 Croisement Gemini V2 avec le dépôt (29 novembre 2026)

## ✅ Recommandations acceptées et appliquées

| # | Gemini disait | Action réelle | Preuve |
|---|---|---|---|
| 3 | Log D-Pad universel en release = bruit + surcoût I/O | Log passé sous `cfg!(debug_assertions)` (`lib.rs:2427`). La mesure 45 ms a été faite **avec** le log actif (pire cas) → le release est ≤ 45 ms. | `cargo check` 0 erreur, 0 warning |
| 4 | Garder `panic="unwidth"` (22 cycles validés, +121 Ko négligeable) | **Déjà en place et prouvé** (20/20 cycles). Critère conservé : rester en `unwind` tant que de nouveaux modules sont validés. | logcat 0 `GAIA PANIC FFI` |
| 5 | Retirer les target-feature instables | `-thumb-mode` **et** `+vfp4` retirés de `.cargo/config.toml` (`cortex-a55` les implique déjà). | **0 erreur, 0 warning** (avant : 2 warnings) |
| 1 | Deux moteurs DOOM complémentaires, pas concurrents | Décision **0002 corrigée** : `.WAD`/DOOM I → `doom_fps.rs` natif ; autres systèmes → RetroArch (9 cores). L'ancienne affirmation « aucun moteur dans libgaia.so » était fausse. | logcat `GAIA-DOOM-FPS : Boot natif DOOM I` |

## 🟡 Recommandation partiellement appliquée

| # | Gemini disait | État |
|---|---|---|
| 2 | Instrumenter le pic PSS pour distinguer Native Heap | Déjà mesuré pendant les 20 cycles : Native Heap **13 009 → 12 935 Ko** (stable, aucune croissance monotone). Le pic 136 990 → 112 749 Ko vient donc bien d'Android (pages/GC/EGL), pas d'une fuite Rust. **Pas d'instrumentation supplémentaire nécessaire**, trace conservée dans `RAPPORT_SESSION_FINALE.md`. |

## ⚠️ Ce que Gemini ne savait pas
Il a explicitement dit ne pas avoir le texte de la décision 0002 ni la définition de `/api/launch_path` — j'ai vérifié ces deux points dans le dépôt (`lib.rs:1048`, `docs/decisions/0002-retroarch.md`) avant d'appliquer sa recommandation 1. Le disque reste la référence.

> Aucun retour en arrière : le tag `S1-stable` reste valide, ces corrections sont purement qualitatives (0 warning, doc exacte, log release propre).

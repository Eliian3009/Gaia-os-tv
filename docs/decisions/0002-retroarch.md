# Décision 0002 — Moteur de jeu rétro (RetroArch)

Date : 29 novembre 2026 · Décideur : La Bosse (option B) · Statut : **en vigueur**

## Contexte
La décision 0001 (DOOM natif via le pont C `doom1993`) est devenue caduque : Gemini a refait la TV, installé `com.retroarch.ra32`, et la nouvelle base utilise RetroArch + cores avec un catalogue de jeux dans le store (`modules_90.rs`).

## Décision
- Le moteur de jeu de GAIA-TV est **RetroArch externe**, lancé via le pont Android existant (`MainActivity.launchAndroidTvApp` / `queryIntentActivities`).
- Les chemins de lancement WAD/ROM passent par le serveur `:8080` (`/api/launch_path` → IPC `ROM_PATH:` → sélection core).
- Le pont C `doom1993` est **archivé** dans `backups/orphan_modules_20261129/` : il n'est pas déclaré dans `lib.rs` et son API (`dg_init_campaign`) ne correspondait pas au `.so` réel (`dg_start_campaign`).

## Conséquences
- Aucun moteur de jeu dans `libgaia.so` : la taille du binaire et le PSS restent ceux de l'UI seule.
- Le catalogue de jeux est géré par le store, pas par le code Rust.
- `docs/decisions/0001-doom-lancement.md` est conservé **à titre historique** uniquement.

## Preuve
`pm list packages -3` sur la TV → `com.retroarch.ra32` présent · `README.md` → architecture JAVA « HDMI · AudioManager · RetroArch · APK/WAD DL » · `modules_90.rs` → catalogue et lancement RetroArch.

> Toute nouvelle décision de moteur de jeu doit être archivée ici avant d'être appliquée (règle d'Annie).

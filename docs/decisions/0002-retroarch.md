# Décision 0002 — Moteur de jeu rétro (RetroArch)

Date : 29 novembre 2026 · Décideur : La Bosse (option B) · Statut : **en vigueur**

## Contexte
La décision 0001 (DOOM natif via le pont C `doom1993`) est devenue caduque : Gemini a refait la TV, installé `com.retroarch.ra32`, et la nouvelle base utilise RetroArch + cores avec un catalogue de jeux dans le store (`modules_90.rs`).

## Décision
- **Deux voies complémentaires, verifyiees sur TV le 29/11** (correction de cette decision apres croisement Gemini V2) :
  - `.WAD` / DOOM I → **moteur natif `doom_fps.rs`** dans `libgaia.so` (`/api/launch_path` → log `GAIA-DOOM-FPS : Boot natif DOOM I`). Zero dependance externe, controle immediate.
  - Autres systemes (PS1, SNES, Genesis, Arcade, DOS, NES/GBA/GB) → **RetroArch externe** (`com.retroarch.ra32`, 9 cores installes), via `MainActivity.launchAndroidTvApp` / `queryIntentActivities`.
- Ne pas dupliquer deux chemins concurrents pour le meme `.WAD` : la voie native reste la seule pour DOOM I.
- L'affirmation initiale « Aucun moteur de jeu dans `libgaia.so` » etait **fausse** : `doom_fps` est declare et actif.
- Le pont C `doom1993` est **archivé** dans `backups/orphan_modules_20261129/` : il n'est pas déclaré dans `lib.rs` et son API (`dg_init_campaign`) ne correspondait pas au `.so` réel (`dg_start_campaign`).

## Conséquences
- Aucun moteur de jeu dans `libgaia.so` : la taille du binaire et le PSS restent ceux de l'UI seule.
- Le catalogue de jeux est géré par le store, pas par le code Rust.
- `docs/decisions/0001-doom-lancement.md` est conservé **à titre historique** uniquement.

## Preuve
`pm list packages -3` sur la TV → `com.retroarch.ra32` présent · `README.md` → architecture JAVA « HDMI · AudioManager · RetroArch · APK/WAD DL » · `modules_90.rs` → catalogue et lancement RetroArch.

> Toute nouvelle décision de moteur de jeu doit être archivée ici avant d'être appliquée (règle d'Annie).

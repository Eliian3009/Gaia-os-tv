# 🏷️ Release v1.0.0 — GAIA-TV OS

**Profil :** environnement TV natif (Rust + OpenGL ES + Android JNI) pour Google TV / Android TV.
**Cible testée :** TCL Smart TV, Android 14 (`G10-user 14 UTT2.250416.001`), `rtd6748`, ARMv7, PowerVR SGX (GLES 3.2).

---

## ✅ Ce qui est inclus dans v1.0.0

### Moteur & rendu
- Cœur **Rust natif**, 4 crates (`gaia-core`, `gaia-audio`, `gaia-retro`, `gaia-companion`), **68 modules** dans `lib.rs`.
- Fond Bento 1080p, **52 phases diurnes** (13 horaires × 4 variantes), thèmes **Mont Fuji** et **Dan Da Dan**.
- Moteur **DOOM natif** (`doom_fps`) : `.WAD` lancés sans dépendance externe.
- **RetroArch** (9 cores) pour les autres systèmes (PS1, SNES, Genesis, Arcade, DOS, NES, GBA, GB).

### Fonctionnalités usage quotidien
- **Reprise en un clic** : dernière cible persistée, `GET /resume`.
- **Choix de la ville** pour la météo et le courriel affiché : Québec, Paris, Montréal, Lyon, Londres, Tokyo, New York.
- **Calendrier** (source `calendar_live.txt`) et **météo** en direct (Open-Meteo, 3 jours + qualité de l'air).
- **Veille Washi Sumi-e** avec tableau de 45 nouvelles (6 continents).
- **Planétarium J2000**, globe terrestre, cycle solaire saisonnier (Québec).
- **Télécommande web `:8080`** : D-Pad, volume, HDMI, cast, toolbox, Open Store, 90 modules.

### Stabilité & vérification
- `cargo check --target armv7-linux-androideabi --lib` : **0 erreur / 0 warning**.
- `cargo test --workspace` : **111/111 passés** (46 + 18 + 12 + 31 + 4).
- PSS stable **~112 Mo** (gate recalibré 125 Mo).
- 20/20 cycles `force-stop`/`am start` sans `GAIA PANIC FFI`.

---

## 📋 Contenu du dépôt

| Élément | Détail |
|---|---|
| Code | crates + `src/` (modules), `app/` (Android), `assets/` (KTX 4K, 52 phases × 2 thèmes) |
| Docs | `README.md`, `docs/MODULES.md`, `docs/decisions/` |
| Screenshots | 4 captures clés dans `docs/screenshots/` |
| Archive | `_archive/` — **non versionnée** (captures de travail) |

---

## ⚠️ Ce qui n'est PAS inclus

- **WAD commerciaux** (`DOOM.WAD`, `DOOM2.WAD`, `PLUTONIA`, `TNT`) : propriétaires, usage personnel strict, **non commités** (`wads/` ignoré).
- **APK signé** : cette release ne contient pas de binaire. L'APK de test est un **debug** ; une APK release signée devra être produite avec un keystore avant distribution.
- **Stockage perso** : `city_config.txt` et `gaia_state.bin` sont générés localement, non versionnés.

---

## 🔧 Prérequis pour reconstruire

```bash
cargo check --target armv7-linux-androideabi --lib
cargo build --release --target armv7-linux-androideabi --lib
cp target/armv7-linux-androideabi/release/libgaia.so app/src/main/jniLibs/armeabi-v7a/
gradle.bat assembleDebug --no-daemon
```

Déploiement TV : `adb install -r app-debug.apk` (télécommande `:8080` sur le même réseau).

---

## 🧠 Limites connues

- Le cycle solaire (`day_cycle.rs`), les éphémérides et le J2000 restent calibrés **Québec** ; le changement de ville ne les modifie pas encore.
- La capture TV de référence (`current_tv.png`) et le thème affiché doivent être vérifiés : `gaia_theme=1` annonce « Dan Da Dan » mais le rendu vu peut différer.
- Le sous-module `doomgeneric_src` n'est **pas initialisé** dans le clone ; il ne fait pas partie de ce commit.

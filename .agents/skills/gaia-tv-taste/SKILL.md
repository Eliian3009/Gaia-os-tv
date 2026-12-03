---
name: gaia-tv-taste
description: Direction artistique et garde-fous techniques pour GAIA-TV OS (Rust natif, OpenGL ES 3.0/3.2 PowerVR BXE-4-32, Android TV ARMv7 sur TV TCL).
---

# GAIA-TV OS — Taste & Engineering Skill

## 1. Cible matérielle et dépôt actif
- **Dépôt actif :** `C:\GAIA-TV\gaia-native`
- **Package Android :** `org.gaiatv.gaia` (`libgaia.so`, activité `.MainActivity`)
- **TV de test ADB :** `192.168.2.16:5555`
- **SoC / GPU :** Realtek RTD2875P, ARMv7 (`armeabi-v7a`, API 26), GPU PowerVR BXE-4-32
- Ne pas mélanger avec l'ancien package `com.alienware.jarvistv` (`libgaia_tv.so`).

## 2. Direction artistique TV (10-foot UI inspirée de taste-skill)
- **Lisibilité salon (3 m) :** hiérarchie calme, titres nets, zéro texte décoratif superflu.
- **Marges de sécurité TV :** utiliser `TASTE_TV_DEFAULT` (`outer_margin_x: 0.04`, `outer_margin_y: 0.05`) dans `src/taste_tv.rs`.
- **Focus D-Pad / Manette :** retour visuel discret et immédiat (`focus_lift_px: 6.0`, `focus_scale_delta: 0.025`), sans rebond excessif ni surcharge lumineuse.
- **Verre dépoli et fond vivant :** limiter `max_glass_tint_alpha` à `0.28` et conserver le flou Kawase 1/4 résolution (`480x270`, ~1 Mo VRAM) pour garder le paysage 6 phases lisible.
- **Navigation sans blocage :** appeler systématiquement `reset_all()` sur `B` / `Retour`, changement de vue ou déconnexion manette.

## 3. Garde-fous stricts Rust & GLSL (PowerVR)
- **Budget RAM :** viser moins de 35 Mo de PSS en veille/accueil.
- **Zéro allocation par frame :** interdire `Vec::new`, `String::from`, `format!` et toute allocation dynamique dans la boucle de rendu 60 FPS (`src/renderer.rs`, `src/lib.rs`) et dans le thread audio (`src/audio.rs`). Utiliser des buffers fixes (`FixedCalStr`, tableaux statiques).
- **Shaders GLSL ES 3.0/3.2 :** interdire `discard` dans les fragment shaders pour préserver le HSR (Hidden Surface Removal) du GPU PowerVR BXE-4-32.
- **Pipeline 5 passes :** respecter l'ordre Passe 1 (scène 1/4 res) -> Passe 2 (flou Kawase) -> Passe 3 (paysage 1080p) -> Passe 4 (cartes verre + icônes `GL_BLEND`) -> Passe 5 (`FontRenderer`, 0 alloc).

## 4. Règles de compilation et validation
- Toujours vérifier la bibliothèque Android avec `--lib` pour ne pas déclencher le binaire PC Windows `gaia-pc` :
  `cargo check --target armv7-linux-androideabi --lib`
- Compilation release ARMv7 :
  `cargo ndk -t armeabi-v7a -P 26 -o "app\src\main\jniLibs" build --release --lib`
- Assemblage APK :
  `C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat assembleDebug --no-daemon`
- Validation obligatoire sur la TV après déploiement :
  1. `pidof org.gaiatv.gaia` retourne un PID actif.
  2. `dumpsys meminfo org.gaiatv.gaia` contrôlé (`TOTAL PSS` / `Native Heap`).
  3. `logcat -d` ne contient aucune erreur `panic`, `GLSL`, `FATAL` ou `UnsatisfiedLinkError`.
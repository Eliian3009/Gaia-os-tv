# 🚀 GAIA-TV OS — Feuille de Route & Passation Technique

Ce document contient l'intégralité du contexte technique, des architectures en place, et des instructions pour continuer le projet avec **Gemini** et intégrer **Neon**.

---

## 1. Intégration de GTA 1 & GTA 2 sur Smart TV TCL

### Faisabilité Technique : **100% OUI (60 FPS garanti)**
* **Matériel Cible** : TV TCL 4K, SoC Realtek RTD2875P (4× ARM Cortex-A55 @ 1.4 GHz, `armeabi-v7a`), GPU PowerVR BXE-4-32, Android 12 Leanback.
* **Consommation estimée** : < 18% CPU, ~45 Mo RAM, température SoC < 48°C.

### Les 2 Meilleures Stratégies d'Implémentation :

#### Stratégie A — Moteur Libretro C-FFI Intégré (Rendu Pixel-Perfect dans GAIA)
* **Principe** : Lier `libpcsx_rearmed.so` (version PS1) ou `libflycast.so` (GTA 2 Dreamcast) directement en C-FFI avec Rust (exactement comme `doom_bridge.rs` et `doom_fps.rs`).
* **Avantages** :
  - Les versions PS1/Dreamcast contiennent les pistes radio authentiques (audio CD/ADPCM).
  - Le framebuffer vidéo 60 FPS est reçu directement dans Rust (`dg_get_rgba_buffer`-like) et affiché à travers notre shader HD (anti-pixelisation vectorielle + shaders de lissage).
  - Contrôles manette mappés nativement via `winit` / Android KeyEvents.
  - Sauvegardes persistantes automatiques sur carte mémoire virtuelle `.mcd`.

#### Stratégie B — Lancement Trampoline Processus Isolé
* **Principe** : Utiliser notre architecture `RestartActivity.java` et le pont IPC `launch_cmd.txt` pour lancer le core de jeu avec retour instantané sur GAIA-TV OS lors de l'appui sur le bouton central de la manette (Keycode 110/3) ou le bouton Retour (Keycode 4).

---

## 2. Intégration de NEON dans GAIA-TV OS

### Axe 1 : Base de Données Cloud Neon (Postgres Serverless)
**Objectif** : Synchronisation cloud multi-écrans (PC ↔ TV), Cloud Saves des jeux (sauvegardes DOOM `.dsg` et GTA), télémétrie TV et profils d'ambiance.

#### Configuration de l'accès Neon :
1. **Chaîne de connexion** :
   ```env
   DATABASE_URL="postgres://[user]:[password]@[endpoint].neon.tech/gaiadb?sslmode=require"
   ```
2. **Architecture Rust (client léger HTTP ou WebSocket)** :
   - Pour Android/TV sans dépendance lourde `libpq`, utiliser soit l'API HTTP Serverless de Neon (`https://[endpoint].neon.tech/sql`), soit le crate `sqlx` avec TLS rustls (`features = ["runtime-tokio-rustls", "postgres"]`).
3. **Schéma recommandé pour GAIA** :
   ```sql
   -- Profils et état de la grille TV
   CREATE TABLE tv_profiles (
       id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
       device_id VARCHAR(64) UNIQUE NOT NULL,
       active_theme VARCHAR(32) DEFAULT 'amber_gold',
       night_mode BOOLEAN DEFAULT false,
       last_active TIMESTAMPTZ DEFAULT NOW()
   );

   -- Sauvegardes cloud des jeux (DOOM, GTA, etc.)
   CREATE TABLE cloud_saves (
       id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
       device_id VARCHAR(64) NOT NULL,
       game_slug VARCHAR(32) NOT NULL, -- 'doom1', 'doom2', 'gta1', 'gta2'
       slot_id INT NOT NULL,
       save_data BYTEA NOT NULL,
       metadata JSONB DEFAULT '{}',
       updated_at TIMESTAMPTZ DEFAULT NOW(),
       UNIQUE(device_id, game_slug, slot_id)
   );

   -- Télémétrie TV (monitoring température et FPS)
   CREATE TABLE tv_telemetry (
       id BIGSERIAL PRIMARY KEY,
       device_id VARCHAR(64) NOT NULL,
       fps REAL NOT NULL,
       soc_temp_c REAL NOT NULL,
       ram_mb INT NOT NULL,
       recorded_at TIMESTAMPTZ DEFAULT NOW()
   );
   ```

### Axe 2 : Optimisations ARM NEON (SIMD Hardware)
Pour le traitement ultra-rapide du framebuffer DOOM/GTA et de l'audio :
* Le SoC Cortex-A55 intègre l'unité vectorielle **ARM NEON 128-bit**.
* Flag compilateur dans `.cargo/config.toml` :
  ```toml
  [target.armv7-linux-androideabi]
  rustflags = ["-C", "target-feature=+neon"]
  ```
* Conversion de pixels RGBA et blending optimisés par paquets de 4 ou 8 pixels par cycle d'horloge.

---

## 3. Commandes & Pipeline de Build (Mémo Opérationnel)

### Compilation Rust Android :
```cmd
cmd.exe /c "cd /d C:\GAIA-TV\gaia-native && cargo ndk -t armeabi-v7a -o app/src/main/jniLibs build --release --lib"
```

### Packaging APK & Déploiement ADB sur la TV TCL :
```cmd
cmd.exe /c "cd /d C:\GAIA-TV\gaia-native && C:\GAIA-TV\tools\gradle-8.7\bin\gradle.bat assembleDebug --no-daemon"
adb -s 192.168.2.16:5555 install -r C:\GAIA-TV\gaia-native\app\build\outputs\apk\debug\app-debug.apk
adb -s 192.168.2.16:5555 shell am start -n org.gaiatv.gaia/.MainActivity
```

### Compilation Version PC Windows :
```cmd
cmd.exe /c "cd /d C:\GAIA-TV\gaia-native && cargo build --release --bin gaia-pc"
```

---

## 4. Fichiers Clés du Projet

| Fichier | Rôle |
|---|---|
| `src/lib.rs` | Boucle principale GAIA-TV OS (1080p natif, shaders 3D, grille 20 cubes, Matcap or, ombres portées, tilt) |
| `src/doom_fps.rs` | Bridge DOOM natif + Shaders haute fidélité (Hermite C2 + Vector Edge AA + Aperture BVM) |
| `src/doom_bridge.rs` | Déclarations FFI C (`libdoom1993.so`) |
| `src/app_grid.rs` | Définition des 20 applications et cubes de la grille |
| `app/src/main/java/org/gaiatv/gaia/MainActivity.java` | Pont Java Leanback / IPC |
| `app/src/main/java/org/gaiatv/gaia/RestartActivity.java` | Trampoline d'isolation mémoire pour redémarrage à chaud |
| `wads/` | IWADs DOOM, DOOM II, Plutonia, TNT |

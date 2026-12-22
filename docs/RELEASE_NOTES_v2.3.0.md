# Gaia-OS TV 2.3.0

Version : **`2.3.0`** (`versionCode=20300`)  
Tag Git : **`v2.3.0`** (`1b3da5a`)  
Cible matérielle validée : TCL Smart TV Android 14 (`rtd6748`, `armeabi-v7a`, PowerVR SGX GLES 3.2) — APK universel multi-ABI (`arm64-v8a` + `armeabi-v7a`).

## Nouveautés principales

- **Xbox Game Pass / Cloud Gaming** : client natif plein écran matériel (`CloudGamingActivity`, `xbox.com/play`, profil desktop, WebRTC/DRM, cookies tiers, garde double-Retour), tuile dédiée en tête du Hub Jeux TV, installation 1-clic de **Better xCloud** via l'Open Store, bouton WebRemote `:8080` (`/api/cloud/gamepass`) et intent vocal/texte (`game pass`, `xcloud`, `xbox`, `cloud gaming`).
- **Moteur maison GAIA-GZDoom (étapes 1–3)** : audio SFX DMX 8 voix (`DS*`), gestionnaire de mods `PWAD` / `PK3` / `DEH` avec détection `ZSCRIPT` / `UDMF` / `ACS` et routage externe, shaders post-FX (Modern PBR+Bloom, Pixel-Sharp, CRT PowerVR, viseurs), renderer 3D OpenGL ES 3.0 natif (`wad_map.rs` + `doom_3d.rs`), API `/api/doom/*` et panneau WebRemote.
- **Lots 14–20** : vérification OTA, bundle de diagnostic sans PII, loudness R128, sous-titres SRT/VTT, AirPlay 2 TLV8/RAOP ALAC, rewind/netplay, theme packs, HA/RTSP, mesh sync, sandbox plugins, accessibilité AAA, vault backup, `/studio` et fuzzing `parser_fuzz` (12 000 entrées).
- **Sécurité & durcissement** : R8 minify + resource shrink, routeur HTTP typé avec séparation des méthodes et protection CORS/Origin, politique `cargo-deny`.

## Vérification de `app-release.apk`

| Champ | Valeur vérifiée |
|---|---|
| Fichier | `dist/app-release.apk` |
| Taille | `12 268 939` octets |
| Paquet / Version | `org.gaiatv.gaia` — `versionName='2.3.0'` (`versionCode='20300'`) |
| ABIs embarquées | `arm64-v8a`, `armeabi-v7a` |
| SHA-256 (APK) | `ffefa660e7b589b8515eb6a6d132587973913d119489c32328e40cb155576400` |
| Certificat signature (SHA-256) | `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0` |

> Note : cet APK qualifié (voir `docs/PROTOCOLE_TV_2.3.0.md`) remplace le build précédent `93dca60e...` (`12 252 251` octets) avec les correctifs D-Pad 3D/Freedoom1, `/nav/doom1`, Libretro `RetroRunner` + rewind et overlay sous-titres live.

## Vérifier l'intégrité après téléchargement

Linux / macOS / Git Bash :
```bash
sha256sum app-release.apk
# Attendu : ffefa660e7b589b8515eb6a6d132587973913d119489c32328e40cb155576400
```

PowerShell :
```powershell
Get-FileHash .\app-release.apk -Algorithm SHA256
# Attendu : FFEFA660E7B589B8515EB6A6D132587973913D119489C32328E40CB155576400
```

## Installation via ADB

```bash
adb connect <IP_DE_LA_TV>:5555
adb install -r app-release.apk
```

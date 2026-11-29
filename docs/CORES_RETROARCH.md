# 🎮 Cores RetroArch installés (29 novembre 2026)

## Source officielle
`https://buildbot.libretro.com/nightly/android/latest/armeabi-v7a/` — HTTP 200 vérifié. Le code référence déjà `buildbot.libretro.com` pour l'APK (`lib.rs:1001`).

## Cores ajoutés (manquants dans `MainActivity.java:1106-1108`)

| Core | Taille | SHA-256 |
|---|---:|---|
| `nestopia_libretro_android.so` | 3 093 004 | `d559ef9aa6742c00dffe7004a1473e643f066044824d2bd66327bbe89f9e355f` |
| `mgba_libretro_android.so` | 1 585 500 | `a976a807a7bd79a7dabbc42cfc02620fca17ec7011e887730e9d768689a4d651` |
| `gambatte_libretro_android.so` | 1 740 492 | `3af3d9656a8c28960912e57ea09f3b3f8ffdbbde4a445b82795dcafc421f4f18` |

Vérification : en-tête ELF `7f454c46 01010100` = ELF 32-bit little-endian ARM ✅. Coresnightly du 29/11/2026.

## État TV après installation
`ls /sdcard/RetroArch/cores/*.so | wc -l` → **9** :
dosbox_pure, fbneo, gambatte, genesis_plus_gx, mgba, nestopia, pcsx_rearmed, prboom, snes9x2010.

`MainActivity.java:1106-1108` référence `.nes` → nestopia, `.gba` → mgba, `.gb/.gbc` → gambatte : ces trois lancements ne sont plus des échecs silencieux.

## Non traité
Les **WAD restent absents** de la TV (`files/` ne contient que `diurnal_dandadan/`). Le store propose des jeux qui ne peuvent pas se lancer. Décision à prendre : restaurer les WAD ou retirer les entrées concernées.

> Les `.so` ne sont pas committés (binaires). Cette note est la trace d'installation.

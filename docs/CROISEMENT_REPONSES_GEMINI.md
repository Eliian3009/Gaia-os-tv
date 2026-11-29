# 🔍 Croisement des réponses Gemini avec le disque et la TV (29 novembre 2026)

Règle appliquée : une affirmation de Gemini n'est acceptée que si une commande la confirme.

## ✅ Confirmé

| Sujet | Réponse Gemini | Vérification |
|---|---|---|
| `panic="abort"` volontaire (taille .so) | oui | **+121 624 octets (+2,1 %)** avec `unwind` : 5 839 556 → 5 961 180 B. Impact modéré, comme annoncé. |
| `catch_unwind` non testé chez Gemini | oui | Mon wrapper ne relance pas l'EventLoop après panic ✅ (condition de sécurité respectée). |
| KTX jamais poussés par un script de deploy | oui | Aucun script ne les inclut ; j'ai dû le faire manuellement. |
| `/api/health` pas réservé | oui | ~50 routes extraites de `lib.rs`, aucune collision. |
| Météo Open-Meteo sans clé | à vérifier | `live_weather.rs` : `api.open-meteo.com`, lat 46.8139 / lon −71.2080, **aucune clé** ✅. |
| Gate 125 Mo cohérent | oui | PSS stable 118 124 Ko ; Gemini annonce jusqu'à 143,3 Mo au premier plan (état différent). |
| CI cible ARMv7 conservée | oui | `verify.yml` utilise `armv7-linux-androideabi`. |

## ❌ Écarts trouvés

| Sujet | Gemini disait | Réel vérifié |
|---|---|---|
| **WADs sur la TV** | 862 Mo dans `files/wads/` | **Aucun fichier `.wad`** (`find` vide, `files/` ne contient que `diurnal_dandadan/`). Les WAD ont été perdus lors de la réinstallation. Le store propose des jeux qui ne peuvent pas se lancer. |
| **Cores RetroArch** | 4 cores (pcsx, snes9x, genesis, fbneo) | **6 cores installés** : dosbox_pure, fbneo, genesis_plus_gx, pcsx_rearmed, **prboom**, snes9x2010. |
| **Créneaux diurnes** | tranches de 30 min, 13 phares | **`DIURNAL_PHASES: [DiurnalSlot; 52]`** (13 horaires × 4 variantes). Espacement 0,375 à 1,5 h. Calcul : `hermite` puis `smoothstep(0.47,0.53)`. |
| **Ghosting à 13h17** | possible si créneau décalé | Phase 05b à 13h08, suivante 13h38 → t≈0,30 à 13h17 → `smoothstep` = 0. **Le mélange vu n'était donc PAS le cross-fade attendu.** Je corrige mon interprétation précédente : observation non expliquée, à re-capturer après le commit `781e0c1`. |

## 🧨 Découverte supplémentaire (axe 4)
`MainActivity.java:1106-1108` référence trois cores **absents de la TV** :
- `nestopia_libretro_android.so` (.nes)
- `mgba_libretro_android.so` (.gba)
- `gambatte_libretro_android.so` (.gb/.gbc)

Un lancement de ROM NES/GBA/GB échouera silencieusement. Correction possible : soit installer les cores, soit retirer ces extensions du sélecteur. **À trancher avant d'enrichir le store.**

## ✅ Actions déjà appliquées pendant le croisement
- Nettoyage de `/data/local/tmp/dandadan/` sur la TV (52 → 0 fichiers), comme recommandé.
- Aucune autre modification du dépôt.

> Les réponses de Gemini étaient utiles mais contenaient deux affirmations fausses (WADs, nombre de cores) et une imprécision (créneaux). Le disque et la TV restent la référence.

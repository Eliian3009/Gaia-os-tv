# 💿 WAD restaurés sur la TV (29 novembre 2026)

## Avant / après

| | Avant | Après |
|---|---:|---:|
| Fichiers `.wad` sur la TV | **0** | **24** ✅ |
| Taille `files/wads/` | absente | **63 Mo** |
| `DOOM.WAD` | absent | 12 408 292 B ✅ |
| `DOOM2.WAD` | absent | 14 604 584 B ✅ |
| `PLUTONIA.WAD` | absent | 17 420 824 B ✅ |
| `TNT.WAD` | absent | 18 195 736 B ✅ |

## Méthode
`adb push C:/GAIA-TV/gaia-native/wads/. /sdcard/Android/data/org.gaiatv.gaia/files/wads/` → 24 fichiers, 66 383 234 octets, 36,7 Mo/s.

## Inventaire PC (source)
24 `.wad`, 64 Mo. Outre les 4 gros : MINOS, TTRAP, BLOODSEA, MANOR, VESPERAS, PARADOX, GERYON, BLACKTWR, TEETH, ATTACK, VIRGIL, NESSUS, CANYON, CATWALK, COMBINE, SUBTERRA, etc.

## ⚖️ Licence (réponse Gemini)
- `freedoom1.wad`, `freedoom2.wad` : BSD, redistribuables.
- `doom1.wad` (shareware v1.9) : redistribuable selon les termes historiques.
- `DOOM.WAD`, `DOOM2.WAD`, `PLUTONIA.WAD`, `TNT.WAD` : **propriétaires (id Software / Bethesda), usage personnel strict**. Ne jamais committer ni embarquer dans un APK.

Les WAD restent exclus du dépôt par `.gitignore` (`wads/`, `*.wad` via le dossier). Cette note est la trace de restauration, pas le contenu.

## État final du jeu
9 cores RetroArch installés + 24 WAD restaurés → `prboom` a de nouveau des WAD à lancer.

> Gemini annonçait 862 Mo de WAD sur la TV : mesure fausse. La réalité est 63 Mo / 24 fichiers.

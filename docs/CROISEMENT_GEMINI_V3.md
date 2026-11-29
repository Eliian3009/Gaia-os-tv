# 🔍 Croisement Gemini V3 (29 novembre 2026)

## 1. Chiffre 862 Mo — ✅ explication cohérente, aucun WAD oublié
Gemini : ancien relevé historique de 38 fichiers dont `EXTRAS.WAD` (596 Mo), sur une autre base.

Vérification réelle sur la TV :
| Chemin | Résultat |
|---|---|
| `/sdcard/Android/data/com.alienware.jarvistv/files/wads/` | 0 `.wad` |
| `/sdcard/gaia_tv/wads/` | 0 |
| `/sdcard/RetroArch/` | 0 |
| `/sdcard/Download/` | 0 |
| `/sdcard` (maxdepth 2) | 0 |
| `/storage/` | `emulated`, `self` — **aucun USB monté** |

→ **Aucun gros WAD oublié.** Le chiffre 862 Mo était historique, pas l'état actuel. Les 24 fichiers / 63 Mo restaurés sont le jeu complet disponible.

## 2. 45 nouvelles — ✅ statique, hors ligne robuste
`chalkboard_news.rs:54` → `pub const CHALK_NEWS_45: [ChalkNewsItem; 45]` ✅. Gemini a raison : c'est embarqué dans le binaire, aucune URL réseau. Le mode veille ne tombe pas en panne hors ligne ; seules les données live (météo Open-Meteo, agenda, actus) dépendent du réseau ou du dernier cache dans `files/`.

## 3. Vision produit — 🟡 largement déjà implémenté
| Souhait Gemini | Existant vérifié |
|---|---|
| Reprise en un clic | `lib.rs` : `autorun_wad` ×7, `resume` ×2 — reprise du dernier WAD au boot ✅ |
| Confort du soir | `lib.rs` : `night` ×50, `screensaver` ×32, `cinema` ×6 ; profils dans `convars.rs` ×17 ✅ |
| Accès direct HDMI | `lib.rs` : `hdmi` ×22, raccourcis `/nav/hdmi/1..3` ✅ |

→ Les trois priorités de Gemini sont **déjà couvertes**. Le vrai manque n'est pas le code mais la **découvrabilité** : ces fonctions existent mais ne sont pas présentées comme « reprise / soirée / HDMI » depuis le canapé. C'est un axe UI (Joanne), pas un axe technique.

## Décision
Aucun code modifié. Le projet reste `S1-stable`. Si un travail produit est entrepris, ce sera de la **mise en avant de l'existant** dans l'UI, pas une nouvelle fonctionnalité.

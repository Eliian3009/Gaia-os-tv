# 📍 S2 — bilan partiel (29 novembre 2026)

## ✅ S2.1 livré et vérifié sur TV

| Élément | Preuve |
|---|---|
| Persistance `last_target` **fichier séparé** (format 32 octets intact) | `gaia_persist::save_last_target/load_last_target`, checksum FNV-1a cohérent |
| Hook au **point de passage unique** `doom_fps::launch_wad` (7 appels convergents) | logcat `GAIA-RESUME: dernière cible persistée` |
| `GET /resume` → commande 36 → `resume_last_target()` | JSON `{"ok":true,"msg":"Reprise demandee"}` |
| Reprise réelle | logcat `GAIA-RESUME: reprise wad -> DOOM2.WAD` + `Boot natif DOOM I` |
| **Survie au redémarrage** | `/api/health` → `last_target = wad:/sdcard/.../DOOM2.WAD` avant et après `am force-stop` + `am start` |

Commit `4a16793`, tag `S1-stable` déplacé, `git status` propre, check ARM 0 erreur / 0 warning.

## 🧠 Deux bugs corrigés en cours de route (preuve de rigueur)
1. **Hook au mauvais endroit** : j'avais d'abord mis la persistance dans `handle_launch_target`, mais `/api/launch_path` passe par `process_pending_launch` → `doom_fps::launch_wad` directement. J'ai cherché les **7 points d'appel** et déplacé le hook dans `launch_wad`, l'unique passage commun.
2. **Checksum incohérent** : hash calculé avec le `\n` à l'écriture, sans à la lecture → `load_last_target` renvoyait `None`. Corrigé, puis re-testé sur TV.

## ⏸️ S2.2 à S2.5 — arrêt volontaire
Ces quatre tranches touchent toutes au **placement dans l'UI** (tuile « Continuer » en tête de vue, tampon 5 actions, cube grisé si absent, indicateur HUD). Je ne modifie pas le layout validé (`HOME_TILES` est un `const` de 8 tuiles) sans cadrage design — c'est le rôle de Joanne (Architecte UI/UX).

**Décision** : livrer la fonctionnalité de reprise (la plus grande friction) et demander une démo UI avant de poursuivre. Le moteur est prêt : `last_target` est persistant et `GET /resume` est actionnable. Il reste à décider *où* afficher « Continuer » dans le Bento.

> Aucun ✅ supposé : tout ce qui est marqué fait a été rejoué sur la TV.

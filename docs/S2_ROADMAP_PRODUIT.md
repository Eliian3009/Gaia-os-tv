# 🗺️ S2 — Roadmap produit « usage quotidien » (après S1-stable)

Source : vision transmise (3 priorités d'usage) **croisée avec le code réel**. Aucun ✅ sans preuve.

## 🎯 Verdict
Les trois priorités sont **partiellement présentes**. Le manque n'est pas le moteur, c'est la **découvrabilité et la persistance des cibles**.

| Priorité | Existant vérifié | Manque réel |
|---|---|---|
| **1. Reprise en un clic** | `lib.rs` : `autorun_wad` ×7, `resume` ×2. `gaia_persist.rs` sauvegarde 32 octets (modules + thème). | ❌ Pas de `last_target`/`last_app` persisté. ❌ Pas d'historique court. `resume` concerne le tableau noir, pas une reprise de session. |
| **2. Confort circadien** | `lib.rs` : `night` ×50, `screensaver` ×32, `cinema` ×6 ; profils `convars.rs` ×17. `get_quebec_hm_and_solar()` existe. | 🟡 Adaptation **manuelle** (profils) ; pas de bascule automatique après le coucher du soleil. |
| **3. Accès essentiels** | `lib.rs` : `hdmi` ×22, `/nav/hdmi/1..3` ; `usb_scanner`, `file_browser`, `thermal` ×8. | ❌ `is_app_installed`/`availability` absents : aucun test de disponibilité avant lancement. ❌ Pas d'indicateur réseau. Favoris (`gaia_phases_21_30.rs` ×36) **déjà présents**. |

## 🚀 Tranches S2 (impact canapé / effort)

| # | Tâche | Pourquoi | Effort | Preuve de clôture |
|---|---|---|---|---|
| **S2.1** ⭐ | Persister `last_target` (WAD/app/HDMI) dans `gaia_state.bin` + tuile « Continuer » en tête de vue | Friction #1 : retrouver sa séance | 1 j | Après `am force-stop` + `am start`, la tuile « Continuer » relance la dernière cible en 1 appui |
| **S2.2** | Tampon fixe 5 actions récentes (0 allocation par frame) | Retour à une séance précédente | 0,5 j | 5 entrées max, ordre stable, pas d'allocation en boucle de rendu |
| **S2.3** | Bascule circadienne automatique (solar elevation → profil nuit) | Éblouissement le soir | 1 j | `curl /api/convars` montre le profil nuit activer après coucher du soleil (test horloge simulée) |
| **S2.4** | `is_app_installed` + repli propre avant lancement | Éviter le clic mort | 0,5 j | Cube grisé si package absent, logcat `[MISS]` explicite |
| **S2.5** | Indicateur discret PSS/temp dans HUD via `u_sys_telemetry` | Garde-fou santé TV | 0,5 j | Valeur corrélée à `dumpsys meminfo`, 0 allocation/frame |

## 💡 Constat important
Les **favoris existent déjà** (`gaia_phases_21_30.rs` : 36 occurrences de favorite) et les profils aussi. La priorité produit n'est donc **pas** de les recréer, mais de :
1. **Persister la dernière cible** (S2.1) — le vrai trou.
2. **Mettre « Continuer » en tête de vue** — c'est du placement UI (Joanne), pas du moteur.

## 🚫 Ce que je ne ferais pas
- Réécrire le store ou les favoris : déjà fonctionnels.
- Ajouter une animation/indicateur par frame : le budget est de 0 allocation/frame et ~112 Mo PSS.
- Toucher au rendu 4K : le fond est validé et le gate recalibré à 125 Mo.

## 📍 Point de départ
`S1-stable`, dépôt propre, 0 erreur / 0 warning. Aucune modification du dépôt pour cette roadmap elle-même (hors ce document).

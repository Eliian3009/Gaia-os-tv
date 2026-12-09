# 🗺️ ROADMAP_GAIA_2026-12-09

> Intégré dans le clone Gaia-OS TV (branche `main`) à partir du contenu fourni (intégration `38a35fa`, précisions `4a1a92c`). Les statuts « vérifié ici » reflètent le clone courant (commits `0d1fed4`, `5d1cbd1`, `c18e358`, `3b4cd8e`, `e69f0d0` présents) ; « partiel / bloqué / à faire » = reste réel. Le checkout ancien `491b1e6` de l'auteur ne contenait pas ces commits — ici ils sont présents. Aucun run GitHub Actions, install release sur TV ni test fonctionnel complet n'a été exécuté dans cette session. Le checkout de l'auteur reste sur `491b1e6` (ancien, sans les commits 2.1.0) et la roadmap locale n'y est ni commitée ni poussée ; ici elle est intégrée/committée. Légende : « corrigé dans le code » ≠ « testé avec succès » ; joindre URL/run, logs et captures avant de qualifier.

## Preuves brutes et état actuel (clone 38a35fa)
- **CI gates** : code commité (`0d1fed4`, `e69f0d0`) + YAML validé. Runs GitHub Actions : **NON exécutés / non vérifiés ici** → URL/run à joindre.
- **APK release** : buildé/signé multi-ABI 2.1.0 (`c18e358`). `apksigner verify` : v2 = true, SHA-256 `6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0`. **NON installé** sur TV.
- **`dumpsys` (TV)** : `versionCode 20100` / `versionName 2.1.0` (debug), `lastUpdateTime=2026-12-09 14:32:19`. Release non installée.
- **`doomgeneric_src`** : dirty (` m doomgeneric_src`), parent enregistré `e257a09` ; working tree : `doomgeneric.c` +3 (avertissement LF/CRLF) + non trackés `doomgeneric_android.c` / `doomgeneric_gaia.c` / `i_audio_android.c` / `patch_save.c`. Bloque un worktree propre / `--strict` / release sans mods locales.
- **PSS** : 122728 Ko / dérive 3 % vs baseline **118124 Ko** ; scénario : TV/GAIA au premier plan, **debug 2.1.0**, step `verify_local` (`dumpsys meminfo TOTAL PSS`), plafond 128000. DEBUG ; refaire sur la release à conditions égales.
- **TCL (debug 2.1.0)** : rendu lumineux ; SmartTube bg→resume 71.8 (après fix `request_redraw`), 0→2 ~72, launcher ~72.4 ; PID 6759. Captures/logcat existent (`C:\Users\sangoku\screen_*.png`, logcat `GAIA-SURFACE`/`BENTO-KTX`) ; cycles multipliés + captures/logcat à joindre pour la release.
- **Permissions** : `docs/PERMISSIONS.md` rédigé (`3b4cd8e`) ; retrait conditionné aux tests réels file browser / apps / installateur (et ROM/médias/Store).

## Court terme — terminer et qualifier la release 2.1.0 (0–2 semaines)

| Priorité / état | Travail | Dépendances | Critère de sortie |
|---|---|---|---|
| P0 — ✅ code commité + YAML validé (run CI non exécuté) | Gates CI : gate keystore/tag et `verify_local --strict` (`0d1fed4`), smoke API 34 (`e69f0d0`), YAML validé. | Commits présents dans ce clone ; sous-module propre ou état local explicité. | Run CI API 34 vert ; tag sans secrets bloqué avant publication ; `verify_local --strict` passe sur un worktree propre. |
| P0 — 🟡 partiel | APK release signée multi-ABI 2.1.0 buildée/vérifiée (`c18e358`) ; **non installée** sur TV (debug 2.1.0 installé). Sauvegarde/comparaison certificats ; désinstaller le debug seulement si nécessaire. | Keystore, sauvegarde des données, TV disponible ; état de `doomgeneric_src` compris. | `dumpsys` confirme version/code ; release installée ; parcours fonctionnels passés sans erreur fatale ni perte de données imprévue. |
| P1 — ✅ vérifié ici | Versions Cargo/Gradle alignées sur 2.1.0 / versionCode 20100 (`0d1fed4`, `5d1cbd1`) ; docs harmonisées (`3b4cd8e`) ; `dumpsys` TV = 2.1.0/20100. | Commits présents dans ce clone. | Contrôle CI de la correspondance tag, Gradle, Cargo et notes de release. |
| P1 — 🟡 partiel | Validation fonctionnelle TCL : debug multi-ABI installé et rendu lumineux ; tester la release, le navigateur de fichiers, la découverte/lancement d'apps, l'installateur, les permissions et la reprise. | Release installée, scénarios de test, captures/journaux. | Chaque parcours passe sur la TCL ; refus de permissions et erreurs documentés. |
| P1 — 🔴 bloqué | Examiner le sous-module `doomgeneric_src` dirty : préserver les changements, décider de les committer, documenter leur propriétaire ou établir une autre provenance des binaires. | Accord du propriétaire ; pas de reset destructif sans sauvegarde. | Checkout reproductible ; gates strictes et release exécutables sans modifications locales inconnues. |
| P1 — 🟡 partiel (tests ponctuels) | Tester les transitions de thème et le retour d'une autre application sur la build 2.1.0 : tests positifs ponctuels (SmartTube bg→resume, 0→2, launcher) sur debug 2.1.0 ; cycles multipliés + logs/captures à attacher. | TV, logcat et build identifiée. | Plusieurs cycles sans écran noir, avec logs et captures attachés à la version. |

**Gate release** : la debug installée ne suffit pas à qualifier la distribution. Il faut installer la release signée sur la TV, valider version/signature, terminer les parcours convenus et obtenir un run CI propre — **après comparaison des certificats et sauvegarde de l'état GAIA**. Si la clé est identique : tester une mise à jour par-dessus d'abord ; si elle diffère : désinstaller seulement après sauvegarde (risque d'effacement des données privées).

### Bloquants — responsable / prochaine action

| Bloquant | Responsable | Prochaine action | Preuve attendue |
|---|---|---|---|
| Install/qualification release 2.1.0 | Guye (clé/signature) + sangoku (TV/sauvegarde) | Comparer certificats (apksigner/keytool), sauvegarder `/data/data/org.gaiatv.gaia`, puis : même clé → update par-dessus ; clé différente → uninstall après backup. | `dumpsys` release, comparaison certificats, sauvegarde, logs/captures parcours. |
| `doomgeneric_src` dirty | Louis + accord propriétaire (sangoku) | Sauvegarder/stash, décider commit fork/vendor vs reset documenté ; aucun reset destructif sans backup. | `git status` propre, checkout reproductible, gate `--strict` vert. |
| Run CI API 34 / gate tag | Louis | Lancer le workflow (ou dry-run tag) et joindre URL/run vert ; vérifier le blocage tag sans secrets. | URL/run, log du gate. |
| Validation fonctionnelle TCL | Louis + Joanne + sangoku | Install release (après cert/backup), tester file browser/apps/installateur/permissions/reprise/thèmes. | Parcours, captures, logcat. |
| PSS release vs debug | Louis | Mesure release avec baseline/scenario égaux (même méthode `dumpsys`, même état TV). | PSS release vs debug, baseline versionnée. |
| Retrait permissions | Louis + Guye | Tests réels file browser/apps/installateur AVANT tout retrait. | Matrice permission→fonction→test. |
| Tuile « Continuer » S2.1 | Joanne + Louis | Placement/D-Pad/reprise, cible absente/état vide. | Test D-Pad, captures. |
| Appairage réseau | Guye + Louis | Spécifier PIN absent/routes protégées/CORS/réseau invité. | Tests public/refusé/appairé, aucun secret dans URL. |
| Protocole TV reproductible | Annie + Louis | Fiche : démarrage, D-Pad, thèmes, sortie/reprise, file browser, apps, installateur, 20 redémarrages, logcat. | Fiche + hash APK/appareil/résultats par release candidate. |

## Moyen terme — fiabilité et usage quotidien (1–3 mois)

| Priorité / état | Travail | Dépendances | Critère de sortie |
|---|---|---|---|
| P1 — 🟡 docs rédigées (`3b4cd8e`), tests fonctionnels **à faire** | Permissions Android : relier chaque permission à une fonction et tester file browser, ROM/médias, Store et installateur ; le retrait reste conditionné à ces tests réels. | Release 2.1.0 installée ; scénarios fonctionnels. | Matrice permission→fonction→test validée sur Android 14 TCL, sans régression. |
| P1 — à spécifier | Appairage réseau : décider le comportement PIN absent, les routes protégées, le CORS et le cas réseau invité avant d'implémenter. | Décision sur l'équilibre simplicité/protection. | Tests définis pour accès public, refusé et appairé ; aucun secret dans les URL. |
| P1 — à établir | Protocole reproductible TV : démarrage, D-Pad, thèmes, sortie/reprise, file browser, apps, installateur, 20 redémarrages et logcat. | TV disponible, build identifiable. | Fiche complétée pour chaque release candidate avec hash APK, appareil et résultats. |
| P2 — 🟡 PSS 122728/3 % sur **debug** (baseline 118124 Ko, scénario TV/GAIA foreground, `verify_local`) ; comparaison release à faire | Mesures mémoire/performance : comparer froid/chaud, thèmes, navigation et release. | Installation release, protocole et baseline explicites. | Baseline versionnée par appareil/build ; écart debug/release expliqué et seuil confirmé par plusieurs runs. |
| P2 — en attente | Tuile « Continuer » S2.1 : valider placement, intitulé, reprise après redémarrage, cible absente et état vide. | Fonction de reprise et essai D-Pad. | Reprise en un appui ; aucun chemin mort si la cible n'existe plus. |
| P2 — conditionnel | Optimiser GPU/RAM uniquement après profilage ; comparer rendu, PSS, FPS et latence avant/après. | Baseline stable. | Gain mesurable sans régression de rendu, navigation ou stabilité. |

## Long terme — compatibilité et distribution (3–6 mois)

| Priorité | Travail | Critère de sortie |
|---|---|---|
| P1 | Valider une seconde plateforme physique ARM64 : GLES/EGL, KTX/ETC2, D-Pad, stockage, VPN et reprise. | Matrice modèle/OS/ABI/GPU avec preuves ; aucune compatibilité déduite d'une simple compilation. |
| P1 | Pérenniser la distribution : protéger la clé de signature, sauvegarder/récupérer la clé, documenter installation, mise à jour et retour arrière. | Mise à jour signée installée sans perte de données imprévue ; checksum et notes de version disponibles. |
| P2 | Distinguer profil stable et fonctions expérimentales, avec fallback pour les options coûteuses ou indisponibles. | Parcours principal fluide ; coût et comportement de chaque option documentés. |
| P2 | Tester lisibilité à 3 m, overscan, contraste, focus D-Pad et FR/EN sur écrans réels. | Parcours principaux utilisables sans téléphone ; captures et réglages validés. |
| P3 | Étendre les intégrations selon l'usage réel ; archiver celles sans responsable ni tests. | Toute intégration a un responsable, des tests, des limites connues et un plan de retrait. |

Le fichier local de l'auteur contient aussi les priorités, dépendances et critères de sortie dans ce format. Ici, le contenu est intégré et commité (`38a35fa` + précisions `4a1a92c`) ; le checkout de l'auteur reste sur `491b1e6` (roadmap locale non commitée/poussée). Les statuts « vérifié ici » correspondent au clone courant ; le reste reste à exécuter (runs CI, install release + tests TCL, nettoyage `doomgeneric_src`, S2.1, appairage, protocole).
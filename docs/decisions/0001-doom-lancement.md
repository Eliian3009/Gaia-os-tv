# Décision 0001 — Lancement DOOM sur GAIA-TV OS (HISTORIQUE — remplacée par 0002)

Date : 2026-11-18 · Décideur : persona « La Bosse » (option B retenue par l'utilisateur)
Statut : **à ratifier par Guye** (architecte sécurité, injoignable au moment de la décision : erreur de connexion, 3 tentatives, pas renvoyé aveuglément).

## [ARCHITECTURE / SÉCURITÉ]

- **Périmètre** : frontière Rust ↔ Android pour le lancement d'applications, et chemin de rendu DOOM sur le cube WAD.
- **Décision** : (1) conserver le pont IPC fichier existant (`getFilesDir()/launch_cmd.txt`) — il est éprouvé et utilise le stockage interne ; ne pas le remplacer par un appel JNI direct. (2) Écarter D-C en v1 : aucun APK DOOM n'est installé sur la TV (`pm list packages -3 | grep -i doom` = vide), donc lancer un APK serait une cible inventée. (3) Promouvoir **D-A en v1** : le moteur C natif est déjà présent (`libdoom1993.so`, lié en `build.rs:13`) et le pont Rust est déjà écrit (`doom_bridge.rs`, API `launch/tick/get_frame/push_key`) — il manque surtout son câblage dans `lib.rs` (Android).
- **Surface de menace** : un WAD malformé peut provoquer un panic dans le moteur C et faire terminer `android_main` → écran gris (historique §13/§18 de la skill). Le chemin WAD vient de `app_grid.rs` et est fixe, donc la surface est bornée aux fichiers WAD déjà présents sur la TV.
- **Contrôle** : ne pas appeler `dg_init_campaign` avant que le cube WAD soit réellement activé ; valider le chemin WAD avant l'appel ; installer un panic hook (déjà présent) pour rendre tout échec visible dans logcat ; avancer par tranches vérifiées (`cargo check` ARM puis test TV), jamais en une seule écriture.
- **Preuve** : `build.rs:13` → `rustc-link-lib=dylib=doom1993` ; `doom_bridge.rs:19-23` → symboles `dg_init_campaign/dg_tick/dg_get_rgba_buffer/dg_push_key` ; `lib.rs:1923-1926` → les cubes WAD font aujourd'hui un clic sans commande (`String::new()`) ; TV → 0 APK DOOM tiers.
- **Conformité** : TRUST=0 OK (aucun secret, aucun package inventé, stockage interne) · moindre privilège OK (le moteur C reste dans le processus de l'app, pas de shell) · langage FR OK.
- **Route** : étape D-A.0 = déclarer `mod doom_bridge;` dans `lib.rs` et vérifier la compilation ARM ; D-A.1 = brancher l'activation du cube WAD sur `DoomEngine::launch()` + log du framebuffer ; D-A.2 = affichage du framebuffer dans le shader (à valider visuellement sur TV). Annie archive, Louis valide la compilation, Joanne ne modifie aucune couleur hors palette.

## Pourquoi D-C a été écarté
D-C supposait de lancer un APK DOOM externe via le pont existant. La vérification sur TV montre qu'aucun paquet tiers n'est installé (`pm list packages -3` ne renvoie que `org.gaiatv.gaia`). Écrire un nom de package non vérifié dans le code violerait la règle du projet : « vérifier chaque cible de lancement sur la TV avant de l'écrire ». D-C devient v2, conditionnel à l'installation d'un APK réellement vérifié.

## Légal (à trancher avant D-A.2)
Moteur id Software = GPL ; toute œuvre dérivée l'est aussi. `doomgeneric` est une implémentation indépendante — vérifier sa licence dans `doomgeneric_src/` avant distribution. Les WAD commerciaux (`DOOM.WAD`, `DOOM2.WAD`) ne doivent pas être embarqués dans l'APK : ils sont déjà sur la TV dans le dossier privé de l'app.

> Décision prise en l'absence de Guye, à soumettre à ratification dès son retour. Aucune frontière supplémentaire n'a été déplacée sans cette archive.

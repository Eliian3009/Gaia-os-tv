# Décision 0003 — Politique de panic (EN ATTENTE DE TEST TV)

Date : 29 novembre 2026 · Statut : **non appliquée**

## État actuel (vérifié)
- `Cargo.toml` : `panic = "abort"` dans `[profile.release]`.
- `lib.rs:1413-1416` : hook `std::panic::set_hook` qui loggue `GAIA PANIC FFI: <info>`.
- Conséquence : un `unwrap` qui panique **loggue la cause mais le process meurt quand même** (abort).

## Pourquoi ne pas encore retirer `abort`
Passer à `panic = "unwind"` fait dérouler la pile à travers les frontières `extern "C"` (JNI `android_main`, callbacks EGL). Sur Android, un unwind non attrapé à ces frontières est un comportement indéfini. Il faut **attraper le panic à la frontière** (`catch_unwind`) avant de changer le profil.

## Plan de test (à exécuter quand la TV est disponible)
1. Ajouter `std::panic::catch_unwind` autour du corps de `android_main`.
2. Passer `panic = "unwind"` dans `Cargo.toml`.
3. `cargo check --target armv7-linux-androideabi --lib` + build release + APK.
4. Déployer, redémarrer 20 fois (`am force-stop` + `am start`), vérifier :
   - 0 `GAIA PANIC FFI` non attrapé,
   - 0 retour au launcher,
   - PID changeant à chaque cycle.
5. Si un cycle échoue : revenir à `panic = "abort"` (git checkout `27d275c`).

## Blocage actuel
La TV est sur `org.smarttube.stable` (choix de l'utilisateur, skill §40). Aucun déploiement ni capture n'est fait sans accord.

> Ne pas appliquer ce changement « au feeling » : la stabilité actuelle est vérifiée (check ARM 0 erreur, gate mémoire RC=0 avec GAIA au premier plan).

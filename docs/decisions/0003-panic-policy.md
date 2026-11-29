# Décision 0003 — Politique de panic (EN ATTENTE DE TEST TV)

Date : 29 novembre 2026 · Statut : **code appliqué, test TV reporté**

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

## État du code (29/11)
- `lib.rs` : `android_main` est devenu un wrapper `catch_unwind(AssertUnwindSafe(|| android_main_impl(app)))` ; logger et hook sont dans le wrapper.
- `Cargo.toml` : `panic = "unwind"`.
- `cargo check --target armv7... --lib` = EXIT 0, 0 erreur ; build release RC=0 ; APK `BUILD SUCCESSFUL`, `.so` copié (hash `99c7ccfa...`).
- ** NON déployé** : la TV est sur `org.smarttube.stable` (choix de l'utilisateur, skill §40). Ne pas interrompre la lecture.
- Test à rejouer quand GAIA est au premier plan : 20 cycles `am force-stop` + `am start`, 0 `GAIA PANIC FFI` non attrapé, PID changeant. Revenir à `panic="abort"` si échec.

> Ne pas appliquer ce changement « au feeling » : la stabilité actuelle est vérifiée (check ARM 0 erreur, gate mémoire RC=0 avec GAIA au premier plan).

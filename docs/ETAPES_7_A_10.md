# 🧪 Étapes 7 à 10 — préparation (en attente de TV disponible)

## Étape 7 — Mesure de latence D-Pad ✅ script prêt
`scripts/measure_dpad.sh` : envoie N keyevents `DPAD_RIGHT`, récupère les logs `GAIA-RUST-KEY` (lib.rs:2456) et compare les horodatages. Cible < 100 ms. Refuse de tourner si GAIA n'est pas au premier plan.

## Étape 8 — Observabilité dans l'UI web ✅ code prêt, check ARM 0 erreur
- Bouton **🩺 État TV** ajouté dans la toolbox (`lib.rs`, section GAIA Toolbox).
- Fonction JS `showHealth()` : fetch `/api/health` → toast `PID … | VmRSS … Ko | thème … | KTX OK/MANQUANT`.
- Compile (format string échappé correctement).

## Étape 9 — CI renforcée ✅
`.github/workflows/verify.yml` : `cargo check` **et** `cargo build --release` sur `armv7-linux-androideabi`. La cible 32 bits est conservée.

## Étape 10 — Tag final ⬜ en attente
Tag `S1-stable` prévu **après** les étapes 1-6 (déploiement, 20 cycles, `/api/health`, `verify_local.sh`, cross-fade, lancement WAD). Ne pas tagger avant que ces preuves existent.

## Déclenchement
Dès que GAIA est au premier plan : `go tests` → étapes 1-6, puis 7, puis tag S1-stable.

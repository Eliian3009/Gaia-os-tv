# Permissions Android — justification et cible

TV de référence : TCL Android 14 (API 34) · `minSdk 31` · `targetSdk 34`.
Chaque permission est listée avec son usage, le code concerné, le comportement Android 14 et le statut de test.

| Permission | Usage / fonction | Référence code | Comportement Android 14 (targetSdk 34) | Test TV | Recommandation |
|---|---|---|---|---|---|
| `INTERNET` | Streaming, sources live, HTTP `:8080` | `src/http_server.rs`, providers | Normale, accordée à l'installation | OK (app en ligne) | Conserver |
| `ACCESS_NETWORK_STATE` / `ACCESS_WIFI_STATE` / `CHANGE_WIFI_MULTICAST_STATE` | Réseau, mDNS/multicast (Cast/AirPlay) | `src/network*`, Cast/AirPlay | Normales | OK | Conserver |
| `READ_EXTERNAL_STORAGE` | (legacy) accès stockage partagé | usage legacy | Sans effet sur Android 13+ pour le média ; le code utilise surtout des dossiers app-specific | À vérifier | Candidate suppression après test TV |
| `WRITE_EXTERNAL_STORAGE` | (legacy) idem | usage legacy | Idem | À vérifier | Candidate suppression après test TV |
| `MANAGE_EXTERNAL_STORAGE` | File browser / local drop scanne `/mnt/media_rw`, `/storage`, `/sdcard/...` | `src/file_browser.rs`, `src/http_server.rs` (local_drop) | Accès « tous les fichiers » (autorisation utilisateur dans les réglages) | À valider (navigateur / local drop) | Conserver (justifié par le file browser / local drop) |
| `KILL_BACKGROUND_PROCESSES` | Gérer/tuer des processus (jeux/apps) | `MainActivity.java` | Normale (sans effet sur les apps système) | OK | Conserver |
| `QUERY_ALL_PACKAGES` | Liste des apps / launcher / modules GAIA OS | `MainActivity.java` (`queryIntentActivities`, `getLaunchIntentForPackage`) | Permission restreinte (restriction Play), nécessaire pour un launcher TV complet | À valider (liste des apps) | Conserver (justifié par le launcher) ; envisager `<queries>` ciblés si possible |
| `VIBRATE` | Vibration | `MainActivity.java` | Normale | OK | Conserver |
| `RECEIVE_BOOT_COMPLETED` | Démarrage / autostart | manifest | Normale | OK | Conserver |
| `REQUEST_INSTALL_PACKAGES` | Installeur APK (GAIA Open Store) | `MainActivity.java` (`PackageInstaller`) | Permission système ; l'utilisateur doit autoriser l'installation par cette app | À valider (install APK) | Conserver (justifié par l'installeur) |

Notes :
- Les chemins `/sdcard/Android/data/org.gaiatv.gaia/files/...` sont dans le dossier externe spécifique à l'app : aucune permission stockage n'est requise pour eux.
- `READ/WRITE_EXTERNAL_STORAGE` sont héritées d'Android ≤ 9 ; sur Android 14 elles ne sont pas accordées pour le stockage partagé (scoped storage) et `MANAGE_EXTERNAL_STORAGE` couvre l'accès large. Suppression candidate après test TV du file browser / local drop.
- `QUERY_ALL_PACKAGES` est restreint par Play ; pour un APK téléversé/sideload sur TV c'est acceptable. Une approche par `<queries>` ciblés serait plus minimale si la liste des apps peut se fonder sur des intents connus.
- Test requis : installer la version release (signature stable) sur la TV, puis vérifier le file browser, la liste des apps, l'installeur APK et le local drop.
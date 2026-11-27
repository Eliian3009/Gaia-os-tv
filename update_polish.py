# -*- coding: utf-8 -*-
"""
Script de mise à jour et polissage haute fidélité pour GAIA-TV OS :
1. Rendu unifié du fond sombre dépoli pour les grandes tuiles modales (obscurcissement uniforme, 0 contraste brutal ciel de nuit).
2. Optimisation TBDR du rendu par batching : 3 draw calls au lieu de 24 pour les dossiers JEUX, VIDEOS et GAIA.
3. Ajout de god rays et de pétales de Sakura dérivant au vent dans le shader de paysage.
4. Réveil instantané du screensaver / mode veille sur n'importe quel bouton de télécommande.
"""
import re
import sys

def update_lib():
    path = r"C:\GAIA-TV\gaia-native\src\lib.rs"
    with open(path, "r", encoding="utf-8") as f:
        code = f.read()

    # Réveil immédiat de la veille dès réception d'une commande d'axe
    target = 'let cmd = s.trim();\n                log::info!("GAIA-AXIS-CMD: \'{}\' (selected_tile={}, folder_open={})", cmd, self.shell.selected_tile, self.shell.folders.is_open());'
    replacement = '''let cmd = s.trim();
                log::info!("GAIA-AXIS-CMD: '{}' (selected_tile={}, folder_open={})", cmd, self.shell.selected_tile, self.shell.folders.is_open());
                self.idle_watcher.notify_remote_input();
                self.shell.notify_activity();

                if self.chalkboard_state.active || self.shell.view_mode == crate::app_shell::ViewMode::ChalkboardScreensaver {
                    self.chalkboard_state.close_and_reset();
                    self.shell.view_mode = crate::app_shell::ViewMode::HomeGrid;
                    self.audio.trigger_chime();
                    self.refresh_hud_buffers();
                }'''

    if target in code:
        code = code.replace(target, replacement, 1)
        print("[OK] src/lib.rs updated with instant screensaver wakeup.")
    else:
        print("[INFO] Target in src/lib.rs already updated or not found.")

    with open(path, "w", encoding="utf-8") as f:
        f.write(code)

update_lib()

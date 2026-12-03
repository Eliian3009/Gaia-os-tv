# -*- coding: utf-8 -*-
"""
Script d'application unifiée pour GAIA-TV OS :
1. Mise à jour de src/spatial_os.rs (Ajout de LaunchTarget::RetroGame)
2. Mise à jour de src/app_grid.rs (Champs system, core, rom_tag pour les 36 jeux)
3. Mise à jour de src/folders.rs (Gestion des 36 jeux avec RetroGame)
4. Mise à jour de src/lib.rs (Routage de LaunchTarget, sauvegarde launch_cmd.txt)
5. Mise à jour de app/src/main/java/org/gaiatv/gaia/MainActivity.java (launchRetroGame & GAME: target)
6. Mise à jour de src/renderer.rs :
   - Paysage vivant 6 phases avec Pagode japonaise 5 toits, Torii/Lanterne au bord de l'eau avec reflet ondulant, pins brumeux, nuages FBM, aube/crépuscule/nuit étoilée
   - Cartes en verre dépoli avec vraie ombre portée physique, micro-grain sablé, biseau avec dispersion chromatique
   - Écran de veille interactif avec horloge réelle, carte du monde vectorielle au centre avec réticule/pulse dynamique, flux d'actualités en direct sur la moitié droite relié par faisceau radar
7. Mise à jour de src/bin/gaia_pc.rs (Écran de veille interactif et log de lancement de jeu PC)
"""

import os
import shutil

ROOT = r"C:\GAIA-TV\gaia-native"

def backup(filepath):
    bak = filepath + ".bak"
    if not os.path.exists(bak) and os.path.exists(filepath):
        shutil.copy2(filepath, bak)
        print(f"Backup créé : {bak}")

print("Vérification des chemins...")
assert os.path.exists(ROOT), f"Dossier introuvable : {ROOT}"

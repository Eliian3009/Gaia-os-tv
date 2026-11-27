@echo off
title GAIA-TV OS - Moteur 3D Hybride PC (OpenGL 3.3)
cd /d "C:\GAIA-TV\gaia-native"
echo =====================================================================
echo   GAIA-TV OS - Moteur 3D Spatial Hybride (Version PC Bureau)
echo   Rendu : OpenGL 3.3 Desktop / id Tech 1+2+3 / WADs Authentiques
echo =====================================================================
echo.
echo Touches de controle :
echo   - FLECHES ou Z/Q/S/D : Deplacement dans le Couloir 3D
echo   - ESPACE ou ENTREE   : Lancer la campagne Doom selectionnee
echo   - ECHAP              : Quitter
echo.
start "" "target\release\gaia-pc.exe"

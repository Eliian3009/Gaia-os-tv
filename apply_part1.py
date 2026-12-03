# -*- coding: utf-8 -*-
import os
import re
import shutil

ROOT = r"C:\GAIA-TV\gaia-native"

def backup(filepath):
    bak = filepath + ".bak"
    if not os.path.exists(bak) and os.path.exists(filepath):
        shutil.copy2(filepath, bak)
        print(f"[OK] Backup créé : {bak}")

# ==============================================================================
# 1. MISE À JOUR DE src/spatial_os.rs
# ==============================================================================
def update_spatial_os():
    path = os.path.join(ROOT, "src", "spatial_os.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # Remplacement de l'enum LaunchTarget
    old_enum = """#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchTarget {
    None,
    AndroidApp(&'static str),
    DoomWad(&'static str, &'static str),
    TvSource(&'static str),
    SystemAction(&'static str),
}"""

    new_enum = """#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchTarget {
    None,
    AndroidApp(&'static str),
    DoomWad(&'static str, &'static str),
    RetroGame(&'static str, &'static str, &'static str, &'static str), // (id, system, core, rom_tag)
    TvSource(&'static str),
    SystemAction(&'static str),
}"""

    if "RetroGame" not in content:
        assert old_enum in content, "LaunchTarget introuvable dans spatial_os.rs"
        content = content.replace(old_enum, new_enum)
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)
        print("[OK] spatial_os.rs mis à jour avec LaunchTarget::RetroGame")
    else:
        print("[SKIP] spatial_os.rs contient déjà LaunchTarget::RetroGame")

# ==============================================================================
# 2. MISE À JOUR DE src/app_grid.rs
# ==============================================================================
def update_app_grid():
    path = os.path.join(ROOT, "src", "app_grid.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # Remplacement de GameHubItem struct et tableau GAME_HUB_ITEMS
    old_struct = """#[derive(Clone, Copy)]
pub struct GameHubItem {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub target: &'static str,
    pub is_wad: bool,
}"""

    new_struct = """#[derive(Clone, Copy)]
pub struct GameHubItem {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub target: &'static str,
    pub is_wad: bool,
    pub system: &'static str,
    pub core: &'static str,
    pub rom_tag: &'static str,
}"""

    new_items = """pub const GAME_HUB_ITEMS: [GameHubItem; 36] = [
    // --- DOOM & WADs (6 titres principaux) ---
    GameHubItem { id: "doom1",       title: "DOOM (1993)",                    category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD",     is_wad: true,  system: "WAD", core: "prboom", rom_tag: "DOOM.WAD" },
    GameHubItem { id: "doom2",       title: "DOOM II",                        category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/DOOM2.WAD",    is_wad: true,  system: "WAD", core: "prboom", rom_tag: "DOOM2.WAD" },
    GameHubItem { id: "plutonia",    title: "Plutonia",                       category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD", is_wad: true,  system: "WAD", core: "prboom", rom_tag: "PLUTONIA.WAD" },
    GameHubItem { id: "tnt",         title: "TNT Evilution",                  category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/TNT.WAD",      is_wad: true,  system: "WAD", core: "prboom", rom_tag: "TNT.WAD" },
    GameHubItem { id: "heretic",     title: "Heretic (1994)",                 category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/HERETIC.WAD",  is_wad: true,  system: "WAD", core: "prboom", rom_tag: "HERETIC.WAD" },
    GameHubItem { id: "hexen",       title: "Hexen (1995)",                   category: "FPS / WAD",    target: "/data/data/org.gaiatv.gaia/files/wads/HEXEN.WAD",    is_wad: true,  system: "WAD", core: "prboom", rom_tag: "HEXEN.WAD" },

    // --- GTA & Action / Run-and-Gun (6 titres) ---
    GameHubItem { id: "gta1",        title: "GTA (1997)",                     category: "ACTION 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta1", is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "gta" },
    GameHubItem { id: "gta2",        title: "GTA 2 (1999)",                   category: "ACTION 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,gta2", is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "gta2" },
    GameHubItem { id: "quake",       title: "Quake (1996)",                   category: "FPS 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,quake",      is_wad: false, system: "DOS", core: "dosbox_pure", rom_tag: "quake" },
    GameHubItem { id: "duke3d",      title: "Duke Nukem 3D (1996)",           category: "FPS 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,duke3d",     is_wad: false, system: "DOS", core: "dosbox_pure", rom_tag: "duke3d" },
    GameHubItem { id: "mslug3",      title: "Metal Slug 3 (2000)",            category: "ARCADE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,mslug3",     is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "mslug3" },
    GameHubItem { id: "contra_hc",   title: "Contra: Hard Corps (1994)",      category: "ACTION 16B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,contra_hc",  is_wad: false, system: "Genesis", core: "genesis_plus_gx", rom_tag: "contra" },

    // --- Plateforme & Action-Aventure (6 titres) ---
    GameHubItem { id: "sotn",        title: "Castlevania: SotN (1997)",       category: "AVENTURE 32B", target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sotn",       is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "castlevania" },
    GameHubItem { id: "smetroid",    title: "Super Metroid (1994)",           category: "AVENTURE 16B", target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,smetroid",   is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "metroid" },
    GameHubItem { id: "sonic3k",     title: "Sonic 3 & Knuckles (1994)",      category: "PLATEFORME",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sonic3k",    is_wad: false, system: "Genesis", core: "genesis_plus_gx", rom_tag: "sonic3" },
    GameHubItem { id: "crash2",      title: "Crash Bandicoot 2 (1997)",       category: "PLATEFORME",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,crash2",     is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "crash2" },
    GameHubItem { id: "mmx4",        title: "Mega Man X4 (1997)",             category: "ACTION 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,mmx4",       is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "megaman" },
    GameHubItem { id: "smw",         title: "Super Mario World (1990)",       category: "PLATEFORME",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,smw",        is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "mario" },

    // --- Course & Arcade (6 titres) ---
    GameHubItem { id: "wipeoutxl",   title: "Wipeout XL (1996)",              category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,wipeoutxl",  is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "wipeout" },
    GameHubItem { id: "rrt4",        title: "Ridge Racer Type 4 (1998)",      category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,rrt4",       is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "ridge" },
    GameHubItem { id: "ctr",         title: "Crash Team Racing (1999)",       category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,ctr",        is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "ctr" },
    GameHubItem { id: "segarally",   title: "Sega Rally (1995)",              category: "COURSE 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,segarally",  is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "segarally" },
    GameHubItem { id: "outrun",      title: "OutRun (1986)",                  category: "ARCADE",       target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,outrun",     is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "outrun" },
    GameHubItem { id: "topgear2",    title: "Top Gear 2 (1993)",              category: "COURSE 16B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,topgear2",   is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "topgear" },

    // --- RPG & Aventure (6 titres) ---
    GameHubItem { id: "chrono",      title: "Chrono Trigger (1995)",          category: "RPG 16B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,chrono",     is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "chrono" },
    GameHubItem { id: "ff7",         title: "Final Fantasy VII (1997)",       category: "RPG 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,ff7",        is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "ff7" },
    GameHubItem { id: "som",         title: "Secret of Mana (1993)",          category: "RPG 16B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,som",        is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "mana" },
    GameHubItem { id: "valkyrie",    title: "Valkyrie Profile (1999)",        category: "RPG 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,valkyrie",   is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "valkyrie" },
    GameHubItem { id: "zelda_alttp", title: "Zelda: A Link to the Past",      category: "AVENTURE 16B", target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,zelda_alttp",is_wad: false, system: "SNES", core: "snes9x2010", rom_tag: "zelda" },
    GameHubItem { id: "suikoden2",   title: "Suikoden II (1998)",             category: "RPG 32B",      target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,suikoden2",  is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "suikoden" },

    // --- Combat, Beat'em up & Rétro Léger (6 titres) ---
    GameHubItem { id: "sor2",        title: "Streets of Rage 2 (1992)",       category: "BEAT'EM UP",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sor2",       is_wad: false, system: "Genesis", core: "genesis_plus_gx", rom_tag: "sor2" },
    GameHubItem { id: "sfa3",        title: "Street Fighter Alpha 3 (1998)",  category: "COMBAT 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,sfa3",       is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "sfa3" },
    GameHubItem { id: "tekken3",     title: "Tekken 3 (1997)",                category: "COMBAT 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,tekken3",    is_wad: false, system: "PS1", core: "pcsx_rearmed", rom_tag: "tekken3" },
    GameHubItem { id: "soulcal",     title: "SoulCalibur (1999)",             category: "COMBAT 32B",   target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,soulcal",    is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "soulcal" },
    GameHubItem { id: "avp",         title: "Alien vs. Predator (1994)",      category: "ARCADE",       target: "com.retroarch,com.retroarch.ra32,org.libretro.retroarch,avp",        is_wad: false, system: "Arcade", core: "fbneo", rom_tag: "avp" },
    GameHubItem { id: "chip8",       title: "Classiques CHIP-8",              category: "HOMEBREW",     target: "gaia_chip8",                                                 is_wad: false, system: "CHIP8", core: "internal", rom_tag: "chip8" },
];"""

    if "rom_tag" not in content:
        content = content.replace(old_struct, new_struct)
        start_idx = content.find("pub const GAME_HUB_ITEMS: [GameHubItem; 36]")
        end_idx = content.find("pub const APPS:")
        assert start_idx != -1 and end_idx != -1, "GAME_HUB_ITEMS introuvable dans app_grid.rs"
        content = content[:start_idx] + new_items + "\n\n" + content[end_idx:]
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)
        print("[OK] app_grid.rs mis à jour avec les 36 jeux détaillés")
    else:
        print("[SKIP] app_grid.rs contient déjà les champs system/core/rom_tag")

# ==============================================================================
# 3. MISE À JOUR DE src/folders.rs
# ==============================================================================
def update_folders():
    path = os.path.join(ROOT, "src", "folders.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    old_block = """            ActiveFolderKind::Games => {
                let game = self.current_game();
                if game.is_wad {
                    LaunchTarget::DoomWad(game.target, "E1M1")
                } else {
                    LaunchTarget::AndroidApp(game.target)
                }
            }"""

    new_block = """            ActiveFolderKind::Games => {
                let game = self.current_game();
                if game.is_wad {
                    LaunchTarget::DoomWad(game.target, "E1M1")
                } else {
                    LaunchTarget::RetroGame(game.id, game.system, game.core, game.rom_tag)
                }
            }"""

    if "LaunchTarget::RetroGame" not in content:
        assert old_block in content, "Bloc ActiveFolderKind::Games introuvable dans folders.rs"
        content = content.replace(old_block, new_block)
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)
        print("[OK] folders.rs mis à jour pour renvoyer LaunchTarget::RetroGame")
    else:
        print("[SKIP] folders.rs contient déjà LaunchTarget::RetroGame")

update_spatial_os()
update_app_grid()
update_folders()
print("Étape 1-3 terminée avec succès.")

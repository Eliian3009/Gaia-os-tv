// ============================================================================
// GAIA-TV OS : CATALOGUE COMPLET DOOM I (EPISODES 1 A 4 - 36 NIVEAUX)
// Bestiaire complet id Tech 1 & Arsenal integré (ARMv7 / < 35 Mo RAM)
// ============================================================================

#[derive(Clone, Copy)]
pub struct Doom1LevelInfo {
    pub episode: i32,
    pub map: i32,
    pub code: &'static str,
    pub title: &'static str,
    pub par_seconds: u32,
}

#[derive(Clone, Copy)]
pub struct Doom1DemonSpec {
    pub doomed_num: u16,
    pub name: &'static str,
    pub hp: i32,
    pub speed: i32,
    pub sprite_prefix: &'static str,
}

#[derive(Clone, Copy)]
pub struct Doom1WeaponSpec {
    pub slot: u8,
    pub name: &'static str,
    pub ammo_type: &'static str,
    pub sprite_prefix: &'static str,
}

/// Tous les 36 niveaux officiels de The Ultimate DOOM (Episodes 1 a 4)
pub const DOOM1_ALL_LEVELS: [Doom1LevelInfo; 36] = [
    // EPISODE 1 : KNEE-DEEP IN THE DEAD
    Doom1LevelInfo { episode: 1, map: 1, code: "E1M1", title: "HANGAR", par_seconds: 30 },
    Doom1LevelInfo { episode: 1, map: 2, code: "E1M2", title: "NUCLEAR PLANT", par_seconds: 75 },
    Doom1LevelInfo { episode: 1, map: 3, code: "E1M3", title: "TOXIN REFINERY", par_seconds: 120 },
    Doom1LevelInfo { episode: 1, map: 4, code: "E1M4", title: "COMMAND CONTROL", par_seconds: 90 },
    Doom1LevelInfo { episode: 1, map: 5, code: "E1M5", title: "PHOBOS LAB", par_seconds: 165 },
    Doom1LevelInfo { episode: 1, map: 6, code: "E1M6", title: "CENTRAL PROCESSING", par_seconds: 180 },
    Doom1LevelInfo { episode: 1, map: 7, code: "E1M7", title: "COMPUTER STATION", par_seconds: 180 },
    Doom1LevelInfo { episode: 1, map: 8, code: "E1M8", title: "PHOBOS ANOMALY (BARONS)", par_seconds: 30 },
    Doom1LevelInfo { episode: 1, map: 9, code: "E1M9", title: "MILITARY BASE (SECRET)", par_seconds: 165 },
    // EPISODE 2 : THE SHORES OF HELL
    Doom1LevelInfo { episode: 2, map: 1, code: "E2M1", title: "DEIMOS ANOMALY", par_seconds: 90 },
    Doom1LevelInfo { episode: 2, map: 2, code: "E2M2", title: "CONTAINMENT AREA", par_seconds: 90 },
    Doom1LevelInfo { episode: 2, map: 3, code: "E2M3", title: "REFINERY", par_seconds: 90 },
    Doom1LevelInfo { episode: 2, map: 4, code: "E2M4", title: "DEIMOS LAB", par_seconds: 120 },
    Doom1LevelInfo { episode: 2, map: 5, code: "E2M5", title: "COMMAND CENTER", par_seconds: 90 },
    Doom1LevelInfo { episode: 2, map: 6, code: "E2M6", title: "HALLS OF THE DAMNED", par_seconds: 360 },
    Doom1LevelInfo { episode: 2, map: 7, code: "E2M7", title: "SPAWNING VATS", par_seconds: 240 },
    Doom1LevelInfo { episode: 2, map: 8, code: "E2M8", title: "TOWER OF BABEL (CYBERDEMON)", par_seconds: 30 },
    Doom1LevelInfo { episode: 2, map: 9, code: "E2M9", title: "FORTRESS OF MYSTERY (SECRET)", par_seconds: 170 },
    // EPISODE 3 : INFERNO
    Doom1LevelInfo { episode: 3, map: 1, code: "E3M1", title: "HELL KEEP", par_seconds: 90 },
    Doom1LevelInfo { episode: 3, map: 2, code: "E3M2", title: "SLOUGH OF DESPAIR", par_seconds: 45 },
    Doom1LevelInfo { episode: 3, map: 3, code: "E3M3", title: "PANDEMONIUM", par_seconds: 90 },
    Doom1LevelInfo { episode: 3, map: 4, code: "E3M4", title: "HOUSE OF PAIN", par_seconds: 150 },
    Doom1LevelInfo { episode: 3, map: 5, code: "E3M5", title: "UNHOLY CATHEDRAL", par_seconds: 90 },
    Doom1LevelInfo { episode: 3, map: 6, code: "E3M6", title: "MT. EREBUS", par_seconds: 90 },
    Doom1LevelInfo { episode: 3, map: 7, code: "E3M7", title: "LIMBO", par_seconds: 165 },
    Doom1LevelInfo { episode: 3, map: 8, code: "E3M8", title: "DIS (SPIDER MASTERMIND)", par_seconds: 30 },
    Doom1LevelInfo { episode: 3, map: 9, code: "E3M9", title: "WARRENS (SECRET)", par_seconds: 135 },
    // EPISODE 4 : THY FLESH CONSUMED
    Doom1LevelInfo { episode: 4, map: 1, code: "E4M1", title: "HELL BENEATH", par_seconds: 165 },
    Doom1LevelInfo { episode: 4, map: 2, code: "E4M2", title: "PERFECT HATRED", par_seconds: 255 },
    Doom1LevelInfo { episode: 4, map: 3, code: "E4M3", title: "SEVER THE WICKED", par_seconds: 135 },
    Doom1LevelInfo { episode: 4, map: 4, code: "E4M4", title: "UNRULY EVIL", par_seconds: 150 },
    Doom1LevelInfo { episode: 4, map: 5, code: "E4M5", title: "THEY WILL REPENT", par_seconds: 180 },
    Doom1LevelInfo { episode: 4, map: 6, code: "E4M6", title: "AGAINST THEE WICKEDLY", par_seconds: 390 },
    Doom1LevelInfo { episode: 4, map: 7, code: "E4M7", title: "AND HELL FOLLOWED", par_seconds: 135 },
    Doom1LevelInfo { episode: 4, map: 8, code: "E4M8", title: "UNTO THE CRUEL", par_seconds: 360 },
    Doom1LevelInfo { episode: 4, map: 9, code: "E4M9", title: "FEAR (SECRET)", par_seconds: 180 },
];

/// Bestiaire complet de DOOM I (10 classes de demons et boss)
pub const DOOM1_DEMONS: [Doom1DemonSpec; 10] = [
    Doom1DemonSpec { doomed_num: 3004, name: "ZOMBIEMAN",         hp: 20,   speed: 8,  sprite_prefix: "POSS" },
    Doom1DemonSpec { doomed_num: 9,    name: "SHOTGUN GUY",       hp: 30,   speed: 8,  sprite_prefix: "SPOS" },
    Doom1DemonSpec { doomed_num: 3001, name: "IMP",               hp: 60,   speed: 8,  sprite_prefix: "TROO" },
    Doom1DemonSpec { doomed_num: 3002, name: "PINKY DEMON",       hp: 150,  speed: 10, sprite_prefix: "SARG" },
    Doom1DemonSpec { doomed_num: 58,   name: "SPECTRE",           hp: 150,  speed: 10, sprite_prefix: "SARG" },
    Doom1DemonSpec { doomed_num: 3006, name: "LOST SOUL",         hp: 100,  speed: 8,  sprite_prefix: "SKUL" },
    Doom1DemonSpec { doomed_num: 3005, name: "CACODEMON",         hp: 400,  speed: 8,  sprite_prefix: "HEAD" },
    Doom1DemonSpec { doomed_num: 3003, name: "BARON OF HELL",     hp: 1000, speed: 8,  sprite_prefix: "BOSS" },
    Doom1DemonSpec { doomed_num: 16,   name: "CYBERDEMON",        hp: 4000, speed: 16, sprite_prefix: "CYBR" },
    Doom1DemonSpec { doomed_num: 7,    name: "SPIDER MASTERMIND", hp: 3000, speed: 12, sprite_prefix: "SPID" },
];

/// Arsenal complet de DOOM I (8 armes)
pub const DOOM1_WEAPONS: [Doom1WeaponSpec; 8] = [
    Doom1WeaponSpec { slot: 1, name: "FIST",            ammo_type: "NONE",    sprite_prefix: "PUNG" },
    Doom1WeaponSpec { slot: 1, name: "CHAINSAW",        ammo_type: "NONE",    sprite_prefix: "SAWG" },
    Doom1WeaponSpec { slot: 2, name: "PISTOL",          ammo_type: "BULLETS", sprite_prefix: "PISG" },
    Doom1WeaponSpec { slot: 3, name: "SHOTGUN",         ammo_type: "SHELLS",  sprite_prefix: "SHTG" },
    Doom1WeaponSpec { slot: 4, name: "CHAINGUN",        ammo_type: "BULLETS", sprite_prefix: "CHGG" },
    Doom1WeaponSpec { slot: 5, name: "ROCKET LAUNCHER", ammo_type: "ROCKETS", sprite_prefix: "MISG" },
    Doom1WeaponSpec { slot: 6, name: "PLASMA RIFLE",    ammo_type: "CELLS",   sprite_prefix: "PLSG" },
    Doom1WeaponSpec { slot: 7, name: "BFG 9000",        ammo_type: "CELLS",   sprite_prefix: "BFGG" },
];
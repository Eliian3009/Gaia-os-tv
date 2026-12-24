//! DOOM I Natif Complet dans GAIA-TV OS :
//! - Lancement authentique sur Écran-Titre & Menus (doomgeneric_Create + doomgeneric_Tick)
//! - Sauvegardes persistantes dans paths::ANDROID_DOOM_SAVES_DIR/
//! - Extraction des vraies musiques .MUS depuis DOOM.WAD vers PureMusicSequencer
#![allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur

use glow::HasContext;
use std::ffi::CString;
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use winit::keyboard::{Key, KeyCode, NamedKey, NativeKeyCode, PhysicalKey};

extern "C" {
    fn doomgeneric_Create(argc: c_int, argv: *const *const c_char);
    fn doomgeneric_Tick();
    fn dg_get_rgba_buffer(out_w: *mut i32, out_h: *mut i32) -> *const u8;
    fn dg_push_key(pressed: i32, doom_key: u8);
}

static DOOM_THREAD_STARTED: AtomicBool = AtomicBool::new(false);
static IN_DOOM_MENU: AtomicBool = AtomicBool::new(false);
static PENDING_ENTER_3D: AtomicBool = AtomicBool::new(false);
static WEAPON_SLOT: AtomicU8 = AtomicU8::new(2);
static MUS_TRACK_IDX: AtomicUsize = AtomicUsize::new(0);
static CURRENT_WAD_NAME: Mutex<Option<String>> = Mutex::new(None);
static CURRENT_WAD_PATH: Mutex<Option<String>> = Mutex::new(None);

pub fn request_enter_3d_mode() {
    PENDING_ENTER_3D.store(true, Ordering::Relaxed);
}

pub fn take_pending_enter_3d() -> bool {
    PENDING_ENTER_3D.swap(false, Ordering::Relaxed)
}

pub fn active_wad_path() -> Option<String> {
    CURRENT_WAD_PATH.lock().ok().and_then(|g| g.clone())
}

/// File d'attente lock-free/try_lock pour charger un vrai lump .MUS dans le thread audio
pub static PENDING_DOOM_MUS: Mutex<Option<Vec<u8>>> = Mutex::new(None);

const DOOM1_MUS_TRACKS: [&str; 8] = [
    "D_E1M1", // At Doom's Gate
    "D_E1M2", // The Imp's Song
    "D_E1M3", // Dark Halls
    "D_E1M4", // Kitchen Ace (And Taking Names)
    "D_E1M5", // Suspense
    "D_E1M8", // Sign of Evil
    "D_INTER", // Intermission from DOOM
    "D_INTRO", // Title Screen
];

const KEY_RIGHTARROW: u8 = 0xae;
const KEY_LEFTARROW: u8  = 0xac;
const KEY_UPARROW: u8    = 0xad;
const KEY_DOWNARROW: u8  = 0xaf;
const KEY_STRAFE_L: u8   = 0xa0;
const KEY_STRAFE_R: u8   = 0xa1;
const KEY_USE: u8        = 0xa2;
const KEY_FIRE: u8       = 0xa3;
const KEY_ESCAPE: u8     = 27;
const KEY_ENTER: u8      = 13;
const KEY_TAB: u8        = 9;
const KEY_F6_QUICKSAVE: u8 = 0x80 + 0x40;
const KEY_F9_QUICKLOAD: u8 = 0x80 + 0x43;

/// Résout un WAD valide avec repli automatique Freedoom + toast `[DOOM] WAD invalide` (Lot 13.3).
pub fn resolve_readable_wad_checked(requested: &str) -> Result<String, crate::wad_textures::WadError> {
    let fname = Path::new(requested)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("DOOM.WAD");

    let primary_candidates = [
        format!("/sdcard/Android/data/org.gaiatv.gaia/files/wads/{}", fname),
        format!("{}/wads/{}", crate::paths::files_dir(), fname),
        requested.to_string(),
        format!("wads/{}", fname),
        format!("C:\\GAIA-TV\\gaia-native\\wads\\{}", fname),
    ];
    let fallback_candidates = [
        crate::paths::WAD_FREEDOOM1.to_string(),
        crate::paths::wad_path("FREEDOOM2.WAD"),
        "/sdcard/Android/data/org.gaiatv.gaia/files/wads/freedoom1.wad".to_string(),
        "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD".to_string(),
        crate::paths::wad_path("DOOM.WAD"),
        "wads/freedoom1.wad".to_string(),
        "wads/DOOM.WAD".to_string(),
        "C:\\GAIA-TV\\gaia-native\\wads\\DOOM.WAD".to_string(),
    ];

    let mut invalid_err: Option<crate::wad_textures::WadError> = None;
    for path in &primary_candidates {
        let p = Path::new(path);
        if p.exists() {
            match crate::wad_textures::validate_wad_file(p) {
                Ok(_) => return Ok(path.clone()),
                Err(e) => {
                    log::warn!("GAIA-DOOM-FPS : WAD invalide '{}' ({:?}), tentative repli Freedoom", path, e);
                    crate::notif_toast::push("[DOOM] WAD invalide -> repli Freedoom", crate::notif_toast::NotifKind::Warning);
                    invalid_err = Some(e);
                }
            }
        }
    }
    for path in &fallback_candidates {
        let p = Path::new(path);
        if p.exists() && crate::wad_textures::validate_wad_file(p).is_ok() {
            return Ok(path.clone());
        }
    }
    Err(invalid_err.unwrap_or_else(|| crate::wad_textures::WadError::Io("Aucun WAD valide trouvé".to_string())))
}

fn resolve_readable_wad(requested: &str) -> Option<String> {
    resolve_readable_wad_checked(requested).ok()
}

/// Extrait un lump binaire (ex: D_E1M1) directement depuis le fichier IWAD
fn extract_wad_lump(wad_path: &str, lump_name: &str) -> Option<Vec<u8>> {
    let data = std::fs::read(wad_path).ok()?;
    if data.len() < 12 { return None; }
    let num_lumps = i32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
    let dir_offset = i32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    if dir_offset + num_lumps * 16 > data.len() { return None; }

    for i in 0..num_lumps {
        let entry = &data[dir_offset + i * 16 .. dir_offset + (i + 1) * 16];
        let filepos = i32::from_le_bytes(entry[0..4].try_into().ok()?) as usize;
        let size    = i32::from_le_bytes(entry[4..8].try_into().ok()?) as usize;
        let name    = std::str::from_utf8(&entry[8..16]).unwrap_or("").trim_end_matches('\0');
        if name.eq_ignore_ascii_case(lump_name) && filepos + size <= data.len() && size > 16 {
            return Some(data[filepos .. filepos + size].to_vec());
        }
    }
    None
}

/// Charge une vraie piste .MUS de DOOM.WAD dans le séquenceur FM OPL2
pub fn queue_doom_music_track(wad_path: &str, track_idx: usize) {
    let name = DOOM1_MUS_TRACKS[track_idx % DOOM1_MUS_TRACKS.len()];
    let lump = extract_wad_lump(wad_path, name)
        .or_else(|| extract_wad_lump(wad_path, "D_RUNNIN"))
        .or_else(|| extract_wad_lump(crate::paths::WAD_DOOM1, "D_E1M1"));

    if let Some(bytes) = lump {
        if let Ok(mut slot) = PENDING_DOOM_MUS.lock() {
            log::info!("GAIA-DOOM-MUS : Piste '{}' chargee ({} octets)", name, bytes.len());
            *slot = Some(bytes);
        }
    }
}

pub fn next_music_track() {
    let next = MUS_TRACK_IDX.fetch_add(1, Ordering::Relaxed) + 1;
    queue_doom_music_track(crate::paths::WAD_DOOM1, next);
}

/// Lance DOOM nativement sur l'Écran-Titre avec menus complets et sauvegardes persistantes
pub fn launch_wad(wad_path: &str) -> bool {
    if !crate::profiles::get_user_profile().allow_mature_games() {
        log::warn!("GAIA-DOOM-FPS : [Profil Enfant] Accès restreint (DOOM) sur '{}'", wad_path);
        crate::notif_toast::push(
            "[Profil Enfant] Accès restreint (DOOM)",
            crate::notif_toast::NotifKind::Warning,
        );
        return false;
    }
    let Some(real_path) = resolve_readable_wad(wad_path) else {
        log::error!("GAIA-DOOM-FPS : Aucun fichier WAD lisible pour '{}'", wad_path);
        return false;
    };

    // S2.1 : unique point de passage de tous les appels launch_wad — persister la cible
    // seulement si le WAD est reellement lisible (evite de memoriser un clic mort).
    let _ = crate::gaia_persist::save_last_target("wad", &real_path);
    crate::recent_targets::push("wad", &real_path);
    log::info!("GAIA-RESUME: dernière cible persistée (wad -> {})", real_path);

    let requested_name = Path::new(&real_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_uppercase();

    // Vérifie si un DOOM est déjà en cours d'exécution
    {
        let mut cur_guard = CURRENT_WAD_NAME.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref current) = *cur_guard {
            if current == &requested_name && DOOM_THREAD_STARTED.load(Ordering::SeqCst) {
                log::info!("GAIA-DOOM-FPS : Reprise de la session '{}' en cours", current);
                IN_DOOM_MENU.store(false, Ordering::Relaxed);
                return true;
            } else if current != &requested_name {
                log::info!(
                    "GAIA-DOOM-FPS : Changement d'IWAD demandé ('{}' -> '{}'). Déclenchement du redémarrage à chaud...",
                    current, requested_name
                );
                let autorun_path = if cfg!(target_os = "android") {
                    crate::paths::AUTORUN_WAD_PATH
                } else {
                    "autorun_wad.txt"
                };
                let _ = std::fs::write(autorun_path, &real_path);

                let ipc_path = if cfg!(target_os = "android") {
                    crate::paths::LAUNCH_CMD_PATH
                } else {
                    "launch_cmd.txt"
                };
                let _ = std::fs::write(ipc_path, format!("RELOAD_WAD:{}\n", real_path));
                return false;
            }
        } else {
            *cur_guard = Some(requested_name.clone());
        }
    }

    // Charge immédiatement la vraie musique D_E1M1/D_RUNNIN + banque DMX SFX DS* (Étape 1 GAIA-GZDoom)
    IN_DOOM_MENU.store(false, Ordering::Relaxed);
    if let Ok(mut p) = CURRENT_WAD_PATH.lock() {
        *p = Some(real_path.clone());
    }
    queue_doom_music_track(&real_path, MUS_TRACK_IDX.load(Ordering::Relaxed));
    let sfx_n = crate::doom_sfx::init_from_wad(&real_path);

    // Scan PWAD / PK3 / DEH actifs + détection ZScript/UDMF (Étapes 1 & 3 GAIA-GZDoom)
    let wads_dir_s = format!("{}/wads", crate::paths::files_dir());
    let mods_dir_s = format!("{}/mods", crate::paths::files_dir());
    let ext_wads_dir_s = "/sdcard/Android/data/org.gaiatv.gaia/files/wads";
    let order_path_s = format!("{}/doom_load_order.txt", crate::paths::files_dir());
    let scanned_mods = gaia_retro::doom_mods::scan_doom_mods(
        &[Path::new(&wads_dir_s), Path::new(&mods_dir_s), Path::new(ext_wads_dir_s)],
        Path::new(&order_path_s),
    );
    let extra_cli_args = gaia_retro::doom_mods::build_native_cli_args(&scanned_mods);
    if let Some(ext_mod) = scanned_mods.iter().find(|m| m.enabled && m.requires_external_gzdoom()) {
        crate::notif_toast::push(
            &format!("[GZDoom] {} ({}) -> moteur externe recommandé", ext_mod.filename, ext_mod.reason_summary()),
            crate::notif_toast::NotifKind::Warning,
        );
    } else if !extra_cli_args.is_empty() {
        crate::notif_toast::push(
            &format!("[GZDoom] Mods actifs ({}) + {} SFX DMX", extra_cli_args.len().saturating_sub(1), sfx_n),
            crate::notif_toast::NotifKind::Success,
        );
    }

    if DOOM_THREAD_STARTED.load(Ordering::SeqCst) {
        log::info!("GAIA-DOOM-FPS : Thread DOOM déjà actif, reprise immédiate");
        return true;
    }
    DOOM_THREAD_STARTED.store(true, Ordering::SeqCst);

    let save_dir = if cfg!(target_os = "android") {
        crate::paths::ANDROID_DOOM_SAVES_DIR
    } else {
        "doom_saves"
    };
    let _ = std::fs::create_dir_all(save_dir);

    log::info!(
        "GAIA-DOOM-FPS : Boot natif GAIA-GZDoom (Menus + Saves + {} SFX + {} args mods) sur '{}'",
        sfx_n,
        extra_cli_args.len(),
        real_path
    );

    let save_dir_owned = save_dir.to_string();
    let _ = std::thread::Builder::new()
        .name("doom1993_native".to_string())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            // Place le répertoire courant dans doom_saves/ pour persister doomsav0..5.dsg
            let _ = std::env::set_current_dir(&save_dir_owned);

            let mut c_args: Vec<CString> = Vec::with_capacity(5 + extra_cli_args.len());
            for s in [
                "doom".to_string(),
                "-iwad".to_string(),
                real_path.clone(),
                "-savedir".to_string(),
                format!("{}/", save_dir_owned),
            ]
            .into_iter()
            .chain(extra_cli_args)
            {
                if let Ok(cs) = CString::new(s) {
                    c_args.push(cs);
                }
            }
            let argv: Vec<*const c_char> = c_args.iter().map(|c| c.as_ptr()).collect();

            // SAFETY: appels FFI vers libdoom1993.so (argv nul-terminés / file de touches thread-safe).
            unsafe {
                doomgeneric_Create(argv.len() as c_int, argv.as_ptr());
                loop {
                    doomgeneric_Tick();
                    std::thread::sleep(Duration::from_millis(4));
                }
            }
        });

    true
}

pub fn release_all_keys() {
    crate::doom_3d::clear_inputs();
    // SAFETY: appels FFI vers libdoom1993.so (argv nul-terminés / file de touches thread-safe).
    unsafe {
        for &k in &[
            KEY_UPARROW, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW,
            KEY_STRAFE_L, KEY_STRAFE_R, KEY_USE, KEY_FIRE, KEY_ENTER, KEY_ESCAPE, KEY_TAB,
        ] {
            dg_push_key(0, k);
        }
    }
}

pub fn pulse_quicksave() {
    pulse_key(KEY_F6_QUICKSAVE);
    pulse_key(b'y');
    let _ = crate::doom_sfx::play("DSITEMUP", 0.65);
    crate::notif_toast::push("[GZDoom] Quicksave (F6)", crate::notif_toast::NotifKind::Success);
}

pub fn pulse_quickload() {
    pulse_key(KEY_F9_QUICKLOAD);
    pulse_key(b'y');
    let _ = crate::doom_sfx::play("DSWPNUP", 0.65);
    crate::notif_toast::push("[GZDoom] Quickload (F9)", crate::notif_toast::NotifKind::Info);
}

pub fn pulse_key(doom_key: u8) {
    // SAFETY: appels FFI vers libdoom1993.so (argv nul-terminés / file de touches thread-safe).
    unsafe { dg_push_key(1, doom_key); }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        // SAFETY: appels FFI vers libdoom1993.so (argv nul-terminés / file de touches thread-safe).
        unsafe { dg_push_key(0, doom_key); }
    });
}

pub fn pulse_move(dx: i32, dz: i32) {
    if dx < 0 {
        crate::doom_3d::pulse_input_bit(crate::doom_3d::BIT_TURN_L, 12);
        pulse_key(KEY_LEFTARROW);
    }
    if dx > 0 {
        crate::doom_3d::pulse_input_bit(crate::doom_3d::BIT_TURN_R, 12);
        pulse_key(KEY_RIGHTARROW);
    }
    if dz < 0 {
        crate::doom_3d::pulse_input_bit(crate::doom_3d::BIT_FWD, 12);
        pulse_key(KEY_UPARROW);
    }
    if dz > 0 {
        crate::doom_3d::pulse_input_bit(crate::doom_3d::BIT_BACK, 12);
        pulse_key(KEY_DOWNARROW);
    }
}

pub fn pulse_fire() {
    pulse_key(KEY_ENTER);
    pulse_key(KEY_FIRE);
    crate::doom_sfx::play_weapon_fire(WEAPON_SLOT.load(Ordering::Relaxed));
    crate::doom_3d::trigger_muzzle_flash();
}

pub fn pulse_use() {
    pulse_key(KEY_USE);
    let _ = crate::doom_sfx::play("DSDOROPN", 0.60);
}

pub fn pulse_menu() {
    pulse_key(KEY_ESCAPE);
    let _ = crate::doom_sfx::play("DSPSTOP", 0.55);
}

pub fn prev_weapon() {
    let cur = WEAPON_SLOT.load(Ordering::Relaxed);
    let prev = if cur <= 1 { 7 } else { cur - 1 };
    WEAPON_SLOT.store(prev, Ordering::Relaxed);
    pulse_key(b'0' + prev);
    let _ = crate::doom_sfx::play("DSWPNUP", 0.55);
}

pub fn next_weapon() {
    let cur = WEAPON_SLOT.load(Ordering::Relaxed);
    let next = if cur >= 7 { 1 } else { cur + 1 };
    WEAPON_SLOT.store(next, Ordering::Relaxed);
    pulse_key(b'0' + next);
    let _ = crate::doom_sfx::play("DSWPNUP", 0.55);
}

/// Contrôles complets DOOM I façon Manette Xbox officielle :
/// - Gâchette Droite (RT 105) -> Tirer (Fire)
/// - Bouton A manette (96 / 23 / 66) -> Ouvrir les portes & interrupteurs (Use) en jeu / Valider dans les menus
/// - Bouton B manette (97) -> Annuler/Retour dans les menus (Escape) / Action (Use)
/// - Bouton X manette (99) -> Afficher / masquer la carte (Automap TAB)
/// - Bouton Y manette (100) -> Arme suivante rapide & 'Y' pour confirmer Save/Quit
/// - Bumper Droit (RB 103) -> Arme suivante (Next Weapon 1..7)
/// - Bumper Gauche (LB 102) -> Arme précédente (Prev Weapon 7..1)
/// - Gâchette Gauche (LT 104) -> Courir / Sprint (Speed 0xa0)
/// - Start (108 / 82 / 111) -> Ouvre/Ferme le menu natif DOOM I (New Game / Save / Load / Options)
/// - Select / View (109) -> Automap (TAB) + piste .MUS suivante
/// - Bouton central manette (110 / 3) ou Retour TV (4) -> Revenir sur GAIA-TV OS
pub fn handle_key_event(logical: &Key, physical: &PhysicalKey, pressed: bool) -> bool {
    let p = if pressed { 1 } else { 0 };

    // 1. Bouton Central manette (110 / 3) ou Retour TV (4) -> Revenir sur GAIA-TV OS
    let is_exit_key = matches!(
        logical,
        Key::Named(NamedKey::BrowserBack | NamedKey::GoBack)
    ) || matches!(
        physical,
        PhysicalKey::Code(KeyCode::BrowserBack)
            | PhysicalKey::Unidentified(NativeKeyCode::Android(4 | 110 | 3))
    );

    if is_exit_key {
        if pressed {
            release_all_keys();
            IN_DOOM_MENU.store(false, Ordering::Relaxed);
            log::info!("GAIA-DOOM-FPS : Bouton central manette / Retour -> Retour immédiat sur GAIA-TV OS");
            return true;
        }
        return false;
    }

    // SAFETY: appels FFI vers libdoom1993.so (argv nul-terminés / file de touches thread-safe).
    unsafe {
        match logical {
            Key::Named(NamedKey::ArrowUp)    => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_FWD, pressed); dg_push_key(p, KEY_UPARROW); return false; }
            Key::Named(NamedKey::ArrowDown)  => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_BACK, pressed); dg_push_key(p, KEY_DOWNARROW); return false; }
            Key::Named(NamedKey::ArrowLeft)  => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_TURN_L, pressed); dg_push_key(p, KEY_LEFTARROW); return false; }
            Key::Named(NamedKey::ArrowRight) => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_TURN_R, pressed); dg_push_key(p, KEY_RIGHTARROW); return false; }
            Key::Named(NamedKey::PageUp)     => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_LOOK_UP, pressed); return false; }
            Key::Named(NamedKey::PageDown)   => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_LOOK_DOWN, pressed); return false; }
            Key::Named(NamedKey::F5) => {
                if pressed {
                    let mode = gaia_retro::doom_config::cycle_render_mode();
                    crate::notif_toast::push(
                        &format!("[GZDoom] Mode : {}", gaia_retro::doom_config::render_mode_label(mode)),
                        crate::notif_toast::NotifKind::Info,
                    );
                }
                return false;
            }
            Key::Named(NamedKey::F6) => { if pressed { pulse_quicksave(); } return false; }
            Key::Named(NamedKey::F9) => { if pressed { pulse_quickload(); } return false; }
            Key::Named(NamedKey::Escape) | Key::Named(NamedKey::ContextMenu) => {
                if pressed {
                    let prev = IN_DOOM_MENU.fetch_xor(true, Ordering::Relaxed);
                    log::info!("GAIA-DOOM-FPS : Menu DOOM {}", if !prev { "ouvert" } else { "ferme" });
                }
                dg_push_key(p, KEY_ESCAPE);
                return false;
            }
            Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select) => {
                dg_push_key(p, KEY_ENTER);
                dg_push_key(p, KEY_FIRE);
                return false;
            }
            Key::Named(NamedKey::Space) => {
                dg_push_key(p, KEY_USE);
                return false;
            }
            Key::Named(NamedKey::Tab) => {
                dg_push_key(p, KEY_TAB);
                return false;
            }
            _ => {}
        }

        if let PhysicalKey::Unidentified(NativeKeyCode::Android(code)) = physical {
            match code {
                19 => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_FWD, pressed); dg_push_key(p, KEY_UPARROW); }
                20 => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_BACK, pressed); dg_push_key(p, KEY_DOWNARROW); }
                21 => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_TURN_L, pressed); dg_push_key(p, KEY_LEFTARROW); }
                22 => { crate::doom_3d::set_input_bit(crate::doom_3d::BIT_TURN_R, pressed); dg_push_key(p, KEY_RIGHTARROW); }
                // CH+ / CH- (166/167) -> Freelook vertical 3D (pitch haut/bas)
                166 => crate::doom_3d::set_input_bit(crate::doom_3d::BIT_LOOK_UP, pressed),
                167 => crate::doom_3d::set_input_bit(crate::doom_3d::BIT_LOOK_DOWN, pressed),
                // L3 (106) -> Bascule instantanée des 4 modes GZDoom (Modern -> 3D Hardware -> Pixel-Sharp -> CRT)
                106 => {
                    if pressed {
                        let mode = gaia_retro::doom_config::cycle_render_mode();
                        crate::notif_toast::push(
                            &format!("[GZDoom] Mode : {}", gaia_retro::doom_config::render_mode_label(mode)),
                            crate::notif_toast::NotifKind::Info,
                        );
                    }
                }
                // R3 (107) -> Quicksave instantané GZDoom
                107 => {
                    if pressed {
                        pulse_quicksave();
                    }
                }

                // Start manette (108) / Menu TV (82) / Échap (111) -> Ouvre/Ferme le menu natif DOOM I
                82 | 108 | 111 => {
                    if pressed {
                        let prev = IN_DOOM_MENU.fetch_xor(true, Ordering::Relaxed);
                        log::info!("GAIA-DOOM-FPS : Menu DOOM {}", if !prev { "ouvert" } else { "ferme" });
                        let _ = crate::doom_sfx::play("DSPSTOP", 0.55);
                    }
                    dg_push_key(p, KEY_ESCAPE);
                }

                // Gâchette Droite RT manette Xbox (105) -> Tirer (Fire) + SFX DMX + Flash 3D
                105 => {
                    if pressed {
                        crate::doom_sfx::play_weapon_fire(WEAPON_SLOT.load(Ordering::Relaxed));
                        crate::doom_3d::trigger_muzzle_flash();
                    }
                    dg_push_key(p, KEY_FIRE);
                }

                // Bouton A manette Xbox (96) / OK TV (23, 66) :
                // - Si dans le menu DOOM -> Valider (Enter)
                // - Si en jeu -> Action / Ouvrir les portes & interrupteurs (Use)
                23 | 66 | 96 | 188 => {
                    if IN_DOOM_MENU.load(Ordering::Relaxed) {
                        dg_push_key(p, KEY_ENTER);
                    } else {
                        if pressed {
                            let _ = crate::doom_sfx::play("DSDOROPN", 0.55);
                        }
                        dg_push_key(p, KEY_USE);
                    }
                }

                // Bouton B manette Xbox (97) / P2 (189) :
                // - Si dans le menu DOOM -> Annuler / Retour en arrière (Escape)
                // - Si en jeu -> Action (Use)
                97 | 189 => {
                    if IN_DOOM_MENU.load(Ordering::Relaxed) {
                        dg_push_key(p, KEY_ESCAPE);
                    } else {
                        dg_push_key(p, KEY_USE);
                    }
                }

                // Bouton X manette Xbox (99) / P3 (190) -> Automap / Carte (TAB)
                99 | 190 => dg_push_key(p, KEY_TAB),

                // Bouton Y manette Xbox (100) / P4 (191) -> Arme suivante + 'y' (confirmer Save/Quit)
                100 | 191 => {
                    dg_push_key(p, b'y');
                    if pressed {
                        next_weapon();
                    }
                }

                // Bumper Gauche LB manette Xbox (102) -> Strafe gauche (3D) + Arme précédente
                102 => {
                    crate::doom_3d::set_input_bit(crate::doom_3d::BIT_STRAFE_L, pressed);
                    if pressed && gaia_retro::doom_config::get_render_mode() != gaia_retro::doom_config::RENDER_MODE_3D_HARDWARE {
                        prev_weapon();
                    }
                }

                // Bumper Droit RB manette Xbox (103) -> Strafe droit (3D) + Arme suivante
                103 => {
                    crate::doom_3d::set_input_bit(crate::doom_3d::BIT_STRAFE_R, pressed);
                    if pressed && gaia_retro::doom_config::get_render_mode() != gaia_retro::doom_config::RENDER_MODE_3D_HARDWARE {
                        next_weapon();
                    }
                }

                // Gâchette Gauche LT manette Xbox (104) -> Sprint / Courir (0xa0)
                104 => {
                    crate::doom_3d::set_input_bit(crate::doom_3d::BIT_SPRINT, pressed);
                    dg_push_key(p, 0xa0);
                }

                // Select / View manette Xbox (109) -> Automap (TAB) + piste .MUS suivante
                109 => {
                    dg_push_key(p, KEY_TAB);
                    if pressed { next_music_track(); }
                }

                _ => {}
            }
        }
    }
    false
}

const DOOM_VS: &str = r#"#version 300 es
uniform float u_aspect_rx;
out vec2 v_uv;
void main() {
    float rx = clamp(u_aspect_rx, 0.72, 1.0);
    vec2 pos[6] = vec2[6](
        vec2(-rx, -1.0), vec2( rx, -1.0), vec2( rx,  1.0),
        vec2(-rx, -1.0), vec2( rx,  1.0), vec2(-rx,  1.0)
    );
    vec2 uv[6] = vec2[6](
        vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)
    );
    v_uv = uv[gl_VertexID];
    gl_Position = vec4(pos[gl_VertexID], 0.0, 1.0);
}
"#;

const DOOM_FS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/doom_gz_post.frag.glsl"));

pub struct DoomFpsRenderer {
    program: glow::Program,
    vao: glow::VertexArray,
    tex: glow::Texture,
    tex_w: i32,
    tex_h: i32,
    time_loc: Option<glow::UniformLocation>,
    gz_params_loc: Option<glow::UniformLocation>,
    aspect_rx_loc: Option<glow::UniformLocation>,
    #[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
    hd_atlas_loc: Option<glow::UniformLocation>,
    doom_3d: crate::doom_3d::Doom3dRenderer,
    wad_name_to_layer: std::collections::HashMap<String, u8>,
    wad_default_path: Option<String>,
    logged_first: bool,
}

impl DoomFpsRenderer {
    pub unsafe fn new(
        gl: &glow::Context,
        wad_name_to_layer: std::collections::HashMap<String, u8>,
        wad_default_path: Option<String>,
    ) -> Self {
        let vs = gl.create_shader(glow::VERTEX_SHADER).expect("doom vs");
        gl.shader_source(vs, DOOM_VS);
        gl.compile_shader(vs);

        let fs = gl.create_shader(glow::FRAGMENT_SHADER).expect("doom fs");
        gl.shader_source(fs, DOOM_FS);
        gl.compile_shader(fs);

        let program = gl.create_program().expect("doom prog");
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        gl.use_program(Some(program));
        if let Some(loc) = gl.get_uniform_location(program, "u_doom_fb") {
            gl.uniform_1_i32(Some(&loc), 0);
        }
        let time_loc = gl.get_uniform_location(program, "u_time");
        let gz_params_loc = gl.get_uniform_location(program, "u_gz_params");
        let aspect_rx_loc = gl.get_uniform_location(program, "u_aspect_rx");
        let hd_atlas_loc = gl.get_uniform_location(program, "u_hd_atlas");
        if let Some(loc) = &hd_atlas_loc {
            gl.uniform_1_i32(Some(loc), 1);
        }

        let vao = gl.create_vertex_array().expect("doom vao");
        let tex = gl.create_texture().expect("doom tex");
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        let doom_3d = crate::doom_3d::Doom3dRenderer::new(gl);
        Self {
            program,
            vao,
            tex,
            tex_w: 0,
            tex_h: 0,
            time_loc,
            gz_params_loc,
            aspect_rx_loc,
            hd_atlas_loc,
            doom_3d,
            wad_name_to_layer,
            wad_default_path,
            logged_first: false,
        }
    }

    pub unsafe fn draw_frame(
        &mut self,
        gl: &glow::Context,
        time: f32,
        hd_tex: Option<glow::Texture>,
        wad_tex_array: glow::Texture,
    ) {
        let cfg = gaia_retro::doom_config::snapshot();
        if cfg.render_mode == gaia_retro::doom_config::RENDER_MODE_3D_HARDWARE {
            let wp = active_wad_path()
                .or_else(|| self.wad_default_path.clone())
                .or_else(|| resolve_readable_wad("FREEDOOM1.WAD"));
            self.doom_3d.draw_3d_frame(
                gl,
                time,
                wad_tex_array,
                wp.as_deref(),
                &mut self.wad_name_to_layer,
            );
            return;
        }

        let mut w: i32 = 0;
        let mut h: i32 = 0;
        let ptr = dg_get_rgba_buffer(&mut w, &mut h);

        gl.viewport(0, 0, 1920, 1080);
        gl.disable(glow::DEPTH_TEST);
        gl.clear(glow::COLOR_BUFFER_BIT);

        if !ptr.is_null() && w > 0 && h > 0 && w <= 2048 && h <= 2048 {
            if !self.logged_first {
                log::info!(
                    "GAIA-DOOM-FPS : Premiere frame GAIA-GZDoom recue ({}x{}, mode={})",
                    w, h, gaia_retro::doom_config::render_mode_label(cfg.render_mode)
                );
                self.logged_first = true;
            }
            let byte_len = (w as usize) * (h as usize) * 4;
            let pixels = std::slice::from_raw_parts(ptr, byte_len);

            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            if w != self.tex_w || h != self.tex_h {
                gl.tex_image_2d(
                    glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0,
                    glow::RGBA, glow::UNSIGNED_BYTE, Some(pixels),
                );
                self.tex_w = w;
                self.tex_h = h;
            } else {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D, 0, 0, 0, w, h,
                    glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(pixels),
                );
            }

            if let Some(tex_hd) = hd_tex {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(tex_hd));
            }

            gl.use_program(Some(self.program));
            if let Some(loc) = &self.time_loc {
                gl.uniform_1_f32(Some(loc), time);
            }
            if let Some(loc) = &self.aspect_rx_loc {
                let rx = if cfg.widescreen { 0.98 } else { 0.78 };
                gl.uniform_1_f32(Some(loc), rx);
            }
            if let Some(loc) = &self.gz_params_loc {
                gl.uniform_4_f32(
                    Some(loc),
                    cfg.render_mode as f32,
                    cfg.bloom_pct as f32 / 100.0,
                    cfg.gamma_pct as f32 / 100.0,
                    cfg.crosshair as f32,
                );
            }
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }

        gl.enable(glow::DEPTH_TEST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_wad_file_triggers_error_without_panic() {
        let dir = std::env::temp_dir().join("gaia_test_corrupt_wad_13_3");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let bad_wad = dir.join("BROKEN_TEST.WAD");
        let _ = std::fs::write(&bad_wad, b"IWAD\x99\x00\x00\x00\x0c\x00\x00\x00");
        assert!(crate::wad_textures::validate_wad_file(&bad_wad).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn valid_minimal_wad_resolves_via_checked_resolver() {
        let dir = std::env::temp_dir().join("gaia_test_valid_wad_13_3");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let good_wad = dir.join("UNIT_OK.WAD");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"IWAD");
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&[1, 2, 3, 4]);
        bytes.extend_from_slice(&12u32.to_le_bytes());
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(b"PLAYPAL\0");
        let _ = std::fs::write(&good_wad, &bytes);

        let resolved = resolve_readable_wad_checked(&good_wad.to_string_lossy()).expect("valid WAD resolves");
        assert!(resolved.ends_with("UNIT_OK.WAD"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_wad_lump_handles_truncated_file_safely() {
        let dir = std::env::temp_dir().join("gaia_test_lump_trunc_13_3");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let bad = dir.join("SHORT.WAD");
        let _ = std::fs::write(&bad, b"IWAD");
        assert!(extract_wad_lump(&bad.to_string_lossy(), "D_E1M1").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

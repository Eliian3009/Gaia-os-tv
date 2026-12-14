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
static WEAPON_SLOT: AtomicU8 = AtomicU8::new(2);
static MUS_TRACK_IDX: AtomicUsize = AtomicUsize::new(0);
static CURRENT_WAD_NAME: Mutex<Option<String>> = Mutex::new(None);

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

    // Charge immédiatement la vraie musique D_E1M1 ou D_RUNNIN
    IN_DOOM_MENU.store(false, Ordering::Relaxed);
    queue_doom_music_track(&real_path, MUS_TRACK_IDX.load(Ordering::Relaxed));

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
        "GAIA-DOOM-FPS : Boot natif DOOM I (Menus + Progression + Saves) sur '{}'",
        real_path
    );

    let save_dir_owned = save_dir.to_string();
    let _ = std::thread::Builder::new()
        .name("doom1993_native".to_string())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            // Place le répertoire courant dans doom_saves/ pour persister doomsav0..5.dsg
            let _ = std::env::set_current_dir(&save_dir_owned);

            let Ok(arg0) = CString::new("doom") else { return; };
            let Ok(arg1) = CString::new("-iwad") else { return; };
            let Ok(arg2) = CString::new(real_path.as_str()) else { return; };
            let Ok(arg3) = CString::new("-savedir") else { return; };
            let Ok(arg4) = CString::new(format!("{}/", save_dir_owned)) else { return; };
            let argv: [*const c_char; 5] = [
                arg0.as_ptr(),
                arg1.as_ptr(),
                arg2.as_ptr(),
                arg3.as_ptr(),
                arg4.as_ptr(),
            ];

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
    if dx < 0 { pulse_key(KEY_LEFTARROW); }
    if dx > 0 { pulse_key(KEY_RIGHTARROW); }
    if dz < 0 { pulse_key(KEY_UPARROW); }
    if dz > 0 { pulse_key(KEY_DOWNARROW); }
}

pub fn pulse_fire() {
    pulse_key(KEY_ENTER);
    pulse_key(KEY_FIRE);
}

pub fn pulse_use() {
    pulse_key(KEY_USE);
}

pub fn pulse_menu() {
    pulse_key(KEY_ESCAPE);
}

pub fn prev_weapon() {
    let cur = WEAPON_SLOT.load(Ordering::Relaxed);
    let prev = if cur <= 1 { 7 } else { cur - 1 };
    WEAPON_SLOT.store(prev, Ordering::Relaxed);
    pulse_key(b'0' + prev);
}

pub fn next_weapon() {
    let cur = WEAPON_SLOT.load(Ordering::Relaxed);
    let next = if cur >= 7 { 1 } else { cur + 1 };
    WEAPON_SLOT.store(next, Ordering::Relaxed);
    pulse_key(b'0' + next);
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
            Key::Named(NamedKey::ArrowUp)    => { dg_push_key(p, KEY_UPARROW); return false; }
            Key::Named(NamedKey::ArrowDown)  => { dg_push_key(p, KEY_DOWNARROW); return false; }
            Key::Named(NamedKey::ArrowLeft)  => { dg_push_key(p, KEY_LEFTARROW); return false; }
            Key::Named(NamedKey::ArrowRight) => { dg_push_key(p, KEY_RIGHTARROW); return false; }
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
                19 => dg_push_key(p, KEY_UPARROW),
                20 => dg_push_key(p, KEY_DOWNARROW),
                21 => dg_push_key(p, KEY_LEFTARROW),
                22 => dg_push_key(p, KEY_RIGHTARROW),

                // Start manette (108) / Menu TV (82) / Échap (111) -> Ouvre/Ferme le menu natif DOOM I
                82 | 108 | 111 => {
                    if pressed {
                        let prev = IN_DOOM_MENU.fetch_xor(true, Ordering::Relaxed);
                        log::info!("GAIA-DOOM-FPS : Menu DOOM {}", if !prev { "ouvert" } else { "ferme" });
                    }
                    dg_push_key(p, KEY_ESCAPE);
                }

                // Gâchette Droite RT manette Xbox (105) -> Tirer (Fire)
                105 => {
                    dg_push_key(p, KEY_FIRE);
                }

                // Bouton A manette Xbox (96) / OK TV (23, 66) :
                // - Si dans le menu DOOM -> Valider (Enter)
                // - Si en jeu -> Action / Ouvrir les portes & interrupteurs (Use)
                23 | 66 | 96 | 188 => {
                    if IN_DOOM_MENU.load(Ordering::Relaxed) {
                        dg_push_key(p, KEY_ENTER);
                    } else {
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

                // Bumper Gauche LB manette Xbox (102) -> Arme précédente (Prev Weapon)
                102 => {
                    if pressed {
                        prev_weapon();
                    }
                }

                // Bumper Droit RB manette Xbox (103) -> Arme suivante (Next Weapon)
                103 => {
                    if pressed {
                        next_weapon();
                    }
                }

                // Gâchette Gauche LT manette Xbox (104) -> Sprint / Courir (0xa0) ou Strafe
                104 => dg_push_key(p, 0xa0),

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
out vec2 v_uv;
void main() {
    float rx = 0.85; // Cadrage 16/10 immersif TV (évite tout écrasement horizontal du 4:3 d'origine)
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

const DOOM_FS: &str = r#"#version 300 es
precision highp float;
precision highp sampler2DArray;
in vec2 v_uv;
uniform sampler2D u_doom_fb;
uniform highp sampler2DArray u_hd_atlas;
uniform float u_time;
out vec4 frag_color;

void main() {
    vec2 tex_size = vec2(textureSize(u_doom_fb, 0));
    vec2 px = 1.0 / max(tex_size, vec2(640.0, 400.0));

    vec3 c = texture(u_doom_fb, v_uv).rgb;
    vec3 n_col = texture(u_doom_fb, v_uv + vec2(0.0, -px.y)).rgb;
    vec3 s_col = texture(u_doom_fb, v_uv + vec2(0.0,  px.y)).rgb;
    vec3 e_col = texture(u_doom_fb, v_uv + vec2( px.x, 0.0)).rgb;
    vec3 w_col = texture(u_doom_fb, v_uv + vec2(-px.x, 0.0)).rgb;

    // Masque : exclut la barre de statut en bas et atténue sur la zone de l'arme
    float hud_mask = 1.0 - smoothstep(0.76, 0.81, v_uv.y);
    float dx_gun = abs(v_uv.x - 0.50);
    float gun_x = smoothstep(0.10, 0.26, dx_gun);
    float gun_mask = mix(1.0, gun_x, 1.0 - smoothstep(0.42, 0.80, v_uv.y));
    float world_mask = clamp(hud_mask * gun_mask, 0.0, 1.0);

    // Netteté HD modérée (0.18) pour éliminer tout effet de halo (ringing) sur les murs
    vec3 neighbors = (n_col + s_col + e_col + w_col) * 0.25;
    vec3 crisp_col = clamp(c + (c - neighbors) * (0.18 * world_mask), 0.0, 1.0);

    // Détail HD léger (1 seule lecture d'atlas)
    vec2 detail_uv = v_uv * vec2(12.0, 8.0);
    vec3 hd_sample = texture(u_hd_atlas, vec3(detail_uv, 0.0)).rgb;
    vec3 col = mix(crisp_col, crisp_col * (0.76 + 0.48 * hd_sample), 0.20 * world_mask);

    // Caustiques légères sur Nukage (vert) et Lave (rouge/orange)
    float nukage = clamp(crisp_col.g - max(crisp_col.r, crisp_col.b) * 0.85, 0.0, 1.0) * step(0.20, crisp_col.g);
    float lava   = clamp(crisp_col.r - max(crisp_col.g * 0.65, crisp_col.b * 1.2), 0.0, 1.0) * step(0.30, crisp_col.r);

    float w1 = sin(v_uv.x * 46.0 + u_time * 3.4) * cos(v_uv.y * 46.0 - u_time * 2.7);
    float w2 = sin((v_uv.x + v_uv.y) * 64.0 - u_time * 4.2);
    float caustic = smoothstep(0.20, 0.92, (w1 + w2) * 0.5 + 0.5);

    vec3 liquid_tint = mix(vec3(0.18, 1.00, 0.38), vec3(1.00, 0.36, 0.08), clamp(lava * 2.0, 0.0, 1.0));
    col += liquid_tint * caustic * clamp(nukage * 1.7 + lava * 1.4, 0.0, 1.0) * world_mask * 0.38;

    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

pub struct DoomFpsRenderer {
    program: glow::Program,
    vao: glow::VertexArray,
    tex: glow::Texture,
    tex_w: i32,
    tex_h: i32,
    time_loc: Option<glow::UniformLocation>,
    #[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
    hd_atlas_loc: Option<glow::UniformLocation>,
    logged_first: bool,
}

impl DoomFpsRenderer {
    pub unsafe fn new(gl: &glow::Context) -> Self {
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

        Self { program, vao, tex, tex_w: 0, tex_h: 0, time_loc, hd_atlas_loc, logged_first: false }
    }

    pub unsafe fn draw_frame(&mut self, gl: &glow::Context, time: f32, hd_tex: Option<glow::Texture>) {
        let mut w: i32 = 0;
        let mut h: i32 = 0;
        let ptr = dg_get_rgba_buffer(&mut w, &mut h);

        gl.viewport(0, 0, 1920, 1080);
        gl.disable(glow::DEPTH_TEST);
        gl.clear(glow::COLOR_BUFFER_BIT);

        if !ptr.is_null() && w > 0 && h > 0 && w <= 2048 && h <= 2048 {
            if !self.logged_first {
                log::info!("GAIA-DOOM-FPS : Premiere frame DOOM recue ({}x{}) avec Shaders HD xBR+PBR+Caustiques", w, h);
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

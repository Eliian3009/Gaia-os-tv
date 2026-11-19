//! DOOM I Natif Complet dans GAIA-TV OS :
//! - Lancement authentique sur Écran-Titre & Menus (doomgeneric_Create + doomgeneric_Tick)
//! - Sauvegardes persistantes dans /data/data/org.gaiatv.gaia/files/doom_saves/
//! - Extraction des vraies musiques .MUS depuis DOOM.WAD vers PureMusicSequencer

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

fn resolve_readable_wad(requested: &str) -> Option<String> {
    let fname = Path::new(requested)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("DOOM.WAD");

    let candidates = [
        format!("/sdcard/Android/data/org.gaiatv.gaia/files/wads/{}", fname),
        format!("/data/data/org.gaiatv.gaia/files/wads/{}", fname),
        requested.to_string(),
        format!("wads/{}", fname),
        format!("C:\\GAIA-TV\\gaia-native\\wads\\{}", fname),
        "/sdcard/Android/data/org.gaiatv.gaia/files/wads/DOOM.WAD".to_string(),
        "/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD".to_string(),
        "wads/DOOM.WAD".to_string(),
        "C:\\GAIA-TV\\gaia-native\\wads\\DOOM.WAD".to_string(),
    ];

    for path in &candidates {
        if std::fs::File::open(path).is_ok() {
            return Some(path.clone());
        }
    }
    None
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
        .or_else(|| extract_wad_lump("/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD", "D_E1M1"));

    if let Some(bytes) = lump {
        if let Ok(mut slot) = PENDING_DOOM_MUS.lock() {
            log::info!("GAIA-DOOM-MUS : Piste '{}' chargee ({} octets)", name, bytes.len());
            *slot = Some(bytes);
        }
    }
}

pub fn next_music_track() {
    let next = MUS_TRACK_IDX.fetch_add(1, Ordering::Relaxed) + 1;
    queue_doom_music_track("/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD", next);
}

/// Lance DOOM nativement sur l'Écran-Titre avec menus complets et sauvegardes persistantes
pub fn launch_wad(wad_path: &str) -> bool {
    let Some(real_path) = resolve_readable_wad(wad_path) else {
        log::error!("GAIA-DOOM-FPS : Aucun fichier WAD lisible pour '{}'", wad_path);
        return false;
    };

    let requested_name = Path::new(&real_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_uppercase();

    // Vérifie si un DOOM est déjà en cours d'exécution
    {
        let mut cur_guard = CURRENT_WAD_NAME.lock().unwrap();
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
                    "/data/data/org.gaiatv.gaia/files/autorun_wad.txt"
                } else {
                    "autorun_wad.txt"
                };
                let _ = std::fs::write(autorun_path, &real_path);

                let ipc_path = if cfg!(target_os = "android") {
                    "/data/data/org.gaiatv.gaia/files/launch_cmd.txt"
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
        "/data/data/org.gaiatv.gaia/files/doom_saves"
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

            let arg0 = CString::new("doom").unwrap();
            let arg1 = CString::new("-iwad").unwrap();
            let arg2 = CString::new(real_path.as_str()).unwrap();
            let arg3 = CString::new("-savedir").unwrap();
            let arg4 = CString::new(format!("{}/", save_dir_owned)).unwrap();
            let argv: [*const c_char; 5] = [
                arg0.as_ptr(),
                arg1.as_ptr(),
                arg2.as_ptr(),
                arg3.as_ptr(),
                arg4.as_ptr(),
            ];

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
    unsafe { dg_push_key(1, doom_key); }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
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

/// Contrôles complets DOOM I (Menus + Jeu) :
/// - Bouton central manette (110 / 3) ou Retour TV (4) -> Revenir sur GAIA-TV OS
/// - Start (108 / 82) -> Ouvre/Ferme le menu natif DOOM I (New Game / Save / Load / Options)
/// - A (96 / 23 / 66) -> Valider dans le menu & Tirer en jeu
/// - B (97) -> Ouvrir les portes (Use) en jeu & Retour en arrière dans les menus
/// - X (99) / LT (104) -> Ouvrir portes / Interrupteurs
/// - Y (100) -> Arme suivante (1..7) + confirmation 'Y' dans les menus DOOM
/// - LB / RB -> Strafe gauche / droite | Select -> Automap + piste .MUS suivante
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

                // Bouton A manette (96) / OK TV (23, 66) / RT (105) -> Valider menu + Tirer en jeu
                23 | 66 | 96 | 188 | 105 => {
                    dg_push_key(p, KEY_ENTER);
                    dg_push_key(p, KEY_FIRE);
                }

                // Bouton B manette (97) / P2 (189) :
                // - Si dans le menu DOOM -> Retour en arrière (Escape)
                // - Si en jeu -> Ouvrir les portes et interrupteurs (Use)
                97 | 189 => {
                    if IN_DOOM_MENU.load(Ordering::Relaxed) {
                        dg_push_key(p, KEY_ESCAPE);
                    } else {
                        dg_push_key(p, KEY_USE);
                    }
                }

                // Bouton X manette (99) / LT (104) / P3 (190) -> Ouvrir portes / Interrupteurs
                99 | 190 | 104 => dg_push_key(p, KEY_USE),

                // Bouton Y manette (100) / P4 (191) -> Arme suivante + 'y' (confirmer Save/Quit)
                100 | 191 => {
                    dg_push_key(p, b'y');
                    if pressed {
                        let cur = WEAPON_SLOT.load(Ordering::Relaxed);
                        let next = if cur >= 7 { 1 } else { cur + 1 };
                        WEAPON_SLOT.store(next, Ordering::Relaxed);
                        pulse_key(b'0' + next);
                    }
                }

                // LB (102) / RB (103) -> Strafe gauche / droite
                102 => dg_push_key(p, KEY_STRAFE_L),
                103 => dg_push_key(p, KEY_STRAFE_R),

                // Select manette (109) -> Automap (TAB) + piste .MUS suivante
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
    vec2 pos[6] = vec2[6](
        vec2(-1.0, -1.0), vec2( 1.0, -1.0), vec2( 1.0,  1.0),
        vec2(-1.0, -1.0), vec2( 1.0,  1.0), vec2(-1.0,  1.0)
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
in vec2 v_uv;
uniform sampler2D u_doom_fb;
uniform vec2 u_tex_size;     // ex: (640.0, 400.0)
uniform vec2 u_screen_size;  // ex: (1920.0, 1080.0)
out vec4 frag_color;

float get_luma(vec3 c) {
    return dot(c, vec3(0.299, 0.587, 0.114));
}

// 1. Interpolation cubique continue (C2 Hermite Spline)
// Supprime instantanément l'aspect "blocs carrés" en générant des transitions fluides
vec2 hermite_smooth_uv(vec2 uv, vec2 tex_size) {
    vec2 p = uv * tex_size - 0.5;
    vec2 i = floor(p);
    vec2 f = p - i;
    // Polynôme Quintique de Ken Perlin / Inigo Quilez : C2-continu (dérivée seconde continue)
    vec2 w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return (i + w + 0.5) / tex_size;
}

// 2. Reconstructeur vectoriel d'arêtes diagonales (Smart Vector Edge Smoothing)
// Élimine le crénelage sur les monstres, armes et murs en interpolant le long des tangentes
vec3 sample_vector_anti_aliased(sampler2D tex, vec2 uv, vec2 tex_size) {
    vec2 rcp = 1.0 / tex_size;
    vec2 suv = hermite_smooth_uv(uv, tex_size);

    vec3 cM  = texture(tex, suv).rgb;
    vec3 cN  = texture(tex, suv + vec2( 0.0, -rcp.y)).rgb;
    vec3 cS  = texture(tex, suv + vec2( 0.0,  rcp.y)).rgb;
    vec3 cW  = texture(tex, suv + vec2(-rcp.x,  0.0)).rgb;
    vec3 cE  = texture(tex, suv + vec2( rcp.x,  0.0)).rgb;

    vec3 cNW = texture(tex, suv + vec2(-rcp.x, -rcp.y)).rgb;
    vec3 cNE = texture(tex, suv + vec2( rcp.x, -rcp.y)).rgb;
    vec3 cSW = texture(tex, suv + vec2(-rcp.x,  rcp.y)).rgb;
    vec3 cSE = texture(tex, suv + vec2( rcp.x,  rcp.y)).rgb;

    float lM  = get_luma(cM);
    float lN  = get_luma(cN);
    float lS  = get_luma(cS);
    float lW  = get_luma(cW);
    float lE  = get_luma(cE);

    float lNW = get_luma(cNW);
    float lNE = get_luma(cNE);
    float lSW = get_luma(cSW);
    float lSE = get_luma(cSE);

    // Détection de gradients diagonaux (Sobel 3x3)
    float gx = (lNE + 2.0 * lE + lSE) - (lNW + 2.0 * lW + lSW);
    float gy = (lSW + 2.0 * lS + lSE) - (lNW + 2.0 * lN + lNE);
    vec2 grad = vec2(gx, gy);
    float grad_len = length(grad);

    if (grad_len > 0.04) {
        // Déplacement sous-pixel le long de la tangente de l'arête (anti-marche d'escalier)
        vec2 tangent = vec2(-grad.y, grad.x) / grad_len * rcp * 0.45;
        vec3 cT1 = texture(tex, suv + tangent).rgb;
        vec3 cT2 = texture(tex, suv - tangent).rgb;
        vec3 smooth_diag = (cT1 + cT2 + 2.0 * cM) * 0.25;
        return mix(cM, smooth_diag, clamp(grad_len * 2.5, 0.0, 0.85));
    }

    return cM;
}

// 3. Accentuation sélective des micro-textures sans recréer de pixels carrés
vec3 enhance_organic_clarity(vec3 base, sampler2D tex, vec2 uv, vec2 tex_size) {
    vec2 rcp = 1.0 / tex_size;
    vec2 suv = hermite_smooth_uv(uv, tex_size);
    vec3 blur = (
        texture(tex, suv + vec2( rcp.x, 0.0)).rgb +
        texture(tex, suv + vec2(-rcp.x, 0.0)).rgb +
        texture(tex, suv + vec2(0.0,  rcp.y)).rgb +
        texture(tex, suv + vec2(0.0, -rcp.y)).rgb
    ) * 0.25;

    vec3 detail = base - blur;
    // Accentue uniquement les micro-variations douces (texture du métal, sang, cuir)
    return clamp(base + detail * 0.28, 0.0, 1.0);
}

void main() {
    // 1. Échantillonnage haute définition avec élimination des marches d'escalier
    vec3 col = sample_vector_anti_aliased(u_doom_fb, v_uv, u_tex_size);

    // 2. Clarté organique sans accentuer les blocs
    col = enhance_organic_clarity(col, u_doom_fb, v_uv, u_tex_size);

    // 3. Mini-Bloom incandescent sur les tirs, plasmas, yeux rouges et flammes
    float lum = get_luma(col);
    float bright_threshold = max(0.0, lum - 0.72) / 0.28;
    vec3 bloom_color = col * bright_threshold * 0.35;
    col += bloom_color;

    // 4. Colorimétrie riche (Vibrance + gamma doux pour éclairer les couloirs obscurs)
    col = mix(vec3(lum), col, 1.18); // Vibrance naturelle +18%
    col = pow(clamp(col, 0.0, 1.0), vec3(0.92)); // Gamma débouchant les ombres sans délaver les noirs

    // 5. Masque de phosphore Sony BVM ultra-fin (masque optique subpixel qui sublime le pixel-art)
    // À 1080p, cela crée une texture studio broadcast ultra-précise qui élimine tout aspect baveux
    float scanline = 0.96 + 0.04 * sin(gl_FragCoord.y * 3.141592);
    float aperture = 0.97 + 0.03 * sin(gl_FragCoord.x * 2.094395); // 2pi/3 pour RVB subpixel
    col *= (scanline * aperture);

    // 6. Vignette cinématographique subtile
    vec2 sc = v_uv * 2.0 - 1.0;
    float vig = 1.0 - dot(sc, sc) * 0.07;
    col *= clamp(vig, 0.88, 1.0);

    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

pub struct DoomFpsRenderer {
    program: glow::Program,
    vao: glow::VertexArray,
    tex: glow::Texture,
    tex_w: i32,
    tex_h: i32,
    tex_size_loc: Option<glow::UniformLocation>,
    screen_size_loc: Option<glow::UniformLocation>,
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
        let tex_size_loc = gl.get_uniform_location(program, "u_tex_size");
        let screen_size_loc = gl.get_uniform_location(program, "u_screen_size");

        let vao = gl.create_vertex_array().expect("doom vao");
        let tex = gl.create_texture().expect("doom tex");
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

        Self { program, vao, tex, tex_w: 0, tex_h: 0, tex_size_loc, screen_size_loc, logged_first: false }
    }

    pub unsafe fn draw_frame(&mut self, gl: &glow::Context) {
        let mut w: i32 = 0;
        let mut h: i32 = 0;
        let ptr = dg_get_rgba_buffer(&mut w, &mut h);

        gl.viewport(0, 0, 1920, 1080);
        gl.disable(glow::DEPTH_TEST);
        gl.clear(glow::COLOR_BUFFER_BIT);

        if !ptr.is_null() && w > 0 && h > 0 && w <= 2048 && h <= 2048 {
            if !self.logged_first {
                log::info!("GAIA-DOOM-FPS : Premiere frame DOOM recue ({}x{}) avec Shaders HD FXAA+CAS", w, h);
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

            gl.use_program(Some(self.program));
            if let Some(loc) = &self.tex_size_loc {
                gl.uniform_2_f32(Some(loc), w as f32, h as f32);
            }
            if let Some(loc) = &self.screen_size_loc {
                gl.uniform_2_f32(Some(loc), 1920.0, 1080.0);
            }
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }

        gl.enable(glow::DEPTH_TEST);
    }
}
//! Pont JNI zéro-allocation en boucle pour MainActivity.java (org.gaiatv.gaia)
#[cfg(target_os = "android")]
use jni::objects::{JClass, JString};
#[cfg(target_os = "android")]
use jni::sys::jfloat;
#[cfg(target_os = "android")]
use jni::JNIEnv;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

// ============================================================================
// 0. CAPACITÉS DOLBY VISION / HDR & AUDIO eARC ATMOS (LOCK-FREE)
// ============================================================================

static HDR_CAPS_MASK: AtomicU32 = AtomicU32::new(0);
static AUDIO_CAPS_MASK: AtomicU32 = AtomicU32::new(0);
static SYS_VOL_PCT: AtomicU32 = AtomicU32::new(50);
static SYS_MUTED: AtomicBool = AtomicBool::new(false);
static PENDING_TTS: Mutex<Option<String>> = Mutex::new(None);

pub fn request_tts_speak(text: &str) {
    if let Ok(mut guard) = PENDING_TTS.lock() {
        *guard = Some(text.to_string());
    }
}

pub fn take_pending_tts() -> Option<String> {
    PENDING_TTS.lock().ok().and_then(|mut g| g.take())
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativePollTtsText<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jni::sys::jstring {
    if let Some(txt) = take_pending_tts() {
        if let Ok(js) = env.new_string(&txt) {
            return js.into_raw();
        }
    }
    std::ptr::null_mut()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AvCapabilities {
    pub dolby_vision: bool,
    pub hdr10: bool,
    pub hlg: bool,
    pub hdr10_plus: bool,
    pub earc_present: bool,
    pub dolby_digital_plus: bool,
    pub dolby_atmos: bool,
    pub truehd_dts: bool,
    pub volume_pct: u32,
    pub muted: bool,
}

impl AvCapabilities {
    pub fn from_masks(hdr_mask: u32, audio_mask: u32, volume_pct: u32, muted: bool) -> Self {
        Self {
            dolby_vision: (hdr_mask & 1) != 0,
            hdr10: (hdr_mask & 2) != 0,
            hlg: (hdr_mask & 4) != 0,
            hdr10_plus: (hdr_mask & 8) != 0,
            earc_present: (audio_mask & 1) != 0,
            dolby_digital_plus: (audio_mask & 2) != 0,
            dolby_atmos: (audio_mask & 4) != 0,
            truehd_dts: (audio_mask & 8) != 0,
            volume_pct: volume_pct.min(100),
            muted,
        }
    }

    pub const fn summary_label(self) -> &'static str {
        match (self.dolby_vision, self.hdr10, self.dolby_atmos, self.earc_present) {
            (true, _, true, _) => "Dolby Vision + HDR10 · Dolby Atmos eARC",
            (true, _, false, true) => "Dolby Vision + HDR10 · HDMI eARC",
            (true, _, false, false) => "Dolby Vision + HDR10 · Audio TV",
            (false, true, true, _) => "HDR10 · Dolby Atmos eARC",
            (false, true, false, true) => "HDR10 · HDMI eARC",
            (false, true, false, false) => "HDR10 · Audio TV",
            (false, false, true, _) => "4K · Dolby Atmos eARC",
            _ => "4K UHD · Détection HDMI/eARC prête",
        }
    }
}

#[inline]
pub fn read_av_capabilities() -> AvCapabilities {
    AvCapabilities::from_masks(
        HDR_CAPS_MASK.load(Ordering::Relaxed),
        AUDIO_CAPS_MASK.load(Ordering::Relaxed),
        SYS_VOL_PCT.load(Ordering::Relaxed),
        SYS_MUTED.load(Ordering::Relaxed),
    )
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeOnAvCapabilities(
    _env: JNIEnv,
    _class: JClass,
    hdr_mask: jni::sys::jint,
    audio_mask: jni::sys::jint,
    vol_pct: jni::sys::jint,
    muted: jni::sys::jboolean,
) {
    HDR_CAPS_MASK.store(hdr_mask.max(0) as u32, Ordering::Relaxed);
    AUDIO_CAPS_MASK.store(audio_mask.max(0) as u32, Ordering::Relaxed);
    SYS_VOL_PCT.store(vol_pct.clamp(0, 100) as u32, Ordering::Relaxed);
    SYS_MUTED.store(muted != 0, Ordering::Relaxed);
    log::info!(
        "GAIA-AV-CAPS : hdr=0x{:x} audio=0x{:x} vol={}% muted={}",
        hdr_mask, audio_mask, vol_pct, muted != 0
    );
}

// ============================================================================
// 1. AXES MANETTE XBOX ELITE SERIES 2 (LECTURE LOCK-FREE À 60 FPS)
// ============================================================================

static AXIS_LX: AtomicU32 = AtomicU32::new(0);
static AXIS_LY: AtomicU32 = AtomicU32::new(0);
static AXIS_RX: AtomicU32 = AtomicU32::new(0);
static AXIS_RY: AtomicU32 = AtomicU32::new(0);
static AXIS_LT: AtomicU32 = AtomicU32::new(0);
static AXIS_RT: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, Default)]
pub struct GamepadAxes {
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
}

#[inline]
fn deadzone(v: f32, dz: f32) -> f32 {
    if v.abs() < dz { 0.0 } else { v }
}

/// Lecture 0-alloc à chaque frame dans la boucle principale (Globe, Grille, DOOM)
#[inline]
pub fn read_gamepad_axes() -> GamepadAxes {
    GamepadAxes {
        lx: deadzone(f32::from_bits(AXIS_LX.load(Ordering::Relaxed)), 0.12),
        ly: deadzone(f32::from_bits(AXIS_LY.load(Ordering::Relaxed)), 0.12),
        rx: deadzone(f32::from_bits(AXIS_RX.load(Ordering::Relaxed)), 0.12),
        ry: deadzone(f32::from_bits(AXIS_RY.load(Ordering::Relaxed)), 0.12),
        lt: f32::from_bits(AXIS_LT.load(Ordering::Relaxed)).clamp(0.0, 1.0),
        rt: f32::from_bits(AXIS_RT.load(Ordering::Relaxed)).clamp(0.0, 1.0),
    }
}

/// Remise à zéro sécurisée lors des retours B / Retour ou déconnexions manette
pub fn reset_gamepad_axes() {
    let z = 0.0f32.to_bits();
    AXIS_LX.store(z, Ordering::Relaxed);
    AXIS_LY.store(z, Ordering::Relaxed);
    AXIS_RX.store(z, Ordering::Relaxed);
    AXIS_RY.store(z, Ordering::Relaxed);
    AXIS_LT.store(z, Ordering::Relaxed);
    AXIS_RT.store(z, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeOnGamepadAxes(
    _env: JNIEnv,
    _class: JClass,
    lx: jfloat,
    ly: jfloat,
    rx: jfloat,
    ry: jfloat,
    lt: jfloat,
    rt: jfloat,
) {
    AXIS_LX.store(lx.to_bits(), Ordering::Relaxed);
    AXIS_LY.store(ly.to_bits(), Ordering::Relaxed);
    AXIS_RX.store(rx.to_bits(), Ordering::Relaxed);
    AXIS_RY.store(ry.to_bits(), Ordering::Relaxed);
    AXIS_LT.store(lt.to_bits(), Ordering::Relaxed);
    AXIS_RT.store(rt.to_bits(), Ordering::Relaxed);
}

// ============================================================================
// 2. CATALOGUE STATIQUE DES APPS ANDROID TV & FLUX "REPRENDRE LA LECTURE"
// ============================================================================

#[derive(Clone, Copy)]
pub struct FixedEntry {
    pub label: [u8; 48],
    pub label_len: usize,
    pub target: [u8; 96],
    pub target_len: usize,
}

impl FixedEntry {
    pub const fn empty() -> Self {
        Self { label: [0; 48], label_len: 0, target: [0; 96], target_len: 0 }
    }

    pub fn set(&mut self, lbl: &str, tgt: &str) {
        let lb = lbl.as_bytes();
        let ln = lb.len().min(self.label.len());
        self.label[..ln].copy_from_slice(&lb[..ln]);
        self.label_len = ln;

        let tb = tgt.as_bytes();
        let tn = tb.len().min(self.target.len());
        self.target[..tn].copy_from_slice(&tb[..tn]);
        self.target_len = tn;
    }

    pub fn label_str(&self) -> &str {
        core::str::from_utf8(&self.label[..self.label_len]).unwrap_or("")
    }

    pub fn target_str(&self) -> &str {
        core::str::from_utf8(&self.target[..self.target_len]).unwrap_or("")
    }
}

pub static INSTALLED_APPS: Mutex<[FixedEntry; 64]> = Mutex::new([FixedEntry::empty(); 64]);
pub static INSTALLED_APPS_COUNT: AtomicUsize = AtomicUsize::new(0);

pub static WATCH_NEXT_LIST: Mutex<[FixedEntry; 8]> = Mutex::new([FixedEntry::empty(); 8]);
pub static WATCH_NEXT_COUNT: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeClearInstalledApps(
    _env: JNIEnv,
    _class: JClass,
) {
    INSTALLED_APPS_COUNT.store(0, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeClearWatchNext(
    _env: JNIEnv,
    _class: JClass,
) {
    WATCH_NEXT_COUNT.store(0, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeRegisterInstalledApp(
    mut env: JNIEnv,
    _class: JClass,
    j_label: JString,
    j_pkg: JString,
) {
    let Ok(label) = env.get_string(&j_label) else { return; };
    let Ok(pkg) = env.get_string(&j_pkg) else { return; };
    let title = label.to_string_lossy().into_owned();
    let package = pkg.to_string_lossy().into_owned();

    if let Ok(mut table) = INSTALLED_APPS.lock() {
        let idx = INSTALLED_APPS_COUNT.load(Ordering::Relaxed);
        if idx < 64 {
            table[idx].set(&title, &package);
            INSTALLED_APPS_COUNT.store(idx + 1, Ordering::Relaxed);
        }
    }
    log::info!("GAIA-APPS : {} -> {}", title, package);
}

/// Retourne la liste `(Titre, Package)` des applications Android TV installées.
pub fn get_installed_apps_snapshot() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let cnt = INSTALLED_APPS_COUNT.load(Ordering::Relaxed).min(64);
    if cnt > 0 {
        if let Ok(table) = INSTALLED_APPS.lock() {
            for slot in table.iter().take(cnt) {
                let t = slot.label_str();
                let p = slot.target_str();
                if !t.is_empty() && !p.is_empty() {
                    out.push((t.to_string(), p.to_string()));
                }
            }
        }
    }
    if out.is_empty() {
        if let Ok(raw) = std::fs::read_to_string("/data/data/org.gaiatv.gaia/files/installed_apps.txt") {
            for line in raw.lines() {
                if let Some((pkg, lbl)) = line.split_once('|') {
                    if !pkg.is_empty() && !lbl.is_empty() {
                        out.push((lbl.to_string(), pkg.to_string()));
                    }
                }
            }
        }
    }
    out
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeRegisterWatchNext(
    mut env: JNIEnv,
    _class: JClass,
    j_title: JString,
    j_uri: JString,
) {
    let Ok(title) = env.get_string(&j_title) else { return; };
    let Ok(uri) = env.get_string(&j_uri) else { return; };
    let title_str = title.to_string_lossy().into_owned();
    let uri_str = uri.to_string_lossy().into_owned();

    if let Ok(mut table) = WATCH_NEXT_LIST.lock() {
        let idx = WATCH_NEXT_COUNT.load(Ordering::Relaxed);
        if idx < 8 {
            table[idx].set(&title_str, &uri_str);
            WATCH_NEXT_COUNT.store(idx + 1, Ordering::Relaxed);
        }
    }
    log::info!("GAIA-WATCHNEXT : {} ({})", title_str, uri_str);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeStartVpn(
    mut env: JNIEnv,
    _class: JClass,
    tun_fd: jni::sys::jint,
    j_region: JString,
) {
    let reg_str = env
        .get_string(&j_region)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "qc".to_string());
    let region = crate::vpn_tunnel::VpnRegion::from_code(&reg_str);
    let mut env_opt = Some(env);
    let res = crate::vpn_tunnel::start_tunnel_with_fd(tun_fd, region, move |udp_fd| {
        if let Some(ref mut e) = env_opt {
            e.call_static_method(
                "org/gaiatv/gaia/GaiaVpnService",
                "protectSocketFd",
                "(I)Z",
                &[jni::objects::JValue::Int(udp_fd)],
            )
            .and_then(|v| v.z())
            .unwrap_or(false)
        } else {
            false
        }
    });
    if let Err(err) = res {
        log::error!("GAIA-VPN start failed: {}", err);
        crate::vpn_tunnel::set_status(region, crate::vpn_tunnel::VpnConnState::Error, err);
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_MainActivity_nativeStopVpn(
    _env: JNIEnv,
    _class: JClass,
) {
    crate::vpn_tunnel::stop_tunnel();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_av_capabilities_bitmask() {
        let caps = AvCapabilities::from_masks(0b1111, 0b0111, 68, false);
        assert!(caps.dolby_vision && caps.hdr10 && caps.hdr10_plus);
        assert!(caps.earc_present && caps.dolby_atmos && caps.dolby_digital_plus);
        assert_eq!(caps.volume_pct, 68);
        assert_eq!(caps.summary_label(), "Dolby Vision + HDR10 · Dolby Atmos eARC");
    }
}

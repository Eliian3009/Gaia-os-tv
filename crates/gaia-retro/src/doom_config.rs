//! GAIA-TV OS — Configuration temps réel du moteur maison GAIA-GZDoom.
//! Paramètres atomiques zéro-lock partagés entre le renderer GLES 3.0, le mixeur SFX et WebRemote `:8080`.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;

/// Modes de rendu GZDoom commutables en direct :
/// - `0` : GZDoom Modern (PBR + ACES Bloom + Caustiques + xBR)
/// - `1` : GZDoom Hardware 3D Natif (GLES 3.0 1080p60 + Freelook + Lumières dynamiques + Brouillard)
/// - `2` : Vanilla Pixel-Sharp 1080p
/// - `3` : CRT Arcade PowerVR (scanlines + phosphore)
pub const RENDER_MODE_MODERN: u8 = 0;
pub const RENDER_MODE_3D_HARDWARE: u8 = 1;
pub const RENDER_MODE_PIXEL_SHARP: u8 = 2;
pub const RENDER_MODE_CRT: u8 = 3;

static RENDER_MODE: AtomicU8 = AtomicU8::new(RENDER_MODE_MODERN);
static FOV_DEG: AtomicU8 = AtomicU8::new(90);
static CROSSHAIR_STYLE: AtomicU8 = AtomicU8::new(1); // 0=Off, 1=Croix verte, 2=Point cyan, 3=Cercle tactique
static BLOOM_PCT: AtomicU8 = AtomicU8::new(45);
static GAMMA_PCT: AtomicU8 = AtomicU8::new(105);
static SFX_VOL_PCT: AtomicU8 = AtomicU8::new(85);
static FREELOOK_ENABLED: AtomicBool = AtomicBool::new(true);
static WIDESCREEN_ENABLED: AtomicBool = AtomicBool::new(true);
static DYN_LIGHTS_ENABLED: AtomicBool = AtomicBool::new(true);
static FOG_ENABLED: AtomicBool = AtomicBool::new(true);
static MINIMAP_OVERLAY: AtomicBool = AtomicBool::new(true);

static ACTIVE_MAP_NAME: Mutex<Option<String>> = Mutex::new(None);
static PENDING_3D_MAP_SWITCH: Mutex<Option<String>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoomEngineConfig {
    pub render_mode: u8,
    pub fov_deg: u8,
    pub crosshair: u8,
    pub bloom_pct: u8,
    pub gamma_pct: u8,
    pub sfx_vol_pct: u8,
    pub freelook: bool,
    pub widescreen: bool,
    pub dyn_lights: bool,
    pub fog: bool,
    pub minimap: bool,
    pub active_map: String,
}

pub fn render_mode_label(mode: u8) -> &'static str {
    match mode {
        RENDER_MODE_MODERN => "GZDoom Modern PBR+Bloom",
        RENDER_MODE_3D_HARDWARE => "GZDoom 3D Hardware GLES3",
        RENDER_MODE_PIXEL_SHARP => "Vanilla Pixel-Sharp 1080p",
        RENDER_MODE_CRT => "CRT Arcade PowerVR",
        _ => "GZDoom Modern PBR+Bloom",
    }
}

pub fn snapshot() -> DoomEngineConfig {
    let active_map = ACTIVE_MAP_NAME
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| "E1M1".to_string());
    DoomEngineConfig {
        render_mode: RENDER_MODE.load(Ordering::Relaxed),
        fov_deg: FOV_DEG.load(Ordering::Relaxed),
        crosshair: CROSSHAIR_STYLE.load(Ordering::Relaxed),
        bloom_pct: BLOOM_PCT.load(Ordering::Relaxed),
        gamma_pct: GAMMA_PCT.load(Ordering::Relaxed),
        sfx_vol_pct: SFX_VOL_PCT.load(Ordering::Relaxed),
        freelook: FREELOOK_ENABLED.load(Ordering::Relaxed),
        widescreen: WIDESCREEN_ENABLED.load(Ordering::Relaxed),
        dyn_lights: DYN_LIGHTS_ENABLED.load(Ordering::Relaxed),
        fog: FOG_ENABLED.load(Ordering::Relaxed),
        minimap: MINIMAP_OVERLAY.load(Ordering::Relaxed),
        active_map,
    }
}

pub fn set_render_mode(mode: u8) {
    RENDER_MODE.store(mode.min(3), Ordering::Relaxed);
}

pub fn cycle_render_mode() -> u8 {
    let next = (RENDER_MODE.load(Ordering::Relaxed) + 1) % 4;
    RENDER_MODE.store(next, Ordering::Relaxed);
    next
}

pub fn get_render_mode() -> u8 {
    RENDER_MODE.load(Ordering::Relaxed)
}

pub fn set_fov_deg(fov: u8) {
    FOV_DEG.store(fov.clamp(65, 115), Ordering::Relaxed);
}

pub fn get_fov_deg() -> u8 {
    FOV_DEG.load(Ordering::Relaxed)
}

pub fn set_crosshair(style: u8) {
    CROSSHAIR_STYLE.store(style.min(3), Ordering::Relaxed);
}

pub fn get_crosshair() -> u8 {
    CROSSHAIR_STYLE.load(Ordering::Relaxed)
}

pub fn set_bloom_pct(pct: u8) {
    BLOOM_PCT.store(pct.min(100), Ordering::Relaxed);
}

pub fn get_bloom_pct() -> u8 {
    BLOOM_PCT.load(Ordering::Relaxed)
}

pub fn set_gamma_pct(pct: u8) {
    GAMMA_PCT.store(pct.clamp(70, 160), Ordering::Relaxed);
}

pub fn get_gamma_pct() -> u8 {
    GAMMA_PCT.load(Ordering::Relaxed)
}

pub fn set_sfx_vol_pct(pct: u8) {
    SFX_VOL_PCT.store(pct.min(100), Ordering::Relaxed);
}

pub fn get_sfx_vol_pct() -> u8 {
    SFX_VOL_PCT.load(Ordering::Relaxed)
}

pub fn set_freelook(v: bool) {
    FREELOOK_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_freelook() -> bool {
    FREELOOK_ENABLED.load(Ordering::Relaxed)
}

pub fn set_widescreen(v: bool) {
    WIDESCREEN_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_widescreen() -> bool {
    WIDESCREEN_ENABLED.load(Ordering::Relaxed)
}

pub fn set_dyn_lights(v: bool) {
    DYN_LIGHTS_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_dyn_lights() -> bool {
    DYN_LIGHTS_ENABLED.load(Ordering::Relaxed)
}

pub fn set_fog(v: bool) {
    FOG_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_fog() -> bool {
    FOG_ENABLED.load(Ordering::Relaxed)
}

pub fn set_minimap(v: bool) {
    MINIMAP_OVERLAY.store(v, Ordering::Relaxed);
}

pub fn is_minimap() -> bool {
    MINIMAP_OVERLAY.load(Ordering::Relaxed)
}

pub fn request_3d_map(map_name: &str) {
    let clean: String = map_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(8)
        .collect::<String>()
        .to_ascii_uppercase();
    if clean.is_empty() {
        return;
    }
    if let Ok(mut g) = ACTIVE_MAP_NAME.lock() {
        *g = Some(clean.clone());
    }
    if let Ok(mut g) = PENDING_3D_MAP_SWITCH.lock() {
        *g = Some(clean);
    }
}

pub fn take_pending_3d_map() -> Option<String> {
    PENDING_3D_MAP_SWITCH.lock().ok().and_then(|mut g| g.take())
}

pub fn set_active_map_label(map_name: &str) {
    if let Ok(mut g) = ACTIVE_MAP_NAME.lock() {
        *g = Some(map_name.to_ascii_uppercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_clamps_bounds_and_cycles_render_modes() {
        set_render_mode(0);
        assert_eq!(cycle_render_mode(), 1);
        assert_eq!(render_mode_label(1), "GZDoom 3D Hardware GLES3");
        set_fov_deg(200);
        assert_eq!(get_fov_deg(), 115);
        set_fov_deg(20);
        assert_eq!(get_fov_deg(), 65);
        set_fov_deg(90);
        set_gamma_pct(250);
        assert_eq!(get_gamma_pct(), 160);
        set_gamma_pct(105);
        set_render_mode(0);

        request_3d_map("map01!@#");
        assert_eq!(take_pending_3d_map().as_deref(), Some("MAP01"));
        assert!(take_pending_3d_map().is_none());
    }
}

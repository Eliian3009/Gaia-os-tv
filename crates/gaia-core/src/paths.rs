//! GAIA-TV OS — Source unique des chemins de stockage interne (`paths.rs`, Lot 8.9).
//! Centralise `/data/data/org.gaiatv.gaia` et permet la surcharge via `GAIA_FILES_DIR`
//! / `GAIA_APP_ROOT` / `GAIA_CACHE_DIR` pour `gaia-pc` et les tests unitaires sur hôte.

use std::path::PathBuf;
use std::sync::OnceLock;

pub const ANDROID_APP_ROOT: &str = "/data/data/org.gaiatv.gaia";
pub const ANDROID_APP_ROOT_SLASH: &str = "/data/data/org.gaiatv.gaia/";
pub const ANDROID_FILES_DIR: &str = "/data/data/org.gaiatv.gaia/files";
pub const ANDROID_CACHE_DIR: &str = "/data/data/org.gaiatv.gaia/cache";
pub const ANDROID_WADS_DIR: &str = "/data/data/org.gaiatv.gaia/files/wads";
pub const ANDROID_PHOTOS_DIR: &str = "/data/data/org.gaiatv.gaia/files/photos";
pub const ANDROID_STATES_DIR: &str = "/data/data/org.gaiatv.gaia/files/states";
pub const ANDROID_SHADER_CACHE_DIR: &str = "/data/data/org.gaiatv.gaia/files/shader_cache";
pub const ANDROID_CACHE_APKS_DIR: &str = "/data/data/org.gaiatv.gaia/files/cache_apks";
pub const ANDROID_DOOM_SAVES_DIR: &str = "/data/data/org.gaiatv.gaia/files/doom_saves";
pub const ANDROID_DIURNAL_DIR: &str = "/data/data/org.gaiatv.gaia/files/diurnal";
pub const CONFIG_PHASES_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_phases.cfg";
pub const CONFIG_GAIA_PATH: &str = "/data/data/org.gaiatv.gaia/files/config.gaia";
pub const WAD_DOOM1: &str = "/data/data/org.gaiatv.gaia/files/wads/DOOM.WAD";
pub const WAD_DOOM2: &str = "/data/data/org.gaiatv.gaia/files/wads/DOOM2.WAD";
pub const WAD_PLUTONIA: &str = "/data/data/org.gaiatv.gaia/files/wads/PLUTONIA.WAD";
pub const WAD_TNT: &str = "/data/data/org.gaiatv.gaia/files/wads/TNT.WAD";
pub const WAD_HERETIC: &str = "/data/data/org.gaiatv.gaia/files/wads/HERETIC.WAD";
pub const WAD_HEXEN: &str = "/data/data/org.gaiatv.gaia/files/wads/HEXEN.WAD";
pub const WAD_FREEDOOM1: &str = "/data/data/org.gaiatv.gaia/files/wads/FREEDOOM1.WAD";
pub const ASSET_SLATE_RAW: &str = "/data/data/org.gaiatv.gaia/files/assets/slate_v1_1280x720.raw_rgba";
pub const ASSET_MANGA_ICONS_RAW: &str = "/data/data/org.gaiatv.gaia/files/assets/manga_brush_icons.raw_rgba";
pub const ASSET_VIDEO_POSTERS_RAW: &str = "/data/data/org.gaiatv.gaia/files/assets/video_posters.raw_rgba";
pub const EARTH_DAY_ETC2: &str = "/data/data/org.gaiatv.gaia/files/earth_day_1024x512.etc2";
pub const EARTH_NIGHT_ETC2: &str = "/data/data/org.gaiatv.gaia/files/earth_night_1024x512.etc2";
pub const AXIS_CMD_PATH: &str = "/data/data/org.gaiatv.gaia/files/axis_cmd.txt";
pub const LAUNCH_CMD_PATH: &str = "/data/data/org.gaiatv.gaia/files/launch_cmd.txt";
pub const REMOTE_CMD_PATH: &str = "/data/data/org.gaiatv.gaia/files/remote_cmd.txt";
pub const FAVORITES_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_favorites.txt";
pub const PIN_FILE_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_pin.txt";
pub const HA_CONFIG_PATH: &str = "/data/data/org.gaiatv.gaia/files/ha_config.txt";
pub const HA_TEMP_PATH: &str = "/data/data/org.gaiatv.gaia/files/ha_temp.txt";
pub const POSTIT_PATH: &str = "/data/data/org.gaiatv.gaia/files/postit.txt";
pub const INSTALLED_APPS_PATH: &str = "/data/data/org.gaiatv.gaia/files/installed_apps.txt";
pub const BOOT_TARGET_PATH: &str = "/data/data/org.gaiatv.gaia/files/boot_target.txt";
pub const WATCH_NEXT_PATH: &str = "/data/data/org.gaiatv.gaia/files/watch_next.txt";
pub const NEWS_LIVE_V2_PATH: &str = "/data/data/org.gaiatv.gaia/files/news_live_v2.txt";
pub const STORE_STATUS_PATH: &str = "/data/data/org.gaiatv.gaia/files/store_status.json";
pub const HDMI_INPUTS_PATH: &str = "/data/data/org.gaiatv.gaia/files/hdmi_inputs.txt";
pub const HDMI_BRAND_PATH: &str = "/data/data/org.gaiatv.gaia/files/hdmi_brand.txt";
pub const MODULES90_BIN_PATH: &str = "/data/data/org.gaiatv.gaia/files/modules90.bin";
pub const NOW_PLAYING_PATH: &str = "/data/data/org.gaiatv.gaia/files/now_playing.txt";
pub const CLIPBOARD_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_clipboard.txt";
pub const SHOP_LIST_PATH: &str = "/data/data/org.gaiatv.gaia/files/shop_list.txt";
pub const CHORES_LIST_PATH: &str = "/data/data/org.gaiatv.gaia/files/chores_list.txt";
pub const IPTV_CUSTOM_PATH: &str = "/data/data/org.gaiatv.gaia/files/iptv_custom.m3u";
pub const WOL_MAC_PATH: &str = "/data/data/org.gaiatv.gaia/files/wol_mac.txt";
pub const GEMINI_KEY_PATH: &str = "/data/data/org.gaiatv.gaia/files/gemini_key.txt";
pub const RECENT_TARGETS_PATH: &str = "/data/data/org.gaiatv.gaia/files/recent_targets.txt";
pub const WLED_IP_PATH: &str = "/data/data/org.gaiatv.gaia/files/wled_ip.txt";
pub const AUTORUN_WAD_PATH: &str = "/data/data/org.gaiatv.gaia/files/autorun_wad.txt";
pub const TILE_PREFS_PATH: &str = "/data/data/org.gaiatv.gaia/files/tile_prefs.txt";
pub const GAIA_PREFS_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_prefs.txt";
pub const ACCOUNTS_PATH: &str = "/data/data/org.gaiatv.gaia/files/accounts.txt";
pub const APP_ICONS_ATLAS_PATH: &str = "/data/data/org.gaiatv.gaia/files/app_icons_atlas.rgba";
pub const VPN_FR_CONF_PATH: &str = "/data/data/org.gaiatv.gaia/files/vpn_fr.conf";
pub const VPN_QC_CONF_PATH: &str = "/data/data/org.gaiatv.gaia/files/vpn_qc.conf";
pub const MODULE_LINKS_PATH: &str = "/data/data/org.gaiatv.gaia/files/module_links.txt";
pub const GAIA_STATE_BIN_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_state.bin";
pub const REAL_DB_BIN_PATH: &str = "/data/data/org.gaiatv.gaia/files/gaia_real_db_512x8.bin";
pub const WEATHER_LIVE_PATH: &str = "/data/data/org.gaiatv.gaia/files/weather_live.txt";
pub const CALENDAR_LIVE_PATH: &str = "/data/data/org.gaiatv.gaia/files/calendar_live.txt";
pub const AIR_QUALITY_LIVE_PATH: &str = "/data/data/org.gaiatv.gaia/files/air_quality_live.txt";
pub const TV_STATUS_PATH: &str = "/data/data/org.gaiatv.gaia/files/tv_status.txt";
pub const LAST_TARGET_PATH: &str = "/data/data/org.gaiatv.gaia/files/last_target.txt";

static APP_ROOT_OVERRIDE: OnceLock<String> = OnceLock::new();
static FILES_DIR_OVERRIDE: OnceLock<String> = OnceLock::new();
static CACHE_DIR_OVERRIDE: OnceLock<String> = OnceLock::new();

#[inline]
pub fn app_root() -> &'static str {
    APP_ROOT_OVERRIDE
        .get_or_init(|| {
            std::env::var("GAIA_APP_ROOT")
                .ok()
                .map(|s| s.trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ANDROID_APP_ROOT.to_string())
        })
        .as_str()
}

#[inline]
pub fn files_dir() -> &'static str {
    FILES_DIR_OVERRIDE
        .get_or_init(|| {
            std::env::var("GAIA_FILES_DIR")
                .ok()
                .map(|s| s.trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ANDROID_FILES_DIR.to_string())
        })
        .as_str()
}

#[inline]
pub fn cache_dir() -> &'static str {
    CACHE_DIR_OVERRIDE
        .get_or_init(|| {
            std::env::var("GAIA_CACHE_DIR")
                .ok()
                .map(|s| s.trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ANDROID_CACHE_DIR.to_string())
        })
        .as_str()
}

/// Construit un chemin complet sous `files_dir()` (ex: `file_path("gaia_pin.txt")`).
#[inline]
pub fn file_path(rel: &str) -> String {
    let clean = rel.trim_start_matches('/');
    if clean.is_empty() {
        files_dir().to_string()
    } else {
        format!("{}/{}", files_dir(), clean)
    }
}

/// Construit un `PathBuf` sous `files_dir()`.
#[inline]
pub fn file_path_buf(rel: &str) -> PathBuf {
    PathBuf::from(file_path(rel))
}

/// Construit un chemin WAD interne sous `files_dir()/wads/<name>`.
#[inline]
pub fn wad_path(name: &str) -> String {
    let clean = name.trim_start_matches('/');
    if clean.is_empty() {
        format!("{}/wads", files_dir())
    } else {
        format!("{}/wads/{}", files_dir(), clean)
    }
}

/// Sur Android retourne `file_path(rel)` ; sur PC/tests retourne `file_path(rel)` si
/// `GAIA_FILES_DIR` est défini, sinon le chemin relatif local `rel`.
#[inline]
pub fn host_or_android_file(rel: &str) -> String {
    #[cfg(target_os = "android")]
    {
        file_path(rel)
    }
    #[cfg(not(target_os = "android"))]
    {
        if std::env::var_os("GAIA_FILES_DIR").is_some() {
            file_path(rel)
        } else {
            rel.trim_start_matches('/').to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_expected_internal_paths() {
        let p = file_path("gaia_pin.txt");
        assert!(p.ends_with("/gaia_pin.txt"));
        let w = wad_path("DOOM.WAD");
        assert!(w.ends_with("/wads/DOOM.WAD"));
        let root_w = wad_path("");
        assert!(root_w.ends_with("/wads"));
    }
}

//! Handlers HTTP GAIA-GZDoom (`src/http/handlers/doom.rs`, Étapes 1–3).
//! Expose le contrôle temps réel du moteur maison (modes PBR/3D Hardware/Pixel-Sharp/CRT,
//! FOV, crosshair, bloom, gamma, SFX DMX, freelook, widescreen, gestionnaire PWAD/PK3/DEH
//! avec détecteur ZScript/UDMF/ACS, quicksave/quickload et changement de carte 3D).

use crate::http::request::Request;
use crate::http::response::Response;
use gaia_retro::{doom_config, doom_mods};
use std::path::Path;

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn mod_dirs_and_order() -> (String, String, String) {
    let base = crate::paths::files_dir();
    (
        format!("{}/wads", base),
        format!("{}/mods", base),
        format!("{}/doom_load_order.txt", base),
    )
}

const EXT_WADS_DIR: &str = "/sdcard/Android/data/org.gaiatv.gaia/files/wads";

/// `GET /api/doom/status` (public, lecture seule).
pub fn handle_doom_status() -> Response {
    let cfg = doom_config::snapshot();
    let (wads_d, mods_d, order_f) = mod_dirs_and_order();
    let mods = doom_mods::scan_doom_mods(
        &[Path::new(&wads_d), Path::new(&mods_d), Path::new(EXT_WADS_DIR)],
        Path::new(&order_f),
    );
    let enabled_count = mods.iter().filter(|m| m.enabled).count();
    let ext_count = mods.iter().filter(|m| m.requires_external_gzdoom()).count();
    let sfx_loaded = crate::doom_sfx::loaded_count();
    let sfx_played = crate::doom_sfx::triggered_total();
    let (health, ammo, kills, pickups) = crate::doom_3d::stats_snapshot();

    let body = format!(
        "{{\"ok\":true,\"engine\":\"GAIA-GZDoom\",\"render_mode\":{},\"render_mode_label\":\"{}\",\"fov_deg\":{},\"crosshair\":{},\"bloom_pct\":{},\"gamma_pct\":{},\"sfx_vol_pct\":{},\"freelook\":{},\"widescreen\":{},\"dyn_lights\":{},\"fog\":{},\"minimap\":{},\"active_map\":\"{}\",\"sfx_loaded\":{},\"sfx_played\":{},\"mods_total\":{},\"mods_enabled\":{},\"mods_external_gzdoom\":{},\"health\":{},\"ammo\":{},\"kills\":{},\"pickups\":{}}}",
        cfg.render_mode,
        doom_config::render_mode_label(cfg.render_mode),
        cfg.fov_deg,
        cfg.crosshair,
        cfg.bloom_pct,
        cfg.gamma_pct,
        cfg.sfx_vol_pct,
        cfg.freelook,
        cfg.widescreen,
        cfg.dyn_lights,
        cfg.fog,
        cfg.minimap,
        json_esc(&cfg.active_map),
        sfx_loaded,
        sfx_played,
        mods.len(),
        enabled_count,
        ext_count,
        health,
        ammo,
        kills,
        pickups,
    );
    Response::json_ok(body)
}

/// `GET /api/doom/config` (mutating) : applique les paramètres GZDoom en direct.
pub fn handle_doom_config(req: &Request) -> Response {
    if let Some(v) = req.query_param("render_mode").and_then(|s| s.parse::<u8>().ok()) {
        doom_config::set_render_mode(v);
    }
    if let Some(v) = req.query_param("fov").and_then(|s| s.parse::<u8>().ok()) {
        doom_config::set_fov_deg(v);
    }
    if let Some(v) = req.query_param("crosshair").and_then(|s| s.parse::<u8>().ok()) {
        doom_config::set_crosshair(v);
    }
    if let Some(v) = req.query_param("bloom").and_then(|s| s.parse::<u8>().ok()) {
        doom_config::set_bloom_pct(v);
    }
    if let Some(v) = req.query_param("gamma").and_then(|s| s.parse::<u8>().ok()) {
        doom_config::set_gamma_pct(v);
    }
    if let Some(v) = req.query_param("sfx_vol").and_then(|s| s.parse::<u8>().ok()) {
        doom_config::set_sfx_vol_pct(v);
    }
    if let Some(v) = req.query_param("freelook") {
        doom_config::set_freelook(v == "1" || v.eq_ignore_ascii_case("true"));
    }
    if let Some(v) = req.query_param("widescreen") {
        doom_config::set_widescreen(v == "1" || v.eq_ignore_ascii_case("true"));
    }
    if let Some(v) = req.query_param("dyn_lights") {
        doom_config::set_dyn_lights(v == "1" || v.eq_ignore_ascii_case("true"));
    }
    if let Some(v) = req.query_param("fog") {
        doom_config::set_fog(v == "1" || v.eq_ignore_ascii_case("true"));
    }
    if let Some(v) = req.query_param("minimap") {
        doom_config::set_minimap(v == "1" || v.eq_ignore_ascii_case("true"));
    }

    let cfg = doom_config::snapshot();
    crate::notif_toast::push(
        &format!(
            "[GZDoom] {} · FOV {}°",
            doom_config::render_mode_label(cfg.render_mode),
            cfg.fov_deg
        ),
        crate::notif_toast::NotifKind::Info,
    );
    handle_doom_status()
}

/// `GET /api/doom/mods` (lecture seule) : liste IWAD/PWAD/PK3/DEH avec analyse ZScript/UDMF/ACS.
pub fn handle_doom_mods() -> Response {
    let (wads_d, mods_d, order_f) = mod_dirs_and_order();
    let mods = doom_mods::scan_doom_mods(
        &[Path::new(&wads_d), Path::new(&mods_d), Path::new(EXT_WADS_DIR)],
        Path::new(&order_f),
    );
    let mut items = Vec::with_capacity(mods.len());
    for m in &mods {
        let maps_json: Vec<String> = m.maps.iter().take(16).map(|x| format!("\"{}\"", json_esc(x))).collect();
        items.push(format!(
            "{{\"filename\":\"{}\",\"format\":\"{}\",\"size_kb\":{},\"compat\":\"{}\",\"requires_external_gzdoom\":{},\"reason\":\"{}\",\"enabled\":{},\"maps\":[{}]}}",
            json_esc(&m.filename),
            m.format.as_str(),
            m.size_bytes / 1024,
            m.compat.as_str(),
            m.requires_external_gzdoom(),
            json_esc(&m.reason_summary()),
            m.enabled,
            maps_json.join(","),
        ));
    }
    Response::json_ok(format!("{{\"ok\":true,\"mods\":[{}]}}", items.join(",")))
}

/// `GET /api/doom/mods/toggle?name=...` (mutating) : active/désactive un mod dans le load-order.
pub fn handle_doom_mods_toggle(req: &Request) -> Response {
    let name = req.query_param("name").unwrap_or("").trim();
    if name.is_empty() {
        return Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"missing_name\"}");
    }
    let (_, _, order_f) = mod_dirs_and_order();
    match doom_mods::toggle_mod_enabled(Path::new(&order_f), name) {
        Ok(enabled) => {
            crate::notif_toast::push(
                &format!("[GZDoom] Mod {} : {}", name, if enabled { "ON" } else { "OFF" }),
                crate::notif_toast::NotifKind::Success,
            );
            Response::json_ok(format!(
                "{{\"ok\":true,\"filename\":\"{}\",\"enabled\":{}}}",
                json_esc(name),
                enabled
            ))
        }
        Err(e) => Response::json(
            "400 Bad Request",
            format!("{{\"ok\":false,\"error\":\"{}\"}}", json_esc(&e)),
        ),
    }
}

/// `GET /api/doom/map?name=E1M1&mode3d=1` (mutating) : charge une carte 3D et bascule optionnellement en 3D Hardware.
pub fn handle_doom_map(req: &Request) -> Response {
    let map = req.query_param("name").unwrap_or("E1M1");
    doom_config::request_3d_map(map);
    let enter_3d = req.query_param("mode3d").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
    if enter_3d {
        doom_config::set_render_mode(doom_config::RENDER_MODE_3D_HARDWARE);
        #[cfg(target_os = "android")]
        crate::doom_fps::request_enter_3d_mode();
    }
    crate::notif_toast::push(
        &format!("[GZDoom 3D] Carte {} prête", map.to_ascii_uppercase()),
        crate::notif_toast::NotifKind::Info,
    );
    Response::json_ok(format!(
        "{{\"ok\":true,\"map\":\"{}\",\"mode3d\":{}}}",
        json_esc(&map.to_ascii_uppercase()),
        enter_3d
    ))
}

/// `GET /api/doom/quicksave` (mutating) : sauvegarde rapide F6.
pub fn handle_doom_quicksave() -> Response {
    #[cfg(target_os = "android")]
    crate::doom_fps::pulse_quicksave();
    Response::json_ok("{\"ok\":true,\"action\":\"quicksave\"}")
}

/// `GET /api/doom/quickload` (mutating) : rechargement rapide F9.
pub fn handle_doom_quickload() -> Response {
    #[cfg(target_os = "android")]
    crate::doom_fps::pulse_quickload();
    Response::json_ok("{\"ok\":true,\"action\":\"quickload\"}")
}

/// `GET /api/doom/external?mod=...` (mutating) : routage Étape 3 vers GZDoom / Delta Touch Android pour ZScript/UDMF.
pub fn handle_doom_external_route(req: &Request) -> Response {
    let mod_name = req.query_param("mod").unwrap_or("ZScript/PK3");
    #[cfg(target_os = "android")]
    {
        crate::ipc_ram::send_abstract_ipc("APP:com.opentouchgaming.deltatouch,com.beloko.idtech.gzdoom");
    }
    crate::notif_toast::push(
        &format!("[GZDoom Ext] Routage {} -> Delta Touch / GZDoom", mod_name),
        crate::notif_toast::NotifKind::Info,
    );
    Response::json_ok(format!(
        "{{\"ok\":true,\"routed\":\"external_gzdoom\",\"mod\":\"{}\"}}",
        json_esc(mod_name)
    ))
}

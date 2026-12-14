//! Handlers typés : Navigation D-Pad, Scènes, Globe 3D, Convars & Accueil HTML (`src/http/handlers/nav.rs`).

use crate::http::request::Request;
use crate::http::response::Response;
use crate::*;
use std::sync::atomic::Ordering;

pub fn handle_home_html(req: &Request, tv_ip: &str) -> Response {
    let temp = read_realtek_soc_temp_celsius();
    let free_ram = read_real_free_ram_mb();
    let (h, m, _, _tide, sun_el) = get_quebec_hm_and_solar();

    let mut game_buttons = String::with_capacity(4096);
    for (i, item) in crate::app_grid::GAME_HUB_ITEMS.iter().enumerate() {
        let col = if item.category.contains("CLOUD") {
            "#107c10"
        } else if item.category.contains("FPS") {
            "#ff4422"
        } else if item.category.contains("AVENTURE") || item.category.contains("PLATEFORME") {
            "#22cc66"
        } else if item.category.contains("COURSE") {
            "#ffaa00"
        } else if item.category.contains("RPG") {
            "#9955ff"
        } else {
            "#00aaff"
        };
        game_buttons.push_str(&format!(
            "<button class='gbtn' onclick=\"fetch('/launch/game/{}')\" style='border-left:4px solid {}'><b>{}</b><small>{}</small></button>",
            i, col, item.title, item.category
        ));
    }

    let (rec_title, rec_sub) = crate::chalkboard_news::ContinentId::recommend_media_for_hour(h as u8);
    let body = crate::web_remote_html::render_remote_page(
        h,
        m,
        temp,
        free_ram,
        sun_el,
        rec_title,
        rec_sub,
        tv_ip,
        &game_buttons,
    );
    let resp = Response::html(body);
    // Lot 13.17 : jeton d'appairage QR à usage unique (?pair=<token> -> cookie de session sans PIN)
    if let Some(pair_tok) = req.query_param("pair") {
        if let Some(session_tok) = gaia_core::auth_pin::consume_pairing_token(pair_tok) {
            return resp.with_header(
                "Set-Cookie",
                format!(
                    "gaia_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
                    session_tok,
                    gaia_core::auth_pin::SESSION_MAX_AGE_SECS
                ),
            );
        }
    }
    resp
}

pub fn handle_nav_cmd(code: u32) -> Response {
    REMOTE_PENDING_CMD.store(code, Ordering::Relaxed);
    Response::json_ok(format!("{{\"ok\":true,\"cmd\":{}}}", code))
}

pub fn handle_nav_home() -> Response {
    REMOTE_PENDING_CMD.store(9, Ordering::Relaxed);
    Response::json_ok("{\"ok\":true,\"cmd\":\"home\"}")
}

pub fn handle_nav_hdmi(port: u8) -> Response {
    crate::ipc_ram::send_abstract_ipc(&format!("HDMI:HDMI{}", port));
    Response::json_ok(format!("{{\"ok\":true,\"hdmi\":{}}}", port))
}

pub fn handle_country_idx(param: &str) -> Response {
    if let Ok(idx) = param.parse::<u32>() {
        if idx < 24 {
            REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
            return Response::json_ok(format!("{{\"ok\":true,\"country\":{}}}", idx));
        }
    }
    Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"invalid_country\"}")
}

pub fn handle_worldmap_continent(param: &str) -> Response {
    if let Ok(idx) = param.parse::<u32>() {
        if idx < 6 {
            REMOTE_PENDING_CMD.store(40 + idx, Ordering::Relaxed);
            return Response::json_ok(format!("{{\"ok\":true,\"continent\":{}}}", idx));
        }
    }
    Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"invalid_continent\"}")
}

pub fn handle_solar(req: &Request) -> Response {
    if let Some(c) = req.query_param("country").and_then(|v| v.parse::<u32>().ok()) {
        if c < 24 {
            REMOTE_PENDING_CMD.store(100 + c, Ordering::Relaxed);
        }
    } else if req.query_param("mode") == Some("system") {
        REMOTE_PENDING_CMD.store(31, Ordering::Relaxed);
    } else if req.query_param("mode") == Some("earth") {
        REMOTE_PENDING_CMD.store(32, Ordering::Relaxed);
    } else if req.query_param("iss") == Some("1") {
        REMOTE_PENDING_CMD.store(33, Ordering::Relaxed);
    } else if req.query_param("iss") == Some("0") {
        REMOTE_PENDING_CMD.store(34, Ordering::Relaxed);
    } else if let Some(ts) = req.query_param("timescale").and_then(|v| v.parse::<u32>().ok()) {
        REMOTE_PENDING_CMD.store(200 + ts.min(5000), Ordering::Relaxed);
    } else {
        REMOTE_PENDING_CMD.store(24, Ordering::Relaxed);
    }
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_cmd_legacy(req: &Request) -> Response {
    match req.query_param("scene") {
        Some("globe") => REMOTE_PENDING_CMD.store(24, Ordering::Relaxed),
        Some("games") => REMOTE_PENDING_CMD.store(14, Ordering::Relaxed),
        Some("doom") => REMOTE_PENDING_CMD.store(10, Ordering::Relaxed),
        _ => {}
    }
    match req.query_param("action") {
        Some("next") => REMOTE_PENDING_CMD.store(2, Ordering::Relaxed),
        Some("prev") => REMOTE_PENDING_CMD.store(1, Ordering::Relaxed),
        Some("select") => REMOTE_PENDING_CMD.store(5, Ordering::Relaxed),
        Some("back") => REMOTE_PENDING_CMD.store(9, Ordering::Relaxed),
        _ => {}
    }
    match req.query_param("mode") {
        Some("system") => REMOTE_PENDING_CMD.store(31, Ordering::Relaxed),
        Some("earth") => REMOTE_PENDING_CMD.store(32, Ordering::Relaxed),
        _ => {}
    }
    if req.query_param("iss") == Some("1") {
        REMOTE_PENDING_CMD.store(33, Ordering::Relaxed);
    }
    if req.query_param("quality") == Some("fluid") {
        REMOTE_PENDING_CMD.store(12, Ordering::Relaxed);
    }
    if req.query_param("night") == Some("toggle") {
        REMOTE_PENDING_CMD.store(19, Ordering::Relaxed);
    }
    if let Some(code) = req.query_param("c").and_then(|v| v.parse::<u32>().ok()) {
        let mapped = match code {
            19 => 3,
            20 => 4,
            21 => 1,
            22 => 2,
            23 | 96 | 99 => 5,
            97 | 4 => 9,
            100 => 24,
            x if x <= 33 => x,
            _ => 0,
        };
        if mapped > 0 {
            REMOTE_PENDING_CMD.store(mapped, Ordering::Relaxed);
        }
    }
    if let Some(idx) = req.query_param("country").and_then(|v| v.parse::<u32>().ok()) {
        if idx < 24 {
            REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
        }
    }
    if let Some(v) = req.query_param("vol").and_then(|s| s.parse::<u8>().ok()) {
        crate::audio::set_master_volume_pct(v);
    }
    let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
    let cid = GLOBE_COUNTRY_ATOMIC.load(Ordering::Relaxed);
    Response::json_ok(format!(
        "{{\"os\":\"GAIA-TV\",\"temp_c\":{:.1},\"ram_mb\":{},\"country_idx\":{}}}",
        temp, free_ram, cid
    ))
}

pub fn handle_resume_legacy() -> Response {
    REMOTE_PENDING_CMD.store(36, Ordering::Relaxed);
    Response::json_ok("{\"ok\":true,\"msg\":\"Reprise demandee\"}")
}

pub fn handle_calib_toggle() -> Response {
    let prev = crate::renderer::CALIB_PATTERN_MODE.load(Ordering::Relaxed);
    let next = (prev + 1) % 3;
    crate::renderer::CALIB_PATTERN_MODE.store(next, Ordering::Relaxed);
    let label = match next {
        1 => "HDR 10-step + RGBW",
        2 => "Grille 4K",
        _ => "Désactivée",
    };
    Response::json_ok(format!(
        "{{\"ok\":true,\"calib_mode\":{},\"label\":\"{}\"}}",
        next, label
    ))
}

pub fn handle_convar(req: &Request) -> Response {
    let c_name = req.query_param("set").unwrap_or("");
    let c_val = req.query_param("val").unwrap_or("");
    let status_msg = crate::convars::apply_convar(c_name, c_val);
    Response::json_ok(format!("{{\"ok\":true,\"msg\":\"{}\"}}", status_msg))
}

pub fn handle_launch_game(param: &str) -> Response {
    if let Ok(idx) = param.parse::<u32>() {
        REMOTE_GAME_LAUNCH_IDX.store(idx, Ordering::Relaxed);
        Response::json_ok(format!("{{\"ok\":true,\"game_idx\":{}}}", idx))
    } else {
        Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"invalid_game_idx\"}")
    }
}

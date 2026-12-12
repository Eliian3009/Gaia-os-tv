//! Handlers typés : Authentification PIN / Session 128 bits & Mode Kiosque (`src/http/handlers/auth.rs`).

use crate::http::middleware::has_valid_request_credential;
use crate::http::request::Request;
use crate::http::response::Response;
use std::net::IpAddr;
use std::path::Path;

pub fn handle_pin_get_not_allowed() -> Response {
    Response::json(
        "405 Method Not Allowed",
        "{\"ok\":false,\"error\":\"Method Not Allowed: use POST /api/pin\"}",
    )
    .with_header("Allow", "POST")
}

pub fn handle_pin_set(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let new_pin = crate::http_server::extract_pin_from_auth_body(&body);
    let pin_path = crate::paths::PIN_FILE_PATH;
    if new_pin.is_empty() {
        let _ = std::fs::remove_file(pin_path);
        gaia_core::auth_pin::clear_all_sessions();
        Response::json_ok("{\"ok\":true,\"pin_enabled\":false}").with_header(
            "Set-Cookie",
            "gaia_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        )
    } else {
        let hashed = gaia_core::auth_pin::hash_pin_record(&new_pin);
        let ok = std::fs::write(pin_path, format!("{}\n", hashed)).is_ok();
        let token = gaia_core::auth_pin::create_session();
        Response::json_ok(format!("{{\"ok\":{},\"pin_enabled\":true}}", ok)).with_header(
            "Set-Cookie",
            format!(
                "gaia_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
                token,
                gaia_core::auth_pin::SESSION_MAX_AGE_SECS
            ),
        )
    }
}

pub fn handle_auth_status(req: &Request) -> Response {
    let record = gaia_core::auth_pin::load_or_migrate_pin_file(Path::new(crate::paths::PIN_FILE_PATH));
    let pin_enabled = record.is_some();
    let authenticated = match record.as_deref() {
        Some(rec) => has_valid_request_credential(rec, req),
        None => true,
    };
    Response::json_ok(format!(
        "{{\"pin_enabled\":{},\"authenticated\":{}}}",
        pin_enabled, authenticated
    ))
}

pub fn handle_auth_login(req: &Request, peer_ip: IpAddr) -> Response {
    if gaia_core::auth_pin::is_ip_rate_limited(peer_ip) {
        return Response::json(
            "429 Too Many Requests",
            "{\"ok\":false,\"error\":\"Trop de tentatives (max 5/min)\"}",
        )
        .with_header("Retry-After", "60");
    }
    let body = req.body_str_lossy();
    let provided = crate::http_server::extract_pin_from_auth_body(&body);
    let record = gaia_core::auth_pin::load_or_migrate_pin_file(Path::new(crate::paths::PIN_FILE_PATH));
    let valid = match record.as_deref() {
        Some(rec) => !provided.is_empty() && gaia_core::auth_pin::verify_pin_against_record(rec, &provided),
        None => true,
    };
    if valid {
        gaia_core::auth_pin::reset_auth_failures(peer_ip);
        let token = gaia_core::auth_pin::create_session();
        Response::json_ok("{\"ok\":true,\"authenticated\":true}").with_header(
            "Set-Cookie",
            format!(
                "gaia_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
                token,
                gaia_core::auth_pin::SESSION_MAX_AGE_SECS
            ),
        )
    } else {
        let attempts = gaia_core::auth_pin::record_auth_failure(peer_ip);
        Response::json(
            "401 Unauthorized",
            format!(
                "{{\"ok\":false,\"error\":\"PIN invalide\",\"attempts\":{}}}",
                attempts
            ),
        )
    }
}

pub fn handle_auth_logout(req: &Request) -> Response {
    if let Some(tok) = req.session_cookie() {
        gaia_core::auth_pin::revoke_session(&tok);
    }
    Response::json_ok("{\"ok\":true,\"authenticated\":false}")
        .with_header(
            "Set-Cookie",
            "gaia_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        )
        .with_header(
            "Set-Cookie",
            "gaia_pin=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        )
}

pub fn handle_kiosk_status() -> Response {
    let k = crate::convars::is_kiosk_mode();
    Response::json_public_ro(format!("{{\"kiosk\":{}}}", k))
}

pub fn handle_kiosk_set(req: &Request) -> Response {
    let on = matches!(req.query_param("on"), Some("1" | "true"));
    crate::convars::set_kiosk_mode(on);
    Response::json_ok(format!("{{\"ok\":true,\"kiosk\":{}}}", on))
}

//! GAIA-TV OS — Middleware HTTP `:8080` (`src/http/middleware.rs`, Lot 9.4).
//! Valide l'en-tête `Origin:` LAN, la session `gaia_session` / PIN, le rate-limit `429`
//! et le verrouillage Mode Kiosque à partir des attributs déclaratifs `RouteMeta`.

use crate::http::request::Request;
use crate::http::response::Response;
use crate::http::router::RouteMeta;
use std::net::IpAddr;

/// Vérifie qu'une valeur d'en-tête `Origin:` correspond à une adresse LAN / `.local`.
pub fn is_lan_origin_value(raw_origin: &str) -> bool {
    let orig = raw_origin.trim().to_ascii_lowercase();
    let Some(after_scheme) = orig.strip_prefix("http://") else {
        return false;
    };
    let hostport = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host = if hostport.starts_with('[') {
        hostport
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    if host == "localhost"
        || host == "127.0.0.1"
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || host.ends_with(".local")
    {
        return true;
    }
    if let Some(rest) = host.strip_prefix("172.") {
        if let Some(oct) = rest.split('.').next().and_then(|s| s.parse::<u8>().ok()) {
            return (16..=31).contains(&oct);
        }
    }
    false
}

pub fn has_valid_request_credential(expected_record: &str, req: &Request) -> bool {
    let exp = expected_record.trim();
    if exp.is_empty() {
        return true;
    }
    if let Some(tok) = req.session_cookie() {
        if gaia_core::auth_pin::validate_session(&tok) {
            return true;
        }
    }
    if let Some(pin_q) = req.query_param("pin") {
        if !pin_q.is_empty() && gaia_core::auth_pin::verify_pin_against_record(exp, pin_q) {
            return true;
        }
    }
    if let Some(pin_h) = req.header("x-gaia-pin") {
        if !pin_h.is_empty() && gaia_core::auth_pin::verify_pin_against_record(exp, pin_h) {
            return true;
        }
    }
    false
}

/// Exécute la chaîne de middlewares (Auth/Session/RateLimit/Kiosque + Origin LAN).
/// Retourne `Ok(())` si la requête peut passer au handler, ou `Err(Response)` à renvoyer.
pub fn enforce_middlewares(
    req: &Request,
    meta: RouteMeta,
    peer_ip: IpAddr,
    stored_pin_record: Option<&str>,
    kiosk_active: bool,
) -> Result<(), Response> {
    // 1. Garde Origin cross-site sur toute route mutante (y compris /api/auth/login)
    if meta.mutating {
        if let Some(origin) = req.header("origin") {
            if !is_lan_origin_value(origin) {
                return Err(Response::json(
                    "403 Forbidden",
                    "{\"ok\":false,\"error\":\"Origine cross-site refusée\"}",
                ));
            }
        }
    }

    if meta.auth_exempt {
        return Ok(());
    }

    // 2. Mode Kiosque : les routes sensibles exigent impérativement un PIN actif et validé
    if kiosk_active && meta.kiosk_locked {
        let Some(rec) = stored_pin_record.filter(|r| !r.trim().is_empty()) else {
            return Err(Response::json(
                "401 Unauthorized",
                "{\"ok\":false,\"error\":\"Mode Kiosque verrouillé (PIN requis)\"}",
            ));
        };
        if !has_valid_request_credential(rec, req) {
            return Err(auth_denied_response(req, peer_ip));
        }
        return Ok(());
    }

    // 3. Routes mutantes : exigent une session/PIN valide lorsqu'un PIN est configuré
    if meta.mutating {
        if let Some(rec) = stored_pin_record.filter(|r| !r.trim().is_empty()) {
            if !has_valid_request_credential(rec, req) {
                return Err(auth_denied_response(req, peer_ip));
            }
        }
    }

    Ok(())
}

fn auth_denied_response(req: &Request, peer_ip: IpAddr) -> Response {
    if gaia_core::auth_pin::is_ip_rate_limited(peer_ip) {
        return Response::json(
            "429 Too Many Requests",
            "{\"ok\":false,\"error\":\"Trop de tentatives (max 5/min)\"}",
        )
        .with_header("Retry-After", "60");
    }
    if req.query_param("pin").is_some() || req.header("x-gaia-pin").is_some() {
        gaia_core::auth_pin::record_auth_failure(peer_ip);
    }
    Response::json(
        "401 Unauthorized",
        "{\"ok\":false,\"error\":\"Session ou PIN requis (POST /api/auth/login)\"}",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn parse_req(raw: &[u8]) -> Request {
        let (mut r, end) = Request::parse_head(raw).unwrap();
        r.body = raw[end..].to_vec();
        r
    }

    #[test]
    fn middleware_enforces_origin_session_and_kiosk_attributes() {
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 2, 77));
        let hashed = gaia_core::auth_pin::hash_pin_record("4821");
        let mut_meta = RouteMeta::mutating_post_kiosk(64 * 1024);
        let ro_meta = RouteMeta::read_only();

        // Cross-site Origin refusé sur route mutante (403)
        let evil = parse_req(b"POST /api/backup/import HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n");
        let err = enforce_middlewares(&evil, mut_meta, ip, Some(&hashed), false).unwrap_err();
        assert_eq!(err.status, "403 Forbidden");

        // Route lecture seule autorisée même avec PIN actif
        let ro = parse_req(b"GET /api/telemetry HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n");
        assert!(enforce_middlewares(&ro, ro_meta, ip, Some(&hashed), true).is_ok());

        // Route mutante sans session -> 401
        let unauth = parse_req(b"POST /api/backup/import HTTP/1.1\r\nOrigin: http://192.168.2.77:8080\r\n\r\n");
        let err = enforce_middlewares(&unauth, mut_meta, ip, Some(&hashed), false).unwrap_err();
        assert_eq!(err.status, "401 Unauthorized");

        // Route mutante avec jeton gaia_session valide -> Ok
        let tok = gaia_core::auth_pin::create_session();
        let authed_raw = format!(
            "POST /api/backup/import HTTP/1.1\r\nOrigin: http://192.168.2.77:8080\r\nCookie: gaia_session={}\r\n\r\n",
            tok
        );
        let authed = parse_req(authed_raw.as_bytes());
        assert!(enforce_middlewares(&authed, mut_meta, ip, Some(&hashed), true).is_ok());
        gaia_core::auth_pin::revoke_session(&tok);

        // Mode Kiosque actif sans PIN configuré bloque les routes kiosk_locked
        assert_eq!(
            enforce_middlewares(&unauth, mut_meta, ip, None, true)
                .unwrap_err()
                .status,
            "401 Unauthorized"
        );
    }
}

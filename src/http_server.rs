//! GAIA-TV OS — Façade Serveur HTTP Compagnon (`:8080`, Lot 9.6)
//! Toutes les routes sont résolues par le routeur typé `crate::http::router::Router`
//! et servies par `crate::http::handlers` sur un pool borné (`gaia-http-0..5`) + SSE partagé (`gaia-sse`).
//! Aucun `contains` sur la requête brute ne subsiste dans le routage.

use crate::http::middleware::is_lan_origin_value;
use crate::http::request::Method;
use crate::http::router::global_router;

pub fn extract_ha_entities_json(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in raw.split("\"entity_id\":\"") {
        let Some((id, rest)) = chunk.split_once('"') else {
            continue;
        };
        if !(id.starts_with("light.")
            || id.starts_with("switch.")
            || id.starts_with("scene.")
            || id.starts_with("climate."))
        {
            continue;
        }
        let state = rest
            .split("\"state\":\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("unknown");
        out.push(format!(
            "{{\"id\":\"{}\",\"state\":\"{}\"}}",
            id.replace('"', ""),
            state.replace('"', "")
        ));
        if out.len() >= 16 {
            break;
        }
    }
    out
}

/// Résout les métadonnées déclaratives `RouteMeta` d'une première ligne HTTP brute via le `Router` typé.
fn resolve_first_line_meta(first_line: &str) -> Option<crate::http::router::RouteMeta> {
    let mut parts = first_line.split_whitespace();
    let method = match parts.next()? {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "OPTIONS" => Method::Options,
        _ => Method::Other,
    };
    let target = parts.next()?;
    let path = target.split('?').next().unwrap_or(target);
    global_router().resolve(method, path).map(|r| r.meta)
}

pub fn is_allowed_lan_origin(req_str: &str) -> bool {
    let first_line = req_str.lines().next().unwrap_or("");
    let is_mutating = resolve_first_line_meta(first_line)
        .map(|m| m.mutating)
        .unwrap_or_else(|| first_line.starts_with("POST "));
    if !is_mutating {
        return true;
    }
    for line in req_str.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("origin") {
                return is_lan_origin_value(v.trim());
            }
        }
    }
    true
}

pub fn is_safe_cast_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return false;
    }
    let low = trimmed.to_ascii_lowercase();
    if !low.starts_with("http://") && !low.starts_with("https://") {
        return false;
    }
    let after_scheme = &low[low.find("://").unwrap() + 3..];
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = if hostport.starts_with('[') {
        match hostport.split_once(']') {
            Some((h, rest)) => {
                let p = rest.strip_prefix(':').and_then(|s| s.parse::<u16>().ok());
                (format!("{}]", h), p)
            }
            None => (hostport.to_string(), None),
        }
    } else {
        match hostport.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()),
            None => (hostport.to_string(), None),
        }
    };
    let bad_host = host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host == "::1"
        || host == "[::1]"
        || host == "0.0.0.0"
        || host.starts_with("127.")
        || host.starts_with("169.254.")
        || host.starts_with("fe80:")
        || host.starts_with("[fe80:");
    !bad_host && !matches!(port, Some(0))
}

#[derive(Default, Debug, PartialEq)]
pub struct BackupImportPatch {
    pub theme: Option<u8>,
    pub kiosk: Option<bool>,
    pub overscan_pct: Option<f32>,
    pub font_scale: Option<f32>,
}

fn find_json_scalar<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("\"{}\"", key);
    let mut search_from = 0usize;
    while let Some(rel) = body[search_from..].find(&pattern) {
        let after_key = &body[search_from + rel + pattern.len()..];
        let trimmed = after_key.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val_start = after_colon.trim_start();
            let end = val_start
                .find(|c: char| c == ',' || c == '}' || c == ']' || c.is_whitespace())
                .unwrap_or(val_start.len());
            if end > 0 {
                return Some(&val_start[..end]);
            }
        }
        search_from += rel + pattern.len();
    }
    None
}

pub fn parse_backup_import_json(body: &str) -> BackupImportPatch {
    let theme = find_json_scalar(body, "theme")
        .and_then(|v| v.parse::<u8>().ok())
        .filter(|&t| t <= 2);
    let kiosk = find_json_scalar(body, "kiosk").and_then(|v| match v {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    });
    let overscan_pct = find_json_scalar(body, "overscan_pct")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && (0.0..=15.0).contains(v));
    let font_scale = find_json_scalar(body, "font_scale")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && (0.70..=2.0).contains(v));
    BackupImportPatch {
        theme,
        kiosk,
        overscan_pct,
        font_scale,
    }
}

pub fn scan_theme_pack_count(dir: &std::path::Path) -> (usize, u64) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_file() {
            let name = ent.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".ktx") {
                count += 1;
                bytes += ent.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (count, bytes)
}

pub fn extract_session_cookie(req_str: &str) -> Option<String> {
    for line in req_str.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("cookie") {
                for part in v.split(';') {
                    if let Some((ck, cv)) = part.trim().split_once('=') {
                        if ck.trim() == "gaia_session" {
                            let tok = cv.trim();
                            if !tok.is_empty() {
                                return Some(tok.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn has_valid_pin_credential(expected_record: &str, req_str: &str) -> bool {
    let exp = expected_record.trim();
    if exp.is_empty() {
        return true;
    }
    if let Some(tok) = extract_session_cookie(req_str) {
        if gaia_core::auth_pin::validate_session(&tok) {
            return true;
        }
    }
    let first_line = req_str.lines().next().unwrap_or("");
    if let Some(pos) = first_line.find("pin=") {
        let val = first_line[pos + 4..].split(['&', ' ']).next().unwrap_or("");
        if !val.is_empty() && gaia_core::auth_pin::verify_pin_against_record(exp, val) {
            return true;
        }
    }
    for line in req_str.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("x-gaia-pin") {
                let val = v.trim();
                if !val.is_empty() && gaia_core::auth_pin::verify_pin_against_record(exp, val) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn extract_pin_from_auth_body(body: &str) -> String {
    let trimmed = body.trim();
    if let Some(idx) = trimmed.find("\"pin\"") {
        let after = &trimmed[idx + 5..];
        if let Some((_, val_part)) = after.split_once(':') {
            let v = val_part.trim_start().trim_start_matches('"');
            let token = v.split(['"', ',', '}', '\r', '\n']).next().unwrap_or("");
            return token
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(16)
                .collect();
        }
    }
    if let Some(idx) = trimmed.find("pin=") {
        let val = trimmed[idx + 4..]
            .split(['&', ' ', '\r', '\n'])
            .next()
            .unwrap_or("");
        return val
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(16)
            .collect();
    }
    trimmed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(16)
        .collect()
}

pub fn verify_pin_match(expected: &str, req_str: &str) -> bool {
    let exp = expected.trim();
    if exp.is_empty() {
        return true;
    }
    let first_line = req_str.lines().next().unwrap_or("");
    if let Some(meta) = resolve_first_line_meta(first_line) {
        if !meta.mutating || meta.auth_exempt {
            return true;
        }
    } else if !first_line.starts_with("POST ") {
        return true;
    }
    has_valid_pin_credential(exp, req_str)
}

#[cfg(target_os = "android")]
pub(crate) fn spawn_second_screen_server(tv_ip: String) {
    crate::http::spawn_http_server(tv_ip);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_verify_pin_match_and_mutating_routes() {
        let hashed = gaia_core::auth_pin::hash_pin_record("1234");
        assert!(verify_pin_match("", "POST /api/handoff HTTP/1.1\r\n\r\n"));
        assert!(verify_pin_match(&hashed, "GET /api/telemetry HTTP/1.1\r\n\r\n"));
        assert!(!verify_pin_match(&hashed, "POST /api/handoff HTTP/1.1\r\n\r\n"));
        assert!(verify_pin_match(
            &hashed,
            "POST /api/handoff HTTP/1.1\r\nX-Gaia-Pin: 1234\r\n\r\n"
        ));
        // Un cookie contenant le PIN en clair est refusé (Lot 8.1)
        assert!(!verify_pin_match(
            &hashed,
            "POST /api/handoff HTTP/1.1\r\nCookie: gaia_pin=1234\r\n\r\n"
        ));
        assert!(!verify_pin_match(
            &hashed,
            "POST /api/handoff HTTP/1.1\r\nCookie: gaia_session=1234\r\n\r\n"
        ));
        // Un jeton aléatoire 128 bits valide est accepté, puis refusé après révocation
        let tok = gaia_core::auth_pin::create_session();
        assert_ne!(tok, "1234");
        assert!(verify_pin_match(
            &hashed,
            &format!(
                "POST /api/handoff HTTP/1.1\r\nCookie: foo=bar; gaia_session={}\r\n\r\n",
                tok
            )
        ));
        gaia_core::auth_pin::revoke_session(&tok);
        assert!(!verify_pin_match(
            &hashed,
            &format!("POST /api/handoff HTTP/1.1\r\nCookie: gaia_session={}\r\n\r\n", tok)
        ));
        // POST /api/pin sans session est refusé (401), POST /api/auth/login passe au handler
        assert!(!verify_pin_match(
            &hashed,
            "POST /api/pin HTTP/1.1\r\n\r\n{\"pin\":\"9999\"}"
        ));
        assert!(verify_pin_match(
            &hashed,
            "POST /api/auth/login HTTP/1.1\r\n\r\n{\"pin\":\"1234\"}"
        ));
        assert!(verify_pin_match(
            &hashed,
            "GET /convar?set=gaia_blackout&val=1&pin=1234 HTTP/1.1\r\n\r\n"
        ));
        assert!(!verify_pin_match(
            &hashed,
            "GET /convar?set=gaia_blackout&val=1 HTTP/1.1\r\n\r\n"
        ));
        assert_eq!(extract_pin_from_auth_body(r#"{"pin":"4821"}"#), "4821");
        assert_eq!(extract_pin_from_auth_body("pin=1234&extra=1"), "1234");
    }

    #[test]
    fn test_extract_ha_entities_json() {
        let raw = r#"[{"entity_id":"light.salon","state":"on"},{"entity_id":"sensor.temp","state":"21"},{"entity_id":"switch.tv","state":"off"}]"#;
        let out = extract_ha_entities_json(raw);
        assert_eq!(out.len(), 2);
        assert!(out[0].contains("light.salon"));
        assert!(out[1].contains("switch.tv"));
    }

    #[test]
    fn test_lan_origin_and_ssrf_guard() {
        assert!(is_allowed_lan_origin(
            "POST /api/backup/import HTTP/1.1\r\nHost: 192.168.2.16:8080\r\n\r\n"
        ));
        assert!(is_allowed_lan_origin(
            "POST /api/backup/import HTTP/1.1\r\nOrigin: http://192.168.2.5:8080\r\n\r\n"
        ));
        assert!(is_allowed_lan_origin(
            "POST /api/backup/import HTTP/1.1\r\nOrigin: http://gaia-tv.local:8080\r\n\r\n"
        ));
        assert!(is_allowed_lan_origin(
            "GET /api/telemetry HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n"
        ));
        assert!(!is_allowed_lan_origin(
            "POST /api/backup/import HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n"
        ));
        assert!(!is_allowed_lan_origin(
            "POST /api/backup/import HTTP/1.1\r\nOrigin: null\r\n\r\n"
        ));

        assert!(is_safe_cast_url("https://example.com/demo.mp4"));
        assert!(is_safe_cast_url("http://192.168.2.10:8000/v.mp4"));
        assert!(!is_safe_cast_url("http://127.0.0.1/evil.mp4"));
        assert!(!is_safe_cast_url("http://[::1]/evil.mp4"));
        assert!(!is_safe_cast_url("http://169.254.169.254/latest/meta-data"));
        assert!(!is_safe_cast_url("http://0.0.0.0/x"));
        assert!(!is_safe_cast_url("file:///etc/passwd"));
        assert!(!is_safe_cast_url("javascript:alert(1)"));
    }

    #[test]
    fn test_parse_backup_import_json() {
        let sample = r#"{"ok":true,"version":"2.2.0-dev","theme":2,"kiosk":false,"calibration":{"overscan_pct":1.50,"font_scale":1.18,"safe_inset":0.0402}}"#;
        let patch = parse_backup_import_json(sample);
        assert_eq!(patch.theme, Some(2));
        assert_eq!(patch.kiosk, Some(false));
        assert!((patch.overscan_pct.unwrap() - 1.50).abs() < 1e-4);
        assert!((patch.font_scale.unwrap() - 1.18).abs() < 1e-4);
    }

    #[test]
    fn test_scan_theme_pack_count() {
        let dir = std::env::temp_dir().join("gaia_test_theme_pack_scan");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("01_dawn.ktx"), b"KTX1").unwrap();
        std::fs::write(dir.join("02_noon.KTX"), b"KTX22").unwrap();
        std::fs::write(dir.join("notes.txt"), b"ignored").unwrap();

        let (count, bytes) = scan_theme_pack_count(&dir);
        assert_eq!(count, 2);
        assert_eq!(bytes, 9);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

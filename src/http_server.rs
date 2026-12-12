//! GAIA-TV OS — Serveur HTTP Compagnon (:8080)
//! Workers bornés (MAX_HTTP_WORKERS = 6), streaming 32 Ko, PIN optionnel.

#[cfg(target_os = "android")]
use crate::*;
#[cfg(target_os = "android")]
use std::io::{Read, Write};
#[cfg(target_os = "android")]
use std::net::TcpListener;
#[cfg(target_os = "android")]
use std::sync::atomic::Ordering;
#[cfg(target_os = "android")]
use std::time::Duration;

pub fn extract_ha_entities_json(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in raw.split("\"entity_id\":\"") {
        let Some((id, rest)) = chunk.split_once('"') else { continue; };
        if !(id.starts_with("light.") || id.starts_with("switch.") || id.starts_with("scene.") || id.starts_with("climate.")) {
            continue;
        }
        let state = rest.split("\"state\":\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("unknown");
        out.push(format!("{{\"id\":\"{}\",\"state\":\"{}\"}}", id.replace('"', ""), state.replace('"', "")));
        if out.len() >= 16 { break; }
    }
    out
}

fn is_mutating_request(first_line: &str) -> bool {
    first_line.starts_with("POST ")
        || first_line.contains("/convar?")
        || first_line.contains("/api/kiosk?")
        || first_line.contains("/launch/")
        || first_line.contains("/ws")
        || first_line.contains("/api/queue/add")
        || first_line.contains("/api/queue/next")
        || first_line.contains("/api/queue/remove")
        || first_line.contains("/api/queue/clear")
        || first_line.contains("/api/backup/import")
        || first_line.contains("/api/rules/add")
        || first_line.contains("/api/rules/clear")
}

pub fn is_allowed_lan_origin(req_str: &str) -> bool {
    let first_line = req_str.lines().next().unwrap_or("");
    if !is_mutating_request(first_line) {
        return true;
    }
    let mut origin_val: Option<&str> = None;
    for line in req_str.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("origin") {
                origin_val = Some(v.trim());
                break;
            }
        }
    }
    let Some(raw) = origin_val else {
        return true;
    };
    let orig = raw.to_ascii_lowercase();
    let Some(after_scheme) = orig.strip_prefix("http://") else {
        return false;
    };
    let hostport = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host = if hostport.starts_with('[') {
        hostport.split(']').next().unwrap_or("").trim_start_matches('[')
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
            return token.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
        }
    }
    if let Some(idx) = trimmed.find("pin=") {
        let val = trimmed[idx + 4..].split(['&', ' ', '\r', '\n']).next().unwrap_or("");
        return val.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    }
    trimmed.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect()
}

pub fn verify_pin_match(expected: &str, req_str: &str) -> bool {
    let exp = expected.trim();
    if exp.is_empty() {
        return true;
    }
    // Routes lecture seule et login/logout restent accessibles
    let first_line = req_str.lines().next().unwrap_or("");
    if !is_mutating_request(first_line)
        || first_line.starts_with("POST /api/auth/login")
        || first_line.starts_with("POST /api/auth/logout")
    {
        return true;
    }
    has_valid_pin_credential(exp, req_str)
}

#[cfg(target_os = "android")]
fn verify_http_pin_access(req_str: &str) -> bool {
    let pin_path = std::path::Path::new(crate::paths::PIN_FILE_PATH);
    let record = gaia_core::auth_pin::load_or_migrate_pin_file(pin_path);
    if crate::convars::is_kiosk_mode() {
        let first_line = req_str.lines().next().unwrap_or("");
        let locked_route = first_line.contains("/convar?")
            || first_line.contains("/api/vpn/")
            || first_line.contains("/api/ha/")
            || first_line.contains("/api/iptv/")
            || first_line.contains("/api/upload")
            || first_line.contains("/api/drop");
        if locked_route {
            let Some(rec) = record.as_deref() else {
                return false;
            };
            return verify_pin_match(rec, req_str);
        }
    }
    let Some(rec) = record.as_deref() else {
        return true;
    };
    verify_pin_match(rec, req_str)
}

#[cfg(target_os = "android")]
pub(crate) fn spawn_second_screen_server(tv_ip: String) {
    use std::sync::atomic::AtomicUsize;
    static ACTIVE_HTTP_WORKERS: AtomicUsize = AtomicUsize::new(0);
    const MAX_HTTP_WORKERS: usize = 6;

    // Migration automatique au démarrage d'un éventuel gaia_pin.txt en clair (Lot 8.2)
    let _ = gaia_core::auth_pin::load_or_migrate_pin_file(std::path::Path::new(crate::paths::PIN_FILE_PATH));

    crate::mdns_responder::spawn_mdns_responder(&tv_ip);
    gaia_companion::airplay::spawn_airplay_server("58:B6:23:00:A1:10".to_string(), |ev| {
        match ev {
            gaia_companion::airplay::AirPlayEvent::Ready { port } => {
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(format!("AIRPLAY_NSD:{}", port));
                }
            }
            gaia_companion::airplay::AirPlayEvent::PlayVideo { url, .. } => {
                crate::notif_toast::push("📺 AirPlay : lecture vidéo", crate::notif_toast::NotifKind::Info);
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(format!("AIRPLAY_VIDEO:{}", url));
                }
            }
            gaia_companion::airplay::AirPlayEvent::ShowPhoto { path } => {
                crate::notif_toast::push("📷 AirPlay : photo reçue", crate::notif_toast::NotifKind::Info);
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(format!("AIRPLAY_PHOTO:{}", path));
                }
            }
            gaia_companion::airplay::AirPlayEvent::Stop => {
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back("AIRPLAY_STOP".to_string());
                }
            }
            gaia_companion::airplay::AirPlayEvent::Rate(r) => {
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(format!("AIRPLAY_RATE:{:.2}", r));
                }
            }
            gaia_companion::airplay::AirPlayEvent::Seek(p) => {
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(format!("AIRPLAY_SEEK:{:.2}", p));
                }
            }
            gaia_companion::airplay::AirPlayEvent::RaopPcm(pcm) => {
                gaia_audio::raop_pcm::push_pcm16_be_stereo_44k1(&pcm);
            }
            gaia_companion::airplay::AirPlayEvent::RaopVolume(v) => {
                gaia_audio::raop_pcm::set_raop_volume_linear(v);
            }
            gaia_companion::airplay::AirPlayEvent::RaopMeta { title, artist } => {
                if !title.trim().is_empty() {
                    let msg = if artist.trim().is_empty() {
                        format!("[RAOP] {}", title.trim())
                    } else {
                        format!("[RAOP] {} - {}", artist.trim(), title.trim())
                    };
                    crate::notif_toast::push(&msg, crate::notif_toast::NotifKind::Info);
                }
            }
            gaia_companion::airplay::AirPlayEvent::RaopFlush => {
                gaia_audio::raop_pcm::clear_raop_buffer();
            }
        }
    });
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("0.0.0.0:8080") else { return; };
        crate::vpn_tunnel::refresh_live_ip_async();
        for mut stream in listener.incoming().flatten() {
            if ACTIVE_HTTP_WORKERS.fetch_add(1, Ordering::AcqRel) >= MAX_HTTP_WORKERS {
                ACTIVE_HTTP_WORKERS.fetch_sub(1, Ordering::Release);
                let _ = stream.write_all(b"HTTP/1.1 503 Busy\r\nConnection: close\r\n\r\n");
                continue;
            }
            let tv_ip = tv_ip.clone();
            if std::thread::Builder::new()
                .name("gaia-http".into())
                .stack_size(128 * 1024)
                .spawn(move || {
                    struct WorkerGuard(&'static AtomicUsize);
                    impl Drop for WorkerGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::Release);
                        }
                    }
                    let _guard = WorkerGuard(&ACTIVE_HTTP_WORKERS);
                    let mut s = stream;
            let _ = s.set_read_timeout(Some(Duration::from_millis(250)));
            let mut req = [0u8; 4096];
            let mut n = s.read(&mut req).unwrap_or(0);
            if n > 0 && n < req.len() {
                if let Some(h_end) = req[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4) {
                    if req[..n].starts_with(b"POST ") && req[h_end..n].iter().all(|b| b.is_ascii_whitespace()) {
                        if let Ok(extra) = s.read(&mut req[n..]) {
                            n += extra;
                        }
                    }
                }
            }
            let req_cow = String::from_utf8_lossy(&req[..n]);
            let req_str = req_cow.as_ref();
            LAN_CLIENT_HITS.fetch_add(1, Ordering::Relaxed);
            REAL_AUDIO_RMS_MILLI.store(650, Ordering::Relaxed);

            let peer_ip = s
                .peer_addr()
                .map(|a| a.ip())
                .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
            let first_line = req_str.lines().next().unwrap_or("");

            if first_line.starts_with("GET /api/pin") {
                let json = "{\"ok\":false,\"error\":\"Method Not Allowed: use POST /api/pin\"}";
                let resp = format!(
                    "HTTP/1.1 405 Method Not Allowed\r\nAllow: POST\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if !verify_http_pin_access(req_str) {
                if gaia_core::auth_pin::is_ip_rate_limited(peer_ip) {
                    let json = "{\"ok\":false,\"error\":\"Trop de tentatives (max 5/min)\"}";
                    let resp = format!(
                        "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        json.len(), json
                    );
                    let _ = s.write_all(resp.as_bytes());
                    return;
                }
                if first_line.contains("pin=") || req_str.to_ascii_lowercase().contains("x-gaia-pin:") {
                    gaia_core::auth_pin::record_auth_failure(peer_ip);
                }
                let json = "{\"ok\":false,\"error\":\"Session ou PIN requis (POST /api/auth/login)\"}";
                let resp = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            if !is_allowed_lan_origin(req_str) {
                let json = "{\"ok\":false,\"error\":\"Origine cross-site refusée\"}";
                let resp = format!(
                    "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if req_str.contains("GET /api/states") {
                let json = format!("{{\"ok\":true,\"convars\":{}}}", crate::convars::convars_json());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            if first_line.starts_with("POST /api/pin") {
                let body = req_str.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
                let new_pin = extract_pin_from_auth_body(body);
                let pin_path = crate::paths::PIN_FILE_PATH;
                let resp = if new_pin.is_empty() {
                    let _ = std::fs::remove_file(pin_path);
                    gaia_core::auth_pin::clear_all_sessions();
                    let json = "{\"ok\":true,\"pin_enabled\":false}";
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nSet-Cookie: gaia_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        json.len(), json
                    )
                } else {
                    let hashed = gaia_core::auth_pin::hash_pin_record(&new_pin);
                    let ok = std::fs::write(pin_path, format!("{}\n", hashed)).is_ok();
                    let token = gaia_core::auth_pin::create_session();
                    let json = format!("{{\"ok\":{},\"pin_enabled\":true}}", ok);
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nSet-Cookie: gaia_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        token,
                        gaia_core::auth_pin::SESSION_MAX_AGE_SECS,
                        json.len(),
                        json
                    )
                };
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            if req_str.contains("GET /api/auth/status") {
                let record = gaia_core::auth_pin::load_or_migrate_pin_file(std::path::Path::new(crate::paths::PIN_FILE_PATH));
                let pin_enabled = record.is_some();
                let authenticated = match record.as_deref() {
                    Some(rec) => has_valid_pin_credential(rec, req_str),
                    None => true,
                };
                let json = format!("{{\"pin_enabled\":{},\"authenticated\":{}}}", pin_enabled, authenticated);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            if first_line.starts_with("POST /api/auth/login") {
                if gaia_core::auth_pin::is_ip_rate_limited(peer_ip) {
                    let json = "{\"ok\":false,\"error\":\"Trop de tentatives (max 5/min)\"}";
                    let resp = format!(
                        "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        json.len(), json
                    );
                    let _ = s.write_all(resp.as_bytes());
                    return;
                }
                let body = req_str.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
                let provided = extract_pin_from_auth_body(body);
                let record = gaia_core::auth_pin::load_or_migrate_pin_file(std::path::Path::new(crate::paths::PIN_FILE_PATH));
                let valid = match record.as_deref() {
                    Some(rec) => !provided.is_empty() && gaia_core::auth_pin::verify_pin_against_record(rec, &provided),
                    None => true,
                };
                let resp = if valid {
                    gaia_core::auth_pin::reset_auth_failures(peer_ip);
                    let token = gaia_core::auth_pin::create_session();
                    let json = "{\"ok\":true,\"authenticated\":true}";
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nSet-Cookie: gaia_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        token,
                        gaia_core::auth_pin::SESSION_MAX_AGE_SECS,
                        json.len(),
                        json
                    )
                } else {
                    let attempts = gaia_core::auth_pin::record_auth_failure(peer_ip);
                    let json = format!("{{\"ok\":false,\"error\":\"PIN invalide\",\"attempts\":{}}}", attempts);
                    format!(
                        "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        json.len(), json
                    )
                };
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            if first_line.starts_with("POST /api/auth/logout") {
                if let Some(tok) = extract_session_cookie(req_str) {
                    gaia_core::auth_pin::revoke_session(&tok);
                }
                let json = "{\"ok\":true,\"authenticated\":false}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nSet-Cookie: gaia_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0\r\nSet-Cookie: gaia_pin=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if req_str.contains("GET /api/events") {
                std::thread::spawn(move || {
                    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nConnection: keep-alive\r\n\r\n";
                    if s.write_all(hdr.as_bytes()).is_err() { return; }
                    for _ in 0..120 {
                        let (temp, ram) = crate::powervr_cache::read_tv_vitals();
                        let (_, _, _, _, sun_el) = get_quebec_hm_and_solar();
                        let st = std::fs::read_to_string(crate::paths::STORE_STATUS_PATH)
                            .unwrap_or_else(|_| "{\"id\":\"\",\"state\":\"idle\",\"pct\":0}".to_string());
                        let ev = format!(
                            "data: {{\"temp\":{:.1},\"ram\":{},\"sun\":{:.1},\"store\":{}}}\n\n",
                            temp, ram, sun_el, st.trim()
                        );
                        if s.write_all(ev.as_bytes()).is_err() { break; }
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                    }
                });
                return;
            }
                        if req_str.contains("GET /api/recent") {
                let json = crate::recent_targets::to_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
if req_str.contains("GET /api/status") || req_str.contains("GET /status") {
                let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
                let (h, m, _, _, sun_el) = get_quebec_hm_and_solar();
                let globe_act = GLOBE_ACTIVE_ATOMIC.load(Ordering::Relaxed);
                let globe_cid = GLOBE_COUNTRY_ATOMIC.load(Ordering::Relaxed);
                let globe_iss = GLOBE_ISS_ATOMIC.load(Ordering::Relaxed);
                let c_name = if (globe_cid as usize) < crate::solar_globe::COUNTRIES.len() {
                    crate::solar_globe::COUNTRIES[globe_cid as usize].name
                } else {
                    "QUÉBEC"
                };
                let json = format!(
                    "{{\"status\":\"OK\",\"os\":\"GAIA-TV\",\"temp\":{:.1},\"temp_c\":{:.1},\"ram\":{},\"ram_mb\":{},\"time\":\"{:02}:{:02}\",\"sun\":{:.1},\"country_idx\":{},\"globe\":{{\"active\":{},\"country_id\":{},\"name\":\"{}\",\"iss\":{}}},\"ip\":\"{}\"}}",
                    temp, temp, free_ram, free_ram, h, m, sun_el, globe_cid, globe_act, globe_cid, c_name, globe_iss, tv_ip
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }

            if req_str.contains("GET /resume") {
                REMOTE_PENDING_CMD.store(36, Ordering::Relaxed);
                let body = "{\"ok\":true,\"msg\":\"Reprise demandee\"}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /nav/left") { REMOTE_PENDING_CMD.store(1, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/right")  { REMOTE_PENDING_CMD.store(2, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/up")     { REMOTE_PENDING_CMD.store(3, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/down")   { REMOTE_PENDING_CMD.store(4, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/ok")     { REMOTE_PENDING_CMD.store(5, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/seal")   { REMOTE_PENDING_CMD.store(6, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/night")  { REMOTE_PENDING_CMD.store(19, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/back")   { REMOTE_PENDING_CMD.store(9, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/doom1")  { REMOTE_PENDING_CMD.store(10, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/menu")   { REMOTE_PENDING_CMD.store(11, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/quality"){ REMOTE_PENDING_CMD.store(12, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/hub")    { REMOTE_PENDING_CMD.store(14, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/filter") { REMOTE_PENDING_CMD.store(15, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/radial") { REMOTE_PENDING_CMD.store(16, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/chalk")  { REMOTE_PENDING_CMD.store(17, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/lib")    { REMOTE_PENDING_CMD.store(18, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/retro")   { REMOTE_PENDING_CMD.store(20, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/cinema")  { REMOTE_PENDING_CMD.store(21, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/night")   { REMOTE_PENDING_CMD.store(22, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/scene/standard"){ REMOTE_PENDING_CMD.store(23, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /nav/globe/country/") {
                let rest = &req_str[pos + 23..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        if idx < 24 {
                            REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                        }
                    }
                }
            }
            else if req_str.contains("GET /nav/globe/zoom_in") { REMOTE_PENDING_CMD.store(25, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/globe/zoom_out"){ REMOTE_PENDING_CMD.store(26, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/globe/next")    { REMOTE_PENDING_CMD.store(27, Ordering::Relaxed); }
            else if req_str.contains("GET /nav/globe/prev")    { REMOTE_PENDING_CMD.store(28, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /solar") {
                let line = req_str[pos..].lines().next().unwrap_or("");
                if line.contains("country=") {
                    if let Some(c_pos) = line.find("country=") {
                        let val_str = &line[c_pos + 8..];
                        if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                            if let Ok(idx) = token.parse::<u32>() {
                                if idx < 24 {
                                    REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                } else if line.contains("mode=system") {
                    REMOTE_PENDING_CMD.store(31, Ordering::Relaxed);
                } else if line.contains("mode=earth") {
                    REMOTE_PENDING_CMD.store(32, Ordering::Relaxed);
                } else if line.contains("iss=1") {
                    REMOTE_PENDING_CMD.store(33, Ordering::Relaxed);
                } else if line.contains("iss=0") {
                    REMOTE_PENDING_CMD.store(34, Ordering::Relaxed);
                } else if line.contains("timescale=") {
                    if let Some(t_pos) = line.find("timescale=") {
                        let val_str = &line[t_pos + 10..];
                        if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                            if let Ok(ts) = token.parse::<u32>() {
                                REMOTE_PENDING_CMD.store(200 + ts.min(5000), Ordering::Relaxed);
                            }
                        }
                    }
                } else {
                    REMOTE_PENDING_CMD.store(24, Ordering::Relaxed);
                }
            }
            else if req_str.contains("GET /nav/worldmap")      { REMOTE_PENDING_CMD.store(35, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /worldmap/continent/") {
                let rest = &req_str[pos + 24..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        if idx < 6 {
                            REMOTE_PENDING_CMD.store(40 + idx, Ordering::Relaxed);
                        }
                    }
                }
            }
            else if req_str.contains("GET /nav/globe")         { REMOTE_PENDING_CMD.store(24, Ordering::Relaxed); }
            else if req_str.contains("GET /globe/mode/system") { REMOTE_PENDING_CMD.store(31, Ordering::Relaxed); }
            else if req_str.contains("GET /globe/mode/earth")  { REMOTE_PENDING_CMD.store(32, Ordering::Relaxed); }
            else if let Some(pos) = req_str.find("GET /globe/country/") {
                let rest = &req_str[pos + 19..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        if idx < 24 {
                            REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                        }
                    }
                }
            }
            else if let Some(pos) = req_str.find("GET /cmd?") {
                let line = req_str[pos + 9..].lines().next().unwrap_or("");
                if line.contains("scene=globe") {
                    REMOTE_PENDING_CMD.store(24, Ordering::Relaxed);
                } else if line.contains("scene=games") {
                    REMOTE_PENDING_CMD.store(14, Ordering::Relaxed);
                } else if line.contains("scene=doom") {
                    REMOTE_PENDING_CMD.store(10, Ordering::Relaxed);
                } else if line.contains("action=next") {
                    REMOTE_PENDING_CMD.store(2, Ordering::Relaxed);
                } else if line.contains("action=prev") {
                    REMOTE_PENDING_CMD.store(1, Ordering::Relaxed);
                } else if line.contains("action=select") {
                    REMOTE_PENDING_CMD.store(5, Ordering::Relaxed);
                } else if line.contains("action=back") {
                    REMOTE_PENDING_CMD.store(9, Ordering::Relaxed);
                } else if line.contains("mode=system") {
                    REMOTE_PENDING_CMD.store(31, Ordering::Relaxed);
                } else if line.contains("mode=earth") {
                    REMOTE_PENDING_CMD.store(32, Ordering::Relaxed);
                } else if line.contains("iss=1") {
                    REMOTE_PENDING_CMD.store(33, Ordering::Relaxed);
                } else if line.contains("quality=fluid") {
                    REMOTE_PENDING_CMD.store(12, Ordering::Relaxed);
                } else if line.contains("night=toggle") {
                    REMOTE_PENDING_CMD.store(19, Ordering::Relaxed);
                }
                if let Some(c_pos) = line.find("country=") {
                    let val_str = &line[c_pos + 8..];
                    if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                        if let Ok(idx) = token.parse::<u32>() {
                            if idx < 24 {
                                REMOTE_PENDING_CMD.store(100 + idx, Ordering::Relaxed);
                            }
                        }
                    }
                }
                if let Some(v_pos) = line.find("vol=") {
                    let val_str = &line[v_pos + 4..];
                    if let Some(token) = val_str.split(&['&', ' ', '\r', '\n'][..]).next() {
                        if let Ok(v) = token.parse::<u8>() {
                            crate::audio::set_master_volume_pct(v);
                        }
                    }
                }
                let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
                let cid = GLOBE_COUNTRY_ATOMIC.load(Ordering::Relaxed);
                let json = format!(
                    "{{\"os\":\"GAIA-TV\",\"temp_c\":{:.1},\"ram_mb\":{},\"country_idx\":{}}}",
                    temp, free_ram, cid
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/themes/packs") {
                let active = crate::bento_renderer::get_diurnal_theme() as u32;
                let slate_ok = [
                    "/sdcard/Android/data/org.gaiatv.gaia/files/assets/slate_v1_1280x720.raw_rgba",
                    crate::paths::ASSET_SLATE_RAW,
                ]
                .iter()
                .any(|p| std::path::Path::new(p).is_file());
                let defs = [
                    (0u32, "Mont Fuji", "diurnal"),
                    (1u32, "Dan Da Dan", "diurnal_dandadan"),
                    (2u32, "Dan Da Dan V2", "diurnal_dandadan_v2"),
                ];
                let mut packs = String::from("[");
                for (i, (id, name, dir_name)) in defs.iter().enumerate() {
                    if i > 0 {
                        packs.push(',');
                    }
                    let ext_dir = format!("/sdcard/Android/data/org.gaiatv.gaia/files/{}", dir_name);
                    let int_dir = format!("{}/{}", crate::paths::files_dir(), dir_name);
                    let (mut ktx, mut bytes) = scan_theme_pack_count(std::path::Path::new(&ext_dir));
                    if ktx == 0 {
                        (ktx, bytes) = scan_theme_pack_count(std::path::Path::new(&int_dir));
                    }
                    let mb = (bytes as f64) / (1024.0 * 1024.0);
                    packs.push_str(&format!(
                        "{{\"id\":{},\"name\":\"{}\",\"ktx\":{},\"mb\":{:.1}}}",
                        id, name, ktx, mb
                    ));
                }
                packs.push(']');
                let json = format!(
                    "{{\"active\":{},\"slate_ok\":{},\"packs\":{}}}",
                    active, slate_ok, packs
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/health") {
                // Axe 3 : etat de la TV lisible depuis le telephone, sans adb.
                let theme = crate::bento_renderer::get_diurnal_theme();
                let ktx_dir = std::path::Path::new(
                    "/sdcard/Android/data/org.gaiatv.gaia/files/diurnal_dandadan"
                ).exists();
                let vmrss = std::fs::read_to_string("/proc/self/status").ok()
                    .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:"))
                        .and_then(|l| l.split_whitespace().nth(1).map(|v| v.to_string())))
                    .unwrap_or_else(|| "?".to_string());
                let last = crate::gaia_persist::load_last_target()
                    .map(|(k, v)| format!("{}:{}", k, v).replace('"', "'"))
                    .unwrap_or_else(|| "aucune".to_string());
                let json = format!(
                    "{{\"ok\":true,\"pid\":{},\"vmrss_kb\":\"{}\",\"theme_code\":{},\"theme\":\"{}\",\"ktx_dir\":{},\"last_target\":\"{}\"}}",
                    std::process::id(), vmrss, theme as u32, theme.label(), ktx_dir, last
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/city") {
                let json = crate::city_config::city_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/module_prefs ") || req_str.contains("GET /api/module_prefs\r") {
                let json = gaia_core::module_prefs::to_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/module_prefs/set?") {
                let line = req_str[pos + 26..].lines().next().unwrap_or("");
                gaia_core::module_prefs::update(|p| {
                    for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                        if let Some(v) = part.strip_prefix("unit=") { p.temp_fahrenheit = v.eq_ignore_ascii_case("f"); }
                        else if let Some(v) = part.strip_prefix("wfx=") { p.weather_fx_enabled = v != "0"; }
                        else if let Some(v) = part.strip_prefix("cal_mon=") { p.week_starts_monday = v == "1"; }
                        else if let Some(v) = part.strip_prefix("cal_priv=") { p.calendar_private_mode = v == "1"; }
                        else if let Some(v) = part.strip_prefix("clock24=") { p.clock_24h = v != "0"; }
                        else if let Some(v) = part.strip_prefix("solar=") {
                            if let Ok(n) = v.parse::<u8>() { p.solar_mode = gaia_core::module_prefs::SolarCycleMode::from_u8(n); }
                        } else if let Some(v) = part.strip_prefix("tz_off=") {
                            if v == "auto" { p.utc_offset_override = 127; }
                            else if let Ok(n) = v.parse::<i8>() {
                                if (-12..=14).contains(&n) { p.utc_offset_override = n; }
                            }
                        } else if let Some(v) = part.strip_prefix("ss=").or_else(|| part.strip_prefix("screensaver=")) {
                            if let Ok(n) = v.parse::<u8>() {
                                p.screensaver_mode = gaia_core::module_prefs::ScreensaverMode::from_u8(n);
                            }
                        }
                    }
                });
                let json = gaia_core::module_prefs::to_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/screensaver/photos") {
                let mut photos: Vec<String> = Vec::new();
                for dir in ["/sdcard/Pictures/GAIA", crate::paths::ANDROID_PHOTOS_DIR] {
                    if let Ok(rd) = std::fs::read_dir(dir) {
                        for ent in rd.flatten() {
                            if photos.len() >= 32 {
                                break;
                            }
                            let name = ent.file_name().to_string_lossy().to_string();
                            let low = name.to_ascii_lowercase();
                            if (low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".png"))
                                && ent.path().is_file()
                            {
                                photos.push(format!("\"{}\"", name.replace('"', "'")));
                            }
                        }
                    }
                }
                let json = format!("[{}]", photos.join(","));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/prefs") {
                let json = crate::prefs::prefs_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /manifest.webmanifest") {
                let mf = r##"{"name":"GAIA-TV Remote","short_name":"GAIA Remote","start_url":"/","display":"standalone","background_color":"#0b0f14","theme_color":"#0b0f14","share_target":{"action":"/api/cast","method":"GET","params":{"url":"url","text":"url"}}}"##;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/manifest+json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    mf.len(), mf
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/cast/history") {
                let json = gaia_companion::airplay::cast_history_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/cast?") {
                let line = req_str[pos + 14..].lines().next().unwrap_or("");
                let raw_u = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("url="))
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(raw_u);
                let ok = is_safe_cast_url(&dec);
                if ok {
                    gaia_companion::airplay::record_cast_history("cast_url", &dec);
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("CAST:{}", dec));
                    }
                    crate::notif_toast::push("📡 Cast URL reçu", crate::notif_toast::NotifKind::Info);
                }
                let json = format!("{{\"ok\":{},\"url\":\"{}\"}}", ok, if ok { dec.replace('"', "") } else { String::new() });
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/saves/thumb?") {
                let line = req_str[pos + 21..].lines().next().unwrap_or("");
                let raw_name = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("name="))
                    .unwrap_or("");
                let dec_name = crate::city_config::url_decode(raw_name);
                if let Some(bytes) = gaia_retro::save_states::resolve_default_save_thumbnail(&dec_name)
                    .and_then(|p| std::fs::read(p).ok())
                {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    );
                    let _ = s.write_all(hdr.as_bytes());
                    let _ = s.write_all(&bytes);
                } else {
                    let json = "{\"ok\":false,\"error\":\"thumbnail not found\"}";
                    let resp = format!(
                        "HTTP/1.1 404 Not Found\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        json.len(), json
                    );
                    let _ = s.write_all(resp.as_bytes());
                }
                return;
            }
            else if req_str.contains("GET /api/saves") {
                let saves = gaia_retro::save_states::scan_default_retroarch_saves();
                let json = gaia_retro::save_states::save_states_json(&saves);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/freedoom/install?") {
                let line = req_str[pos + 26..].lines().next().unwrap_or("");
                let id = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("id="))
                    .unwrap_or("freedoom1");
                let asset = gaia_retro::freedoom_pack::FREEDOOM_ASSETS.iter().find(|a| a.id == id);
                let ok = if let Some(a) = asset {
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("DL_WAD:{}|{}", a.url, a.filename));
                    }
                    crate::notif_toast::push("⬇ Téléchargement Freedoom...", crate::notif_toast::NotifKind::Info);
                    true
                } else {
                    false
                };
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/freedoom") {
                let wad_dir = std::path::Path::new(crate::paths::ANDROID_WADS_DIR);
                let json = gaia_retro::freedoom_pack::manifest_json_with_dir(wad_dir);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/clipboard/set?") {
                let line = req_str[pos + 23..].lines().next().unwrap_or("");
                let raw_t = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("text="))
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(raw_t);
                gaia_companion::local_drop::set_lan_clipboard(&dec);
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/clipboard ") || req_str.contains("GET /api/clipboard\r") {
                let txt = gaia_companion::local_drop::get_lan_clipboard().replace('"', "'");
                let json = format!("{{\"text\":\"{}\"}}", txt);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/ritual/run?") {
                let line = req_str[pos + 20..].lines().next().unwrap_or("");
                let name = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("name="))
                    .unwrap_or("cinema");
                match name {
                    "gaming" => {
                        #[cfg(target_os = "android")]
                        crate::wol::wake_target_pc();
                        crate::convars::apply_convar("gaia_target_fps", "60");
                        crate::convars::apply_convar("gaia_drc", "0");
                        crate::notif_toast::push("⚡ Rituel Gaming activé", crate::notif_toast::NotifKind::Success);
                    }
                    "night" => {
                        crate::convars::apply_convar("gaia_drc", "1");
                        crate::convars::apply_convar("gaia_music", "1");
                        crate::convars::apply_convar("gaia_target_fps", "30");
                        crate::notif_toast::push("🌙 Rituel Nuit activé", crate::notif_toast::NotifKind::Info);
                    }
                    _ => {
                        #[cfg(target_os = "android")]
                        crate::wol::wake_target_pc();
                        crate::convars::apply_convar("gaia_eq", "2");
                        crate::convars::apply_convar("gaia_virtual_bass", "1");
                        crate::convars::apply_convar("gaia_ambilight", "1");
                        crate::notif_toast::push("🎬 Rituel Cinéma activé", crate::notif_toast::NotifKind::Success);
                    }
                }
                crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 301, "Ritual executed");
                let json = format!("{{\"ok\":true,\"ritual\":\"{}\"}}", name.replace('"', ""));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/audio/content?") {
                let line = req_str[pos + 23..].lines().next().unwrap_or("");
                let hint = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("hint="))
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(hint);
                let prof = gaia_audio::content_dsp::ContentEqProfile::from_hint(&dec);
                match prof {
                    gaia_audio::content_dsp::ContentEqProfile::Cinema => {
                        crate::convars::apply_convar("gaia_eq", "1");
                        crate::convars::apply_convar("gaia_virtual_bass", "1");
                    }
                    gaia_audio::content_dsp::ContentEqProfile::Speech => {
                        crate::convars::apply_convar("gaia_eq", "2");
                        crate::convars::apply_convar("gaia_virtual_bass", "0");
                    }
                    gaia_audio::content_dsp::ContentEqProfile::Retro8Bit => {
                        crate::convars::apply_convar("gaia_eq", "3");
                        crate::convars::apply_convar("gaia_virtual_bass", "0");
                    }
                    gaia_audio::content_dsp::ContentEqProfile::Standard => {
                        crate::convars::apply_convar("gaia_eq", "0");
                    }
                }
                let json = format!("{{\"ok\":true,\"profile\":\"{}\"}}", prof.label());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/audio/sweep") {
                crate::audio::trigger_karplus_dpad(12.0, 2);
                let json = "{\"ok\":true,\"sweep\":\"karplus_48k\"}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/audio/global_drc?") {
                let line = req_str[pos + 26..].lines().next().unwrap_or("");
                let on = line.contains("on=1");
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(if on { "NIGHT_DRC:ON" } else { "NIGHT_DRC:OFF" }.to_string());
                }
                crate::convars::apply_convar("gaia_drc", if on { "1" } else { "0" });
                let json = format!("{{\"ok\":true,\"global_drc\":{}}}", on);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/audio/status") {
                let sil = crate::audio::SILENCE_AUTO_PAUSED.load(Ordering::Relaxed);
                let drc = crate::room_acoustics::DRC_NIGHT_ACTIVE.load(Ordering::Relaxed);
                let vb = crate::room_acoustics::VIRTUAL_BASS_ACTIVE.load(Ordering::Relaxed);
                let eq = crate::room_acoustics::get_eq_profile().label();
                let json = format!("{{\"silence_auto_paused\":{},\"drc\":{},\"vbass\":{},\"eq\":\"{}\"}}", sil, drc, vb, eq);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/patina") {
                if let Some(pos) = req_str.find("GET /api/patina?") {
                    let line = req_str[pos + 16..].lines().next().unwrap_or("");
                    if let Some(idx_str) = line.split(['&', ' ']).find_map(|p| p.strip_prefix("open=")) {
                        if let Ok(idx) = idx_str.parse::<usize>() {
                            crate::convars::record_patina_open(idx);
                        }
                    } else if line.contains("decay=1") {
                        crate::convars::decay_patina_day();
                    }
                }
                let w = crate::convars::patina_warmth_snapshot();
                let json = format!(
                    "{{\"warmth\":[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}]}}",
                    w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/shader/validate") {
                let hdr_end = req[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(n);
                let content_len = req_str
                    .lines()
                    .find_map(|l| {
                        let lo = l.to_ascii_lowercase();
                        lo.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(n.saturating_sub(hdr_end))
                    .min(64 * 1024);
                let mut buf = Vec::with_capacity(content_len);
                let initial = &req[hdr_end..n];
                buf.extend_from_slice(&initial[..initial.len().min(content_len)]);
                let mut chunk = [0u8; 4096];
                let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                while buf.len() < content_len {
                    match s.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(k) => {
                            let need = (content_len - buf.len()).min(k);
                            buf.extend_from_slice(&chunk[..need]);
                        }
                    }
                }
                let body = String::from_utf8_lossy(&buf);
                let (status, json) = match gaia_core::shader_guard::validate_community_shader(&body) {
                    Ok(()) => ("200 OK", "{\"ok\":true}".to_string()),
                    Err(reason) => ("400 Bad Request", format!("{{\"ok\":false,\"reason\":\"{:?}\"}}", reason)),
                };
                let resp = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status, json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("POST /api/drop?name=") {
                let raw_q = req_str[pos + 20..].split_whitespace().next().unwrap_or("");
                let dec_name = crate::city_config::url_decode(raw_q);
                let hdr_end = req[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(n);
                let content_len = req_str
                    .lines()
                    .find_map(|l| {
                        let lo = l.to_ascii_lowercase();
                        lo.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(n.saturating_sub(hdr_end))
                    .min(16 * 1024 * 1024);
                let (status, json) = match gaia_companion::local_drop::classify_drop_filename(&dec_name) {
                    Some((kind, clean_name)) if kind != gaia_companion::local_drop::DropKind::Unsupported && content_len > 0 => {
                        let mut buf = Vec::with_capacity(content_len);
                        let initial = &req[hdr_end..n];
                        let first_len = initial.len().min(content_len);
                        buf.extend_from_slice(&initial[..first_len]);
                        let mut chunk = [0u8; 32 * 1024];
                        let _ = s.set_read_timeout(Some(Duration::from_secs(15)));
                        while buf.len() < content_len {
                            match s.read(&mut chunk) {
                                Ok(0) | Err(_) => break,
                                Ok(k) => {
                                    let need = (content_len - buf.len()).min(k);
                                    buf.extend_from_slice(&chunk[..need]);
                                }
                            }
                        }
                        let lower = clean_name.to_ascii_lowercase();
                        let exif_scrubbed = kind == gaia_companion::local_drop::DropKind::Image
                            && (lower.ends_with(".jpg") || lower.ends_with(".jpeg"));
                        let final_bytes = if exif_scrubbed {
                            gaia_companion::local_drop::scrub_jpeg_exif(&buf)
                        } else {
                            buf
                        };
                        let dir = match kind {
                            gaia_companion::local_drop::DropKind::WadOrRom => {
                                if lower.ends_with(".wad") { crate::paths::ANDROID_WADS_DIR } else { "/sdcard/ROMs" }
                            }
                            gaia_companion::local_drop::DropKind::Audio => "/sdcard/Music/GAIA",
                            gaia_companion::local_drop::DropKind::Image => "/sdcard/Pictures/GAIA",
                            gaia_companion::local_drop::DropKind::Apk => crate::paths::ANDROID_CACHE_APKS_DIR,
                            gaia_companion::local_drop::DropKind::Unsupported => "/sdcard/Download",
                        };
                        let _ = std::fs::create_dir_all(dir);
                        let dest = format!("{}/{}", dir, clean_name);
                        match std::fs::write(&dest, &final_bytes) {
                            Ok(()) => {
                                if kind == gaia_companion::local_drop::DropKind::Image {
                                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                                        q.push_back(format!("PREP_PHOTO:{}", dest));
                                    }
                                }
                                (
                                    "200 OK",
                                    format!(
                                        "{{\"ok\":true,\"kind\":\"{:?}\",\"path\":\"{}\",\"exif_scrubbed\":{},\"bytes\":{}}}",
                                        kind, dest, exif_scrubbed, final_bytes.len()
                                    ),
                                )
                            }
                            Err(e) => ("500 Internal Server Error", format!("{{\"ok\":false,\"error\":\"{}\"}}", e)),
                        }
                    }
                    _ => ("400 Bad Request", "{\"ok\":false,\"error\":\"invalid_or_unsupported\"}".to_string()),
                };
                let resp = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status, json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/rules/eval") {
                let q = req_str.find("GET /api/rules/eval?").map(|p| req_str[p + 20..].lines().next().unwrap_or("")).unwrap_or("");
                let off = crate::city_config::get().utc_offset_hours();
                let atmo = crate::day_cycle::compute_real_day_atmosphere(off, 0.0);
                let mut hour = (atmo.hour_f.floor() as u8).min(23);
                let mut temp_c = crate::hardware::read_soc_temp_celsius();
                let mut playing = crate::renderer::has_now_playing();
                let apply = !q.contains("apply=0");
                for kv in q.split(['&', ' ']) {
                    if let Some(v) = kv.strip_prefix("hour=").and_then(|s| s.parse::<u8>().ok()) { hour = v.min(23); }
                    if let Some(v) = kv.strip_prefix("temp=").and_then(|s| s.parse::<f32>().ok()) { temp_c = v; }
                    if let Some(v) = kv.strip_prefix("playing=") { playing = v == "1" || v == "true"; }
                }
                let rules = gaia_core::rituals::all_local_rules();
                let actions = gaia_core::rituals::eval_rules(&rules, hour, temp_c, playing);
                let mut names = Vec::new();
                for act in &actions {
                    match act {
                        gaia_core::rituals::RuleAction::EnableNightDrc => {
                            if apply { crate::convars::apply_convar("gaia_drc", "1"); }
                            names.push("\"EnableNightDrc\"");
                        }
                        gaia_core::rituals::RuleAction::SetTargetFps30 => {
                            if apply { crate::convars::apply_convar("gaia_target_fps", "30"); }
                            names.push("\"SetTargetFps30\"");
                        }
                        gaia_core::rituals::RuleAction::SetTheme(t) => {
                            if apply { crate::convars::apply_convar("gaia_theme", t); }
                            names.push("\"SetTheme\"");
                        }
                    }
                }
                let json = format!(
                    "{{\"hour\":{},\"temp_c\":{:.1},\"playing\":{},\"applied\":{},\"triggered\":[{}]}}",
                    hour, temp_c, playing, apply, names.join(",")
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/rules/add?") {
                let line = req_str[pos + 19..].lines().next().unwrap_or("");
                let mut cond = "";
                let mut val = "";
                let mut action = "";
                for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                    if let Some(v) = part.strip_prefix("cond=") { cond = v; }
                    else if let Some(v) = part.strip_prefix("val=") { val = v; }
                    else if let Some(v) = part.strip_prefix("action=") { action = v; }
                }
                let json = if let Some(rule) = gaia_core::rituals::parse_rule_spec(cond, val, action) {
                    let count = gaia_core::rituals::add_custom_rule(rule);
                    format!("{{\"ok\":true,\"custom_count\":{}}}", count)
                } else {
                    "{\"ok\":false,\"error\":\"invalid_rule\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/rules/clear") {
                gaia_core::rituals::clear_custom_rules();
                let json = "{\"ok\":true,\"custom_count\":0}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/rules") {
                let json = gaia_core::rituals::rules_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/display/calibration") {
                if let Some(pos) = req_str.find("GET /api/display/calibration?") {
                    let q = req_str[pos + 29..].lines().next().unwrap_or("");
                    let mut ov = None;
                    let mut fs = None;
                    for kv in q.split(['&', ' ']) {
                        if let Some(v) = kv.strip_prefix("overscan=").and_then(|s| s.parse::<f32>().ok()) { ov = Some(v); }
                        if let Some(v) = kv.strip_prefix("font_scale=").and_then(|s| s.parse::<f32>().ok()) { fs = Some(v); }
                    }
                    crate::convars::set_display_calibration(ov, fs);
                }
                let cal = crate::convars::get_display_calibration();
                let json = format!(
                    "{{\"overscan_pct\":{:.2},\"font_scale\":{:.2},\"safe_inset\":{:.4}}}",
                    cal.overscan_pct, cal.font_scale, crate::convars::get_overscan_inset()
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/queue/add?") {
                let line = req_str[pos + 19..].lines().next().unwrap_or("");
                let raw_u = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("url="))
                    .unwrap_or("");
                let raw_src = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("source="))
                    .unwrap_or("cast");
                let dec_u = crate::city_config::url_decode(raw_u);
                let dec_src = crate::city_config::url_decode(raw_src);
                let json = if is_safe_cast_url(&dec_u) {
                    let len = gaia_companion::airplay::enqueue_media(&dec_src, &dec_u);
                    format!("{{\"ok\":true,\"len\":{}}}", len)
                } else {
                    "{\"ok\":false,\"error\":\"invalid_url\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/queue/next") {
                let json = if let Some(item) = gaia_companion::airplay::pop_next_media() {
                    gaia_companion::airplay::record_cast_history("queue", &item.url);
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("AIRPLAY_VIDEO:{}", item.url));
                    }
                    crate::notif_toast::push(">> File : lecture suivante", crate::notif_toast::NotifKind::Info);
                    format!(
                        "{{\"ok\":true,\"source\":\"{}\",\"url\":\"{}\"}}",
                        item.source.replace('"', "'"),
                        item.url.replace('"', "'")
                    )
                } else {
                    "{\"ok\":false,\"empty\":true}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/queue/remove?") {
                let line = req_str[pos + 22..].lines().next().unwrap_or("");
                let idx = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("idx="))
                    .and_then(|v| v.parse::<usize>().ok());
                let removed = idx.map(gaia_companion::airplay::remove_queue_item).unwrap_or(false);
                let json = format!("{{\"ok\":{}}}", removed);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/queue/clear") {
                gaia_companion::airplay::clear_queue();
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/queue") {
                let json = gaia_companion::airplay::queue_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/airplay/status") {
                let json = gaia_companion::airplay::status_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/raop/status") {
                let json = gaia_companion::raop::status_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/raop/artwork") {
                if let Some((mime, data)) = gaia_companion::raop::get_artwork() {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        mime, data.len()
                    );
                    let _ = s.write_all(hdr.as_bytes());
                    let _ = s.write_all(&data);
                } else {
                    let json = "{\"ok\":false,\"error\":\"no_artwork\"}";
                    let resp = format!(
                        "HTTP/1.1 404 Not Found\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        json.len(), json
                    );
                    let _ = s.write_all(resp.as_bytes());
                }
                return;
            }
            else if req_str.contains("GET /api/airplay/stop") {
                gaia_companion::airplay::set_stopped();
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back("AIRPLAY_STOP".to_string());
                }
                let json = "{\"ok\":true,\"playing\":false}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/intent?") {
                let line = req_str[pos + 16..].lines().next().unwrap_or("");
                let raw_q = line.split(['&', ' ']).find_map(|p| p.strip_prefix("q=")).unwrap_or("");
                let dec = crate::city_config::url_decode(raw_q);
                let intent = gaia_companion::intent::parse_local_intent(&dec);
                let (ok, action) = match intent {
                    gaia_companion::intent::LocalIntent::Ritual(r) => {
                        match r {
                            "gaming" => {
                                crate::convars::apply_convar("gaia_target_fps", "60");
                                crate::convars::apply_convar("gaia_drc", "0");
                            }
                            "night" => {
                                crate::convars::apply_convar("gaia_drc", "1");
                                crate::convars::apply_convar("gaia_target_fps", "30");
                            }
                            _ => {
                                crate::convars::apply_convar("gaia_eq", "2");
                                crate::convars::apply_convar("gaia_virtual_bass", "1");
                                crate::convars::apply_convar("gaia_ambilight", "1");
                            }
                        }
                        (true, format!("ritual:{}", r))
                    }
                    gaia_companion::intent::LocalIntent::LaunchDoom => {
                        REMOTE_PENDING_CMD.store(10, Ordering::Relaxed);
                        (true, "launch:doom1".to_string())
                    }
                    gaia_companion::intent::LocalIntent::SleepMinutes(m) => {
                        crate::sleep_timer::set_minutes(m as u32);
                        (true, format!("sleep:{}m", m))
                    }
                    gaia_companion::intent::LocalIntent::StopAirPlay => {
                        gaia_companion::airplay::set_stopped();
                        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                            q.push_back("AIRPLAY_STOP".to_string());
                        }
                        (true, "airplay:stop".to_string())
                    }
                    gaia_companion::intent::LocalIntent::Kiosk(on) => {
                        crate::convars::set_kiosk_mode(on);
                        (true, format!("kiosk:{}", on))
                    }
                    gaia_companion::intent::LocalIntent::VolumePct(pct) => {
                        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                            q.push_back(format!("VOL:{}", pct));
                        }
                        (true, format!("volume:{}", pct))
                    }
                    gaia_companion::intent::LocalIntent::SetTheme(t) => {
                        let theme = match t {
                            1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                            2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                            _ => crate::bento_renderer::DiurnalTheme::MontFuji,
                        };
                        crate::bento_renderer::set_diurnal_theme(theme);
                        let _ = crate::gaia_persist::save_live_to_disk();
                        (true, format!("theme:{}", t))
                    }
                    gaia_companion::intent::LocalIntent::SwitchHdmi(n) => {
                        crate::ipc_ram::send_abstract_ipc(&format!("HDMI:HDMI{}", n));
                        (true, format!("hdmi:{}", n))
                    }
                    gaia_companion::intent::LocalIntent::ResumeLast => {
                        let recents = crate::gaia_persist::load_recent_targets();
                        if let Some((label, target)) = recents.first() {
                            if target.starts_with("HDMI:") || target.starts_with("APP:") || target.starts_with("WAD:") {
                                crate::ipc_ram::send_abstract_ipc(target);
                            } else {
                                crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", target));
                            }
                            (true, format!("resume:{}", label.replace('"', "'")))
                        } else {
                            (false, "resume:empty".to_string())
                        }
                    }
                    gaia_companion::intent::LocalIntent::LaunchApp(pkg) => {
                        crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", pkg));
                        (true, format!("app:{}", pkg))
                    }
                    gaia_companion::intent::LocalIntent::Unknown => (false, "unknown".to_string()),
                };
                let json = format!("{{\"ok\":{},\"action\":\"{}\"}}", ok, action);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/backup/import") {
                let body = req_str.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
                let patch = parse_backup_import_json(body);
                let has_any = patch.theme.is_some()
                    || patch.kiosk.is_some()
                    || patch.overscan_pct.is_some()
                    || patch.font_scale.is_some();
                if has_any {
                    if let Some(t) = patch.theme {
                        let dt = match t {
                            1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                            2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                            _ => crate::bento_renderer::DiurnalTheme::MontFuji,
                        };
                        crate::bento_renderer::set_diurnal_theme(dt);
                    }
                    if patch.overscan_pct.is_some() || patch.font_scale.is_some() {
                        crate::convars::set_display_calibration_internal(
                            patch.overscan_pct,
                            patch.font_scale,
                            false,
                        );
                    }
                    if let Some(k) = patch.kiosk {
                        crate::convars::set_kiosk_mode_internal(k, false);
                    }
                    let _ = crate::gaia_persist::save_live_to_disk();
                    crate::notif_toast::push("[OK] Configuration importée", crate::notif_toast::NotifKind::Success);
                }
                let json = if has_any {
                    "{\"ok\":true,\"applied\":true}"
                } else {
                    "{\"ok\":false,\"error\":\"aucun champ valide\"}"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/backup/export") {
                let cal = crate::convars::get_display_calibration();
                let kiosk = crate::convars::is_kiosk_mode();
                let theme = crate::bento_renderer::get_diurnal_theme() as u32;
                let city = crate::city_config::city_json();
                let prefs = crate::prefs::prefs_json();
                let tiles = crate::tile_config::to_json();
                let convars = crate::convars::convars_json();
                let json = format!(
                    "{{\"ok\":true,\"version\":\"2.2.0\",\"theme\":{},\"kiosk\":{},\"calibration\":{{\"overscan_pct\":{:.2},\"font_scale\":{:.2},\"safe_inset\":{:.4}}},\"city\":{},\"prefs\":{},\"tiles\":{},\"convars\":{}}}",
                    theme, kiosk, cal.overscan_pct, cal.font_scale, crate::convars::get_overscan_inset(), city, prefs, tiles, convars
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Disposition: attachment; filename=\"gaia_backup.json\"\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/kiosk/status") {
                let k = crate::convars::is_kiosk_mode();
                let json = format!("{{\"kiosk\":{}}}", k);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/kiosk?") {
                let q = req_str[pos + 15..].lines().next().unwrap_or("");
                let on = q.contains("on=1") || q.contains("on=true");
                crate::convars::set_kiosk_mode(on);
                let json = format!("{{\"ok\":true,\"kiosk\":{}}}", on);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/ritual ") || req_str.contains("GET /api/ritual\r") {
                let pred = crate::app_shell::PREDICTED_TILE.load(Ordering::Relaxed);
                let json = format!("{{\"predicted_tile\":{},\"rituals\":[\"cinema\",\"night\",\"gaming\"]}}", pred);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/alarm?") {
                let line = req_str[pos + 15..].lines().next().unwrap_or("");
                let tval = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("time="))
                    .unwrap_or("off");
                let dec = crate::city_config::url_decode(tval);
                let ok = if dec.eq_ignore_ascii_case("off") {
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back("ALARM:OFF".to_string());
                    }
                    crate::notif_toast::push("⏰ Réveil annulé", crate::notif_toast::NotifKind::Info);
                    true
                } else if let Some((hh, mm)) = dec.split_once(':') {
                    match (hh.parse::<u8>(), mm.parse::<u8>()) {
                        (Ok(h), Ok(m)) if h < 24 && m < 60 => {
                            if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                                q.push_back(format!("ALARM:{:02}:{:02}", h, m));
                            }
                            crate::notif_toast::push(&format!("⏰ Réveil programmé {:02}:{:02}", h, m), crate::notif_toast::NotifKind::Success);
                            true
                        }
                        _ => false,
                    }
                } else {
                    false
                };
                let json = format!("{{\"ok\":{},\"time\":\"{}\"}}", ok, dec.replace('"', ""));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/dlna/browse?") {
                let line = req_str[pos + 21..].lines().next().unwrap_or("");
                let mut url_raw = "";
                let mut obj_id = "0";
                for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                    if let Some(v) = part.strip_prefix("url=") { url_raw = v; }
                    else if let Some(v) = part.strip_prefix("id=") { obj_id = v; }
                }
                let dec_url = crate::city_config::url_decode(url_raw);
                let json = match gaia_companion::dlna_browse::browse_lan_http(&dec_url, obj_id) {
                    Ok(items) => gaia_companion::dlna_browse::items_json(&items),
                    Err(e) => format!("{{\"items\":[],\"error\":\"{}\"}}", e.replace('"', "'")),
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/dlna") {
                let servers = gaia_companion::upnp_dlna::discover_media_servers(600);
                let json = gaia_companion::upnp_dlna::servers_json(&servers);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/diag ") || req_str.contains("GET /api/diag\r") {
                use std::sync::atomic::Ordering;
                let frame_ms = gaia_core::stutter_guard::LAST_FRAME_MS_X10.load(Ordering::Relaxed) as f32 / 10.0;
                let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(Ordering::Relaxed);
                let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(Ordering::Relaxed);
                let trims = gaia_core::stutter_guard::TRIM_MEMORY_REQUESTS.load(Ordering::Relaxed);
                let dev_open = gaia_core::dev_console::is_open();
                let logs = crate::ring_log::export_logs_json();
                let json = format!(
                    "{{\"frame_ms\":{:.1},\"eco_vram_auto\":{},\"stutter_heal_count\":{},\"trim_memory_requests\":{},\"dev_console_open\":{},\"ring_log\":{}}}",
                    frame_ms, eco, heals, trims, dev_open, logs
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/diag/reset") {
                use std::sync::atomic::Ordering;
                gaia_core::stutter_guard::ECO_VRAM_AUTO.store(false, Ordering::Relaxed);
                gaia_core::stutter_guard::STUTTER_HEAL_COUNT.store(0, Ordering::Relaxed);
                gaia_core::stutter_guard::TRIM_MEMORY_REQUESTS.store(0, Ordering::Relaxed);
                let _ = crate::gaia_persist::mark_boot_stable();
                crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 210, "Diag reset & watchdog cleared");
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /diag ") || req_str.contains("GET /diag\r") {
                use std::sync::atomic::Ordering;
                let frame_ms = gaia_core::stutter_guard::LAST_FRAME_MS_X10.load(Ordering::Relaxed) as f32 / 10.0;
                let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(Ordering::Relaxed);
                let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(Ordering::Relaxed);
                let logs = crate::ring_log::export_logs_json();
                let html = format!(
                    "<!doctype html><html><head><meta charset='utf-8'><title>GAIA-TV Boîte Noire</title><style>body{{background:#0b0f14;color:#e6edf3;font-family:monospace;padding:24px}}pre{{background:#161b22;padding:16px;border-radius:8px;overflow:auto}}button{{background:#238636;color:#fff;border:none;padding:10px 14px;border-radius:8px;cursor:pointer;margin-right:8px;font-weight:700}}button.sec{{background:#30363d}}</style></head><body><h2>GAIA-TV OS — Boîte Noire Diagnostic</h2><p>Frame: {:.1} ms | Eco-VRAM Auto: {} | Heals: {}</p><div style='margin:12px 0'><button onclick='copyMd()'>📋 Copier rapport GitHub (Markdown)</button><button class='sec' onclick='resetDiag()'>🔄 Reset Watchdog</button></div><pre id='logs'>{}</pre><script>function copyMd(){{const md='### GAIA-TV OS Diagnostic\\n- Frame: {:.1} ms\\n- Eco-VRAM Auto: {}\\n- Stutter Heals: {}\\n```json\\n'+document.getElementById('logs').textContent+'\\n```';if(navigator.clipboard)navigator.clipboard.writeText(md);alert('Rapport Markdown prêt pour GitHub Issue');}}function resetDiag(){{fetch('/api/diag/reset').then(()=>location.reload());}}</script></body></html>",
                    frame_ms, eco, heals, logs, frame_ms, eco, heals
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(), html
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /ws") && req_str.to_ascii_lowercase().contains("upgrade: websocket") {
                let ws_key = req_str
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        if k.trim().eq_ignore_ascii_case("Sec-WebSocket-Key") {
                            Some(v.trim())
                        } else {
                            None
                        }
                    })
                    .unwrap_or("");
                if ws_key.is_empty() {
                    let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
                    return;
                }
                let accept = gaia_companion::ws_rfc6455::compute_accept_key(ws_key);
                let hs = format!(
                    "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                    accept
                );
                if s.write_all(hs.as_bytes()).is_err() {
                    return;
                }
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(30)));
                let mut buf = [0u8; 1024];
                loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if let Some((op, payload)) = gaia_companion::ws_rfc6455::decode_client_frame(&buf[..n]) {
                                if op == 8 {
                                    break;
                                } else if op == 9 {
                                    let _ = s.write_all(&[0x8A, 0x00]);
                                } else if op == 1 {
                                    let txt = String::from_utf8_lossy(&payload);
                                    let code_str = txt.trim().strip_prefix("c:").unwrap_or(txt.trim());
                                    if let Ok(code) = code_str.parse::<u32>() {
                                        let mapped = match code {
                                            19 => 3, // Up
                                            20 => 4, // Down
                                            21 => 1, // Left
                                            22 => 2, // Right
                                            23 | 96 => 5, // OK / Fire
                                            97 | 4 => 9, // Back
                                            99 => 5,
                                            100 => 24,
                                            x if x <= 33 => x,
                                            _ => 0,
                                        };
                                        if mapped > 0 {
                                            REMOTE_PENDING_CMD.store(mapped, Ordering::Relaxed);
                                        }
                                    }
                                    let ack = gaia_companion::ws_rfc6455::encode_text_frame("{\"ok\":true}");
                                    if s.write_all(&ack).is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                return;
            }
            else if req_str.contains("GET /gamepad") {
                let html = r##"<!doctype html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1,user-scalable=no'><title>GAIA Gamepad</title><style>body{margin:0;background:#0e1217;color:#eef2f7;font-family:system-ui,sans-serif;display:flex;flex-direction:column;align-items:center;padding:16px;gap:14px}.pad{display:grid;grid-template-columns:repeat(3,64px);gap:8px}.btn{height:58px;border-radius:14px;border:1px solid #2b3545;background:#1b222c;color:#fff;font-weight:700;font-size:16px;touch-action:manipulation}.btn:active{background:#3b82f6}.abxy{display:grid;grid-template-columns:repeat(2,74px);gap:10px}.cast{display:flex;gap:8px;width:100%;max-width:340px}.cast input{flex:1;padding:10px;border-radius:10px;border:1px solid #2b3545;background:#141a22;color:#fff}.badge{font-size:12px;padding:4px 10px;border-radius:99px;background:#1f2937;color:#93c5fd}</style></head><body><h3>GAIA Second Écran &amp; Gamepad <span id='wsb' class='badge'>HTTP</span></h3><div class='pad'><div></div><button class='btn' onclick="k(19)">▲</button><div></div><button class='btn' onclick="k(21)">◀</button><button class='btn' onclick="k(23)">OK</button><button class='btn' onclick="k(22)">▶</button><div></div><button class='btn' onclick="k(20)">▼</button><div></div></div><div class='abxy'><button class='btn' onclick="k(96)">A / FIRE</button><button class='btn' onclick="k(97)">B / BACK</button><button class='btn' onclick="k(99)">X / USE</button><button class='btn' onclick="k(100)">Y / MAP</button></div><div class='cast'><input id='cu' placeholder='https://youtu.be/...'><button class='btn' style='width:80px;height:42px' onclick='castUrl()'>Cast</button></div><button class='btn' style='width:220px;height:44px' onclick='scanDlna()'>Scanner LAN DLNA</button><pre id='out' style='font-size:12px;max-width:340px;white-space:pre-wrap'></pre><script>let ws=null;function initWs(){try{ws=new WebSocket((location.protocol==='https:'?'wss://':'ws://')+location.host+'/ws');ws.onopen=()=>{const b=document.getElementById('wsb');b.textContent='WS <15ms';b.style.color='#34d399';};ws.onclose=()=>{document.getElementById('wsb').textContent='HTTP';setTimeout(initWs,2000);};}catch(_){}}initWs();function k(c){if(navigator.vibrate)navigator.vibrate(25);if(ws&&ws.readyState===1){ws.send('c:'+c);}else{fetch('/cmd?c='+c);}}function castUrl(){const u=document.getElementById('cu').value;if(!u)return;fetch('/api/cast?url='+encodeURIComponent(u)).then(r=>r.json()).then(d=>document.getElementById('out').textContent=JSON.stringify(d));}function scanDlna(){document.getElementById('out').textContent='Scan SSDP...';fetch('/api/dlna').then(r=>r.json()).then(d=>document.getElementById('out').textContent=JSON.stringify(d,null,2));}</script></body></html>"##;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(), html
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /prefs/lang?") {
                let line = req_str[pos + 16..].lines().next().unwrap_or("");
                let code = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("v="))
                    .unwrap_or("fr");
                let lang = gaia_core::i18n::Lang::from_code(code);
                crate::prefs::set_lang(lang);
                let json = crate::prefs::prefs_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /prefs/hdmi?") {
                let line = req_str[pos + 16..].lines().next().unwrap_or("");
                let b = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("brand="))
                    .unwrap_or("auto");
                crate::prefs::set_hdmi_brand(gaia_core::onboarding::HdmiBrand::from_code(b));
                let json = crate::prefs::prefs_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /prefs/onboarding?") {
                let line = req_str[pos + 22..].lines().next().unwrap_or("");
                let act = line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n')
                    .find_map(|p| p.strip_prefix("action="))
                    .unwrap_or("next");
                let _ = crate::prefs::handle_onboarding_action(act);
                let json = crate::prefs::prefs_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /city/set?") {
                let line = req_str[pos + 14..].lines().next().unwrap_or("");
                let mut name = ""; let mut lat = ""; let mut lon = ""; let mut tz = ""; let mut email = "";
                for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                    if let Some(v) = part.strip_prefix("name=") { name = v; }
                    else if let Some(v) = part.strip_prefix("lat=") { lat = v; }
                    else if let Some(v) = part.strip_prefix("lon=") { lon = v; }
                    else if let Some(v) = part.strip_prefix("tz=") { tz = v; }
                    else if let Some(v) = part.strip_prefix("email=") { email = v; }
                }
                let name_d = crate::city_config::url_decode(name);
                let tz_d = crate::city_config::url_decode(tz);
                let email_d = crate::city_config::url_decode(email);
                let status = match (lat.parse::<f32>(), lon.parse::<f32>()) {
                    (Ok(a), Ok(b)) => crate::city_config::apply_city(&name_d, a, b, &tz_d, &email_d),
                    _ => " coordonnees invalides",
                };
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", status);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/convars") {
                let json = crate::convars::convars_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/logs") {
                let json = crate::ring_log::export_logs_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/solar/sky") {
                let json = crate::solar_globe::quebec_sky_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /calib/toggle") {
                let prev = crate::renderer::CALIB_PATTERN_MODE.load(Ordering::Relaxed);
                let next = (prev + 1) % 3;
                crate::renderer::CALIB_PATTERN_MODE.store(next, Ordering::Relaxed);
                let label = match next { 1 => "HDR 10-step + RGBW", 2 => "Grille 4K", _ => "Désactivée" };
                let json = format!("{{\"ok\":true,\"calib_mode\":{},\"label\":\"{}\"}}", next, label);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/speedtest") {
                let payload = vec![b'G'; 262_144];
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = s.write_all(hdr.as_bytes());
                let _ = s.write_all(&payload);
                return;
            }
            else if req_str.contains("GET /api/hdmi") {
                let raw = std::fs::read_to_string(crate::paths::HDMI_INPUTS_PATH).unwrap_or_default();
                let entries: Vec<String> = raw.lines().filter_map(|l| {
                    let (k, v) = l.split_once('|')?;
                    Some(format!("{{\"port\":\"{}\",\"label\":\"{}\"}}", k.trim(), v.trim().replace('"', "'")))
                }).collect();
                let json = format!("{{\"inputs\":[{}]}}", entries.join(","));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/ha/status") {
                let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
                let configured = cfg.trim().contains('|');
                let json = format!("{{\"ok\":true,\"configured\":{}}}", configured);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/ha/config") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                let ok = body.contains('|') && std::fs::write(crate::paths::HA_CONFIG_PATH, body).is_ok();
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/ha/entities") {
                let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
                let json = if let Some((url, tok)) = cfg.trim().split_once('|') {
                    match ha_http_call(url.trim(), tok.trim(), "GET", "/api/states", "") {
                        Ok(raw) => format!("{{\"ok\":true,\"entities\":[{}]}}", extract_ha_entities_json(&raw).join(",")),
                        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\",\"entities\":[]}}", e),
                    }
                } else {
                    "{\"ok\":false,\"error\":\"HA non configuré\",\"entities\":[]}".to_string()
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/ha/toggle?entity=") {
                let ent = req_str[pos + 26..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let domain = ent.split('.').next().unwrap_or("homeassistant");
                let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
                let json = if let Some((url, tok)) = cfg.trim().split_once('|') {
                    let path = format!("/api/services/{}/toggle", domain);
                    let body = format!("{{\"entity_id\":\"{}\"}}", ent);
                    match ha_http_call(url.trim(), tok.trim(), "POST", &path, &body) {
                        Ok(_) => format!("{{\"ok\":true,\"entity\":\"{}\"}}", ent),
                        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                    }
                } else {
                    "{\"ok\":false,\"error\":\"HA non configuré\"}".to_string()
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/watch_next") {
                let raw = std::fs::read_to_string(crate::paths::WATCH_NEXT_PATH).unwrap_or_default();
                let entries: Vec<String> = raw.lines().take(6).filter_map(|l| {
                    let (t, u) = l.split_once('|')?;
                    Some(format!("{{\"title\":\"{}\",\"uri\":\"{}\"}}", t.trim().replace('"', "'"), u.trim().replace('"', "'")))
                }).collect();
                let json = format!("{{\"items\":[{}]}}", entries.join(","));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /nav/ctx") {
                REMOTE_PENDING_CMD.store(37, Ordering::Relaxed);
            }
            else if req_str.contains("GET /api/accounts/remove") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
                let ok = crate::accounts::remove_account(id);
                if ok { crate::notif_toast::push("Compte supprimé", crate::notif_toast::NotifKind::Info); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/accounts/add") {
                let q = |key: &str| -> String {
                    let pat = format!("{}=", key);
                    req_str.split(&pat).nth(1)
                        .and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next())
                        .map(crate::city_config::url_decode)
                        .unwrap_or_default()
                };
                let label = q("label");
                let email = q("email");
                let kind = crate::accounts::AccountKind::from_str(&q("kind"));
                let url = q("url");
                let json = match crate::accounts::add_account(&label, &email, kind, &url) {
                    Ok(id) => {
                        crate::notif_toast::push(&format!("Compte {} ajouté", email), crate::notif_toast::NotifKind::Success);
                        format!("{{\"ok\":true,\"id\":{}}}", id)
                    }
                    Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/accounts") {
                let json = crate::accounts::accounts_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/sleep/status") {
                let json = crate::sleep_timer::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/sleep") {
                let mins = req_str.split("min=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
                crate::sleep_timer::set_minutes(mins);
                let json = crate::sleep_timer::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/vpn/status") {
                let json = crate::vpn_tunnel::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/vpn/switch") {
                let reg_str = req_str.split("region=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("off");
                let reg = crate::vpn_tunnel::VpnRegion::from_code(reg_str);
                let _ = crate::vpn_tunnel::request_switch(reg);
                let json = crate::vpn_tunnel::status_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/vpn/config") {
                let reg_str = req_str.split("region=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("qc");
                let reg = crate::vpn_tunnel::VpnRegion::from_code(reg_str);
                let mut body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                let clen: usize = req_str.lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
                    .and_then(|l| l.split(':').nth(1))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
                if clen > 0 && body.len() < clen {
                    if req_str.to_ascii_lowercase().contains("expect: 100-continue") {
                        let _ = s.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
                    }
                    let _ = s.set_read_timeout(Some(Duration::from_millis(1200)));
                    let mut buf = [0u8; 2048];
                    while body.len() < clen && body.len() < 16384 {
                        match s.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(rn) => body.push_str(&String::from_utf8_lossy(&buf[..rn])),
                        }
                    }
                }
                let json = match crate::vpn_tunnel::save_config(reg, &body) {
                    Ok(()) => {
                        crate::notif_toast::push(&format!("Config VPN {} enregistrée", reg.label()), crate::notif_toast::NotifKind::Success);
                        "{\"ok\":true}".to_string()
                    }
                    Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/recent") {
                let json = crate::gaia_persist::recent_targets_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/apps/installed") {
                let json = crate::app_grid::installed_apps_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/boot_status") {
                let bt_path = if cfg!(target_os = "android") {
                    crate::paths::BOOT_TARGET_PATH
                } else {
                    "boot_target.txt"
                };
                let cur = std::fs::read_to_string(bt_path).unwrap_or_default().trim().to_string();
                let json = format!("{{\"boot_target\":\"{}\"}}", if cur.is_empty() { "off" } else { cur.as_str() });
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/set") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(99);
                let title_raw = req_str.split("title=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("");
                let title = crate::city_config::url_decode(title_raw);
                let ok = crate::tile_config::set_tile_title(id, &title);
                if ok { crate::notif_toast::push(&format!("Tuile {} renommée", id), crate::notif_toast::NotifKind::Success); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/hide") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(99);
                let hid = req_str.split("hidden=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("0") == "1";
                let ok = crate::tile_config::set_tile_hidden(id, hid);
                if ok { crate::notif_toast::push(if hid { "Tuile masquée" } else { "Tuile affichée" }, crate::notif_toast::NotifKind::Info); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/move") {
                let id = req_str.split("id=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(99);
                let dir = req_str.split("dir=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                let ok = crate::tile_config::move_dock_tile(id, dir);
                if ok { crate::notif_toast::push("Ordre du dock mis à jour", crate::notif_toast::NotifKind::Success); }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles/reset") {
                crate::tile_config::reset_all();
                crate::notif_toast::push("Tuiles réinitialisées", crate::notif_toast::NotifKind::Info);
                let json = "{\"ok\":true}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/tiles") {
                let json = crate::tile_config::to_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/notify") {
                let msg_raw = req_str.split("msg=").nth(1).and_then(|v| v.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next()).unwrap_or("");
                let msg = crate::city_config::url_decode(msg_raw);
                crate::notif_toast::push(&msg, crate::notif_toast::NotifKind::Info);
                let json = "{\"ok\":true}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/boot") {
                let target = req_str.split("target=").nth(1)
                    .and_then(|s| s.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next())
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(target);
                let bt_path = if cfg!(target_os = "android") {
                    crate::paths::BOOT_TARGET_PATH
                } else {
                    "boot_target.txt"
                };
                if dec.is_empty() || dec.eq_ignore_ascii_case("off") {
                    let _ = std::fs::remove_file(bt_path);
                    crate::notif_toast::push("Boot Direct désactivé", crate::notif_toast::NotifKind::Info);
                } else {
                    let _ = std::fs::write(bt_path, dec.trim());
                    crate::notif_toast::push(&format!("Boot Direct : {}", dec.trim()), crate::notif_toast::NotifKind::Success);
                }
                let json = format!("{{\"ok\":true,\"boot_target\":\"{}\"}}", dec.trim().replace('"', "'"));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/gemini/status") {
                let p = if cfg!(target_os = "android") { crate::paths::GEMINI_KEY_PATH } else { "gemini_key.txt" };
                let has_key = std::fs::read_to_string(p).map_or(false, |s| !s.trim().is_empty());
                let json = format!("{{\"ok\":true,\"cloud_key_configured\":{}}}", has_key);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/gemini/key") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                let p = if cfg!(target_os = "android") { crate::paths::GEMINI_KEY_PATH } else { "gemini_key.txt" };
                let ok = if body.is_empty() { let _ = std::fs::remove_file(p); true } else { std::fs::write(p, body).is_ok() };
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/gemini/cmd?q=") {
                let raw_q = req_str[pos + 22..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let dec = crate::city_config::url_decode(raw_q);
                let msg = crate::automation_links::exec_gemini_voice_command(&dec);
                crate::notif_toast::push(&format!("Gemini : {}", msg), crate::notif_toast::NotifKind::Info);
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", msg.replace('"', "'"));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/media/scan") {
                let mut found: Vec<String> = Vec::new();
                let mut dirs: Vec<String> = vec![
                    "/sdcard/Download".into(),
                    "/sdcard/Movies".into(),
                    "/sdcard/Music".into(),
                    "/sdcard/Android/data/org.gaiatv.gaia/files".into(),
                ];
                if let Ok(rd) = std::fs::read_dir("/mnt/media_rw") {
                    for e in rd.flatten().take(4) {
                        dirs.push(e.path().to_string_lossy().to_string());
                    }
                }
                for dir in &dirs {
                    if let Ok(rd) = std::fs::read_dir(dir) {
                        for e in rd.flatten().take(32) {
                            let p = e.path();
                            if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
                                let el = ext.to_ascii_lowercase();
                                if matches!(el.as_str(), "cbz" | "cbr" | "mp4" | "mkv" | "flac" | "wav") {
                                    let name = e.file_name().to_string_lossy().replace('"', "'");
                                    let full = p.to_string_lossy().replace('"', "'");
                                    found.push(format!("{{\"name\":\"{}\",\"ext\":\"{}\",\"path\":\"{}\"}}", name, el, full));
                                }
                            }
                        }
                    }
                }
                let json = format!("{{\"ok\":true,\"count\":{},\"files\":[{}]}}", found.len(), found.join(","));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/media/open?path=") {
                let raw_p = req_str[pos + 25..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                let dec = crate::city_config::url_decode(raw_p);
                let ok = !dec.trim().is_empty();
                if ok {
                    crate::ipc_ram::send_abstract_ipc(&format!("MEDIA_PATH:{}", dec.trim()));
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/radio/list") {
                let json = "{\"ok\":true,\"stations\":[{\"idx\":0,\"name\":\"FIP Radio (France)\",\"url\":\"https://icecast.radiofrance.fr/fip-hifi.aac\"},{\"idx\":1,\"name\":\"FIP Jazz\",\"url\":\"https://icecast.radiofrance.fr/fipjazz-hifi.aac\"},{\"idx\":2,\"name\":\"FIP Electro / Lo-Fi\",\"url\":\"https://icecast.radiofrance.fr/fipelectro-hifi.aac\"},{\"idx\":3,\"name\":\"ICI Musique Québec\",\"url\":\"https://rcavliveaudio.akamaized.net/hls/live/2006635/P-2QMTL0_MTL/master.m3u8\"}]}";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/radio/play?idx=") {
                let idx = req_str[pos + 24..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("0").parse::<usize>().unwrap_or(0);
                let urls = [
                    ("FIP Radio", "https://icecast.radiofrance.fr/fip-hifi.aac"),
                    ("FIP Jazz", "https://icecast.radiofrance.fr/fipjazz-hifi.aac"),
                    ("FIP Electro", "https://icecast.radiofrance.fr/fipelectro-hifi.aac"),
                    ("ICI Musique QC", "https://rcavliveaudio.akamaized.net/hls/live/2006635/P-2QMTL0_MTL/master.m3u8"),
                ];
                let (name, url) = urls[idx.min(urls.len() - 1)];
                crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", url));
                crate::notif_toast::push(&format!("Radio : {}", name), crate::notif_toast::NotifKind::Info);
                let json = format!("{{\"ok\":true,\"station\":\"{}\"}}", name);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/debloat/scan") {
                let apps = crate::jni_bridge::get_installed_apps_snapshot();
                let bloat: Vec<String> = apps.iter().filter(|(_, p)| {
                    let pl = p.to_ascii_lowercase();
                    pl.contains("tcl.bi") || pl.contains("tcl.analytics") || pl.contains("partnercustomizer")
                        || pl.contains("tcl.usercenter") || pl.contains("tcl.browser") || pl.contains("tcl.gamecenter")
                }).map(|(t, p)| format!("{{\"title\":\"{}\",\"pkg\":\"{}\"}}", t.replace('"', "'"), p.replace('"', "'"))).collect();
                let json = format!("{{\"ok\":true,\"total_apps\":{},\"bloat_count\":{},\"bloat\":[{}]}}", apps.len(), bloat.len(), bloat.join(","));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/links/set") {
                let first_line = req_str.lines().next().unwrap_or("");
                let trig = first_line.split("trigger=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                let targets: Vec<u8> = first_line.split("targets=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()).unwrap_or("")
                    .split(',').filter_map(|s| s.trim().parse::<u8>().ok()).collect();
                let ok = crate::automation_links::save_link_rule(trig, &targets);
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/links") {
                let json = crate::automation_links::links_json();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/scene?name=") {
                let first_line = req_str.lines().next().unwrap_or("");
                let sname = first_line.split("name=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()).unwrap_or("standard");
                let msg = crate::automation_links::apply_scene_macro(sname);
                crate::notif_toast::push(msg, crate::notif_toast::NotifKind::Success);
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", msg);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/usb/status") {
                let free_gb = crate::modules_90::free_storage_gb();
                let usb = crate::modules_90::detect_usb_mounts_summary();
                let json = format!("{{\"ok\":true,\"free_gb\":{:.2},\"usb\":\"{}\"}}", free_gb, usb.replace('"', "'"));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/iptv/set") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                let p_path = if cfg!(target_os = "android") { crate::paths::IPTV_CUSTOM_PATH } else { "iptv_custom.m3u" };
                let ok = !body.is_empty() && std::fs::write(p_path, body).is_ok();
                let ch_cnt = body.lines().filter(|l| l.trim_start().starts_with("#EXTINF")).count();
                let json = format!("{{\"ok\":{},\"channels\":{}}}", ok, ch_cnt);
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/list/") || req_str.contains("GET /api/list?") {
                let first_line = req_str.lines().next().unwrap_or("");
                let is_chores = first_line.contains("kind=chores");
                let path = match (cfg!(target_os = "android"), is_chores) {
                    (true, false) => crate::paths::SHOP_LIST_PATH,
                    (true, true) => crate::paths::CHORES_LIST_PATH,
                    (false, false) => "shop_list.txt",
                    (false, true) => "chores_list.txt",
                };
                let mut raw = std::fs::read_to_string(path).unwrap_or_default();
                if first_line.contains("/api/list/add") {
                    if let Some(t) = first_line.split("text=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()) {
                        let dec = crate::city_config::url_decode(t);
                        let clean = dec.trim().replace('\n', " ");
                        if !clean.is_empty() {
                            if !raw.is_empty() && !raw.ends_with('\n') { raw.push('\n'); }
                            raw.push_str(&format!("[ ] {}\n", clean));
                            let _ = std::fs::write(path, &raw);
                        }
                    }
                } else if first_line.contains("/api/list/toggle") {
                    if let Some(idx_s) = first_line.split("idx=").nth(1).and_then(|x| x.split(|c| c == '&' || c == ' ').next()) {
                        if let Ok(target_i) = idx_s.parse::<usize>() {
                            let mut lines: Vec<String> = raw.lines().map(|l| l.to_string()).collect();
                            if let Some(line) = lines.get_mut(target_i) {
                                if let Some(rest) = line.strip_prefix("[ ] ") {
                                    *line = format!("[x] {}", rest);
                                } else if let Some(rest) = line.strip_prefix("[x] ") {
                                    *line = format!("[ ] {}", rest);
                                }
                                raw = lines.join("\n") + "\n";
                                let _ = std::fs::write(path, &raw);
                            }
                        }
                    }
                } else if first_line.contains("/api/list/clear") {
                    raw.clear();
                    let _ = std::fs::remove_file(path);
                }
                let items_json: Vec<String> = raw.lines().filter(|l| !l.trim().is_empty()).enumerate().map(|(i, l)| {
                    let (done, txt) = if let Some(r) = l.strip_prefix("[x] ") { (true, r) } else if let Some(r) = l.strip_prefix("[ ] ") { (false, r) } else { (false, l) };
                    format!("{{\"idx\":{},\"done\":{},\"text\":\"{}\"}}", i, done, txt.replace('"', "'"))
                }).collect();
                let json = format!("{{\"ok\":true,\"items\":[{}]}}", items_json.join(","));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/postit/set") {
                let raw_t = req_str.split("text=").nth(1)
                    .and_then(|s| s.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next())
                    .unwrap_or("");
                let dec = crate::city_config::url_decode(raw_t);
                let p_path = if cfg!(target_os = "android") {
                    crate::paths::POSTIT_PATH
                } else {
                    "postit.txt"
                };
                if dec.trim().is_empty() {
                    let _ = std::fs::remove_file(p_path);
                    crate::notif_toast::push("Post-It effacé", crate::notif_toast::NotifKind::Info);
                } else {
                    let _ = std::fs::write(p_path, dec.trim());
                    crate::notif_toast::push(&format!("Post-It : {}", dec.trim()), crate::notif_toast::NotifKind::Success);
                }
                let json = format!("{{\"ok\":true,\"text\":\"{}\"}}", dec.trim().replace('"', "'"));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/postit") {
                let p_path = if cfg!(target_os = "android") {
                    crate::paths::POSTIT_PATH
                } else {
                    "postit.txt"
                };
                let cur = std::fs::read_to_string(p_path).unwrap_or_default();
                let json = format!("{{\"text\":\"{}\"}}", cur.trim().replace('"', "'").replace('\n', " "));
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json.len(), json);
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/roms") {
                let json = crate::app_grid::roms_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/toolbox/diag") {
                let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
                let roms_cnt = crate::app_grid::scan_tv_roms().len();
                let hits = LAN_CLIENT_HITS.load(Ordering::Relaxed);
                let wol_mac = std::fs::read_to_string(crate::paths::WOL_MAC_PATH)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let json = format!(
                    "{{\"ok\":true,\"temp_c\":{:.1},\"ram_mb\":{},\"roms\":{},\"hits\":{},\"persist\":true,\"wol_mac\":\"{}\"}}",
                    temp, free_ram, roms_cnt, hits, wol_mac
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /nav/hdmi/1") {
                crate::ipc_ram::send_abstract_ipc("HDMI:HDMI1");
            }
            else if req_str.contains("GET /nav/hdmi/2") {
                crate::ipc_ram::send_abstract_ipc("HDMI:HDMI2");
            }
            else if req_str.contains("GET /nav/hdmi/3") {
                crate::ipc_ram::send_abstract_ipc("HDMI:HDMI3");
            }
            else if let Some(pos) = req_str.find("GET /api/vol?pct=") {
                let tok = req_str[pos + 17..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("50");
                let pct = tok.parse::<u8>().unwrap_or(50).min(100);
                crate::audio::set_master_volume_pct(pct);
                crate::ipc_ram::send_abstract_ipc(&format!("VOL:{}", pct));
                let json = format!("{{\"ok\":true,\"vol\":{}}}", pct);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/voice") {
                crate::ipc_ram::send_abstract_ipc("VOICE_LISTEN");
                let json = "{\"ok\":true,\"msg\":\"Ecoute du micro demandee (reponse a venir)\"}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/pip?url=") {
                let raw = req_str[pos + 17..].split_whitespace().next().unwrap_or("");
                let url = raw.replace("%3A", ":").replace("%2F", "/").replace("%3F", "?").replace("%3D", "=").replace("%26", "&");
                if !url.is_empty() {
                    crate::ipc_ram::send_abstract_ipc(&format!("PIP_MEDIA:{}", url));
                }
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/resume") {
                let recents = crate::gaia_persist::load_recent_targets();
                let json = if let Some((label, target)) = recents.first() {
                    if target.starts_with("HDMI:") || target.starts_with("APP:") || target.starts_with("WAD:") {
                        crate::ipc_ram::send_abstract_ipc(target);
                    } else {
                        crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", target));
                    }
                    crate::notif_toast::push(&format!("▶ Reprise : {}", label), crate::notif_toast::NotifKind::Info);
                    format!("{{\"ok\":true,\"label\":\"{}\"}}", label.replace('"', "'"))
                } else {
                    "{\"ok\":false,\"error\":\"Aucune session récente\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/clipboard") {
                let txt = std::fs::read_to_string(crate::paths::CLIPBOARD_PATH).unwrap_or_default();
                let esc = txt.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "");
                let json = format!("{{\"ok\":true,\"text\":\"{}\"}}", esc);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/clipboard") {
                let mut body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim().to_string();
                if body.starts_with('{') {
                    if let Some(t) = body.split("\"text\"").nth(1).and_then(|v| v.split('"').nth(1)) {
                        body = t.to_string();
                    }
                }
                let ok = !body.is_empty();
                if ok {
                    let _ = std::fs::write(crate::paths::CLIPBOARD_PATH, &body);
                    crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", body));
                    crate::notif_toast::push("📋 Presse-papiers TV mis à jour", crate::notif_toast::NotifKind::Info);
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/handoff") || req_str.contains("GET /api/handoff") {
                let mut body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim().to_string();
                if body.is_empty() {
                    if let Some(pos) = req_str.find("url=") {
                        body = req_str[pos + 4..].split_whitespace().next().unwrap_or("")
                            .replace("%3A", ":").replace("%2F", "/").replace("%3F", "?").replace("%3D", "=").replace("%26", "&");
                    }
                } else if body.starts_with('{') {
                    if let Some(u) = body.split("\"url\"").nth(1).and_then(|v| v.split('"').nth(1)) {
                        body = u.to_string();
                    }
                }
                let ok = body.starts_with("http://") || body.starts_with("https://");
                if ok {
                    crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", body));
                    crate::notif_toast::push("📱 Lien reçu → Lancement TV", crate::notif_toast::NotifKind::Success);
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/text") {
                let mut body = req_str.split("\r\n\r\n").nth(1).unwrap_or("").trim().to_string();
                if body.starts_with('{') {
                    if let Some(t) = body.split("\"text\"").nth(1).and_then(|v| v.split('"').nth(1)) {
                        body = t.to_string();
                    }
                }
                let ok = !body.is_empty();
                if ok {
                    crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", body));
                    crate::notif_toast::push("⌨️ Texte reçu depuis compagnon", crate::notif_toast::NotifKind::Info);
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("POST /api/touch") {
                let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("");
                let src = if !body.is_empty() { body } else { req_str.as_ref() };
                let parse_num = |key: &str| -> i32 {
                    src.split(key).nth(1)
                        .and_then(|v| v.trim_start_matches(|c: char| c == ':' || c == '=' || c == ' ').split(|c: char| !c.is_ascii_digit() && c != '-').next())
                        .and_then(|n| n.parse::<i32>().ok())
                        .unwrap_or(0)
                };
                let dx = parse_num("dx");
                let dy = parse_num("dy");
                let click = parse_num("click");
                if click > 0 {
                    REMOTE_PENDING_CMD.store(5, Ordering::Relaxed);
                } else {
                    let ax = TOUCH_DX_ACCUM.fetch_add(dx, Ordering::Relaxed) + dx;
                    let ay = TOUCH_DY_ACCUM.fetch_add(dy, Ordering::Relaxed) + dy;
                    if ax.abs() >= 24 {
                        TOUCH_DX_ACCUM.store(0, Ordering::Relaxed);
                        REMOTE_PENDING_CMD.store(if ax < 0 { 1 } else { 2 }, Ordering::Relaxed);
                    } else if ay.abs() >= 24 {
                        TOUCH_DY_ACCUM.store(0, Ordering::Relaxed);
                        REMOTE_PENDING_CMD.store(if ay < 0 { 3 } else { 4 }, Ordering::Relaxed);
                    }
                }
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/cast?url=") {
                let raw = req_str[pos + 18..].split_whitespace().next().unwrap_or("");
                let url = raw.replace("%3A", ":").replace("%2F", "/").replace("%3F", "?").replace("%3D", "=").replace("%26", "&");
                let low = url.to_ascii_lowercase();
                let mut ok = low.starts_with("http://") || low.starts_with("https://");
                if ok {
                    let rest = &url[url.find("://").unwrap() + 4..];
                    let hostport = rest.split('/').next().unwrap_or("");
                    let hostport = hostport.rsplit('@').next().unwrap_or(hostport);
                    let (host, port) = match hostport.rsplit_once(':') {
                        Some((h, p)) => (h, p.parse::<u16>().ok()),
                        None => (hostport, None),
                    };
                    let bad_host = host.is_empty() || host == "0.0.0.0" || host == "[::1]"
                        || host == "::1" || host.starts_with("127.") || host.starts_with("169.254.");
                    let bad_port = port.map(|p| p == 0).unwrap_or(false);
                    ok = !bad_host && !bad_port;
                }
                if ok {
                    crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", url));
                }
                let json = format!("{{\"ok\":{}}}", ok);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/kbd?text=") {
                let raw = req_str[pos + 18..].split_whitespace().next().unwrap_or("");
                let txt = raw.replace("%20", " ").replace('+', " ").replace("%3A", ":").replace("%2F", "/");
                if !txt.is_empty() {
                    crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", txt));
                }
                let json = "{\"ok\":true,\"verified\":false,\"msg\":\"Texte transmis au clavier (non verifie)\"}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/wol") {
                let mac_path = crate::paths::WOL_MAC_PATH;
                let mut mac_str = std::fs::read_to_string(mac_path).unwrap_or_default();
                if let Some(pos) = req_str.find("mac=") {
                    let raw = req_str[pos + 4..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("");
                    let clean = raw.replace("%3A", ":").replace('-', ":");
                    if clean.len() >= 11 {
                        let _ = std::fs::write(mac_path, &clean);
                        mac_str = clean;
                    }
                }
                let parts: Vec<&str> = mac_str.trim().split(':').collect();
                let mut mac = [0xFFu8; 6];
                let mut valid = mac_str.trim().len() >= 11 && parts.len() == 6;
                if valid {
                    for i in 0..6 {
                        match u8::from_str_radix(parts[i], 16) {
                            Ok(b) => mac[i] = b,
                            Err(_) => { valid = false; break; }
                        }
                    }
                }
                let (ok, msg) = if valid {
                    (crate::modules_90::send_wol_magic_packet(mac), format!("WOL envoyé ({})", mac_str.trim()))
                } else {
                    (false, "MAC manquant ou invalide (AA:BB:CC:DD:EE:FF)".to_string())
                };
                let json = format!("{{\"ok\":{},\"mac\":\"{}\",\"msg\":\"{}\"}}", ok, mac_str.trim(), msg);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/modules90/toggle?id=") {
                let mut new_active = false;
                if let Some(pos) = req_str.find("GET /api/modules90/toggle?id=") {
                    let tok = req_str[pos + 29..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("0");
                    if let Ok(id) = tok.parse::<u8>() {
                        if (1..=90).contains(&id) {
                            new_active = crate::modules_90::toggle_global_bit(id);
                            crate::modules_90::REMOTE_MOD90_TOGGLE.store(id, Ordering::Relaxed);
                        }
                    }
                }
                let json = format!("{{\"ok\":true,\"active\":{}}}", new_active);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/modules90") {
                let json = crate::modules_90::modules_90_json();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/store/status") {
                let json = std::fs::read_to_string(crate::paths::STORE_STATUS_PATH)
                    .unwrap_or_else(|_| "{\"id\":\"\",\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}".to_string());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/store/dl?id=") {
                let id = req_str[pos + 21..].split(&['&', ' ', '\r', '\n'][..]).next().unwrap_or("");
                let spec = match id {
                    "smarttube" => Some(("smarttube", "https://github.com/yuliskov/SmartTube/releases/latest/download/SmartTube_stable.apk", "SmartTube.apk", "0")),
                    "kodi"      => Some(("kodi",      "https://mirrors.kodi.tv/releases/android/arm/kodi-21.1-Omega-armeabi-v7a.apk", "Kodi-ARMv7.apk", "0")),
                    "vlc"       => Some(("vlc",       "https://get.videolan.org/vlc-android/3.5.4/VLC-Android-3.5.4-armeabi-v7a.apk", "VLC-ARMv7.apk", "0")),
                    "moonlight" => Some(("moonlight", "https://github.com/moonlight-stream/moonlight-android/releases/latest/download/app-nonRoot-release.apk", "Moonlight.apk", "0")),
                    "retroarch" => Some(("retroarch", "https://buildbot.libretro.com/stable/1.19.1/android/RetroArch_ra32.apk", "RetroArch_ra32.apk", "0")),
                    "fdroid"    => Some(("fdroid",    "https://f-droid.org/F-Droid.apk", "F-Droid.apk", "0")),
                    "freedoom"  => Some(("freedoom",  "https://github.com/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip", "freedoom.zip", "1")),
                    _ => None,
                };
                let json = if let Some((sid, url, fname, is_wad)) = spec {
                    crate::ipc_ram::send_abstract_ipc(&format!("STORE_DL:{}|{}|{}|{}", sid, url, fname, is_wad));
                    format!("{{\"ok\":true,\"id\":\"{}\",\"msg\":\"Téléchargement démarré\"}}", sid)
                } else {
                    "{\"ok\":false,\"msg\":\"App inconnue\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/store") {
                let installed_txt = std::fs::read_to_string(crate::paths::INSTALLED_APPS_PATH).unwrap_or_default();
                let freedoom_ok = std::path::Path::new(crate::paths::WAD_FREEDOOM1).exists();
                let apps = [
                    ("smarttube", "SmartTube",        "VIDÉO · OPEN SOURCE", "YouTube sans pub pour Android TV", installed_txt.contains("smarttube")),
                    ("kodi",      "Kodi 21 ARMv7",    "MEDIA · OPEN SOURCE", "Media Center SMB/DLNA/IPTV",       installed_txt.contains("xbmc.kodi")),
                    ("vlc",       "VLC Android",      "LECTEUR · OPEN",      "Lecteur vidéo universel 4K",       installed_txt.contains("videolan.vlc")),
                    ("moonlight", "Moonlight TV",     "STREAM · OPEN",       "Stream PC 4K 120Hz (Sunshine)",    installed_txt.contains("limelight")),
                    ("retroarch", "RetroArch 32-bit", "ÉMULATEUR · OPEN",    "Multi-consoles Libretro ARMv7",    installed_txt.contains("retroarch")),
                    ("fdroid",    "F-Droid Store",    "STORE · OPEN SOURCE", "Catalogue complet d'apps libres",  installed_txt.contains("fdroid")),
                    ("freedoom",  "Freedoom 1+2 WAD", "JEU · LIBRE (.WAD)",  "FPS libre prêt dans GAIA DOOM",    freedoom_ok),
                ];
                let mut json = String::with_capacity(1024);
                json.push('[');
                for (i, (id, name, cat, desc, inst)) in apps.iter().enumerate() {
                    if i > 0 { json.push(','); }
                    json.push_str(&format!(
                        "{{\"id\":\"{}\",\"name\":\"{}\",\"cat\":\"{}\",\"desc\":\"{}\",\"installed\":{}}}",
                        id, name, cat, desc, inst
                    ));
                }
                json.push(']');
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /api/launch_path?path=") {
                let line = req_str[pos + 26..].split_whitespace().next().unwrap_or("");
                let decoded = crate::city_config::url_decode(line);
                let safe_prefix = decoded.starts_with("/sdcard/")
                    || decoded.starts_with("/mnt/")
                    || decoded.starts_with("/storage/")
                    || decoded.starts_with(crate::paths::ANDROID_APP_ROOT_SLASH);
                let exists = safe_prefix && !decoded.contains("..") && !decoded.contains('\0')
                    && std::fs::metadata(&decoded).map(|m| m.is_file()).unwrap_or(false);
                if !exists {
                    let json = "{\"ok\":false,\"err\":\"not_found\"}";
                    let resp = format!(
                        "HTTP/1.1 404 Not Found
\nContent-Type: application/json; charset=utf-8
\nAccess-Control-Allow-Origin: *
\nContent-Length: {}
\nConnection: close
\n
\n{}",
                        json.len(), json
                    );
                    let _ = s.write_all(resp.as_bytes());
                    return;
                }
                if let Ok(mut guard) = REMOTE_CUSTOM_ROM_PATH.lock() {
                    *guard = Some(decoded);
                }
                let json = "{\"ok\":true}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("POST /api/upload?name=") {
                let line = req_str[pos + 22..].split_whitespace().next().unwrap_or("upload.bin");
                let raw_name = line.replace("%20", "_");
                let safe_name: String = raw_name
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("upload.bin")
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
                    .collect();
                let hdr_end = req[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(n);
                let content_len = req_str
                    .lines()
                    .find_map(|l| {
                        let lo = l.to_ascii_lowercase();
                        lo.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(n.saturating_sub(hdr_end))
                    .min(32 * 1024 * 1024);
                let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
                let ext = std::path::Path::new(&safe_name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                let is_photo = matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp");
                let allowed = is_photo || matches!(ext.as_str(), "wad" | "nes" | "sfc" | "smc" | "gba" | "gb" | "gbc" | "md" | "gen" | "zip" | "7z" | "m3u");
                let json = if allowed && !safe_name.is_empty() && content_len > 0 {
                    let target_dir = if ext == "wad" {
                        crate::paths::ANDROID_WADS_DIR
                    } else if is_photo {
                        "/sdcard/Pictures/GAIA"
                    } else {
                        "/sdcard/ROMs"
                    };
                    let _ = std::fs::create_dir_all(target_dir);
                    let dest = if is_photo {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        format!("{}/photo_{}.{}", target_dir, ts, ext)
                    } else {
                        format!("{}/{}", target_dir, safe_name)
                    };
                    match std::fs::File::create(&dest) {
                        Ok(f) => {
                            let mut writer = std::io::BufWriter::with_capacity(32 * 1024, f);
                            let initial = &req[hdr_end..n];
                            let first_len = initial.len().min(content_len);
                            let mut written = 0usize;
                            let mut write_err = false;
                            if first_len > 0 {
                                if std::io::Write::write_all(&mut writer, &initial[..first_len]).is_err() {
                                    write_err = true;
                                } else {
                                    written += first_len;
                                }
                            }
                            let mut chunk = [0u8; 32 * 1024];
                            while !write_err && written < content_len {
                                match s.read(&mut chunk) {
                                    Ok(0) | Err(_) => break,
                                    Ok(k) => {
                                        let need = (content_len - written).min(k);
                                        if std::io::Write::write_all(&mut writer, &chunk[..need]).is_err() {
                                            write_err = true;
                                            break;
                                        }
                                        written += need;
                                    }
                                }
                            }
                            if !write_err && std::io::Write::flush(&mut writer).is_ok() && written > 0 {
                                if is_photo {
                                    if let Ok(rd) = std::fs::read_dir("/sdcard/Pictures/GAIA") {
                                        let mut photos: Vec<_> = rd.flatten().filter(|e| e.path().is_file()).collect();
                                        if photos.len() > 10 {
                                            photos.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
                                            for old in photos.iter().take(photos.len() - 10) {
                                                let _ = std::fs::remove_file(old.path());
                                            }
                                        }
                                    }
                                    crate::notif_toast::push("🖼️ Photo reçue → Cadre Photo", crate::notif_toast::NotifKind::Success);
                                    crate::ipc_ram::send_abstract_ipc(&format!("PHOTO_FRAME:{}", dest));
                                }
                                format!("{{\"ok\":true,\"path\":\"{}\",\"bytes\":{}}}", dest, written)
                            } else {
                                let _ = std::fs::remove_file(&dest);
                                "{\"ok\":false,\"err\":\"write_failed\"}".to_string()
                            }
                        }
                        Err(_) => "{\"ok\":false,\"err\":\"write_failed\"}".to_string(),
                    }
                } else {
                    "{\"ok\":false,\"err\":\"invalid_file\"}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/wled/ip") {
                let mut ok = true;
                if let Some(pos) = req_str.find("ip=") {
                    let raw = req_str[pos + 3..].split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n').next().unwrap_or("");
                    ok = crate::convars::set_wled_ip_str(raw);
                    if ok {
                        crate::notif_toast::push(&format!("💡 WLED IP : {}", crate::convars::get_wled_ip_str()), crate::notif_toast::NotifKind::Info);
                    }
                }
                let json = format!("{{\"ok\":{},\"ip\":\"{}\"}}", ok, crate::convars::get_wled_ip_str());
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if req_str.contains("GET /api/telemetry") {
                let (temp_c, free_ram_mb) = crate::powervr_cache::read_tv_vitals();
                let vmrss_kb = std::fs::read_to_string("/proc/self/status").ok()
                    .and_then(|st| st.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u32>().ok()))
                    .unwrap_or(0);
                let (fps, p99_ms) = crate::convars::read_frame_telemetry();
                let target_fps = crate::convars::CVAR_TARGET_FPS.load(Ordering::Relaxed);
                let json = format!(
                    "{{\"ok\":true,\"temp_c\":{:.1},\"free_ram_mb\":{},\"vmrss_kb\":{},\"fps\":{:.1},\"target_fps\":{},\"p99_ms\":{:.1},\"blackout\":{},\"wled_ip\":\"{}\"}}",
                    temp_c, free_ram_mb, vmrss_kb, fps, target_fps, p99_ms, crate::convars::is_audio_blackout(), crate::convars::get_wled_ip_str()
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /convar?") {
                let line = req_str[pos + 12..].lines().next().unwrap_or("");
                let mut c_name = "";
                let mut c_val = "";
                for part in line.split(|c| c == '&' || c == ' ' || c == '\r' || c == '\n') {
                    if let Some(v) = part.strip_prefix("set=") { c_name = v; }
                    else if let Some(v) = part.strip_prefix("val=") { c_val = v; }
                }
                let status_msg = crate::convars::apply_convar(c_name, c_val);
                let json = format!("{{\"ok\":true,\"msg\":\"{}\"}}", status_msg);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json.len(), json
                );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            else if let Some(pos) = req_str.find("GET /launch/game/") {
                let rest = &req_str[pos + 17..];
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(idx) = token.parse::<u32>() {
                        REMOTE_GAME_LAUNCH_IDX.store(idx, Ordering::Relaxed);
                    }
                }
            }

            let temp = read_realtek_soc_temp_celsius();
            let free_ram = read_real_free_ram_mb();
            let (h, m, _, _tide, sun_el) = get_quebec_hm_and_solar();

            let mut game_buttons = String::with_capacity(4096);
            for (i, item) in crate::app_grid::GAME_HUB_ITEMS.iter().enumerate() {
                let col = if item.category.contains("FPS") { "#ff4422" }
                          else if item.category.contains("AVENTURE") || item.category.contains("PLATEFORME") { "#22cc66" }
                          else if item.category.contains("COURSE") { "#ffaa00" }
                          else if item.category.contains("RPG") { "#9955ff" }
                          else { "#00aaff" };
                game_buttons.push_str(&format!(
                    "<button class='gbtn' onclick=\"fetch('/launch/game/{}')\" style='border-left:4px solid {}'><b>{}</b><small>{}</small></button>",
                    i, col, item.title, item.category
                ));
            }

            let (rec_title, rec_sub) = crate::chalkboard_news::ContinentId::recommend_media_for_hour(h as u8);
            let body = crate::web_remote_html::render_remote_page(h, m, temp, free_ram, sun_el, rec_title, rec_sub, &tv_ip, &game_buttons);

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
                }).is_err() {
                ACTIVE_HTTP_WORKERS.fetch_sub(1, Ordering::Release);
            }
        }
    });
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
        assert!(verify_pin_match(&hashed, "POST /api/handoff HTTP/1.1\r\nX-Gaia-Pin: 1234\r\n\r\n"));
        // Un cookie contenant le PIN en clair est refusé (Lot 8.1)
        assert!(!verify_pin_match(&hashed, "POST /api/handoff HTTP/1.1\r\nCookie: gaia_pin=1234\r\n\r\n"));
        assert!(!verify_pin_match(&hashed, "POST /api/handoff HTTP/1.1\r\nCookie: gaia_session=1234\r\n\r\n"));
        // Un jeton aléatoire 128 bits valide est accepté, puis refusé après révocation
        let tok = gaia_core::auth_pin::create_session();
        assert_ne!(tok, "1234");
        assert!(verify_pin_match(
            &hashed,
            &format!("POST /api/handoff HTTP/1.1\r\nCookie: foo=bar; gaia_session={}\r\n\r\n", tok)
        ));
        gaia_core::auth_pin::revoke_session(&tok);
        assert!(!verify_pin_match(
            &hashed,
            &format!("POST /api/handoff HTTP/1.1\r\nCookie: gaia_session={}\r\n\r\n", tok)
        ));
        // POST /api/pin sans session est refusé (401), POST /api/auth/login passe au handler
        assert!(!verify_pin_match(&hashed, "POST /api/pin HTTP/1.1\r\n\r\n{\"pin\":\"9999\"}"));
        assert!(verify_pin_match(&hashed, "POST /api/auth/login HTTP/1.1\r\n\r\n{\"pin\":\"1234\"}"));
        assert!(verify_pin_match(&hashed, "GET /convar?set=gaia_blackout&val=1&pin=1234 HTTP/1.1\r\n\r\n"));
        assert!(!verify_pin_match(&hashed, "GET /convar?set=gaia_blackout&val=1 HTTP/1.1\r\n\r\n"));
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
        assert!(is_allowed_lan_origin("POST /api/backup/import HTTP/1.1\r\nHost: 192.168.2.16:8080\r\n\r\n"));
        assert!(is_allowed_lan_origin("POST /api/backup/import HTTP/1.1\r\nOrigin: http://192.168.2.5:8080\r\n\r\n"));
        assert!(is_allowed_lan_origin("POST /api/backup/import HTTP/1.1\r\nOrigin: http://gaia-tv.local:8080\r\n\r\n"));
        assert!(is_allowed_lan_origin("GET /api/telemetry HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n"));
        assert!(!is_allowed_lan_origin("POST /api/backup/import HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n"));
        assert!(!is_allowed_lan_origin("POST /api/backup/import HTTP/1.1\r\nOrigin: null\r\n\r\n"));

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

//! GAIA-TV OS — Home Assistant WebSocket bidirectionnel & garde RTSP PiP LAN (Lots 18.2 & 18.3)
//! - Client WS RFC 6455 pur `std::net` avec machine à états (`auth_required` -> `auth_ok` -> `subscribe_events`)
//! - Backoff exponentiel borné (`1s..60s`) & garde anti-SSRF LAN strict (`RFC 1918` / `127.0.0.1` / `.local`)

use crate::ws_rfc6455::{
    build_client_upgrade_request, decode_server_frame, encode_close_frame,
    encode_masked_client_text_frame, encode_pong_frame, verify_server_upgrade_response,
    WS_OPCODE_CLOSE, WS_OPCODE_PING, WS_OPCODE_TEXT,
};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Messages sortants conformes à l'API WebSocket Home Assistant.
pub fn build_ha_auth_msg(token: &str) -> String {
    format!(
        "{{\"type\":\"auth\",\"access_token\":\"{}\"}}",
        token.replace('"', "")
    )
}

pub fn build_ha_subscribe_events_msg(id: u32) -> String {
    format!(
        "{{\"id\":{},\"type\":\"subscribe_events\",\"event_type\":\"state_changed\"}}",
        id
    )
}

pub fn build_ha_call_service_msg(id: u32, domain: &str, service: &str, entity_id: &str) -> String {
    format!(
        "{{\"id\":{},\"type\":\"call_service\",\"domain\":\"{}\",\"service\":\"{}\",\"service_data\":{{\"entity_id\":\"{}\"}}}}",
        id,
        domain.replace('"', ""),
        service.replace('"', ""),
        entity_id.replace('"', "")
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HaStateChange {
    pub entity_id: String,
    pub new_state: String,
}

fn find_json_field(s: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let pos = s.find(&pat)? + pat.len();
    let end = s[pos..].find('"')?;
    Some(s[pos..pos + end].to_string())
}

/// Parse un événement WebSocket Home Assistant `state_changed`.
pub fn parse_ha_state_changed(msg_json: &str) -> Option<HaStateChange> {
    if !msg_json.contains("\"state_changed\"") {
        return None;
    }
    let entity_id = find_json_field(msg_json, "entity_id")?;
    let new_sec = msg_json.find("\"new_state\"").map(|i| &msg_json[i..])?;
    let new_state = find_json_field(new_sec, "state")?;
    Some(HaStateChange {
        entity_id,
        new_state,
    })
}

/// Vérifie qu'une URL de caméra PiP est bien `rtsp://` ou `rtsps://` sur une IP LAN RFC 1918 (anti-SSRF, Lot 18.3).
pub fn is_safe_lan_rtsp_url(url: &str) -> bool {
    let t = url.trim();
    let rest = if let Some(r) = t.strip_prefix("rtsp://") {
        r
    } else if let Some(r) = t.strip_prefix("rtsps://") {
        r
    } else {
        return false;
    };
    let host_port = rest.split('/').next().unwrap_or("");
    let without_creds = host_port.rsplit('@').next().unwrap_or("");
    let host = without_creds.split(':').next().unwrap_or("");
    let Ok(ip) = host.parse::<Ipv4Addr>() else {
        return host.ends_with(".local");
    };
    let o = ip.octets();
    o[0] == 10 || (o[0] == 192 && o[1] == 168) || (o[0] == 172 && (16..=31).contains(&o[1]))
}

/// Vérifie qu'une URL Home Assistant WebSocket cible uniquement le LAN (`ws://`/`wss://`, RFC 1918 / `127.0.0.1` / `.local`).
pub fn is_safe_lan_ha_ws_url(url: &str) -> bool {
    let t = url.trim();
    let rest = if let Some(r) = t.strip_prefix("ws://") {
        r
    } else if let Some(r) = t.strip_prefix("wss://") {
        r
    } else {
        return false;
    };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host_port.is_empty() {
        return false;
    }
    let host = host_port.split(':').next().unwrap_or("");
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        let o = ip.octets();
        return ip.is_loopback()
            || o[0] == 10
            || (o[0] == 192 && o[1] == 168)
            || (o[0] == 172 && (16..=31).contains(&o[1]));
    }
    host.ends_with(".local")
}

/// Extrait `(host:port, path)` depuis une URL `ws://` ou `wss://` (port défaut `8123`, path `/api/websocket`).
pub fn parse_ws_host_port_path(url: &str) -> Option<(String, String)> {
    let t = url.trim();
    let rest = t
        .strip_prefix("ws://")
        .or_else(|| t.strip_prefix("wss://"))?;
    let (host_port, path_raw) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/api/websocket"),
    };
    if host_port.is_empty() {
        return None;
    }
    let hp = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{}:8123", host_port)
    };
    let path = if path_raw.is_empty() {
        "/api/websocket".to_string()
    } else {
        path_raw.to_string()
    };
    Some((hp, path))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaWsConnState {
    Disconnected,
    AwaitingAuthRequired,
    AwaitingAuthOk,
    Subscribed,
    AuthInvalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HaWsBackoff {
    current_secs: u64,
}

impl Default for HaWsBackoff {
    fn default() -> Self {
        Self { current_secs: 1 }
    }
}

impl HaWsBackoff {
    pub fn next_delay_secs(&mut self) -> u64 {
        let d = self.current_secs.clamp(1, 60);
        self.current_secs = d.saturating_mul(2).min(60);
        d
    }

    pub fn reset(&mut self) {
        self.current_secs = 1;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HaWsStep {
    SendJson(String),
    Event(HaStateChange),
    AuthFailed,
    Noop,
}

/// Machine à états d'une session Home Assistant WebSocket bidirectionnelle.
#[derive(Clone, Debug)]
pub struct HaWsSession {
    pub state: HaWsConnState,
    token: String,
    next_id: u32,
}

impl HaWsSession {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            state: HaWsConnState::AwaitingAuthRequired,
            token: token.into(),
            next_id: 1,
        }
    }

    pub fn on_server_text(&mut self, msg: &str) -> HaWsStep {
        if msg.contains("\"auth_required\"") && self.state == HaWsConnState::AwaitingAuthRequired {
            self.state = HaWsConnState::AwaitingAuthOk;
            return HaWsStep::SendJson(build_ha_auth_msg(&self.token));
        }
        if msg.contains("\"auth_ok\"") && self.state == HaWsConnState::AwaitingAuthOk {
            self.state = HaWsConnState::Subscribed;
            let id = self.next_id;
            self.next_id = self.next_id.saturating_add(1);
            return HaWsStep::SendJson(build_ha_subscribe_events_msg(id));
        }
        if msg.contains("\"auth_invalid\"") {
            self.state = HaWsConnState::AuthInvalid;
            return HaWsStep::AuthFailed;
        }
        if let Some(ev) = parse_ha_state_changed(msg) {
            return HaWsStep::Event(ev);
        }
        HaWsStep::Noop
    }

    pub fn next_call_service_json(&mut self, domain: &str, service: &str, entity_id: &str) -> String {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        build_ha_call_service_msg(id, domain, service, entity_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HaWsConnectOutcome {
    pub state: HaWsConnState,
    pub events: Vec<HaStateChange>,
}

/// Ouvre une connexion WebSocket TCP vers une instance Home Assistant LAN (`ws://`),
/// réalise l'auth + `subscribe_events` et collecte jusqu'à `max_events` événements `state_changed`.
pub fn connect_and_pump_ha_ws_tcp(
    ws_url: &str,
    token: &str,
    timeout: Duration,
    max_events: usize,
) -> Result<HaWsConnectOutcome, String> {
    if !is_safe_lan_ha_ws_url(ws_url) || !ws_url.trim().starts_with("ws://") {
        return Err("URL Home Assistant WS non autorisée (ws:// LAN uniquement)".to_string());
    }
    let (host_port, path) =
        parse_ws_host_port_path(ws_url).ok_or_else(|| "URL WS invalide".to_string())?;
    let addr = host_port
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "Adresse HA introuvable".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(timeout)).map_err(|e| e.to_string())?;

    let ws_key = "Z2FpYS10di1oYS13cw==";
    let upgrade_req = build_client_upgrade_request(&host_port, &path, ws_key);
    stream.write_all(upgrade_req.as_bytes()).map_err(|e| e.to_string())?;

    let mut raw_buf: Vec<u8> = Vec::with_capacity(4096);
    let mut chunk = [0u8; 1024];
    let hdr_end = loop {
        if let Some(pos) = raw_buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if raw_buf.len() > 8192 {
            return Err("En-têtes HTTP Upgrade trop volumineux".to_string());
        }
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Connexion fermée avant réponse 101".to_string());
        }
        raw_buf.extend_from_slice(&chunk[..n]);
    };
    let hdr_str = core::str::from_utf8(&raw_buf[..hdr_end]).map_err(|_| "En-têtes non UTF-8")?;
    if !verify_server_upgrade_response(hdr_str, ws_key) {
        return Err("Handshake RFC 6455 invalide".to_string());
    }
    raw_buf.drain(..hdr_end);

    let mut session = HaWsSession::new(token);
    let mut events = Vec::new();
    let mask = [0x47, 0x41, 0x49, 0x41];

    loop {
        while let Some((op, payload, consumed)) = decode_server_frame(&raw_buf) {
            raw_buf.drain(..consumed);
            match op {
                WS_OPCODE_TEXT => {
                    let txt = String::from_utf8_lossy(&payload);
                    match session.on_server_text(&txt) {
                        HaWsStep::SendJson(reply) => {
                            let frame = encode_masked_client_text_frame(&reply, mask);
                            stream.write_all(&frame).map_err(|e| e.to_string())?;
                        }
                        HaWsStep::Event(ev) => {
                            events.push(ev);
                            if events.len() >= max_events {
                                let _ = stream.write_all(&encode_close_frame(1000, "done"));
                                return Ok(HaWsConnectOutcome {
                                    state: session.state,
                                    events,
                                });
                            }
                        }
                        HaWsStep::AuthFailed => {
                            let _ = stream.write_all(&encode_close_frame(1000, "auth_invalid"));
                            return Ok(HaWsConnectOutcome {
                                state: session.state,
                                events,
                            });
                        }
                        HaWsStep::Noop => {}
                    }
                }
                WS_OPCODE_PING => {
                    let pong = encode_pong_frame(&payload);
                    let _ = stream.write_all(&pong);
                }
                WS_OPCODE_CLOSE => {
                    return Ok(HaWsConnectOutcome {
                        state: session.state,
                        events,
                    });
                }
                _ => {}
            }
        }
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        raw_buf.extend_from_slice(&chunk[..n]);
    }
    Ok(HaWsConnectOutcome {
        state: session.state,
        events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ws_rfc6455::{compute_accept_key, decode_client_frame, encode_text_frame};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn builds_and_parses_home_assistant_ws_events() {
        assert!(build_ha_auth_msg("tok123").contains("\"access_token\":\"tok123\""));
        assert!(build_ha_subscribe_events_msg(1).contains("\"state_changed\""));
        let svc = build_ha_call_service_msg(2, "light", "toggle", "light.salon");
        assert!(svc.contains("\"entity_id\":\"light.salon\""));

        let ev = r#"{"type":"event","event":{"event_type":"state_changed","data":{"entity_id":"light.salon","new_state":{"state":"on"}}}}"#;
        let parsed = parse_ha_state_changed(ev).expect("state_changed parsed");
        assert_eq!(parsed.entity_id, "light.salon");
        assert_eq!(parsed.new_state, "on");
    }

    #[test]
    fn rtsp_guard_allows_only_lan_cameras() {
        assert!(is_safe_lan_rtsp_url("rtsp://cam:pass@192.168.2.40:554/stream1"));
        assert!(is_safe_lan_rtsp_url("rtsp://10.0.0.15/live"));
        assert!(is_safe_lan_rtsp_url("rtsps://doorbell.local/h264"));
        assert!(!is_safe_lan_rtsp_url("rtsp://8.8.8.8/stream"));
        assert!(!is_safe_lan_rtsp_url("http://192.168.2.40/stream"));
    }

    #[test]
    fn lan_ha_ws_url_guard_and_backoff_bounds() {
        assert!(is_safe_lan_ha_ws_url("ws://192.168.2.50:8123/api/websocket"));
        assert!(is_safe_lan_ha_ws_url("ws://127.0.0.1:8123/api/websocket"));
        assert!(is_safe_lan_ha_ws_url("wss://homeassistant.local/api/websocket"));
        assert!(!is_safe_lan_ha_ws_url("ws://8.8.8.8:8123/api/websocket"));
        assert!(!is_safe_lan_ha_ws_url("http://192.168.2.50:8123/api/websocket"));
        assert_eq!(
            parse_ws_host_port_path("ws://192.168.2.50"),
            Some(("192.168.2.50:8123".to_string(), "/api/websocket".to_string()))
        );

        let mut b = HaWsBackoff::default();
        assert_eq!(b.next_delay_secs(), 1);
        assert_eq!(b.next_delay_secs(), 2);
        assert_eq!(b.next_delay_secs(), 4);
        for _ in 0..8 {
            assert!(b.next_delay_secs() <= 60);
        }
        b.reset();
        assert_eq!(b.next_delay_secs(), 1);
    }

    #[test]
    fn ha_ws_client_completes_handshake_auth_subscribe_and_receives_events() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ha mock");
        let port = listener.local_addr().expect("local_addr").port();

        let srv = thread::spawn(move || {
            let (mut conn, _) = listener.accept().expect("accept");
            conn.set_read_timeout(Some(Duration::from_secs(2))).expect("timeout");
            let mut req_buf = [0u8; 2048];
            let n = conn.read(&mut req_buf).expect("read upgrade");
            let req = String::from_utf8_lossy(&req_buf[..n]);
            let key = req
                .lines()
                .find_map(|l| l.strip_prefix("Sec-WebSocket-Key: "))
                .expect("ws key")
                .trim();
            let accept = compute_accept_key(key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                accept
            );
            conn.write_all(resp.as_bytes()).expect("send 101");

            conn.write_all(&encode_text_frame(r#"{"type":"auth_required"}"#))
                .expect("auth_req");
            let n_auth = conn.read(&mut req_buf).expect("read auth");
            let (_, auth_payload) = decode_client_frame(&req_buf[..n_auth]).expect("decode auth");
            assert!(String::from_utf8_lossy(&auth_payload).contains("secret-lan-token"));

            conn.write_all(&encode_text_frame(r#"{"type":"auth_ok"}"#))
                .expect("auth_ok");
            let n_sub = conn.read(&mut req_buf).expect("read sub");
            let (_, sub_payload) = decode_client_frame(&req_buf[..n_sub]).expect("decode sub");
            assert!(String::from_utf8_lossy(&sub_payload).contains("subscribe_events"));

            let ev = r#"{"type":"event","event":{"event_type":"state_changed","data":{"entity_id":"light.salon","new_state":{"state":"on"}}}}"#;
            conn.write_all(&encode_text_frame(ev)).expect("send ev");
        });

        let url = format!("ws://127.0.0.1:{}/api/websocket", port);
        let outcome =
            connect_and_pump_ha_ws_tcp(&url, "secret-lan-token", Duration::from_secs(2), 1)
                .expect("ha ws ok");
        srv.join().expect("srv join");

        assert_eq!(outcome.state, HaWsConnState::Subscribed);
        assert_eq!(
            outcome.events,
            vec![HaStateChange {
                entity_id: "light.salon".to_string(),
                new_state: "on".to_string(),
            }]
        );
    }
}

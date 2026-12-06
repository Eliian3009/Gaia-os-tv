//! GAIA-TV OS — Explorateur LAN UPnP / DLNA léger (std::net pur, sans Tokio/SMB2)
//! Découverte SSDP multicast (239.255.255.250:1900) des serveurs média locaux
//! (Plex, Jellyfin, Kodi, NAS, Freebox, Windows Media).

#![allow(dead_code)]

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DlnaServer {
    pub location: String,
    pub server: String,
    pub usn: String,
}

const SSDP_M_SEARCH: &str = concat!(
    "M-SEARCH * HTTP/1.1\r\n",
    "HOST: 239.255.255.250:1900\r\n",
    "MAN: \"ssdp:discover\"\r\n",
    "MX: 1\r\n",
    "ST: urn:schemas-upnp-org:device:MediaServer:1\r\n\r\n"
);

pub fn parse_ssdp_response(raw: &str) -> Option<DlnaServer> {
    let mut location = None;
    let mut server = String::from("DLNA MediaServer");
    let mut usn = String::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("LOCATION") && !val.is_empty() {
                location = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("SERVER") && !val.is_empty() {
                server = val.to_string();
            } else if key.eq_ignore_ascii_case("USN") && !val.is_empty() {
                usn = val.to_string();
            }
        }
    }

    location.map(|loc| DlnaServer {
        location: loc,
        server,
        usn,
    })
}

pub fn discover_media_servers(timeout_ms: u64) -> Vec<DlnaServer> {
    let mut found: Vec<DlnaServer> = Vec::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return found;
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(timeout_ms.clamp(200, 1500))));
    let target: SocketAddr = "239.255.255.250:1900".parse().expect("valid SSDP addr");
    if sock.send_to(SSDP_M_SEARCH.as_bytes(), target).is_err() {
        return found;
    }

    let mut buf = [0u8; 2048];
    for _ in 0..16 {
        match sock.recv_from(&mut buf) {
            Ok((n, _)) => {
                if let Ok(text) = core::str::from_utf8(&buf[..n]) {
                    if let Some(srv) = parse_ssdp_response(text) {
                        if !found.iter().any(|x| x.location == srv.location) {
                            found.push(srv);
                        }
                    }
                }
            }
            Err(_) => break,
        }
    }
    found
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

pub fn servers_json(servers: &[DlnaServer]) -> String {
    let mut out = String::from("{\"servers\":[");
    for (i, s) in servers.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"location\":\"{}\",\"server\":\"{}\",\"usn\":\"{}\"}}",
            escape_json(&s.location),
            escape_json(&s.server),
            escape_json(&s.usn)
        ));
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ssdp_extracts_location_and_server() {
        let sample = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: http://192.168.2.50:8096/dlna/desc.xml\r\nSERVER: Linux/6.1 UPnP/1.0 Jellyfin/10.9\r\nUSN: uuid:1234::urn:schemas-upnp-org:device:MediaServer:1\r\n\r\n";
        let parsed = parse_ssdp_response(sample).expect("valid SSDP response");
        assert_eq!(parsed.location, "http://192.168.2.50:8096/dlna/desc.xml");
        assert!(parsed.server.contains("Jellyfin"));
        let json = servers_json(&[parsed]);
        assert!(json.contains("192.168.2.50:8096"));
    }
}

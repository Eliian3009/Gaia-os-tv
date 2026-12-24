//! GAIA-TV OS — S4.1 WebSocket RFC 6455 pur `std::net` (sans crate externe)
//! Handshake SHA-1 + Base64 & encodage/décodage de trames texte/ping/close.


const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Timeout d'inactivité serveur sur une connexion WebSocket `/ws` (Lot 13.13).
pub const WS_IDLE_TIMEOUT_SECS: u64 = 30;
pub const WS_OPCODE_TEXT: u8 = 0x01;
pub const WS_OPCODE_CLOSE: u8 = 0x08;
pub const WS_OPCODE_PING: u8 = 0x09;
pub const WS_OPCODE_PONG: u8 = 0x0A;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WsClientFrame {
    Text(String),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close(u16),
    Other(u8, Vec<u8>),
}

pub(crate) fn sha1_digest(input: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (i, &word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn base64_encode(data: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TBL[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TBL[(n & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn compute_accept_key(sec_ws_key: &str) -> String {
    let combined = format!("{}{}", sec_ws_key.trim(), WS_GUID);
    base64_encode(&sha1_digest(combined.as_bytes()))
}

pub fn encode_text_frame(payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut frame = Vec::with_capacity(bytes.len() + 10);
    frame.push(0x81); // FIN + text opcode
    if bytes.len() <= 125 {
        frame.push(bytes.len() as u8);
    } else if bytes.len() <= 65535 {
        frame.push(126);
        frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    }
    frame.extend_from_slice(bytes);
    frame
}

pub fn decode_client_frame(raw: &[u8]) -> Option<(u8, Vec<u8>)> {
    if raw.len() < 2 {
        return None;
    }
    let opcode = raw[0] & 0x0F;
    let masked = (raw[1] & 0x80) != 0;
    let mut len = (raw[1] & 0x7F) as usize;
    let mut idx = 2usize;
    if len == 126 {
        if raw.len() < 4 {
            return None;
        }
        len = u16::from_be_bytes([raw[2], raw[3]]) as usize;
        idx = 4;
    } else if len == 127 {
        return None;
    }
    let mask = if masked {
        if raw.len() < idx + 4 {
            return None;
        }
        let m = [raw[idx], raw[idx + 1], raw[idx + 2], raw[idx + 3]];
        idx += 4;
        Some(m)
    } else {
        None
    };
    if raw.len() < idx + len {
        return None;
    }
    let mut payload = raw[idx..idx + len].to_vec();
    if let Some(m) = mask {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }
    Some((opcode, payload))
}

pub fn encode_control_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let capped = payload.len().min(125);
    let mut frame = Vec::with_capacity(2 + capped);
    frame.push(0x80 | (opcode & 0x0F));
    frame.push(capped as u8);
    frame.extend_from_slice(&payload[..capped]);
    frame
}

/// Construit une requête HTTP/1.1 Upgrade RFC 6455 côté client.
pub fn build_client_upgrade_request(host_port: &str, path: &str, key_b64: &str) -> String {
    let safe_path = if path.starts_with('/') { path } else { "/" };
    format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        safe_path,
        host_port.trim(),
        key_b64.trim()
    )
}

/// Valide la réponse HTTP `101 Switching Protocols` d'un serveur WebSocket RFC 6455.
pub fn verify_server_upgrade_response(resp_headers: &str, expected_key_b64: &str) -> bool {
    let mut lines = resp_headers.lines();
    let Some(status) = lines.next() else {
        return false;
    };
    if !status.contains(" 101 ") && !status.ends_with(" 101") {
        return false;
    }
    let mut has_upgrade = false;
    let mut accept_ok = false;
    let expected_accept = compute_accept_key(expected_key_b64);
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vt = v.trim();
            if kl == "upgrade" && vt.eq_ignore_ascii_case("websocket") {
                has_upgrade = true;
            } else if kl == "sec-websocket-accept" && vt == expected_accept {
                accept_ok = true;
            }
        }
    }
    has_upgrade && accept_ok
}

/// Encode une trame texte client RFC 6455 masquée (`MASK=0x80` obligatoire client -> serveur).
pub fn encode_masked_client_text_frame(payload: &str, mask: [u8; 4]) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut frame = Vec::with_capacity(bytes.len() + 14);
    frame.push(0x81);
    if bytes.len() <= 125 {
        frame.push(0x80 | (bytes.len() as u8));
    } else if bytes.len() <= 65535 {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    } else {
        let truncated = &bytes[..65535];
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(truncated.len() as u16).to_be_bytes());
        frame.extend_from_slice(&mask);
        for (i, b) in truncated.iter().enumerate() {
            frame.push(b ^ mask[i % 4]);
        }
        return frame;
    }
    frame.extend_from_slice(&mask);
    for (i, b) in bytes.iter().enumerate() {
        frame.push(b ^ mask[i % 4]);
    }
    frame
}

/// Décode une trame serveur (non masquée ou masquée) et retourne `(opcode, payload, bytes_consumed)`.
pub fn decode_server_frame(raw: &[u8]) -> Option<(u8, Vec<u8>, usize)> {
    if raw.len() < 2 {
        return None;
    }
    let opcode = raw[0] & 0x0F;
    let masked = (raw[1] & 0x80) != 0;
    let mut len = (raw[1] & 0x7F) as usize;
    let mut idx = 2usize;
    if len == 126 {
        if raw.len() < 4 {
            return None;
        }
        len = u16::from_be_bytes([raw[2], raw[3]]) as usize;
        idx = 4;
    } else if len == 127 {
        return None;
    }
    let mask = if masked {
        if raw.len() < idx + 4 {
            return None;
        }
        let m = [raw[idx], raw[idx + 1], raw[idx + 2], raw[idx + 3]];
        idx += 4;
        Some(m)
    } else {
        None
    };
    let end = idx.checked_add(len)?;
    if raw.len() < end {
        return None;
    }
    let mut payload = raw[idx..end].to_vec();
    if let Some(m) = mask {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }
    Some((opcode, payload, end))
}

pub fn encode_ping_frame(payload: &[u8]) -> Vec<u8> {
    encode_control_frame(WS_OPCODE_PING, payload)
}

pub fn encode_pong_frame(payload: &[u8]) -> Vec<u8> {
    encode_control_frame(WS_OPCODE_PONG, payload)
}

/// Construit une trame de fermeture RFC 6455 (`0x88`) avec code statut (ex. `1000` Normal Closure).
pub fn encode_close_frame(status_code: u16, reason: &str) -> Vec<u8> {
    let mut payload = Vec::with_capacity(2 + reason.len().min(123));
    payload.extend_from_slice(&status_code.to_be_bytes());
    let reason_bytes = reason.as_bytes();
    payload.extend_from_slice(&reason_bytes[..reason_bytes.len().min(123)]);
    encode_control_frame(WS_OPCODE_CLOSE, &payload)
}

pub fn classify_client_frame(raw: &[u8]) -> Option<WsClientFrame> {
    let (op, payload) = decode_client_frame(raw)?;
    match op {
        WS_OPCODE_TEXT => Some(WsClientFrame::Text(String::from_utf8_lossy(&payload).into_owned())),
        WS_OPCODE_PING => Some(WsClientFrame::Ping(payload)),
        WS_OPCODE_PONG => Some(WsClientFrame::Pong(payload)),
        WS_OPCODE_CLOSE => {
            let code = if payload.len() >= 2 {
                u16::from_be_bytes([payload[0], payload[1]])
            } else {
                1000
            };
            Some(WsClientFrame::Close(code))
        }
        other => Some(WsClientFrame::Other(other, payload)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_handshake_vector_matches() {
        // Vecteur officiel RFC 6455 Section 1.3
        let accept = compute_accept_key("dGhlIHNhbXBsZSBub25jZQ==");
        assert_eq!(accept, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn encode_and_decode_masked_frame() {
        let f = encode_text_frame("OK");
        assert_eq!(f, vec![0x81, 0x02, b'O', b'K']);
        let mask = [0x11, 0x22, 0x33, 0x44];
        let masked = vec![0x81, 0x82, mask[0], mask[1], mask[2], mask[3], b'O' ^ mask[0], b'K' ^ mask[1]];
        let (op, data) = decode_client_frame(&masked).unwrap();
        assert_eq!(op, 1);
        assert_eq!(data, b"OK");
    }

    #[test]
    fn ping_pong_and_close_frames_conform_to_rfc6455() {
        assert_eq!(WS_IDLE_TIMEOUT_SECS, 30);
        let ping = encode_ping_frame(b"hb");
        assert_eq!(ping, vec![0x89, 0x02, b'h', b'b']);
        let pong = encode_pong_frame(b"hb");
        assert_eq!(pong, vec![0x8A, 0x02, b'h', b'b']);

        // Client masked Ping -> classified as Ping with payload echoed by Pong
        let mask = [0xAA, 0x55, 0x0F, 0xF0];
        let client_ping = vec![
            0x89, 0x82, mask[0], mask[1], mask[2], mask[3],
            b'h' ^ mask[0], b'i' ^ mask[1],
        ];
        assert_eq!(
            classify_client_frame(&client_ping),
            Some(WsClientFrame::Ping(b"hi".to_vec()))
        );

        // Clean Close frame with 1000 Normal Closure
        let close = encode_close_frame(1000, "idle");
        assert_eq!(&close[..4], &[0x88, 0x06, 0x03, 0xE8]);
        assert_eq!(&close[4..], b"idle");
        assert_eq!(classify_client_frame(&close), Some(WsClientFrame::Close(1000)));
    }

    #[test]
    fn truncated_frames_return_none_and_control_payload_is_capped() {
        assert!(decode_client_frame(&[]).is_none());
        assert!(decode_client_frame(&[0x81]).is_none());
        assert!(decode_client_frame(&[0x81, 0x85, 1, 2, 3, 4, 5]).is_none());
        let big = vec![b'x'; 200];
        let pong = encode_pong_frame(&big);
        assert_eq!(pong[0], 0x8A);
        assert_eq!(pong[1], 125);
        assert_eq!(pong.len(), 127);
    }

    #[test]
    fn client_upgrade_and_masked_frame_roundtrip() {
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        let req = build_client_upgrade_request("192.168.2.50:8123", "/api/websocket", key);
        assert!(req.starts_with("GET /api/websocket HTTP/1.1\r\n"));
        assert!(req.contains("Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ=="));

        let ok_resp = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n";
        assert!(verify_server_upgrade_response(ok_resp, key));
        assert!(!verify_server_upgrade_response("HTTP/1.1 403 Forbidden\r\n\r\n", key));
        assert!(!verify_server_upgrade_response(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: bad=\r\n\r\n",
            key
        ));

        let masked = encode_masked_client_text_frame("{\"type\":\"auth\"}", [0x12, 0x34, 0x56, 0x78]);
        let (op, dec) = decode_client_frame(&masked).expect("client decode ok");
        assert_eq!(op, WS_OPCODE_TEXT);
        assert_eq!(dec, b"{\"type\":\"auth\"}");

        let srv = encode_text_frame("hello");
        let (sop, spayload, consumed) = decode_server_frame(&srv).expect("server decode ok");
        assert_eq!(sop, WS_OPCODE_TEXT);
        assert_eq!(spayload, b"hello");
        assert_eq!(consumed, srv.len());
    }
}

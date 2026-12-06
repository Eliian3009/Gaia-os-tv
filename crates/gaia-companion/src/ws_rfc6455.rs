//! GAIA-TV OS — S4.1 WebSocket RFC 6455 pur `std::net` (sans crate externe)
//! Handshake SHA-1 + Base64 & encodage/décodage de trames texte/ping/close.

#![allow(dead_code)]

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

fn sha1_digest(input: &[u8]) -> [u8; 20] {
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
}

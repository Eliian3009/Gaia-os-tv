//! GAIA-TV OS — Client MQTT v3.1.1 Zéro-Alloc (#8 Home Assistant & #81 Prises Consoles)
//! Encode les paquets CONNECT et PUBLISH directement sur la pile sans dépendance externe.
//! Permet d'envoyer des commandes domotiques LAN (`gaia/tv/power`, `gaia/tv/scene`, etc.).

#![allow(dead_code)]

use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

/// Encode un paquet MQTT v3.1.1 CONNECT minimal (`client_id = "gaia-tv"`).
pub fn encode_mqtt_connect(out: &mut [u8; 64]) -> usize {
    let mut i = 0usize;
    // Fixed header: CONNECT (0x10), Remaining length = 10 + 2 + 7 = 19
    out[i] = 0x10;
    out[i + 1] = 19;
    i += 2;
    // Protocol Name "MQTT" (len 4) + Level 4 (3.1.1) + Flags 0x02 (CleanSession) + KeepAlive 60s
    out[i..i + 10].copy_from_slice(&[0x00, 0x04, b'M', b'Q', b'T', b'T', 0x04, 0x02, 0x00, 60]);
    i += 10;
    // Client ID "gaia-tv"
    out[i..i + 2].copy_from_slice(&[0x00, 0x07]);
    i += 2;
    out[i..i + 7].copy_from_slice(b"gaia-tv");
    i += 7;
    i
}

/// Encode un paquet MQTT PUBLISH QoS 0 dans un buffer fixe de 128 octets.
pub fn encode_mqtt_publish(topic: &str, payload: &str, out: &mut [u8; 128]) -> Option<usize> {
    let t = topic.as_bytes();
    let p = payload.as_bytes();
    let rem_len = 2 + t.len() + p.len();
    if rem_len > 125 {
        return None;
    }
    let mut i = 0usize;
    out[i] = 0x30; // PUBLISH QoS 0
    out[i + 1] = rem_len as u8;
    i += 2;
    out[i] = (t.len() >> 8) as u8;
    out[i + 1] = (t.len() & 0xFF) as u8;
    i += 2;
    out[i..i + t.len()].copy_from_slice(t);
    i += t.len();
    out[i..i + p.len()].copy_from_slice(p);
    i += p.len();
    Some(i)
}

/// Publie un message MQTT en fire-and-forget sur un broker LAN (ex: `192.168.2.10:1883`).
pub fn publish_lan_mqtt(broker_addr: &str, topic: &str, payload: &str) -> bool {
    let Ok(addr) = broker_addr.parse() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));

    let mut conn = [0u8; 64];
    let clen = encode_mqtt_connect(&mut conn);
    if stream.write_all(&conn[..clen]).is_err() {
        return false;
    }

    let mut pub_buf = [0u8; 128];
    let Some(plen) = encode_mqtt_publish(topic, payload, &mut pub_buf) else {
        return false;
    };
    stream.write_all(&pub_buf[..plen]).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mqtt_encode_connect_and_publish() {
        let mut c = [0u8; 64];
        let clen = encode_mqtt_connect(&mut c);
        assert_eq!(clen, 21);
        assert_eq!(c[0], 0x10);
        assert_eq!(&c[14..21], b"gaia-tv");

        let mut p = [0u8; 128];
        let plen = encode_mqtt_publish("gaia/tv/scene", "cinema", &mut p).unwrap();
        assert_eq!(p[0], 0x30);
        assert_eq!(plen, 2 + 2 + 13 + 6);
    }
}

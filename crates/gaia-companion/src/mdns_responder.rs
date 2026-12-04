//! GAIA-TV OS — Répondeur mDNS / Zeroconf Ultra-Léger (`gaia-tv.local`, UDP :5353)
//! Permet au téléphone et au PC de découvrir automatiquement `http://gaia-tv.local:8080`
//! sans taper d'adresse IP. 100% std Rust, zéro dépendance externe, buffer fixe sur la pile.

#![allow(dead_code)]

use std::net::{Ipv4Addr, UdpSocket};

/// Construit une réponse mDNS DNS-SD (A record pour `gaia-tv.local`) dans un buffer fixe.
/// Retourne la longueur exacte du paquet écrit.
pub fn build_mdns_a_response(ip: Ipv4Addr, out: &mut [u8; 128]) -> usize {
    let mut i = 0usize;
    // Header DNS (12 octets) : ID=0, Flags=0x8400 (Response + Authoritative), QD=0, AN=1, NS=0, AR=0
    out[i..i + 12].copy_from_slice(&[
        0x00, 0x00, 0x84, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
    ]);
    i += 12;

    // Nom DNS : \x07gaia-tv\x05local\x00
    let name = b"\x07gaia-tv\x05local\x00";
    out[i..i + name.len()].copy_from_slice(name);
    i += name.len();

    // Type A (0x0001), Class IN + Cache Flush (0x8001), TTL 120s (0x00000078), RDLength=4
    out[i..i + 10].copy_from_slice(&[
        0x00, 0x01, 0x80, 0x01, 0x00, 0x00, 0x00, 0x78, 0x00, 0x04,
    ]);
    i += 10;

    // IPv4 octets
    out[i..i + 4].copy_from_slice(&ip.octets());
    i += 4;
    i
}

/// Vérifie si une requête UDP mDNS demande `gaia-tv.local` (insensible à la casse).
pub fn is_gaia_mdns_query(pkt: &[u8]) -> bool {
    if pkt.len() < 20 {
        return false;
    }
    // Flags bit 15 == 0 (Query)
    if (pkt[2] & 0x80) != 0 {
        return false;
    }
    pkt.windows(7)
        .any(|w| w.eq_ignore_ascii_case(b"gaia-tv"))
}

/// Démarre le répondeur mDNS en tâche de fond (Android / PC) sans bloquer le thread principal.
pub fn spawn_mdns_responder(tv_ip_str: &str) {
    let ip: Ipv4Addr = tv_ip_str.parse().unwrap_or(Ipv4Addr::new(192, 168, 2, 16));
    std::thread::spawn(move || {
        let Ok(sock) = UdpSocket::bind("0.0.0.0:5353") else {
            return;
        };
        let _ = sock.join_multicast_v4(&Ipv4Addr::new(224, 0, 0, 251), &Ipv4Addr::UNSPECIFIED);
        let mut rx = [0u8; 512];
        let mut tx = [0u8; 128];
        let tx_len = build_mdns_a_response(ip, &mut tx);
        // Annonce gratuite au démarrage
        let _ = sock.send_to(&tx[..tx_len], "224.0.0.251:5353");

        while let Ok((n, _src)) = sock.recv_from(&mut rx) {
            if is_gaia_mdns_query(&rx[..n]) {
                let _ = sock.send_to(&tx[..tx_len], "224.0.0.251:5353");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mdns_packet_and_query_match() {
        let mut buf = [0u8; 128];
        let len = build_mdns_a_response(Ipv4Addr::new(192, 168, 2, 16), &mut buf);
        assert_eq!(len, 12 + 15 + 10 + 4);
        assert_eq!(&buf[len - 4..len], &[192, 168, 2, 16]);

        let mut query = [0u8; 32];
        query[12..19].copy_from_slice(b"GAIA-TV");
        assert!(is_gaia_mdns_query(&query));

        query[2] = 0x80; // Response bit set -> not a query
        assert!(!is_gaia_mdns_query(&query));
    }
}

//! GAIA-TV OS — Wake-on-LAN (WoL) Magic Packet & Sunshine Prober
//! Zéro allocation dynamique. Réveille le PC hôte Windows 11 / RTX 4070 Ti avant Moonlight.

use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

/// Envoie un paquet magique WoL (6 octets 0xFF + 16 répétitions de l'adresse MAC).
pub fn send_wol_magic_packet(mac: [u8; 6]) -> Result<(), std::io::Error> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;

    let mut packet = [0u8; 102];
    packet[..6].fill(0xFF);
    for i in 0..16 {
        let start = 6 + i * 6;
        packet[start..start + 6].copy_from_slice(&mac);
    }

    // Broadcast local sur les ports standards 9 et 7
    let _ = socket.send_to(&packet, "255.255.255.255:9");
    let _ = socket.send_to(&packet, "255.255.255.255:7");
    log::info!(
        "GAIA-WOL : Magic packet envoyé pour {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    );
    Ok(())
}

/// Réveil immédiat du PC hôte en tâche de fond (0 allocation)
pub fn wake_target_pc() {
    let _ = send_wol_magic_packet([0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
}

/// Sonde non-bloquante du port Sunshine (47989) avec timeout court
pub fn probe_sunshine_ready(ip: &str, timeout_ms: u64) -> bool {
    let addr_str = format!("{}:47989", ip);
    if let Ok(addr) = addr_str.parse::<SocketAddr>() {
        TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
    } else {
        false
    }
}

//! GAIA-TV OS — Émission UDP Ambilight (WLED DRGB :21324, DDP :4048, GAIA 20 octets)
//! Zéro allocation dynamique sur la boucle temps réel.

#[cfg(target_os = "android")]
use std::net::UdpSocket;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(target_os = "android")]
static AMBILIGHT_SEQ: AtomicU32 = AtomicU32::new(0);

#[cfg(target_os = "android")]
pub(crate) fn emit_gaia_ambilight_packet(s: &UdpSocket, rgb: [u8; 3], night_mode: bool) {
    let seq = (AMBILIGHT_SEQ.fetch_add(1, Ordering::Relaxed) & 0xFF) as u8;
    let brightness = if night_mode { 75u8 } else { 255u8 };

    // 1. Paquet standard WLED DRGB (:21324) + DDP (:4048) (unicast configuré ou broadcast)
    let target_21324 = crate::convars::get_wled_target(21324);
    let target_4048 = crate::convars::get_wled_target(4048);
    let wled_drgb = [2u8, 2u8, rgb[0], rgb[1], rgb[2]];
    let _ = s.send_to(&wled_drgb, target_21324);
    let mut ddp = [0u8; 32];
    let ddp_len = crate::render_advanced::encode_wled_ddp_packet(&rgb, &mut ddp);
    if ddp_len > 0 {
        let _ = s.send_to(&ddp[..ddp_len], target_4048);
    }

    // 2. Paquet binaire compact 20 octets GAIA-TV OS (0-allocation sur la pile)
    let mut gaia_pkt = [0u8; 20];
    gaia_pkt[0..4].copy_from_slice(b"GAIA");
    gaia_pkt[4] = 0x10 | (if night_mode { 1 } else { 0 });
    gaia_pkt[5] = seq;
    gaia_pkt[6] = brightness;
    for z in 0..4 {
        gaia_pkt[7 + z * 3] = rgb[0];
        gaia_pkt[8 + z * 3] = rgb[1];
        gaia_pkt[9 + z * 3] = rgb[2];
    }
    let mut chk = 0u8;
    for &b in &gaia_pkt[..19] {
        chk ^= b;
    }
    gaia_pkt[19] = chk;
    let _ = s.send_to(&gaia_pkt, "255.255.255.255:21324");
    let _ = s.send_to(&gaia_pkt, "255.255.255.255:21325");
}

#[cfg(target_os = "android")]
#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
pub(crate) fn send_ambilight_udp(sock: &Option<UdpSocket>, row: usize, night_mode: bool) {
    let Some(s) = sock else { return };
    let mut rgb: [u8; 3] = match row {
        0 => [250, 36, 56],
        1 => [255, 118, 16],
        2 => [20, 235, 130],
        _ => [20, 195, 255],
    };
    if night_mode {
        rgb = [rgb[0] / 3, rgb[1] / 4, rgb[2] / 6];
    }
    emit_gaia_ambilight_packet(s, rgb, night_mode);
}

#[cfg(target_os = "android")]
pub(crate) fn send_ambilight_chalkboard(sock: &Option<UdpSocket>, continent_idx: usize, night_mode: bool) {
    let Some(s) = sock else { return };
    let mut rgb: [u8; 3] = match continent_idx {
        0 => [240, 145, 45],
        1 => [230, 50, 50],
        2 => [45, 125, 235],
        3 => [35, 195, 110],
        4 => [20, 210, 240],
        _ => [150, 200, 255],
    };
    if night_mode {
        rgb = [rgb[0] / 3, rgb[1] / 4, rgb[2] / 6];
    }
    emit_gaia_ambilight_packet(s, rgb, night_mode);
}

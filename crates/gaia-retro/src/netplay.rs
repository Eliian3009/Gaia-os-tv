//! GAIA-TV OS — Protocole Netplay Co-op LAN léger avec rollback & détection désynchro (Lot 16.5)

pub const NETPLAY_MAGIC: [u8; 4] = *b"GNPL";
pub const NETPLAY_PACKET_LEN: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetplayInputPacket {
    pub frame: u32,
    pub player_slot: u8,
    pub buttons_mask: u16,
    pub state_hash32: u32,
}

impl NetplayInputPacket {
    pub fn encode(&self) -> [u8; NETPLAY_PACKET_LEN] {
        let mut out = [0u8; NETPLAY_PACKET_LEN];
        out[0..4].copy_from_slice(&NETPLAY_MAGIC);
        out[4..8].copy_from_slice(&self.frame.to_be_bytes());
        out[8] = self.player_slot;
        out[9] = 0; // reserved
        out[10..12].copy_from_slice(&self.buttons_mask.to_be_bytes());
        out[12..16].copy_from_slice(&self.state_hash32.to_be_bytes());
        out
    }

    pub fn decode(raw: &[u8]) -> Option<Self> {
        if raw.len() < NETPLAY_PACKET_LEN || raw[0..4] != NETPLAY_MAGIC {
            return None;
        }
        Some(Self {
            frame: u32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]),
            player_slot: raw[8],
            buttons_mask: u16::from_be_bytes([raw[10], raw[11]]),
            state_hash32: u32::from_be_bytes([raw[12], raw[13], raw[14], raw[15]]),
        })
    }
}

/// FNV-1a 32 bits rapide pour vérifier la convergence d'état Netplay entre pairs.
pub fn state_checksum32(state: &[u8]) -> u32 {
    let mut h = 0x811c_9dc5u32;
    for &b in state {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollbackDecision {
    InSync,
    RollbackTo(u32),
    DesyncDetected { frame: u32 },
}

/// Évalue si un paquet distant reçu nécessite un rollback ou signale une désynchronisation.
pub fn evaluate_remote_packet(
    local_frame: u32,
    local_hash_at_pkt: Option<u32>,
    predicted_buttons: u16,
    remote: NetplayInputPacket,
) -> RollbackDecision {
    if let Some(lh) = local_hash_at_pkt {
        if remote.state_hash32 != 0 && lh != remote.state_hash32 {
            return RollbackDecision::DesyncDetected { frame: remote.frame };
        }
    }
    if remote.frame < local_frame && remote.buttons_mask != predicted_buttons {
        return RollbackDecision::RollbackTo(remote.frame);
    }
    RollbackDecision::InSync
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netplay_packet_roundtrip_and_rollback_detection() {
        let hash = state_checksum32(b"ram_frame_120");
        let pkt = NetplayInputPacket {
            frame: 120,
            player_slot: 1,
            buttons_mask: 0x00A5,
            state_hash32: hash,
        };
        let wire = pkt.encode();
        let dec = NetplayInputPacket::decode(&wire).expect("decode ok");
        assert_eq!(dec, pkt);

        assert_eq!(evaluate_remote_packet(124, Some(hash), 0x00A5, dec), RollbackDecision::InSync);
        assert_eq!(evaluate_remote_packet(124, Some(hash), 0x0000, dec), RollbackDecision::RollbackTo(120));
        assert_eq!(
            evaluate_remote_packet(124, Some(hash ^ 1), 0x00A5, dec),
            RollbackDecision::DesyncDetected { frame: 120 }
        );
    }
}

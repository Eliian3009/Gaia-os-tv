//! GAIA-TV OS — Persistance Binaire Zéro-Copie (`bytemuck`, sans JSON)
//! Sauvegarde et restaure instantanément les ConVars & préférences sur la flash interne (`/data/data/.../gaia_state.bin`).
//! Format fixe 32 octets avec magic `GAIA` et checksum XOR.

#![allow(dead_code)]

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct GaiaBinaryPersist {
    pub active_modules_lo: u64,// bits 0..63
    pub magic: [u8; 4],        // b"GAIA"
    pub active_modules_hi: u32,// bits 64..95
    pub version: u16,          // 1
    pub exposure_milli: u16,   // 1000 = 1.00
    pub halflambert_milli: u16,// 450 = 0.45
    pub target_fps: u16,       // 30 | 60
    pub eq_profile: u8,        // 0..4
    pub drc_night: u8,         // 0|1
    pub reserved: [u8; 2],
    pub checksum: u32,
}

impl GaiaBinaryPersist {
    pub fn compute_checksum(&self) -> u32 {
        let bytes = bytemuck::bytes_of(self);
        let mut h = 0x811C_9DC5u32;
        // Exclut les 4 derniers octets (checksum)
        for &b in &bytes[..bytes.len() - 4] {
            h ^= b as u32;
            h = h.wrapping_mul(16777619);
        }
        h
    }

    pub fn from_live() -> Self {
        let mut s = Self {
            active_modules_lo: 0,
            magic: *b"GAIA",
            active_modules_hi: 0,
            version: 1,
            exposure_milli: crate::convars::CVAR_EXPOSURE_MILLI.load(std::sync::atomic::Ordering::Relaxed) as u16,
            halflambert_milli: crate::convars::CVAR_HALFLAMBERT_MILLI.load(std::sync::atomic::Ordering::Relaxed) as u16,
            target_fps: crate::convars::CVAR_TARGET_FPS.load(std::sync::atomic::Ordering::Relaxed) as u16,
            eq_profile: crate::room_acoustics::get_eq_profile() as u8,
            drc_night: crate::room_acoustics::DRC_NIGHT_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) as u8,
            reserved: [0, 0],
            checksum: 0,
        };
        s.checksum = s.compute_checksum();
        s
    }

    pub fn decode_checked(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < core::mem::size_of::<Self>() {
            return None;
        }
        let s: Self = *bytemuck::from_bytes(&bytes[..core::mem::size_of::<Self>()]);
        if &s.magic != b"GAIA" || s.version != 1 || s.checksum != s.compute_checksum() {
            return None;
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zero_copy_roundtrip() {
        let snap = GaiaBinaryPersist::from_live();
        let bytes = bytemuck::bytes_of(&snap);
        let decoded = GaiaBinaryPersist::decode_checked(bytes).expect("valid snapshot");
        assert_eq!(snap, decoded);

        let mut corrupted = bytes.to_vec();
        corrupted[8] ^= 0xFF;
        assert!(GaiaBinaryPersist::decode_checked(&corrupted).is_none());
    }
}

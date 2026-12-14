//! GAIA-TV OS — Tampon Rewind temps réel compressé RLE à budget mémoire strict (Lot 16.2)
//! Permet de rembobiner un cœur Libretro (jusqu'à 30 s) sans dépasser un plafond RAM fixe (ex. 16 Mio).

use std::collections::VecDeque;

/// Budget RAM par défaut pour le tampon Rewind (16 Mio).
pub const DEFAULT_REWIND_BUDGET_BYTES: usize = 16 * 1024 * 1024;

/// Compresse un buffer d'état par encodage RLE simple (zéro dépendance externe, très rapide sur RAM rétro).
pub fn rle_compress(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() / 2 + 8);
    let mut i = 0usize;
    while i < raw.len() {
        let byte = raw[i];
        let mut run = 1usize;
        while i + run < raw.len() && raw[i + run] == byte && run < 255 {
            run += 1;
        }
        out.push(run as u8);
        out.push(byte);
        i += run;
    }
    out
}

/// Décompresse un tampon produit par `rle_compress` avec plafond de sécurité `max_out_bytes`.
pub fn rle_decompress(encoded: &[u8], max_out_bytes: usize) -> Result<Vec<u8>, &'static str> {
    if !encoded.len().is_multiple_of(2) {
        return Err("Flux RLE tronqué");
    }
    let mut out = Vec::new();
    for &[count, byte] in encoded.as_chunks::<2>().0 {
        let n = count as usize;
        if n == 0 || out.len().saturating_add(n) > max_out_bytes {
            return Err("Flux RLE invalide ou dépassement budget");
        }
        out.resize(out.len() + n, byte);
    }
    Ok(out)
}

/// Ring buffer de save states compressés borné en octets.
pub struct RewindRingBuffer {
    frames: VecDeque<Vec<u8>>,
    used_bytes: usize,
    budget_bytes: usize,
    max_frame_uncompressed: usize,
}

impl RewindRingBuffer {
    pub fn new(budget_bytes: usize, max_frame_uncompressed: usize) -> Self {
        Self {
            frames: VecDeque::new(),
            used_bytes: 0,
            budget_bytes: budget_bytes.max(1024),
            max_frame_uncompressed: max_frame_uncompressed.max(1024),
        }
    }

    pub fn push_state(&mut self, raw_state: &[u8]) -> bool {
        if raw_state.is_empty() || raw_state.len() > self.max_frame_uncompressed {
            return false;
        }
        let compressed = rle_compress(raw_state);
        if compressed.len() > self.budget_bytes {
            return false;
        }
        while self.used_bytes + compressed.len() > self.budget_bytes {
            if let Some(oldest) = self.frames.pop_front() {
                self.used_bytes = self.used_bytes.saturating_sub(oldest.len());
            } else {
                break;
            }
        }
        self.used_bytes += compressed.len();
        self.frames.push_back(compressed);
        true
    }

    pub fn pop_rewind_state(&mut self) -> Option<Vec<u8>> {
        let enc = self.frames.pop_back()?;
        self.used_bytes = self.used_bytes.saturating_sub(enc.len());
        rle_decompress(&enc, self.max_frame_uncompressed).ok()
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_rewind_ring_enforces_memory_budget_and_restores_lifo() {
        let mut ring = RewindRingBuffer::new(2048, 8192);
        for step in 0u8..40 {
            let mut state = vec![0x00u8; 2048];
            state[0] = step;
            state[2047] = step.wrapping_mul(3);
            assert!(ring.push_state(&state));
            assert!(ring.used_bytes() <= 2048);
        }
        assert!(!ring.is_empty());
        let last = ring.pop_rewind_state().expect("rewind state");
        assert_eq!(last.len(), 2048);
        assert_eq!(last[0], 39);
        assert_eq!(last[2047], 39u8.wrapping_mul(3));
    }
}

//! GAIA-TV OS — Culling PVS (Potentially Visible Set) & Statistiques Cache Shaders (inspiré Source / Source 2)
//! - Bitmask statique [u64; 4] = 256 éléments (cartes, tuiles, secteurs 3D) sans aucune allocation.
//! - Évite de soumettre au GPU PowerVR les quads hors écran ou occultés par une modale pleine page.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};

pub static SHADER_CACHE_HITS: AtomicU32 = AtomicU32::new(0);
pub static SHADER_CACHE_MISSES: AtomicU32 = AtomicU32::new(0);

#[inline]
pub fn record_shader_cache_hit() {
    SHADER_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
}

#[inline]
pub fn record_shader_cache_miss() {
    SHADER_CACHE_MISSES.fetch_add(1, Ordering::Relaxed);
}

/// Bitmask de visibilité statique jusqu'à 256 éléments (zéro-alloc sur la pile).
#[derive(Clone, Copy, Debug, Default)]
pub struct PvsBitmask {
    pub words: [u64; 4],
}

impl PvsBitmask {
    #[inline]
    pub const fn empty() -> Self {
        Self { words: [0; 4] }
    }

    #[inline]
    pub fn set(&mut self, idx: usize, visible: bool) {
        if idx >= 256 { return; }
        let w = idx >> 6;
        let b = 1u64 << (idx & 63);
        if visible {
            self.words[w] |= b;
        } else {
            self.words[w] &= !b;
        }
    }

    #[inline]
    pub const fn is_visible(&self, idx: usize) -> bool {
        if idx >= 256 { return false; }
        (self.words[idx >> 6] & (1u64 << (idx & 63))) != 0
    }

    #[inline]
    pub fn visible_count(&self) -> u32 {
        self.words.iter().map(|w| w.count_ones()).sum()
    }
}

/// Test AABB 2D écran (0..vp_w, 0..vp_h) pour culling avant soumission au batcher.
#[inline]
pub fn is_rect_visible_in_viewport(x: f32, y: f32, w: f32, h: f32, vp_w: f32, vp_h: f32) -> bool {
    w > 0.0 && h > 0.0 && (x + w) > 0.0 && x < vp_w && (y + h) > 0.0 && y < vp_h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pvs_bitmask_and_rect_culling() {
        let mut pvs = PvsBitmask::empty();
        pvs.set(0, true);
        pvs.set(65, true);
        pvs.set(255, true);
        assert!(pvs.is_visible(0));
        assert!(pvs.is_visible(65));
        assert!(pvs.is_visible(255));
        assert!(!pvs.is_visible(1));
        assert_eq!(pvs.visible_count(), 3);

        assert!(is_rect_visible_in_viewport(100.0, 100.0, 200.0, 150.0, 1920.0, 1080.0));
        assert!(!is_rect_visible_in_viewport(-300.0, 100.0, 200.0, 150.0, 1920.0, 1080.0));
        assert!(!is_rect_visible_in_viewport(2000.0, 100.0, 200.0, 150.0, 1920.0, 1080.0));
    }
}

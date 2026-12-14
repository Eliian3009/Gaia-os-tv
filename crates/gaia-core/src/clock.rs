//! GAIA-TV OS — Horloge système déterministe (Lot 10.9).
//! En production (TV/PC), retourne `SystemTime::now()`.
//! Si `GAIA_FIXED_UNIX_SECS` est défini (mode `--golden` / tests de non-régression),
//! fige l'horloge sur cet instant exact pour garantir des captures bit-reproductibles.

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static FIXED_UNIX_SECS: OnceLock<Option<u64>> = OnceLock::new();

#[inline]
fn fixed_secs() -> Option<u64> {
    *FIXED_UNIX_SECS.get_or_init(|| {
        std::env::var("GAIA_FIXED_UNIX_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
    })
}

/// Retourne `true` si l'horloge est figée par `GAIA_FIXED_UNIX_SECS`.
#[inline]
pub fn is_fixed() -> bool {
    fixed_secs().is_some()
}

/// Horodatage UNIX courant en secondes entières (figé si `GAIA_FIXED_UNIX_SECS` est actif).
#[inline]
pub fn unix_secs_now() -> u64 {
    if let Some(fixed) = fixed_secs() {
        return fixed;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Horodatage UNIX courant en `f64` (figé si `GAIA_FIXED_UNIX_SECS` est actif).
#[inline]
pub fn unix_secs_f64() -> f64 {
    if let Some(fixed) = fixed_secs() {
        return fixed as f64;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(1_763_830_000.0)
}

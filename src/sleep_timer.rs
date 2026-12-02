//! GAIA-TV OS — Minuterie de mise en veille (Sleep Timer 15/30/60/90 min).

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static DEADLINE: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Instant>> {
    DEADLINE.get_or_init(|| Mutex::new(None))
}

pub fn set_minutes(mins: u32) {
    let mut g = slot().lock().unwrap_or_else(|e| e.into_inner());
    if mins == 0 {
        *g = None;
        crate::notif_toast::push("⏲ Minuterie veille désactivée", crate::notif_toast::NotifKind::Info);
    } else {
        *g = Some(Instant::now() + Duration::from_secs(mins as u64 * 60));
        crate::notif_toast::push(&format!("⏲ Veille dans {} min", mins), crate::notif_toast::NotifKind::Success);
    }
}

pub fn cycle_preset() -> u32 {
    let next = match remaining_secs() {
        None => 15,
        Some(s) if s <= 15 * 60 => 30,
        Some(s) if s <= 30 * 60 => 60,
        Some(s) if s <= 60 * 60 => 90,
        _ => 0,
    };
    set_minutes(next);
    next
}

pub fn remaining_secs() -> Option<u64> {
    let g = slot().lock().unwrap_or_else(|e| e.into_inner());
    let dl = (*g)?;
    let now = Instant::now();
    if dl <= now {
        Some(0)
    } else {
        Some(dl.duration_since(now).as_secs())
    }
}

/// Retourne `true` une seule fois quand la minuterie arrive à 0.
pub fn poll_expired() -> bool {
    let mut g = slot().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(dl) = *g {
        if Instant::now() >= dl {
            *g = None;
            return true;
        }
    }
    false
}

/// Assombrit doucement l'écran dans les 60 dernières secondes avant la mise en veille.
pub fn dim_factor() -> f32 {
    match remaining_secs() {
        Some(s) if s < 60 => (0.35 + (s as f32 / 60.0) * 0.65).clamp(0.35, 1.0),
        _ => 1.0,
    }
}

pub fn status_json() -> String {
    match remaining_secs() {
        Some(s) => format!("{{\"active\":true,\"remaining_secs\":{}}}", s),
        None => "{\"active\":false,\"remaining_secs\":0}".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sleep_timer_set_and_clear() {
        set_minutes(15);
        assert!(remaining_secs().unwrap_or(0) > 800);
        set_minutes(0);
        assert!(remaining_secs().is_none());
    }
}

//! Tiroir de notifications flottant (pilule discrète en haut de l'écran).

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NotifKind {
    Info,
    Success,
    Warning,
}

#[derive(Clone, Debug)]
struct ActiveNotif {
    text: String,
    kind: NotifKind,
    started: Instant,
    duration: Duration,
}

static TOAST: OnceLock<Mutex<Option<ActiveNotif>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<ActiveNotif>> {
    TOAST.get_or_init(|| Mutex::new(None))
}

pub fn push(msg: &str, kind: NotifKind) {
    let clean: String = msg.trim().chars().take(58).collect();
    if clean.is_empty() {
        return;
    }
    let mut guard = slot().lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(ActiveNotif {
        text: clean,
        kind,
        started: Instant::now(),
        duration: Duration::from_secs(4),
    });
}

/// Retourne `(texte, kind, alpha 0..1)` si une notification est active.
pub fn current_toast() -> Option<(String, NotifKind, f32)> {
    let mut guard = slot().lock().unwrap_or_else(|e| e.into_inner());
    let notif = guard.as_ref()?;
    let elapsed = notif.started.elapsed().as_secs_f32();
    let total = notif.duration.as_secs_f32();
    if elapsed >= total {
        *guard = None;
        return None;
    }
    let fade_in = (elapsed / 0.22).clamp(0.0, 1.0);
    let fade_out = ((total - elapsed) / 0.35).clamp(0.0, 1.0);
    let alpha = fade_in.min(fade_out);
    Some((notif.text.clone(), notif.kind, alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_and_read_toast() {
        push("Téléchargement terminé", NotifKind::Success);
        let res = current_toast();
        assert!(res.is_some());
        let (txt, kind, alpha) = res.unwrap();
        assert_eq!(txt, "Téléchargement terminé");
        assert_eq!(kind, NotifKind::Success);
        assert!(alpha >= 0.0 && alpha <= 1.0);
    }
}

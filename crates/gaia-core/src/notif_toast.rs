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

/// Indique si le glyphe existe nativement dans l'atlas typographique `font_renderer.rs`
/// (hors repli `'?'` pour les caractères non mappés).
#[inline]
pub fn is_supported_hud_glyph(ch: char) -> bool {
    matches!(
        ch,
        ' '..='~'
            | 'é' | 'è' | 'ê' | 'à' | 'â' | 'ç' | '°' | '•' | '·' | '★'
            | 'サ' | 'ニ' | '眠' | '映' | '画'
            | 'É' | 'È' | 'À'
            | 'î' | 'Î' | 'ï' | 'Ï' | 'ô' | 'Ô' | 'ù' | 'Ù' | 'û' | 'Û'
            | '—' | '–' | '’' | '‘' | '«' | '»' | 'œ' | 'Œ' | 'Ö' | 'ö'
    )
}

/// Convertit les emojis 4 octets, symboles Unicode hors atlas et diacritiques rares
/// en séquences ASCII/Latin supportées par `font_renderer::char_to_glyph_idx` (Lot 8.10).
pub fn sanitize_hud_text(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len() + 8);
    let mut prev_space = false;
    let push_str_clean = |buf: &mut String, s: &str, prev_sp: &mut bool| {
        for c in s.chars() {
            if c == ' ' {
                if !*prev_sp && !buf.is_empty() {
                    buf.push(' ');
                    *prev_sp = true;
                }
            } else {
                buf.push(c);
                *prev_sp = false;
            }
        }
    };

    for ch in msg.trim().chars() {
        match ch {
            '\u{FE0F}' | '\u{FE0E}' | '\u{200D}' => continue,
            '\t' | '\r' | '\n' | '\u{00A0}' => push_str_clean(&mut out, " ", &mut prev_space),
            '📺' => push_str_clean(&mut out, "[TV] ", &mut prev_space),
            '🎵' | '🎶' | '♪' | '♫' => push_str_clean(&mut out, "[~] ", &mut prev_space),
            '💾' | '📥' | '📤' => push_str_clean(&mut out, "[OK] ", &mut prev_space),
            '⏭' | '▶' | '⏩' => push_str_clean(&mut out, ">> ", &mut prev_space),
            '⏮' | '⏪' => push_str_clean(&mut out, "<< ", &mut prev_space),
            '⏹' | '⏸' => push_str_clean(&mut out, "[STOP] ", &mut prev_space),
            '🔒' | '🔑' => push_str_clean(&mut out, "[PIN] ", &mut prev_space),
            '🔓' => push_str_clean(&mut out, "[OK] ", &mut prev_space),
            '🎮' | '🕹' => push_str_clean(&mut out, "[PAD] ", &mut prev_space),
            '🌙' => push_str_clean(&mut out, "[NUIT] ", &mut prev_space),
            '☀' | '🌤' => push_str_clean(&mut out, "[SOL] ", &mut prev_space),
            '🔥' => push_str_clean(&mut out, "[*] ", &mut prev_space),
            '✓' | '✔' | '✅' => push_str_clean(&mut out, "OK", &mut prev_space),
            '✕' | '✖' | '❌' => push_str_clean(&mut out, "X", &mut prev_space),
            '⚠' => push_str_clean(&mut out, "[!] ", &mut prev_space),
            '→' => push_str_clean(&mut out, "->", &mut prev_space),
            '←' => push_str_clean(&mut out, "<-", &mut prev_space),
            '…' => push_str_clean(&mut out, "...", &mut prev_space),
            'ë' | 'Ë' => push_str_clean(&mut out, if ch == 'ë' { "e" } else { "E" }, &mut prev_space),
            'ü' | 'Ü' => push_str_clean(&mut out, if ch == 'ü' { "u" } else { "U" }, &mut prev_space),
            'ÿ' | 'Ÿ' => push_str_clean(&mut out, if ch == 'ÿ' { "y" } else { "Y" }, &mut prev_space),
            'Ç' => push_str_clean(&mut out, "C", &mut prev_space),
            'Ê' => push_str_clean(&mut out, "E", &mut prev_space),
            'Â' => push_str_clean(&mut out, "A", &mut prev_space),
            c if is_supported_hud_glyph(c) => {
                if c == ' ' {
                    push_str_clean(&mut out, " ", &mut prev_space);
                } else {
                    out.push(c);
                    prev_space = false;
                }
            }
            _ => continue,
        }
    }
    out.trim().chars().take(58).collect()
}

pub fn push(msg: &str, kind: NotifKind) {
    let clean = sanitize_hud_text(msg);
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

    #[test]
    fn test_sanitize_hud_text_replaces_emojis_with_supported_glyphs() {
        let samples = [
            "📺 AirPlay : lecture vidéo",
            "💾 Sauvegarde effectuée ✓",
            "⏭ Lecture suivante → Noël",
            "🎵 Piste : Ça marche 🚀",
            "🔒 Mode Kiosque activé ⚠️",
        ];
        for sample in samples {
            let clean = sanitize_hud_text(sample);
            assert!(!clean.is_empty());
            assert!(!clean.contains('?'), "unexpected '?' in sanitized toast: {clean}");
            for ch in clean.chars() {
                assert!(
                    is_supported_hud_glyph(ch),
                    "unsupported glyph {ch:?} in sanitized toast {clean:?}"
                );
            }
        }
        assert_eq!(sanitize_hud_text("📺 AirPlay : lecture vidéo"), "[TV] AirPlay : lecture vidéo");
    }
}

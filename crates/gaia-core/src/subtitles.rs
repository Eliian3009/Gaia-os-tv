//! GAIA-TV OS — Moteur de Sous-Titres natif `.SRT` & `.VTT` (Lot 15.5)
//! Parseur pur Rust sans dépendance, décalage dynamique `offset_ms`,
//! nettoyage des balises HTML et recherche binaire O(log n) 0-alloc par frame.

use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleCue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct SubtitleTrack {
    pub format: &'static str,
    pub cues: Vec<SubtitleCue>,
    pub offset_ms: i64,
}

fn parse_timestamp_ms(raw: &str) -> Option<u64> {
    let clean = raw.split_whitespace().next()?;
    let (hms, ms_str) = clean
        .rsplit_once(',')
        .or_else(|| clean.rsplit_once('.'))?;
    let ms = ms_str.parse::<u64>().ok()?;
    let parts: Vec<&str> = hms.split(':').collect();
    let (h, m, s) = match parts.len() {
        3 => (
            parts[0].parse::<u64>().ok()?,
            parts[1].parse::<u64>().ok()?,
            parts[2].parse::<u64>().ok()?,
        ),
        2 => (
            0,
            parts[0].parse::<u64>().ok()?,
            parts[1].parse::<u64>().ok()?,
        ),
        _ => return None,
    };
    Some(((h * 3600 + m * 60 + s) * 1000).saturating_add(ms.min(999)))
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}

/// Parse un flux `.SRT` ou `.VTT` (`WEBVTT`) et trie les cues par instant de début.
pub fn parse_subtitles(raw: &str) -> SubtitleTrack {
    let normalized = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let is_vtt = normalized.trim_start().starts_with("WEBVTT");
    let mut cues = Vec::new();
    let mut lines = normalized.lines().peekable();

    while let Some(line) = lines.next() {
        let t = line.trim();
        if let Some((lhs, rhs)) = t.split_once("-->") {
            if let (Some(start_ms), Some(end_ms)) = (parse_timestamp_ms(lhs), parse_timestamp_ms(rhs)) {
                let mut text_lines = Vec::new();
                while let Some(&next_l) = lines.peek() {
                    if next_l.trim().is_empty() {
                        lines.next();
                        break;
                    }
                    let cleaned = strip_html_tags(next_l);
                    if !cleaned.is_empty() {
                        text_lines.push(cleaned);
                    }
                    lines.next();
                }
                let text = text_lines.join("\n");
                if !text.is_empty() && end_ms >= start_ms {
                    cues.push(SubtitleCue {
                        start_ms,
                        end_ms,
                        text,
                    });
                }
            }
        }
    }
    cues.sort_by_key(|c| c.start_ms);
    SubtitleTrack {
        format: if is_vtt { "vtt" } else { "srt" },
        cues,
        offset_ms: 0,
    }
}

impl SubtitleTrack {
    /// Retourne le sous-titre actif à l'instant `media_time_ms` en tenant compte de `offset_ms`.
    pub fn active_cue_at(&self, media_time_ms: u64) -> Option<&SubtitleCue> {
        if self.cues.is_empty() {
            return None;
        }
        let shifted = (media_time_ms as i128) + (self.offset_ms as i128);
        if shifted < 0 {
            return None;
        }
        let t = shifted as u64;
        // Recherche binaire du dernier cue dont `start_ms <= t`
        let idx = self.cues.partition_point(|c| c.start_ms <= t);
        if idx == 0 {
            return None;
        }
        let cand = &self.cues[idx - 1];
        if t <= cand.end_ms {
            Some(cand)
        } else {
            None
        }
    }
}

static ACTIVE_SUBTITLES: OnceLock<Mutex<SubtitleTrack>> = OnceLock::new();

fn sub_lock() -> &'static Mutex<SubtitleTrack> {
    ACTIVE_SUBTITLES.get_or_init(|| Mutex::new(SubtitleTrack::default()))
}

pub fn load_global_subtitles(raw: &str) -> usize {
    let track = parse_subtitles(raw);
    let n = track.cues.len();
    let mut g = sub_lock().lock().unwrap_or_else(|e| e.into_inner());
    *g = track;
    n
}

pub fn set_global_subtitle_offset_ms(offset_ms: i64) -> i64 {
    let clamped = offset_ms.clamp(-30_000, 30_000);
    let mut g = sub_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.offset_ms = clamped;
    clamped
}

pub fn active_global_subtitle_at(media_time_ms: u64) -> Option<String> {
    let g = sub_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.active_cue_at(media_time_ms).map(|c| c.text.clone())
}

pub fn global_subtitles_status_json() -> String {
    let g = sub_lock().lock().unwrap_or_else(|e| e.into_inner());
    format!(
        "{{\"ok\":true,\"format\":\"{}\",\"cues\":{},\"offset_ms\":{}}}",
        if g.format.is_empty() { "none" } else { g.format },
        g.cues.len(),
        g.offset_ms
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt_strips_html_and_applies_offset() {
        let srt = "\u{feff}1\r\n00:00:01,500 --> 00:00:04,000\r\n<i>Bonjour</i> Québec !\r\n\r\n2\r\n00:00:05,000 --> 00:00:08,250\r\n<b>Deuxième</b> ligne\r\nSuite\r\n";
        let mut tr = parse_subtitles(srt);
        assert_eq!(tr.format, "srt");
        assert_eq!(tr.cues.len(), 2);
        assert_eq!(tr.active_cue_at(1000), None);
        assert_eq!(tr.active_cue_at(2000).map(|c| c.text.as_str()), Some("Bonjour Québec !"));
        assert_eq!(tr.active_cue_at(6000).map(|c| c.text.as_str()), Some("Deuxième ligne\nSuite"));

        // Offset +1000 ms : à t=1000 ms, temps effectif = 2000 ms -> cue 1
        tr.offset_ms = 1000;
        assert_eq!(tr.active_cue_at(1000).map(|c| c.text.as_str()), Some("Bonjour Québec !"));
    }

    #[test]
    fn parses_webvtt_short_timestamps() {
        let vtt = "WEBVTT\n\n00:02.000 --> 00:04.500 align:center\nSalut WebVTT\n";
        let tr = parse_subtitles(vtt);
        assert_eq!(tr.format, "vtt");
        assert_eq!(tr.cues.len(), 1);
        assert_eq!(tr.active_cue_at(3000).map(|c| c.text.as_str()), Some("Salut WebVTT"));
    }
}

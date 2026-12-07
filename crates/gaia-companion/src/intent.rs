//! GAIA-TV OS — S15.1 Parseur d'intentions locales (voix / texte rapide, 100% hors cloud)

#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalIntent {
    Ritual(&'static str),
    LaunchDoom,
    SleepMinutes(u16),
    StopAirPlay,
    Kiosk(bool),
    VolumePct(u8),
    Unknown,
}

pub fn parse_local_intent(raw: &str) -> LocalIntent {
    let q = raw.trim().to_ascii_lowercase();
    if q.is_empty() {
        return LocalIntent::Unknown;
    }
    if q.contains("cinema") || q.contains("cinéma") || q.contains("film") {
        return LocalIntent::Ritual("cinema");
    }
    if q.contains("nuit") || q.contains("night") || q.contains("drc") {
        return LocalIntent::Ritual("night");
    }
    if q.contains("gaming") || q.contains("jeu") {
        return LocalIntent::Ritual("gaming");
    }
    if q.contains("doom") {
        return LocalIntent::LaunchDoom;
    }
    if q.contains("airplay") && (q.contains("stop") || q.contains("arret") || q.contains("arrêt")) {
        return LocalIntent::StopAirPlay;
    }
    if q.contains("kiosque") || q.contains("kiosk") {
        let on = !q.contains("off") && !q.contains("desactiv") && !q.contains("désactiv");
        return LocalIntent::Kiosk(on);
    }
    if q.contains("veille") || q.contains("sleep") || q.contains("dors") || q.contains("etein") || q.contains("étein") {
        if q.contains("off") || q.contains("annul") || q.contains("stop") {
            return LocalIntent::SleepMinutes(0);
        }
        if let Some(n) = extract_first_u16(&q) {
            return LocalIntent::SleepMinutes(n.min(240));
        }
        return LocalIntent::SleepMinutes(30);
    }
    if q.contains("volume") || q.contains("son") {
        if let Some(n) = extract_first_u16(&q) {
            return LocalIntent::VolumePct((n.min(100)) as u8);
        }
    }
    LocalIntent::Unknown
}

fn extract_first_u16(s: &str) -> Option<u16> {
    let mut acc: Option<u16> = None;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            let d = (b - b'0') as u16;
            acc = Some(acc.unwrap_or(0).saturating_mul(10).saturating_add(d));
        } else if acc.is_some() {
            break;
        }
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_french_and_english_intents() {
        assert_eq!(parse_local_intent("Active le mode cinéma"), LocalIntent::Ritual("cinema"));
        assert_eq!(parse_local_intent("lance doom"), LocalIntent::LaunchDoom);
        assert_eq!(parse_local_intent("éteins dans 45 min"), LocalIntent::SleepMinutes(45));
        assert_eq!(parse_local_intent("stop airplay"), LocalIntent::StopAirPlay);
        assert_eq!(parse_local_intent("kiosque on"), LocalIntent::Kiosk(true));
        assert_eq!(parse_local_intent("volume 35"), LocalIntent::VolumePct(35));
        assert_eq!(parse_local_intent("bonjour"), LocalIntent::Unknown);
    }
}

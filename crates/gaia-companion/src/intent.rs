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
    SetTheme(u8),
    SwitchHdmi(u8),
    ResumeLast,
    LaunchApp(&'static str),
    Unknown,
}

pub fn parse_local_intent(raw: &str) -> LocalIntent {
    let q = raw.trim().to_ascii_lowercase().replace('+', " ");
    if q.is_empty() {
        return LocalIntent::Unknown;
    }
    if (q.contains("dandadan") || q.contains("dan da dan")) && (q.contains("v2") || q.contains('2')) {
        return LocalIntent::SetTheme(2);
    }
    if q.contains("dandadan") || q.contains("dan da dan") {
        return LocalIntent::SetTheme(1);
    }
    if q.contains("fuji") {
        return LocalIntent::SetTheme(0);
    }
    if q.contains("hdmi") {
        if let Some(n) = extract_first_u16(&q) {
            if (1..=3).contains(&n) {
                return LocalIntent::SwitchHdmi(n as u8);
            }
        }
    }
    if q.contains("continuer") || q.contains("reprendre") || q.contains("resume") {
        return LocalIntent::ResumeLast;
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
    if q.contains("smarttube") {
        return LocalIntent::LaunchApp("org.smarttube.stable");
    }
    if q.contains("youtube") {
        return LocalIntent::LaunchApp("com.google.android.youtube.tv,org.smarttube.stable");
    }
    if q.contains("netflix") {
        return LocalIntent::LaunchApp("com.netflix.ninja");
    }
    if q.contains("kodi") {
        return LocalIntent::LaunchApp("org.xbmc.kodi");
    }
    if q.contains("jellyfin") {
        return LocalIntent::LaunchApp("org.jellyfin.androidtv");
    }
    if q.contains("vlc") {
        return LocalIntent::LaunchApp("org.videolan.vlc");
    }
    if q.contains("plex") {
        return LocalIntent::LaunchApp("com.plexapp.android");
    }
    if q.contains("prime") {
        return LocalIntent::LaunchApp("com.amazon.amazonvideo.livingroom");
    }
    if q.contains("retroarch") {
        return LocalIntent::LaunchApp("com.retroarch.aarch64,com.retroarch");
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

    #[test]
    fn parses_theme_hdmi_and_resume_intents() {
        assert_eq!(parse_local_intent("thème Mont Fuji"), LocalIntent::SetTheme(0));
        assert_eq!(parse_local_intent("dan da dan"), LocalIntent::SetTheme(1));
        assert_eq!(parse_local_intent("active Dan Da Dan V2"), LocalIntent::SetTheme(2));
        assert_eq!(parse_local_intent("theme+dan+da+dan+v2"), LocalIntent::SetTheme(2));
        assert_eq!(parse_local_intent("passe sur HDMI 2"), LocalIntent::SwitchHdmi(2));
        assert_eq!(parse_local_intent("continuer"), LocalIntent::ResumeLast);
        assert_eq!(parse_local_intent("resume"), LocalIntent::ResumeLast);
    }

    #[test]
    fn parses_launch_app_intents() {
        assert_eq!(parse_local_intent("ouvre smarttube"), LocalIntent::LaunchApp("org.smarttube.stable"));
        assert_eq!(parse_local_intent("lance netflix"), LocalIntent::LaunchApp("com.netflix.ninja"));
        assert_eq!(parse_local_intent("open kodi"), LocalIntent::LaunchApp("org.xbmc.kodi"));
        assert_eq!(parse_local_intent("lance youtube"), LocalIntent::LaunchApp("com.google.android.youtube.tv,org.smarttube.stable"));
    }
}

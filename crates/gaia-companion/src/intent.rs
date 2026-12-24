//! GAIA-TV OS — S15.1 Parseur d'intentions locales (voix / texte rapide, 100% hors cloud)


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
    LaunchCloudGaming(&'static str),
    Navigate(&'static str),
    SetProfile(u8),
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
    if q.contains("profil enfant") || q.contains("mode enfant") {
        return LocalIntent::SetProfile(1);
    }
    if q.contains("profil adulte") || q.contains("mode adulte") {
        return LocalIntent::SetProfile(0);
    }
    if q.contains("profil invit") || q.contains("mode invit") {
        return LocalIntent::SetProfile(2);
    }
    if q.contains("système solaire") || q.contains("systeme solaire") || q.contains("solar") {
        return LocalIntent::Navigate("solar");
    }
    if q.contains("globe") || q.contains("terre") {
        return LocalIntent::Navigate("globe");
    }
    if q.contains("ardoise") || q.contains("tableau") {
        return LocalIntent::Navigate("chalk");
    }
    if q.contains("hub jeux") || q.contains("hub") {
        return LocalIntent::Navigate("hub");
    }
    if q.contains("module") {
        return LocalIntent::Navigate("menu");
    }
    if q.contains("dlna") || q.contains("serveur media") || q.contains("films reseau") || q.contains("mediatheque") || q.contains("médiathèque") {
        return LocalIntent::Navigate("dlna");
    }
    if q.contains("accueil") || q.contains("home") {
        return LocalIntent::Navigate("home");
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
    if q.contains("game pass") || q.contains("gamepass") || q.contains("xcloud") || q.contains("xbox") || q.contains("cloud gaming") {
        return LocalIntent::LaunchCloudGaming("xbox");
    }
    if q.contains("geforce") {
        return LocalIntent::LaunchCloudGaming("geforce");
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

    // Repli tolérant aux fautes (distance de Levenshtein <= 2 sur mots >= 5 car., <= 1 sur 4 car., Lot 13.16)
    fuzzy_match_intent(&q)
}

/// Distance d'édition de Levenshtein (ASCII / Unicode chars) sans allocation superflue.
pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    if av.is_empty() {
        return bv.len();
    }
    if bv.is_empty() {
        return av.len();
    }
    let mut prev: Vec<usize> = (0..=bv.len()).collect();
    let mut curr = vec![0usize; bv.len() + 1];
    for (i, &ca) in av.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bv.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bv.len()]
}

fn fuzzy_match_intent(q: &str) -> LocalIntent {
    const DICT: &[(&str, LocalIntent)] = &[
        ("gamepass", LocalIntent::LaunchCloudGaming("xbox")),
        ("xcloud", LocalIntent::LaunchCloudGaming("xbox")),
        ("netflix", LocalIntent::LaunchApp("com.netflix.ninja")),
        ("smarttube", LocalIntent::LaunchApp("org.smarttube.stable")),
        ("youtube", LocalIntent::LaunchApp("com.google.android.youtube.tv,org.smarttube.stable")),
        ("jellyfin", LocalIntent::LaunchApp("org.jellyfin.androidtv")),
        ("retroarch", LocalIntent::LaunchApp("com.retroarch.aarch64,com.retroarch")),
        ("kodi", LocalIntent::LaunchApp("org.xbmc.kodi")),
        ("plex", LocalIntent::LaunchApp("com.plexapp.android")),
        ("prime", LocalIntent::LaunchApp("com.amazon.amazonvideo.livingroom")),
        ("cinema", LocalIntent::Ritual("cinema")),
        ("gaming", LocalIntent::Ritual("gaming")),
        ("kiosque", LocalIntent::Kiosk(true)),
        ("continuer", LocalIntent::ResumeLast),
        ("reprendre", LocalIntent::ResumeLast),
        ("dandadan", LocalIntent::SetTheme(1)),
        ("ardoise", LocalIntent::Navigate("chalk")),
        ("globe", LocalIntent::Navigate("globe")),
        ("solaire", LocalIntent::Navigate("solar")),
        ("accueil", LocalIntent::Navigate("home")),
        ("enfant", LocalIntent::SetProfile(1)),
        ("adulte", LocalIntent::SetProfile(0)),
        ("invite", LocalIntent::SetProfile(2)),
    ];

    let mut best: Option<(usize, LocalIntent)> = None;
    for raw_tok in q.split(|c: char| !c.is_alphanumeric()) {
        if raw_tok.chars().count() < 4 {
            continue;
        }
        let tok_len = raw_tok.chars().count();
        for &(kw, intent) in DICT {
            let kw_len = kw.chars().count();
            let max_dist = if kw_len >= 6 && tok_len >= 5 { 2 } else { 1 };
            let d = levenshtein_distance(raw_tok, kw);
            if d <= max_dist && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, intent));
            }
        }
    }
    best.map(|(_, intent)| intent).unwrap_or(LocalIntent::Unknown)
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

    #[test]
    fn fuzzy_levenshtein_matches_typos_and_rejects_unrelated_words() {
        assert_eq!(levenshtein_distance("netflx", "netflix"), 1);
        assert_eq!(levenshtein_distance("jelifin", "jellyfin"), 2);
        assert_eq!(parse_local_intent("netflx"), LocalIntent::LaunchApp("com.netflix.ninja"));
        assert_eq!(parse_local_intent("lance netflx"), LocalIntent::LaunchApp("com.netflix.ninja"));
        assert_eq!(parse_local_intent("lance game pass"), LocalIntent::LaunchCloudGaming("xbox"));
        assert_eq!(parse_local_intent("ouvre xcloud"), LocalIntent::LaunchCloudGaming("xbox"));
        assert_eq!(parse_local_intent("gamepas"), LocalIntent::LaunchCloudGaming("xbox"));
        assert_eq!(parse_local_intent("ouvre smartub"), LocalIntent::LaunchApp("org.smarttube.stable"));
        assert_eq!(parse_local_intent("jelifin"), LocalIntent::LaunchApp("org.jellyfin.androidtv"));
        assert_eq!(parse_local_intent("mode cinma"), LocalIntent::Ritual("cinema"));
        assert_eq!(parse_local_intent("bonjour tout le monde"), LocalIntent::Unknown);
    }

    #[test]
    fn levenshtein_distance_edge_cases() {
        assert_eq!(levenshtein_distance("", ""), 0);
        assert_eq!(levenshtein_distance("abc", ""), 3);
        assert_eq!(levenshtein_distance("", "xyz"), 3);
        assert_eq!(levenshtein_distance("netflix", "netflix"), 0);
        assert_eq!(levenshtein_distance("kodi", "kody"), 1);
    }

    #[test]
    fn sleep_and_volume_clamp_extreme_values() {
        assert_eq!(parse_local_intent("veille 999"), LocalIntent::SleepMinutes(240));
        assert_eq!(parse_local_intent("veille stop"), LocalIntent::SleepMinutes(0));
        assert_eq!(parse_local_intent("volume 150"), LocalIntent::VolumePct(100));
        assert_eq!(parse_local_intent(""), LocalIntent::Unknown);
    }

    #[test]
    fn parses_navigation_profiles_and_fuzzy_nav_typos() {
        assert_eq!(parse_local_intent("profil enfant"), LocalIntent::SetProfile(1));
        assert_eq!(parse_local_intent("mode adulte"), LocalIntent::SetProfile(0));
        assert_eq!(parse_local_intent("profil invité"), LocalIntent::SetProfile(2));
        assert_eq!(parse_local_intent("ouvre le système solaire"), LocalIntent::Navigate("solar"));
        assert_eq!(parse_local_intent("affiche le globe"), LocalIntent::Navigate("globe"));
        assert_eq!(parse_local_intent("mode ardoise"), LocalIntent::Navigate("chalk"));
        assert_eq!(parse_local_intent("hub jeux"), LocalIntent::Navigate("hub"));
        assert_eq!(parse_local_intent("ouvre les modules"), LocalIntent::Navigate("menu"));
        assert_eq!(parse_local_intent("retour accueil"), LocalIntent::Navigate("home"));
        assert_eq!(parse_local_intent("ouvre dlna"), LocalIntent::Navigate("dlna"));
        assert_eq!(parse_local_intent("médiathèque"), LocalIntent::Navigate("dlna"));
        assert_eq!(parse_local_intent("ardose"), LocalIntent::Navigate("chalk"));
        assert_eq!(parse_local_intent("solair"), LocalIntent::Navigate("solar"));
        assert_eq!(parse_local_intent("accuel"), LocalIntent::Navigate("home"));
    }
}

//! GAIA-TV OS — Moteur de Synergies, Liens entre Modules & Scènes Automatisées
//! Gère les liens 1->N configurables (module_links.txt), la garde anti-boucle,
//! les macros de scènes (Cinéma, Gaming, Zen, Nuit, Matin) et les règles horaires/contextuelles.

use std::sync::atomic::{AtomicBool, Ordering};

pub static LINKS_ENABLED: AtomicBool = AtomicBool::new(true);
pub static AUTO_RULES_ENABLED: AtomicBool = AtomicBool::new(false);
static IN_LINK_EXEC: AtomicBool = AtomicBool::new(false);

pub fn is_links_enabled() -> bool {
    LINKS_ENABLED.load(Ordering::Relaxed)
}

pub fn set_links_enabled(v: bool) {
    LINKS_ENABLED.store(v, Ordering::Relaxed);
}

pub fn is_auto_rules_enabled() -> bool {
    AUTO_RULES_ENABLED.load(Ordering::Relaxed)
}

pub fn set_auto_rules_enabled(v: bool) {
    AUTO_RULES_ENABLED.store(v, Ordering::Relaxed);
}

pub const DEFAULT_LINKS_TEXT: &str = "\
2=9,1,41,43
4=36,28,77,48
12=3,78
44=9,47,31
49=23,16,70
";

fn links_path() -> &'static str {
    if cfg!(target_os = "android") {
        "/data/data/org.gaiatv.gaia/files/module_links.txt"
    } else {
        "module_links.txt"
    }
}

/// Parse une table de liens `trigger_id=target1,target2,...`
pub fn parse_links(raw: &str) -> Vec<(u8, Vec<u8>)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            if let Ok(trig) = k.trim().parse::<u8>() {
                if (1..=90).contains(&trig) {
                    let targets: Vec<u8> = v
                        .split(',')
                        .filter_map(|s| s.trim().parse::<u8>().ok())
                        .filter(|&id| (1..=90).contains(&id) && id != trig)
                        .collect();
                    if !targets.is_empty() {
                        out.push((trig, targets));
                    }
                }
            }
        }
    }
    out
}

pub fn load_links_raw() -> String {
    std::fs::read_to_string(links_path()).unwrap_or_else(|_| DEFAULT_LINKS_TEXT.to_string())
}

pub fn save_link_rule(trigger: u8, targets: &[u8]) -> bool {
    if !(1..=90).contains(&trigger) {
        return false;
    }
    let mut rules = parse_links(&load_links_raw());
    rules.retain(|(t, _)| *t != trigger);
    let clean: Vec<u8> = targets
        .iter()
        .copied()
        .filter(|&id| (1..=90).contains(&id) && id != trigger)
        .collect();
    if !clean.is_empty() {
        rules.push((trigger, clean));
    }
    let mut out = String::new();
    for (t, list) in rules {
        let csv: Vec<String> = list.iter().map(|x| x.to_string()).collect();
        out.push_str(&format!("{}={}\n", t, csv.join(",")));
    }
    std::fs::write(links_path(), out).is_ok()
}

pub fn links_json() -> String {
    let rules = parse_links(&load_links_raw());
    let items: Vec<String> = rules
        .iter()
        .map(|(t, list)| {
            let csv: Vec<String> = list.iter().map(|x| x.to_string()).collect();
            format!("{{\"trigger\":{},\"targets\":[{}]}}", t, csv.join(","))
        })
        .collect();
    format!("{{\"ok\":true,\"enabled\":{},\"auto_rules\":{},\"rules\":[{}]}}", is_links_enabled(), is_auto_rules_enabled(), items.join(","))
}

/// Exécute un module puis ses modules liés (1 seul niveau, garde anti-boucle atomique).
pub fn execute_with_links(state: &mut crate::modules_90::Modules90State, trigger_id: u8) -> (&'static str, &'static str, usize) {
    let (name, msg) = state.execute_module(trigger_id);
    if !is_links_enabled() {
        return (name, msg, 0);
    }
    if IN_LINK_EXEC.swap(true, Ordering::SeqCst) {
        return (name, msg, 0);
    }
    let mut triggered = 0usize;
    let rules = parse_links(&load_links_raw());
    if let Some((_, targets)) = rules.iter().find(|(t, _)| *t == trigger_id) {
        for &tid in targets {
            let _ = state.execute_module(tid);
            triggered += 1;
        }
    }
    IN_LINK_EXEC.store(false, Ordering::SeqCst);
    (name, msg, triggered)
}

/// Applique une scène / macro complète (ConVars + Modules) en 1 clic.
pub fn apply_scene_macro(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "cinema" => {
            crate::convars::apply_convar("gaia_hdr10", "1");
            crate::convars::apply_convar("gaia_exposure", "0.88");
            crate::convars::apply_convar("gaia_eq", "2");
            crate::convars::apply_convar("gaia_ambilight", "1");
            crate::convars::apply_convar("gaia_zen", "0");
            "Scène Cinéma HDR10 + Ambilight activée"
        }
        "gaming" => {
            crate::convars::apply_convar("gaia_target_fps", "60");
            crate::convars::apply_convar("gaia_exposure", "1.08");
            crate::convars::apply_convar("gaia_crt", "0");
            crate::convars::apply_convar("gaia_zen", "0");
            "Scène Gaming 60 FPS activée"
        }
        "zen" => {
            crate::convars::apply_convar("gaia_zen", "1");
            crate::convars::apply_convar("gaia_music", "1");
            crate::convars::apply_convar("gaia_binaural", "1");
            crate::audio::set_ambient_rain(true);
            "Scène Zen (Fond pur + Pluie + Binaural) activée"
        }
        "night" => {
            crate::convars::apply_convar("gaia_drc", "1");
            crate::convars::apply_convar("gaia_exposure", "0.75");
            crate::convars::apply_convar("gaia_auto_night", "1");
            "Scène Nuit Douce (DRC + Luminosité réduite) activée"
        }
        "morning" => {
            crate::convars::apply_convar("gaia_zen", "0");
            crate::convars::apply_convar("gaia_drc", "0");
            crate::convars::apply_convar("gaia_exposure", "1.05");
            crate::audio::set_ambient_rain(false);
            "Scène Matin Clair activée"
        }
        _ => {
            crate::convars::apply_convar("gaia_zen", "0");
            crate::convars::apply_convar("gaia_crt", "0");
            crate::convars::apply_convar("gaia_mire", "0");
            crate::convars::apply_convar("gaia_exposure", "1.00");
            "Scène Standard restaurée"
        }
    }
}

/// Évalue les règles horaires/contextuelles (à appeler ~1×/seconde, 0 alloc).
pub fn tick_auto_rules_1hz(local_hour: f32, is_raining: bool) {
    if !is_auto_rules_enabled() {
        return;
    }
    // Nuit douce auto entre 22h30 et 06h00
    let night_window = local_hour >= 22.5 || local_hour < 6.0;
    crate::room_acoustics::DRC_NIGHT_ACTIVE.store(night_window, Ordering::Relaxed);
    if is_raining && !night_window {
        crate::audio::set_ambient_rain(true);
    }
}

/// Interprète une commande vocale / texte Gemini (ou tool-call) en actions GAIA locales.
pub fn exec_gemini_voice_command(raw: &str) -> String {
    let q = raw.trim().to_ascii_lowercase();
    let mut actions: Vec<&str> = Vec::new();
    if q.contains("cinéma") || q.contains("cinema") {
        actions.push(apply_scene_macro("cinema"));
    } else if q.contains("zen") || q.contains("méditation") || q.contains("meditation") {
        actions.push(apply_scene_macro("zen"));
    } else if q.contains("gaming") || q.contains("jeu") || q.contains("doom") {
        actions.push(apply_scene_macro("gaming"));
    } else if q.contains("nuit") || q.contains("dodo") || q.contains("sommeil") {
        actions.push(apply_scene_macro("night"));
    } else if q.contains("matin") {
        actions.push(apply_scene_macro("morning"));
    } else if q.contains("standard") || q.contains("normal") {
        actions.push(apply_scene_macro("standard"));
    }
    if q.contains("ambilight") {
        let on = !(q.contains("étein") || q.contains("etein") || q.contains("off") || q.contains("coupe"));
        actions.push(crate::convars::apply_convar("gaia_ambilight", if on { "1" } else { "0" }));
    }
    if q.contains("hdr") {
        let on = !(q.contains("off") || q.contains("désactiv") || q.contains("desactiv"));
        actions.push(crate::convars::apply_convar("gaia_hdr10", if on { "1" } else { "0" }));
    }
    if q.contains("crt") {
        let on = !(q.contains("off") || q.contains("coupe"));
        actions.push(crate::convars::apply_convar("gaia_crt", if on { "1" } else { "0" }));
    }
    if q.contains("mire") {
        let on = !(q.contains("off") || q.contains("coupe"));
        actions.push(crate::convars::apply_convar("gaia_mire", if on { "1" } else { "0" }));
    }
    if q.contains("hdmi 1") || q.contains("hdmi1") {
        crate::ipc_ram::send_abstract_ipc("HDMI:HDMI1");
        actions.push("HDMI 1 activé");
    } else if q.contains("hdmi 2") || q.contains("hdmi2") {
        crate::ipc_ram::send_abstract_ipc("HDMI:HDMI2");
        actions.push("HDMI 2 activé");
    } else if q.contains("hdmi 3") || q.contains("hdmi3") {
        crate::ipc_ram::send_abstract_ipc("HDMI:HDMI3");
        actions.push("HDMI 3 activé");
    }
    if actions.is_empty() {
        "Aucune action reconnue (essayez: cinéma, zen, gaming, nuit, ambilight, hdr, hdmi 1)".to_string()
    } else {
        actions.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_links_and_anti_loop() {
        let rules = parse_links("2=9,1,2,99\n# comment\n12=3,78\n");
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0], (2, vec![9, 1]));
        assert_eq!(rules[1], (12, vec![3, 78]));

        let mut st = crate::modules_90::Modules90State::default();
        set_links_enabled(true);
        let (name, _msg, cnt) = execute_with_links(&mut st, 12);
        assert!(!name.is_empty());
        assert_eq!(cnt, 2);

        let res = apply_scene_macro("cinema");
        assert!(res.contains("Cinéma"));
        let _ = apply_scene_macro("standard");
        crate::convars::apply_convar("gaia_hdr10", "0");
        crate::convars::apply_convar("gaia_ambilight", "0");
        crate::convars::apply_convar("gaia_eq", "0");

        let g = exec_gemini_voice_command("mets le mode cinéma et allume l'ambilight");
        assert!(g.contains("Cinéma"));
        assert!(g.contains("gaia_ambilight ON"));
        let _ = apply_scene_macro("standard");
        crate::convars::apply_convar("gaia_hdr10", "0");
        crate::convars::apply_convar("gaia_ambilight", "0");
    }
}

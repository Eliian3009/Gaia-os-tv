//! GAIA-TV OS — S4.3 Focus Prédictif (Markov 16×16) & S9.1 Moteur de Règles Locales
//! 0 allocation dynamique en boucle : matrice fixe 512 octets + règles statiques.


use std::sync::{Mutex, OnceLock};

const N_STATES: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct MarkovPredictor {
    counts: [[u16; N_STATES]; N_STATES],
    last_state: usize,
}

impl Default for MarkovPredictor {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkovPredictor {
    pub const fn new() -> Self {
        Self {
            counts: [[0; N_STATES]; N_STATES],
            last_state: 0,
        }
    }

    pub fn record_transition(&mut self, next_state: usize) {
        let to = next_state % N_STATES;
        let from = self.last_state % N_STATES;
        self.counts[from][to] = self.counts[from][to].saturating_add(1);
        self.last_state = to;
    }

    pub fn predict_next(&self, current_state: usize) -> Option<usize> {
        let row = &self.counts[current_state % N_STATES];
        let mut best_idx = 0usize;
        let mut best_val = 0u16;
        for (i, &c) in row.iter().enumerate() {
            if c > best_val {
                best_val = c;
                best_idx = i;
            }
        }
        if best_val > 0 { Some(best_idx) } else { None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RuleCondition {
    AfterHour(u8),
    TempAbove(f32),
    MediaPlaying(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleAction {
    EnableNightDrc,
    SetTargetFps30,
    SetTheme(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct LocalRule {
    pub cond: RuleCondition,
    pub action: RuleAction,
}

pub fn eval_rules(rules: &[LocalRule], hour: u8, temp_c: f32, media_playing: bool) -> Vec<RuleAction> {
    let mut out = Vec::new();
    for r in rules {
        let ok = match r.cond {
            RuleCondition::AfterHour(h) => hour >= h,
            RuleCondition::TempAbove(t) => temp_c >= t,
            RuleCondition::MediaPlaying(m) => media_playing == m,
        };
        if ok {
            out.push(r.action);
        }
    }
    out
}

pub const DEFAULT_LOCAL_RULES: [LocalRule; 2] = [
    LocalRule { cond: RuleCondition::AfterHour(22), action: RuleAction::EnableNightDrc },
    LocalRule { cond: RuleCondition::TempAbove(75.0), action: RuleAction::SetTargetFps30 },
];

const MAX_CUSTOM_RULES: usize = 16;
static CUSTOM_LOCAL_RULES: OnceLock<Mutex<Vec<LocalRule>>> = OnceLock::new();

fn custom_rules_lock() -> &'static Mutex<Vec<LocalRule>> {
    CUSTOM_LOCAL_RULES.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn all_local_rules() -> Vec<LocalRule> {
    let mut all = DEFAULT_LOCAL_RULES.to_vec();
    if let Ok(guard) = custom_rules_lock().lock() {
        all.extend(guard.iter().copied());
    }
    all
}

pub fn add_custom_rule(rule: LocalRule) -> usize {
    let len = {
        let Ok(mut guard) = custom_rules_lock().lock() else {
            return 0;
        };
        if guard.len() < MAX_CUSTOM_RULES {
            guard.push(rule);
        }
        guard.len()
    };
    #[cfg(not(test))]
    save_custom_rules_to_disk();
    len
}

pub fn clear_custom_rules() {
    if let Ok(mut guard) = custom_rules_lock().lock() {
        guard.clear();
    }
    #[cfg(not(test))]
    save_custom_rules_to_disk();
}

fn custom_rules_path() -> String {
    crate::paths::host_or_android_file("gaia_custom_rules.txt")
}

fn rule_to_spec_line(r: LocalRule) -> String {
    let (ck, cv) = match r.cond {
        RuleCondition::AfterHour(h) => ("after_hour".to_string(), h.to_string()),
        RuleCondition::TempAbove(t) => ("temp_above".to_string(), format!("{:.1}", t)),
        RuleCondition::MediaPlaying(b) => ("media_playing".to_string(), if b { "1" } else { "0" }.to_string()),
    };
    let act = match r.action {
        RuleAction::EnableNightDrc => "night_drc",
        RuleAction::SetTargetFps30 => "fps30",
        RuleAction::SetTheme("0") => "theme_fuji",
        RuleAction::SetTheme("1") => "theme_ddd",
        RuleAction::SetTheme("2") => "theme_ddd2",
        RuleAction::SetTheme(_) => "theme_ddd2",
    };
    format!("{}|{}|{}", ck, cv, act)
}

pub fn serialize_rules(rules: &[LocalRule]) -> String {
    let mut out = String::new();
    for (i, &r) in rules.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&rule_to_spec_line(r));
    }
    out
}

pub fn deserialize_rules(raw: &str) -> Vec<LocalRule> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let mut parts = t.split('|');
        if let (Some(c), Some(v), Some(a)) = (parts.next(), parts.next(), parts.next()) {
            if let Some(rule) = parse_rule_spec(c, v, a) {
                out.push(rule);
                if out.len() >= MAX_CUSTOM_RULES {
                    break;
                }
            }
        }
    }
    out
}

pub fn save_custom_rules_to_disk() {
    #[cfg(not(test))]
    if let Ok(guard) = custom_rules_lock().lock() {
        let data = serialize_rules(&guard);
        let _ = std::fs::write(custom_rules_path(), data);
    }
}

pub fn load_custom_rules_from_disk() {
    let Ok(raw) = std::fs::read_to_string(custom_rules_path()) else {
        return;
    };
    let loaded = deserialize_rules(&raw);
    if let Ok(mut guard) = custom_rules_lock().lock() {
        *guard = loaded;
    }
}

pub fn parse_rule_spec(cond_kind: &str, cond_val: &str, action_name: &str) -> Option<LocalRule> {
    let cond = match cond_kind.trim().to_ascii_lowercase().as_str() {
        "after_hour" => {
            let h = cond_val.trim().parse::<u8>().ok()?;
            if h > 23 {
                return None;
            }
            RuleCondition::AfterHour(h)
        }
        "temp_above" => {
            let t = cond_val.trim().parse::<f32>().ok()?;
            if !t.is_finite() || !(-20.0..=110.0).contains(&t) {
                return None;
            }
            RuleCondition::TempAbove(t)
        }
        "media_playing" => {
            let v = cond_val.trim().to_ascii_lowercase();
            let b = match v.as_str() {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => return None,
            };
            RuleCondition::MediaPlaying(b)
        }
        _ => return None,
    };
    let action = match action_name.trim().to_ascii_lowercase().as_str() {
        "night_drc" => RuleAction::EnableNightDrc,
        "fps30" => RuleAction::SetTargetFps30,
        "theme_fuji" | "theme0" => RuleAction::SetTheme("0"),
        "theme_ddd" | "theme1" => RuleAction::SetTheme("1"),
        "theme_ddd2" | "theme2" => RuleAction::SetTheme("2"),
        _ => return None,
    };
    Some(LocalRule { cond, action })
}

fn format_cond(c: RuleCondition) -> String {
    match c {
        RuleCondition::AfterHour(h) => format!("after_hour:{}", h),
        RuleCondition::TempAbove(t) => format!("temp_above:{:.1}", t),
        RuleCondition::MediaPlaying(b) => format!("media_playing:{}", b),
    }
}

fn format_action(a: RuleAction) -> &'static str {
    match a {
        RuleAction::EnableNightDrc => "EnableNightDrc",
        RuleAction::SetTargetFps30 => "SetTargetFps30",
        RuleAction::SetTheme("0") => "SetTheme(0)",
        RuleAction::SetTheme("1") => "SetTheme(1)",
        RuleAction::SetTheme("2") => "SetTheme(2)",
        RuleAction::SetTheme(_) => "SetTheme",
    }
}

pub fn rules_json() -> String {
    let mut out = String::from("[");
    for (i, r) in DEFAULT_LOCAL_RULES.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"default\":true,\"cond\":\"{}\",\"action\":\"{}\"}}",
            format_cond(r.cond),
            format_action(r.action)
        ));
    }
    if let Ok(guard) = custom_rules_lock().lock() {
        for r in guard.iter() {
            out.push(',');
            out.push_str(&format!(
                "{{\"default\":false,\"cond\":\"{}\",\"action\":\"{}\"}}",
                format_cond(r.cond),
                format_action(r.action)
            ));
        }
    }
    out.push(']');
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SceneContext {
    pub hour: u8,
    pub temp_c: f32,
    pub media_playing: bool,
    pub sun_below_horizon: bool,
    pub active_profile: u8,
    pub hdmi_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScenePredicate {
    AfterHour(u8),
    BeforeHour(u8),
    TempAbove(f32),
    MediaPlaying(bool),
    SunBelowHorizon(bool),
    ProfileIs(u8),
    HdmiActive(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainedAction {
    EnableNightDrc,
    SetTargetFps(u32),
    SetTheme(u8),
    SetProfile(u8),
    CapVolume(u8),
    TriggerWled(&'static str),
    TriggerRule(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct ChainedSceneRule {
    pub id: &'static str,
    pub all_predicates: &'static [ScenePredicate],
    pub actions: &'static [ChainedAction],
}

fn predicate_matches(p: ScenePredicate, ctx: SceneContext) -> bool {
    match p {
        ScenePredicate::AfterHour(h) => ctx.hour >= h,
        ScenePredicate::BeforeHour(h) => ctx.hour < h,
        ScenePredicate::TempAbove(t) => ctx.temp_c >= t,
        ScenePredicate::MediaPlaying(m) => ctx.media_playing == m,
        ScenePredicate::SunBelowHorizon(s) => ctx.sun_below_horizon == s,
        ScenePredicate::ProfileIs(id) => ctx.active_profile == id,
        ScenePredicate::HdmiActive(h) => ctx.hdmi_active == h,
    }
}

fn collect_rule_actions<'a>(
    rules: &'a [ChainedSceneRule],
    rule: &'a ChainedSceneRule,
    visited: &mut Vec<&'a str>,
    out: &mut Vec<ChainedAction>,
    steps: &mut usize,
    max_steps: usize,
) {
    if *steps >= max_steps || visited.contains(&rule.id) {
        return;
    }
    visited.push(rule.id);
    for &act in rule.actions {
        if *steps >= max_steps {
            break;
        }
        *steps += 1;
        match act {
            ChainedAction::TriggerRule(target_id) => {
                if let Some(target) = rules.iter().find(|r| r.id == target_id) {
                    collect_rule_actions(rules, target, visited, out, steps, max_steps);
                }
            }
            leaf => out.push(leaf),
        }
    }
}

/// Évalue un ensemble de scènes composées (ET logique) et résout les déclenchements chaînés
/// avec garde anti-boucle (`visited`) et plafond strict (`max_steps`, Lot 18.4).
pub fn eval_chained_rules_bounded(
    rules: &[ChainedSceneRule],
    ctx: SceneContext,
    max_steps: usize,
) -> Vec<ChainedAction> {
    let mut visited: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    let mut steps = 0usize;
    for rule in rules {
        if steps >= max_steps {
            break;
        }
        if rule.all_predicates.iter().all(|&p| predicate_matches(p, ctx)) {
            collect_rule_actions(rules, rule, &mut visited, &mut out, &mut steps, max_steps);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_and_scene_matches_only_when_all_predicates_hold() {
        static PREDS: [ScenePredicate; 3] = [
            ScenePredicate::SunBelowHorizon(true),
            ScenePredicate::HdmiActive(true),
            ScenePredicate::ProfileIs(0),
        ];
        static ACTS: [ChainedAction; 2] = [ChainedAction::SetTheme(2), ChainedAction::TriggerWled("cinema")];
        let rules = [ChainedSceneRule { id: "cinema_auto", all_predicates: &PREDS, actions: &ACTS }];

        let ok = SceneContext { sun_below_horizon: true, hdmi_active: true, active_profile: 0, ..Default::default() };
        assert_eq!(eval_chained_rules_bounded(&rules, ok, 16), vec![ChainedAction::SetTheme(2), ChainedAction::TriggerWled("cinema")]);

        let miss = SceneContext { sun_below_horizon: true, hdmi_active: false, active_profile: 0, ..Default::default() };
        assert!(eval_chained_rules_bounded(&rules, miss, 16).is_empty());
    }

    #[test]
    fn chained_scene_resolves_multi_hop_without_duplication() {
        static P_CINEMA: [ScenePredicate; 1] = [ScenePredicate::MediaPlaying(true)];
        static A_CINEMA: [ChainedAction; 2] = [ChainedAction::SetTheme(2), ChainedAction::TriggerRule("night_audio")];
        static A_AUDIO: [ChainedAction; 2] = [ChainedAction::EnableNightDrc, ChainedAction::CapVolume(55)];
        static P_NEVER: [ScenePredicate; 1] = [ScenePredicate::AfterHour(25)];
        let rules = [
            ChainedSceneRule { id: "cinema", all_predicates: &P_CINEMA, actions: &A_CINEMA },
            ChainedSceneRule { id: "night_audio", all_predicates: &P_NEVER, actions: &A_AUDIO },
        ];
        let ctx = SceneContext { media_playing: true, ..Default::default() };
        assert_eq!(
            eval_chained_rules_bounded(&rules, ctx, 16),
            vec![ChainedAction::SetTheme(2), ChainedAction::EnableNightDrc, ChainedAction::CapVolume(55)]
        );
    }

    #[test]
    fn cyclic_chained_rules_halt_safely_via_anti_loop_guard() {
        static P_ON: [ScenePredicate; 1] = [ScenePredicate::AfterHour(0)];
        static A_LOOP_A: [ChainedAction; 2] = [ChainedAction::SetTargetFps(30), ChainedAction::TriggerRule("loop_b")];
        static A_LOOP_B: [ChainedAction; 2] = [ChainedAction::EnableNightDrc, ChainedAction::TriggerRule("loop_a")];
        let rules = [
            ChainedSceneRule { id: "loop_a", all_predicates: &P_ON, actions: &A_LOOP_A },
            ChainedSceneRule { id: "loop_b", all_predicates: &P_ON, actions: &A_LOOP_B },
        ];
        let ctx = SceneContext { hour: 22, ..Default::default() };
        let res = eval_chained_rules_bounded(&rules, ctx, 16);
        assert_eq!(res, vec![ChainedAction::SetTargetFps(30), ChainedAction::EnableNightDrc]);
    }

    #[test]
    fn markov_learns_dominant_transition() {
        let mut mk = MarkovPredictor::new();
        mk.record_transition(2);
        mk.record_transition(5);
        mk.record_transition(2);
        mk.record_transition(5);
        mk.record_transition(2);
        mk.record_transition(1);
        assert_eq!(mk.predict_next(2), Some(5));
    }

    #[test]
    fn local_rules_trigger_on_hour_and_temp() {
        let actions = eval_rules(&DEFAULT_LOCAL_RULES, 23, 78.0, true);
        assert_eq!(actions, vec![RuleAction::EnableNightDrc, RuleAction::SetTargetFps30]);
    }

    #[test]
    fn custom_rules_parse_eval_and_clear() {
        clear_custom_rules();
        assert_eq!(all_local_rules().len(), 2);

        let r1 = parse_rule_spec("after_hour", "20", "theme_ddd2").expect("valid rule");
        assert_eq!(add_custom_rule(r1), 1);
        assert!(parse_rule_spec("after_hour", "25", "fps30").is_none());
        assert!(parse_rule_spec("unknown", "1", "fps30").is_none());

        let actions = eval_rules(&all_local_rules(), 21, 50.0, false);
        assert_eq!(actions, vec![RuleAction::SetTheme("2")]);

        let json = rules_json();
        assert!(json.contains("\"default\":true"));
        assert!(json.contains("\"default\":false"));
        assert!(json.contains("after_hour:20"));

        clear_custom_rules();
        assert_eq!(all_local_rules().len(), 2);
    }

    #[test]
    fn custom_rules_serialize_roundtrip() {
        let r1 = parse_rule_spec("after_hour", "21", "theme_ddd2").unwrap();
        let r2 = parse_rule_spec("temp_above", "72.5", "fps30").unwrap();
        let r3 = parse_rule_spec("media_playing", "1", "night_drc").unwrap();
        let raw = serialize_rules(&[r1, r2, r3]);
        let decoded = deserialize_rules(&raw);
        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded[0].action, RuleAction::SetTheme("2"));
        assert_eq!(decoded[1].action, RuleAction::SetTargetFps30);
        assert_eq!(decoded[2].action, RuleAction::EnableNightDrc);
    }
}

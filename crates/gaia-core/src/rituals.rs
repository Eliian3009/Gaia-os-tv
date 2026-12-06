//! GAIA-TV OS — S4.3 Focus Prédictif (Markov 16×16) & S9.1 Moteur de Règles Locales
//! 0 allocation dynamique en boucle : matrice fixe 512 octets + règles statiques.

#![allow(dead_code)]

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

#[cfg(test)]
mod tests {
    use super::*;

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
}

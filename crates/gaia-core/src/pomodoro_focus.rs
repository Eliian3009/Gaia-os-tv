//! GAIA-TV OS — Minuteur Pomodoro & Mode Focus (100% On-Device)
//! Timer Pomodoro intégré avec ambiance sonore adaptée :
//! - 25 min de travail → paysage sonore Focus (binaural beta ou pink noise)
//! - 5 min de pause → paysage sonore relaxation (binaural alpha + chime)
//! - Après 4 cycles : pause longue de 15 min
//!
//! Affichage discret en coin d'écran avec barre de progression.
//! Zéro allocation dynamique.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static POMODORO_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Secondes restantes * 10 (pour précision 0.1s)
static REMAINING_DECIS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomodoroPhase {
    /// Session de travail (25 min)
    Work,
    /// Pause courte (5 min)
    ShortBreak,
    /// Pause longue (15 min)
    LongBreak,
    /// Inactif
    Idle,
}

impl PomodoroPhase {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Work => "FOCUS · Travail",
            Self::ShortBreak => "PAUSE · Respiration",
            Self::LongBreak => "PAUSE LONGUE · Régénération",
            Self::Idle => "Pomodoro Prêt",
        }
    }

    pub const fn duration_secs(self) -> f32 {
        match self {
            Self::Work => 25.0 * 60.0,       // 25 minutes
            Self::ShortBreak => 5.0 * 60.0,   // 5 minutes
            Self::LongBreak => 15.0 * 60.0,   // 15 minutes
            Self::Idle => 0.0,
        }
    }

    pub const fn accent_rgb(self) -> [f32; 3] {
        match self {
            Self::Work => [0.95, 0.42, 0.24],      // Orange focus
            Self::ShortBreak => [0.22, 0.85, 0.62], // Vert relaxation
            Self::LongBreak => [0.32, 0.68, 0.98],  // Bleu sérénité
            Self::Idle => [0.5, 0.5, 0.5],
        }
    }
}

pub struct PomodoroState {
    pub phase: PomodoroPhase,
    pub remaining_secs: f32,
    /// Nombre de sessions de travail complétées dans le cycle courant (0..3)
    pub completed_work_sessions: u8,
    /// Total de sessions complétées depuis le démarrage
    pub total_sessions: u32,
    /// Total de minutes de travail effectif
    pub total_work_minutes: f32,
    /// Alerte de fin de phase à afficher
    pub pending_alert: bool,
    /// Progression de la phase courante (0.0 → 1.0)
    pub progress: f32,
}

impl Default for PomodoroState {
    fn default() -> Self {
        Self {
            phase: PomodoroPhase::Idle,
            remaining_secs: 0.0,
            completed_work_sessions: 0,
            total_sessions: 0,
            total_work_minutes: 0.0,
            pending_alert: false,
            progress: 0.0,
        }
    }
}

impl PomodoroState {
    /// Démarre une nouvelle session Pomodoro
    pub fn start(&mut self) {
        self.phase = PomodoroPhase::Work;
        self.remaining_secs = PomodoroPhase::Work.duration_secs();
        self.pending_alert = false;
        POMODORO_ACTIVE.store(true, Ordering::Relaxed);
    }

    /// Arrête le Pomodoro
    pub fn stop(&mut self) {
        self.phase = PomodoroPhase::Idle;
        self.remaining_secs = 0.0;
        self.pending_alert = false;
        POMODORO_ACTIVE.store(false, Ordering::Relaxed);
    }

    /// Met à jour le timer. Retourne `Some(message)` si une transition a lieu.
    pub fn tick(&mut self, dt: f32) -> Option<(&'static str, &'static str)> {
        if self.phase == PomodoroPhase::Idle {
            return None;
        }

        self.remaining_secs -= dt;
        let total = self.phase.duration_secs();
        self.progress = if total > 0.0 { 1.0 - (self.remaining_secs / total).clamp(0.0, 1.0) } else { 1.0 };

        // Mettre à jour l'atomique pour le HUD
        REMAINING_DECIS.store((self.remaining_secs.max(0.0) * 10.0) as u32, Ordering::Relaxed);

        if self.remaining_secs <= 0.0 {
            return Some(self.transition_to_next());
        }

        None
    }

    fn transition_to_next(&mut self) -> (&'static str, &'static str) {
        match self.phase {
            PomodoroPhase::Work => {
                self.completed_work_sessions += 1;
                self.total_sessions += 1;
                self.total_work_minutes += 25.0;

                if self.completed_work_sessions >= 4 {
                    // Pause longue après 4 sessions
                    self.phase = PomodoroPhase::LongBreak;
                    self.remaining_secs = PomodoroPhase::LongBreak.duration_secs();
                    self.completed_work_sessions = 0;
                    ("Pomodoro #4 terminé !", "Pause longue de 15 min")
                } else {
                    // Pause courte
                    self.phase = PomodoroPhase::ShortBreak;
                    self.remaining_secs = PomodoroPhase::ShortBreak.duration_secs();
                    ("Session terminée !", "Pause de 5 min")
                }
            }
            PomodoroPhase::ShortBreak | PomodoroPhase::LongBreak => {
                // Retour au travail
                self.phase = PomodoroPhase::Work;
                self.remaining_secs = PomodoroPhase::Work.duration_secs();
                ("Pause terminée !", "C'est reparti · 25 min")
            }
            PomodoroPhase::Idle => {
                ("", "")
            }
        }
    }

    /// Format "MM:SS" pour l'affichage HUD sans allocation
    pub fn time_display(&self) -> (u32, u32) {
        let secs = self.remaining_secs.max(0.0) as u32;
        (secs / 60, secs % 60)
    }

    /// Statistiques du jour
    pub fn stats_line(&self) -> (u32, f32) {
        (self.total_sessions, self.total_work_minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pomodoro_full_cycle() {
        let mut pomo = PomodoroState::default();
        assert_eq!(pomo.phase, PomodoroPhase::Idle);

        pomo.start();
        assert_eq!(pomo.phase, PomodoroPhase::Work);
        assert!((pomo.remaining_secs - 1500.0).abs() < 0.1);

        // Avancer de 25 minutes
        let result = pomo.tick(1500.1);
        assert!(result.is_some());
        assert_eq!(pomo.phase, PomodoroPhase::ShortBreak);
        assert_eq!(pomo.completed_work_sessions, 1);

        // Avancer 5 minutes de pause
        let result = pomo.tick(300.1);
        assert!(result.is_some());
        assert_eq!(pomo.phase, PomodoroPhase::Work);
    }

    #[test]
    fn test_long_break_after_4_sessions() {
        let mut pomo = PomodoroState::default();
        pomo.start();

        for _ in 0..3 {
            // Work → ShortBreak
            pomo.tick(1500.1);
            // ShortBreak → Work
            pomo.tick(300.1);
        }
        // 4ème session de travail → LongBreak
        let result = pomo.tick(1500.1);
        assert!(result.is_some());
        assert_eq!(pomo.phase, PomodoroPhase::LongBreak);
        assert_eq!(pomo.total_sessions, 4);
    }

    #[test]
    fn test_progress_monotonic() {
        let mut pomo = PomodoroState::default();
        pomo.start();

        let mut prev_progress = 0.0f32;
        for _ in 0..100 {
            pomo.tick(15.0); // 15 secondes
            assert!(pomo.progress >= prev_progress);
            prev_progress = pomo.progress;
        }
    }

    #[test]
    fn test_time_display() {
        let mut pomo = PomodoroState::default();
        pomo.start();
        let (m, s) = pomo.time_display();
        assert_eq!(m, 25);
        assert_eq!(s, 0);

        pomo.tick(90.0);
        let (m, s) = pomo.time_display();
        assert_eq!(m, 23);
        assert_eq!(s, 30);
    }
}

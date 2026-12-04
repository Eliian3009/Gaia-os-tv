//! GAIA-TV OS — Détection de Présence & Apprentissage des Habitudes (100% On-Device)
//! Analyse les patterns d'utilisation de la télécommande IR/BT pour :
//! - Détecter l'inactivité et activer le screensaver adaptatif
//! - Prédire les heures d'utilisation et pré-chauffer le shader cache
//! - Auto-dimmer si absence prolongée (> 10 min sans input)
//! - Profiler les routines : "Cinéma 20h", "Jeux 14h samedi", etc.
//!
//! Stockage local, zéro allocation dynamique dans la boucle de rendu.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};

/// Compteur atomique d'événements IR/BT reçus (incrémenté par le thread d'input)
pub static INPUT_EVENT_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Créneau horaire (24 tranches d'une heure)
#[derive(Clone, Copy, Debug)]
pub struct HourSlot {
    /// Nombre moyen d'appuis par session sur ce créneau
    pub avg_keypresses: f32,
    /// Nombre de jours où la TV a été utilisée à cette heure (0..255)
    pub active_days: u8,
    /// Module/vue le plus fréquent à cette heure (0 = Home, 1 = Globe, 2 = Jeux, etc.)
    pub dominant_activity: u8,
    /// Dernière mise à jour (jour julien local modulo 256)
    pub last_update_day: u8,
}

impl Default for HourSlot {
    fn default() -> Self {
        Self {
            avg_keypresses: 0.0,
            active_days: 0,
            dominant_activity: 0,
            last_update_day: 0,
        }
    }
}

/// État de présence et d'habitudes
pub struct PresenceState {
    /// Profil horaire sur 24 créneaux
    pub hourly_profile: [HourSlot; 24],
    /// Dernière frame avec un événement d'input
    pub last_input_frame: u64,
    /// Compteur d'events enregistré au dernier check
    pub last_event_count: u32,
    /// Niveau de présence estimé (0.0 = absent, 1.0 = actif)
    pub presence_level: f32,
    /// Secondes depuis le dernier input
    pub idle_seconds: f32,
    /// Mode auto-dim activé (absence > 10 min)
    pub auto_dim_active: bool,
    /// Screensaver activé (absence > 5 min)
    pub screensaver_active: bool,
    /// Heure courante pour le profilage
    pub current_hour: u8,
    /// Compteur de keypresses pour l'heure en cours
    pub current_hour_presses: u32,
    /// Jour local courant (pour la fenêtre glissante)
    pub current_day: u8,
}

impl Default for PresenceState {
    fn default() -> Self {
        Self {
            hourly_profile: [HourSlot::default(); 24],
            last_input_frame: 0,
            last_event_count: INPUT_EVENT_COUNTER.load(Ordering::Relaxed),
            presence_level: 1.0,
            idle_seconds: 0.0,
            auto_dim_active: false,
            screensaver_active: false,
            current_hour: 12,
            current_hour_presses: 0,
            current_day: 0,
        }
    }
}

/// Seuils d'inactivité
const SCREENSAVER_TIMEOUT_S: f32 = 300.0;  // 5 minutes
const AUTO_DIM_TIMEOUT_S: f32 = 600.0;     // 10 minutes
const DEEP_SLEEP_TIMEOUT_S: f32 = 1800.0;  // 30 minutes

/// Résultat de la mise à jour de présence
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenceTransition {
    /// Rien de nouveau
    None,
    /// L'utilisateur est de retour (wake from idle)
    UserReturned,
    /// Passage en screensaver
    EnteredScreensaver,
    /// Passage en auto-dim
    EnteredAutoDim,
    /// Suggestion de sommeil profond
    SuggestDeepSleep,
}

impl PresenceState {
    /// Appelé à chaque frame (~60 FPS) avec le compteur de frame et l'heure locale.
    /// dt en secondes.
    pub fn tick(&mut self, dt: f32, frame_counter: u64, hour: u8, day: u8) -> PresenceTransition {
        let current_events = INPUT_EVENT_COUNTER.load(Ordering::Relaxed);
        let new_events = current_events.wrapping_sub(self.last_event_count);
        self.last_event_count = current_events;

        // --- Détection d'activité ---
        if new_events > 0 {
            let was_idle = self.idle_seconds > SCREENSAVER_TIMEOUT_S;
            self.idle_seconds = 0.0;
            self.last_input_frame = frame_counter;
            self.presence_level = 1.0;
            self.current_hour_presses = self.current_hour_presses.saturating_add(new_events);

            if self.auto_dim_active || self.screensaver_active {
                self.auto_dim_active = false;
                self.screensaver_active = false;
                return PresenceTransition::UserReturned;
            }

            if was_idle {
                return PresenceTransition::UserReturned;
            }

            return PresenceTransition::None;
        }

        // --- Accumulation d'inactivité ---
        self.idle_seconds += dt;

        // Décroissance progressive de la présence
        self.presence_level = (1.0 - self.idle_seconds / AUTO_DIM_TIMEOUT_S).clamp(0.0, 1.0);

        // --- Transitions ---
        if self.idle_seconds >= DEEP_SLEEP_TIMEOUT_S && !self.auto_dim_active {
            self.auto_dim_active = true;
            return PresenceTransition::SuggestDeepSleep;
        }

        if self.idle_seconds >= AUTO_DIM_TIMEOUT_S && !self.auto_dim_active {
            self.auto_dim_active = true;
            return PresenceTransition::EnteredAutoDim;
        }

        if self.idle_seconds >= SCREENSAVER_TIMEOUT_S && !self.screensaver_active {
            self.screensaver_active = true;
            return PresenceTransition::EnteredScreensaver;
        }

        // --- Mise à jour du profil horaire ---
        if hour != self.current_hour || day != self.current_day {
            // Finaliser le créneau précédent
            let slot = &mut self.hourly_profile[self.current_hour as usize % 24];
            if self.current_hour_presses > 0 {
                // Moyenne mobile exponentielle (alpha = 0.2)
                slot.avg_keypresses = slot.avg_keypresses * 0.8 + self.current_hour_presses as f32 * 0.2;
                if slot.last_update_day != day {
                    slot.active_days = slot.active_days.saturating_add(1);
                    slot.last_update_day = day;
                }
            }
            self.current_hour = hour;
            self.current_hour_presses = 0;
            self.current_day = day;
        }

        PresenceTransition::None
    }

    /// Prédit si l'utilisateur sera actif à une heure donnée (probabilité 0.0..1.0)
    pub fn predict_activity(&self, hour: u8) -> f32 {
        let slot = &self.hourly_profile[hour as usize % 24];
        if slot.active_days == 0 { return 0.0; }
        // Simple ratio : jours actifs sur un maximum raisonnable de 30 jours
        (slot.active_days as f32 / 30.0).clamp(0.0, 1.0)
    }

    /// Retourne le créneau d'activité le plus probable pour les prochaines heures
    pub fn next_active_hour(&self, from_hour: u8) -> Option<(u8, f32)> {
        let mut best_hour = None;
        let mut best_prob = 0.3f32; // Seuil minimum

        for offset in 1..=12u8 {
            let h = (from_hour + offset) % 24;
            let prob = self.predict_activity(h);
            if prob > best_prob {
                best_prob = prob;
                best_hour = Some(h);
            }
        }

        best_hour.map(|h| (h, best_prob))
    }

    /// Facteur de dimming basé sur la présence (1.0 = plein, 0.3 = auto-dim)
    pub fn dim_factor(&self) -> f32 {
        if self.auto_dim_active { 0.3 }
        else if self.screensaver_active { 0.5 }
        else { self.presence_level.clamp(0.3, 1.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_presence_idle_transitions() {
        let mut state = PresenceState::default();
        INPUT_EVENT_COUNTER.store(0, Ordering::Relaxed);

        // Simuler 300s d'inactivité (~5min) → screensaver
        let dt = 1.0;
        let mut result = PresenceTransition::None;
        for frame in 0..301u64 {
            result = state.tick(dt, frame, 14, 1);
            if result != PresenceTransition::None { break; }
        }
        assert_eq!(result, PresenceTransition::EnteredScreensaver);
        assert!(state.screensaver_active);

        // Simuler un input → retour
        INPUT_EVENT_COUNTER.store(1, Ordering::Relaxed);
        let result = state.tick(dt, 302, 14, 1);
        assert_eq!(result, PresenceTransition::UserReturned);
        assert!(!state.screensaver_active);
    }

    #[test]
    fn test_dim_factor_coherence() {
        let mut state = PresenceState::default();
        assert!((state.dim_factor() - 1.0).abs() < 0.01, "Active should be 1.0");

        state.screensaver_active = true;
        assert!((state.dim_factor() - 0.5).abs() < 0.01, "Screensaver should be 0.5");

        state.auto_dim_active = true;
        assert!((state.dim_factor() - 0.3).abs() < 0.01, "Auto-dim should be 0.3");
    }

    #[test]
    fn test_hourly_profile_learning() {
        let mut state = PresenceState::default();
        state.current_hour = 20;
        state.current_day = 1;
        state.current_hour_presses = 50;

        // Transition d'heure → enregistre le profil (sans dépendre d'INPUT_EVENT_COUNTER global)
        let cur_cnt = INPUT_EVENT_COUNTER.load(Ordering::Relaxed);
        state.tick(0.016, cur_cnt as u64, 21, 1);

        assert!(state.hourly_profile[20].avg_keypresses > 0.0);
        assert_eq!(state.hourly_profile[20].active_days, 1);
    }
}

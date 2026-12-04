//! GAIA-TV OS — Gouverneur Thermique Adaptatif (100% On-Device)
//! Monitore la température SoC et ajuste dynamiquement la qualité de rendu :
//! - <55°C : mode Haute Qualité (60 FPS, 4 octaves FBM, aurores, ISS)
//! - 55-65°C : mode Équilibré (60 FPS, 3 octaves FBM, effets réduits)
//! - 65-72°C : mode Éco (30 FPS V-Sync double, shader simplifié)
//! - >72°C : mode Urgence (15 FPS, shader minimal, alerte toast)
//!   > Transition fluide par hystérésis ±2°C pour éviter l'oscillation.
//!   > Zéro allocation dynamique.

#![allow(dead_code)]

/// Niveau de qualité piloté par la température
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalTier {
    /// <55°C — Pleine qualité, tous les effets actifs
    HighQuality = 0,
    /// 55-65°C — Réduit les octaves FBM et les particules
    Balanced = 1,
    /// 65-72°C — Frame skip 2:1 (30 FPS), simplification shader
    EcoMode = 2,
    /// >72°C — Frame skip 4:1 (15 FPS), shader minimal + alerte
    Emergency = 3,
}

impl ThermalTier {
    pub const fn label(self) -> &'static str {
        match self {
            Self::HighQuality => "Haute Qualité (< 55°C)",
            Self::Balanced    => "Équilibré (55-65°C)",
            Self::EcoMode     => "Éco-Thermique (65-72°C)",
            Self::Emergency   => "Urgence Thermique (> 72°C)",
        }
    }

    pub const fn icon_char(self) -> char {
        match self {
            Self::HighQuality => 'H',
            Self::Balanced    => 'B',
            Self::EcoMode     => 'E',
            Self::Emergency   => '!',
        }
    }

    /// Nombre de frames à sauter entre chaque rendu réel
    pub const fn frame_skip(self) -> u32 {
        match self {
            Self::HighQuality => 0, // Chaque frame
            Self::Balanced    => 0, // Chaque frame mais effets réduits
            Self::EcoMode     => 1, // 1 frame sur 2
            Self::Emergency   => 3, // 1 frame sur 4
        }
    }

    /// Nombre d'octaves FBM pour les nuages du globe
    pub const fn fbm_octaves(self) -> u32 {
        match self {
            Self::HighQuality => 4,
            Self::Balanced    => 3,
            Self::EcoMode     => 2,
            Self::Emergency   => 1,
        }
    }

    /// Facteur de qualité passé au shader (0.0 = minimal, 1.0 = max)
    pub const fn quality_factor(self) -> f32 {
        match self {
            Self::HighQuality => 1.0,
            Self::Balanced    => 0.75,
            Self::EcoMode     => 0.45,
            Self::Emergency   => 0.2,
        }
    }

    /// Doit-on afficher une alerte toast ?
    pub const fn should_alert(self) -> bool {
        matches!(self, Self::Emergency)
    }
}

/// État persistant du gouverneur thermique
pub struct ThermalGovernor {
    /// Tier actuel
    pub current_tier: ThermalTier,
    /// Historique de température (fenêtre glissante 8 échantillons, ~16s à 120 frames/sample)
    pub temp_history: [f32; 8],
    pub history_idx: usize,
    /// Compteur de frames pour throttle du polling
    pub poll_counter: u64,
    /// Température moyenne lissée
    pub avg_temp: f32,
    /// Température pic sur la fenêtre
    pub peak_temp: f32,
    /// Nombre de transitions depuis le démarrage
    pub transition_count: u32,
    /// Dernière alerte émise (frame counter)
    pub last_alert_frame: u64,
    /// Hystérésis : nombre de samples consécutifs dans le nouveau tier avant transition
    pub hysteresis_count: u8,
    pub pending_tier: ThermalTier,
}

impl Default for ThermalGovernor {
    fn default() -> Self {
        Self {
            current_tier: ThermalTier::HighQuality,
            temp_history: [42.0; 8],
            history_idx: 0,
            poll_counter: 0,
            avg_temp: 42.0,
            peak_temp: 42.0,
            transition_count: 0,
            last_alert_frame: 0,
            hysteresis_count: 0,
            pending_tier: ThermalTier::HighQuality,
        }
    }
}

impl ThermalGovernor {
    /// Hystérésis : marge en °C pour redescendre d'un tier
    const HYSTERESIS_MARGIN: f32 = 2.0;
    /// Nombre d'échantillons consécutifs requis pour confirmer une transition
    const CONFIRM_SAMPLES: u8 = 3;

    /// Met à jour le gouverneur. Appelé toutes les ~2 secondes (120 frames à 60 FPS).
    /// Retourne `Some((ancien_tier, nouveau_tier))` si une transition a eu lieu.
    pub fn update(&mut self, raw_temp_c: f32, frame_counter: u64) -> Option<(ThermalTier, ThermalTier)> {
        self.poll_counter = frame_counter;

        // Mise à jour de l'historique circulaire
        self.temp_history[self.history_idx] = raw_temp_c;
        self.history_idx = (self.history_idx + 1) % 8;

        // Calcul moyenne et pic
        let mut sum = 0.0f32;
        let mut peak = 0.0f32;
        for &t in &self.temp_history {
            sum += t;
            if t > peak { peak = t; }
        }
        self.avg_temp = sum / 8.0;
        self.peak_temp = peak;

        // Détermination du tier candidat basé sur la moyenne
        let candidate = self.compute_candidate_tier(self.avg_temp);

        if candidate != self.current_tier {
            if candidate == self.pending_tier {
                self.hysteresis_count += 1;
            } else {
                self.pending_tier = candidate;
                self.hysteresis_count = 1;
            }

            if self.hysteresis_count >= Self::CONFIRM_SAMPLES {
                let old = self.current_tier;
                self.current_tier = candidate;
                self.transition_count += 1;
                self.hysteresis_count = 0;
                return Some((old, self.current_tier));
            }
        } else {
            self.hysteresis_count = 0;
            self.pending_tier = self.current_tier;
        }

        None
    }

    fn compute_candidate_tier(&self, temp: f32) -> ThermalTier {
        let hyst = Self::HYSTERESIS_MARGIN;
        match self.current_tier {
            ThermalTier::HighQuality => {
                if temp >= 55.0 { ThermalTier::Balanced }
                else { ThermalTier::HighQuality }
            }
            ThermalTier::Balanced => {
                if temp >= 65.0 { ThermalTier::EcoMode }
                else if temp < 55.0 - hyst { ThermalTier::HighQuality }
                else { ThermalTier::Balanced }
            }
            ThermalTier::EcoMode => {
                if temp >= 72.0 { ThermalTier::Emergency }
                else if temp < 65.0 - hyst { ThermalTier::Balanced }
                else { ThermalTier::EcoMode }
            }
            ThermalTier::Emergency => {
                if temp < 72.0 - hyst { ThermalTier::EcoMode }
                else { ThermalTier::Emergency }
            }
        }
    }

    /// Retourne true si cette frame doit être rendue (false = frame skip)
    #[inline]
    pub fn should_render_frame(&self, frame_counter: u64) -> bool {
        let skip = self.current_tier.frame_skip();
        if skip == 0 { return true; }
        frame_counter.is_multiple_of(skip as u64 + 1)
    }

    /// Génère une ligne de statut compacte pour le HUD (0-alloc, StackBuf)
    pub fn status_line(&self) -> (&'static str, f32, f32) {
        (self.current_tier.label(), self.avg_temp, self.peak_temp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thermal_tiers_and_hysteresis() {
        let mut gov = ThermalGovernor::default();
        assert_eq!(gov.current_tier, ThermalTier::HighQuality);

        // Montée progressive → Balanced (fenêtre 8 échantillons + 3 confirmations)
        for i in 0..10u64 {
            gov.update(58.0, i * 120);
        }
        assert_eq!(gov.current_tier, ThermalTier::Balanced);

        // Montée vers EcoMode
        for i in 10..20u64 {
            gov.update(68.0, i * 120);
        }
        assert_eq!(gov.current_tier, ThermalTier::EcoMode);

        // Redescente avec hystérésis (doit être < 63°C, pas juste < 65°C)
        for i in 20..30u64 {
            gov.update(64.0, i * 120);
        }
        assert_eq!(gov.current_tier, ThermalTier::EcoMode, "Hysteresis should prevent transition at 64°C");

        // Vraie redescente
        for i in 30..40u64 {
            gov.update(60.0, i * 120);
        }
        assert_eq!(gov.current_tier, ThermalTier::Balanced);
    }

    #[test]
    fn test_frame_skip() {
        let gov_hq = ThermalGovernor { current_tier: ThermalTier::HighQuality, ..Default::default() };
        assert!(gov_hq.should_render_frame(0));
        assert!(gov_hq.should_render_frame(1));

        let gov_eco = ThermalGovernor { current_tier: ThermalTier::EcoMode, ..Default::default() };
        assert!(gov_eco.should_render_frame(0));
        assert!(!gov_eco.should_render_frame(1));
        assert!(gov_eco.should_render_frame(2));

        let gov_em = ThermalGovernor { current_tier: ThermalTier::Emergency, ..Default::default() };
        assert!(gov_em.should_render_frame(0));
        assert!(!gov_em.should_render_frame(1));
        assert!(!gov_em.should_render_frame(2));
        assert!(!gov_em.should_render_frame(3));
        assert!(gov_em.should_render_frame(4));
    }

    #[test]
    fn test_quality_factors_monotonic() {
        let tiers = [ThermalTier::HighQuality, ThermalTier::Balanced, ThermalTier::EcoMode, ThermalTier::Emergency];
        for w in tiers.windows(2) {
            assert!(w[0].quality_factor() > w[1].quality_factor());
            assert!(w[0].fbm_octaves() >= w[1].fbm_octaves());
        }
    }
}

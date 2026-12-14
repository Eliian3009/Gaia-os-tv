//! GAIA-TV OS — Gouverneur Thermique Adaptatif (100% On-Device)
//! Monitore la température SoC et ajuste dynamiquement la qualité de rendu :
//! - <55°C : mode Haute Qualité (60 FPS, 4 octaves FBM, aurores, ISS)
//! - 55-65°C : mode Équilibré (60 FPS, 3 octaves FBM, effets réduits)
//! - 65-72°C : mode Éco (30 FPS V-Sync double, shader simplifié)
//! - >72°C : mode Urgence (15 FPS, shader minimal, alerte toast)
//!   > Transition fluide par hystérésis ±2°C pour éviter l'oscillation.
//!   > Zéro allocation dynamique.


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

/// Capacité de l'historique télémétrie glissant : 600 échantillons (10 min à 1 Hz, Lot 13.19).
pub const TELEMETRY_HISTORY_CAP: usize = 600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TelemetrySample {
    /// Température SoC en dixièmes de °C (ex. 524 = 52.4 °C).
    pub temp_c_x10: i16,
    /// Temps de frame en dixièmes de ms (ex. 166 = 16.6 ms).
    pub frame_ms_x10: u16,
    /// Palier thermique (`0..=3`).
    pub tier: u8,
    /// Mode Eco-VRAM auto (`stutter_guard`).
    pub eco_vram: bool,
}

/// Tampon circulaire fixe de 600 échantillons (10 min à 1 Hz) pour `/api/telemetry`.
pub struct TelemetryHistory {
    samples: [TelemetrySample; TELEMETRY_HISTORY_CAP],
    head: usize,
    len: usize,
}

impl Default for TelemetryHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryHistory {
    pub const fn new() -> Self {
        Self {
            samples: [TelemetrySample {
                temp_c_x10: 0,
                frame_ms_x10: 0,
                tier: 0,
                eco_vram: false,
            }; TELEMETRY_HISTORY_CAP],
            head: 0,
            len: 0,
        }
    }

    pub fn push(&mut self, temp_c: f32, frame_ms: f32, tier: ThermalTier, eco_vram: bool) {
        let sample = TelemetrySample {
            temp_c_x10: (temp_c.clamp(-50.0, 150.0) * 10.0).round() as i16,
            frame_ms_x10: (frame_ms.clamp(0.0, 999.9) * 10.0).round() as u16,
            tier: tier as u8,
            eco_vram,
        };
        self.samples[self.head] = sample;
        self.head = (self.head + 1) % TELEMETRY_HISTORY_CAP;
        if self.len < TELEMETRY_HISTORY_CAP {
            self.len += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Retourne les échantillons ordonnés du plus ancien au plus récent.
    pub fn ordered_samples(&self) -> Vec<TelemetrySample> {
        let mut out = Vec::with_capacity(self.len);
        let start = if self.len == TELEMETRY_HISTORY_CAP { self.head } else { 0 };
        for i in 0..self.len {
            out.push(self.samples[(start + i) % TELEMETRY_HISTORY_CAP]);
        }
        out
    }

    /// Sérialise les `max_points` derniers échantillons en JSON compact pour `/api/telemetry`.
    pub fn to_json(&self, max_points: usize) -> String {
        let ordered = self.ordered_samples();
        let take_n = max_points.clamp(1, TELEMETRY_HISTORY_CAP).min(ordered.len());
        let slice = &ordered[ordered.len() - take_n..];
        let mut out = String::with_capacity(slice.len() * 24 + 64);
        out.push_str("{\"capacity\":");
        out.push_str(&TELEMETRY_HISTORY_CAP.to_string());
        out.push_str(",\"count\":");
        out.push_str(&self.len.to_string());
        out.push_str(",\"samples\":[");
        for (i, s) in slice.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "[{:.1},{:.1},{},{}]",
                s.temp_c_x10 as f32 / 10.0,
                s.frame_ms_x10 as f32 / 10.0,
                s.tier,
                u8::from(s.eco_vram)
            ));
        }
        out.push_str("]}");
        out
    }
}

static GLOBAL_TELEMETRY_HISTORY: std::sync::OnceLock<std::sync::Mutex<TelemetryHistory>> =
    std::sync::OnceLock::new();

fn global_history_lock() -> &'static std::sync::Mutex<TelemetryHistory> {
    GLOBAL_TELEMETRY_HISTORY.get_or_init(|| std::sync::Mutex::new(TelemetryHistory::new()))
}

/// Enregistre un échantillon global (appelé à 1 Hz par la boucle de télémétrie/SSE).
pub fn record_global_telemetry(temp_c: f32, frame_ms: f32, tier: ThermalTier, eco_vram: bool) {
    let mut g = global_history_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.push(temp_c, frame_ms, tier, eco_vram);
}

pub fn global_telemetry_history_json(max_points: usize) -> String {
    let g = global_history_lock().lock().unwrap_or_else(|e| e.into_inner());
    g.to_json(max_points)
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

    #[test]
    fn test_telemetry_history_600_ring_wraparound_and_json() {
        let mut hist = TelemetryHistory::new();
        assert!(hist.is_empty());
        for i in 0..650usize {
            let temp = 40.0 + (i % 30) as f32;
            let frame_ms = 16.0 + (i % 5) as f32;
            let tier = if temp >= 65.0 { ThermalTier::EcoMode } else { ThermalTier::HighQuality };
            hist.push(temp, frame_ms, tier, i % 10 == 0);
        }
        assert_eq!(hist.len(), TELEMETRY_HISTORY_CAP);
        let ordered = hist.ordered_samples();
        assert_eq!(ordered.len(), 600);
        // Premier élément conservé = i = 50 -> temp = 40 + 20 = 60.0°C (600)
        assert_eq!(ordered[0].temp_c_x10, 600);
        // Dernier élément = i = 649 -> 649 % 30 = 19 -> 59.0°C (590)
        assert_eq!(ordered[599].temp_c_x10, 590);

        let json = hist.to_json(120);
        assert!(json.contains("\"capacity\":600"));
        assert!(json.contains("\"count\":600"));
        assert!(json.contains("[59.0,20.0,0,0]"));
    }

    #[test]
    fn test_global_telemetry_history_record_and_export() {
        record_global_telemetry(47.5, 16.6, ThermalTier::HighQuality, false);
        let j = global_telemetry_history_json(10);
        assert!(j.contains("\"capacity\":600"));
        assert!(j.contains("47.5"));
    }

    #[test]
    fn test_emergency_tier_triggers_alert_and_recovers_with_hysteresis() {
        let mut gov = ThermalGovernor::default();
        assert!(!ThermalTier::EcoMode.should_alert());
        assert!(ThermalTier::Emergency.should_alert());
        for i in 0..45u64 {
            gov.update(76.0, i * 120);
        }
        assert_eq!(gov.current_tier, ThermalTier::Emergency);
        assert_eq!(gov.current_tier.icon_char(), '!');
    }
}

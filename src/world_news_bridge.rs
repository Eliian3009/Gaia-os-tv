//! Pont unifié 0-allocation : Physique (CriticalSpring) + Globe/Mappemonde + 45 Nouvelles (6 Continents)

use crate::chalkboard_news::{ChalkboardScreensaverState, ContinentId, CHALK_NEWS_45};

#[derive(Clone, Copy)]
pub struct ContinentGeoPin {
    pub id: ContinentId,
    pub lat_deg: f32,
    pub lon_deg: f32,
    pub beacon_rgb: [f32; 3],
}

/// Coordonnées GPS des 6 continents alignées sur ContinentId (0..5)
pub const CONTINENT_PINS: [ContinentGeoPin; 6] = [
    ContinentGeoPin { id: ContinentId::Africa,     lat_deg:   2.0, lon_deg:   20.0, beacon_rgb: [0.95, 0.65, 0.20] },
    ContinentGeoPin { id: ContinentId::Asia,       lat_deg:  34.0, lon_deg:  100.0, beacon_rgb: [0.95, 0.35, 0.30] },
    ContinentGeoPin { id: ContinentId::Europe,     lat_deg:  49.0, lon_deg:   15.0, beacon_rgb: [0.35, 0.75, 0.98] },
    ContinentGeoPin { id: ContinentId::Americas,   lat_deg:  18.0, lon_deg:  -82.0, beacon_rgb: [0.30, 0.90, 0.55] },
    ContinentGeoPin { id: ContinentId::Oceania,    lat_deg: -24.0, lon_deg:  135.0, beacon_rgb: [0.85, 0.45, 0.95] },
    ContinentGeoPin { id: ContinentId::Antarctica, lat_deg: -80.0, lon_deg:    0.0, beacon_rgb: [0.75, 0.92, 1.00] },
];

/// Ressort à amortissement critique (Critically Damped Spring) indépendant du framerate
#[derive(Clone, Copy, Default)]
pub struct CriticalSpring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl CriticalSpring {
    #[inline]
    pub fn step(&mut self, stiffness: f32, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let omega = stiffness;
        let x = self.value - self.target;
        let exp = (-omega * dt).exp();
        let temp = (self.velocity + omega * x) * dt;
        self.velocity = (self.velocity - omega * temp) * exp;
        self.value = self.target + (x + temp) * exp;
    }
}

pub struct WorldNewsBridge {
    pub cam_lat: CriticalSpring,
    pub cam_lon: CriticalSpring,
    pub map_morph: CriticalSpring,   // 0.0 = Globe 3D, 1.0 = Mappemonde plate
    pub shockwave_t: f32,            // Onde radiale (0.0 -> 1.0) sur le continent ciblé
    pub active_continent: ContinentId,
    pub last_news_idx: usize,
}

impl Default for WorldNewsBridge {
    fn default() -> Self {
        Self {
            cam_lat: CriticalSpring { value: 46.81, velocity: 0.0, target: 46.81 }, // Québec par défaut
            cam_lon: CriticalSpring { value: -71.21, velocity: 0.0, target: -71.21 },
            map_morph: CriticalSpring { value: 0.0, velocity: 0.0, target: 0.0 },
            shockwave_t: 1.0,
            active_continent: ContinentId::Americas,
            last_news_idx: usize::MAX,
        }
    }
}

impl WorldNewsBridge {
    /// Bascule avec transition physique fluide entre Globe 3D et Mappemonde interactive
    pub fn toggle_flat_map(&mut self) {
        self.map_morph.target = if self.map_morph.target < 0.5 { 1.0 } else { 0.0 };
    }

    /// Synchronise la caméra du Globe/Mappemonde avec la nouvelle sélectionnée
    pub fn sync_from_news(&mut self, chalk: &ChalkboardScreensaverState, dt: f32) {
        if chalk.selected_index != self.last_news_idx {
            self.last_news_idx = chalk.selected_index;
            let item = chalk.current_item();
            let pin = CONTINENT_PINS[item.continent as usize];
            self.active_continent = item.continent;
            self.cam_lat.target = pin.lat_deg;
            self.cam_lon.target = pin.lon_deg;
            self.shockwave_t = 0.0; // Déclenche l'onde de choc sur le continent
        }

        self.cam_lat.step(7.5, dt);
        self.cam_lon.step(7.5, dt);
        self.map_morph.step(6.0, dt);

        if self.shockwave_t < 1.0 {
            self.shockwave_t = (self.shockwave_t + dt * 1.4).min(1.0);
        }
    }

    /// Sélection inverse : quand l'utilisateur tourne le Globe/Mappemonde au stick,
    /// filtre automatiquement CHALK_NEWS_45 sur le continent sous le viseur GPS.
    pub fn pick_continent_from_gps(&mut self, lat_deg: f32, lon_deg: f32, chalk: &mut ChalkboardScreensaverState) {
        let mut best_c = 0usize;
        let mut best_d2 = f32::MAX;
        for (i, pin) in CONTINENT_PINS.iter().enumerate() {
            let dlat = lat_deg - pin.lat_deg;
            let dlon = (lon_deg - pin.lon_deg).rem_euclid(360.0);
            let dlon = if dlon > 180.0 { dlon - 360.0 } else { dlon };
            let d2 = dlat * dlat + dlon * dlon;
            if d2 < best_d2 {
                best_d2 = d2;
                best_c = i;
            }
        }

        let target_continent = CONTINENT_PINS[best_c].id;
        if target_continent != self.active_continent {
            self.active_continent = target_continent;
            if let Some((idx, _)) = CHALK_NEWS_45.iter().enumerate().find(|(_, n)| n.continent == target_continent) {
                chalk.selected_index = idx;
                self.last_news_idx = idx;
                self.shockwave_t = 0.0;
            }
        }
    }
}

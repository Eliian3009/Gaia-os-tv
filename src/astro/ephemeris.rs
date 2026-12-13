//! GAIA-TV OS — Éphémérides Astronomiques J2000 Pures (`src/astro/ephemeris.rs`, Lot 10.8)
//! Calculs képlériens Soleil, Lune, ISS et 7 planètes sans aucune dépendance OpenGL.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::{SystemTime, UNIX_EPOCH};

/// Taille exacte d'une texture 1024x512 en ETC2 RGB8 (256 * 128 blocs * 8 octets = 256 Ko)
pub const EARTH_ETC2_BYTES: usize = 262_144;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolarViewMode {
    /// Vue rapprochée : Terre, frontières, repères GPS et Lune en orbite
    EarthAndMoon,
    /// Vue élargie : Soleil, Terre/Lune et planètes du Système Solaire
    SolarSystem,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityPreset {
    /// Préserve le fill-rate sur dalle 4K (3 octaves FBM, étoiles légères)
    Fluid,
    /// Active les détails supplémentaires (4 octaves FBM, anneaux planétaires, grille fine)
    Detailed,
}

#[derive(Clone, Copy, Debug)]
pub struct CountryInfo {
    pub id: u8,
    pub name: &'static str,
    pub capital: &'static str,
    pub continent: &'static str,
    pub lat_deg: f32,
    pub lon_deg: f32,
    pub utc_offset_hours: i8,
}

impl CountryInfo {
    #[inline]
    pub const fn short_capital(&self) -> &'static str {
        match self.id {
            1 => "Québec",
            2 => "Washington",
            3 => "Mexico",
            4 => "Brasilia",
            5 => "Buenos Aires",
            6 => "Paris",
            7 => "Londres",
            8 => "Berlin",
            9 => "Madrid",
            10 => "Rome",
            11 => "Oslo",
            12 => "Rabat",
            13 => "Le Caire",
            14 => "Abuja",
            15 => "Pretoria",
            16 => "Riyad",
            17 => "New Delhi",
            18 => "Pékin",
            19 => "Tokyo",
            20 => "Séoul",
            21 => "Jakarta",
            22 => "Canberra",
            23 => "Wellington",
            _ => "Reykjavik",
        }
    }
}

/// Catalogue statique 0-alloc de pays et repères géographiques (avec Québec en index 0)
pub const COUNTRIES: [CountryInfo; 24] = [
    CountryInfo { id: 1,  name: "CANADA (QUÉBEC)",   capital: "Québec / Ottawa",   continent: "Amérique du Nord", lat_deg:  46.8139, lon_deg:  -71.2080, utc_offset_hours: -5 },
    CountryInfo { id: 2,  name: "ÉTATS-UNIS",        capital: "Washington D.C.",   continent: "Amérique du Nord", lat_deg:  38.9072, lon_deg:  -77.0369, utc_offset_hours: -5 },
    CountryInfo { id: 3,  name: "MEXIQUE",           capital: "Mexico",            continent: "Amérique du Nord", lat_deg:  19.4326, lon_deg:  -99.1332, utc_offset_hours: -6 },
    CountryInfo { id: 4,  name: "BRÉSIL",            capital: "Brasilia",          continent: "Amérique du Sud",  lat_deg: -15.7975, lon_deg:  -47.8919, utc_offset_hours: -3 },
    CountryInfo { id: 5,  name: "ARGENTINE",         capital: "Buenos Aires",      continent: "Amérique du Sud",  lat_deg: -34.6037, lon_deg:  -58.3816, utc_offset_hours: -3 },
    CountryInfo { id: 6,  name: "FRANCE",            capital: "Paris",             continent: "Europe",           lat_deg:  48.8566, lon_deg:    2.3522, utc_offset_hours:  1 },
    CountryInfo { id: 7,  name: "ROYAUME-UNI",       capital: "Londres",           continent: "Europe",           lat_deg:  51.5074, lon_deg:   -0.1278, utc_offset_hours:  0 },
    CountryInfo { id: 8,  name: "ALLEMAGNE",         capital: "Berlin",            continent: "Europe",           lat_deg:  52.5200, lon_deg:   13.4050, utc_offset_hours:  1 },
    CountryInfo { id: 9,  name: "ESPAGNE",           capital: "Madrid",            continent: "Europe",           lat_deg:  40.4168, lon_deg:   -3.7038, utc_offset_hours:  1 },
    CountryInfo { id: 10, name: "ITALIE",            capital: "Rome",              continent: "Europe",           lat_deg:  41.9028, lon_deg:   12.4964, utc_offset_hours:  1 },
    CountryInfo { id: 11, name: "NORVÈGE",           capital: "Oslo",              continent: "Europe",           lat_deg:  59.9139, lon_deg:   10.7522, utc_offset_hours:  1 },
    CountryInfo { id: 12, name: "MAROC",             capital: "Rabat",             continent: "Afrique",          lat_deg:  34.0209, lon_deg:   -6.8416, utc_offset_hours:  1 },
    CountryInfo { id: 13, name: "ÉGYPTE",            capital: "Le Caire",          continent: "Afrique",          lat_deg:  30.0444, lon_deg:   31.2357, utc_offset_hours:  2 },
    CountryInfo { id: 14, name: "NIGERIA",           capital: "Abuja",             continent: "Afrique",          lat_deg:   9.0765, lon_deg:    7.3986, utc_offset_hours:  1 },
    CountryInfo { id: 15, name: "AFRIQUE DU SUD",    capital: "Pretoria",          continent: "Afrique",          lat_deg: -25.7479, lon_deg:   28.2293, utc_offset_hours:  2 },
    CountryInfo { id: 16, name: "ARABIE SAOUDITE",   capital: "Riyad",             continent: "Asie",             lat_deg:  24.7136, lon_deg:   46.6753, utc_offset_hours:  3 },
    CountryInfo { id: 17, name: "INDE",              capital: "New Delhi",         continent: "Asie",             lat_deg:  28.6139, lon_deg:   77.2090, utc_offset_hours:  5 },
    CountryInfo { id: 18, name: "CHINE",             capital: "Pékin",             continent: "Asie",             lat_deg:  39.9042, lon_deg:  116.4074, utc_offset_hours:  8 },
    CountryInfo { id: 19, name: "JAPON",             capital: "Tokyo",             continent: "Asie",             lat_deg:  35.6762, lon_deg:  139.6503, utc_offset_hours:  9 },
    CountryInfo { id: 20, name: "CORÉE DU SUD",      capital: "Séoul",             continent: "Asie",             lat_deg:  37.5665, lon_deg:  126.978, utc_offset_hours:  9 },
    CountryInfo { id: 21, name: "INDONÉSIE",         capital: "Jakarta",           continent: "Asie",             lat_deg:  -6.2088, lon_deg:  106.8456, utc_offset_hours:  7 },
    CountryInfo { id: 22, name: "AUSTRALIE",         capital: "Canberra",          continent: "Océanie",          lat_deg: -35.2809, lon_deg:  149.13, utc_offset_hours: 10 },
    CountryInfo { id: 23, name: "NOUVELLE-ZÉLANDE",  capital: "Wellington",        continent: "Océanie",          lat_deg: -41.2865, lon_deg:  174.7762, utc_offset_hours: 12 },
    CountryInfo { id: 24, name: "ISLANDE",           capital: "Reykjavik",         continent: "Europe",           lat_deg:  64.1466, lon_deg:  -21.9426, utc_offset_hours:  0 },
];

/// Calcule la position orbitale 3D de l'ISS (inclinaison 51.64°, période 92.68 min)
#[inline]
pub fn compute_iss_unit_dir(days_since_j2000: f64) -> [f32; 3] {
    let orbital_rev = (days_since_j2000 * 1440.0 / 92.68) * core::f64::consts::TAU;
    let raan = (days_since_j2000 * -5.06f64.to_radians()) % core::f64::consts::TAU;
    let inc = 51.64f64.to_radians();

    let x_orb = orbital_rev.cos();
    let y_orb = orbital_rev.sin();

    let x = x_orb * raan.cos() - y_orb * inc.cos() * raan.sin();
    let z = x_orb * raan.sin() + y_orb * inc.cos() * raan.cos();
    let y = y_orb * inc.sin();
    [x as f32, y as f32, z as f32]
}

#[derive(Clone, Copy, Debug)]
pub struct PlanetEphemeris {
    pub name: &'static str,
    pub dist_au: f32,
    pub alt_quebec_deg: f32,
    pub az_quebec_deg: f32,
    pub visible_above_horizon: bool,
}

#[inline]
pub fn iss_altitude_quebec_deg(iss_dir: [f32; 3]) -> f32 {
    let city = crate::city_config::get();
    let lat = city.lat.to_radians();
    let lon = city.lon.to_radians();
    let q = [lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin()];
    // Rayon orbital ISS ~1.064 R_T
    let dx = iss_dir[0] * 1.064 - q[0];
    let dy = iss_dir[1] * 1.064 - q[1];
    let dz = iss_dir[2] * 1.064 - q[2];
    let d_len = (dx * dx + dy * dy + dz * dz).sqrt().max(0.001);
    let dot = (dx * q[0] + dy * q[1] + dz * q[2]) / d_len;
    dot.clamp(-1.0, 1.0).asin().to_degrees()
}

/// Prédit le prochain passage ISS > 10° au-dessus de Québec dans les prochaines 24h: (minutes, élévation_max)
pub fn predict_next_iss_pass_quebec(d_j2000: f64) -> (u32, f32) {
    let city = crate::city_config::get();
    let lat = (city.lat as f64).to_radians();
    let lon_deg = city.lon as f64;
    let mut in_pass = false;
    let mut pass_start = 0u32;
    let mut max_el = -90.0f32;
    for min in 0..1440u32 {
        let d = d_j2000 + (min as f64) / 1440.0;
        let dir = compute_iss_unit_dir(d);
        let lst = (280.46061837 + 360.98564736629 * d + lon_deg).rem_euclid(360.0).to_radians();
        let q = [(lat.cos() * lst.cos()) as f32, lat.sin() as f32, (lat.cos() * lst.sin()) as f32];
        let dx = dir[0] * 1.064 - q[0];
        let dy = dir[1] * 1.064 - q[1];
        let dz = dir[2] * 1.064 - q[2];
        let d_len = (dx * dx + dy * dy + dz * dz).sqrt().max(0.001);
        let el = ((dx * q[0] + dy * q[1] + dz * q[2]) / d_len).clamp(-1.0, 1.0).asin().to_degrees();
        if el >= 10.0 {
            if !in_pass {
                in_pass = true;
                pass_start = min;
                max_el = el;
            } else if el > max_el {
                max_el = el;
            }
        } else if in_pass {
            return (pass_start, max_el);
        }
    }
    if in_pass { (pass_start, max_el) } else { (0, 0.0) }
}

/// Éphémérides képlériennes J2000 réelles des 7 planètes + altitude/azimut à Québec (46.81°N, 71.21°O)
pub fn compute_planets_quebec(d_j2000: f64, utc_hours: f64) -> [PlanetEphemeris; 7] {
    type OrbitalElems<'a> = (&'a str, f64, f64, f64, f64, f64, f64, f64);
    // (nom, a_UA, e, i_deg, Omega_deg, w_bar_deg, L0_deg, n_deg_per_day)
    const ELEMS: [OrbitalElems<'static>; 8] = [
        ("Terre",   1.00000, 0.01671, 0.000,   0.00, 102.937, 100.464, 0.985609),
        ("Mercure", 0.38710, 0.20563, 7.005,  48.33,  77.456, 252.251, 4.092339),
        ("Vénus",   0.72333, 0.00677, 3.395,  76.68, 131.533, 181.980, 1.602130),
        ("Mars",    1.52368, 0.09340, 1.850,  49.56, 336.041, 355.453, 0.524033),
        ("Jupiter", 5.20260, 0.04849, 1.303, 100.46,  14.331,  34.404, 0.083091),
        ("Saturne", 9.55491, 0.05551, 2.489, 113.67,  93.057,  50.077, 0.033459),
        ("Uranus", 19.21845, 0.04630, 0.773,  74.01, 173.005, 314.055, 0.011728),
        ("Neptune",30.11039, 0.00899, 1.770, 131.78,  48.124, 304.349, 0.005981),
    ];

    let helio = |idx: usize| -> [f64; 3] {
        let (_, a, e, inc_d, om_d, wb_d, l0_d, n_d) = ELEMS[idx];
        let m = ((l0_d + n_d * d_j2000 - wb_d).rem_euclid(360.0)).to_radians();
        let mut ea = m + e * m.sin();
        for _ in 0..3 {
            ea -= (ea - e * ea.sin() - m) / (1.0 - e * ea.cos());
        }
        let xv = a * (ea.cos() - e);
        let yv = a * ((1.0 - e * e).sqrt() * ea.sin());
        let v = yv.atan2(xv);
        let r = (xv * xv + yv * yv).sqrt();
        let om = om_d.to_radians();
        let w = (wb_d - om_d).to_radians();
        let inc = inc_d.to_radians();
        let u = v + w;
        [
            r * (om.cos() * u.cos() - om.sin() * u.sin() * inc.cos()),
            r * (om.sin() * u.cos() + om.cos() * u.sin() * inc.cos()),
            r * (u.sin() * inc.sin()),
        ]
    };

    let earth = helio(0);
    let obliq = 23.439f64.to_radians();
    let city = crate::city_config::get();
    let q_lat = (city.lat as f64).to_radians();
    let gmst_deg = (280.46061837 + 360.98564736629 * d_j2000 + utc_hours * 0.0).rem_euclid(360.0);
    let lst = (gmst_deg + (city.lon as f64)).rem_euclid(360.0).to_radians();

    let mut out = [PlanetEphemeris {
        name: "",
        dist_au: 1.0,
        alt_quebec_deg: 0.0,
        az_quebec_deg: 0.0,
        visible_above_horizon: false,
    }; 7];

    for p in 0..7 {
        let pos = helio(p + 1);
        let gx = pos[0] - earth[0];
        let gy = pos[1] - earth[1];
        let gz = pos[2] - earth[2];
        let dist = (gx * gx + gy * gy + gz * gz).sqrt().max(0.001);

        // Écliptique -> Équatorial (RA, Dec)
        let xeq = gx;
        let yeq = gy * obliq.cos() - gz * obliq.sin();
        let zeq = gy * obliq.sin() + gz * obliq.cos();
        let ra = yeq.atan2(xeq);
        let dec = (zeq / dist).clamp(-1.0, 1.0).asin();
        let ha = lst - ra;

        let sin_alt = (q_lat.sin() * dec.sin() + q_lat.cos() * dec.cos() * ha.cos()).clamp(-1.0, 1.0);
        let alt = sin_alt.asin();
        let cos_az = ((dec.sin() - q_lat.sin() * sin_alt) / (q_lat.cos() * alt.cos().max(1e-5))).clamp(-1.0, 1.0);
        let mut az_deg = cos_az.acos().to_degrees();
        if ha.sin() > 0.0 {
            az_deg = 360.0 - az_deg;
        }
        let alt_deg = alt.to_degrees() as f32;
        out[p] = PlanetEphemeris {
            name: ELEMS[p + 1].0,
            dist_au: dist as f32,
            alt_quebec_deg: alt_deg,
            az_quebec_deg: az_deg as f32,
            visible_above_horizon: alt_deg > 5.0,
        };
    }
    out
}

/// Positions 3D héliocentriques compressées pour le raymarcher Système Solaire (0=Mercure..7=Neptune, Terre=2)
pub fn compute_solar_system_3d(d_j2000: f64) -> [[f32; 4]; 8] {
    // (L0_deg, n_deg_per_day, orbit_scene_r, planet_radius, incl_rad)
    const ORBITS: [(f64, f64, f32, f32, f32); 8] = [
        (252.251, 4.092339, 1.15, 0.08, 0.12), // Mercure
        (181.980, 1.602130, 1.65, 0.13, 0.06), // Vénus
        (100.464, 0.985609, 2.25, 0.15, 0.00), // Terre
        (355.453, 0.524033, 2.90, 0.11, 0.03), // Mars
        ( 34.404, 0.083091, 3.85, 0.34, 0.02), // Jupiter
        ( 50.077, 0.033459, 4.95, 0.28, 0.04), // Saturne
        (314.055, 0.011728, 5.95, 0.20, 0.01), // Uranus
        (304.349, 0.005981, 6.80, 0.19, 0.03), // Neptune
    ];
    let mut res = [[0.0f32; 4]; 8];
    for (i, &(l0, n, r, rad, inc)) in ORBITS.iter().enumerate() {
        let ang = ((l0 + n * d_j2000).rem_euclid(360.0)).to_radians() as f32;
        res[i] = [ang.cos() * r, ang.sin() * inc * r, ang.sin() * r, rad];
    }
    res
}

pub fn quebec_sky_json() -> String {
    let state = SolarGlobeState::default();
    let ephem = state.compute_ephemeris();
    let unix_secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(1_763_830_000.0);
    let h_utc = (unix_secs % 86_400.0) / 3600.0;
    let planets = compute_planets_quebec(ephem.days_since_j2000, h_utc);
    let iss_alt = iss_altitude_quebec_deg(ephem.iss_dir);
    let (iss_next_min, iss_next_elev) = predict_next_iss_pass_quebec(ephem.days_since_j2000);
    let mut plist = String::with_capacity(512);
    for (i, p) in planets.iter().enumerate() {
        if i > 0 { plist.push(','); }
        plist.push_str(&format!(
            "{{\"name\":\"{}\",\"dist_au\":{:.2},\"alt\":{:.1},\"az\":{:.0},\"visible\":{}}}",
            p.name, p.dist_au, p.alt_quebec_deg, p.az_quebec_deg, p.visible_above_horizon
        ));
    }
    format!(
        "{{\"sun_elev_qc\":{:.1},\"moon_pct\":{:.0},\"iss_alt_qc\":{:.1},\"iss_next_min\":{},\"iss_next_elev\":{:.0},\"planets\":[{}]}}",
        ephem.quebec_solar_elev_deg,
        ephem.moon_illumination * 100.0,
        iss_alt,
        iss_next_min,
        iss_next_elev,
        plist
    )
}

#[derive(Clone, Copy, Debug)]
pub struct EphemerisSnapshot {
    /// Direction unitaire vers le Soleil dans le repère de scène
    pub sun_dir: [f32; 3],
    /// Position relative de la Lune autour de la Terre (en rayons terrestres)
    pub moon_pos: [f32; 3],
    /// Direction unitaire orbitale de l'ISS
    pub iss_dir: [f32; 3],
    /// Jours écoulés depuis J2000.0
    pub days_since_j2000: f64,
    /// Élévation solaire locale approximative à Québec (degrés)
    pub quebec_solar_elev_deg: f32,
    /// Fraction éclairée estimée de la Lune [0.0 .. 1.0]
    pub moon_illumination: f32,
}

pub struct SolarGlobeState {
    pub active: bool,
    pub mode: SolarViewMode,
    pub quality: QualityPreset,
    /// Orientation angulaire de la caméra / du globe (radians)
    pub yaw: f32,
    pub pitch: f32,
    pub target_yaw: f32,
    pub target_pitch: f32,
    /// Distance radiale au centre de la Terre [1.32 .. 11.5]
    pub cam_dist: f32,
    pub target_cam_dist: f32,
    /// Facteur d'accélération temporelle (1.0 = temps réel)
    pub time_scale: f32,
    pub sim_days_offset: f64,
    /// Coordonnées GPS pointées sous le viseur central (degrés)
    pub cursor_lat_deg: f32,
    pub cursor_lon_deg: f32,
    /// Pays détecté à proximité du viseur (None si en pleine mer / loin d'un repère)
    pub hovered_country: Option<usize>,
    pub selected_country_idx: usize,
    pub auto_rotate: bool,
    pub show_borders_and_grid: bool,
    pub focus_iss: bool,
    pub map_morph: f32,
    pub beacon_lat_rad: f32,
    pub beacon_lon_rad: f32,
    pub shockwave_t: f32,
    pub beacon_color: [f32; 3],
    pub night_dim: f32,
    pub prev_gps_rad: [f32; 2],
    pub arc_progress: f32,
    pub idle_time: f32,
}

impl Default for SolarGlobeState {
    fn default() -> Self {
        let city = crate::city_config::get();
        let q = &COUNTRIES[0];
        let init_yaw = FRAC_PI_2 - city.lon.to_radians();
        let init_pitch = city.lat.to_radians().clamp(-1.25, 1.25);
        Self {
            active: false,
            mode: SolarViewMode::EarthAndMoon,
            quality: QualityPreset::Fluid,
            yaw: init_yaw,
            pitch: init_pitch,
            target_yaw: init_yaw,
            target_pitch: init_pitch,
            cam_dist: 2.35,
            target_cam_dist: 2.35,
            time_scale: 1.0,
            sim_days_offset: 0.0,
            cursor_lat_deg: q.lat_deg,
            cursor_lon_deg: q.lon_deg,
            hovered_country: Some(0),
            selected_country_idx: 0,
            auto_rotate: true,
            show_borders_and_grid: true,
            focus_iss: false,
            map_morph: 0.0,
            beacon_lat_rad: 18.0f32.to_radians(),
            beacon_lon_rad: (-82.0f32).to_radians(),
            shockwave_t: 1.0,
            beacon_color: [0.30, 0.90, 0.55],
            night_dim: 1.0,
            prev_gps_rad: [city.lat.to_radians(), city.lon.to_radians()],
            arc_progress: 1.0,
            idle_time: 0.0,
        }
    }
}

impl SolarGlobeState {
    /// Applique un déplacement angulaire (stick analogique / D-Pad) et/ou un zoom (LT/RT / molette)
    pub fn apply_input(&mut self, dx: f32, dy: f32, zoom_delta: f32, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let rot_speed = (self.cam_dist * 0.62).clamp(0.42, 2.1);
        self.target_yaw -= dx * rot_speed * dt;
        self.target_pitch = (self.target_pitch + dy * rot_speed * dt).clamp(-1.35, 1.35);

        if zoom_delta.abs() > 1e-4 {
            self.target_cam_dist =
                (self.target_cam_dist * (1.0 - zoom_delta * dt * 1.85)).clamp(1.32, 11.5);
        }

        if dx.abs() > 0.05 || dy.abs() > 0.05 || zoom_delta.abs() > 0.05 {
            self.auto_rotate = false;
            self.idle_time = 0.0;
        }
    }

    /// Alias rétrocompatible pour les bindings d'entrée
    #[inline(always)]
    pub fn apply_stick_or_dpad(&mut self, dx: f32, dy: f32, zoom_delta: f32, dt: f32) {
        self.apply_input(dx, dy, zoom_delta, dt);
    }

    /// Sélectionne le pays précédent (-1) ou suivant (+1) et centre la vue dessus
    pub fn step_country(&mut self, delta: i32) {
        let len = COUNTRIES.len() as i32;
        let next = (self.selected_country_idx as i32 + delta).rem_euclid(len) as usize;
        self.focus_country(next);
    }

    /// Alias rétrocompatible pour les gâchettes LB / RB
    #[inline(always)]
    pub fn cycle_country(&mut self, delta: i32) {
        self.step_country(delta);
    }

    /// Centre la caméra sur un pays précis du catalogue
    pub fn focus_country(&mut self, idx: usize) {
        let safe_idx = idx % COUNTRIES.len();
        let old = &COUNTRIES[self.selected_country_idx % COUNTRIES.len()];
        self.prev_gps_rad = [old.lat_deg.to_radians(), old.lon_deg.to_radians()];
        self.arc_progress = 0.0;
        self.selected_country_idx = safe_idx;
        let c = &COUNTRIES[safe_idx];
        self.beacon_lat_rad = c.lat_deg.to_radians();
        self.beacon_lon_rad = c.lon_deg.to_radians();
        self.beacon_color = [0.35, 0.85, 1.0];
        self.shockwave_t = 0.0;
        self.target_yaw = FRAC_PI_2 - c.lon_deg.to_radians();
        self.target_pitch = c.lat_deg.to_radians().clamp(-1.28, 1.28);
        self.target_cam_dist = 2.25;
        self.mode = SolarViewMode::EarthAndMoon;
        self.auto_rotate = false;
        self.idle_time = 0.0;
    }

    /// Ajuste la vitesse temporelle (1.0 = réel, jusqu'à 5000.0 jours/s en simulation)
    pub fn adjust_time_scale(&mut self, factor: f32) {
        self.time_scale = (self.time_scale * factor).clamp(1.0, 5000.0);
    }

    /// Met à jour l'amortissement de la caméra, le mode de vue et la détection GPS sous le viseur
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.idle_time += dt;

        if self.shockwave_t < 1.0 {
            self.shockwave_t = (self.shockwave_t + dt * 1.2).min(1.0);
        }
        if self.arc_progress < 1.0 {
            self.arc_progress = (self.arc_progress + dt * 0.85).min(1.0);
        }

        // Reprise automatique de la rotation libre et douce après 2.5 secondes d'inactivité
        if self.idle_time > 2.5 && !self.focus_iss {
            self.auto_rotate = true;
        }

        if self.focus_iss {
            let ephem = self.compute_ephemeris();
            let iss = ephem.iss_dir;
            let iss_lat = iss[1].asin();
            let iss_lon = iss[2].atan2(iss[0]);
            self.target_yaw = FRAC_PI_2 - iss_lon;
            self.target_pitch = iss_lat.clamp(-1.25, 1.25);
            self.target_cam_dist = 2.15;
            self.mode = SolarViewMode::EarthAndMoon;
            let alpha = 1.0 - (-8.0 * dt).exp();
            let mut diff = (self.target_yaw - self.yaw).rem_euclid(TAU);
            if diff > std::f32::consts::PI { diff -= TAU; }
            self.yaw = (self.yaw + diff * alpha).rem_euclid(TAU);
        } else if self.auto_rotate {
            // Rotation majestueuse, stable et ultra-fluide à 60 FPS
            let spin_rate = 0.055;
            self.yaw = (self.yaw + spin_rate * dt).rem_euclid(TAU);
            self.target_yaw = self.yaw;
        } else {
            // Convergence fluide par le chemin angulaire le plus court (sans retournement de sphère)
            let alpha = 1.0 - (-7.0 * dt).exp();
            let mut diff = (self.target_yaw - self.yaw).rem_euclid(TAU);
            if diff > std::f32::consts::PI { diff -= TAU; }
            self.yaw = (self.yaw + diff * alpha).rem_euclid(TAU);
        }

        let alpha = 1.0 - (-7.0 * dt).exp();
        self.pitch += (self.target_pitch - self.pitch) * alpha;
        self.cam_dist += (self.target_cam_dist - self.cam_dist) * alpha;

        self.mode = if self.cam_dist >= 4.55 {
            SolarViewMode::SolarSystem
        } else {
            SolarViewMode::EarthAndMoon
        };

        if self.time_scale > 1.01 {
            self.sim_days_offset += (dt as f64) * (self.time_scale as f64) / 86_400.0;
        }

        // Longitude et latitude sous le réticule central
        let lon_rad = FRAC_PI_2 - self.yaw;
        let mut lon_deg = lon_rad.to_degrees() % 360.0;
        if lon_deg > 180.0 {
            lon_deg -= 360.0;
        } else if lon_deg < -180.0 {
            lon_deg += 360.0;
        }
        let lat_deg = self.pitch.to_degrees().clamp(-90.0, 90.0);
        self.cursor_lat_deg = lat_deg;
        self.cursor_lon_deg = lon_deg;

        // Recherche du repère/pays le plus proche (distance angulaire < ~13.5°)
        let lat1 = lat_deg.to_radians();
        let lon1 = lon_deg.to_radians();
        let mut best_idx: Option<usize> = None;
        let mut best_angle = 0.235f32;

        for (i, c) in COUNTRIES.iter().enumerate() {
            let lat2 = c.lat_deg.to_radians();
            let lon2 = c.lon_deg.to_radians();
            let cos_d = (lat1.sin() * lat2.sin() + lat1.cos() * lat2.cos() * (lon1 - lon2).cos())
                .clamp(-1.0, 1.0);
            let ang = cos_d.acos();
            if ang < best_angle {
                best_angle = ang;
                best_idx = Some(i);
            }
        }

        self.hovered_country = best_idx;
        if let Some(idx) = best_idx {
            self.selected_country_idx = idx;
        }
    }

    /// Calcule les positions astronomiques réelles à l'instant système courant.
    pub fn compute_ephemeris(&self) -> EphemerisSnapshot {
        let unix_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(1_763_830_000.0);
        self.compute_ephemeris_at_unix(unix_secs)
    }

    /// Calcule les éphémérides J2000 déterministes à un timestamp Unix donné (0 appel OpenGL).
    pub fn compute_ephemeris_at_unix(&self, unix_secs: f64) -> EphemerisSnapshot {

        let d_j2000 = (unix_secs - 946_728_000.0) / 86_400.0 + self.sim_days_offset;

        // Anomalie moyenne et longitude écliptique apparente du Soleil
        let g = ((357.529 + 0.98560028 * d_j2000) % 360.0).to_radians();
        let q = (280.459 + 0.98564736 * d_j2000) % 360.0;
        let l_sun = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
        let obliq = 23.439f64.to_radians();

        // Heure UTC décimale et rotation journalière de la Terre (24h)
        let h_utc = (unix_secs % 86_400.0) / 3600.0 + self.sim_days_offset * 24.0;
        let lon_sun = ((12.0 - h_utc) * 15.0).to_radians();
        let sin_delta = (obliq.sin() * l_sun.sin()).clamp(-1.0, 1.0);
        let cos_delta = (1.0 - sin_delta * sin_delta).max(0.0).sqrt();

        // Direction réelle du Soleil dans le repère ECEF terrestre
        let sun_dir = [
            (cos_delta * lon_sun.cos()) as f32,
            sin_delta as f32,
            (cos_delta * lon_sun.sin()) as f32,
        ];

        // Orbite lunaire elliptique réelle via Équation de Kepler (M = E - e·sin(E), 2 itérations Newton-Raphson)
        let m_anom = ((d_j2000 / 27.321661) * (TAU as f64)).rem_euclid(TAU as f64);
        let e_moon = 0.0549f64;
        let mut ecc_anom = m_anom + e_moon * m_anom.sin();
        for _ in 0..2 {
            let f_val = ecc_anom - e_moon * ecc_anom.sin() - m_anom;
            let f_prime = 1.0 - e_moon * ecc_anom.cos();
            ecc_anom -= f_val / f_prime;
        }
        let true_anom = 2.0 * (((1.0 + e_moon) / (1.0 - e_moon)).sqrt() * (ecc_anom * 0.5).tan()).atan();
        let moon_dist = (18.50 * (1.0 - e_moon * ecc_anom.cos())) as f32;
        let moon_angle = true_anom as f32;
        let moon_inc = 5.14f32.to_radians();
        let moon_pos = [
            moon_angle.cos() * moon_dist,
            moon_angle.sin() * moon_inc.sin() * moon_dist,
            moon_angle.sin() * moon_inc.cos() * moon_dist,
        ];

        // Élévation solaire sur la ville active (city_config)
        let city_s = crate::city_config::get();
        let q_lat = (city_s.lat as f64).to_radians();
        let decl = sin_delta.asin();
        let solar_time_h = (h_utc + ((city_s.lon as f64) / 15.0)).rem_euclid(24.0);
        let hour_angle = ((solar_time_h - 12.0) * 15.0).to_radians();
        let sin_elev = (q_lat.sin() * decl.sin() + q_lat.cos() * decl.cos() * hour_angle.cos())
            .clamp(-1.0, 1.0);
        let quebec_solar_elev_deg = sin_elev.asin().to_degrees() as f32;

        // Illumination de la Lune
        let sun_v = [sun_dir[0] as f64, sun_dir[1] as f64, sun_dir[2] as f64];
        let moon_dir = [
            (moon_pos[0] / moon_dist) as f64,
            (moon_pos[1] / moon_dist) as f64,
            (moon_pos[2] / moon_dist) as f64,
        ];
        let dot_sm = (sun_v[0] * moon_dir[0] + sun_v[1] * moon_dir[1] + sun_v[2] * moon_dir[2])
            .clamp(-1.0, 1.0);
        let moon_illumination = ((1.0 - dot_sm) * 0.5).clamp(0.0, 1.0) as f32;

        let iss_dir = compute_iss_unit_dir(d_j2000);

        EphemerisSnapshot {
            sun_dir,
            moon_pos,
            iss_dir,
            days_since_j2000: d_j2000,
            quebec_solar_elev_deg,
            moon_illumination,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SolarHudBannerBuf {
    top_buf: [u8; 96],
    top_len: usize,
    sub_buf: [u8; 96],
    sub_len: usize,
    last_country_idx: usize,
    last_mode: SolarViewMode,
    last_lat_centi: i32,
    last_lon_centi: i32,
    last_elev_tenths: i32,
    last_focus_iss: bool,
}

impl Default for SolarHudBannerBuf {
    fn default() -> Self {
        Self::new()
    }
}

impl SolarHudBannerBuf {
    pub const fn new() -> Self {
        Self {
            top_buf: [0u8; 96],
            top_len: 0,
            sub_buf: [0u8; 96],
            sub_len: 0,
            last_country_idx: usize::MAX,
            last_mode: SolarViewMode::EarthAndMoon,
            last_lat_centi: i32::MIN,
            last_lon_centi: i32::MIN,
            last_elev_tenths: i32::MIN,
            last_focus_iss: false,
        }
    }

    #[inline]
    fn push_str(dst: &mut [u8; 96], len: &mut usize, s: &str) {
        let b = s.as_bytes();
        let avail = dst.len().saturating_sub(*len);
        let n = b.len().min(avail);
        dst[*len..*len + n].copy_from_slice(&b[..n]);
        *len += n;
    }

    #[inline]
    fn push_signed_fixed2(dst: &mut [u8; 96], len: &mut usize, val_centi: i32) {
        if val_centi < 0 {
            Self::push_str(dst, len, "-");
        } else {
            Self::push_str(dst, len, "+");
        }
        let abs_v = val_centi.unsigned_abs();
        let whole = abs_v / 100;
        let frac = abs_v % 100;
        let mut tmp = [0u8; 8];
        let mut i = 0;
        let mut w = whole;
        if w == 0 {
            tmp[i] = b'0';
            i += 1;
        } else {
            while w > 0 && i < 6 {
                tmp[i] = b'0' + (w % 10) as u8;
                w /= 10;
                i += 1;
            }
        }
        while i > 0 {
            i -= 1;
            Self::push_str(dst, len, core::str::from_utf8(&tmp[i..i + 1]).unwrap_or("0"));
        }
        let d1 = (b'0' + (frac / 10) as u8) as char;
        let d2 = (b'0' + (frac % 10) as u8) as char;
        let mut dec = [0u8; 3];
        dec[0] = b'.';
        dec[1] = d1 as u8;
        dec[2] = d2 as u8;
        Self::push_str(dst, len, core::str::from_utf8(&dec).unwrap_or(".00"));
    }

    #[inline]
    fn push_signed_fixed1(dst: &mut [u8; 96], len: &mut usize, val_tenths: i32) {
        if val_tenths < 0 {
            Self::push_str(dst, len, "-");
        } else {
            Self::push_str(dst, len, "+");
        }
        let abs_v = val_tenths.unsigned_abs();
        let whole = abs_v / 10;
        let frac = abs_v % 10;
        let mut tmp = [0u8; 6];
        let mut i = 0;
        let mut w = whole;
        if w == 0 {
            tmp[i] = b'0';
            i += 1;
        } else {
            while w > 0 && i < 4 {
                tmp[i] = b'0' + (w % 10) as u8;
                w /= 10;
                i += 1;
            }
        }
        while i > 0 {
            i -= 1;
            Self::push_str(dst, len, core::str::from_utf8(&tmp[i..i + 1]).unwrap_or("0"));
        }
        let dec = [b'.', b'0' + (frac % 10) as u8];
        Self::push_str(dst, len, core::str::from_utf8(&dec).unwrap_or(".0"));
    }

    /// Synchronise les lignes HUD uniquement si les valeurs quantifiées ont changé (0 alloc)
    pub fn sync(&mut self, state: &SolarGlobeState, ephem: &EphemerisSnapshot) {
        let idx = state.selected_country_idx % COUNTRIES.len();
        let lat_centi = (state.cursor_lat_deg * 100.0).round() as i32;
        let lon_centi = (state.cursor_lon_deg * 100.0).round() as i32;
        let elev_tenths = (ephem.quebec_solar_elev_deg * 10.0).round() as i32;

        if idx == self.last_country_idx
            && state.mode == self.last_mode
            && state.focus_iss == self.last_focus_iss
            && lat_centi == self.last_lat_centi
            && lon_centi == self.last_lon_centi
            && elev_tenths == self.last_elev_tenths
            && self.top_len > 0
        {
            return;
        }

        self.last_country_idx = idx;
        self.last_mode = state.mode;
        self.last_focus_iss = state.focus_iss;
        self.last_lat_centi = lat_centi;
        self.last_lon_centi = lon_centi;
        self.last_elev_tenths = elev_tenths;

        self.top_len = 0;
        if state.focus_iss {
            Self::push_str(&mut self.top_buf, &mut self.top_len, "STATION SPATIALE ISS · 420 km | GPS ");
            Self::push_signed_fixed2(&mut self.top_buf, &mut self.top_len, lat_centi);
            Self::push_str(&mut self.top_buf, &mut self.top_len, ", ");
            Self::push_signed_fixed2(&mut self.top_buf, &mut self.top_len, lon_centi);
        } else {
            let country = &COUNTRIES[idx];
            Self::push_str(&mut self.top_buf, &mut self.top_len, country.name);
            Self::push_str(&mut self.top_buf, &mut self.top_len, " · ");
            Self::push_str(&mut self.top_buf, &mut self.top_len, country.capital);
            Self::push_str(&mut self.top_buf, &mut self.top_len, " | GPS ");
            Self::push_signed_fixed2(&mut self.top_buf, &mut self.top_len, lat_centi);
            Self::push_str(&mut self.top_buf, &mut self.top_len, ", ");
            Self::push_signed_fixed2(&mut self.top_buf, &mut self.top_len, lon_centi);
        }

        self.sub_len = 0;
        let mode_label = match state.mode {
            SolarViewMode::EarthAndMoon => "TERRE & LUNE",
            SolarViewMode::SolarSystem => "SYSTEME SOLAIRE",
        };
        Self::push_str(&mut self.sub_buf, &mut self.sub_len, mode_label);
        let city_n = crate::city_config::get();
        Self::push_str(&mut self.sub_buf, &mut self.sub_len, " | SOLEIL ");
        Self::push_str(&mut self.sub_buf, &mut self.sub_len, city_n.name());
        Self::push_str(&mut self.sub_buf, &mut self.sub_len, " ");
        Self::push_signed_fixed1(&mut self.sub_buf, &mut self.sub_len, elev_tenths);
        Self::push_str(&mut self.sub_buf, &mut self.sub_len, " DEG");
    }

    #[inline]
    pub fn top_line(&self) -> &str {
        core::str::from_utf8(&self.top_buf[..self.top_len]).unwrap_or("")
    }

    #[inline]
    pub fn sub_line(&self) -> &str {
        core::str::from_utf8(&self.sub_buf[..self.sub_len]).unwrap_or("")
    }
}

pub struct SolarStackBuf<const N: usize> {
    pub buf: [u8; N],
    pub len: usize,
}

impl<const N: usize> SolarStackBuf<N> {
    pub fn new() -> Self {
        Self { buf: [0u8; N], len: 0 }
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> Default for SolarStackBuf<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> core::fmt::Write for SolarStackBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        let rem = N.saturating_sub(self.len);
        let n = b.len().min(rem);
        self.buf[self.len..self.len + n].copy_from_slice(&b[..n]);
        self.len += n;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kepler_planets_and_quebec_sky_json() {
        let planets = compute_planets_quebec(9826.0, 22.0);
        assert_eq!(planets.len(), 7);
        assert_eq!(planets[0].name, "Mercure");
        assert_eq!(planets[3].name, "Jupiter");
        for p in &planets {
            assert!(p.dist_au > 0.2 && p.dist_au < 35.0, "dist_au out of range for {}", p.name);
            assert!(p.alt_quebec_deg >= -90.0 && p.alt_quebec_deg <= 90.0);
            assert!(p.az_quebec_deg >= 0.0 && p.az_quebec_deg <= 360.0);
        }
        let json = quebec_sky_json();
        assert!(json.contains("\"planets\":["));
        assert!(json.contains("Jupiter"));
        assert!(json.contains("moon_pct"));
        assert!(json.contains("iss_next_min"));
        let p3d = compute_solar_system_3d(9826.0);
        assert!((p3d[2][0] * p3d[2][0] + p3d[2][2] * p3d[2][2]).sqrt() > 2.0);
        assert!((p3d[5][3] - 0.28).abs() < 0.01);
    }

    #[test]
    fn test_j2000_reference_equinox_and_solstices_within_half_degree() {
        let mut st = SolarGlobeState::default();
        st.sim_days_offset = 0.0;

        // Équinoxe de printemps 2000 : 20 mars 2000 07:35 UTC -> déclinaison solaire ~ 0.0° (±0.5°)
        let unix_equinox_2000 = 953_537_700.0;
        let eq = st.compute_ephemeris_at_unix(unix_equinox_2000);
        let decl_eq_deg = eq.sun_dir[1].clamp(-1.0, 1.0).asin().to_degrees();
        assert!(
            decl_eq_deg.abs() <= 0.5,
            "Vernal equinox solar declination expected 0.0° ± 0.5°, got {:.3}°",
            decl_eq_deg
        );

        // Solstice d'été 2000 : 21 juin 2000 01:48 UTC -> déclinaison solaire ~ +23.44° (±0.5°)
        let unix_summer_2000 = 961_552_080.0;
        let sum = st.compute_ephemeris_at_unix(unix_summer_2000);
        let decl_sum_deg = sum.sun_dir[1].clamp(-1.0, 1.0).asin().to_degrees();
        assert!(
            (decl_sum_deg - 23.439).abs() <= 0.5,
            "Summer solstice solar declination expected +23.44° ± 0.5°, got {:.3}°",
            decl_sum_deg
        );

        // Solstice d'hiver 2000 : 21 décembre 2000 13:37 UTC -> déclinaison solaire ~ -23.44° (±0.5°)
        let unix_winter_2000 = 977_405_820.0;
        let win = st.compute_ephemeris_at_unix(unix_winter_2000);
        let decl_win_deg = win.sun_dir[1].clamp(-1.0, 1.0).asin().to_degrees();
        assert!(
            (decl_win_deg + 23.439).abs() <= 0.5,
            "Winter solstice solar declination expected -23.44° ± 0.5°, got {:.3}°",
            decl_win_deg
        );

        // Vecteur unitaire ISS normé à 1.0 (±1e-4) et inclinaison <= 51.64° + 0.05°
        let iss_norm = (eq.iss_dir[0] * eq.iss_dir[0]
            + eq.iss_dir[1] * eq.iss_dir[1]
            + eq.iss_dir[2] * eq.iss_dir[2])
            .sqrt();
        assert!((iss_norm - 1.0).abs() < 1e-4);
        assert!(eq.iss_dir[1].asin().to_degrees().abs() <= 51.7);
    }
}

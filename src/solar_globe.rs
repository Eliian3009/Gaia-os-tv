//! GAIA-TV OS — Système Solaire & Globe Terrestre Interactif (OpenGL ES 3.2)
//! Cible : Smart TV TCL (Realtek RTD2875P / ARMv7 / PowerVR BXE-4-32).
//! Contraintes : 0 allocation/frame, 0 `discard` GLSL (HSR préservé), < 35 Mo RAM.

use glow::HasContext;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::fs::File;
use std::io::Read;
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

    /// Calcule les positions astronomiques réelles (Soleil avec cycle diurne exact, Lune et élévation à Québec)
    pub fn compute_ephemeris(&self) -> EphemerisSnapshot {
        let unix_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(1_763_830_000.0);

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

pub const SOLAR_GLOBE_VERT: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;

out vec2 v_uv;

void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

/// Fragment shader GLSL ES 3.2 sans `discard` (compatible HSR PowerVR BXE-4-32).
/// Utilise une texture ETC2 optionnelle (`u_has_earth_tex`) avec repli procédural léger.
pub const SOLAR_GLOBE_FRAG: &str = SOLAR_WORLDMAP_FRAG;

/// Fragment shader GLSL ES 3.2 haute fidélité (0 discard, HSR PowerVR préservé).
/// Relief par bump-mapping temps réel, océans spéculaires, nuages FBM avec ombres portées,
/// atmosphère de Rayleigh + terminateur ambré, aurores polaires, Lune Lommel-Seeliger avec cratères,
/// morphing fluide Globe 3D <-> Mappemonde plate (6 continents), et tone-mapping ACES Filmic.
pub const SOLAR_WORLDMAP_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform sampler2D u_earth_day;    // 1024x512 COMPRESSED_RGB8_ETC2
uniform sampler2D u_earth_night;  // 1024x512 COMPRESSED_RGB8_ETC2

uniform float u_aspect;           // 1920.0 / 1080.0
uniform float u_time;
uniform vec3  u_cam_pos;          // Position 3D de la caméra (calculée CPU)
uniform vec3  u_forward;          // Vecteur forward caméra (calculé CPU)
uniform vec3  u_right;            // Vecteur right caméra (calculé CPU)
uniform vec3  u_up;               // Vecteur up caméra (calculé CPU)
uniform float u_map_morph;        // 0.0 = Globe 3D, 1.0 = Mappemonde plate

uniform vec3  u_sun_dir;          // Direction normalisée du Soleil
uniform vec3  u_moon_pos;         // Position 3D de la Lune en orbite
uniform vec2  u_beacon_latlon;    // (lat_rad, lon_rad) du continent actif
uniform vec3  u_beacon_color;     // Couleur RGB du continent actif
uniform float u_shockwave_t;      // 0.0 -> 1.0 (onde de choc)
uniform float u_night_dim;        // Confort nuit

const float PI  = 3.14159265359;
const float TAU = 6.28318530718;

// Intersection analytique rayon-sphère
vec2 intersect_sphere(vec3 ro, vec3 rd, vec3 center, float radius) {
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - radius * radius;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}

// Conversion direction 3D <-> UV équirectangulaires exacte (continents sans déformation)
vec2 dir_to_uv(vec3 n) {
    float lon = atan(n.z, n.x);
    float lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2(lon * 0.15915494 + 0.5, 0.5 - lat * 0.31830989); // 1/TAU et 1/PI
}

vec3 latlon_to_dir(float lat, float lon) {
    float cl = cos(lat);
    return vec3(cl * cos(lon), sin(lat), cl * sin(lon));
}

// Hash pseudo-aléatoire ALU pur (0 trigonométrie, 0 SFU)
float hash12(vec2 p) {
    vec3 p3  = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Fond étoilé avec Voie Lactée inclinée & étoiles spectrales O/B/A/G/K
vec3 starfield(vec2 uv) {
    vec3 bg = vec3(0.003, 0.005, 0.010);
    // Bande de la Voie Lactée inclinée
    float gal_coord = (uv.x * 0.65 + uv.y * 0.76) - 0.68;
    float gal_band = exp(-gal_coord * gal_coord * 28.0);
    float gal_dust = 0.5 + 0.5 * sin(uv.x * 19.0 + uv.y * 11.0) * cos(uv.y * 23.0 - uv.x * 7.0);
    bg += vec3(0.018, 0.026, 0.048) * gal_band * (0.55 + 0.45 * gal_dust);

    vec2 p = uv * vec2(320.0, 180.0);
    vec2 fl = floor(p);
    float h = hash12(fl);
    if (h > 0.982) {
        vec2 f = fract(p) - 0.5;
        float star = clamp(1.0 - dot(f, f) * 12.0, 0.0, 1.0);
        float spec_t = fract(h * 137.5);
        vec3 star_col = mix(vec3(0.75, 0.88, 1.0), vec3(1.0, 0.88, 0.68), spec_t);
        return bg + star_col * star * (0.65 + 0.35 * sin(mod(u_time, 60.0) * 2.5 + h * 62.8));
    }
    return bg;
}

// Couche nuageuse 3D isotrope sans distorsion polaire + dérive de Coriolis
float cloud_density_at(vec2 c_uv, float t) {
    float t_mod = mod(t, 120.0);
    float lon = (c_uv.x - 0.5) * 6.2831853;
    float lat = (0.5 - c_uv.y) * 3.14159265;
    float cl = cos(lat);
    vec3 p3 = vec3(cl * cos(lon), sin(lat), cl * sin(lon));
    float drift = (-0.004 * cl * cos(lat * 2.0)) * t_mod;
    vec3 q = p3 + vec3(drift, 0.0, -drift * 0.6);
    float w1 = sin(q.x * 7.5 + sin(q.y * 5.2 + t_mod * 0.03)) * cos(q.z * 7.5 + sin(q.x * 4.8));
    float w2 = sin((q.x * 1.1 - q.y * 1.4 + q.z * 0.9) * 14.5 - t_mod * 0.04) * cos((q.y * 1.2 + q.z * 1.3) * 11.0);
    float w3 = sin((q.x + q.y + q.z) * 24.0 + t_mod * 0.06) * 0.5;
    float field = 0.50 + 0.24 * w1 + 0.18 * w2 + 0.10 * w3;
    return smoothstep(0.60, 0.80, field);
}

// Interleaved Gradient Noise (Jimenez 2014) : anti-banding 8-bit ciel nocturne & terminateur Rayleigh (0 discard)
float ign_dither(vec2 frag_coord) {
    vec3 magic = vec3(0.06711056, 0.00583715, 52.9829189);
    return fract(magic.z * fract(dot(frag_coord, magic.xy)));
}

vec3 dither_8bit(vec3 col) {
    float n = (ign_dither(gl_FragCoord.xy) - 0.5) / 255.0;
    return clamp(col + vec3(n), 0.0, 1.0);
}

// Tone-Mapping AgX (préserve la saturation des couchers de soleil, aurores & néons sans délavage)
vec3 aces_filmic(vec3 x) {
    // Matrice AgX compacte + courbe sigmoïde haute dynamique
    const mat3 agx_in = mat3(
        0.842479, 0.042328, 0.042375,
        0.078433, 0.878468, 0.078433,
        0.079223, 0.079166, 0.879142
    );
    const mat3 agx_out = mat3(
         1.196879, -0.052896, -0.052971,
        -0.098020,  1.151903, -0.098043,
        -0.099029, -0.098961,  1.151073
    );
    vec3 v = agx_in * max(x, vec3(0.0));
    vec3 v2 = v * v;
    vec3 c = (v2 * 2.51 + v * 0.08) / (v2 * 2.43 + v * 0.59 + 0.14);
    return clamp(agx_out * c, 0.0, 1.0);
}

// Modèle géologique de bathymétrie & topographie mondiale (Marie Tharp & Bruce Heezen / NASA)
// 100% C2-Continu sur la sphère 3D (zéro couture de méridien, zéro discontinuité, 0 discard PowerVR BXE-4-32)
float geological_elevation(vec3 n_dir, float ocean_mask, float land_mask, float lum) {
    float lon_rad = atan(n_dir.z, n_dir.x);
    float lat_rad = asin(clamp(n_dir.y, -1.0, 1.0));
    float lon_deg = lon_rad * 57.2957795;
    float lat_deg = lat_rad * 57.2957795;

    // Distance angulaire minimale continue sur [-180° .. +180°] sans couture au méridien 180°
    #define ANG_DIST(lon, tgt) min(abs((lon) - (tgt)), 360.0 - abs((lon) - (tgt)))

    // --- 1. Dorsale médio-atlantique (Mid-Atlantic Ridge - MAR) ---
    float mar_lon = -28.0 + 13.0 * sin(lat_rad * 1.5) - 6.0 * cos(lat_rad * 2.8);
    float d_mar = ANG_DIST(lon_deg, mar_lon);
    float mar_flanks = exp(-d_mar * d_mar * 0.035);
    float mar_rift   = 1.0 - 0.40 * exp(-d_mar * d_mar * 0.25);
    float mar_faults = 1.0 + 0.20 * sin(lat_deg * 2.2 + sin(lon_deg * 0.5));
    float mar_envelope = smoothstep(45.0, 15.0, d_mar);
    float ridge_mar  = mar_flanks * mar_rift * mar_faults * mar_envelope;

    // --- 2. Dorsale du Pacifique oriental (East Pacific Rise - EPR) ---
    float epr_lon = -112.0 + 16.0 * sin(lat_rad * 1.1);
    float d_epr = ANG_DIST(lon_deg, epr_lon);
    float epr_envelope = smoothstep(50.0, 18.0, d_epr);
    float ridge_epr = exp(-d_epr * d_epr * 0.025) * (1.0 + 0.15 * sin(lat_deg * 1.8)) * epr_envelope;

    // --- 3. Dorsale centrale indienne (Triple Junction) ---
    float ind_lon = 72.0 + 18.0 * sin(lat_rad * 1.8);
    float d_ind = ANG_DIST(lon_deg, ind_lon);
    float ind_lat_mask = smoothstep(-68.0, -55.0, lat_deg) * smoothstep(28.0, 15.0, lat_deg);
    float ind_envelope = smoothstep(40.0, 15.0, d_ind) * ind_lat_mask;
    float ridge_ind = exp(-d_ind * d_ind * 0.030) * ind_envelope;

    // --- 4. Plaines abyssales et fractures océaniques (texture Bruce Heezen) ---
    float abyssal_hills = (sin(lon_rad * 36.0 + lat_rad * 12.0) * cos(lat_rad * 26.0) 
                         + sin(lon_rad * 72.0) * 0.5) * 0.06;

    // --- 5. Fosses océaniques subductives (Mariannes, Pérou-Chili) ---
    float d_mariana = length(vec2(ANG_DIST(lon_deg, 142.0), lat_deg - 11.5));
    float mariana = exp(-d_mariana * d_mariana * 0.04) * 0.45;

    float trench_lat_mask = smoothstep(-60.0, -50.0, lat_deg) * smoothstep(12.0, 2.0, lat_deg);
    float d_trench_andes = ANG_DIST(lon_deg, -75.0);
    float trench_andes = exp(-d_trench_andes * d_trench_andes * 0.20) * trench_lat_mask * 0.40;

    float ocean_bathymetry = (ridge_mar * 0.65 + ridge_epr * 0.50 + ridge_ind * 0.45 + abyssal_hills - mariana - trench_andes);

    // --- 6. Relief continental lisse C2 (Grandes chaînes orogéniques) ---
    float andes_lat = smoothstep(-58.0, -50.0, lat_deg) * smoothstep(12.0, 4.0, lat_deg);
    float d_andes = ANG_DIST(lon_deg, -71.0 + 4.0 * sin(lat_rad * 2.0));
    float andes_spine = exp(-d_andes * d_andes * 0.12) * andes_lat * 0.60;

    float rockies_lat = smoothstep(25.0, 34.0, lat_deg) * smoothstep(65.0, 56.0, lat_deg);
    float d_rockies = ANG_DIST(lon_deg, -112.0);
    float rockies = exp(-d_rockies * d_rockies * 0.06) * rockies_lat * 0.45;

    float d_himalayas = length(vec2(ANG_DIST(lon_deg, 88.0) * 0.6, lat_deg - 32.0));
    float himalayas = exp(-d_himalayas * d_himalayas * 0.03) * 0.75;

    float d_alps = length(vec2(ANG_DIST(lon_deg, 20.0) * 0.4, lat_deg - 45.0));
    float alps = exp(-d_alps * d_alps * 0.05) * 0.40;

    // Atténuation douce du relief de luminance sur les calottes de glace polaire
    float polar_cap_zone = clamp((abs(lat_deg) - 62.0) / 18.0, 0.0, 1.0);
    float land_orogeny = (lum - 0.25) * (1.0 - polar_cap_zone * 0.70) * 2.2 + andes_spine + rockies + himalayas + alps;

    return mix(ocean_bathymetry * 0.42 - 0.25, land_orogeny, land_mask);
}

// Rendu complet de la Terre (Surface NASA, Bathymétrie Heezen-Tharp, Relief 3D, Nuages avec ombre portée & Atmosphère - 0 discard TBDR)
vec3 shade_earth(vec3 n, vec3 view_dir, vec3 sun_dir, bool is_flat) {
    vec2 uv = dir_to_uv(n);

    mediump vec3 day_tex   = texture(u_earth_day, uv).rgb;
    mediump vec3 night_tex = texture(u_earth_night, uv).rgb;

    // Détection Océan vs Terre (sur NASA Blue Marble, l'océan a une nette dominante bleue)
    mediump float ocean_mask = clamp((day_tex.b - max(day_tex.r, day_tex.g) * 1.02) * 5.0, 0.0, 1.0);
    mediump float land_mask  = 1.0 - ocean_mask;
    mediump float lum        = dot(day_tex, vec3(0.299, 0.587, 0.114));

    // 1. Modèle géologique unifié & Relief dérivé en espace écran cohérent (TBDR & SIMD vectoriel)
    float total_h = geological_elevation(n, ocean_mask, land_mask, lum);
    
    // Gradient régulier avec atténuation sur le limbe (évite les artefacts 2x2 quad dFdx/dFdy sur PowerVR TBDR)
    float limb_fade = is_flat ? 1.0 : smoothstep(0.0, 0.18, max(dot(n, view_dir), 0.0));
    vec3 d_px = dFdx(n);
    vec3 d_py = dFdy(n);
    float dh_x = clamp(dFdx(total_h), -0.12, 0.12) * limb_fade;
    float dh_y = clamp(dFdy(total_h), -0.12, 0.12) * limb_fade;

    // Calottes polaires géographiques (Arctique / Groenland / Antarctique)
    float polar_cap = clamp(smoothstep(0.20, 0.08, uv.y) + smoothstep(0.80, 0.90, uv.y), 0.0, 1.0);

    // Relief adouci sur les calottes de glace, accentué sur les chaînes montagneuses continentales
    float bump_strength = mix(mix(4.5, 10.5, land_mask), 1.4, polar_cap);
    vec3 bump_normal = normalize(n - (d_px * dh_x + d_py * dh_y) * bump_strength);

    // 2. Ombre portée des nuages décalée vers le Soleil (0 discard)
    float cloud_height_offset = 0.032;
    vec3 shadow_sample_dir = normalize(n + sun_dir * cloud_height_offset);
    vec2 shadow_uv = dir_to_uv(shadow_sample_dir);
    float cloud_shadow_amt = cloud_density_at(shadow_uv, u_time);
    float shadow_factor = 1.0 - cloud_shadow_amt * 0.42;

    // Nuages au-dessus de la surface
    vec3 above_cloud_dir = normalize(n + n * 0.012);
    vec2 above_uv = dir_to_uv(above_cloud_dir);
    float cloud_cov = cloud_density_at(above_uv, u_time);

    // Éclairage diurne vectorisé + Half-Lambert (Valve) pour un relief doux sans coupure dure
    mediump float ndotl_raw  = dot(n, sun_dir);
    mediump float ndotl_bump = dot(bump_normal, sun_dir);
    mediump float day_factor = smoothstep(-0.14, 0.14, ndotl_raw); // Transition crépusculaire douce
    mediump float hl_bump    = clamp(ndotl_bump * 0.5 + 0.5, 0.0, 1.0);
    mediump float diff_relief = mix(clamp(ndotl_bump, 0.0, 1.0), hl_bump * hl_bump, 0.42);

    // Lueur crépusculaire dorée/orangée de Mie au terminateur
    mediump float twilight = clamp(1.0 - abs(ndotl_raw) / 0.14, 0.0, 1.0);

    // Bathymétrie Beer-Lambert (absorption exponentielle RVB selon la profondeur optique)
    mediump float coastal_t  = clamp(day_tex.g * 2.2, 0.0, 1.0);
    mediump float t_depth    = clamp((total_h + 0.30) * 2.5, 0.0, 1.0);
    mediump float opt_depth  = (1.0 - t_depth) * 4.2 + (1.0 - coastal_t) * 1.4;
    mediump vec3 beer_absorb = exp(-vec3(0.52, 0.18, 0.065) * opt_depth);
    mediump vec3 ocean_col   = mix(vec3(0.015, 0.045, 0.095), vec3(0.14, 0.42, 0.52), beer_absorb);

    // Amélioration visuelle des continents : micro-détail géologique 3D continu, contraste végétation/déserts & sommets enneigés
    mediump float micro_detail = 0.5 + 0.28 * sin(n.x * 110.0 + n.z * 75.0) * cos(n.y * 110.0) + 0.22 * sin(n.z * 175.0 - n.x * 95.0);
    mediump float ridge_snow = smoothstep(0.32, 0.62, total_h) * land_mask * (1.0 - polar_cap);
    mediump vec3 land_rich = day_tex * (0.98 + (micro_detail - 0.5) * 0.24);
    land_rich = mix(land_rich, vec3(0.88, 0.92, 0.97), ridge_snow * 0.55);
    mediump vec3 surface = mix(land_rich * 1.12, ocean_col, ocean_mask * 0.90);
    mediump vec3 polar_snow = vec3(0.96, 0.98, 1.0);
    surface = mix(surface, polar_snow, polar_cap * 0.95);

    // Spéculaire océanique physique : BRDF Microfacettes GGX + Fresnel de Schlick
    vec3 half_v = normalize(sun_dir + view_dir);
    float ndoth = max(dot(n, half_v), 0.0);
    float vdoth = max(dot(view_dir, half_v), 0.0);
    float alpha_ggx = 0.16;
    float a2 = alpha_ggx * alpha_ggx;
    float denom_ggx = ndoth * ndoth * (a2 - 1.0) + 1.0;
    float d_ggx = a2 / (3.14159265 * denom_ggx * denom_ggx + 1e-4);
    float fresnel_ocean = 0.02 + 0.98 * pow(1.0 - vdoth, 5.0);
    float spec = clamp(d_ggx * fresnel_ocean * 0.65, 0.0, 1.5) * ocean_mask * (1.0 - cloud_cov * 0.85) * (1.0 - polar_cap * 0.90) * day_factor * (is_flat ? 0.0 : 1.0);
    vec3 spec_col = mix(vec3(0.95, 0.98, 1.0), vec3(1.0, 0.82, 0.55), twilight);

    // Villes nocturnes nettes : amas urbains dorés précis sans gros halos flous
    float night_factor = 1.0 - day_factor;
    float city_raw = max(night_tex.r, max(night_tex.g, night_tex.b));
    float city_grid = 0.50 + 0.50 * sin(n.x * 520.0 + n.z * 190.0) * cos(n.y * 520.0 - n.x * 160.0);
    float city_mask = smoothstep(0.20, 0.44, city_raw) * land_mask * (1.0 - clamp(polar_cap * 1.4, 0.0, 1.0));
    float city_core = pow(smoothstep(0.28, 0.62, city_raw), 1.4) * land_mask * city_grid;
    vec3 city_glow = vec3(1.0, 0.64, 0.22) * pow(city_mask, 1.7) * 0.70 + vec3(1.0, 0.91, 0.62) * city_core * 1.85;
    vec3 city_lights = (night_tex * 0.75 * city_mask + city_glow) * night_factor * (1.0 - cloud_shadow_amt * 0.25);

    // Continents clairement visibles de nuit : éclairage lunaire bleu-argenté + relief 3D + liseré côtier
    vec3 moon_dir = normalize(vec3(-sun_dir.x * 0.6 + view_dir.x * 0.5, 0.35, -sun_dir.z * 0.6 + view_dir.z * 0.5));
    float moon_diff = clamp(dot(bump_normal, moon_dir) * 0.65 + 0.35, 0.20, 1.0);
    float coast_edge = clamp((abs(dFdx(land_mask)) + abs(dFdy(land_mask))) * 2.8, 0.0, 0.38);
    vec3 night_land = surface * vec3(0.11, 0.17, 0.28) * moon_diff + vec3(0.12, 0.25, 0.40) * coast_edge;
    vec3 night_ocean = ocean_col * vec3(0.16, 0.24, 0.38);
    vec3 night_ambient = mix(night_ocean, night_land, land_mask);
    night_ambient = mix(night_ambient, polar_snow * vec3(0.14, 0.20, 0.30), polar_cap * 0.90);

    // Éclairage physique naturel + Test d'éclipse solaire géométrique (cône d'ombre Umbra/Penumbra lunaire)
    vec3 to_moon = n - u_moon_pos;
    float proj_m = dot(to_moon, sun_dir);
    float eclipse_shadow = 1.0;
    if (proj_m < 0.0) {
        float d_perp = length(to_moon - proj_m * sun_dir);
        eclipse_shadow = mix(0.45, 1.0, smoothstep(0.06, 0.22, d_perp));
    }
    vec3 sun_col = mix(vec3(1.0, 0.98, 0.95), vec3(1.0, 0.52, 0.22), twilight * 0.75) * eclipse_shadow;
    vec3 ambient_light = mix(vec3(0.06, 0.10, 0.18), vec3(0.08, 0.12, 0.18), day_factor);
    vec3 lit_surface = surface * (ambient_light + sun_col * diff_relief * shadow_factor)
                     + spec_col * spec * 0.85 * shadow_factor * eclipse_shadow;

    vec3 col = mix(night_ambient + city_lights, lit_surface, day_factor);

    // Courants marins & Vents-jets animés (Flowlines Gulf Stream / Kuroshio)
    float t_flow = mod(u_time, 120.0);
    float gyre = sin(uv.x * 48.0 - t_flow * 0.85 + sin(uv.y * 18.0) * 2.5) * cos(uv.y * 28.0 + t_flow * 0.35);
    float flowline = smoothstep(0.86, 0.99, gyre) * ocean_mask * (1.0 - polar_cap) * 0.12;
    col += vec3(0.18, 0.72, 0.92) * flowline;

    // Points chauds sismiques & volcaniques pulsants (Ceinture de Feu / Islande / Dorsale)
    float seis_t = fract(u_time * 0.35);
    vec3 ring_fire_1 = latlon_to_dir(0.62, 2.43);   // Japon / Mont Fuji
    vec3 ring_fire_2 = latlon_to_dir(1.13, -0.38);  // Islande
    vec3 ring_fire_3 = latlon_to_dir(-0.58, -1.24); // Andes / Chili
    float d_s1 = acos(clamp(dot(n, ring_fire_1), -1.0, 1.0));
    float d_s2 = acos(clamp(dot(n, ring_fire_2), -1.0, 1.0));
    float d_s3 = acos(clamp(dot(n, ring_fire_3), -1.0, 1.0));
    float d_s = min(d_s1, min(d_s2, d_s3));
    float seis_ring = smoothstep(0.010, 0.0, abs(d_s - seis_t * 0.085)) * (1.0 - seis_t) * 0.65;
    col += vec3(1.0, 0.42, 0.16) * seis_ring;

    // Composition des nuages avec Subsurface Scattering (SSS) solaire le jour & voile lunaire bleu-argenté la nuit
    float sss_cloud = pow(clamp(dot(n, sun_dir) * 0.5 + 0.5, 0.0, 1.0), 2.0) * (1.0 - cloud_cov * 0.45);
    float twi_lit = twilight * smoothstep(-0.14, 0.05, ndotl_raw);
    vec3 cloud_day = mix(vec3(0.98, 0.99, 1.0), vec3(1.0, 0.62, 0.32), twi_lit) + vec3(0.22, 0.12, 0.04) * sss_cloud * twi_lit;
    vec3 cloud_night = vec3(0.08, 0.13, 0.24) * (0.55 + 0.45 * moon_diff);
    vec3 cloud_final = mix(cloud_night, cloud_day, day_factor);
    col = mix(col, cloud_final, cloud_cov * (is_flat ? 0.14 : mix(0.24, 0.72, day_factor)));

    // Aurores Boréales & Australes 3D soyeuses (0 rayonnement polaire, coordonnées cartésiennes n.xz)
    float mag_lat = abs(n.y);
    float oval = exp(-pow((mag_lat - 0.912) / 0.036, 2.0));
    float t_a = mod(u_time, 120.0);
    float ribbon1 = sin(n.x * 18.0 + n.z * 14.0 + t_a * 0.45);
    float ribbon2 = cos(n.z * 23.0 - n.x * 16.0 - t_a * 0.32);
    float rays = 0.72 + 0.28 * sin(atan(n.z, n.x) * 28.0 + t_a * 0.7);
    float curtain = smoothstep(0.15, 0.95, 0.5 + 0.35 * ribbon1 + 0.25 * ribbon2) * rays;
    float aur_int = oval * curtain * night_factor * (is_flat ? 0.12 : 0.78);
    vec3 aur_col = mix(vec3(0.12, 0.95, 0.50), vec3(0.55, 0.24, 0.95), smoothstep(0.89, 0.94, mag_lat));
    col += aur_col * aur_int;

    // Méridiens des fuseaux horaires (15°) & Équateur très discrets
    float lon_deg_g = atan(n.z, n.x) * 57.2957795;
    float mer_dist = abs(fract(lon_deg_g / 15.0 + 0.5) - 0.5) * 15.0;
    float eq_dist = abs(n.y) * 57.2957795;
    float grid_line = (smoothstep(0.32, 0.05, mer_dist) * (1.0 - polar_cap) + smoothstep(0.38, 0.06, eq_dist)) * 0.045;
    col += vec3(0.35, 0.75, 0.98) * grid_line;

    // Diffusion atmosphérique Rayleigh + Phase de Mie (Henyey-Greenstein) & Fresnel sur le limbe
    if (!is_flat) {
        float ndotv = clamp(dot(n, view_dir), 0.0, 1.0);
        float rim = 1.0 - ndotv;
        float fresnel_atmo = 0.04 + 0.96 * pow(rim, 5.0);
        float rim3 = rim * rim * rim;

        float cos_theta = dot(-view_dir, sun_dir);
        float g_mie = 0.76;
        float hg_denom = max(1.0 + g_mie * g_mie - 2.0 * g_mie * cos_theta, 0.08);
        float mie_phase = (1.0 - g_mie * g_mie) / (4.0 * 3.14159265 * pow(hg_denom, 1.5));

        vec3 atmo_color = mix(vec3(0.12, 0.45, 0.95), vec3(0.35, 0.72, 1.0), ndotl_raw * 0.5 + 0.5);
        vec3 atmo_rim = atmo_color * rim3 * (0.35 + 0.65 * day_factor) * 0.85;
        atmo_rim += vec3(1.0, 0.48, 0.18) * rim3 * (twilight * 0.85 + clamp(mie_phase * 0.22, 0.0, 0.55));
        col += atmo_rim;

        // Reflet verre pur Schlick Fresnel
        col += vec3(0.70, 0.88, 1.0) * fresnel_atmo * 0.24;
    }

    // Balise GPS du pays actif
    vec3 beacon_dir = latlon_to_dir(u_beacon_latlon.x, u_beacon_latlon.y);
    float cos_b = dot(n, beacon_dir);
    if (cos_b > 0.985) {
        float ang = sqrt(max(1.0 - cos_b, 0.0) * 2.0);
        float core_dot = clamp((0.035 - ang) * 40.0, 0.0, 1.0);
        float pulse_r = 0.03 + 0.04 * fract(u_time * 0.70);
        float pulse_ring = clamp((0.012 - abs(ang - pulse_r)) * 80.0, 0.0, 1.0) * (1.0 - fract(u_time * 0.70));
        col += u_beacon_color * (core_dot * 1.5 + pulse_ring * 0.9);
    }

    return col;
}

void main() {
    vec2 p = (v_uv * 2.0 - 1.0);
    p.x *= u_aspect;

    vec3 sun_dir = normalize(u_sun_dir);

    // Mode 3D pur ultra-optimisé (chemin rapide 60 FPS PowerVR BXE-4-32)
    if (u_map_morph < 0.005) {
        float p_sq = dot(p, p);
        // Au-delà de r^2 = 3.2 (coins extrêmes), c'est l'espace stellaire direct tout en gardant Lune & satellites visibles
        if (p_sq > 3.2) {
            frag_color = vec4(dither_8bit(starfield(v_uv) * u_night_dim), 1.0);
            return;
        }

        vec3 rd = normalize(u_forward * 1.85 + u_right * p.x + u_up * p.y);
        vec3 cam_pos = u_cam_pos;
        vec2 hit_e = intersect_sphere(cam_pos, rd, vec3(0.0), 1.0);
        if (hit_e.x > 0.0) {
            vec3 hit_p = cam_pos + rd * hit_e.x;
            vec3 n = normalize(hit_p);
            vec3 col = shade_earth(n, -rd, sun_dir, false) * u_night_dim;
            // Loi optique grand-angle cos^4(theta)
            float cos_v = clamp(dot(rd, u_forward), 0.72, 1.0);
            float vig = cos_v * cos_v * cos_v * cos_v;
            frag_color = vec4(dither_8bit(aces_filmic(col * mix(0.84, 1.0, vig))), 1.0);
            return;
        } else {
            // Espace lointain (étoiles + halo atmosphérique externe)
            vec3 col = starfield(v_uv);
            float b_earth = dot(cam_pos, rd);
            if (b_earth < 0.0) {
                vec3 closest = cam_pos - rd * b_earth;
                float d_sq = dot(closest, closest);
                if (d_sq < 1.1664) { // 1.08^2
                    float dist_axis = sqrt(d_sq);
                    float d = clamp((dist_axis - 1.0) * 12.5, 0.0, 1.0);
                    float outer_halo = (1.0 - d) * (1.0 - d);
                    float sun_facing = max(dot(closest / dist_axis, sun_dir), 0.0);
                    vec3 halo_col = mix(vec3(0.08, 0.22, 0.65), vec3(0.20, 0.50, 1.0), sun_facing);
                    col += halo_col * outer_halo * (0.2 + 0.8 * sun_facing) * 0.45;
                }
                // Halo magnétique discret (sans lignes coupées dans l'espace)
                if (d_sq > 1.02 && d_sq < 2.20) {
                    float r_field = sqrt(d_sq);
                    vec3 dir_f = closest / r_field;
                    float cos_lat2 = max(1.0 - dir_f.y * dir_f.y, 0.05);
                    float L_shell = r_field / cos_lat2;
                    float van_allen = exp(-pow((L_shell - 1.55) / 0.16, 2.0)) * cos_lat2 * 0.035;
                    col += vec3(0.45, 0.28, 0.88) * van_allen;
                }
                // Satellites orbitaux (ISS, Hubble, GPS) avec entrée dans l'ombre de la Terre
                float t_sat = mod(u_time, 360.0);
                for (int si = 0; si < 3; si++) {
                    float ang_s = t_sat * (0.28 + float(si) * 0.11) + float(si) * 2.1;
                    float r_s = 1.13 + float(si) * 0.06;
                    vec3 sat_pos = vec3(cos(ang_s) * r_s, sin(ang_s) * (0.45 - float(si) * 0.15) * r_s, sin(ang_s) * 0.85 * r_s);
                    float sat_b = dot(cam_pos - sat_pos, rd);
                    if (sat_b < 0.0) {
                        float d_sat = length((cam_pos - sat_pos) - rd * sat_b);
                        float sat_lit = (dot(sat_pos, sun_dir) > 0.0 || length(sat_pos - dot(sat_pos, sun_dir) * sun_dir) > 1.0) ? 1.0 : 0.15;
                        col += vec3(0.65, 0.92, 1.0) * exp(-d_sat * d_sat * 4500.0) * sat_lit * 1.4;
                    }
                }
            }
            // Lune 3D texturée (cratères, mers lunaires & phase solaire réelle)
            vec3 moon_center = normalize(u_moon_pos) * 3.15;
            vec2 hit_m = intersect_sphere(cam_pos, rd, moon_center, 0.14);
            if (hit_m.x > 0.0) {
                vec3 m_p = cam_pos + rd * hit_m.x;
                vec3 nm = normalize(m_p - moon_center);
                float crater = 0.5 + 0.30 * sin(nm.x * 26.0 + nm.y * 19.0) * cos(nm.z * 22.0) + 0.20 * sin(nm.y * 42.0 - nm.z * 31.0);
                vec3 m_alb = mix(vec3(0.32, 0.34, 0.38), vec3(0.76, 0.78, 0.80), smoothstep(0.32, 0.72, crater));
                float m_hl = clamp(dot(nm, sun_dir) * 0.5 + 0.5, 0.0, 1.0);
                float m_diff = mix(clamp(dot(nm, sun_dir), 0.02, 1.0), m_hl * m_hl, 0.35);
                float m_rim = pow(1.0 - max(dot(nm, -rd), 0.0), 3.0) * 0.14 * m_diff;
                // Test d'éclipse lunaire (ombre de la Terre sur la Lune)
                float proj_e = dot(moon_center, sun_dir);
                float umbra = (proj_e < 0.0) ? smoothstep(0.85, 1.05, length(moon_center - proj_e * sun_dir)) : 1.0;
                vec3 m_col = (m_alb * m_diff + vec3(0.85, 0.90, 1.0) * m_rim) * mix(vec3(0.65, 0.18, 0.08), vec3(1.0), umbra);
                col = m_col;
            }
            frag_color = vec4(dither_8bit(aces_filmic(col * u_night_dim)), 1.0);
            return;
        }
    }

    // Chemin Morphing Mappemonde / Planisphère
    float m = clamp(u_map_morph, 0.0, 1.0);
    vec3 col_3d = vec3(0.0);
    if (m < 0.995) {
        vec3 rd = normalize(u_forward * 1.85 + u_right * p.x + u_up * p.y);
        vec3 cam_pos = u_cam_pos;
        vec2 hit_e = intersect_sphere(cam_pos, rd, vec3(0.0), 1.0);
        col_3d = (hit_e.x > 0.0) ? shade_earth(normalize(cam_pos + rd * hit_e.x), -rd, sun_dir, false) : starfield(v_uv);
    }

    vec3 col_2d = vec3(0.012, 0.018, 0.028);
    if (m > 0.005) {
        vec2 map_uv = (v_uv - vec2(0.06, 0.12)) / vec2(0.88, 0.76);
        if (map_uv.x >= 0.0 && map_uv.x <= 1.0 && map_uv.y >= 0.0 && map_uv.y <= 1.0) {
            float lon = (map_uv.x - 0.5) * TAU;
            float lat = (map_uv.y - 0.5) * PI;
            vec3 n_flat = latlon_to_dir(lat, lon);
            col_2d = shade_earth(n_flat, n_flat, sun_dir, true);

            // Graticule équirectangulaire (méridiens/parallèles 30° + équateur)
            float gx = abs(fract(map_uv.x * 12.0 + 0.5) - 0.5);
            float gy = abs(fract(map_uv.y * 6.0 + 0.5) - 0.5);
            float eq_line = smoothstep(0.004, 0.0, abs(map_uv.y - 0.5));
            float grid_line = max(smoothstep(0.012, 0.0, gx), smoothstep(0.012, 0.0, gy)) * 0.12;
            col_2d += vec3(0.28, 0.68, 0.92) * (grid_line + eq_line * 0.22);

            // Liseré de cadre fin autour du planisphère
            float edge = min(min(map_uv.x, 1.0 - map_uv.x), min(map_uv.y, 1.0 - map_uv.y));
            float border = smoothstep(0.004, 0.0, edge);
            col_2d = mix(col_2d, vec3(0.35, 0.80, 0.98), border * 0.65);
        } else {
            col_2d = starfield(v_uv) * 0.75;
        }
    }

    float morph_s = m * m * (3.0 - 2.0 * m);
    vec3 final_col = mix(col_3d, col_2d, morph_s) * u_night_dim;

    frag_color = vec4(dither_8bit(aces_filmic(final_col)), 1.0);
}
"#;


pub const SOLAR_SYSTEM_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform float u_aspect;
uniform float u_time;
uniform vec3  u_cam_pos;
uniform vec3  u_forward;
uniform vec3  u_right;
uniform vec3  u_up;
uniform vec4  u_planets[8];
uniform float u_night_dim;

vec2 intersect_sphere(vec3 ro, vec3 rd, vec3 center, float radius) {
    vec3 oc = ro - center;
    float b = dot(oc, rd);
    float c = dot(oc, oc) - radius * radius;
    float h = b * b - c;
    if (h < 0.0) return vec2(-1.0);
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

vec3 starfield(vec2 uv) {
    vec3 bg = vec3(0.003, 0.005, 0.010);
    vec2 cell = floor(uv * 210.0);
    vec2 f = fract(uv * 210.0) - 0.5;
    float r = hash12(cell);
    if (r > 0.992) {
        float d = length(f);
        float tw = 0.75 + 0.25 * sin(u_time * (1.5 + r * 5.0) + r * 62.8);
        bg += vec3(0.85, 0.92, 1.0) * smoothstep(0.32, 0.0, d) * tw * 1.3;
    }
    return bg;
}

vec3 planet_color(int i) {
    if (i == 0) return vec3(0.62, 0.60, 0.58);
    if (i == 1) return vec3(0.92, 0.80, 0.54);
    if (i == 2) return vec3(0.22, 0.52, 0.92);
    if (i == 3) return vec3(0.84, 0.34, 0.20);
    if (i == 4) return vec3(0.86, 0.68, 0.48);
    if (i == 5) return vec3(0.90, 0.78, 0.52);
    if (i == 6) return vec3(0.46, 0.84, 0.90);
    return vec3(0.24, 0.44, 0.94);
}

void main() {
    vec2 p = v_uv * 2.0 - 1.0;
    p.x *= u_aspect;
    vec3 rd = normalize(u_forward * 1.85 + u_right * p.x + u_up * p.y);
    vec3 cam_pos = u_cam_pos * 2.6;
    vec3 col = starfield(v_uv);

    if (abs(rd.y) > 0.002) {
        float t_pl = -cam_pos.y / rd.y;
        if (t_pl > 0.0) {
            vec3 pl_p = cam_pos + rd * t_pl;
            float pr_orb = length(pl_p.xz);
            for (int oi = 0; oi < 8; oi++) {
                float or_r = length(u_planets[oi].xz);
                float d_orb = abs(pr_orb - or_r);
                col += vec3(0.18, 0.42, 0.72) * (1.0 - smoothstep(0.0, 0.028, d_orb)) * 0.35;
            }
        }
    }

    float best_t = 1e6;
    float b_sun = dot(cam_pos, rd);
    if (b_sun < 0.0) {
        float d_sun = length(cam_pos - rd * b_sun);
        col += vec3(1.0, 0.68, 0.24) * exp(-d_sun * d_sun * 2.2) * 0.95;
    }
    vec2 hit_sun = intersect_sphere(cam_pos, rd, vec3(0.0), 0.55);
    if (hit_sun.x > 0.0) {
        best_t = hit_sun.x;
        vec3 sp = normalize(cam_pos + rd * hit_sun.x);
        float gran = 0.85 + 0.15 * sin(sp.x * 16.0 + u_time) * cos(sp.z * 14.0 - u_time * 0.7);
        col = vec3(1.0, 0.82, 0.36) * gran * 1.35;
    }

    for (int i = 0; i < 8; i++) {
        vec3 pc = u_planets[i].xyz;
        float pr = u_planets[i].w;
        vec2 hit_p = intersect_sphere(cam_pos, rd, pc, pr);
        if (hit_p.x > 0.0 && hit_p.x < best_t) {
            best_t = hit_p.x;
            vec3 hp = cam_pos + rd * hit_p.x;
            vec3 pn = normalize(hp - pc);
            vec3 to_sun = normalize(-pc);
            float diff = clamp(dot(pn, to_sun), 0.06, 1.0);
            float rim = pow(1.0 - max(dot(pn, -rd), 0.0), 3.0) * 0.25;
            vec3 base_c = planet_color(i);
            if (i == 4) { base_c *= 0.85 + 0.15 * sin(pn.y * 20.0); }
            col = base_c * diff + vec3(0.45, 0.72, 1.0) * rim;
        }
        if (i == 5) {
            vec3 rn = normalize(vec3(0.18, 0.96, 0.20));
            float denom = dot(rd, rn);
            if (abs(denom) > 0.002) {
                float t_r = dot(pc - cam_pos, rn) / denom;
                if (t_r > 0.0 && t_r < best_t) {
                    vec3 rp = cam_pos + rd * t_r;
                    float dist_r = length(rp - pc);
                    if (dist_r > pr * 1.32 && dist_r < pr * 2.35) {
                        float band = 0.65 + 0.35 * sin((dist_r / pr) * 28.0);
                        col = mix(col, vec3(0.88, 0.78, 0.56) * band, 0.82);
                    }
                }
            }
        }
    }
    frag_color = vec4(clamp(col * u_night_dim, 0.0, 1.0), 1.0);
}
"#;

pub struct SolarGlobeRenderer {
    program: glow::Program,
    sys_program: glow::Program,
    earth_day_tex: glow::Texture,
    earth_night_tex: glow::Texture,
    owns_earth_textures: bool,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_earth_day: Option<glow::UniformLocation>,
    u_earth_night: Option<glow::UniformLocation>,
    u_aspect: Option<glow::UniformLocation>,
    u_time: Option<glow::UniformLocation>,
    u_cam_pos: Option<glow::UniformLocation>,
    u_forward: Option<glow::UniformLocation>,
    u_right: Option<glow::UniformLocation>,
    u_up: Option<glow::UniformLocation>,
    u_cam_lat: Option<glow::UniformLocation>,
    u_cam_lon: Option<glow::UniformLocation>,
    u_cam_dist: Option<glow::UniformLocation>,
    u_map_morph: Option<glow::UniformLocation>,
    u_sun_dir: Option<glow::UniformLocation>,
    u_moon_pos: Option<glow::UniformLocation>,
    sys_u_aspect: Option<glow::UniformLocation>,
    sys_u_time: Option<glow::UniformLocation>,
    sys_u_cam_pos: Option<glow::UniformLocation>,
    sys_u_forward: Option<glow::UniformLocation>,
    sys_u_right: Option<glow::UniformLocation>,
    sys_u_up: Option<glow::UniformLocation>,
    sys_u_planets: Option<glow::UniformLocation>,
    sys_u_night_dim: Option<glow::UniformLocation>,
    u_solar_mode: Option<glow::UniformLocation>,
    u_planets: Option<glow::UniformLocation>,
    u_beacon_latlon: Option<glow::UniformLocation>,
    u_beacon_color: Option<glow::UniformLocation>,
    u_shockwave_t: Option<glow::UniformLocation>,
    u_night_dim: Option<glow::UniformLocation>,
    u_prev_gps: Option<glow::UniformLocation>,
    u_arc_progress: Option<glow::UniformLocation>,
    u_target_gps: Option<glow::UniformLocation>,
}

/// Charge une texture ETC2 RGB8 (ex: 1024x512 = 262_144 octets) si présente sur le stockage.
/// Retourne `true` si la texture compressée a été envoyée au GPU.
pub unsafe fn upload_etc2_texture(
    gl: &glow::Context,
    texture: glow::Texture,
    width: i32,
    height: i32,
    expected_bytes: usize,
    paths: &[&str],
    scratch: &mut [u8],
) -> bool {
    if scratch.len() < expected_bytes {
        return false;
    }

    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

    for &p in paths {
        if let Ok(mut f) = File::open(p) {
            if let Ok(read_n) = f.read(&mut scratch[..expected_bytes]) {
                if read_n == expected_bytes {
                    gl.compressed_tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::COMPRESSED_RGB8_ETC2 as i32,
                        width,
                        height,
                        0,
                        expected_bytes as i32,
                        &scratch[..expected_bytes],
                    );
                    log::info!("GAIA-ETC2 : Texture chargée avec succès depuis {}", p);
                    return true;
                }
            }
        }
    }
    false
}

impl SolarGlobeRenderer {
    unsafe fn load_rgb_tex(gl: &glow::Context, tex: glow::Texture, candidates: &[&str]) {
        const RGB_1K: usize = 1024 * 512 * 3;
        const RGB_2K: usize = 2048 * 1024 * 3;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        for &p in candidates {
            if let Ok(bytes) = std::fs::read(p) {
                let (w, h, sz) = if bytes.len() >= RGB_2K {
                    (2048, 1024, RGB_2K)
                } else if bytes.len() >= RGB_1K {
                    (1024, 512, RGB_1K)
                } else {
                    continue;
                };
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGB8 as i32,
                    w,
                    h,
                    0,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    Some(&bytes[..sz]),
                );
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                log::info!("GAIA-SOLAR-RGB : Texture {}x{} chargée depuis {}", w, h, p);
                return;
            }
        }
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        let dummy = vec![12u8; RGB_1K];
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB8 as i32, 1024, 512, 0, glow::RGB, glow::UNSIGNED_BYTE, Some(&dummy));
    }

    unsafe fn load_etc2_tex(gl: &glow::Context, tex: glow::Texture, candidates: &[&str], scratch: &mut [u8]) {
        let loaded = upload_etc2_texture(gl, tex, 1024, 512, EARTH_ETC2_BYTES, candidates, scratch);
        if !loaded {
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.compressed_tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::COMPRESSED_RGB8_ETC2 as i32,
                1024,
                512,
                0,
                EARTH_ETC2_BYTES as i32,
                scratch,
            );
        }
    }

    /// Initialise le shader en réutilisant les textures Terre déjà en VRAM (0 doublon).
    pub unsafe fn new_with_shared_textures(
        gl: &glow::Context,
        earth_day_tex: glow::Texture,
        earth_night_tex: glow::Texture,
    ) -> Result<Self, String> {
        Self::new_inner(gl, Some((earth_day_tex, earth_night_tex)))
    }

    /// Initialise le shader et charge les textures ETC2 Jour & Nuit
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        Self::new_inner(gl, None)
    }

    unsafe fn new_inner(
        gl: &glow::Context,
        shared_earth: Option<(glow::Texture, glow::Texture)>,
    ) -> Result<Self, String> {
        let program = crate::shader_cache::load_or_compile_cached_program(
            gl,
            "solar_worldmap_live",
            SOLAR_GLOBE_VERT,
            SOLAR_WORLDMAP_FRAG,
        );
        let sys_program = crate::shader_cache::load_or_compile_cached_program(
            gl,
            "solar_system_3d",
            SOLAR_GLOBE_VERT,
            SOLAR_SYSTEM_FRAG,
        );

        let owns_earth_textures = shared_earth.is_none();
        let (earth_day_tex, earth_night_tex) = if let Some((d, n)) = shared_earth {
            log::info!("GAIA-SOLAR-GLOBE : Textures Terre partagées avec EarthScreensaver (0 doublon VRAM)");
            (d, n)
        } else {
            let d = gl.create_texture()?;
            let n = gl.create_texture()?;
            let mut scratch = vec![0u8; EARTH_ETC2_BYTES];

            if cfg!(target_os = "android") {
                Self::load_etc2_tex(
                    gl,
                    d,
                    &[
                        "/data/data/org.gaiatv.gaia/files/earth_day_1024x512.etc2",
                        "/sdcard/Android/data/org.gaiatv.gaia/files/earth_day_1024x512.etc2",
                        "/sdcard/Download/earth_day_1024x512.etc2",
                        "src/earth_day_1024x512.etc2",
                    ],
                    &mut scratch,
                );
                scratch.fill(0);
                Self::load_etc2_tex(
                    gl,
                    n,
                    &[
                        "/data/data/org.gaiatv.gaia/files/earth_night_1024x512.etc2",
                        "/sdcard/Android/data/org.gaiatv.gaia/files/earth_night_1024x512.etc2",
                        "/sdcard/Download/earth_night_1024x512.etc2",
                        "src/earth_night_1024x512.etc2",
                    ],
                    &mut scratch,
                );
            } else {
                Self::load_rgb_tex(
                    gl,
                    d,
                    &[
                        "assets/earth_day_2048x1024.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_day_2048x1024.raw_rgb",
                        "assets/earth_day_1024x512.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_day_1024x512.raw_rgb",
                    ],
                );
                Self::load_rgb_tex(
                    gl,
                    n,
                    &[
                        "assets/earth_night_2048x1024.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_night_2048x1024.raw_rgb",
                        "assets/earth_night_1024x512.raw_rgb",
                        "C:/GAIA-TV/gaia-native/assets/earth_night_1024x512.raw_rgb",
                    ],
                );
            }
            (d, n)
        };

        gl.bind_texture(glow::TEXTURE_2D, None);

        let quad: [f32; 24] = [
            -1.0, -1.0, 0.0, 0.0,
             1.0, -1.0, 1.0, 0.0,
             1.0,  1.0, 1.0, 1.0,
            -1.0, -1.0, 0.0, 0.0,
             1.0,  1.0, 1.0, 1.0,
            -1.0,  1.0, 0.0, 1.0,
        ];

        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(quad.as_ptr() as *const u8, quad.len() * 4);
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        gl.bind_vertex_array(None);

        Ok(Self {
            u_earth_day: gl.get_uniform_location(program, "u_earth_day"),
            u_earth_night: gl.get_uniform_location(program, "u_earth_night"),
            u_aspect: gl.get_uniform_location(program, "u_aspect"),
            u_time: gl.get_uniform_location(program, "u_time"),
            u_cam_pos: gl.get_uniform_location(program, "u_cam_pos"),
            u_forward: gl.get_uniform_location(program, "u_forward"),
            u_right: gl.get_uniform_location(program, "u_right"),
            u_up: gl.get_uniform_location(program, "u_up"),
            u_cam_lat: gl.get_uniform_location(program, "u_cam_lat"),
            u_cam_lon: gl.get_uniform_location(program, "u_cam_lon"),
            u_cam_dist: gl.get_uniform_location(program, "u_cam_dist"),
            u_map_morph: gl.get_uniform_location(program, "u_map_morph"),
            u_sun_dir: gl.get_uniform_location(program, "u_sun_dir"),
            u_moon_pos: gl.get_uniform_location(program, "u_moon_pos"),
            u_solar_mode: None,
            u_planets: None,
            sys_u_aspect: gl.get_uniform_location(sys_program, "u_aspect"),
            sys_u_time: gl.get_uniform_location(sys_program, "u_time"),
            sys_u_cam_pos: gl.get_uniform_location(sys_program, "u_cam_pos"),
            sys_u_forward: gl.get_uniform_location(sys_program, "u_forward"),
            sys_u_right: gl.get_uniform_location(sys_program, "u_right"),
            sys_u_up: gl.get_uniform_location(sys_program, "u_up"),
            sys_u_planets: gl.get_uniform_location(sys_program, "u_planets"),
            sys_u_night_dim: gl.get_uniform_location(sys_program, "u_night_dim"),
            u_beacon_latlon: gl.get_uniform_location(program, "u_beacon_latlon"),
            u_beacon_color: gl.get_uniform_location(program, "u_beacon_color"),
            u_shockwave_t: gl.get_uniform_location(program, "u_shockwave_t"),
            u_night_dim: gl.get_uniform_location(program, "u_night_dim"),
            u_prev_gps: gl.get_uniform_location(program, "u_prev_gps"),
            u_arc_progress: gl.get_uniform_location(program, "u_arc_progress"),
            u_target_gps: gl.get_uniform_location(program, "u_target_gps"),
            program,
            sys_program,
            earth_day_tex,
            earth_night_tex,
            owns_earth_textures,
            vao,
            vbo,
        })
    }

    /// Rendu en un seul appel GPU sans allocation par frame
    pub unsafe fn render(
        &self,
        gl: &glow::Context,
        state: &SolarGlobeState,
        aspect: f32,
        elapsed_secs: f32,
    ) {
        let ephem = state.compute_ephemeris();

        gl.disable(glow::DEPTH_TEST);
        gl.use_program(Some(self.program));

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.earth_day_tex));
        if let Some(l) = self.u_earth_day.as_ref() { gl.uniform_1_i32(Some(l), 0); }

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.earth_night_tex));
        if let Some(l) = self.u_earth_night.as_ref() { gl.uniform_1_i32(Some(l), 1); }

        if let Some(l) = self.u_aspect.as_ref() { gl.uniform_1_f32(Some(l), aspect.max(0.1)); }
        if let Some(l) = self.u_time.as_ref() { gl.uniform_1_f32(Some(l), elapsed_secs); }

        let clat = state.pitch.cos();
        let slat = state.pitch.sin();
        let cam_lon = std::f32::consts::FRAC_PI_2 - state.yaw;
        let clon = cam_lon.cos();
        let slon = cam_lon.sin();

        let cam_pos = [
            clat * clon * state.cam_dist,
            slat * state.cam_dist,
            clat * slon * state.cam_dist,
        ];
        let norm_cp = (cam_pos[0] * cam_pos[0] + cam_pos[1] * cam_pos[1] + cam_pos[2] * cam_pos[2]).sqrt().max(0.001);
        let forward = [-cam_pos[0] / norm_cp, -cam_pos[1] / norm_cp, -cam_pos[2] / norm_cp];
        let up_ref = if forward[1].abs() < 0.99 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let right = [
            up_ref[1] * forward[2] - up_ref[2] * forward[1],
            up_ref[2] * forward[0] - up_ref[0] * forward[2],
            up_ref[0] * forward[1] - up_ref[1] * forward[0],
        ];
        let norm_r = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(0.001);
        let right = [right[0] / norm_r, right[1] / norm_r, right[2] / norm_r];
        let up = [
            forward[1] * right[2] - forward[2] * right[1],
            forward[2] * right[0] - forward[0] * right[2],
            forward[0] * right[1] - forward[1] * right[0],
        ];

        if let Some(l) = self.u_cam_pos.as_ref() {
            gl.uniform_3_f32(Some(l), cam_pos[0], cam_pos[1], cam_pos[2]);
        }
        if let Some(l) = self.u_forward.as_ref() {
            gl.uniform_3_f32(Some(l), forward[0], forward[1], forward[2]);
        }
        if let Some(l) = self.u_right.as_ref() {
            gl.uniform_3_f32(Some(l), right[0], right[1], right[2]);
        }
        if let Some(l) = self.u_up.as_ref() {
            gl.uniform_3_f32(Some(l), up[0], up[1], up[2]);
        }

        if matches!(state.mode, SolarViewMode::SolarSystem) {
            gl.use_program(Some(self.sys_program));
            if let Some(l) = self.sys_u_aspect.as_ref() { gl.uniform_1_f32(Some(l), aspect.max(0.1)); }
            if let Some(l) = self.sys_u_time.as_ref() { gl.uniform_1_f32(Some(l), elapsed_secs); }
            if let Some(l) = self.sys_u_cam_pos.as_ref() { gl.uniform_3_f32(Some(l), cam_pos[0], cam_pos[1], cam_pos[2]); }
            if let Some(l) = self.sys_u_forward.as_ref() { gl.uniform_3_f32(Some(l), forward[0], forward[1], forward[2]); }
            if let Some(l) = self.sys_u_right.as_ref() { gl.uniform_3_f32(Some(l), right[0], right[1], right[2]); }
            if let Some(l) = self.sys_u_up.as_ref() { gl.uniform_3_f32(Some(l), up[0], up[1], up[2]); }
            if let Some(l) = self.sys_u_planets.as_ref() {
                let p8 = compute_solar_system_3d(ephem.days_since_j2000);
                let flat: &[f32] = bytemuck::cast_slice(&p8);
                gl.uniform_4_f32_slice(Some(l), flat);
            }
            if let Some(l) = self.sys_u_night_dim.as_ref() { gl.uniform_1_f32(Some(l), state.night_dim); }
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.bind_vertex_array(None);
            return;
        }

        if let Some(l) = self.u_cam_lat.as_ref() { gl.uniform_1_f32(Some(l), state.pitch); }
        if let Some(l) = self.u_cam_lon.as_ref() { gl.uniform_1_f32(Some(l), cam_lon); }
        if let Some(l) = self.u_cam_dist.as_ref() { gl.uniform_1_f32(Some(l), state.cam_dist); }
        if let Some(l) = self.u_map_morph.as_ref() { gl.uniform_1_f32(Some(l), state.map_morph); }
        if let Some(l) = self.u_sun_dir.as_ref() {
            gl.uniform_3_f32(Some(l), ephem.sun_dir[0], ephem.sun_dir[1], ephem.sun_dir[2]);
        }
        if let Some(l) = self.u_moon_pos.as_ref() {
            gl.uniform_3_f32(Some(l), ephem.moon_pos[0], ephem.moon_pos[1], ephem.moon_pos[2]);
        }
        if let Some(l) = self.u_solar_mode.as_ref() {
            let m = if matches!(state.mode, SolarViewMode::SolarSystem) { 1.0 } else { 0.0 };
            gl.uniform_1_f32(Some(l), m);
        }
        if let Some(l) = self.u_planets.as_ref() {
            let p8 = compute_solar_system_3d(ephem.days_since_j2000);
            let flat: &[f32] = bytemuck::cast_slice(&p8);
            gl.uniform_4_f32_slice(Some(l), flat);
        }
        if let Some(l) = self.u_beacon_latlon.as_ref() {
            gl.uniform_2_f32(Some(l), state.beacon_lat_rad, state.beacon_lon_rad);
        }
        if let Some(l) = self.u_beacon_color.as_ref() {
            gl.uniform_3_f32(Some(l), state.beacon_color[0], state.beacon_color[1], state.beacon_color[2]);
        }
        if let Some(l) = self.u_shockwave_t.as_ref() {
            gl.uniform_1_f32(Some(l), state.shockwave_t);
        }
        if let Some(l) = self.u_night_dim.as_ref() {
            gl.uniform_1_f32(Some(l), state.night_dim);
        }
        if let Some(l) = self.u_prev_gps.as_ref() {
            gl.uniform_2_f32(Some(l), state.prev_gps_rad[0], state.prev_gps_rad[1]);
        }
        if let Some(l) = self.u_arc_progress.as_ref() {
            gl.uniform_1_f32(Some(l), state.arc_progress);
        }
        if let Some(l) = self.u_target_gps.as_ref() {
            gl.uniform_2_f32(Some(l), state.beacon_lat_rad, state.beacon_lon_rad);
        }

        gl.bind_vertex_array(Some(self.vao));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
        gl.bind_vertex_array(None);

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_program(self.program);
        gl.delete_program(self.sys_program);
        if self.owns_earth_textures {
            gl.delete_texture(self.earth_day_tex);
            gl.delete_texture(self.earth_night_tex);
        }
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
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

#[derive(Default)]
pub struct SolarGlobeHost {
    pub state: SolarGlobeState,
    pub hud_buf: SolarHudBannerBuf,
    pub renderer: Option<SolarGlobeRenderer>,
}


impl SolarGlobeHost {
    /// À appeler une fois lors de l'initialisation OpenGL ES 3.2
    pub unsafe fn init_gl(&mut self, gl: &glow::Context) {
        if self.renderer.is_none() {
            match SolarGlobeRenderer::new(gl) {
                Ok(r) => self.renderer = Some(r),
                Err(e) => log::error!("SOLAR_GLOBE init error: {}", e),
            }
        }
    }

    /// À appeler à chaque frame dans la boucle principale (0 allocation)
    pub unsafe fn render_and_queue_hud<FText>(
        &mut self,
        gl: &glow::Context,
        dt_secs: f32,
        elapsed_secs: f32,
        vp_w: f32,
        vp_h: f32,
        mut draw_text_fn: FText,
    ) where
        FText: FnMut(&str, f32, f32, f32, [f32; 4]),
    {
        if !self.state.active {
            return;
        }
        let Some(ref renderer) = self.renderer else {
            return;
        };

        self.state.tick(dt_secs);
        let ephem = self.state.compute_ephemeris();
        self.hud_buf.sync(&self.state, &ephem);

        let aspect = if vp_h > 1.0 { vp_w / vp_h } else { 16.0 / 9.0 };
        renderer.render(gl, &self.state, aspect, elapsed_secs);

        // Bandeau HUD léger en mélange alpha standard (0 discard, HSR préservé)
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        draw_text_fn(
            self.hud_buf.top_line(),
            vp_w * 0.05,
            vp_h * 0.06,
            1.15,
            [0.96, 0.94, 0.88, 0.98],
        );
        draw_text_fn(
            self.hud_buf.sub_line(),
            vp_w * 0.05,
            vp_h * 0.11,
            0.90,
            [0.92, 0.72, 0.34, 0.95],
        );
    }

    pub unsafe fn cleanup_gl(&mut self, gl: &glow::Context) {
        if let Some(r) = self.renderer.take() {
            r.destroy(gl);
        }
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

pub unsafe fn render_solar_hud<FText>(
    gl: &glow::Context,
    batcher: &mut crate::renderer::ZeroAllocUiBatcher,
    state: &SolarGlobeState,
    hud_banner: &mut SolarHudBannerBuf,
    vp_w: f32,
    vp_h: f32,
    mut draw_text_fn: FText,
) where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    use core::fmt::Write;
    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;
    let country = &COUNTRIES[state.selected_country_idx % COUNTRIES.len()];
    let ephem = state.compute_ephemeris();
    hud_banner.sync(state, &ephem);

    batcher.begin();

    // 1. Carte en verre en haut à gauche (Aérospatial VisionOS Cyan/Or)
    let card_x = 48.0 * sx;
    let card_y = 48.0 * sy;
    let card_w = 540.0 * sx;
    let card_h = 302.0 * sy;
    // Fond verre nocturne éthéré avec liseré cyan céleste
    batcher.push_px_quad(card_x, card_y, card_w, card_h, vp_w, vp_h, [0.012, 0.022, 0.045, 0.84]);
    batcher.push_px_quad(card_x, card_y, card_w, 2.0 * sy, vp_w, vp_h, [0.35, 0.82, 1.0, 0.88]);
    batcher.push_px_quad(card_x, card_y + card_h - 1.5 * sy, card_w, 1.5 * sy, vp_w, vp_h, [0.18, 0.45, 0.70, 0.35]);
    batcher.push_px_quad(card_x, card_y, 1.5 * sx, card_h, vp_w, vp_h, [0.22, 0.52, 0.78, 0.50]);
    batcher.push_px_quad(card_x + card_w - 1.5 * sx, card_y, 1.5 * sx, card_h, vp_w, vp_h, [0.22, 0.52, 0.78, 0.50]);

    // 2. Réticule central aérospatial élégant (Viseur orbital avec fenêtre centrale libre)
    let cx = vp_w * 0.5;
    let cy = vp_h * 0.5;
    let reticle_r = 22.0 * sy;
    let th = 1.8 * sy;
    let gap = 7.0 * sy;
    batcher.push_px_quad(cx - reticle_r, cy - th * 0.5, reticle_r - gap, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);
    batcher.push_px_quad(cx + gap, cy - th * 0.5, reticle_r - gap, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);
    batcher.push_px_quad(cx - th * 0.5, cy - reticle_r, th, reticle_r - gap, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);
    batcher.push_px_quad(cx - th * 0.5, cy + gap, th, reticle_r - gap, vp_w, vp_h, [0.35, 0.85, 1.0, 0.80]);

    // 3. Barre de commandes en bas
    let bar_h = 44.0 * sy;
    let bar_y = vp_h - bar_h - 28.0 * sy;
    let bar_w = 1140.0 * sx;
    let bar_x = (vp_w - bar_w) * 0.5;
    batcher.push_px_quad(bar_x, bar_y, bar_w, bar_h, vp_w, vp_h, [0.012, 0.022, 0.045, 0.80]);
    batcher.push_px_quad(bar_x, bar_y, bar_w, 1.5 * sy, vp_w, vp_h, [0.30, 0.75, 1.0, 0.65]);

    // 3b. Panneau droit : Planètes visibles dans le ciel de Québec ce soir
    let rc_w = 310.0 * sx;
    let rc_h = 204.0 * sy;
    let rc_x = vp_w - rc_w - 48.0 * sx;
    let rc_y = 48.0 * sy;
    batcher.push_px_quad(rc_x, rc_y, rc_w, rc_h, vp_w, vp_h, [0.012, 0.022, 0.045, 0.80]);
    batcher.push_px_quad(rc_x, rc_y, rc_w, 2.0 * sy, vp_w, vp_h, [0.96, 0.78, 0.36, 0.82]);

    batcher.flush(gl);

    // Textes HUD (zéro allocation via SolarHudBannerBuf + SolarStackBuf)
    draw_text_fn(hud_banner.sub_line(), card_x + 24.0 * sx, card_y + 24.0 * sy, 0.90, [0.92, 0.72, 0.34, 0.95]);

    // Nom du pays & capitale via top_line ou nom direct
    draw_text_fn(country.name, card_x + 24.0 * sx, card_y + 58.0 * sy, 1.4, [1.0, 1.0, 1.0, 0.98]);

    // Ligne top_line complète synchronisée
    draw_text_fn(hud_banner.top_line(), card_x + 24.0 * sx, card_y + 104.0 * sy, 0.95, [0.80, 0.84, 0.92, 0.88]);

    // Coordonnées GPS formatées
    let lat_s = if country.lat_deg >= 0.0 { 'N' } else { 'S' };
    let lon_s = if country.lon_deg >= 0.0 { 'E' } else { 'O' };
    let mut gps_buf = SolarStackBuf::<64>::new();
    let _ = write!(gps_buf, "Repère : {:.2}°{}, {:.2}°{}", country.lat_deg.abs(), lat_s, country.lon_deg.abs(), lon_s);
    draw_text_fn(gps_buf.as_str(), card_x + 24.0 * sx, card_y + 138.0 * sy, 0.95, [0.70, 0.75, 0.85, 0.80]);

    // Heure locale estimée
    let unix_secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let local_secs = unix_secs + (country.utc_offset_hours as i64 * 3600);
    let hour = ((local_secs / 3600) % 24).rem_euclid(24);
    let min = ((local_secs / 60) % 60).rem_euclid(60);
    let mut time_buf = SolarStackBuf::<64>::new();
    let _ = write!(time_buf, "Heure locale : {:02}h{:02} (UTC{:+})", hour, min, country.utc_offset_hours);
    draw_text_fn(time_buf.as_str(), card_x + 24.0 * sx, card_y + 172.0 * sy, 0.95, [0.4, 0.9, 0.6, 0.90]);

    // Distance et zoom
    let mut zoom_buf = SolarStackBuf::<64>::new();
    let _ = write!(zoom_buf, "Caméra : {:.2} R · Pays : {}/{}", state.cam_dist, state.selected_country_idx + 1, COUNTRIES.len());
    draw_text_fn(zoom_buf.as_str(), card_x + 24.0 * sx, card_y + 204.0 * sy, 0.85, [0.55, 0.60, 0.70, 0.75]);

    // Télémétrie ISS & Phase Lunaire en direct
    let iss_lat = ephem.iss_dir[1].clamp(-1.0, 1.0).asin().to_degrees();
    let iss_lon = ephem.iss_dir[2].atan2(ephem.iss_dir[0]).to_degrees();
    let iss_ns = if iss_lat >= 0.0 { 'N' } else { 'S' };
    let iss_ew = if iss_lon >= 0.0 { 'E' } else { 'O' };
    let mut iss_buf = SolarStackBuf::<80>::new();
    let _ = write!(iss_buf, "ISS : {:.1}°{}, {:.1}°{} · Lune : {:.0}%", iss_lat.abs(), iss_ns, iss_lon.abs(), iss_ew, ephem.moon_illumination * 100.0);
    draw_text_fn(iss_buf.as_str(), card_x + 24.0 * sx, card_y + 234.0 * sy, 0.85, [0.45, 0.85, 1.0, 0.88]);

    // Planète la plus haute dans le ciel de Québec ce soir (éphéméride J2000 réelle) + prochain passage ISS
    let h_utc = ((unix_secs % 86_400) as f64) / 3600.0;
    let planets = compute_planets_quebec(ephem.days_since_j2000, h_utc);
    let (iss_next_min, iss_next_el) = predict_next_iss_pass_quebec(ephem.days_since_j2000);
    let mut best_p = planets[3]; // Jupiter par défaut
    for &pl in &planets {
        if pl.alt_quebec_deg > best_p.alt_quebec_deg {
            best_p = pl;
        }
    }
    let city_cfg = crate::city_config::get();
    let mut sky_buf = SolarStackBuf::<96>::new();
    if best_p.visible_above_horizon {
        let _ = write!(sky_buf, "Ciel {} : {} ({:.0}°) · ISS +{}m ({:.0}°)", city_cfg.name(), best_p.name, best_p.alt_quebec_deg, iss_next_min, iss_next_el);
    } else {
        let _ = write!(sky_buf, "Ciel {} : {} ({:.2} UA) · ISS +{}m ({:.0}°)", city_cfg.name(), best_p.name, best_p.dist_au, iss_next_min, iss_next_el);
    }
    draw_text_fn(sky_buf.as_str(), card_x + 24.0 * sx, card_y + 266.0 * sy, 0.85, [1.0, 0.88, 0.52, 0.92]);

    // Panneau droit : Top planètes observables pour la ville active ce soir
    let mut hdr_buf = SolarStackBuf::<64>::new();
    let _ = write!(hdr_buf, "CIEL {} · PLANETES", city_cfg.name().to_uppercase());
    draw_text_fn(hdr_buf.as_str(), rc_x + 18.0 * sx, rc_y + 22.0 * sy, 0.85, [0.96, 0.78, 0.36, 0.95]);
    for (row_i, &pl) in planets.iter().enumerate().take(5) {
        let mut pbuf = SolarStackBuf::<64>::new();
        let st_txt = if pl.visible_above_horizon { "VIS" } else { "---" };
        let _ = write!(pbuf, "{:<8} {:>4.0} deg  {:.2} UA  {}", pl.name, pl.alt_quebec_deg, pl.dist_au, st_txt);
        let pcol = if pl.visible_above_horizon { [0.55, 0.95, 0.75, 0.95] } else { [0.65, 0.70, 0.80, 0.65] };
        draw_text_fn(pbuf.as_str(), rc_x + 18.0 * sx, rc_y + (54.0 + (row_i as f32) * 28.0) * sy, 0.82, pcol);
    }

    // Légende de commandes en bas
    let legend = "D-Pad : Pivoter · LT / RT : Zoom · LB / RB : Pays Précédent / Suivant · RETOUR : Quitter";
    draw_text_fn(legend, bar_x + 36.0 * sx, bar_y + 16.0 * sy, 0.95, [0.85, 0.88, 0.95, 0.90]);

    // --- 4. Projection 3D et affichage des Capitales Mondiales visibles sur l'hémisphère face caméra ---
    let aspect = if vp_h > 1.0 { vp_w / vp_h } else { 16.0 / 9.0 };
    let cam_lat = state.pitch;
    let cam_lon = std::f32::consts::FRAC_PI_2 - state.yaw;
    let clat = cam_lat.cos();
    let slat = cam_lat.sin();
    let clon = cam_lon.cos();
    let slon = cam_lon.sin();

    let cam_pos = [
        clat * clon * state.cam_dist,
        slat * state.cam_dist,
        clat * slon * state.cam_dist,
    ];

    let norm_cp = (cam_pos[0] * cam_pos[0] + cam_pos[1] * cam_pos[1] + cam_pos[2] * cam_pos[2]).sqrt().max(0.001);
    let forward = [-cam_pos[0] / norm_cp, -cam_pos[1] / norm_cp, -cam_pos[2] / norm_cp];

    let up_ref = if forward[1].abs() < 0.99 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };

    let right = [
        up_ref[1] * forward[2] - up_ref[2] * forward[1],
        up_ref[2] * forward[0] - up_ref[0] * forward[2],
        up_ref[0] * forward[1] - up_ref[1] * forward[0],
    ];
    let norm_r = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(0.001);
    let right = [right[0] / norm_r, right[1] / norm_r, right[2] / norm_r];

    let up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];

    #[derive(Clone, Copy)]
    struct VisCity {
        sx: f32,
        sy: f32,
        is_sel: bool,
        name: &'static str,
        facing: f32,
    }
    let mut vis_cities = [VisCity { sx: 0.0, sy: 0.0, is_sel: false, name: "", facing: 0.0 }; 24];
    let mut vis_cnt = 0usize;
    let sel_idx = state.selected_country_idx % COUNTRIES.len();
    let is_flat_map = state.map_morph > 0.5;

    for (i, c) in COUNTRIES.iter().enumerate() {
        if is_flat_map {
            // Positionnement exact sur le planisphère équirectangulaire
            let map_uv_x = (c.lon_deg + 180.0) / 360.0;
            let map_uv_y = (90.0 - c.lat_deg) / 180.0;
            let sx_pos = (0.06 + map_uv_x * 0.88) * vp_w;
            let sy_pos = (0.12 + map_uv_y * 0.76) * vp_h;

            let inside_bar = sy_pos > bar_y;

            if !inside_bar && sx_pos >= 40.0 * sx && sx_pos <= (vp_w - 80.0 * sx) && sy_pos >= 40.0 * sy && sy_pos <= (vp_h - 40.0 * sy) {
                vis_cities[vis_cnt] = VisCity {
                    sx: sx_pos,
                    sy: sy_pos,
                    is_sel: i == sel_idx,
                    name: c.short_capital(),
                    facing: 1.0,
                };
                vis_cnt += 1;
            }
        } else {
            let lat_r = c.lat_deg.to_radians();
            let lon_r = c.lon_deg.to_radians();
            let cl = lat_r.cos();
            let p = [cl * lon_r.cos(), lat_r.sin(), cl * lon_r.sin()];

            let to_cam = [cam_pos[0] - p[0], cam_pos[1] - p[1], cam_pos[2] - p[2]];
            let dot_face = p[0] * to_cam[0] + p[1] * to_cam[1] + p[2] * to_cam[2];

            if dot_face > 0.18 {
                let v = [p[0] - cam_pos[0], p[1] - cam_pos[1], p[2] - cam_pos[2]];
                let depth = v[0] * forward[0] + v[1] * forward[1] + v[2] * forward[2];
                if depth > 0.1 {
                    let vx = v[0] * right[0] + v[1] * right[1] + v[2] * right[2];
                    let vy = v[0] * up[0] + v[1] * up[1] + v[2] * up[2];
                    let px = (vx / depth) * 1.85;
                    let py = (vy / depth) * 1.85;

                    let ndc_x = px / aspect;
                    let ndc_y = py;

                    let sx_pos = (ndc_x * 0.5 + 0.5) * vp_w;
                    let sy_pos = (0.5 - ndc_y * 0.5) * vp_h;

                    let inside_hud_card = sx_pos < (card_x + card_w + 20.0 * sx) && sy_pos < (card_y + card_h + 20.0 * sy);
                    let inside_bar = sy_pos > bar_y;

                    if !inside_hud_card && !inside_bar && sx_pos >= 40.0 * sx && sx_pos <= (vp_w - 140.0 * sx) && sy_pos >= 40.0 * sy && sy_pos <= (vp_h - 40.0 * sy) {
                        vis_cities[vis_cnt] = VisCity {
                            sx: sx_pos,
                            sy: sy_pos,
                            is_sel: i == sel_idx,
                            name: c.short_capital(),
                            facing: dot_face,
                        };
                        vis_cnt += 1;
                    }
                }
            }
        }
    }

    if vis_cnt > 0 {
        batcher.begin();
        for city in &vis_cities[..vis_cnt] {
            let alpha = (((city.facing.clamp(0.20, 0.70) - 0.20) / 0.50).clamp(0.0, 1.0)).max(0.55);
            if city.is_sel {
                let s = 16.0 * sy;
                let th = 1.6 * sy;
                // Anneau orbital cyan/or autour de la capitale cible
                batcher.push_px_quad(city.sx - s * 0.5, city.sy - s * 0.5, s, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                batcher.push_px_quad(city.sx - s * 0.5, city.sy + s * 0.5 - th, s, th, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                batcher.push_px_quad(city.sx - s * 0.5, city.sy - s * 0.5, th, s, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                batcher.push_px_quad(city.sx + s * 0.5 - th, city.sy - s * 0.5, th, s, vp_w, vp_h, [0.35, 0.85, 1.0, 0.95 * alpha]);
                // Point central doré lumineux
                let c_sz = 5.0 * sy;
                batcher.push_px_quad(city.sx - c_sz * 0.5, city.sy - c_sz * 0.5, c_sz, c_sz, vp_w, vp_h, [1.0, 0.90, 0.40, 1.0 * alpha]);
            } else {
                let s = 6.0 * sy;
                batcher.push_px_quad(city.sx - s * 0.5 + 1.0, city.sy - s * 0.5 + 1.0, s, s, vp_w, vp_h, [0.0, 0.0, 0.0, 0.70 * alpha]);
                batcher.push_px_quad(city.sx - s * 0.5, city.sy - s * 0.5, s, s, vp_w, vp_h, [0.85, 0.92, 1.0, 0.95 * alpha]);
                let c_sz = 2.5 * sy;
                batcher.push_px_quad(city.sx - c_sz * 0.5, city.sy - c_sz * 0.5, c_sz, c_sz, vp_w, vp_h, [1.0, 1.0, 1.0, 1.0 * alpha]);
            }
        }
        batcher.flush(gl);

        if is_flat_map {
            let iss_d = compute_iss_unit_dir(ephem.days_since_j2000);
            let iss_lat = iss_d[1].clamp(-1.0, 1.0).asin().to_degrees();
            let iss_lon = iss_d[2].atan2(iss_d[0]).to_degrees();
            let ix = (0.06 + ((iss_lon + 180.0) / 360.0) * 0.88) * vp_w;
            let iy = (0.12 + ((90.0 - iss_lat) / 180.0) * 0.76) * vp_h;
            batcher.begin();
            let sz = 12.0 * sy;
            batcher.push_px_quad(ix - sz * 0.5, iy - sz * 0.5, sz, sz, vp_w, vp_h, [0.35, 0.96, 0.78, 0.95]);
            batcher.flush(gl);
            draw_text_fn("ISS", ix + 10.0 * sx, iy - 8.0 * sy, 0.78, [0.40, 0.98, 0.82, 0.98]);
        }

        let mut placed = [(0.0f32, 0.0f32); 24];
        let mut placed_cnt = 0usize;
        for city in vis_cities.iter().take(vis_cnt) {
            let alpha = (((city.facing.clamp(0.20, 0.70) - 0.20) / 0.50).clamp(0.0, 1.0)).max(0.55);
            let mut tx = city.sx + 8.0 * sx;
            let mut ty = city.sy - 8.0 * sy;
            let candidates = [
                (city.sx + 8.0 * sx, city.sy - 8.0 * sy),
                (city.sx + 8.0 * sx, city.sy + 14.0 * sy),
                (city.sx - 68.0 * sx, city.sy - 8.0 * sy),
                (city.sx + 8.0 * sx, city.sy - 26.0 * sy),
                (city.sx + 8.0 * sx, city.sy + 30.0 * sy),
            ];
            for &(cx_t, cy_t) in &candidates {
                let mut collides = false;
                for &(px_t, py_t) in &placed[..placed_cnt] {
                    if (cx_t - px_t).abs() < 84.0 * sx && (cy_t - py_t).abs() < 20.0 * sy {
                        collides = true;
                        break;
                    }
                }
                if !collides {
                    tx = cx_t;
                    ty = cy_t;
                    break;
                }
            }
            if placed_cnt < placed.len() {
                placed[placed_cnt] = (tx, ty);
                placed_cnt += 1;
            }
            draw_text_fn(city.name, tx + 1.5 * sx, ty + 1.5 * sy, 0.80, [0.0, 0.0, 0.0, 0.90 * alpha]);
            let col = if city.is_sel {
                [1.0, 0.90, 0.35, 1.0 * alpha]
            } else {
                [0.96, 0.94, 0.88, 0.92 * alpha]
            };
            draw_text_fn(city.name, tx, ty, 0.80, col);
        }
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
}

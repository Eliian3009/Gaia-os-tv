//! GAIA-TV OS — Cycle Solaire Réel & Saisons sur Québec (46.8139° N, -71.2080° W)
//! Utilise l'heure système réelle, l'éphéméride solaire saisonnière et la couverture nuageuse Open-Meteo.
//! Zéro simulation, zéro allocation dynamique par frame.

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPhase {
    Dawn = 0,
    Morning = 1,
    Zenith = 2,
    GoldenHour = 3,
    Sunset = 4,
    BlueHour = 5,
    MidnightStar = 6,
    DeepNight = 7,
}

#[derive(Clone, Copy, Debug)]
pub struct DayAtmosphere {
    pub idx_a: usize,
    pub idx_b: usize,
    pub phase: DayPhase,
    pub next_phase: DayPhase,
    pub blend_t: f32,
    pub hour_f: f32,
    pub day_of_year: u16,
    pub solar_elevation_deg: f32,
    pub insolation_factor: f32,
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_pos_uv: [f32; 2],
    pub star_alpha: f32,
    pub glass_tint: [f32; 4],
    pub glass_border: [f32; 3],
    pub exposure: f32,
    pub sunrise_local_h: f32,
    pub solar_noon_local_h: f32,
    pub sunset_local_h: f32,
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

#[inline]
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
        lerp(a[3], b[3], t),
    ]
}

#[derive(Clone, Copy)]
pub struct DiurnalSlot {
    pub hour: f32,
    pub file: &'static str,
    pub label: &'static str,
    pub glass_tint: [f32; 4],
    pub sun_pos_uv: [f32; 2],
    pub sun_color: [f32; 3],
    pub exposure: f32,
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
}

// Voile léger (alpha 0.10..0.18) sur 26 phases diurnes (13 clés + 13 intermédiaires)
// 52 jalons : 13 clés primaires + 39 clés physiques ré-éclairées
pub const DIURNAL_PHASES: [DiurnalSlot; 52] = [
    DiurnalSlot { hour:  1.50, file: "00_01h30.ktx", label: "01h30 · Nuit Québec", glass_tint: [0.06, 0.08, 0.14, 0.16], sun_pos_uv: [0.45, 0.82], sun_color: [0.85, 0.90, 1.00], exposure: 0.65, sky_top: [0.015, 0.025, 0.065], sky_horizon: [0.035, 0.055, 0.120] },
    DiurnalSlot { hour:  2.12, file: "00a.ktx", label: "02h07 · Nuit Profonde", glass_tint: [0.07, 0.09, 0.15, 0.16], sun_pos_uv: [0.41, 0.79], sun_color: [0.86, 0.90, 0.95], exposure: 0.67, sky_top: [0.016, 0.028, 0.070], sky_horizon: [0.039, 0.060, 0.130] },
    DiurnalSlot { hour:  2.75, file: "00b_02h45.ktx", label: "02h45 · Nuit Profonde", glass_tint: [0.07, 0.09, 0.16, 0.15], sun_pos_uv: [0.38, 0.76], sun_color: [0.88, 0.89, 0.90], exposure: 0.69, sky_top: [0.018, 0.030, 0.075], sky_horizon: [0.043, 0.065, 0.140] },
    DiurnalSlot { hour:  3.38, file: "00c.ktx", label: "03h23 · Nuit Profonde", glass_tint: [0.07, 0.10, 0.17, 0.15], sun_pos_uv: [0.34, 0.73], sun_color: [0.89, 0.89, 0.85], exposure: 0.70, sky_top: [0.019, 0.033, 0.080], sky_horizon: [0.046, 0.070, 0.150] },
    DiurnalSlot { hour:  4.00, file: "01_04h00.ktx", label: "04h00 · Fin de Nuit", glass_tint: [0.08, 0.10, 0.18, 0.15], sun_pos_uv: [0.30, 0.70], sun_color: [0.90, 0.88, 0.80], exposure: 0.72, sky_top: [0.020, 0.035, 0.085], sky_horizon: [0.050, 0.075, 0.160] },
    DiurnalSlot { hour:  4.50, file: "01a.ktx", label: "04h30 · Pré-Aube", glass_tint: [0.10, 0.11, 0.19, 0.14], sun_pos_uv: [0.28, 0.67], sun_color: [0.93, 0.85, 0.74], exposure: 0.77, sky_top: [0.035, 0.049, 0.119], sky_horizon: [0.175, 0.136, 0.195] },
    DiurnalSlot { hour:  5.00, file: "01b_05h00.ktx", label: "05h00 · Pré-Aube", glass_tint: [0.12, 0.12, 0.20, 0.14], sun_pos_uv: [0.25, 0.63], sun_color: [0.95, 0.82, 0.67], exposure: 0.82, sky_top: [0.050, 0.062, 0.152], sky_horizon: [0.300, 0.198, 0.230] },
    DiurnalSlot { hour:  5.50, file: "01c.ktx", label: "05h30 · Pré-Aube", glass_tint: [0.14, 0.13, 0.21, 0.13], sun_pos_uv: [0.23, 0.59], sun_color: [0.97, 0.79, 0.60], exposure: 0.87, sky_top: [0.065, 0.076, 0.186], sky_horizon: [0.425, 0.259, 0.265] },
    DiurnalSlot { hour:  6.00, file: "02_06h00.ktx", label: "06h00 · Aube Québec", glass_tint: [0.16, 0.14, 0.22, 0.12], sun_pos_uv: [0.20, 0.56], sun_color: [1.00, 0.76, 0.54], exposure: 0.92, sky_top: [0.080, 0.090, 0.220], sky_horizon: [0.550, 0.320, 0.300] },
    DiurnalSlot { hour:  6.38, file: "02a.ktx", label: "06h23 · Premiers Rayons", glass_tint: [0.15, 0.14, 0.22, 0.12], sun_pos_uv: [0.22, 0.59], sun_color: [1.00, 0.79, 0.57], exposure: 0.94, sky_top: [0.090, 0.112, 0.265], sky_horizon: [0.625, 0.370, 0.315] },
    DiurnalSlot { hour:  6.75, file: "02b_06h45.ktx", label: "06h45 · Premiers Rayons", glass_tint: [0.15, 0.15, 0.22, 0.12], sun_pos_uv: [0.24, 0.62], sun_color: [1.00, 0.81, 0.60], exposure: 0.95, sky_top: [0.100, 0.135, 0.310], sky_horizon: [0.700, 0.420, 0.330] },
    DiurnalSlot { hour:  7.12, file: "02c.ktx", label: "07h07 · Premiers Rayons", glass_tint: [0.15, 0.15, 0.22, 0.11], sun_pos_uv: [0.26, 0.65], sun_color: [1.00, 0.83, 0.62], exposure: 0.96, sky_top: [0.110, 0.158, 0.355], sky_horizon: [0.775, 0.470, 0.345] },
    DiurnalSlot { hour:  7.50, file: "03_07h30.ktx", label: "07h30 · Lever Solaire", glass_tint: [0.14, 0.15, 0.22, 0.11], sun_pos_uv: [0.28, 0.68], sun_color: [1.00, 0.86, 0.65], exposure: 0.98, sky_top: [0.120, 0.180, 0.400], sky_horizon: [0.850, 0.520, 0.360] },
    DiurnalSlot { hour:  7.88, file: "03a.ktx", label: "07h53 · Matin Clair", glass_tint: [0.13, 0.15, 0.21, 0.11], sun_pos_uv: [0.31, 0.71], sun_color: [1.00, 0.88, 0.69], exposure: 0.99, sky_top: [0.115, 0.215, 0.475], sky_horizon: [0.787, 0.580, 0.500] },
    DiurnalSlot { hour:  8.25, file: "03b_08h15.ktx", label: "08h15 · Matin Clair", glass_tint: [0.12, 0.15, 0.21, 0.10], sun_pos_uv: [0.33, 0.73], sun_color: [1.00, 0.91, 0.74], exposure: 1.01, sky_top: [0.110, 0.250, 0.550], sky_horizon: [0.725, 0.640, 0.640] },
    DiurnalSlot { hour:  8.62, file: "03c.ktx", label: "08h37 · Matin Clair", glass_tint: [0.11, 0.14, 0.21, 0.10], sun_pos_uv: [0.35, 0.76], sun_color: [1.00, 0.93, 0.78], exposure: 1.02, sky_top: [0.105, 0.285, 0.625], sky_horizon: [0.662, 0.700, 0.780] },
    DiurnalSlot { hour:  9.00, file: "04_09h00.ktx", label: "09h00 · Matinée Québec", glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.38, 0.78], sun_color: [1.00, 0.95, 0.82], exposure: 1.04, sky_top: [0.100, 0.320, 0.700], sky_horizon: [0.600, 0.760, 0.920] },
    DiurnalSlot { hour:  9.75, file: "04a.ktx", label: "09h45 · Montée Solaire", glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.41, 0.81], sun_color: [1.00, 0.96, 0.84], exposure: 1.06, sky_top: [0.095, 0.328, 0.715], sky_horizon: [0.605, 0.770, 0.930] },
    DiurnalSlot { hour: 10.50, file: "04b_10h30.ktx", label: "10h30 · Montée Solaire", glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.44, 0.83], sun_color: [1.00, 0.97, 0.87], exposure: 1.08, sky_top: [0.090, 0.335, 0.730], sky_horizon: [0.610, 0.780, 0.940] },
    DiurnalSlot { hour: 11.25, file: "04c.ktx", label: "11h15 · Montée Solaire", glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.47, 0.85], sun_color: [1.00, 0.97, 0.90], exposure: 1.10, sky_top: [0.085, 0.342, 0.745], sky_horizon: [0.615, 0.790, 0.950] },
    DiurnalSlot { hour: 12.00, file: "05_12h00.ktx", label: "12h00 · Zénith Solaire", glass_tint: [0.10, 0.14, 0.20, 0.10], sun_pos_uv: [0.50, 0.88], sun_color: [1.00, 0.98, 0.92], exposure: 1.12, sky_top: [0.080, 0.350, 0.760], sky_horizon: [0.620, 0.800, 0.960] },
    DiurnalSlot { hour: 12.56, file: "05a.ktx", label: "12h34 · Haut Soleil", glass_tint: [0.11, 0.14, 0.20, 0.10], sun_pos_uv: [0.53, 0.86], sun_color: [1.00, 0.96, 0.89], exposure: 1.10, sky_top: [0.083, 0.347, 0.755], sky_horizon: [0.615, 0.795, 0.955] },
    DiurnalSlot { hour: 13.13, file: "05b_13h08.ktx", label: "13h08 · Haut Soleil", glass_tint: [0.11, 0.14, 0.20, 0.10], sun_pos_uv: [0.56, 0.84], sun_color: [1.00, 0.95, 0.85], exposure: 1.09, sky_top: [0.085, 0.345, 0.750], sky_horizon: [0.610, 0.790, 0.950] },
    DiurnalSlot { hour: 13.69, file: "05c.ktx", label: "13h41 · Haut Soleil", glass_tint: [0.11, 0.14, 0.20, 0.10], sun_pos_uv: [0.59, 0.82], sun_color: [1.00, 0.94, 0.82], exposure: 1.08, sky_top: [0.087, 0.343, 0.745], sky_horizon: [0.605, 0.785, 0.945] },
    DiurnalSlot { hour: 14.25, file: "06_14h15.ktx", label: "14h15 · Après-Midi Québec", glass_tint: [0.12, 0.14, 0.20, 0.10], sun_pos_uv: [0.62, 0.80], sun_color: [1.00, 0.92, 0.78], exposure: 1.06, sky_top: [0.090, 0.340, 0.740], sky_horizon: [0.600, 0.780, 0.940] },
    DiurnalSlot { hour: 14.81, file: "06a.ktx", label: "14h49 · Fin d'Après-Midi", glass_tint: [0.13, 0.14, 0.20, 0.11], sun_pos_uv: [0.65, 0.77], sun_color: [1.00, 0.90, 0.70], exposure: 1.04, sky_top: [0.103, 0.325, 0.705], sky_horizon: [0.650, 0.745, 0.810] },
    DiurnalSlot { hour: 15.38, file: "06b_15h22.ktx", label: "15h23 · Fin d'Après-Midi", glass_tint: [0.14, 0.14, 0.20, 0.11], sun_pos_uv: [0.67, 0.74], sun_color: [1.00, 0.87, 0.62], exposure: 1.02, sky_top: [0.115, 0.310, 0.670], sky_horizon: [0.700, 0.710, 0.680] },
    DiurnalSlot { hour: 15.94, file: "06c.ktx", label: "15h56 · Fin d'Après-Midi", glass_tint: [0.14, 0.14, 0.20, 0.11], sun_pos_uv: [0.69, 0.71], sun_color: [1.00, 0.84, 0.53], exposure: 1.00, sky_top: [0.128, 0.295, 0.635], sky_horizon: [0.750, 0.675, 0.550] },
    DiurnalSlot { hour: 16.50, file: "07_16h30.ktx", label: "16h30 · Lumière Basse", glass_tint: [0.15, 0.14, 0.20, 0.12], sun_pos_uv: [0.72, 0.68], sun_color: [1.00, 0.82, 0.45], exposure: 0.98, sky_top: [0.140, 0.280, 0.600], sky_horizon: [0.800, 0.640, 0.420] },
    DiurnalSlot { hour: 16.81, file: "07a.ktx", label: "16h49 · Heure Dorée", glass_tint: [0.15, 0.14, 0.21, 0.12], sun_pos_uv: [0.73, 0.66], sun_color: [1.00, 0.78, 0.43], exposure: 0.96, sky_top: [0.150, 0.260, 0.570], sky_horizon: [0.830, 0.600, 0.375] },
    DiurnalSlot { hour: 17.13, file: "07b_17h08.ktx", label: "17h08 · Heure Dorée", glass_tint: [0.16, 0.14, 0.21, 0.12], sun_pos_uv: [0.75, 0.64], sun_color: [1.00, 0.75, 0.42], exposure: 0.94, sky_top: [0.160, 0.240, 0.540], sky_horizon: [0.860, 0.560, 0.330] },
    DiurnalSlot { hour: 17.44, file: "07c.ktx", label: "17h26 · Heure Dorée", glass_tint: [0.17, 0.14, 0.21, 0.13], sun_pos_uv: [0.77, 0.62], sun_color: [1.00, 0.72, 0.40], exposure: 0.92, sky_top: [0.170, 0.220, 0.510], sky_horizon: [0.890, 0.520, 0.285] },
    DiurnalSlot { hour: 17.75, file: "08_17h45.ktx", label: "17h45 · Déclin Solaire", glass_tint: [0.17, 0.14, 0.22, 0.13], sun_pos_uv: [0.78, 0.60], sun_color: [1.00, 0.68, 0.38], exposure: 0.90, sky_top: [0.180, 0.200, 0.480], sky_horizon: [0.920, 0.480, 0.240] },
    DiurnalSlot { hour: 18.00, file: "08a.ktx", label: "18h00 · Coucher Doré", glass_tint: [0.17, 0.14, 0.22, 0.13], sun_pos_uv: [0.79, 0.58], sun_color: [0.99, 0.65, 0.36], exposure: 0.88, sky_top: [0.175, 0.180, 0.448], sky_horizon: [0.895, 0.448, 0.250] },
    DiurnalSlot { hour: 18.25, file: "08b_18h15.ktx", label: "18h15 · Coucher Doré", glass_tint: [0.18, 0.14, 0.22, 0.14], sun_pos_uv: [0.80, 0.57], sun_color: [0.99, 0.62, 0.35], exposure: 0.86, sky_top: [0.170, 0.160, 0.415], sky_horizon: [0.870, 0.415, 0.260] },
    DiurnalSlot { hour: 18.50, file: "08c.ktx", label: "18h30 · Coucher Doré", glass_tint: [0.18, 0.14, 0.22, 0.14], sun_pos_uv: [0.81, 0.56], sun_color: [0.98, 0.58, 0.34], exposure: 0.84, sky_top: [0.165, 0.140, 0.382], sky_horizon: [0.845, 0.382, 0.270] },
    DiurnalSlot { hour: 18.75, file: "09_18h45.ktx", label: "18h45 · Crépuscule", glass_tint: [0.18, 0.14, 0.22, 0.14], sun_pos_uv: [0.82, 0.54], sun_color: [0.98, 0.55, 0.32], exposure: 0.82, sky_top: [0.160, 0.120, 0.350], sky_horizon: [0.820, 0.350, 0.280] },
    DiurnalSlot { hour: 18.94, file: "09a.ktx", label: "18h56 · Braise du Soir", glass_tint: [0.17, 0.14, 0.21, 0.14], sun_pos_uv: [0.81, 0.56], sun_color: [0.96, 0.56, 0.36], exposure: 0.80, sky_top: [0.140, 0.110, 0.323], sky_horizon: [0.710, 0.312, 0.285] },
    DiurnalSlot { hour: 19.13, file: "09b_19h08.ktx", label: "19h08 · Braise du Soir", glass_tint: [0.16, 0.14, 0.21, 0.15], sun_pos_uv: [0.80, 0.58], sun_color: [0.95, 0.58, 0.40], exposure: 0.79, sky_top: [0.120, 0.100, 0.295], sky_horizon: [0.600, 0.275, 0.290] },
    DiurnalSlot { hour: 19.31, file: "09c.ktx", label: "19h19 · Braise du Soir", glass_tint: [0.15, 0.13, 0.21, 0.15], sun_pos_uv: [0.79, 0.60], sun_color: [0.94, 0.59, 0.44], exposure: 0.78, sky_top: [0.100, 0.090, 0.267], sky_horizon: [0.490, 0.237, 0.295] },
    DiurnalSlot { hour: 19.50, file: "10_19h30.ktx", label: "19h30 · Fin de Jour", glass_tint: [0.14, 0.13, 0.20, 0.15], sun_pos_uv: [0.78, 0.62], sun_color: [0.92, 0.60, 0.48], exposure: 0.76, sky_top: [0.080, 0.080, 0.240], sky_horizon: [0.380, 0.200, 0.300] },
    DiurnalSlot { hour: 19.75, file: "10a.ktx", label: "19h45 · Heure Bleue", glass_tint: [0.13, 0.13, 0.20, 0.15], sun_pos_uv: [0.76, 0.65], sun_color: [0.92, 0.66, 0.60], exposure: 0.74, sky_top: [0.069, 0.073, 0.217], sky_horizon: [0.320, 0.175, 0.275] },
    DiurnalSlot { hour: 20.00, file: "10b_20h00.ktx", label: "20h00 · Heure Bleue", glass_tint: [0.12, 0.12, 0.19, 0.16], sun_pos_uv: [0.73, 0.67], sun_color: [0.91, 0.72, 0.72], exposure: 0.73, sky_top: [0.058, 0.065, 0.195], sky_horizon: [0.260, 0.150, 0.250] },
    DiurnalSlot { hour: 20.25, file: "10c.ktx", label: "20h15 · Heure Bleue", glass_tint: [0.11, 0.12, 0.18, 0.16], sun_pos_uv: [0.71, 0.69], sun_color: [0.91, 0.79, 0.83], exposure: 0.71, sky_top: [0.046, 0.058, 0.172], sky_horizon: [0.200, 0.125, 0.225] },
    DiurnalSlot { hour: 20.50, file: "11_20h30.ktx", label: "20h30 · Crépuscule Tardif", glass_tint: [0.10, 0.12, 0.18, 0.16], sun_pos_uv: [0.68, 0.72], sun_color: [0.90, 0.85, 0.95], exposure: 0.70, sky_top: [0.035, 0.050, 0.150], sky_horizon: [0.140, 0.100, 0.200] },
    DiurnalSlot { hour: 21.25, file: "11a.ktx", label: "21h15 · Nuit Montante", glass_tint: [0.09, 0.11, 0.17, 0.16], sun_pos_uv: [0.65, 0.74], sun_color: [0.89, 0.87, 0.96], exposure: 0.68, sky_top: [0.030, 0.044, 0.129], sky_horizon: [0.114, 0.089, 0.180] },
    DiurnalSlot { hour: 22.00, file: "11b_22h00.ktx", label: "22h00 · Nuit Montante", glass_tint: [0.08, 0.10, 0.16, 0.17], sun_pos_uv: [0.62, 0.77], sun_color: [0.88, 0.88, 0.98], exposure: 0.67, sky_top: [0.025, 0.038, 0.108], sky_horizon: [0.088, 0.078, 0.160] },
    DiurnalSlot { hour: 22.75, file: "11c.ktx", label: "22h45 · Nuit Montante", glass_tint: [0.07, 0.09, 0.15, 0.17], sun_pos_uv: [0.58, 0.79], sun_color: [0.86, 0.90, 0.99], exposure: 0.66, sky_top: [0.020, 0.031, 0.086], sky_horizon: [0.061, 0.066, 0.140] },
    DiurnalSlot { hour: 23.50, file: "12_23h30.ktx", label: "23h30 · Nuit Étoilée", glass_tint: [0.06, 0.08, 0.14, 0.17], sun_pos_uv: [0.55, 0.82], sun_color: [0.85, 0.92, 1.00], exposure: 0.64, sky_top: [0.015, 0.025, 0.065], sky_horizon: [0.035, 0.055, 0.120] },
    DiurnalSlot { hour:  0.00, file: "12a.ktx", label: "00h00 · Minuit Boréal", glass_tint: [0.06, 0.08, 0.14, 0.17], sun_pos_uv: [0.53, 0.82], sun_color: [0.85, 0.92, 1.00], exposure: 0.64, sky_top: [0.015, 0.025, 0.065], sky_horizon: [0.035, 0.055, 0.120] },
    DiurnalSlot { hour:  0.50, file: "12b_00h30.ktx", label: "00h30 · Minuit Boréal", glass_tint: [0.06, 0.08, 0.14, 0.16], sun_pos_uv: [0.50, 0.82], sun_color: [0.85, 0.91, 1.00], exposure: 0.65, sky_top: [0.015, 0.025, 0.065], sky_horizon: [0.035, 0.055, 0.120] },
    DiurnalSlot { hour:  1.00, file: "12c.ktx", label: "01h00 · Minuit Boréal", glass_tint: [0.06, 0.08, 0.14, 0.16], sun_pos_uv: [0.48, 0.82], sun_color: [0.85, 0.91, 1.00], exposure: 0.65, sky_top: [0.015, 0.025, 0.065], sky_horizon: [0.035, 0.055, 0.120] },
];

/// Calcule l'élévation solaire réelle, le jour de l'année et l'indice d'ensoleillement saisonnier à Québec
pub fn compute_quebec_solar_cycle(secs: i64) -> (usize, usize, f32, f32, u16, f32) {
    let total_days = secs.div_euclid(86_400);
    let utc_sec = secs.rem_euclid(86_400);
    let utc_hour_f = (utc_sec as f32) / 3600.0;

    let z = total_days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy_mar = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy_mar + 2) / 153;
    let d = (doy_mar - (153 * mp + 2) / 5 + 1) as i32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if m <= 2 { y + 1 } else { y };
    let is_leap = if (yr % 4 == 0 && yr % 100 != 0) || (yr % 400 == 0) { 1 } else { 0 };
    let days_before = [0, 31, 59 + is_leap, 90 + is_leap, 120 + is_leap, 151 + is_leap, 181 + is_leap, 212 + is_leap, 243 + is_leap, 273 + is_leap, 304 + is_leap, 334 + is_leap];
    let doy_u16 = (days_before[(m - 1).clamp(0, 11) as usize] + d).clamp(1, 366) as u16;
    let doy = doy_u16 as f32;

    let city = crate::city_config::get();
    let lat_rad = city.lat.to_radians();
    let lon_deg = city.lon;

    let b_rad = 2.0 * std::f32::consts::PI * (doy - 81.0) / 365.0;
    let eot_min = 9.87 * (2.0 * b_rad).sin() - 7.53 * b_rad.cos() - 1.5 * b_rad.sin();
    let decl_rad = (23.44 * b_rad.sin()).to_radians();

    let solar_time = (utc_hour_f + lon_deg / 15.0 + eot_min / 60.0).rem_euclid(24.0);
    let ha_rad = ((solar_time - 12.0) * 15.0).to_radians();
    let sin_alpha = lat_rad.sin() * decl_rad.sin() + lat_rad.cos() * decl_rad.cos() * ha_rad.cos();
    let alpha_deg = sin_alpha.clamp(-1.0, 1.0).asin().to_degrees();

    let cos_h0 = ((-0.8333f32).to_radians().sin() - lat_rad.sin() * decl_rad.sin()) / (lat_rad.cos() * decl_rad.cos());
    let h0 = cos_h0.clamp(-1.0, 1.0).acos().to_degrees() / 15.0;

    let sunrise = 12.0 - h0;
    let sunset = 12.0 + h0;
    let civil_t = 0.55;
    let naut_t = 1.15;
    let astro_t = 1.85;

    // 52 phases continues (13 clés + 39 images de transition a/b/c alignées pixel-à-pixel)
    let key_times: [f32; 14] = [
        1.5,
        sunrise - astro_t,
        sunrise - naut_t,
        sunrise - civil_t,
        sunrise + h0 * 0.20,
        12.0,
        12.0 + h0 * 0.45,
        sunset - 0.75,
        sunset,
        sunset + civil_t,
        sunset + naut_t,
        sunset + astro_t,
        23.5,
        25.5,
    ];
    let st_wrap = if solar_time < 1.5 { solar_time + 24.0 } else { solar_time };
    let mut a = 51usize;
    let mut b = 0usize;
    let mut hermite = 0.0f32;
    for k in 0..13 {
        let kt0 = key_times[k];
        let kt1 = key_times[k + 1];
        if st_wrap >= kt0 && st_wrap <= kt1 {
            let seg = ((st_wrap - kt0) / (kt1 - kt0).max(1e-4)).clamp(0.0, 1.0) * 4.0;
            let sub = (seg.floor() as usize).min(3);
            a = (k * 4 + sub) % 52;
            b = (a + 1) % 52;
            let t = (seg - (sub as f32)).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            hermite = t + (s - t) * 0.35;
            break;
        }
    }
    let t_twi = ((alpha_deg + 6.0) / 6.0).clamp(0.0, 1.0);
    let insolation = if alpha_deg <= 0.0 {
        0.15 * t_twi * t_twi * (3.0 - 2.0 * t_twi)
    } else {
        (sin_alpha.max(0.0) * 0.85 + 0.15).clamp(0.15, 1.0)
    };

    (a, b, hermite, alpha_deg, doy_u16, insolation)
}

pub fn compute_diurnal_blend(hour_f: f32) -> (usize, usize, f32) {
    let h = hour_f.rem_euclid(24.0);
    let n = DIURNAL_PHASES.len();
    let mut a = n - 1;
    for i in 0..n {
        let ha = DIURNAL_PHASES[i].hour;
        let mut hb = DIURNAL_PHASES[(i + 1) % n].hour;
        let mut hc = h;
        if hb <= ha {
            hb += 24.0;
            if hc < ha {
                hc += 24.0;
            }
        }
        if hc >= ha && hc < hb {
            a = i;
            break;
        }
    }
    let b = (a + 1) % n;
    let ha = DIURNAL_PHASES[a].hour;
    let mut hb = DIURNAL_PHASES[b].hour;
    let mut hc = h;
    if hb <= ha {
        hb += 24.0;
        if hc < ha {
            hc += 24.0;
        }
    }
    let t = ((hc - ha) / (hb - ha).max(1e-4)).clamp(0.0, 1.0);
    let hermite = t * t * (3.0 - 2.0 * t);
    (a, b, hermite)
}

pub fn compute_real_day_atmosphere(_utc_offset_hours: i64, cloud_cover_0_1: f32) -> DayAtmosphere {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let off = crate::city_config::get().utc_offset_hours();
    compute_day_atmosphere_at(secs, off, cloud_cover_0_1)
}

pub fn compute_day_atmosphere_at(secs: i64, _utc_offset_hours: i64, cloud_cover_0_1: f32) -> DayAtmosphere {
    let city = crate::city_config::get();
    let mprefs = gaia_core::module_prefs::get();
    let utc_offset_hours = if mprefs.utc_offset_override == 127 {
        city.utc_offset_hours()
    } else {
        mprefs.utc_offset_override as i64
    };
    let local_secs = (secs + utc_offset_hours * 3600).rem_euclid(86_400);
    let real_hour_f = (local_secs as f32) / 3600.0;
    let hour_f = mprefs.solar_mode.fixed_hour_f().unwrap_or(real_hour_f);

    let eff_secs = if let Some(fh) = mprefs.solar_mode.fixed_hour_f() {
        let base_day = secs - (secs + utc_offset_hours * 3600).rem_euclid(86_400);
        base_day + (fh * 3600.0) as i64
    } else {
        secs
    };
    let (_, _, _, alpha_deg, day_of_year, base_insolation) = compute_quebec_solar_cycle(eff_secs);
    let (idx_a, idx_b, hermite_w) = compute_diurnal_blend(hour_f);
    let b_rad = 2.0 * std::f32::consts::PI * ((day_of_year as f32) - 81.0) / 365.0;
    let eot_min = 9.87 * (2.0 * b_rad).sin() - 7.53 * b_rad.cos() - 1.5 * b_rad.sin();
    let decl_rad = (23.44 * b_rad.sin()).to_radians();
    let lat_rad = city.lat.to_radians();
    let cos_h0 = ((-0.8333f32).to_radians().sin() - lat_rad.sin() * decl_rad.sin()) / (lat_rad.cos() * decl_rad.cos());
    let h0 = cos_h0.clamp(-1.0, 1.0).acos().to_degrees() / 15.0;
    let solar_noon_local_h = (12.0 + (utc_offset_hours as f32) - (city.lon / 15.0) - eot_min / 60.0).rem_euclid(24.0);
    let sunrise_local_h = (solar_noon_local_h - h0).rem_euclid(24.0);
    let sunset_local_h = (solar_noon_local_h + h0).rem_euclid(24.0);
    let sa = &DIURNAL_PHASES[idx_a];
    let sb = &DIURNAL_PHASES[idx_b];

    let cloud_attenuation = (1.0 - cloud_cover_0_1.clamp(0.0, 1.0) * 0.65).clamp(0.35, 1.0);
    let insolation_factor = base_insolation * cloud_attenuation;

    let star_alpha = if alpha_deg < -6.0 {
        (((-alpha_deg - 6.0) / 12.0) * (1.0 - cloud_cover_0_1.clamp(0.0, 1.0) * 0.75)).clamp(0.0, 0.95)
    } else {
        0.0
    };

    let base_exp = lerp(sa.exposure, sb.exposure, hermite_w);
    let cloud_exp = 1.0 - cloud_cover_0_1.clamp(0.0, 1.0) * 0.16;
    let exposure = (base_exp * cloud_exp).clamp(0.45, 1.25);

    DayAtmosphere {
        idx_a,
        idx_b,
        phase: DayPhase::Dawn,
        next_phase: DayPhase::Morning,
        blend_t: hermite_w,
        hour_f,
        day_of_year,
        solar_elevation_deg: alpha_deg,
        insolation_factor,
        sky_top: lerp3(sa.sky_top, sb.sky_top, hermite_w),
        sky_horizon: lerp3(sa.sky_horizon, sb.sky_horizon, hermite_w),
        sun_color: lerp3(sa.sun_color, sb.sun_color, hermite_w),
        sun_pos_uv: [
            lerp(sa.sun_pos_uv[0], sb.sun_pos_uv[0], hermite_w),
            lerp(sa.sun_pos_uv[1], sb.sun_pos_uv[1], hermite_w),
        ],
        star_alpha,
        glass_tint: lerp4(sa.glass_tint, sb.glass_tint, hermite_w),
        glass_border: [0.92, 0.96, 1.00],
        exposure,
        sunrise_local_h,
        solar_noon_local_h,
        sunset_local_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_city_timezone_offset_and_local_hours() {
        let qc = crate::city_config::CityConfig::default_config();
        assert_eq!(qc.utc_offset_hours(), -5);

        let paris = crate::city_config::CityConfig::with_city("Paris", 48.8566, 2.3522, "Europe/Paris");
        assert_eq!(paris.utc_offset_hours(), 1);

        let tokyo = crate::city_config::CityConfig::with_city("Tokyo", 35.6762, 139.6503, "Asia/Tokyo");
        assert_eq!(tokyo.utc_offset_hours(), 9);

        let london = crate::city_config::CityConfig::with_city("London", 51.5072, -0.1276, "Europe/London");
        assert_eq!(london.utc_offset_hours(), 0);

        // 2026-06-21 17:00:00 UTC -> 12:00 Québec, 18:00 Paris, 02:00 (+1j) Tokyo
        let utc_secs = 1_782_061_200i64;
        assert_eq!((utc_secs + qc.utc_offset_hours() * 3600).rem_euclid(86_400) / 3600, 12);
        assert_eq!((utc_secs + paris.utc_offset_hours() * 3600).rem_euclid(86_400) / 3600, 18);
        assert_eq!((utc_secs + tokyo.utc_offset_hours() * 3600).rem_euclid(86_400) / 3600, 2);

        // La courbe diurne varie selon l'heure solaire locale
        let atm = compute_day_atmosphere_at(utc_secs, qc.utc_offset_hours(), 0.0);
        assert!((atm.hour_f - 12.0).abs() < 0.05);
    }
}
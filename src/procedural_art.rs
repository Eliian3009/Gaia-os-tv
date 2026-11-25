//! GAIA-TV OS — Générateur d'Art Procédural GPU (100% On-Device)
//! Produit des visuels artistiques évolutifs en GLSL ES 3.0, rendus en temps réel
//! par le PowerVR BXE-4-32. Chaque preset est un shader fragment autonome qui
//! évolue avec le temps, l'heure du jour et la température SoC.
//!
//! Presets disponibles :
//! 1. Aurora Borealis — Rideau de lumière ondulant (inspiré des aurores de Québec)
//! 2. Sakura Flow — Pétales de cerisier tombant dans un flux fluide
//! 3. Cosmic Nebula — Nébuleuse fractale tournoyante avec étoiles
//! 4. Ocean Waves — Vagues stylisées avec reflets de lune
//! 5. Fireplace — Flammes procédurales chaudes (hiver)
//! 6. Northern Lights — Gradient magnétique polaire simplifié
//!
//! Zéro allocation, 0 `discard` (HSR PowerVR préservé).

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static PROCEDURAL_ART_ACTIVE: AtomicBool = AtomicBool::new(false);
static ART_PRESET_IDX: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtPreset {
    AuroraBorealis = 0,
    SakuraFlow = 1,
    CosmicNebula = 2,
    OceanWaves = 3,
    Fireplace = 4,
    NorthernLights = 5,
}

impl ArtPreset {
    pub const ALL: [ArtPreset; 6] = [
        Self::AuroraBorealis,
        Self::SakuraFlow,
        Self::CosmicNebula,
        Self::OceanWaves,
        Self::Fireplace,
        Self::NorthernLights,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::AuroraBorealis => "Aurora Borealis",
            Self::SakuraFlow => "Sakura Flow",
            Self::CosmicNebula => "Nébuleuse Cosmique",
            Self::OceanWaves => "Vagues de l'Océan",
            Self::Fireplace => "Feu de Foyer",
            Self::NorthernLights => "Lueurs Polaires",
        }
    }

    pub const fn best_season(self) -> &'static str {
        match self {
            Self::AuroraBorealis => "Automne/Hiver",
            Self::SakuraFlow => "Printemps",
            Self::CosmicNebula => "Toute l'année",
            Self::OceanWaves => "Été",
            Self::Fireplace => "Hiver",
            Self::NorthernLights => "Hiver",
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[((self as usize) + 1) % 6]
    }

    /// Sélectionne automatiquement un preset adapté à la saison
    pub fn auto_select(day_of_year: u16, hour: f32) -> Self {
        match day_of_year {
            // Hiver (nov-fév)
            1..=59 | 305..=366 => {
                if hour > 18.0 || hour < 6.0 { Self::AuroraBorealis }
                else { Self::Fireplace }
            }
            // Printemps (mars-mai)
            60..=151 => Self::SakuraFlow,
            // Été (juin-août)
            152..=243 => {
                if hour > 20.0 { Self::CosmicNebula }
                else { Self::OceanWaves }
            }
            // Automne (sept-oct)
            244..=304 => Self::NorthernLights,
            _ => Self::CosmicNebula,
        }
    }
}

#[inline]
pub fn set_preset(preset: ArtPreset) {
    ART_PRESET_IDX.store(preset as u32, Ordering::Relaxed);
}

#[inline]
pub fn get_preset() -> ArtPreset {
    let idx = ART_PRESET_IDX.load(Ordering::Relaxed) as usize;
    ArtPreset::ALL[idx % 6]
}

/// Fragment shader GLSL ES 3.0 pour l'art procédural.
/// Utilise un seul uniform `u_art_preset` (0..5) et `u_time` pour tout piloter.
/// Pas de `discard`, pas de branchement divergent — compatible HSR PowerVR.
pub const PROCEDURAL_ART_FRAG: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
out vec4 frag_color;

uniform float u_time;
uniform float u_art_preset;   // 0.0..5.0
uniform float u_hour_f;       // 0.0..24.0
uniform float u_night_dim;    // Confort nuit

// Bruit de valeur (hash)
float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Bruit lissé 2D
float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x),
        f.y
    );
}

// FBM 3 octaves
float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; i++) {
        v += a * noise(p);
        p *= 2.1;
        a *= 0.5;
    }
    return v;
}

// Aurora Borealis
vec3 aurora(vec2 uv, float t) {
    float wave = sin(uv.x * 4.0 + t * 0.3 + fbm(uv * 3.0 + t * 0.1) * 3.0);
    float curtain = smoothstep(0.3, 0.7, uv.y + wave * 0.15);
    curtain *= smoothstep(0.95, 0.5, uv.y);
    vec3 green = vec3(0.1, 0.9, 0.3) * curtain;
    vec3 purple = vec3(0.5, 0.1, 0.8) * curtain * smoothstep(0.6, 0.8, uv.y);
    vec3 sky = mix(vec3(0.01, 0.02, 0.06), vec3(0.02, 0.04, 0.12), uv.y);
    // Étoiles
    float star = step(0.998, hash(floor(uv * 200.0)));
    sky += vec3(star) * 0.6;
    return sky + green + purple;
}

// Sakura (pétales tombants)
vec3 sakura(vec2 uv, float t) {
    vec3 bg = mix(vec3(0.95, 0.85, 0.88), vec3(0.72, 0.82, 0.95), uv.y);
    float petals = 0.0;
    for (int i = 0; i < 8; i++) {
        float fi = float(i);
        vec2 p = vec2(
            fract(hash(vec2(fi, 0.0)) + t * (0.03 + fi * 0.008)),
            fract(hash(vec2(0.0, fi)) - t * (0.05 + fi * 0.01))
        );
        float d = length(uv - p);
        float petal = smoothstep(0.025, 0.015, d);
        petals += petal;
    }
    vec3 pink = vec3(1.0, 0.6, 0.7) * min(petals, 1.0);
    return bg * (1.0 - petals * 0.3) + pink * 0.6;
}

// Cosmic Nebula
vec3 nebula(vec2 uv, float t) {
    vec2 p = uv * 3.0;
    float n1 = fbm(p + t * 0.08);
    float n2 = fbm(p * 1.5 - t * 0.05 + 10.0);
    vec3 c1 = vec3(0.3, 0.1, 0.6) * n1;
    vec3 c2 = vec3(0.1, 0.4, 0.7) * n2;
    vec3 c3 = vec3(0.9, 0.3, 0.1) * pow(n1 * n2, 2.0);
    float star = step(0.997, hash(floor(uv * 300.0)));
    return c1 + c2 + c3 + vec3(star) * 0.5;
}

// Ocean Waves
vec3 ocean(vec2 uv, float t) {
    float wave1 = sin(uv.x * 8.0 + t * 1.5 + noise(uv * 4.0) * 2.0) * 0.03;
    float wave2 = sin(uv.x * 12.0 - t * 0.8) * 0.02;
    float surface = smoothstep(0.4 + wave1 + wave2, 0.42 + wave1 + wave2, uv.y);
    vec3 water = mix(vec3(0.02, 0.15, 0.35), vec3(0.05, 0.3, 0.5), uv.y);
    vec3 sky = mix(vec3(0.9, 0.5, 0.3), vec3(0.1, 0.15, 0.4), uv.y);
    vec3 col = mix(water, sky, surface);
    // Reflet lunaire
    float moon_x = 0.7;
    float moon_reflect = exp(-40.0 * pow(uv.x - moon_x, 2.0)) * (1.0 - surface) * 0.3;
    col += vec3(0.9, 0.85, 0.7) * moon_reflect;
    return col;
}

// Fireplace
vec3 fireplace(vec2 uv, float t) {
    vec2 p = vec2(uv.x * 3.0, (1.0 - uv.y) * 2.0);
    float n = fbm(p + vec2(0.0, -t * 1.5));
    float flame = smoothstep(0.3, 0.0, uv.y - n * 0.5 - 0.2);
    vec3 hot = mix(vec3(1.0, 0.9, 0.2), vec3(1.0, 0.3, 0.05), uv.y);
    vec3 dark = vec3(0.05, 0.02, 0.01);
    return mix(dark, hot, flame * flame);
}

// Northern Lights (gradient magnétique)
vec3 northern(vec2 uv, float t) {
    float band = sin(uv.x * 6.0 + t * 0.2) * 0.1 + noise(uv * 5.0 + t * 0.1) * 0.15;
    float glow = smoothstep(0.3, 0.7, uv.y + band);
    glow *= smoothstep(0.95, 0.6, uv.y + band * 0.5);
    vec3 c = mix(vec3(0.1, 0.8, 0.4), vec3(0.3, 0.2, 0.9), sin(t * 0.1 + uv.x * 3.0) * 0.5 + 0.5);
    vec3 sky = vec3(0.01, 0.015, 0.05);
    float star = step(0.998, hash(floor(uv * 250.0)));
    return sky + c * glow * 0.8 + vec3(star) * 0.4;
}

void main() {
    vec2 uv = v_uv;
    int preset = int(u_art_preset + 0.5);
    vec3 col;

    if (preset == 0)      col = aurora(uv, u_time);
    else if (preset == 1) col = sakura(uv, u_time);
    else if (preset == 2) col = nebula(uv, u_time);
    else if (preset == 3) col = ocean(uv, u_time);
    else if (preset == 4) col = fireplace(uv, u_time);
    else                  col = northern(uv, u_time);

    // Night dim
    col *= mix(0.4, 1.0, 1.0 - u_night_dim * 0.5);

    frag_color = vec4(col, 1.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_cycling() {
        for i in 0..6 {
            let p = ArtPreset::ALL[i];
            let next = p.next();
            assert_eq!(next as usize, (i + 1) % 6);
        }
    }

    #[test]
    fn test_auto_select_seasonal() {
        // Hiver nuit → Aurora
        assert_eq!(ArtPreset::auto_select(15, 22.0), ArtPreset::AuroraBorealis);
        // Hiver jour → Fireplace
        assert_eq!(ArtPreset::auto_select(15, 14.0), ArtPreset::Fireplace);
        // Printemps → Sakura
        assert_eq!(ArtPreset::auto_select(100, 14.0), ArtPreset::SakuraFlow);
        // Été jour → Ocean
        assert_eq!(ArtPreset::auto_select(200, 14.0), ArtPreset::OceanWaves);
        // Été nuit → Nebula
        assert_eq!(ArtPreset::auto_select(200, 22.0), ArtPreset::CosmicNebula);
        // Automne → Northern
        assert_eq!(ArtPreset::auto_select(280, 14.0), ArtPreset::NorthernLights);
    }

    #[test]
    fn test_shader_source_valid() {
        assert!(PROCEDURAL_ART_FRAG.contains("#version 300 es"));
        assert!(!PROCEDURAL_ART_FRAG.contains("discard"), "Must not contain discard for PowerVR HSR");
        assert!(PROCEDURAL_ART_FRAG.contains("u_art_preset"));
        assert!(PROCEDURAL_ART_FRAG.contains("frag_color"));
    }
}

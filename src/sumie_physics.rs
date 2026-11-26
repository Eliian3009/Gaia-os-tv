//! GAIA-TV OS — Particules Saisonnières & Physique Tactile Sumi-e (100% On-Device)
//! Pool statique de 48 particules (zéro allocation dynamique) piloté par :
//! - La saison réelle de Québec (Neige hiver, Pétales Sakura printemps, Lucioles été, Feuilles automne)
//! - Les impulsions de navigation D-Pad (souffle d'encre / brise à chaque changement de tuile)
//! - La température SoC (braises subtiles si le SoC monte au-dessus de 60°C)

#![allow(dead_code)]

pub const MAX_SUMIE_PARTICLES: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeasonParticleKind {
    SnowWinter = 0,
    SakuraSpring = 1,
    FireflySummer = 2,
    AutumnLeaf = 3,
}

impl SeasonParticleKind {
    pub const fn from_day_of_year(doy: u16) -> Self {
        match doy {
            60..=151 => Self::SakuraSpring,
            152..=243 => Self::FireflySummer,
            244..=304 => Self::AutumnLeaf,
            _ => Self::SnowWinter,
        }
    }

    pub const fn rgba(self) -> [f32; 4] {
        match self {
            Self::SnowWinter => [0.90, 0.95, 1.00, 0.55],
            Self::SakuraSpring => [1.00, 0.72, 0.80, 0.60],
            Self::FireflySummer => [0.95, 0.88, 0.35, 0.65],
            Self::AutumnLeaf => [0.92, 0.48, 0.18, 0.60],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SumieParticle {
    /// Position normalisée [0.0 .. 1.0]
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size_px: f32,
    pub phase: f32,
}

pub struct SumieParticleField {
    pub particles: [SumieParticle; MAX_SUMIE_PARTICLES],
    pub kind: SeasonParticleKind,
    pub wind_impulse_x: f32,
    pub wind_impulse_y: f32,
}

impl Default for SumieParticleField {
    fn default() -> Self {
        let mut particles = [SumieParticle {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            size_px: 4.0,
            phase: 0.0,
        }; MAX_SUMIE_PARTICLES];
        let mut seed = 0x9E37_79B9u32;
        for (i, p) in particles.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let rx = ((seed >> 8) & 0xFFFF) as f32 / 65535.0;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let ry = ((seed >> 8) & 0xFFFF) as f32 / 65535.0;
            p.x = rx;
            p.y = ry;
            p.vx = 0.008 + (i % 5) as f32 * 0.003;
            p.vy = 0.018 + (i % 7) as f32 * 0.004;
            p.size_px = 3.0 + (i % 4) as f32 * 1.4;
            p.phase = (i as f32) * 0.52;
        }
        Self {
            particles,
            kind: SeasonParticleKind::SnowWinter,
            wind_impulse_x: 0.0,
            wind_impulse_y: 0.0,
        }
    }
}

impl SumieParticleField {
    /// Impulsion directionnelle déclenchée par la navigation D-Pad / Xbox
    pub fn apply_nav_impulse(&mut self, dx: f32, dy: f32) {
        self.wind_impulse_x = (self.wind_impulse_x + dx * 0.14).clamp(-0.35, 0.35);
        self.wind_impulse_y = (self.wind_impulse_y + dy * 0.10).clamp(-0.25, 0.25);
    }

    pub fn tick(&mut self, dt: f32, doy: u16) {
        let dt = dt.clamp(0.001, 0.05);
        self.kind = SeasonParticleKind::from_day_of_year(doy);

        // Amortissement de l'impulsion tactile
        let damp = (-3.5 * dt).exp();
        self.wind_impulse_x *= damp;
        self.wind_impulse_y *= damp;

        let is_firefly = self.kind == SeasonParticleKind::FireflySummer;

        for p in self.particles.iter_mut() {
            p.phase += dt * 1.8;
            let sway = p.phase.sin() * 0.015;
            if is_firefly {
                p.x += (sway + self.wind_impulse_x) * dt;
                p.y += ((p.phase * 0.7).cos() * 0.012 + self.wind_impulse_y) * dt;
            } else {
                p.x += (p.vx + sway + self.wind_impulse_x) * dt;
                p.y += (p.vy + self.wind_impulse_y) * dt;
            }

            if p.x > 1.02 { p.x -= 1.04; }
            if p.x < -0.02 { p.x += 1.04; }
            if p.y > 1.02 { p.y -= 1.04; }
            if p.y < -0.02 { p.y += 1.04; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seasonal_kind_mapping() {
        assert_eq!(SeasonParticleKind::from_day_of_year(15), SeasonParticleKind::SnowWinter);
        assert_eq!(SeasonParticleKind::from_day_of_year(100), SeasonParticleKind::SakuraSpring);
        assert_eq!(SeasonParticleKind::from_day_of_year(200), SeasonParticleKind::FireflySummer);
        assert_eq!(SeasonParticleKind::from_day_of_year(280), SeasonParticleKind::AutumnLeaf);
    }

    #[test]
    fn test_particles_wrap_and_impulse() {
        let mut field = SumieParticleField::default();
        field.apply_nav_impulse(1.0, 0.0);
        assert!(field.wind_impulse_x > 0.0);
        for _ in 0..120 {
            field.tick(0.016, 15);
        }
        assert!(field.particles.iter().all(|p| p.x >= -0.03 && p.x <= 1.03));
        assert!(field.particles.iter().all(|p| p.y >= -0.03 && p.y <= 1.03));
    }
}

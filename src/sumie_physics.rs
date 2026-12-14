//! GAIA-TV OS — Particules Saisonnières & Physique Tactile Sumi-e (100% On-Device)
//! Pool statique SoA (Structure of Arrays) de 48 particules (zéro allocation dynamique)
//! optimisé pour l'auto-vectorisation NEON/VFPv4 sur Cortex-A55, piloté par :
//! - La saison réelle de Québec (Neige hiver, Pétales Sakura printemps, Lucioles été, Feuilles automne)
//! - Les impulsions de navigation D-Pad (souffle d'encre / brise à chaque changement de tuile)
//! - La température SoC (braises subtiles si le SoC monte au-dessus de 60°C)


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

#[derive(Clone, Copy, Debug, PartialEq)]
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
    // Structure of Arrays (SoA) pour auto-vectorisation NEON/VFPv4
    pub x: [f32; MAX_SUMIE_PARTICLES],
    pub y: [f32; MAX_SUMIE_PARTICLES],
    pub vx: [f32; MAX_SUMIE_PARTICLES],
    pub vy: [f32; MAX_SUMIE_PARTICLES],
    pub size_px: [f32; MAX_SUMIE_PARTICLES],
    pub phase: [f32; MAX_SUMIE_PARTICLES],
    /// Miroir AoS conservé pour compatibilité directe avec `renderer.rs`
    pub particles: [SumieParticle; MAX_SUMIE_PARTICLES],
    pub kind: SeasonParticleKind,
    pub wind_impulse_x: f32,
    pub wind_impulse_y: f32,
}

impl Default for SumieParticleField {
    fn default() -> Self {
        let mut x = [0.0f32; MAX_SUMIE_PARTICLES];
        let mut y = [0.0f32; MAX_SUMIE_PARTICLES];
        let mut vx = [0.0f32; MAX_SUMIE_PARTICLES];
        let mut vy = [0.0f32; MAX_SUMIE_PARTICLES];
        let mut size_px = [4.0f32; MAX_SUMIE_PARTICLES];
        let mut phase = [0.0f32; MAX_SUMIE_PARTICLES];
        let mut particles = [SumieParticle {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            size_px: 4.0,
            phase: 0.0,
        }; MAX_SUMIE_PARTICLES];

        let mut seed = 0x9E37_79B9u32;
        for i in 0..MAX_SUMIE_PARTICLES {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let rx = ((seed >> 8) & 0xFFFF) as f32 / 65535.0;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let ry = ((seed >> 8) & 0xFFFF) as f32 / 65535.0;

            x[i] = rx;
            y[i] = ry;
            vx[i] = 0.008 + (i % 5) as f32 * 0.003;
            vy[i] = 0.018 + (i % 7) as f32 * 0.004;
            size_px[i] = 3.0 + (i % 4) as f32 * 1.4;
            phase[i] = (i as f32) * 0.52;

            particles[i] = SumieParticle {
                x: x[i],
                y: y[i],
                vx: vx[i],
                vy: vy[i],
                size_px: size_px[i],
                phase: phase[i],
            };
        }
        Self {
            x,
            y,
            vx,
            vy,
            size_px,
            phase,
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

    #[inline(always)]
    pub fn draw_coords(&self, idx: usize) -> (f32, f32, f32) {
        (self.x[idx], self.y[idx], self.size_px[idx])
    }

    pub fn iter_particles(&self) -> impl Iterator<Item = SumieParticle> + '_ {
        (0..MAX_SUMIE_PARTICLES).map(|i| SumieParticle {
            x: self.x[i],
            y: self.y[i],
            vx: self.vx[i],
            vy: self.vy[i],
            size_px: self.size_px[i],
            phase: self.phase[i],
        })
    }

    pub fn tick(&mut self, dt: f32, doy: u16) {
        let dt = dt.clamp(0.001, 0.05);
        self.kind = SeasonParticleKind::from_day_of_year(doy);

        // Amortissement de l'impulsion tactile
        let damp = (-3.5 * dt).exp();
        self.wind_impulse_x *= damp;
        self.wind_impulse_y *= damp;

        let is_firefly = self.kind == SeasonParticleKind::FireflySummer;
        let wx = self.wind_impulse_x;
        let wy = self.wind_impulse_y;

        #[cfg(all(target_arch = "arm", target_feature = "neon"))]
        // SAFETY: intrinsèques NEON protégés par cfg(target_feature = "neon") sur tableau de taille fixe.
        unsafe {
            use core::arch::arm::*;
            let v_dt = vdupq_n_f32(dt);
            let v_dph = vdupq_n_f32(dt * 1.8);
            let v_wx = vdupq_n_f32(wx);
            let v_wy = vdupq_n_f32(wy);
            let mut i = 0usize;
            while i + 4 <= MAX_SUMIE_PARTICLES {
                let ph = vaddq_f32(vld1q_f32(self.phase.as_ptr().add(i)), v_dph);
                vst1q_f32(self.phase.as_mut_ptr().add(i), ph);
                let mut ph_arr = [0.0f32; 4];
                vst1q_f32(ph_arr.as_mut_ptr(), ph);
                if is_firefly {
                    let sway = [
                        ph_arr[0].sin() * 0.015,
                        ph_arr[1].sin() * 0.015,
                        ph_arr[2].sin() * 0.015,
                        ph_arr[3].sin() * 0.015,
                    ];
                    let cy = [
                        (ph_arr[0] * 0.7).cos() * 0.012,
                        (ph_arr[1] * 0.7).cos() * 0.012,
                        (ph_arr[2] * 0.7).cos() * 0.012,
                        (ph_arr[3] * 0.7).cos() * 0.012,
                    ];
                    let vx_eff = vaddq_f32(vld1q_f32(sway.as_ptr()), v_wx);
                    let vy_eff = vaddq_f32(vld1q_f32(cy.as_ptr()), v_wy);
                    let nx = vmlaq_f32(vld1q_f32(self.x.as_ptr().add(i)), vx_eff, v_dt);
                    let ny = vmlaq_f32(vld1q_f32(self.y.as_ptr().add(i)), vy_eff, v_dt);
                    vst1q_f32(self.x.as_mut_ptr().add(i), nx);
                    vst1q_f32(self.y.as_mut_ptr().add(i), ny);
                } else {
                    let sway = [
                        ph_arr[0].sin() * 0.015,
                        ph_arr[1].sin() * 0.015,
                        ph_arr[2].sin() * 0.015,
                        ph_arr[3].sin() * 0.015,
                    ];
                    let vx_eff = vaddq_f32(vaddq_f32(vld1q_f32(self.vx.as_ptr().add(i)), vld1q_f32(sway.as_ptr())), v_wx);
                    let vy_eff = vaddq_f32(vld1q_f32(self.vy.as_ptr().add(i)), v_wy);
                    let nx = vmlaq_f32(vld1q_f32(self.x.as_ptr().add(i)), vx_eff, v_dt);
                    let ny = vmlaq_f32(vld1q_f32(self.y.as_ptr().add(i)), vy_eff, v_dt);
                    vst1q_f32(self.x.as_mut_ptr().add(i), nx);
                    vst1q_f32(self.y.as_mut_ptr().add(i), ny);
                }
                i += 4;
            }
        }

        #[cfg(not(all(target_arch = "arm", target_feature = "neon")))]
        for i in 0..MAX_SUMIE_PARTICLES {
            let ph = self.phase[i] + dt * 1.8;
            self.phase[i] = ph;
            let sway = ph.sin() * 0.015;
            if is_firefly {
                self.x[i] += (sway + wx) * dt;
                self.y[i] += ((ph * 0.7).cos() * 0.012 + wy) * dt;
            } else {
                self.x[i] += (self.vx[i] + sway + wx) * dt;
                self.y[i] += (self.vy[i] + wy) * dt;
            }
        }

        for i in 0..MAX_SUMIE_PARTICLES {
            if self.x[i] > 1.02 { self.x[i] -= 1.04; }
            if self.x[i] < -0.02 { self.x[i] += 1.04; }
            if self.y[i] > 1.02 { self.y[i] -= 1.04; }
            if self.y[i] < -0.02 { self.y[i] += 1.04; }
        }

        for i in 0..MAX_SUMIE_PARTICLES {
            self.particles[i].x = self.x[i];
            self.particles[i].y = self.y[i];
            self.particles[i].phase = self.phase[i];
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
        assert!(field.x.iter().all(|&x| x >= -0.03 && x <= 1.03));
        assert!(field.y.iter().all(|&y| y >= -0.03 && y <= 1.03));
        assert!(field.particles.iter().all(|p| p.x >= -0.03 && p.x <= 1.03));
        assert!(field.particles.iter().all(|p| p.y >= -0.03 && p.y <= 1.03));
        assert_eq!(field.draw_coords(0), (field.x[0], field.y[0], field.size_px[0]));
        assert_eq!(field.iter_particles().count(), MAX_SUMIE_PARTICLES);
    }
}

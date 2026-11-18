//! Camera dynamics — filtre second ordre (T3ssel8r) + head-bobbing Lissajous 1:2.
//! Pur glam, zéro allocation sur le tas. Partagé Android (lib.rs) & PC (gaia_pc.rs).
//! Source : proposition documentée 2026-11-18, vérifiée contre le code réel avant intégration.

use glam::{Mat4, Vec3};
use std::f32::consts::PI;

/// Filtre dynamique du second ordre.
/// f   : fréquence naturelle (Hz) — réactivité.
/// zeta: amortissement (0.72 = léger rebond organique, 1.0 = critique).
/// r   : réponse initiale (>0 réagit, <0 anticipe).
#[derive(Clone, Copy)]
pub struct SecondOrderDynamics {
    xp: Vec3,
    pub y: Vec3,
    pub yd: Vec3,
    k1: f32,
    k2: f32,
    k3: f32,
}

impl SecondOrderDynamics {
    pub fn new(f: f32, zeta: f32, r: f32, x0: Vec3) -> Self {
        let w = 2.0 * PI * f;
        Self {
            xp: x0,
            y: x0,
            yd: Vec3::ZERO,
            k1: zeta / (PI * f),
            k2: 1.0 / (w * w),
            k3: (r * zeta) / w,
        }
    }

    #[inline]
    pub fn update(&mut self, dt: f32, x: Vec3) -> Vec3 {
        let dt = dt.clamp(0.001, 0.1);
        let xd = (x - self.xp) / dt;
        self.xp = x;
        // Stabilisation inconditionnelle : évite divergence si dt grimpe (micro-drop TV).
        let k2_stable = self.k2.max(dt * dt * 0.5 + dt * self.k1 * 0.5).max(dt * self.k1);
        self.y += dt * self.yd;
        self.yd += dt * (x + self.k3 * xd - self.y - self.k1 * self.yd) / k2_stable;
        self.y
    }
}

/// Couplage harmonique 1:2 : 1 oscillation latérale = 2 verticales (pas G + pas D).
#[inline]
pub fn compute_head_bob(walk_phase: f32, speed_ratio: f32) -> (Vec3, f32) {
    let s = speed_ratio.clamp(0.0, 1.5);
    let bob_x = walk_phase.cos() * 0.032 * s;
    let bob_y = (walk_phase * 2.0).sin().abs() * 0.045 * s - 0.015 * s;
    let tilt_roll = walk_phase.sin() * 0.014 * s;
    (Vec3::new(bob_x, bob_y, 0.0), tilt_roll)
}

/// Matrice View-Projection avec roulis d'épaule (roll) de Lissajous.
#[inline]
pub fn build_vp_with_bob(
    smooth_pos: Vec3,
    yaw: f32,
    pitch: f32,
    walk_phase: f32,
    speed_ratio: f32,
    w: f32,
    h: f32,
) -> Mat4 {
    let fwd = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()).normalize();
    let right = Vec3::new(yaw.cos(), 0.0, yaw.sin()).normalize();
    let up_base = right.cross(fwd).normalize();

    let (bob_local, roll) = compute_head_bob(walk_phase, speed_ratio);
    let eye = smooth_pos + right * bob_local.x + Vec3::Y * bob_local.y;

    let (sin_r, cos_r) = roll.sin_cos();
    let up_rolled = (up_base * cos_r + right * sin_r).normalize();

    let view = Mat4::look_at_rh(eye, eye + fwd, up_rolled);
    Mat4::perspective_rh(70_f32.to_radians(), w / h.max(1.0), 0.1, 200.0) * view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamics_stable_at_large_dt() {
        let mut d = SecondOrderDynamics::new(2.8, 0.72, 0.4, Vec3::ZERO);
        // dt énorme : ne doit pas diverger (NaN/inf).
        let y = d.update(10.0, Vec3::new(1.0, 0.0, 0.0));
        assert!(y.is_finite() && d.y.is_finite() && d.yd.is_finite());
    }

    #[test]
    fn bob_neutral_at_zero_speed() {
        let (off, roll) = compute_head_bob(0.0, 0.0);
        assert_eq!(off, Vec3::ZERO);
        assert_eq!(roll, 0.0);
    }
}

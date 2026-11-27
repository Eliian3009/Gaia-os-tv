//! GAIA-TV OS — Ressort à Amortissement Critique (Critically Damped Spring 2D)
//! Converge le plus rapidement possible vers la cible sans oscillation ni divergence quel que soit dt.

#[derive(Copy, Clone, Default, Debug)]
pub struct Spring2D {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
}

impl Spring2D {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            pos: [x, y],
            vel: [0.0, 0.0],
        }
    }

    /// omega: pulsation naturelle (ex. 10.0..14.0 rad/s pour un D-Pad vif)
    #[inline]
    pub fn step(&mut self, target: [f32; 2], omega: f32, dt: f32) {
        let dt = dt.min(0.05); // clamp anti-explosion après pause
        let f = 1.0 + 2.0 * dt * omega;
        let oo = omega * omega;
        let hoo = dt * oo;
        let hhoo = dt * hoo;
        let det_inv = 1.0 / (f + hhoo);

        for i in 0..2 {
            let det_x = f * self.pos[i] + dt * self.vel[i] + hhoo * target[i];
            let det_v = self.vel[i] + hoo * (target[i] - self.pos[i]);
            self.pos[i] = det_x * det_inv;
            self.vel[i] = det_v * det_inv;
        }
    }
}

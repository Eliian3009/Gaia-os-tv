use glam::Vec3;
use std::sync::LazyLock;

const PLAYER_RADIUS: f32 = 0.34;
const DOOR_ZS: [f32; 3] = [2.00, -9.00, -20.00];

pub struct TrigLUT {
    sin_table: [f32; 1024],
}

impl TrigLUT {
    pub fn init() -> Self {
        let mut table = [0.0; 1024];
        for i in 0..1024 {
            let angle = (i as f32) * (2.0 * 3.141592653589793 / 1024.0);
            table[i] = angle.sin();
        }
        Self { sin_table: table }
    }

    #[inline]
    pub fn sin(&self, angle: f32) -> f32 {
        let idx = ((angle / (2.0 * 3.141592653589793)) * 1024.0) as i32;
        self.sin_table[(idx & 1023) as usize]
    }

    #[inline]
    pub fn cos(&self, angle: f32) -> f32 {
        self.sin(angle + 1.5707963267948966)
    }
}

static GLOBAL_TRIG: LazyLock<TrigLUT> = LazyLock::new(|| TrigLUT::init());

#[inline]
pub fn fast_inverse_sqrt(number: f32) -> f32 {
    let x2 = number * 0.5;
    let mut i: u32 = number.to_bits();
    i = 0x5f3759df - (i >> 1);
    let y: f32 = f32::from_bits(i);
    y * (1.5 - (x2 * y * y))
}

pub struct PlayerMotionPhysics {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub yaw_vel: f32,
    pub pitch: f32,
    pub pitch_vel: f32,
    pub roll: f32,
    pub crouch_offset: f32,
    pub bob_phase: f32,
    pub step_triggered: bool,
}

impl PlayerMotionPhysics {
    pub fn new(start_pos: Vec3) -> Self {
        Self {
            pos: start_pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            yaw_vel: 0.0,
            pitch: 0.0,
            pitch_vel: 0.0,
            roll: 0.0,
            crouch_offset: 0.0,
            bob_phase: 0.0,
            step_triggered: false,
        }
    }

    pub fn floor_height_at(x: f32, z: f32) -> f32 {
        if x.abs() >= 8.20 && x.abs() <= 13.80 {
            if z <= -30.30 && z >= -34.50 {
                let t = ((-30.30 - z) / 4.20).clamp(0.0, 1.0);
                return t * 4.60;
            } else if z < -34.50 && z >= -58.00 {
                return 4.60;
            }
        }
        0.0
    }

    fn is_walkable(x: f32, z: f32) -> bool {
        let r = PLAYER_RADIUS;
        let in_corridor = (x - r >= -3.20) && (x + r <= 3.20) && (z - r >= -30.0) && (z + r <= 10.0);
        let in_elevator = (x - r >= -1.90) && (x + r <= 1.90) && (z >= 9.4) && (z + r <= 14.00);
        let in_hall_arch = (x - r >= -1.60) && (x + r <= 1.60) && (z >= -20.9) && (z <= -19.1);
        let in_grand_hall = (x - r >= -14.00) && (x + r <= 14.00) && (z - r >= -58.00) && (z + r <= -30.00);
        let in_boiler_door = (x - r >= 2.75) && (x + r <= 4.25) && (z >= -58.9) && (z <= -57.1);
        let in_boiler_room = (x - r >= -9.00) && (x + r <= 11.00) && (z - r >= -74.00) && (z + r <= -58.00);

        let mut in_doorway = false;
        let mut in_room_idx: Option<usize> = None;

        for (i, &dz) in DOOR_ZS.iter().enumerate() {
            if (z - dz).abs() + r <= 0.68 {
                if (x >= -2.20 && x <= -1.10) || (x >= 1.10 && x <= 2.20) {
                    in_doorway = true;
                }
            }
            if (z - dz).abs() + r <= 2.10 {
                if (x - r >= -5.60) && (x + r <= -1.60) {
                    in_room_idx = Some(i);
                }
                if (x - r >= 1.60) && (x + r <= 5.60) {
                    in_room_idx = Some(i + 3);
                }
            }
        }

        let inside_bounds = in_corridor || in_elevator || in_hall_arch || in_grand_hall
            || in_boiler_door || in_boiler_room || in_doorway || in_room_idx.is_some();
        if !inside_bounds {
            return false;
        }

        if in_corridor {
            if Self::overlaps_aabb(x, z, r, 0.95, -3.20, 1.58, -2.30) { return false; }
            if Self::overlaps_aabb(x, z, r, -1.10, -10.55, -0.60, -9.95) { return false; }
        }

        if in_grand_hall {
            let floor_h = Self::floor_height_at(x, z);
            if floor_h < 0.5 {
                if Self::overlaps_aabb(x, z, r, -1.60, -29.00, 1.60, -28.15) { return false; }
                if Self::overlaps_aabb(x, z, r, -4.90, -21.35, -2.20, -20.20) { return false; }
                if Self::overlaps_aabb(x, z, r, 2.35, -21.70, 4.35, -20.40) { return false; }
                for &tcx in &[-4.20f32, 0.0, 4.20] {
                    if Self::overlaps_aabb(x, z, r, tcx - 0.88, -24.80 - 1.70, tcx + 0.88, -24.80 + 1.70) { return false; }
                }
                for &cx in &[-5.25f32, 5.25] {
                    for &cz in &[-23.80f32, -26.80] {
                        if Self::overlaps_aabb(x, z, r, cx - 0.28, cz - 0.28, cx + 0.28, cz + 0.28) { return false; }
                    }
                }
            } else if x.abs() - r < 5.30 && z < -23.70 {
                return false;
            }
        }

        if in_boiler_room {
            if Self::overlaps_aabb(x, z, r, -1.75, -34.50, 1.75, -31.90) { return false; }
        }

        if let Some(idx) = in_room_idx {
            let dz = DOOR_ZS[idx % 3];
            if idx < 3 {
                if Self::overlaps_aabb(x, z, r, -5.55, dz - 0.95, -4.15, dz + 0.95) { return false; }
            } else {
                if Self::overlaps_aabb(x, z, r, 4.15, dz - 0.95, 5.55, dz + 0.95) { return false; }
            }
        }

        true
    }

    #[inline]
    fn overlaps_aabb(px: f32, pz: f32, r: f32, x0: f32, z0: f32, x1: f32, z1: f32) -> bool {
        let closest_x = px.clamp(x0, x1);
        let closest_z = pz.clamp(z0, z1);
        let dx = px - closest_x;
        let dz = pz - closest_z;
        (dx * dx + dz * dz) < (r * r)
    }

    fn move_with_slide(&mut self, dx: f32, dz: f32) {
        let target_x = self.pos.x + dx;
        let target_z = self.pos.z + dz;

        if Self::is_walkable(target_x, target_z) {
            self.pos.x = target_x;
            self.pos.z = target_z;
            return;
        }

        if Self::is_walkable(target_x, self.pos.z) {
            self.pos.x = target_x;
        } else {
            for &nudge in &[-0.08f32, 0.08, -0.16, 0.16] {
                if Self::is_walkable(target_x, self.pos.z + nudge) {
                    self.pos.x = target_x;
                    self.pos.z += nudge * 0.45;
                    break;
                }
            }
            self.vel.x *= 0.25;
        }

        if Self::is_walkable(self.pos.x, target_z) {
            self.pos.z = target_z;
        } else {
            for &nudge in &[-0.08f32, 0.08, -0.16, 0.16] {
                if Self::is_walkable(self.pos.x + nudge, target_z) {
                    self.pos.z = target_z;
                    self.pos.x += nudge * 0.45;
                    break;
                }
            }
            self.vel.z *= 0.25;
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        forward_in: f32,
        strafe_in: f32,
        turn_in: f32,
        pitch_in: f32,
        sprint: bool,
        crouch: bool,
        base_eye_height: f32,
    ) {
        self.step_triggered = false;

        let max_speed = if crouch { 1.80 } else if sprint { 5.60 } else { 3.50 };

        let turn_curved = turn_in * turn_in.abs().sqrt();
        let turn_target = turn_curved * 2.15;
        let rot_alpha = 1.0 - (-15.0 * dt).exp();
        self.yaw_vel += (turn_target - self.yaw_vel) * rot_alpha;
        self.yaw += self.yaw_vel * dt;

        let pitch_target = pitch_in * 1.45;
        self.pitch_vel += (pitch_target - self.pitch_vel) * rot_alpha;
        self.pitch = (self.pitch + self.pitch_vel * dt).clamp(-0.65, 0.65);

        let fwd = Vec3::new(GLOBAL_TRIG.sin(self.yaw), 0.0, -GLOBAL_TRIG.cos(self.yaw));
        let right = Vec3::new(GLOBAL_TRIG.cos(self.yaw), 0.0, GLOBAL_TRIG.sin(self.yaw));
        let move_dir = (fwd * forward_in + right * strafe_in).clamp_length_max(1.0);
        let target_vel = move_dir * max_speed;

        let move_rate = if move_dir.length_squared() > 0.01 { 13.5 } else { 10.5 };
        let vel_alpha = 1.0 - (-move_rate * dt).exp();
        self.vel += (target_vel - self.vel) * vel_alpha;

        self.move_with_slide(self.vel.x * dt, self.vel.z * dt);

        let target_crouch = if crouch { -0.68 } else { 0.0 };
        self.crouch_offset += (target_crouch - self.crouch_offset) * (10.0 * dt).min(1.0);
        let ground_y = Self::floor_height_at(self.pos.x, self.pos.z);
        let target_eye_y = ground_y + base_eye_height + self.crouch_offset;

        let speed_sq = self.vel.x * self.vel.x + self.vel.z * self.vel.z;
        if speed_sq > 0.0625 {
            let speed = fast_inverse_sqrt(speed_sq).recip();
            let prev_sin = self.bob_phase.sin();
            self.bob_phase += speed * 2.95 * dt;
            let curr_sin = self.bob_phase.sin();
            if prev_sin >= 0.0 && curr_sin < 0.0 {
                self.step_triggered = true;
            }
            let bob = curr_sin * 0.022 * (speed / max_speed).min(1.0);
            self.pos.y += (target_eye_y + bob - self.pos.y) * (14.0 * dt).min(1.0);
        } else {
            self.pos.y += (target_eye_y - self.pos.y) * (10.0 * dt).min(1.0);
        }

        let target_roll = -self.yaw_vel * 0.018 - strafe_in * 0.014;
        self.roll += (target_roll - self.roll) * (12.0 * dt).min(1.0);
    }
}
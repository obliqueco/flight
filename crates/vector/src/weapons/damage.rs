use super::gun::Aircraft;
use strata_engine::math::{Mat4, Quat, Vec3};

#[derive(Default)]
pub struct Damage {
    wings: [u8; 2],
    engine: u8,
    exhaust_x: f32,
    leak: [f32; 2],
    overload: [f32; 2],
    breach: [[f32; 2]; 2],
    debris: [Option<Panel>; 2],
}

struct Panel {
    center: Vec3,
    velocity: Vec3,
    orientation: Quat,
    pivot: Vec3,
    age: f32,
}

impl Damage {
    // Three bytes, left, right, engine. Each wing has four damage stages.
    pub fn packed(&self) -> u32 {
        u32::from_le_bytes([self.wings[0], self.wings[1], self.engine, 0])
    }

    pub fn missing(&self) -> [bool; 2] {
        self.wings.map(|stage| stage == 4)
    }

    pub fn step(&mut self, dt: f32) {
        for seconds in &mut self.leak {
            *seconds = (*seconds - dt).max(0.);
        }
        for panel in self.debris.iter_mut().flatten() {
            if panel.age >= 4. {
                continue;
            }
            panel.age += dt;
            panel.velocity -=
                (Vec3::Y * 9.81 + panel.velocity * (0.002 * panel.velocity.length())) * dt;
            panel.center += panel.velocity * dt;
            panel.orientation = (panel.orientation
                * Quat::from_scaled_axis(Vec3::new(1.7, 0.6, -panel.pivot.x) * dt))
            .normalize();
        }
    }

    pub(super) fn exhaust(&self) -> Option<(Vec3, f32)> {
        let opacity = [0., 0.21, 0.48, 0.72][self.engine as usize];
        (self.engine > 0).then_some((Vec3::new(self.exhaust_x, 0., 7.1), opacity))
    }

    pub(super) fn leaks(&self) -> impl Iterator<Item = (Vec3, f32)> + '_ {
        self.leak.iter().enumerate().filter_map(|(i, &seconds)| {
            if seconds <= 0. {
                return None;
            }
            let [x, z] = if self.wings[i] == 4 {
                [2.64, 1.6]
            } else {
                self.breach[i]
            };
            let source = Vec3::new(if i == 0 { -x } else { x }, 0.18, z);
            Some((source, 0.19 * seconds.min(1.)))
        })
    }

    pub(super) fn transforms(&self, jet: Aircraft, data: &mut [f32]) {
        data[..4].copy_from_slice(self.breach.as_flattened());
        let data = &mut data[16..];
        for (i, panel) in self.debris.iter().enumerate() {
            let Some(panel) = panel else { continue };
            let local = jet.pose.body.conjugate();
            let transform = if panel.age >= 4. || panel.center.y < 0. {
                Mat4::ZERO
            } else {
                Mat4::from_rotation_translation(
                    local * panel.orientation,
                    local * (panel.center - jet.position),
                ) * Mat4::from_translation(-panel.pivot)
            };
            data[i * 16..i * 16 + 16].copy_from_slice(&transform.to_cols_array());
        }
    }

    pub(super) fn strike(&mut self, jet: Aircraft, hit: Vec3) -> bool {
        if hit.x.abs() < 2.35 {
            if hit.z > 1. && hit.x.abs() < 1.65 {
                self.engine = (self.engine + 1).min(3);
                self.exhaust_x = if hit.x < 0. { -1.04 } else { 1.04 };
            }
            return true;
        }
        let i = usize::from(hit.x > 0.);
        if self.wings[i] == 4 {
            return false;
        }
        if self.wings[i] == 0 {
            let x = hit.x.abs().clamp(2.6, 5.8);
            self.breach[i] = [x, hit.z.clamp(0.96 * x - 3.1, 2.65)];
        }
        self.wings[i] += 1;
        self.leak[i] = 1.5 * f32::from(self.wings[i]);
        if self.wings[i] == 4 {
            self.detach(jet, i);
        }
        true
    }

    // A weakened spar tolerates a brief load spike, but sustained bending
    // above its remaining capacity tears the panel away.
    pub(super) fn stress(&mut self, jet: Aircraft, track: &crate::world::Track, dt: f32) {
        for i in 0..2 {
            let stage = self.wings[i];
            if stage == 4 {
                continue;
            }
            if stage > 0 {
                let limit = [0., 850_000., 560_000., 315_000.][stage as usize];
                let excess = track.lift_newtons.abs() / limit - 1.;
                self.overload[i] = (self.overload[i] + excess * dt).max(0.);
            }
            if track.wing_contact[i] || self.overload[i] > 0.18 {
                self.detach(jet, i);
            }
        }
    }

    fn detach(&mut self, jet: Aircraft, i: usize) {
        self.wings[i] = 4;
        self.leak[i] = 3.;
        let pivot = Vec3::new(if i == 0 { -3.9 } else { 3.9 }, 0.1, 1.65);
        self.debris[i] = Some(Panel {
            center: jet.position + jet.pose.body * pivot,
            velocity: jet.pose.velocity,
            orientation: jet.pose.body,
            pivot,
            age: 0.,
        });
    }
}

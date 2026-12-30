use super::gun::Aircraft;
use crate::view::Pose;
use strata_engine::math::{Mat4, Quat, Vec3};

#[derive(Default)]
pub struct Damage {
    wings: [u8; 2],
    pub engines: [u8; 2],
    pub faults: u8,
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
    pub(super) fn preview(&mut self, jet: Aircraft, stages: [u8; 4]) {
        for (i, stage) in stages[..2].iter().enumerate() {
            let target = (*stage).min(4);
            if target < self.wings[i] {
                self.wings[i] = target;
                self.debris[i] = None;
                self.leak[i] = 0.;
                self.overload[i] = 0.;
            }
            let x = if i == 0 { -3.9 } else { 3.9 };
            for _ in self.wings[i]..target {
                self.strike(jet, Vec3::new(x, 0., 1.6));
            }
        }
        self.engines = [stages[2].min(3), stages[3].min(3)];
    }

    pub fn packed(&self) -> u32 {
        u32::from_le_bytes([
            self.wings[0],
            self.wings[1],
            self.engines[0].max(self.engines[1]),
            self.faults,
        ])
    }

    pub fn detailed(&self) -> u32 {
        self.packed() | (u32::from(self.engines[0]) << 18) | (u32::from(self.engines[1]) << 20)
    }

    pub fn nose_failed(&self) -> bool {
        self.faults & 8 != 0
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

    pub(super) fn exhaust(&self) -> impl Iterator<Item = (Vec3, f32)> {
        self.engines
            .into_iter()
            .enumerate()
            .filter_map(|(side, stage)| {
                let opacity = [0., 0.21, 0.48, 0.72][stage as usize];
                let x = if side == 0 { -1.04 } else { 1.04 };
                (stage > 0).then_some((Vec3::new(x, 0., 7.1), opacity))
            })
    }

    pub(super) fn leaks(&self) -> impl Iterator<Item = (Vec3, f32)> + '_ {
        let tank = (self.faults & 4 != 0).then_some((Vec3::new(0., -0.85, -0.6), 0.16));
        self.leak
            .iter()
            .enumerate()
            .filter_map(|(i, &seconds)| {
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
            .chain(tank)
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

    pub fn skin_flow(&self, pose: Pose, wind: Vec3, sandbox: bool) -> [f32; 4] {
        let flow = if sandbox {
            Vec3::Z * pose.airspeed
        } else {
            pose.body.conjugate() * (wind - pose.velocity)
        };
        [flow.x, flow.z, self.leak[0], self.leak[1]]
    }

    pub(super) fn strike(&mut self, jet: Aircraft, hit: Vec3) -> bool {
        if hit.x.abs() < 2.35 {
            if hit.z > 1. && hit.x.abs() < 1.65 {
                let engine = &mut self.engines[usize::from(hit.x >= 0.)];
                *engine = (*engine + 1).min(3);
            } else if hit.z < -3.5 && hit.y < -0.45 {
                self.faults |= 8;
            } else if (-2.6..=1.).contains(&hit.z) {
                self.faults |= 4;
            }
            return true;
        }
        let i = usize::from(hit.x > 0.);
        if self.wings[i] == 4 {
            return false;
        }
        if hit.x.abs() > 4.25 && hit.z > 2.45 {
            self.faults |= 1 << i;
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

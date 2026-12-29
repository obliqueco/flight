use crate::{view::View, world::wrap};
use std::collections::VecDeque;
use strata_engine::math::{Vec2, Vec3};

pub use strata_engine::render::scene::MAX_MARKS;
use strata_engine::render::scene::{LensLayer, Mark as Instance};
const GLASS: f32 = 1.;
const TRACK_DRYING: f32 = 2.4;
const SHORTEST_TRACK: f32 = 0.006;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Grit,
    Water,
}

struct Mark {
    material: Material,
    uv: Vec2,
    velocity: Vec2,
    /// Where the wet track behind a running drop ends.
    tail: Vec2,
    radius: f32,
    age: f32,
    lifetime: f32,
    seed: f32,
}

#[derive(Default)]
pub struct Lens {
    previous: Option<View>,
    current: Option<View>,
    aspect: f32,
    dt: f32,
    pub velocity: Vec3,
    marks: VecDeque<Mark>,
}

fn local(view: &View, v: Vec3) -> Vec3 {
    Vec3::new(v.dot(view.right), -v.dot(view.up), v.dot(view.look))
}

pub fn relative(p: Vec3, origin: Vec3) -> Vec3 {
    let d = p - origin;
    Vec3::new(wrap(d.x), d.y, wrap(d.z))
}

impl Lens {
    pub fn advance(&mut self, dt: f32, view: View, aspect: f32, wind: Vec3) {
        self.dt = dt;
        self.aspect = aspect;
        self.previous = self.current.take();
        self.velocity = match &self.previous {
            Some(old) if dt > 0. => relative(view.eye, old.eye) / dt,
            _ => Vec3::ZERO,
        };
        if dt > 0. && !self.marks.is_empty() {
            let air = local(&view, wind - self.velocity).clamp_length_max(320.);
            let speed = air.length();
            let gravity = local(&view, Vec3::NEG_Y).truncate();
            let scale = Vec2::new(aspect, 1.);
            let drag = 1. - (-dt * 9.).exp();
            self.marks.retain_mut(|mark| {
                let wet = mark.material == Material::Water;
                mark.age += dt * (1. + speed * if wet { 0.006 } else { 0.003 });
                let mut flow = Vec2::ZERO;
                if wet {
                    let lift = (mark.uv - 0.5) * scale * (-air.z).max(0.);
                    let mobility = ((mark.radius - 0.0018) * 138.).clamp(0., 1.);
                    let runoff =
                        gravity * (0.044 + 0.038 * mark.seed) + (air.truncate() + lift) * 0.0035;
                    let wobble = (mark.age * 13. + mark.seed * 61.).sin();
                    flow = (runoff + runoff.perp() * 0.14 * wobble) * mobility;
                }
                mark.velocity = mark.velocity.lerp(flow, drag);
                mark.uv += mark.velocity * dt / scale;
                mark.tail = mark.tail.lerp(mark.uv, 1. - (-dt * TRACK_DRYING).exp());
                mark.age < mark.lifetime && (mark.uv - 0.5).abs().max_element() < 0.6
            });
        }
        self.current = Some(view);
    }

    pub fn intercept(&mut self, from: Vec3, to: Vec3, material: Material, seed: f32) -> bool {
        let (Some(old), Some(view)) = (&self.previous, &self.current) else {
            return false;
        };
        let a = local(old, relative(from, old.eye));
        let b = local(view, relative(to, view.eye));
        if self.dt <= 0. || a.z <= GLASS || b.z > GLASS {
            return false;
        }
        let t = (a.z - GLASS) / (a.z - b.z);
        let tan = old.tan + (view.tan - old.tan) * t;
        let screen = Vec2::new(self.aspect, 1.) * (2. * tan * GLASS);
        let uv = a.lerp(b, t).truncate() / screen + 0.5;
        if (uv - 0.5).abs().max_element() > 0.5 {
            return false;
        }
        let incident = (b - a) / self.dt;
        let energy = (incident.length() / 145.).min(1.);
        let area = Vec2::new(self.aspect, 1.);
        if let Some(mark) = self.marks.iter_mut().rev().find(|mark| {
            mark.material == material
                && ((mark.uv - uv) * area).length_squared() < mark.radius * mark.radius
        }) {
            let wet = material == Material::Water;
            let amount = (0.003 + 0.016 * seed) * (0.6 + 0.8 * energy);
            mark.radius = mark
                .radius
                .hypot(amount)
                .min(if wet { 0.037 } else { 0.017 });
            mark.age *= 0.25;
            mark.lifetime = mark.lifetime.max(if wet { 2.8 } else { 3.8 });
        } else {
            self.deposit(material, uv, incident, seed);
        }
        true
    }

    pub fn deposit(&mut self, material: Material, uv: Vec2, incident: Vec3, seed: f32) {
        if self.aspect <= 0. {
            return;
        }
        let wet = material == Material::Water;
        let energy = (incident.length() / 145.).min(1.);
        let radius = if wet {
            0.004 + 0.018 * seed.powi(2)
        } else {
            0.002 + 0.008 * seed.powi(2)
        } * (0.65 + 0.65 * energy);
        let lifetime = if wet { 2.6 } else { 3.2 } * (0.7 + seed);
        let slide = (incident.truncate() * 0.002).clamp_length_max(0.18);
        let count = if energy + seed > 1.25 {
            if wet {
                5 + (seed * energy * 6.) as usize
            } else {
                3
            }
        } else {
            1
        };
        for i in 0..count {
            let k = (seed + i as f32 * 0.618034).fract();
            let scatter = Vec2::from_angle(39. * k) * radius * (1.5 + 4.8 * k);
            let (offset, size) = if i == 0 {
                (Vec2::ZERO, 1.)
            } else {
                (scatter, 0.16 + 0.32 * k)
            };
            if self.marks.len() == MAX_MARKS {
                self.marks.pop_front();
            }
            self.marks.push_back(Mark {
                material,
                uv: uv + offset / Vec2::new(self.aspect, 1.),
                tail: uv + offset / Vec2::new(self.aspect, 1.),
                velocity: (slide + offset * 1.5) * if wet { 1. } else { 0.24 },
                radius: radius * size,
                age: 0.,
                lifetime: lifetime * size.sqrt(),
                seed: k,
            });
        }
    }

    /// Land a raindrop somewhere on the glass.
    pub fn bead(&mut self, x: f32, y: f32, seed: f32) {
        if self.aspect <= 0. {
            return;
        }
        let uv = Vec2::new(x, y);
        let scale = Vec2::new(self.aspect, 1.);
        let radius = 0.00135 + 0.0088 * seed.powi(3);
        for mark in &mut self.marks {
            if mark.material == Material::Water
                && ((mark.uv - uv) * scale).length_squared() < (mark.radius + radius).powi(2)
            {
                mark.radius = mark.radius.hypot(radius).min(mark.radius.max(0.014));
                mark.age *= 0.45;
                return;
            }
        }
        if self.marks.len() == MAX_MARKS {
            self.marks.pop_front();
        }
        let variation = (seed * 73.61).fract();
        self.marks.push_back(Mark {
            material: Material::Water,
            uv,
            velocity: Vec2::ZERO,
            tail: uv,
            radius,
            age: 0.,
            lifetime: 2.2 + 2.6 * variation,
            seed: variation,
        });
    }
}

impl LensLayer for Lens {
    /// Tracks left on the glass by drops that are running.
    fn tracks(&self, output: &mut [Instance; MAX_MARKS]) -> usize {
        let scale = Vec2::new(self.aspect, 1.);
        let mut count = 0;
        for mark in &self.marks {
            let track = (mark.uv - mark.tail) * scale;
            if mark.material != Material::Water || track.length() < SHORTEST_TRACK {
                continue;
            }
            let fade = ((1. - mark.age / mark.lifetime) * 2.4).min(1.);
            output[count] = [
                mark.uv.x,
                mark.uv.y,
                mark.radius * 0.52,
                fade,
                track.x,
                track.y,
                mark.seed,
                2.,
            ];
            count += 1;
        }
        count
    }

    fn instances(&self, output: &mut [Instance; MAX_MARKS]) -> usize {
        for (mark, item) in self.marks.iter().zip(output) {
            let wet = mark.material == Material::Water;
            let age = mark.age / mark.lifetime;
            let spread = (mark.age * 16.).min(1.);
            let radius =
                mark.radius * (0.68 + 0.32 * spread) * if wet { 1. - 0.36 * age } else { 1. };
            let fade = if wet {
                ((1. - age) * 2.4).min(1.)
            } else {
                (1. - age).powi(2)
            };
            *item = [
                mark.uv.x,
                mark.uv.y,
                radius,
                fade,
                mark.velocity.x,
                mark.velocity.y,
                mark.seed,
                f32::from(wet),
            ];
        }
        self.marks.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Rig;

    fn camera(eye: Vec3) -> View {
        let mut view = Rig::default().view(Vec3::ZERO, 2., 1, 1.);
        view.eye = eye;
        view
    }

    #[test]
    fn a_fast_camera_only_collects_incoming_particles_inside_the_frame() {
        let mut lens = Lens::default();
        lens.advance(0., camera(Vec3::ZERO), 2., Vec3::ZERO);
        lens.advance(0.01, camera(Vec3::NEG_Z * 3.), 2., Vec3::ZERO);
        let drop = Vec3::new(0.45, 0.225, -2.);
        let miss = drop + Vec3::X;
        assert!(!lens.intercept(miss, miss, Material::Water, 0.2));
        assert!(!lens.intercept(Vec3::ZERO, drop * 4., Material::Water, 0.2));
        assert!(!lens.intercept(drop * 4., drop * 3., Material::Water, 0.2));
        assert!(lens.intercept(drop, drop, Material::Water, 0.2));
        assert_eq!(lens.marks.len(), 1);
        assert!(lens.marks[0].uv.abs_diff_eq(Vec2::new(0.75, 0.25), 1e-5));
    }

    #[test]
    fn repeated_hits_grow_only_the_matching_material() {
        let mut lens = Lens::default();
        lens.advance(0., camera(Vec3::ZERO), 2., Vec3::ZERO);
        lens.advance(0.01, camera(Vec3::NEG_Z * 3.), 2., Vec3::ZERO);
        let drop = Vec3::NEG_Z * 2.;
        let miss = drop + Vec3::X * 3.;
        assert!(!lens.intercept(miss, miss, Material::Water, 0.9));
        assert!(lens.marks.is_empty());
        assert!(lens.intercept(drop, drop, Material::Water, 0.2));
        let initial = lens.marks[0].radius;
        assert!(lens.intercept(drop, drop, Material::Grit, 0.2));
        assert_eq!(lens.marks[0].radius, initial);
        let grit = lens.marks[1].radius;
        assert!(lens.intercept(drop, drop, Material::Water, 0.2));
        assert_eq!(lens.marks.len(), 2);
        assert!(lens.marks[0].radius > initial);
        assert_eq!(lens.marks[1].radius, grit);
    }

    #[test]
    fn fine_beads_stick_until_another_drop_lands_on_them() {
        let mut lens = Lens::default();
        let advance = |lens: &mut Lens| lens.advance(0.1, camera(Vec3::ZERO), 2., Vec3::ZERO);
        advance(&mut lens);
        lens.bead(0.5, 0.5, 0.1);
        advance(&mut lens);
        assert_eq!(lens.marks[0].uv, Vec2::splat(0.5));
        let radius = lens.marks[0].radius;
        lens.bead(0.501, 0.5, 0.9);
        assert_eq!(lens.marks.len(), 1);
        assert!(lens.marks[0].radius > radius);
        advance(&mut lens);
        assert!(lens.marks[0].uv.y > 0.5);
        lens.bead(0.7, 0.5, 0.1);
        assert_eq!(lens.marks.len(), 2);
    }

    #[test]
    fn crossing_a_world_seam_keeps_the_relative_speed_and_hit_position() {
        let mut lens = Lens::default();
        lens.advance(0., camera(Vec3::NEG_Z * 8191.), 2., Vec3::ZERO);
        lens.advance(0.02, camera(Vec3::Z * 8191.), 2., Vec3::ZERO);
        let drop = Vec3::Z * 8191.5;
        assert!(lens.intercept(drop, drop, Material::Water, 0.1));
        assert_eq!(lens.velocity, Vec3::NEG_Z * 100.);
        assert_eq!(lens.marks[0].uv, Vec2::splat(0.5));
    }

    #[test]
    fn rain_and_grit_share_a_bounded_layer_but_drain_and_dry_differently() {
        let mut lens = Lens::default();
        let advance = |lens: &mut Lens, dt| lens.advance(dt, camera(Vec3::ZERO), 2., Vec3::ZERO);
        advance(&mut lens, 0.);
        for material in [Material::Grit, Material::Water] {
            lens.deposit(material, Vec2::splat(0.5), Vec3::NEG_Z * 12., 0.5);
        }
        for _ in 0..60 {
            advance(&mut lens, 1. / 60.);
        }
        assert_eq!(lens.marks[0].uv.y, 0.5);
        assert!(lens.marks[1].uv.y > 0.5);
        let mut before = [[0.; 8]; MAX_MARKS];
        let mut after = before;
        assert_eq!(lens.instances(&mut before), 2);
        assert_eq!(lens.tracks(&mut after), 1);
        assert!(after[0][5] > 0.);
        after = [[0.; 8]; MAX_MARKS];
        advance(&mut lens, 0.);
        lens.instances(&mut after);
        assert_eq!(before, after);
        advance(&mut lens, 2.5);
        assert_eq!(lens.marks.len(), 1);
        assert_eq!(lens.marks[0].material, Material::Grit);
        for _ in 0..MAX_MARKS {
            lens.deposit(Material::Water, Vec2::splat(0.5), Vec3::Y * 180., 0.82);
        }
        assert_eq!(lens.instances(&mut after), MAX_MARKS);
        assert!(after.iter().flatten().all(|v| v.is_finite()));
        advance(&mut lens, 12.);
        assert!(lens.marks.is_empty());
        lens.bead(0.2, 0.8, 0.9);
        assert_eq!(lens.marks[0].uv, Vec2::new(0.2, 0.8));
        assert_eq!(lens.marks[0].material, Material::Water);
    }
}

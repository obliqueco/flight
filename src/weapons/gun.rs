use super::surface;
use crate::{terrain::Terrain, view::Pose};
use glam::Vec3;

const MUZZLE: Vec3 = Vec3::new(-1.36, 0.34, -3.85);
const SPEED: f32 = 1040.;
const GRAVITY: f32 = 9.81;
const LIFETIME: f32 = 2.;
pub(super) const AMMO: u32 = 510;

#[derive(Clone, Copy)]
pub(super) struct Aircraft {
    pub position: Vec3,
    pub pose: Pose,
}

impl Aircraft {
    pub fn muzzle(self) -> Vec3 {
        self.position + self.pose.body * MUZZLE
    }

    pub fn nose(self) -> Vec3 {
        self.pose.body * Vec3::NEG_Z
    }

    fn drag(self) -> f32 {
        0.17 * (-self.position.y / 8500.).exp()
    }

    pub fn solution(self, target: Self, wind: Vec3) -> Solution {
        let delta = target.position - self.muzzle();
        let drag = self.drag();
        let mut time = (delta.length() / SPEED).min(LIFETIME);
        let mut offset = delta;
        for _ in 0..5 {
            let travel = (1. - (-drag * time).exp()) / drag;
            offset = delta + (target.pose.velocity - wind) * time
                - (self.pose.velocity - wind) * travel
                + Vec3::Y * (GRAVITY * (time - travel) / drag);
            time = (time + (offset.length() / SPEED - travel) * (1. + drag * time)).min(LIFETIME);
        }
        let direction = offset.normalize_or_zero();
        let travel = offset.length();
        Solution {
            direction,
            miss: self.nose().distance(direction) * travel,
            travel,
            time,
        }
    }

    pub fn struck(self, start: Vec3, end: Vec3, dt: f32) -> bool {
        let to_local = self.pose.body.conjugate();
        let a = to_local * (start - self.position + self.pose.velocity * dt);
        let b = to_local * (end - self.position);
        if nearest(a, b).length_squared() > 100. {
            return false;
        }
        let inside = |scale: Vec3| nearest(a / scale, b / scale).length_squared() <= 1.;
        inside(Vec3::new(2.35, 1.95, 9.)) || inside(Vec3::new(6.9, 0.88, 3.4))
    }
}

pub(super) fn nearest(a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    a + ab * (-a.dot(ab) / ab.length_squared().max(1e-8)).clamp(0., 1.)
}

pub(super) struct Solution {
    pub direction: Vec3,
    pub miss: f32,
    pub travel: f32,
    pub time: f32,
}

pub(super) struct Round {
    pub position: Vec3,
    pub velocity: Vec3,
    pub player: bool,
    pub tracer: bool,
    pub age: f32,
    drag: f32,
}

impl Round {
    pub fn adjust_aim(&mut self, jet: Aircraft, direction: Vec3) {
        let correction = glam::Quat::from_rotation_arc(jet.nose(), direction);
        self.velocity = jet.pose.velocity + correction * (self.velocity - jet.pose.velocity);
    }

    pub fn step(&mut self, dt: f32, wind: Vec3) -> bool {
        self.age += dt;
        let dv = ((wind - self.velocity) * self.drag - Vec3::Y * GRAVITY) * dt;
        self.position += (self.velocity + dv * 0.5) * dt;
        self.velocity += dv;
        self.age < LIFETIME
    }

    pub fn ground_hit(&self, from: Vec3, terrain: &Terrain) -> Option<Vec3> {
        for t in [0.5, 1.] {
            let p = from.lerp(self.position, t);
            let ground = surface(p, terrain);
            if p.y <= ground {
                return Some(p.with_y(ground));
            }
        }
        None
    }
}

#[derive(Default)]
pub(super) struct Gun {
    pub fired: u32,
    pub flash: f32,
    pub spool: f32,
    phase: f32,
}

impl Gun {
    pub fn step(&mut self, dt: f32, trigger: bool, jet: Aircraft, player: bool) -> Option<Round> {
        self.flash = (self.flash - dt).max(0.);
        let firing = trigger && self.fired < AMMO;
        self.spool = (self.spool + dt * if firing { 6. } else { -4. }).clamp(0., 1.);
        if !firing {
            self.phase = self.phase.min(self.spool);
            return None;
        }
        self.phase += dt * self.spool * 100.;
        if self.phase < 1. {
            return None;
        }
        self.phase -= 1.;
        self.flash = 0.038;
        let shot = self.fired as f32;
        let (x, y) = (shot * 2.399_963).sin_cos();
        let spread = (shot * 0.754_877_7).fract().sqrt() * if player { 0.003 } else { 0.012 };
        let aim = Vec3::new(x * spread, y * spread, -1.).normalize();
        let round = Round {
            position: jet.muzzle(),
            velocity: jet.pose.velocity + jet.pose.body * aim * SPEED,
            drag: jet.drag(),
            player,
            tracer: self.fired.is_multiple_of(4),
            age: 0.,
        };
        self.fired += 1;
        Some(round)
    }
}

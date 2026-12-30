use crate::{
    carrier,
    lens::{Lens, Material, relative},
    terrain::{FIELD_X, RUNWAY_END, Terrain},
    view::{Pose, View},
    wake::Billboard,
    water::Wash,
    world::Track,
};
use std::collections::VecDeque;
use strata_engine::math::{Vec3, Vec3Swizzles};
use strata_engine::world::terrain::ramp;

pub const MAX_SPRAY: usize = 2048;
const LIFE: f32 = 1.45;
const CLOUD_LIFE: f32 = 2.8;
const SHEET_LIFE: f32 = 0.67;

struct Plume {
    position: Vec3,
    velocity: Vec3,
    age: f32,
    seed: f32,
    strength: f32,
}

struct Particle {
    material: Material,
    position: Vec3,
    velocity: Vec3,
    seed: f32,
    age: f32,
    radius: f32,
    mist: f32,
    waterline: f32,
    stream: Option<usize>,
}

#[derive(Default)]
pub struct Spray {
    airborne: VecDeque<Particle>,
    plumes: VecDeque<Plume>,
    seed: u32,
    carry: [f32; 4],
    speed: f32,
    loaded: [bool; 3],
    step: f32,
    waterline: f32,
}

fn grit_at(point: Vec3) -> f32 {
    if carrier::height(point.xz()).is_some() {
        return 0.24;
    }
    let x = point.x - FIELD_X;
    let runway = x.abs() < 43. && point.z.abs() < RUNWAY_END + 76.;
    let taxi = (x - 122.).abs() < 14. && point.z.abs() < 2054.;
    let apron = (110. ..202.).contains(&x) && (point.z - 1790.).abs() < 250.;
    let exit = (28. ..122.).contains(&x) && ((point.z / 680.).round() * 680. - point.z).abs() < 14.;
    if runway || taxi || apron || exit {
        0.52
    } else {
        2.1
    }
}

impl Spray {
    pub fn over_water(&mut self, pos: Vec3, track: &Track, terrain: &Terrain) -> Vec3 {
        self.waterline = if pos.y < 48. {
            crate::water::surface(&track.sea, pos.xz(), terrain, track.sector).level
        } else {
            0.
        };
        pos - Vec3::Y * self.waterline
    }

    pub fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }

    fn count(&mut self, source: usize, amount: f32) -> usize {
        self.carry[source] += amount;
        let count = self.carry[source] as usize;
        self.carry[source] -= count as f32;
        count
    }

    pub fn emit(&mut self, material: Material, position: Vec3, velocity: Vec3) {
        self.spawn(material, position, velocity, 0., 0., None);
    }

    pub fn drip(&mut self, position: Vec3, velocity: Vec3, radius: f32) {
        self.spawn(Material::Water, position, velocity, radius, 0., None);
    }

    fn atomize(&mut self, position: Vec3, velocity: Vec3, strength: f32) {
        if strength < 0.025 {
            return;
        }
        if self.plumes.len() == 384 {
            self.plumes.pop_front();
        }
        let seed = self.random();
        self.plumes.push_back(Plume {
            position,
            velocity,
            age: 0.,
            seed,
            strength: strength.min(1.45),
        });
    }

    fn spawn(
        &mut self,
        material: Material,
        position: Vec3,
        velocity: Vec3,
        radius: f32,
        mist: f32,
        stream: Option<usize>,
    ) {
        if self.airborne.len() == MAX_SPRAY {
            self.airborne.pop_front();
        }
        let seed = self.random();
        self.airborne.push_back(Particle {
            material,
            position,
            velocity,
            seed,
            age: 0.,
            radius,
            mist,
            waterline: self.waterline,
            stream,
        });
    }

    pub fn roll(
        &mut self,
        dt: f32,
        track: &Track,
        pose: Pose,
        wheels: &[f32; 7],
        terrain: &Terrain,
    ) {
        let velocity = pose.velocity.with_y(0.);
        let speed = velocity.length();
        let previous = std::mem::replace(&mut self.speed, speed);
        let was_loaded = self.loaded;
        self.loaded = std::array::from_fn(|i| track.gear == 1. && wheels[i] > 0.);
        if dt <= 0. || speed < 1.5 || !self.loaded.contains(&true) {
            return;
        }
        let forward = velocity / speed;
        let right = forward.cross(Vec3::Y);
        let slip = velocity.dot(pose.body * Vec3::X);
        let acceleration = (speed - previous) / dt;
        let braking = (-acceleration / 5.).clamp(0., 1.);
        let launch = ((acceleration - 18.) / 16.).clamp(0., 1.);
        let scrub = (slip.abs() * 0.25 + wheels[3].abs() * 1.8 + braking + launch).min(2.);
        for (i, (x, z)) in [(0., -4.97), (-1.304, 1.53), (1.304, 1.53)]
            .into_iter()
            .enumerate()
        {
            if !self.loaded[i] {
                continue;
            }
            let mut point = track.pos + pose.body * Vec3::new(x, -2.59 + wheels[i], z);
            point.y = terrain.surface_in(point.xz(), track.sector);
            if point.y == 0. {
                continue;
            }
            let load = (wheels[i] / 0.09).min(1.6);
            let landing = if was_loaded[i] { 0. } else { speed * 0.4 };
            let amount = dt * speed * load * (1.6 + 2.2 * scrub) + landing;
            for _ in 0..self.count(i, amount * grit_at(point)) {
                let rise = (3.8 + speed * (0.05 + 0.23 * self.random()))
                    * (1. + 0.15 * scrub + 0.3 * launch);
                let side = speed * (0.18 * (self.random() - 0.5) - wheels[3] * 0.09) - slip * 0.5;
                let kick = velocity * (0.32 * self.random() - 0.21) + right * side + Vec3::Y * rise;
                self.emit(Material::Grit, point + Vec3::Y * 0.03, kick);
            }
        }
    }

    pub fn sea(&mut self, pos: Vec3, velocity: Vec3, pressure: f32) {
        if pressure <= 0. {
            return;
        }
        let motion = velocity.with_y(0.);
        let forward = motion.normalize_or_zero();
        let right = forward.cross(Vec3::Y);
        let lift = motion.length() * (pressure / 3.).min(1.).sqrt();
        for _ in 0..self.count(3, (pressure * 4.).min(13.)) {
            let offset = (self.random() - 0.5) * 5.;
            let point = pos.with_y(self.waterline + 0.04) - forward * 3. + right * offset;
            let side = lift * (0.035 * offset + 0.12 * (self.random() - 0.5));
            let rise = lift * (0.065 + 0.32 * self.random());
            let kick = motion * (0.23 * self.random() - 0.04) + right * side + Vec3::Y * rise;
            self.emit(Material::Water, point, kick);
        }
    }

    pub fn exhaust(&mut self, pos: Vec3, velocity: Vec3, pressure: f32, jets: [Wash; 2]) {
        if pressure <= 0. {
            return;
        }
        let motion = velocity.with_y(0.);
        let right = motion.normalize_or_zero().cross(Vec3::Y);
        let speed = motion.length().clamp(80., 280.);
        let strength = (pressure / 3.).min(1.4);
        for (lane, jet) in jets.into_iter().enumerate() {
            let side = 2. * lane as f32 - 1.;
            let spread = right * side;
            let root = pos.with_y(self.waterline + 0.13) - motion * 0.034 + spread * 2.92;
            let group = (0.16 * root.z + 0.21 * root.x + side).sin();
            let kick =
                speed * strength.sqrt() * (Vec3::Y * (0.197 + 0.033 * group) + spread * 0.145);
            self.spawn(Material::Water, root, kick, 0., 0.75 * strength, Some(lane));
            let load = 0.53 * strength + 0.7 * jet.strength;
            let lift = speed * load.sqrt() * (0.047 + 0.124 * self.random());
            let spread_speed = speed * (0.042 + 0.096 * self.random()) * load.sqrt();
            let drift = motion * (0.072 * self.random() - 0.091);
            let start = root - motion * (0.013 + 0.021 * self.random());
            self.atomize(start, spread * spread_speed + Vec3::Y * lift + drift, load);
            if jet.strength < 0.01 {
                continue;
            }
            let source = Vec3::new(jet.point[0], self.waterline + 0.15, jet.point[1]);
            let lift = jet.strength.sqrt().min(1.25);
            let plume =
                speed * lift * (Vec3::Y * (0.26 - 0.045 * group) + spread * 0.18) - motion * 0.05;
            self.spawn(
                Material::Water,
                source + spread * jet.width,
                plume,
                0.,
                0.85 * jet.strength,
                Some(lane + 2),
            );
            let count = (6. * jet.strength).ceil().min(7.) as usize;
            for i in 0..count {
                let s = (i as f32 + self.random()) / count as f32;
                let point =
                    source - motion * (s / 60.) + spread * jet.width * (0.45 + self.random());
                let lift_speed = speed * (0.013 + 0.19 * self.random().powi(2)) * lift;
                let outward = speed * (0.039 + 0.104 * s) * lift;
                let drop = spread * outward + Vec3::Y * lift_speed - motion * 0.058;
                self.emit(Material::Water, point, drop);
            }
        }
    }

    pub fn flyby(&mut self, pos: Vec3, velocity: Vec3, pressure: f32) {
        if pressure <= 0. {
            return;
        }
        self.sea(pos, velocity, pressure);
        let motion = velocity.with_y(0.);
        let forward = motion.normalize_or_zero();
        let right = forward.cross(Vec3::Y);
        let lift = pressure.sqrt();
        for side in [-1., 1.] {
            let offset = right * side;
            let point =
                pos.with_y(self.waterline + 0.15) - forward * (5. + side + self.random()) + offset;
            let kick = offset * (5. + 4. * self.random()) + Vec3::Y * (2. + 5. * self.random());
            self.spawn(
                Material::Water,
                point,
                kick * lift + motion * 0.12,
                0.,
                0.48,
                None,
            );
            self.atomize(point, kick * (2.2 * lift) - motion * 0.04, pressure * 0.34);
        }
    }

    #[cfg(test)]
    pub fn impact(&mut self, point: Vec3, velocity: Vec3) {
        self.strike(point, velocity, point.y == 0.);
    }

    pub fn skip(&mut self, point: Vec3, velocity: Vec3) {
        self.waterline = point.y;
        let forward = velocity.with_y(0.);
        let speed = forward.length().min(260.);
        let right = forward.normalize_or_zero().cross(Vec3::Y);
        for side in [-1., 1.] {
            let edge = right * side;
            let source = point + edge * 1.4 + Vec3::Y * 0.14;
            let lift = 0.083 + 0.14 * self.random();
            let spray = (edge * 0.21 + Vec3::Y * lift) * speed + forward * 0.12;
            self.atomize(source, spray, speed / 126.);
            for _ in 0..4 {
                let kick = spray * (0.13 + self.random()) + edge * (8. * self.random());
                self.emit(Material::Water, source, kick);
            }
        }
    }

    pub fn strike(&mut self, point: Vec3, velocity: Vec3, water: bool) {
        self.waterline = if water { point.y } else { 0. };
        let material = if water {
            Material::Water
        } else {
            Material::Grit
        };
        let speed = velocity.length().min(285.);
        let forward = velocity.with_y(0.).try_normalize().unwrap_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y);
        if water {
            for i in 0..48 {
                let a = i as f32 * 2.399963;
                let cone = right * a.sin() + forward * a.cos();
                let fan = cone * (0.086 + 0.21 * self.random());
                let lift = Vec3::Y * (0.04 + 0.32 * self.random());
                self.atomize(
                    point + 2.3 * cone,
                    (fan + lift + 0.08 * forward) * speed,
                    speed / 140.,
                );
            }
        }
        for _ in 0..(speed * 6.) as usize {
            let angle = (self.random() - 0.5) * 4.;
            let side = right * angle.sin() - forward * angle.cos();
            let radial = speed * (0.18 + 0.46 * self.random());
            let rise = speed * (0.08 + 0.36 * self.random());
            self.emit(
                material,
                point + Vec3::Y * 0.1,
                side * radial + Vec3::Y * rise,
            );
        }
    }

    #[cfg(test)]
    fn advance(&mut self, dt: f32, wind: Vec3, terrain: &Terrain, lens: &mut Lens) {
        self.advance_over(
            dt,
            wind,
            terrain,
            lens,
            &Track::default(),
            &mut crate::water::Field::default(),
        );
    }

    pub fn advance_over(
        &mut self,
        dt: f32,
        wind: Vec3,
        terrain: &Terrain,
        lens: &mut Lens,
        track: &Track,
        field: &mut crate::water::Field,
    ) {
        self.step = dt;
        self.plumes.retain_mut(|p| {
            p.age += dt;
            let rate = 3.2 + p.seed * 1.9;
            let terminal = wind - Vec3::Y * (4.4 / rate);
            let drag = 1. - (-rate * dt).exp();
            p.position += terminal * dt + (p.velocity - terminal) * (drag / rate);
            p.velocity = p.velocity.lerp(terminal, drag);
            p.age < CLOUD_LIFE && p.position.y > -2.
        });
        let drag = 1. - (-1.1 * dt).exp();
        let mist_drag = 1. - (-8. * dt).exp();
        self.airborne.retain_mut(|p| {
            let from = p.position;
            p.age += dt;
            if p.stream.is_some() && p.age >= SHEET_LIFE {
                return false;
            }
            let drag = if p.mist > 0. {
                mist_drag
            } else if p.radius > 0. {
                let relative = (wind - p.velocity).length();
                1. - 1. / (1. + dt * 0.00028 * relative / p.radius)
            } else {
                drag
            };
            p.velocity = p.velocity.lerp(wind, drag) - Vec3::Y * (9.81 * dt);
            p.position += p.velocity * dt;
            let size = if p.mist > 0. {
                (p.seed * p.mist).min(0.65)
            } else if p.radius > 0. {
                (p.radius / 0.009).min(1.)
            } else {
                p.seed
            };
            let q = track.pos + relative(p.position, track.pos);
            let ground = terrain.surface_in(q.xz(), track.sector);
            let falling = p.material == Material::Water && p.mist == 0. && p.velocity.y < 0.;
            if falling
                && dt > 0.
                && q.y < 2.4
                && ground <= 2.
                && let Some(water) =
                    crate::water::above(&track.sea, q.xz(), terrain, track.sector, ground)
            {
                p.waterline = water.level;
                if q.y <= water.level {
                    let back = ((water.level - q.y) / -p.velocity.y).min(dt);
                    let hit = q.xz() - back * p.velocity.xz();
                    let energy = (water.flow.y - p.velocity.y).clamp(0.2, 12.);
                    field.reentry(hit, (0.22 + 0.78 * size) * (energy / 5.).sqrt());
                    return false;
                }
            }
            let floor = if ground == 0. { p.waterline } else { ground };
            p.age < LIFE
                && q.y > floor
                && (!lens.intercept(from, p.position, p.material, size) || p.mist > 0.)
        });
    }

    pub fn particles(
        &self,
        view: &View,
        motion: Vec3,
        fraction: f32,
        output: &mut Vec<Billboard>,
    ) -> u32 {
        let lag = self.step * (1. - fraction.clamp(0., 1.));
        let limit = output.len() + MAX_SPRAY;
        for p in &self.plumes {
            let t = p.age - lag;
            if t <= 0.04 {
                continue;
            }
            let pos = p.position - p.velocity * lag;
            let depth = relative(pos, view.eye).dot(view.look);
            let spread = 1. - (-2.8 * t).exp();
            let radius = (0.51 + (2.55 + 1.17 * p.seed) * spread + 1.36 * t) * p.strength.sqrt();
            if depth <= radius * 0.6 || depth > 1850. {
                continue;
            }
            let opacity = p.strength
                * ramp(0.04, 0.36, t)
                * (1. - t / CLOUD_LIFE).powi(2)
                * ramp(0.6, 3.5, depth / radius)
                * (1. - ramp(1200., 1850., depth));
            if opacity < 0.004 {
                continue;
            }
            let skirt = pos.y.max(0.).min(1.8 * radius) * (0.31 - 0.11 * p.seed);
            let center = relative(pos - Vec3::Y * skirt, view.position);
            let axis = p.velocity * 0.07 + Vec3::Y * (skirt + radius * (0.62 + 0.66 * p.seed));
            output.push([
                center.x, center.y, center.z, radius, axis.x, axis.y, axis.z, opacity, p.seed, t,
                21., depth,
            ]);
        }
        let mut streams: [Option<(Vec3, f32, f32)>; 4] = [None; 4];
        for p in &self.airborne {
            let Some(lane) = p.stream else { continue };
            let age = (p.age - lag).max(0.);
            let pos = p.position - p.velocity * lag;
            let top = relative(pos - Vec3::Y * p.waterline, view.position);
            let density = p.mist * (1. - age / SHEET_LIFE).powi(2);
            if let Some((last, time, opacity)) = streams[lane].replace((top, age, density))
                && time - age < 0.026
                && top.distance_squared(last) < 144.
                && relative(pos, view.eye).dot(view.look) > -12.
                && output.len() < limit
            {
                let side = [-1., 1., -2., 2.][lane];
                output.push([
                    last.x, last.y, last.z, time, top.x, top.y, top.z, age, opacity, density, 18.,
                    side,
                ]);
            }
        }
        let reflected = output.len() as u32;
        for p in self.airborne.iter().rev() {
            if output.len() == limit {
                break;
            }
            if p.stream.is_some() || p.age < lag {
                continue;
            }
            let pos = p.position - p.velocity * lag;
            let depth = relative(pos, view.eye).dot(view.look);
            if depth < 0.5 || (p.mist == 0. && depth >= 120.) {
                continue;
            }
            let center = relative(pos, view.position);
            if p.mist > 0. {
                let age = p.age - lag;
                let radius = 0.34 + 0.48 * p.seed + age * 4.;
                let sheet = (1. - age / 0.22).max(0.) * (pos.y - p.waterline) * 0.44;
                let axis = p.velocity * (0.022 + 0.016 * p.seed) + Vec3::Y * sheet;
                let opacity = p.mist * (1. - age / LIFE).powi(6) * (depth / (6. * radius)).min(1.);
                output.push([
                    center.x,
                    center.y - sheet,
                    center.z,
                    radius,
                    axis.x,
                    axis.y,
                    axis.z,
                    opacity,
                    p.seed,
                    age,
                    17.,
                    depth,
                ]);
                continue;
            }
            let axis = ((p.velocity - motion) * 0.0012).clamp_length_max(depth * 0.038);
            let (width, opacity) = if p.radius > 0. {
                (p.radius, (1. - p.age / LIFE) * 0.64)
            } else {
                (
                    (0.008 + 0.017 * p.seed).min(depth * 0.005),
                    (1. - p.age / LIFE) * (depth * 0.18).min(0.82),
                )
            };
            let kind = if p.material == Material::Water {
                6.
            } else {
                5.
            };
            output.push([
                center.x, center.y, center.z, width, axis.x, axis.y, axis.z, opacity, p.seed,
                p.age, kind, depth,
            ]);
        }
        reflected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lens::MAX_MARKS, terrain::FIELD_HEIGHT, view::Rig, water::Field};
    use std::sync::LazyLock;
    use strata_engine::render::scene::LensLayer;

    static TERRAIN: LazyLock<Terrain> = LazyLock::new(Terrain::generate);
    const DT: f32 = 1. / 120.;

    #[test]
    fn falling_spray_and_runoff_make_one_water_contact_each_but_grit_and_decks_do_not() {
        let count = |center: Vec3| {
            let mut field = Field::default();
            let mut spray = Spray::default();
            let mut lens = Lens::default();
            let track = Track::default();
            let from = center + Vec3::Y * 0.035;
            let speed = Vec3::NEG_Y * 8.;
            spray.drip(from, speed, 0.003);
            spray.emit(Material::Water, from + Vec3::X * 0.3, speed);
            spray.emit(Material::Grit, from, speed);
            let view = crate::visibility::Frustum::new(
                strata_engine::math::Mat4::from_translation(-center.with_y(0.)),
            );
            for _ in 0..3 {
                field.advance(DT, strata_engine::math::Vec2::ZERO, track.sector);
                spray.advance_over(DT, Vec3::ZERO, &TERRAIN, &mut lens, &track, &mut field);
            }
            let mut data = [0.; crate::water::UNIFORMS];
            field.uniforms(&mut data, center, &view);
            data[3]
        };
        assert_eq!(count(Vec3::ZERO), 2.);
        assert_eq!(count(Vec3::new(FIELD_X, FIELD_HEIGHT, 0.)), 0.);
        let berth = carrier::SITES[0];
        assert_eq!(count(Vec3::new(berth.x, carrier::DECK, berth.y)), 0.);
    }

    #[test]
    fn spray_and_downwash_follow_the_wave_below_the_jet() {
        let mut spray = Spray::default();
        let mut track = Track::default();
        track.sea = crate::sea::Sea::new(0., strata_engine::math::Vec2::Y * 21.);
        let pos = Vec3::Y * 5.;
        let level = track.sea.at(pos.xz(), &*TERRAIN, track.sector).level;
        let clearance = spray.over_water(pos, &track, &TERRAIN);
        assert!(level < 0. && clearance.y == pos.y - level);
        spray.sea(pos, Vec3::NEG_Z * 140., 2.);
        assert!(!spray.airborne.is_empty());
        assert!(spray.airborne.iter().all(|p| p.position.y == level + 0.04));
        spray.advance(DT, Vec3::ZERO, &TERRAIN, &mut Lens::default());
        assert!(!spray.airborne.is_empty());
    }

    #[test]
    fn spray_lanes_share_endpoints_but_never_span_an_emission_gap() {
        let mut spray = Spray::default();
        let view = Rig::default().view(Vec3::ZERO, 2., 1, 1.);
        for tick in [8, 6, 4, 0] {
            for lane in 0..4 {
                let point = view.eye + view.look * (20. + tick as f32) + Vec3::X * lane as f32;
                spray.spawn(Material::Water, point, Vec3::ZERO, 0., 1., Some(lane));
                spray.airborne.back_mut().unwrap().age = tick as f32 * DT;
            }
        }
        let mut segments = Vec::new();
        spray.particles(&view, Vec3::ZERO, 1., &mut segments);
        assert_eq!(segments.len(), 8);
        for (a, b) in segments[..4].iter().zip(&segments[4..]) {
            assert_eq!(a[10], 18.);
            assert_eq!(a[11], b[11]);
            assert_eq!(a[4..8], b[..4]);
            assert_eq!(a[9], b[8]);
        }
    }

    #[test]
    fn powered_pass_lifts_spray_on_both_sides_before_the_chase_camera_passes() {
        let mut field = Field::default();
        let mut spray = Spray::default();
        let mut lens = Lens::default();
        let pose = Pose {
            velocity: Vec3::NEG_Z * 180.,
            ..Default::default()
        };
        let pos = Vec3::Y * 4.5;
        let (pressure, jets) = field.powered_flyby(2. * DT, pos, pose, 110000., &TERRAIN);
        spray.exhaust(pos, pose.velocity, pressure, jets);
        for _ in 0..12 {
            spray.advance(DT, Vec3::ZERO, &TERRAIN, &mut lens);
        }
        for side in [-1., 1.] {
            assert!(spray.airborne.iter().any(|p| {
                p.mist > 0.
                    && p.position.y > 2.
                    && p.position.x * side > 2.
                    && p.position.z < 33. - 0.1 * 180.
            }));
        }
    }

    #[test]
    fn a_deck_observer_sees_the_spray_cloud_beyond_individual_droplet_range() {
        let mut spray = Spray::default();
        let eye = Vec3::Y * 23.;
        let mut view = Rig::default().view(eye, 1.78, 8, 1.);
        view.eye = eye;
        view.look = Vec3::NEG_Z;
        let jet = Vec3::new(0., 8., -350.);
        let velocity = Vec3::NEG_Z * 235.;
        let mut particles = Vec::new();
        spray.flyby(jet, velocity, 0.);
        assert!(spray.airborne.is_empty());
        spray.flyby(jet, velocity, 2.);
        spray.particles(&view, Vec3::ZERO, 1., &mut particles);
        assert_eq!(particles.len(), 2);
        assert!(particles.iter().all(|p| p[10] == 17. && p[11] > 300.));
    }

    #[test]
    fn runoff_falls_under_gravity_and_catches_the_crosswind() {
        let mut spray = Spray::default();
        let mut lens = Lens::default();
        let point = Vec3::new(FIELD_X, FIELD_HEIGHT + 2., 900.);
        spray.drip(point, Vec3::ZERO, 0.005);
        for _ in 0..36 {
            spray.advance(DT, Vec3::X * 6., &TERRAIN, &mut lens);
        }
        assert!(spray.airborne[0].position.x > point.x);
        assert!(spray.airborne[0].position.y < point.y - 0.3);
        for _ in 0..66 {
            spray.advance(DT, Vec3::X * 6., &TERRAIN, &mut lens);
        }
        assert!(spray.airborne.is_empty());
    }

    #[test]
    fn only_loaded_moving_wheels_throw_grit_and_scrub_and_soft_ground_raise_the_rate() {
        let trail = |x, speed, gear, compression, steering| {
            let mut track = Track::at_airfield(false);
            track.pos = Vec3::new(x, FIELD_HEIGHT + 2.5, 900.);
            track.gear = gear;
            let pose = Pose {
                velocity: Vec3::NEG_Z * speed,
                ..Default::default()
            };
            let mut spray = Spray::default();
            let wheels = [0., compression, 0., steering, 0., 0., 0.];
            for i in 0..=120 {
                spray.roll(
                    if i == 0 { 0. } else { DT },
                    &track,
                    pose,
                    &wheels,
                    &TERRAIN,
                );
            }
            assert!(spray.airborne.iter().all(|p| {
                p.material == Material::Grit
                    && p.velocity.y > 0.
                    && p.position.x < x
                    && (p.position.y - FIELD_HEIGHT).abs() < 0.05
            }));
            spray.airborne.len()
        };
        assert_eq!(trail(FIELD_X, 0., 1., 0.1, 0.), 0);
        assert_eq!(trail(FIELD_X, 70., 0., 0.1, 0.), 0);
        assert_eq!(trail(FIELD_X, 70., 1., 0., 0.), 0);
        let roll = trail(FIELD_X, 70., 1., 0.1, 0.);
        assert!(roll > trail(FIELD_X, 15., 1., 0.1, 0.));
        assert!(roll < trail(FIELD_X, 70., 1., 0.1, 0.35));
        assert!(roll < trail(FIELD_X - 90., 70., 1., 0.1, 0.));
    }

    #[test]
    fn the_same_airborne_spray_can_strike_chase_but_miss_a_distant_camera() {
        let run = |water: bool, mode| {
            let mut spray = Spray::default();
            let mut lens = Lens::default();
            let mut rig = Rig::default();
            let mut field = Field::default();
            let mut track = Track::default();
            let speed = if water { 210. } else { 78. };
            let pose = Pose {
                velocity: Vec3::NEG_Z * speed,
                airspeed: speed,
                ..Default::default()
            };
            track.pos = if water {
                Vec3::Y * 5.
            } else {
                Vec3::new(FIELD_X, FIELD_HEIGHT + 2.5, 900.)
            };
            track.gear = f32::from(!water);
            rig.advance(0., pose);
            let camera = |pos| rig.view(pos, 1.78, mode, 1.);
            let mut marks = [[0.; 8]; MAX_MARKS];
            for i in 0..240 {
                track.pos += pose.velocity * DT;
                lens.advance(DT, camera(track.pos), 1.78, Vec3::ZERO);
                spray.advance(DT, Vec3::ZERO, &TERRAIN, &mut lens);
                let pressure = field.flyby(DT, track.pos, pose.velocity, 90000., &TERRAIN);
                spray.sea(track.pos, pose.velocity, pressure);
                spray.roll(DT, &track, pose, &[0.1, 0.1, 0.1, 0., 0., 0., 0.], &TERRAIN);
                if i < 10 {
                    assert_eq!(lens.instances(&mut marks), 0);
                }
            }
            let mut particles = Vec::new();
            spray.particles(&camera(track.pos), lens.velocity, 1., &mut particles);
            assert!(particles.len() <= MAX_SPRAY);
            assert!(particles.iter().flatten().all(|v| v.is_finite()));
            let count = lens.instances(&mut marks);
            assert!(marks[..count].iter().all(|p| p[7] == f32::from(water)));
            count
        };
        for water in [true, false] {
            assert!(run(water, 0) > 0);
            assert_eq!(run(water, 5), 0);
        }
    }

    #[test]
    fn an_impact_burst_uses_its_contact_material_and_expires() {
        let mut spray = Spray::default();
        let mut lens = Lens::default();
        spray.impact(Vec3::ZERO, Vec3::NEG_Z * 210.);
        assert!(spray.airborne.iter().all(|p| p.material == Material::Water));
        spray.impact(Vec3::Y * 10., Vec3::NEG_Z * 210.);
        assert_eq!(spray.airborne.len(), MAX_SPRAY);
        assert_eq!(spray.airborne.back().unwrap().material, Material::Grit);
        for _ in 0..100 {
            spray.advance(1. / 60., Vec3::X, &TERRAIN, &mut lens);
        }
        assert!(spray.airborne.is_empty());
    }

    #[test]
    fn atomized_water_rises_after_the_pass_and_outlasts_the_sheets() {
        let mut spray = Spray::default();
        let mut lens = Lens::default();
        let wind = Vec3::X * 6.;
        let mut view = Rig::default().view(Vec3::ZERO, 1.78, 8, 1.);
        view.eye = Vec3::new(-90., 6., 0.);
        view.look = Vec3::X;
        spray.exhaust(Vec3::Y * 5., Vec3::NEG_Z * 198., 3., [Wash::default(); 2]);
        let mut particles = Vec::new();
        assert_eq!(spray.particles(&view, Vec3::ZERO, 1., &mut particles), 0);
        let before = spray.plumes[1].position;
        for _ in 0..132 {
            spray.advance(DT, wind, &TERRAIN, &mut lens);
        }
        assert!(spray.airborne.iter().all(|p| p.stream.is_none()));
        let after = spray.plumes[1].position;
        assert!(after.x > before.x + 5. && after.y > before.y + 1.);
        particles.clear();
        let end = spray.particles(&view, Vec3::ZERO, 1., &mut particles);
        assert_eq!(end, 2);
        assert!(particles[..2].iter().all(|p| p[10] == 21. && p[7] > 0.));
        spray.advance(0., wind, &TERRAIN, &mut lens);
        assert_eq!(spray.plumes[1].position, after);
        for _ in 0..240 {
            spray.advance(DT, wind, &TERRAIN, &mut lens);
        }
        assert!(spray.plumes.is_empty());
    }

    #[test]
    fn shedding_at_a_hull_contact_keeps_the_instance_budget() {
        let mut spray = Spray::default();
        let mut view = Rig::default().view(Vec3::ZERO, 1.78, 8, 1.);
        view.eye = Vec3::new(-54., 4., 0.);
        view.look = Vec3::X;
        for _ in 0..8 {
            spray.strike(Vec3::Y * 0.2, Vec3::NEG_Z * 240., true);
            spray.skip(Vec3::NEG_Z * 4., Vec3::NEG_Z * 168.);
        }
        spray.advance(0.15, Vec3::ZERO, &TERRAIN, &mut Lens::default());
        let mut particles = vec![[0.; 12]; 12];
        let reflected = spray.particles(&view, Vec3::ZERO, 1., &mut particles);
        assert!(reflected > 12 && reflected < particles.len() as u32);
        assert!(particles.len() <= MAX_SPRAY + 12);
        assert!(particles.iter().flatten().all(|v| v.is_finite()));
    }
}

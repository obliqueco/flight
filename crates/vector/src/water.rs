use crate::{
    crash::Crash,
    sea::{Sea, Surface},
    terrain::{LAKE, RADII, Terrain, channel},
    view::Pose,
    visibility::Frustum,
    world::{PERIOD, Track, wrap},
};
use strata_engine::math::{Vec2, Vec3, Vec3Swizzles};
use strata_engine::world::terrain::ramp;

mod interaction;
pub use interaction::UNIFORMS;

fn world_delta(delta: Vec2) -> Vec2 {
    let span = 5. * PERIOD;
    delta - (delta / span).round() * span
}

fn basin_flow(p: Vec2, sector: Vec2) -> (f32, Vec3) {
    let q = world_delta(p + sector * PERIOD);
    if !(-1930. ..=180.).contains(&q.x) || (q.y - LAKE.y).abs() > 560. {
        return (1., Vec3::ZERO);
    }
    let lake = 1. - ramp(1.04, 1.48, ((q - LAKE) / RADII).length());
    let (center, bend, width) = channel(q.x);
    let banks = 1. - ramp(0.99, 2.35, (q.y - center).abs() / width);
    let river = ramp(-1010., -800., q.x) * banks * (1. - ramp(-193., 122., q.x));
    let current = Vec3::new(1., 0., bend) * (2.1 * river * ramp(-814., -560., q.x));
    (1. - 0.925 * lake.max(river), current)
}

pub fn surface(sea: &Sea, p: Vec2, terrain: &Terrain, sector: Vec2) -> Surface {
    let mut water = sea.at(p, terrain, sector);
    let (exposure, current) = basin_flow(p, sector);
    water.level *= exposure;
    water.slope *= exposure;
    water.flow = water.flow * exposure + current;
    water
}

pub fn above(sea: &Sea, p: Vec2, terrain: &Terrain, sector: Vec2, ground: f32) -> Option<Surface> {
    if ground > 2. {
        return None;
    }
    let water = surface(sea, p, terrain, sector);
    (ground == 0. || water.level > ground).then_some(water)
}

pub fn height(sea: &Sea, p: Vec2, terrain: &Terrain, sector: Vec2) -> f32 {
    let ground = terrain.surface_in(p, sector);
    above(sea, p, terrain, sector, ground).map_or(ground, |water| water.level)
}

pub use strata_engine::world::water::{BATCH, SIZE, Step, Wash};
const HALF: f32 = SIZE as f32 * 0.5;
const DT: f32 = 1. / 60.;
const LIFETIME: u32 = 600;

fn relative(delta: Vec2) -> Vec2 {
    Vec2::new(wrap(delta.x), wrap(delta.y))
}

#[derive(Default)]
pub struct Field {
    origin: Vec2,
    sector: Vec2,
    interaction: interaction::Interaction,
    sample: u32,
    wash: f32,
    remaining: u32,
    elapsed: f32,
    wreck_step: u32,
    contact: Vec2,
    pub steps: Vec<Step>,
}

impl Field {
    pub fn advance(&mut self, dt: f32, wind: Vec2, sector: Vec2) {
        self.sector = sector;
        self.interaction.advance(dt, wind);
    }

    pub fn uniforms(&self, data: &mut [f32], eye: Vec3, view: &Frustum) {
        self.interaction.uniforms(data, eye, self.sector, view);
    }

    pub fn reentry(&mut self, point: Vec2, strength: f32) {
        self.interaction.reentry(point, self.sector, strength);
    }

    pub fn strike(&mut self, world: Vec2, velocity: Vec3, track: &Track) {
        let strength = (velocity.length() / 240.).clamp(0.12, 1.6);
        let jet = track.pos.xz();
        let start = self.remaining == 0;
        let center = if start {
            jet.round()
        } else {
            jet + relative(self.origin + HALF - jet)
        };
        let offset = world_delta(world - track.sector * PERIOD - center);
        let margin = HALF - offset.abs().max_element();
        let mut front = strength;
        if margin > 22. && self.steps.len() < BATCH - 1 {
            if start {
                self.origin = center - HALF;
            }
            self.remaining = LIFETIME;
            self.steps.push(Step {
                origin: self.origin.to_array(),
                shift: if start { [SIZE as f32; 2] } else { [0.; 2] },
                end: (offset + HALF).to_array(),
                motion: [0.; 2],
                pressure: 0.,
                radius: 3. + 2.4 * strength,
                impact: strength,
                dt: 0.,
                jets: [Wash::default(); 2],
            });
            front *= 1. - 0.48 * ramp(22., 60., margin);
        }
        self.interaction.front(world, Vec2::ZERO, front);
    }

    pub fn downwash(&mut self, pos: Vec3, velocity: Vec3, thrust: f32, terrain: &Terrain) -> f32 {
        let speed = velocity.xz().length();
        let low = (1. - pos.y / 32.).clamp(0., 1.);
        if low <= 0. || speed <= 20. || terrain.surface_in(pos.xz(), self.sector) > 0. {
            return 0.;
        }
        let power = (thrust / 130000.).clamp(0., 1.);
        let pressure = low.powi(3) * ((speed - 20.) / 190.).min(1.6) * (4.3 + 1.6 * power);
        if self.sample == 0 && pressure > 0.06 {
            self.interaction
                .front(pos.xz() + self.sector * PERIOD, velocity.xz(), pressure);
        }
        pressure
    }

    pub fn placement(&self, eye: Vec2, view: &Frustum) -> [f32; 4] {
        if self.remaining == 0 {
            return [0.; 4];
        }
        let center = eye + relative(self.origin + HALF - eye);
        if !view.intersects(Vec3::new(center.x, 0., center.y), Vec3::new(HALF, 6., HALF)) {
            return [0.; 4];
        }
        let corner = center - HALF;
        let fade = (self.remaining as f32 / 60.).min(1.);
        [corner.x, corner.y, fade, self.wash]
    }

    fn step(
        &mut self,
        center: Vec2,
        end: Vec2,
        motion: Vec2,
        pressure: f32,
        radius: f32,
        hit: f32,
    ) {
        let old = self.origin;
        self.wash = 0.;
        let mut reset = self.remaining == 0;
        if pressure > 0. || hit > 0. {
            self.origin = center.round() - HALF;
            self.remaining = LIFETIME;
        } else {
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining == 0 {
                self.steps.clear();
                return;
            }
        }
        if self.steps.len() == BATCH {
            if let Some(i) = self.steps.iter().position(|s| s.dt == 0.) {
                let kick = self.steps.remove(i);
                if kick.shift != [0.; 2] {
                    self.steps[i].shift = kick.shift;
                }
            } else {
                self.steps.clear();
                reset = true;
            }
        }
        let shift = if reset {
            Vec2::splat(SIZE as f32)
        } else {
            relative(self.origin - old)
        };
        self.steps.push(Step {
            origin: self.origin.to_array(),
            shift: shift.to_array(),
            end: relative(end - self.origin).to_array(),
            motion: motion.to_array(),
            pressure,
            radius,
            impact: hit,
            dt: DT,
            jets: [Wash::default(); 2],
        });
    }

    pub fn flyby(
        &mut self,
        dt: f32,
        pos: Vec3,
        velocity: Vec3,
        thrust: f32,
        terrain: &Terrain,
    ) -> f32 {
        self.elapsed += dt;
        if self.elapsed < DT {
            return 0.;
        }
        self.elapsed -= DT;
        self.sample = (self.sample + 1) % 10;
        let pressure = self.downwash(pos, velocity, thrust, terrain);
        if pressure == 0. && self.remaining == 0 {
            return 0.;
        }
        let direction = velocity.xz().normalize_or_zero();
        self.step(
            pos.xz() - 44. * direction,
            pos.xz() - 3. * direction,
            velocity.xz() * DT,
            pressure,
            2.8 + 0.1 * pos.y,
            0.,
        );
        pressure
    }

    pub fn powered_flyby(
        &mut self,
        dt: f32,
        pos: Vec3,
        pose: Pose,
        thrust: f32,
        terrain: &Terrain,
    ) -> (f32, [Wash; 2]) {
        let pressure = self.flyby(dt, pos, pose.velocity, thrust, terrain);
        if pressure <= 0. || thrust <= 0. {
            return (pressure, [Wash::default(); 2]);
        }
        let power = (thrust / 130000.).min(1.3);
        let jets = [-1.04, 1.04].map(|x| {
            let nozzle = pos + pose.body * Vec3::new(x, 0., 6.97);
            let reach = (nozzle.y * 0.57).clamp(1., 10.);
            let target = nozzle + pose.body * Vec3::Z * reach;
            let coupling = (1. - target.y / 19.).clamp(0., 1.);
            if coupling == 0. || terrain.surface_in(target.xz(), self.sector) > 0. {
                return Wash::default();
            }
            Wash {
                point: target.xz().to_array(),
                strength: pressure.sqrt() * power * coupling * coupling,
                width: 0.95 + reach * 0.14,
            }
        });
        self.wash = (0.5 * (jets[0].strength + jets[1].strength)).min(1.);
        self.steps.last_mut().unwrap().jets = jets.map(|jet| Wash {
            point: relative(Vec2::from(jet.point) - self.origin).to_array(),
            ..jet
        });
        (pressure, jets)
    }

    pub fn impact(&mut self, point: Vec2, velocity: Vec3) {
        self.contact = point;
        let hit = ((velocity.xz().length() + 2. * (-velocity.y).max(0.)) / 220.).clamp(0.12, 1.6);
        self.interaction
            .front(point + self.sector * PERIOD, Vec2::ZERO, 0.52 * hit);
        self.step(point, point, Vec2::ZERO, 0., 3. + 2.4 * hit, hit);
    }

    pub fn wreck(&mut self, age: f32, crash: &Crash) {
        let target = (age / DT + 0.0001) as u32;
        while self.wreck_step < target && self.remaining > 0 {
            self.wreck_step += 1;
            let (end, speed) = crash.water_contact(self.wreck_step as f32 * DT);
            let motion = relative(end - self.contact);
            self.contact = end;
            let pressure = if motion.length_squared() > 0.01 {
                12. * (speed / 210.).min(1.5)
            } else {
                0.
            };
            let center = self.origin + HALF;
            let follow = relative(end - center).clamp_length_max(70.);
            self.step(end - follow, end, motion, pressure, 3.1, 0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terrain::FIELD_X, view::Rig, world::PERIOD};
    use std::sync::LazyLock;
    use strata_engine::math::{Mat4, Quat};

    static SEA: LazyLock<Terrain> = LazyLock::new(Terrain::generate);

    #[test]
    fn nearby_strikes_share_the_wake_without_advancing_time_or_moving_the_wreck() {
        let mut field = Field::default();
        let mut track = Track::default();
        let site = Vec2::new(12., -6.);
        let v = Vec3::NEG_Y * 240.;
        field.impact(site, v);
        field.wash = 0.8;
        let origin = field.origin;
        for offset in [-16., 16.] {
            field.strike(site + Vec2::X * offset, v, &track);
        }
        assert_eq!(field.steps.len(), 3);
        assert_eq!(field.steps[1].end, [HALF - 16., HALF]);
        assert_eq!(field.steps[2].end, [HALF + 16., HALF]);
        for step in &field.steps[1..] {
            assert_eq!(step.dt, 0.);
            assert_eq!(step.impact, 1.);
            assert_eq!(step.shift, [0.; 2]);
        }
        track.sector = Vec2::Y;
        field.strike(site, v, &track);
        field.strike(site + Vec2::new(350., PERIOD), v, &track);
        assert_eq!(field.steps.len(), 3);
        assert_eq!(field.origin, origin);
        assert_eq!(field.contact, site);
        assert_eq!(field.wash, 0.8);
    }

    #[test]
    fn strikes_wrap_at_the_world_seam_and_yield_to_solver_steps_under_load() {
        let mut field = Field::default();
        let mut track = Track::default();
        track.pos.x = 0.5 * PERIOD - 2.;
        track.sector.x = 2.;
        let far = Vec2::X * (track.pos.x + PERIOD);
        let v = Vec3::NEG_Y * 100.;
        field.strike(far, v, &track);
        assert!(field.steps.is_empty());
        for _ in 0..BATCH * 2 {
            field.strike(Vec2::X * (3. - 2.5 * PERIOD), v, &track);
        }
        assert_eq!(field.steps.len(), BATCH - 1);
        assert_eq!(field.steps[0].end, [HALF + 5., HALF]);
        assert_eq!(field.steps[0].shift, [SIZE as f32; 2]);
        for _ in 0..BATCH {
            field.flyby(DT, track.pos.with_y(60.), v, 0., &SEA);
        }
        assert_eq!(field.steps.len(), BATCH);
        assert_eq!(field.steps[0].shift, [SIZE as f32; 2]);
        assert!(field.steps[1..].iter().all(|s| s.shift == [0.; 2]));
        assert!(field.steps.iter().all(|s| s.dt == DT));
    }

    #[test]
    fn downwash_respects_decks_and_submerged_terrain_in_each_sector() {
        let mut field = Field::default();
        let berth = crate::carrier::SITES[0];
        let point = Vec3::new(berth.x, 5., berth.y);
        let speed = Vec3::NEG_Z * 160.;
        assert_eq!(field.downwash(point, speed, 95000., &SEA), 0.);
        field.advance(DT, Vec2::ZERO, Vec2::new(2., -1.));
        assert!(field.downwash(point, speed, 95000., &SEA) > 0.);
        let (_, jets) = field.powered_flyby(
            DT,
            point,
            Pose {
                velocity: speed,
                ..Pose::default()
            },
            110000.,
            &SEA,
        );
        assert!(jets.iter().all(|jet| jet.strength > 0.));
    }

    #[test]
    fn lake_and_channel_motion_blend_into_open_sea() {
        let lake = basin_flow(LAKE, Vec2::ZERO);
        assert!((lake.0 - 0.075).abs() < 1e-6 && lake.1 == Vec3::ZERO);
        let river = |x| basin_flow(Vec2::new(x, channel(x).0), Vec2::ZERO);
        assert_eq!(river(-400.).1.x, 2.1);
        assert_eq!(river(160.), (1., Vec3::ZERO));
        let mut last = river(-400.);
        for x in -399..=160 {
            let next = river(x as f32);
            assert!((last.0 - next.0).abs() < 0.006);
            assert!((last.1 - next.1).length() < 0.06);
            last = next;
        }
        assert_eq!(basin_flow(LAKE, Vec2::X), (1., Vec3::ZERO));
    }

    #[test]
    fn exhaust_tracks_both_nozzles_and_stops_when_power_or_coupling_is_lost() {
        let mut field = Field::default();
        let mut pose = Pose {
            velocity: Vec3::NEG_Z * 180.,
            ..Default::default()
        };
        let pos = Vec3::Y * 5.;
        let (_, jets) = field.powered_flyby(DT, pos, pose, 110000., &SEA);
        assert!(jets[0].point[0] < 0. && jets[1].point[0] > 0.);
        assert!(jets[0].point[1] > 6.97 && jets[0].strength > 0.);
        for (jet, cell) in jets.iter().zip(field.steps[0].jets) {
            assert!((Vec2::from(cell.point) + field.origin).abs_diff_eq(jet.point.into(), 1e-5));
        }
        pose.body = Quat::from_rotation_z(0.6);
        let (_, banked) = field.powered_flyby(DT, pos, pose, 110000., &SEA);
        assert!(banked[0].strength > banked[1].strength);
        let (pressure, idle) = field.powered_flyby(DT, pos, pose, 0., &SEA);
        assert!(pressure > 0. && field.wash == 0.);
        assert_eq!(idle, [Wash::default(); 2]);
        let (_, high) = field.powered_flyby(DT, pos.with_y(24.), pose, 110000., &SEA);
        assert_eq!(high, [Wash::default(); 2]);
    }

    #[test]
    fn flyby_sweeps_two_flight_ticks_and_fades_with_altitude() {
        let mut field = Field::default();
        let v = Vec3::NEG_Z * 210.;
        let p = Vec3::Y * 5.;
        field.flyby(DT, p.with_y(32.), v, 100000., &SEA);
        field.flyby(DT, p.with_x(FIELD_X), v, 100000., &SEA);
        field.flyby(DT, p, -Vec3::Z, 100000., &SEA);
        field.flyby(0., p, v, 100000., &SEA);
        field.flyby(DT * 0.5, p, v, 100000., &SEA);
        assert!(field.steps.is_empty());
        field.flyby(DT * 0.5, p + v * (DT * 0.5), v, 100000., &SEA);
        assert_eq!(field.steps.len(), 1);
        let low = field.steps[0];
        assert_eq!(low.shift, [SIZE as f32; 2]);
        assert!(Vec2::from(low.motion).abs_diff_eq(Vec2::new(0., -3.5), 1e-5));
        field.flyby(DT, p.with_y(16.), v, 100000., &SEA);
        assert!(field.steps[1].pressure > 0. && field.steps[1].pressure < low.pressure);
        field.flyby(DT, p, v, 0., &SEA);
        assert!(field.steps[2].pressure < low.pressure);
    }

    #[test]
    fn shifting_at_the_seam_preserves_world_space_and_expiry_clears_history() {
        let mut field = Field::default();
        let a = Vec2::X * (PERIOD * 0.5 - 1.);
        let b = -a;
        field.impact(a, Vec3::NEG_Y * 100.);
        let view = Frustum::new(Mat4::from_translation(Vec3::X * a.x));
        assert_eq!(field.placement(b, &view)[0], b.x - 2. - HALF);
        field.step(b, b, Vec2::X * 2., 1., 4., 0.);
        assert_eq!(field.steps[1].shift, [2., 0.]);
        assert_eq!(
            field.placement(Vec2::ZERO, &Frustum::new(Mat4::IDENTITY))[2],
            0.
        );
        for _ in 0..LIFETIME {
            field.steps.clear();
            field.step(b, b, Vec2::ZERO, 0., 4., 0.);
        }
        assert!(field.steps.is_empty());
        assert_eq!(field.placement(b, &view)[2], 0.);
        field.impact(b, Vec3::NEG_Y * 10.);
        assert_eq!(field.steps[0].shift, [SIZE as f32; 2]);
    }

    #[test]
    fn impact_and_subsequent_contacts_are_independent_of_render_rate() {
        let point = Vec3::new(3.25, 0., 2.5);
        let velocity = Vec3::new(0., -6., -210.);
        let trace = |hz| {
            let mut crash = Crash::new(point, Vec3::Y * 2., Quat::IDENTITY, velocity, &SEA);
            let mut field = Field::default();
            field.impact(point.xz(), velocity);
            let mut steps = Vec::new();
            for _ in 0..hz {
                let age = crash.advance(1. / hz as f32, &SEA);
                field.wreck(age, &crash);
                steps.append(&mut field.steps);
            }
            let mut view = Rig::default().view(point, 1.6, 1, 1.);
            crash.camera(&mut view, 1.6, &SEA);
            let mut debris = Vec::new();
            crash.particles(&view, Vec2::ZERO, &SEA, &mut debris);
            assert!(debris.iter().all(|piece| piece[10] == 2.));
            steps
        };
        let steps = trace(30);
        assert_eq!(steps, trace(120));
        assert_eq!(steps.len(), 61);
        let first = steps[0];
        assert_eq!(Vec2::from(first.origin) + Vec2::from(first.end), point.xz());
        assert!(first.impact > 0. && steps[1..].iter().all(|s| s.impact == 0.));
        assert!(steps.iter().any(|s| s.pressure > 0. && s.motion[1] < -1.));
    }
}

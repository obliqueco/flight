use crate::{
    carrier,
    sea::Sea,
    terrain::{FIELD_X, RUNWAY_END, Terrain, on_airfield},
};
use glam::{DVec2, Quat, Vec2, Vec3, Vec3Swizzles};

pub const PERIOD: f32 = 16384.;
pub(crate) fn noise(p: Vec2, frequency: i32) -> f32 {
    let q = p * (frequency as f32 / PERIOD);
    let a = q
        .floor()
        .as_ivec2()
        .rem_euclid(glam::IVec2::splat(frequency));
    let f = q - q.floor();
    let t = f * f * (Vec2::splat(3.) - 2. * f);
    let hash = |x: i32, y: i32| {
        let n = (((a.x + x) % frequency) as u32)
            .wrapping_mul(374761393)
            .wrapping_add((((a.y + y) % frequency) as u32).wrapping_mul(668265263));
        let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        (n ^ (n >> 16)) as f32 / 2147483648. - 1.
    };
    let row = |y| hash(0, y) * (1. - t.x) + hash(1, y) * t.x;
    row(0) * (1. - t.y) + row(1) * t.y
}

pub fn wrap(v: f32) -> f32 {
    v - (v / PERIOD).round() * PERIOD
}
pub fn height(p: Vec2, seed: Vec2) -> f32 {
    let t = p + seed;
    let q = t + 940. * Vec2::new(noise(t, 6), noise(t + 3217., 7));
    let shelf = 670. * noise(q, 5) + 350. * noise(q + 1700., 11) + 135. * noise(q, 23);
    let peaks = (0.55 + noise(q + 913., 4)).clamp(0., 1.);
    let fold = t + 215. * Vec2::new(noise(t + 823., 13), noise(t, 17));
    let spine = (1. - noise(fold, 10).abs()).powi(3);
    let ribs = (1. - noise(fold + 731., 27).abs()).powi(2);
    let ridge = spine * (0.58 + 0.42 * ribs);
    let detail = 145. * noise(fold, 31)
        + 75. * noise(t, 69)
        + 32. * noise(t, 147)
        + 15. * noise(t, 279)
        + 8. * noise(t, 587);
    let crest = (1. - noise(q, 14).abs()).powi(3);
    let wild = shelf - 75. + peaks * (crest * 490. + detail) + detail * 0.35;
    let along = Vec2::new(seed.x, t.y);
    let coast = -69.
        + 24. * noise(along, 24)
        + 23. * noise(along, 81)
        + 13. * noise(along, 193)
        + 6. * noise(along, 401);
    let plain = 28. + 2. * noise(t, 18);
    let toe = 950. + 255. * noise(t, 8) + 82. * noise(t, 19);
    let inland = (-p.x - toe).max(0.);
    let shoulder = (inland / 1420.).min(1.);
    let rise = inland * (0.34 + 0.13 * noise(t + 911., 7));
    let spurs = shoulder * (145. * ribs + 535. * ridge + detail);
    let west = plain + (rise + spurs).max(0.);
    let channel = west.min((coast.max(-100.) - p.x) * 0.54).max(-120.);
    let inlet = 660. + 290. * noise(t, 9) + 93. * noise(t, 24);
    let east = ((p.x - inlet) * (0.49 + 0.23 * ribs)).max(-120.).min(wild);
    let valley = channel.max(east);
    let blend = ((p.x.abs() - 2250.).max(p.y.abs() - 3300.) / 1600.).clamp(0., 1.);
    let land = valley + (wild - valley) * blend * blend * (3. - 2. * blend);
    land.min((p.x.abs() - 48.) * 0.6).max(-120.)
}

// Project local east/north motion onto the repeating map. Body attitude
// is independent of the velocity vector at nonzero alpha or sideslip.
#[derive(Default)]
pub struct Track {
    offset: DVec2,
    pub sea: Sea,
    pub sector: Vec2,
    pub pos: Vec3,
    pub gear: f32,
    pub wing_contact: [bool; 2],
    pub lift_newtons: f32,
    pub contact: Option<Vec3>,
    pub wire: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GroundAlert {
    Clear,
    Terrain,
    PullUp,
}

impl Track {
    pub fn restart(&mut self, mut next: Self) {
        next.sea = std::mem::take(&mut self.sea);
        *self = next;
    }

    // Project the actual velocity, including drift and sink, over the same
    // terrain and carrier height fields used for contact.
    pub fn ground_alert(&self, velocity: Vec3, terrain: &Terrain) -> GroundAlert {
        const LOOKAHEAD: f32 = 7.;
        const URGENT: f32 = 3.5;
        const LOW: f32 = 35.;
        let landing = self.gear >= 0.99 && velocity.y >= -6.;
        let steps = ((velocity.xz().length() * LOOKAHEAD / 8.).ceil() as u32).max(28);
        let mut caution = false;
        for i in 0..=steps {
            let t = LOOKAHEAD * i as f32 / steps as f32;
            let point = self.pos + velocity * t;
            let crossed = (point.xz() / PERIOD).round();
            let pos = point.xz() - crossed * PERIOD;
            let sector = self.sector + crossed;
            let surface = terrain.surface_in(pos, sector);
            let clearance = point.y - surface;
            let approach =
                landing && sector == Vec2::ZERO && (on_airfield(pos) || surface == carrier::DECK);
            if clearance <= 3. {
                if approach {
                    return GroundAlert::Clear;
                }
                return if t <= URGENT {
                    GroundAlert::PullUp
                } else {
                    GroundAlert::Terrain
                };
            }
            // Alert on entering low flight, but don't nag during climb-out.
            if !landing && velocity.y <= 1. && t <= 2. && clearance < LOW {
                caution = true;
            }
        }
        if caution {
            GroundAlert::Terrain
        } else {
            GroundAlert::Clear
        }
    }

    pub fn sites(&self) -> bool {
        self.sector == Vec2::ZERO
    }

    pub fn at_airfield(approach: bool) -> Self {
        let z = RUNWAY_END + if approach { 800. } else { -190. };
        Self {
            offset: Vec2::new(FIELD_X, z).as_dvec2(),
            ..Self::default()
        }
    }

    pub fn at_carrier(north: bool, approach: bool) -> Self {
        Self {
            offset: carrier::start(north, approach).as_dvec2(),
            ..Self::default()
        }
    }

    pub fn update(
        &mut self,
        dt: f64,
        east: f64,
        north: f64,
        altitude: f32,
        rotation: Quat,
        terrain: &Terrain,
    ) -> bool {
        let motion = DVec2::new(east, -north) * dt;
        self.offset += motion;
        self.wire = 0;
        let period = PERIOD as f64;
        let crossed = (self.offset / period).round();
        self.offset -= crossed * period;
        self.sector += crossed.as_vec2();
        self.sector -= (self.sector / 5.).round() * 5.;
        let point = self.offset.as_vec2();
        let sink = if dt > 0. {
            (self.pos.y - altitude) / dt as f32
        } else {
            0.
        };
        self.pos = Vec3::new(point.x, altitude, point.y);
        // Maintain the original belly clearance. Sample nose, wingtips,
        // nozzles and fins independently in the jet's current attitude.
        const CONTACTS: [Vec3; 7] = [
            Vec3::new(-2.63, 0., 2.5),
            Vec3::new(2.63, 0., 2.5),
            Vec3::new(0., -0.26, -10.),
            Vec3::new(-1.04, -0.7, 6.9),
            Vec3::new(1.04, -0.7, 6.9),
            Vec3::new(-2.74, 3.55, 6.2),
            Vec3::new(2.74, 3.55, 6.2),
        ];
        let sector = self.sector;
        let contact = |p: Vec3| {
            let height = if p.y > 16. {
                terrain.surface_in(p.xz(), sector)
            } else {
                self.sea.height(p.xz(), terrain, sector)
            };
            (p.y <= height).then_some(Vec3::new(p.x, height, p.z))
        };
        // A wingtip can shear off without a fuselage or wheel impact.
        self.wing_contact =
            [-6.9, 6.9].map(|x| contact(self.pos + rotation * Vec3::new(x, 0., 2.5)).is_some());
        self.contact = contact(self.pos - Vec3::Y * 2.).or_else(|| {
            CONTACTS
                .iter()
                .find_map(|&offset| contact(self.pos + rotation * offset))
        });
        if self.contact.is_none() && self.gear > 1. / 6. {
            let supported = self.gear == 1.
                && sink <= 6.
                && (rotation * Vec3::Y).y > 0.94
                && (rotation * Vec3::X).y.abs() < 0.18;
            if supported && self.sites() && on_airfield(point) {
                return false;
            }
            if supported && self.sites() && carrier::height(point) == Some(carrier::DECK) {
                if altitude < carrier::DECK + 3.5
                    && north > 25.
                    && (rotation * Vec3::NEG_Z).z < -0.94
                {
                    let hook = self.pos + rotation * Vec3::Z * carrier::HOOK;
                    if hook.y - 2.68 <= carrier::DECK + 0.102 {
                        self.wire = carrier::wire(hook.xz(), motion.as_vec2());
                    }
                }
                return false;
            }
            let t = (6. * self.gear - 1.) / 5.;
            let fold = std::f32::consts::FRAC_PI_2 * (1. - t * t * (3. - 2. * t));
            let nose = Vec3::new(0., -0.125, -4.81)
                + Quat::from_rotation_x(-fold) * Vec3::new(0., -2.159, -0.16);
            let main = Vec3::new(0., -0.237, 1.39)
                + Quat::from_rotation_x(fold) * Vec3::new(0., -1.935, 0.14);
            self.contact = [(nose, 0.161, 0.306), (main, 1.304, 0.418)]
                .into_iter()
                .find_map(|(axle, span, radius)| {
                    [-span, span].into_iter().find_map(|x| {
                        contact(self.pos + rotation * axle.with_x(x) - Vec3::Y * radius)
                    })
                });
        }
        self.contact.is_some()
    }
}

pub fn orientation(heading: f32, pitch: f32, bank: f32) -> Quat {
    Quat::from_rotation_y(-heading) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(-bank)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ground_alerts_follow_future_clearance_and_allow_landings() {
        use GroundAlert::*;
        let terrain = crate::terrain::Terrain::generate();
        let mut track = Track::default();
        let level = Vec3::NEG_Z * 100.;
        let dive = level - Vec3::Y * 20.;
        for (height, velocity, expected) in [
            (250., dive, Clear),
            (125., dive, Terrain),
            (60., dive, PullUp),
            (22., level, Terrain),
            (22., level + Vec3::Y * 10., Clear),
        ] {
            track.pos = Vec3::Y * height;
            assert_eq!(track.ground_alert(velocity, &terrain), expected);
        }
        track.gear = 1.;
        track.pos = Vec3::new(FIELD_X, 28., RUNWAY_END);
        assert_eq!(track.ground_alert(level - Vec3::Y * 4., &terrain), Clear);
        assert_eq!(track.ground_alert(dive, &terrain), PullUp);
        track.pos = Vec3::new(200., 33., 2600.);
        assert_eq!(track.ground_alert(level - Vec3::Y * 4., &terrain), Clear);
        track.gear = 0.;
        assert_eq!(track.ground_alert(level - Vec3::Y * 4., &terrain), PullUp);
        track.pos = Vec3::new(200., 18., 2900.);
        assert_eq!(track.ground_alert(level, &terrain), Terrain);
        track.pos.z = 2650.;
        assert_eq!(track.ground_alert(level, &terrain), PullUp);
    }

    #[test]
    fn channel_wrap_and_impacts() {
        let mut track = Track::default();
        let terrain = Terrain::generate();
        for _ in 0..10000 {
            assert!(!track.update(1. / 120., 0., 210., 243.84, Quat::IDENTITY, &terrain));
        }
        assert_eq!(track.pos, Vec3::new(0., 243.84, -1116.));
        assert!(!track.update(0., 0., 0., 5., Quat::IDENTITY, &terrain));
        assert!(track.update(0., 0., 0., 5., orientation(0., -0.8, 0.), &terrain));
        assert!(!track.update(0., 0., 0., 5., orientation(0., 0., 1.2), &terrain));
        assert_eq!(track.wing_contact, [false, true]);
        assert!(track.update(0., 0., 0., 2., Quat::IDENTITY, &terrain));
        assert!(Track::default().update(1., -2010., 2350., 100., Quat::IDENTITY, &terrain));
    }

    #[test]
    fn wheel_clearance_follows_gear_travel() {
        let mut track = Track::default();
        let terrain = Terrain::generate();
        for gear in [0., 0.5, 1.] {
            track.gear = gear;
            assert_eq!(
                track.update(0., 0., 0., 2.5, Quat::IDENTITY, &terrain),
                gear == 1.
            );
        }
        assert!(!track.update(0., 0., 0., 2.6, Quat::IDENTITY, &terrain));
        assert!(track.update(0., 0., 0., 2.6, orientation(0., 0.06, 0.), &terrain));
        let axle_z = 1.53 * 0.06_f32.cos() - 2.172 * 0.06_f32.sin();
        assert!(
            track
                .contact
                .unwrap()
                .abs_diff_eq(Vec3::new(-1.304, 0., axle_z), 1e-5)
        );
    }

    #[test]
    fn only_locked_wheels_absorb_a_normal_runway_touchdown() {
        let terrain = Terrain::generate();
        for (gear, sink, crash) in [(1., 4., false), (1., 8., true), (0.95, 3., true)] {
            let mut track = Track::at_airfield(false);
            track.gear = gear;
            track.update(0., 0., 90., 10.6, Quat::IDENTITY, &terrain);
            assert_eq!(
                track.update(0.01, 0., 90., 10.6 - sink * 0.01, Quat::IDENTITY, &terrain),
                crash
            );
        }
        let mut track = Track::at_airfield(false);
        assert!(track.update(0., 0., 70., 9.95, Quat::IDENTITY, &terrain));
    }

    #[test]
    fn attitude_axes() {
        use std::f32::consts::FRAC_PI_2 as right_angle;
        assert!((orientation(right_angle, 0., 0.) * Vec3::NEG_Z).abs_diff_eq(Vec3::X, 1e-6));
        assert!((orientation(0., right_angle, 0.) * Vec3::NEG_Z).abs_diff_eq(Vec3::Y, 1e-6));
        assert!((orientation(0., 0., right_angle) * Vec3::X).abs_diff_eq(Vec3::NEG_Y, 1e-6));
    }
}

use crate::{
    carrier,
    terrain::{CELL, Terrain},
    view::{Pose, View},
    world::{PERIOD, Track},
};
use std::collections::VecDeque;
use strata_engine::math::{Quat, Vec2, Vec3, Vec3Swizzles};

mod airshow;
mod combat;
mod damage;
mod decoy;
#[cfg(test)]
mod decoy_tests;
#[cfg(test)]
mod dogfight_tests;
mod effects;
mod fighter;
mod fleet;
#[cfg(test)]
mod fleet_tests;
mod gun;
#[cfg(test)]
mod photo_tests;
mod service;
mod threat;
pub use airshow::Airshow;
use combat::Combat;
pub use decoy::Kind;
pub use effects::{MAX_EFFECTS, STAGED, STAGED_EFFECTS, UNIFORMS, stage};
pub use fighter::BANDITS;
pub use fleet::{CUES as FLEET_CUES, Session};
use gun::Aircraft;
use service::parked;

pub const STATIONS: usize = 4;
const AIR: usize = carrier::FLEET.len();
const LOCK_TIME: f32 = 0.85;
const IGNITION: f32 = 0.18;
const BURNOUT: f32 = 7.5;
const TRAIL_LIFE: f32 = 2.6;
const TAIL: f32 = 1.91;
const IMPACT_HOLD: f32 = 3.6;
const SECTIONS: [Vec3; 4] = [
    Vec3::new(-15., 0., -12.),
    Vec3::new(-4., 0., -118.),
    Vec3::new(27., 21., 30.),
    Vec3::new(5., 0., 111.),
];

pub fn origin(track: &Track) -> Vec3 {
    Vec3::new(track.sector.x, 0., track.sector.y) * PERIOD
}

fn deck(ship: usize) -> Vec3 {
    let p = carrier::FLEET[ship].position() + carrier::alignment().rotate(-carrier::FIRST_WIRE);
    Vec3::new(p.x, carrier::DECK, p.y)
}

fn aim(site: usize, section: usize) -> Vec3 {
    deck(site) + carrier::rotate(SECTIONS[section])
}

fn surface(p: Vec3, terrain: &Terrain) -> f32 {
    let sector = (p.xz() / PERIOD).round();
    terrain.surface_in(p.xz() - sector * PERIOD, sector)
}

fn visible(p: Vec3, end: Vec3, terrain: &Terrain) -> bool {
    let steps = (p.distance(end) / CELL).ceil() as u32;
    (1..steps).all(|i| {
        let q = p.lerp(end, i as f32 / steps as f32);
        q.y > surface(q, terrain) || q.xz().distance(end.xz()) < 180.
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Strike {
    Ship(usize),
    Fighter(usize),
    Player,
    Water,
    Land,
    Air,
}

struct Puff {
    position: Vec3,
    time: f32,
}

struct Missile {
    target: usize,
    seeker: Option<Kind>,
    judged: u32,
    lure: Option<u32>,
    lateral_limit: f32,
    contact: Option<Aircraft>,
    /// The contact is a decoy, so the fuse cannot reach the player.
    decoyed: bool,
    section: usize,
    position: Vec3,
    previous: Vec3,
    rotation: Quat,
    velocity: Vec3,
    departure: Vec3,
    age: f32,
    trail: VecDeque<Puff>,
    impact: Option<(Strike, f32)>,
}

impl Missile {
    fn new(target: usize, p: Vec3, pose: Pose, station: Vec3, spin: Vec3) -> Self {
        let offset = pose.body * station;
        let position = p + offset;
        let side = station.x.signum();
        let departure = pose.velocity.normalize_or(pose.body * Vec3::NEG_Z)
            + pose.body * Vec3::X * (side * 0.135)
            + Vec3::Y * 0.071;
        Self {
            target,
            seeker: None,
            judged: 0,
            lure: None,
            lateral_limit: if target == AIR + BANDITS {
                5. * 9.81
            } else {
                f32::INFINITY
            },
            contact: None,
            decoyed: false,
            section: 0,
            position,
            previous: position,
            rotation: pose.body,
            velocity: pose.velocity
                + spin.cross(offset)
                + pose.body * Vec3::new(5. * side, -4., -18.),
            departure,
            age: 0.,
            trail: VecDeque::new(),
            impact: None,
        }
    }

    fn connected(&self) -> bool {
        matches!(self.impact, Some((Strike::Ship(_) | Strike::Fighter(_), _)))
    }

    fn destination(&self) -> Vec3 {
        if self.target < AIR {
            aim(self.target, self.section)
        } else {
            self.contact
                .map_or(self.position + self.velocity, |jet| jet.position)
        }
    }

    fn power(&self) -> f32 {
        if self.impact.is_some() || !(IGNITION..BURNOUT).contains(&self.age) {
            return 0.;
        }
        ((self.age - IGNITION) * 25.).min(1.)
            * ((BURNOUT - self.age) * 4.).min(1.)
            * (1. - 0.64 * ((self.age - 2.4) * 2.).clamp(0., 1.))
    }

    fn step(&mut self, dt: f32, wind: Vec3, terrain: &Terrain) -> Option<Strike> {
        self.age += dt;
        while self
            .trail
            .front()
            .is_some_and(|p| self.age - p.time > TRAIL_LIFE)
        {
            self.trail.pop_front();
        }
        self.previous = self.position;
        if let Some((_, age)) = &mut self.impact {
            *age += dt;
            return None;
        }
        let power = self.power();
        let air = self.velocity - wind;
        let density = (-self.position.y / 8500.).exp();
        let drag = air * (air.length() * density * 0.00021);
        let forward = self.rotation * Vec3::NEG_Z;
        self.velocity += (forward * (power * 244.) - drag - Vec3::Y * 9.81) * dt;
        if self.age >= IGNITION {
            let delta = self.destination() - self.position;
            let distance = delta.length();
            let direction = self.velocity.normalize_or(forward);
            let desired = if self.target < AIR {
                let arc = ((0.97 - self.age) / 0.44).clamp(0., 1.)
                    * ((distance - 300.) / 600.).clamp(0., 1.);
                let loft = ((distance - 420.) * 0.041).clamp(0., 115.) - 0.2;
                (delta + Vec3::Y * loft)
                    .normalize_or(forward)
                    .lerp(self.departure, arc)
            } else if let Some(jet) = self.contact {
                let speed = self.velocity.length().max(150.);
                let mut lead = delta;
                for _ in 0..3 {
                    let t = (lead.length() / speed).min(2.8);
                    lead = delta + jet.pose.velocity * (t / (1. + power * 95. * t / speed));
                }
                lead
            } else {
                direction
            };
            let turn = Quat::from_rotation_arc(direction, desired.normalize_or(forward));
            let limit = dt * (1.45 - 0.7 * (self.velocity.length() / 850.).min(1.));
            let limit = limit.min(dt * self.lateral_limit / self.velocity.length().max(1.));
            let steer = turn.to_scaled_axis().clamp_length_max(limit);
            self.velocity = Quat::from_scaled_axis(steer) * self.velocity;
            self.rotation = (Quat::from_rotation_arc(forward, self.velocity.normalize())
                * self.rotation)
                .normalize();
        }
        let motion = self.velocity * dt;
        let nose = self.rotation * Vec3::NEG_Z * TAIL;
        let steps = (motion.length() * 2.).ceil().max(1.) as u32;
        for i in 1..=steps {
            let p = self.previous + nose + motion * (i as f32 / steps as f32);
            let h = surface(p, terrain);
            if p.y <= h {
                self.position = p.with_y(h);
                let sector = (p.xz() / PERIOD).round();
                let local = p.xz() - sector * PERIOD;
                let hit = if h == 0. {
                    Strike::Water
                } else if let Some(ship) = carrier::ship_at(local, sector, terrain.hostiles) {
                    Strike::Ship(ship)
                } else {
                    Strike::Land
                };
                self.impact = Some((hit, 0.));
                return Some(hit);
            }
        }
        self.position += motion;
        if let Some(jet) = self.contact
            && self.age > 0.32
            && gun::nearest(
                self.previous + nose - jet.position + jet.pose.velocity * dt,
                self.position + nose - jet.position,
            )
            .length_squared()
                < 14. * 14.
        {
            let hit = if self.decoyed {
                Strike::Air
            } else if self.target == AIR + BANDITS {
                Strike::Player
            } else {
                Strike::Fighter(self.target - AIR)
            };
            self.impact = Some((hit, 0.));
            return Some(hit);
        }
        if self.age > 17. {
            self.impact = Some((Strike::Air, 0.));
            return Some(Strike::Air);
        }
        if power > 0. && self.trail.back().is_none_or(|p| self.age - p.time >= 0.016) {
            self.trail.push_back(Puff {
                position: self.position - nose * (2. + power * 1.25),
                time: self.age,
            });
        }
        None
    }
}

#[derive(Default)]
pub struct Weapons {
    station: usize,
    threat: threat::Threat,
    countermeasures: decoy::Countermeasures,
    /// Seconds left to report a missile drawn away.
    decoyed: f32,
    service: service::Service,
    launched: usize,
    /// Impacts and hits of missiles already cleared from `shots`.
    cleared: [usize; 2],
    pub armed: bool,
    pub combat: Combat,
    seeking: bool,
    target: Option<usize>,
    section: usize,
    progress: f32,
    cooldown: f32,
    shots: Vec<Missile>,
}

impl Weapons {
    pub fn loadout(&mut self, armed: bool) {
        self.armed = armed;
        self.combat.trigger = false;
        self.seeking = false;
        self.target = None;
        self.progress = 0.;
    }

    pub fn hostile_models(&self, data: &mut [f32], origin: Vec3, fraction: f32) -> u32 {
        self.threat.models(&self.combat, data, origin, fraction)
    }

    pub fn threat_cues(&self) -> [f32; 4] {
        self.threat.cues(&self.combat)
    }

    pub fn next_station(&self) -> usize {
        let missing = self.combat.damage.missing();
        (self.station..STATIONS)
            .find(|i| !missing[i % 2])
            .unwrap_or(STATIONS)
    }

    pub fn mounted(&self) -> Option<usize> {
        self.armed.then_some(STATIONS - self.next_station())
    }

    /// Missiles launched since the flight began, across every rearm.
    pub fn fired(&self) -> usize {
        self.launched
    }

    /// Missiles still flying or burning, at most one per station.
    pub fn tracked(&self) -> usize {
        self.shots.len()
    }

    /// Drops a short burst of flares or chaff. Needs an airborne jet.
    pub fn release(&mut self, kind: Kind, track: &Track, terrain: &Terrain) -> bool {
        let p = track.pos + origin(track);
        track.contact.is_none()
            && p.y > surface(p, terrain) + 4.
            && self.countermeasures.release(kind)
    }

    pub fn toggle_lock(&mut self) {
        if !self.armed || self.next_station() == STATIONS {
            return;
        }
        self.seeking = !self.seeking;
        self.target = None;
        self.progress = 0.;
    }

    pub fn next_section(&mut self) {
        if self.target.is_some_and(|id| id < AIR) {
            self.section = (self.section + 1) % SECTIONS.len();
        }
    }

    pub fn launch(
        &mut self,
        track: &Track,
        pose: Pose,
        spin: Vec3,
        stations: &[Vec3; STATIONS],
    ) -> bool {
        let Some(site) = self.target else {
            return false;
        };
        if self.progress < 1.
            || self.cooldown > 0.
            || !self.armed
            || self.next_station() == STATIONS
            || track.contact.is_some()
        {
            return false;
        }
        let mut shot = Missile::new(
            site,
            origin(track) + track.pos,
            pose,
            stations[self.next_station()],
            spin,
        );
        shot.section = self.section;
        if site >= AIR {
            let Some(bot) = self
                .combat
                .fighters
                .get(site - AIR)
                .filter(|b| b.health > 0.)
            else {
                return false;
            };
            shot.contact = Some(bot.jet);
        }
        self.station = self.next_station() + 1;
        // A rearmed jet can outlive the effects of its first four missiles.
        if self.shots.len() == STATIONS {
            let old = self.shots.remove(0);
            self.cleared[0] += 1;
            self.cleared[1] += usize::from(old.connected());
        }
        self.shots.push(shot);
        self.launched += 1;
        self.next_section();
        self.cooldown = 0.65;
        if self.next_station() == STATIONS {
            self.loadout(true);
        }
        true
    }

    pub fn acquire(&mut self, dt: f32, track: &Track, pose: Pose, terrain: &Terrain) {
        self.cooldown = (self.cooldown - dt).max(0.);
        if !self.seeking {
            return;
        }
        let p = track.pos + origin(track);
        let nose = pose.body * Vec3::NEG_Z;
        let mut next = None;
        let sight = self.combat.sight.unwrap_or(nose);
        let mut best = -1.;
        if p.y > surface(p, terrain) + 4. && track.contact.is_none() {
            for site in 0..AIR + self.combat.fighters.len() {
                if site < AIR && !self.combat.fleet.lockable(site) {
                    continue;
                }
                let position = if site < AIR {
                    deck(site)
                } else {
                    let bot = &self.combat.fighters[site - AIR];
                    // A jet on the catapult is hidden by its ship.
                    if bot.health <= 0. || bot.launch.is_some() {
                        continue;
                    }
                    bot.jet.position
                };
                let delta = position - p;
                let distance = delta.length();
                let tracking = self.target == Some(site);
                let cone = if tracking { 0.85 } else { 0.92 };
                let near = if site < AIR { 330. } else { 210. };
                if !(near..6500.).contains(&distance) || nose.dot(delta) < cone * distance {
                    continue;
                }
                let alignment = sight.dot(delta) / distance;
                let score = alignment + if tracking { 0.004 } else { 0. };
                if score > best
                    && alignment >= cone
                    && if site < AIR {
                        visible(p, position, terrain)
                    } else {
                        combat::clear_sky(p, position, terrain)
                    }
                {
                    next = Some(site);
                    best = score;
                }
            }
        }
        if next != self.target {
            self.target = next;
            self.progress = 0.;
        }
        if next.is_some() {
            self.progress = (self.progress + dt / LOCK_TIME).min(1.);
        }
    }

    pub fn step(
        &mut self,
        dt: f32,
        track: &Track,
        pose: Pose,
        wind: Vec3,
        terrain: &Terrain,
        splash: impl FnMut(Vec2, Vec3),
    ) {
        let span = 5. * PERIOD;
        let movement = track.pos + origin(track) - self.combat.player.position;
        let shift = (movement.with_y(0.) / span).round() * span;
        if shift != Vec3::ZERO {
            for bot in &mut self.combat.fighters {
                bot.jet.position += shift;
            }
            for round in &mut self.combat.rounds {
                round.position += shift;
            }
            for plume in &mut self.combat.plumes {
                plume.position += shift;
            }
            for trace in &mut self.combat.traces {
                trace.position += shift;
            }
            for decoy in &mut self.countermeasures.decoys {
                decoy.position += shift;
            }
            for shot in self.shots.iter_mut().chain(self.threat.missile.iter_mut()) {
                shot.position += shift;
                for puff in &mut shot.trail {
                    puff.position += shift;
                }
            }
        }
        self.combat.fleet.busy = Default::default();
        for shot in &self.shots {
            if shot.target >= AIR && shot.impact.is_none() {
                self.combat.fleet.busy[shot.target - AIR] = true;
            }
        }
        self.combat.step(dt, track, pose, terrain, wind);
        if self
            .target
            .is_some_and(|id| id >= AIR + self.combat.fighters.len())
        {
            self.target = None;
            self.progress = 0.;
        }
        self.countermeasures
            .step(dt, self.combat.player, wind, terrain);
        self.decoyed = (self.decoyed - dt).max(0.);
        if self.threat.step(
            &mut self.combat,
            &self.countermeasures,
            track,
            terrain,
            wind,
            dt,
        ) {
            self.decoyed = 1.6;
        }
        self.service.parked = parked(track, pose, terrain);
        self.service(dt);
        self.advance(dt, wind, terrain, splash);
        self.acquire(dt, track, pose, terrain);
    }

    pub fn advance(
        &mut self,
        dt: f32,
        wind: Vec3,
        terrain: &Terrain,
        mut splash: impl FnMut(Vec2, Vec3),
    ) {
        for shot in &mut self.shots {
            if shot.target >= AIR && shot.impact.is_none() {
                let bot = &self.combat.fighters[shot.target - AIR];
                if let (Some(kind), Some(kit)) = (shot.seeker, &bot.countermeasures) {
                    shot.track_decoys(
                        kind,
                        kit,
                        bot.jet,
                        bot.health > 0.,
                        f32::from(bot.throttle_cut <= 0.),
                        self.combat.time,
                        terrain,
                    );
                } else {
                    shot.contact = (bot.health > 0.).then_some(bot.jet);
                }
            }
            match shot.step(dt, wind, terrain) {
                Some(Strike::Water) => splash(shot.position.xz(), shot.velocity),
                Some(Strike::Fighter(id)) => self.combat.strike(id),
                Some(Strike::Ship(ship)) => self.combat.fleet.strike(ship),
                _ => {}
            }
        }
    }

    fn followed(&self) -> Option<&Missile> {
        self.shots
            .last()
            .filter(|s| s.impact.is_none_or(|(_, t)| t < IMPACT_HOLD))
    }

    pub fn follow(&self, view: &mut View, origin: Vec3, fraction: f32, terrain: &Terrain) {
        let Some(shot) = self.followed() else {
            return self.combat.watch(view, origin, fraction);
        };
        let p = shot.previous.lerp(shot.position, fraction);
        let forward = shot.velocity.normalize();
        let side = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let distance = if shot.impact.is_some() {
            0.
        } else {
            p.distance(shot.destination())
        };
        let mut group = Vec3::ZERO;
        let mut count = 0.;
        for other in &self.shots {
            if other.target == shot.target {
                group += other.destination();
                count += 1.;
            }
        }
        let balance = group / count - shot.destination();
        let spread = (balance.length() / 95.).min(1.);
        let pull = (1. - distance / (440. + spread * 510.))
            .clamp(0., 1.)
            .powi(2);
        let t = shot.impact.map_or(0., |(_, t)| t);
        let mut eye = p - forward * (9.3 + 83. * pull + t * 2.)
            + side * (5.2 - (38. + spread * 101.) * pull - t * 6.)
            + Vec3::Y * (2.5 + (33. + spread * 41.) * pull + 3. * t);
        eye.y = eye.y.max(surface(eye, terrain) + 2.);
        view.eye = eye - origin;
        let jolt = (t - 0.065).max(0.);
        let shake = (side * (jolt * 43.).sin() + Vec3::Y * (jolt * 62.).sin()) * (-jolt * 6.).exp();
        let focus = p
            + forward * (2.6 * (1. - pull))
            + Vec3::Y * (13. * pull + 1.5 * t)
            + balance * pull * (0.53 + 0.47 * (1. - (-t * 1.6).exp()));
        let close = (focus + shake - eye).normalize();
        let ahead = (focus + forward * distance - eye).normalize();
        view.look = close.lerp(ahead, (pull.sqrt() * 1.3).min(0.53)).normalize();
        view.right = view.look.cross(Vec3::Y).normalize_or(side);
        view.up = view.right.cross(view.look);
        view.tan = 0.35 + (0.09 + 0.13 * spread) * pull;
    }

    #[cfg(test)]
    pub fn cues(&self, view: &View, aspect: f32, origin: Vec3) -> [f32; 22] {
        self.signals(view, aspect, origin).0
    }

    pub fn signals(
        &self,
        view: &View,
        aspect: f32,
        origin: Vec3,
    ) -> ([f32; 22], [Option<Vec3>; 3]) {
        let mut sounds = [None; 3];
        let target = self.target.map(|i| {
            let position = if i < AIR {
                aim(i, self.section)
            } else {
                self.combat.fighters[i - AIR].jet.position
            };
            position - origin
        });
        let marker = target.map_or(Vec2::splat(-2.), |p| view.project(p - view.eye, aspect));
        let [mut impacts, mut hits] = self.cleared;
        let mut last = 0.;
        let mut age = f32::MAX;
        let mut distance = 0.;
        let mut pan = 0.;
        let mut motor = 0.;
        let mut motor_pan = 0.;
        let mut fire = 0.;
        let mut fire_pan = 0.;
        for shot in &self.shots {
            let delta = shot.position - origin - view.eye;
            if let Some((kind, t)) = shot.impact {
                hits += usize::from(shot.connected());
                impacts += 1;
                if matches!(kind, Strike::Ship(_) | Strike::Land) {
                    let gain = effects::burning(t) / (1. + delta.length_squared() / 32400.);
                    if gain > fire {
                        fire = gain;
                        sounds[1] = Some(shot.position + Vec3::Y);
                        fire_pan = delta.normalize_or_zero().dot(view.right);
                    }
                }
                if t < age {
                    age = t;
                    sounds[2] = (t < IMPACT_HOLD).then_some(shot.position + Vec3::Y);
                    last = match kind {
                        Strike::Ship(site) => site as f32 + 1.,
                        Strike::Fighter(id) => (AIR + id + 1) as f32,
                        _ => -1.,
                    };
                    distance = delta.length();
                    pan = delta.normalize_or_zero().dot(view.right);
                }
            } else {
                let gain = shot.power().sqrt() / (1. + delta.length_squared() / 14400.);
                if gain > motor {
                    motor = gain;
                    sounds[0] = Some(shot.position);
                    motor_pan = delta.normalize_or_zero().dot(view.right);
                }
            }
        }
        let focus = self.followed();
        (
            [
                self.launched as f32,
                f32::from(self.seeking),
                self.target.map_or(-1., |i| i as f32),
                self.progress,
                self.cooldown,
                marker.x,
                marker.y,
                target.map_or(0., |p| p.distance(view.position)),
                impacts as f32,
                hits as f32,
                if age < IMPACT_HOLD { last } else { 0. },
                distance,
                pan,
                f32::from(focus.is_some() || self.combat.launching().is_some()),
                focus.map_or(0., |s| s.position.distance(s.destination())),
                focus
                    .filter(|s| s.impact.is_none())
                    .map_or(0., |s| s.velocity.length()),
                motor,
                motor_pan,
                fire,
                fire_pan,
                self.section as f32,
                focus.map_or(-1., |s| {
                    if s.target < AIR {
                        s.section as f32
                    } else {
                        (SECTIONS.len() + s.target - AIR) as f32
                    }
                }),
            ],
            sounds,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{view::Rig, world::orientation};
    use std::sync::LazyLock;

    const DT: f32 = 1. / 120.;
    static MAP: LazyLock<Terrain> = LazyLock::new(Terrain::generate);
    const MOUNTS: [Vec3; STATIONS] = [
        Vec3::new(-4.98, -0.67, 1.945),
        Vec3::new(4.98, -0.67, 1.945),
        Vec3::new(-3.68, -0.76, 1.035),
        Vec3::new(3.68, -0.76, 1.035),
    ];

    fn coast() -> (Weapons, Track, Pose) {
        let mut w = Weapons::default();
        w.loadout(true);
        w.toggle_lock();
        let mut track = Track::default();
        track.pos = Vec3::Y * 244.;
        let mut rig = Rig::default();
        rig.advance(
            0.,
            Pose {
                velocity: Vec3::new(9., 0., -210.),
                ..Pose::default()
            },
        );
        (w, track, rig.pose())
    }

    #[test]
    fn lock_requires_unobstructed_sustained_aim_and_a_loaded_airborne_jet() {
        let (mut w, mut track, pose) = coast();
        let start = track.pos;
        track.pos = Vec3::Y * 2.6;
        w.acquire(1., &track, pose, &MAP);
        assert_eq!(w.target, None);
        track.pos = start;
        w.acquire(LOCK_TIME * 0.5, &track, pose, &MAP);
        assert_eq!(w.target, Some(1));
        assert!(!w.launch(&track, pose, Vec3::ZERO, &MOUNTS));
        w.acquire(
            DT,
            &track,
            Pose {
                body: Quat::from_rotation_y(1.3),
                ..pose
            },
            &MAP,
        );
        assert_eq!(w.progress, 0.);
        track.sector = Vec2::X;
        w.acquire(1., &track, pose, &MAP);
        assert_eq!(w.target, None);
        track.sector = Vec2::ZERO;
        track.pos = Vec3::new(-3200., 4., -2400.);
        assert!(!visible(track.pos, deck(1), &MAP));
        track.pos = start;
        w.acquire(1., &track, pose, &MAP);
        assert_eq!(w.progress, 1.);
        w.loadout(false);
        w.toggle_lock();
        w.acquire(1., &track, pose, &MAP);
        assert_eq!(w.mounted(), None);
        assert!(!w.launch(&track, pose, Vec3::ZERO, &MOUNTS));
    }

    #[test]
    fn salvo_drops_from_alternating_rails_and_keeps_homing_after_unlock() {
        let (mut w, track, pose) = coast();
        let wind = Vec3::new(9., 0., 4.);
        for (i, mount) in MOUNTS.iter().enumerate() {
            w.acquire(1., &track, pose, &MAP);
            assert!(w.launch(&track, pose, Vec3::ZERO, &MOUNTS));
            assert_eq!(w.shots[i].position, track.pos + mount);
            assert!(!w.launch(&track, pose, Vec3::ZERO, &MOUNTS));
            assert_eq!(w.mounted(), Some(STATIONS - i - 1));
            for _ in 0..82 {
                w.advance(DT, wind, &MAP, |_, _| panic!());
            }
        }
        assert!(!w.seeking);
        assert_eq!(w.fired(), 4);
        w.loadout(false);
        w.loadout(true);
        assert_eq!(w.mounted(), Some(0));
        let mut rig = Rig::default();
        rig.advance(0., pose);
        let mut view = rig.view(track.pos, 1.6, 0, 1.);
        let mut particles = Vec::new();
        let mut data = [0.; UNIFORMS];
        assert_eq!(w.uniforms(&mut data, Vec3::ZERO, 0.5), 4);
        for _ in 0..1000 {
            w.advance(DT, wind, &MAP, |_, _| panic!());
            w.follow(&mut view, Vec3::ZERO, 0.5, &MAP);
            assert!(view.look.is_normalized());
            particles.clear();
            w.particles(&view, Vec3::ZERO, 0.5, wind, &mut particles);
            assert!(particles.len() <= MAX_EFFECTS);
            assert!(particles.iter().flatten().all(|v| v.is_finite()));
        }
        assert_eq!(w.uniforms(&mut data, Vec3::ZERO, 0.5), 0);
        assert_eq!(w.cues(&view, 1.6, Vec3::ZERO)[9], 4.);
        for shot in &w.shots {
            assert_eq!(shot.impact.unwrap().0, Strike::Ship(1));
            assert_eq!(carrier::height(shot.position.xz()), Some(shot.position.y));
        }
        for _ in 0..2000 {
            w.advance(DT, wind, &MAP, |_, _| panic!());
        }
        particles.clear();
        w.particles(&view, Vec3::ZERO, 1., wind, &mut particles);
        assert!(particles.is_empty());
    }

    #[test]
    fn both_finals_and_banked_cross_channel_shots_reach_the_designated_ship() {
        for (site, range, offset, pitch) in [
            (0, 1105., 0., 0.08),
            (1, 1105., 0., 0.08),
            (1, 3050., -620., 0.12),
        ] {
            let (mut w, mut track, mut pose) = coast();
            let p = carrier::SITES[site] + Vec2::new(offset, range);
            track.pos = Vec3::new(p.x, 75., p.y);
            pose.body = orientation(0., pitch, 0.45);
            pose.velocity = Vec3::new(0., -4., -90.);
            w.acquire(1., &track, pose, &MAP);
            assert_eq!(w.target, Some(site));
            assert!(w.launch(&track, pose, Vec3::ZERO, &MOUNTS));
            w.toggle_lock();
            for _ in 0..1200 {
                w.advance(DT, Vec3::X * 14., &MAP, |_, _| panic!());
            }
            assert_eq!(w.shots[0].impact.unwrap().0, Strike::Ship(site));
        }
    }

    #[test]
    fn release_boost_and_coast_use_inherited_velocity_gravity_wind_and_drag() {
        let (_, track, pose) = coast();
        let mut s = Missile::new(1, track.pos, pose, MOUNTS[0], Vec3::ZERO);
        let initial = s.velocity;
        for _ in 0..15 {
            s.step(DT, Vec3::X * 35., &MAP);
        }
        assert!(s.velocity.y < initial.y && s.velocity.x > initial.x);
        assert!(s.trail.is_empty() && s.power() == 0.);
        for _ in 0..120 {
            s.step(DT, Vec3::ZERO, &MAP);
        }
        assert!(s.velocity.length() > initial.length() + 100. && !s.trail.is_empty());
        let speed = s.velocity.length();
        s.age = BURNOUT;
        s.step(DT, Vec3::ZERO, &MAP);
        assert!(s.velocity.length() < speed && s.power() == 0.);
    }

    #[test]
    fn each_release_keeps_its_own_deck_section_on_both_carriers() {
        for (site, &position) in carrier::SITES.iter().enumerate() {
            let (mut w, mut track, pose) = coast();
            let p = position + Vec2::Y * carrier::FINAL;
            track.pos = Vec3::new(p.x, 75., p.y);
            w.acquire(1., &track, pose, &MAP);
            w.next_section();
            for i in 0..4 {
                let section = (i + 1) % SECTIONS.len();
                assert_eq!(w.section, section);
                assert!(w.launch(&track, pose, Vec3::ZERO, &MOUNTS));
                assert_eq!(w.shots[i].destination(), aim(site, section));
                for _ in 0..84 {
                    w.acquire(DT, &track, pose, &MAP);
                    w.advance(DT, Vec3::ZERO, &MAP, |_, _| panic!());
                }
            }
            for _ in 0..600 {
                w.advance(DT, Vec3::ZERO, &MAP, |_, _| panic!());
            }
            for (i, shot) in w.shots.iter().enumerate() {
                assert_eq!(shot.impact.unwrap().0, Strike::Ship(site));
                assert!(shot.position.distance(aim(site, (i + 1) % SECTIONS.len())) < 25.);
                assert!(
                    w.shots[..i]
                        .iter()
                        .all(|other| other.position.distance(shot.position) > 40.)
                );
            }
        }
    }

    #[test]
    fn connected_fires_share_one_volume_until_their_smoke_clears() {
        let (mut w, track, pose) = coast();
        for x in [0., 80., 40., 212.] {
            let mut shot = Missile::new(1, track.pos, pose, Vec3::ZERO, Vec3::ZERO);
            shot.position = deck(1) + Vec3::X * x;
            shot.impact = Some((Strike::Ship(1), 2.));
            w.shots.push(shot);
        }
        let mut groups = [0.; 8];
        assert_eq!(w.fire_groups(&mut groups, Vec2::X, Vec3::X), 2);
        assert_eq!(&groups[..6], &[8., 7., 0., 0., 1., 0.]);
        w.shots[2].impact = Some((Strike::Ship(1), 17.));
        w.shots[3].impact = Some((Strike::Water, 2.));
        assert_eq!(w.fire_groups(&mut groups, Vec2::ZERO, Vec3::X), 2);
        assert_eq!(&groups[..4], &[2., 1., 0., 0.]);
        w.shots[0].impact = Some((Strike::Air, 1.));
        w.shots[1].impact = Some((Strike::Land, 12.));
        assert_eq!(w.fire_groups(&mut groups, Vec2::ZERO, Vec3::X), 1);
        assert_eq!(groups[0], 2.);
        assert_eq!(effects::burning(12.), 0.);
    }

    #[test]
    fn fast_misses_hit_the_first_surface_and_splash_once() {
        let (mut w, mut track, pose) = coast();
        for x in [0., crate::terrain::FIELD_X] {
            track.pos = Vec3::new(x, 11., 0.);
            let mut shot = Missile::new(1, track.pos, pose, Vec3::ZERO, Vec3::ZERO);
            shot.velocity = Vec3::NEG_Y * 800.;
            w.shots.push(shot);
        }
        let mut splashes = 0;
        for _ in 0..120 {
            w.advance(DT, Vec3::ZERO, &MAP, |_, _| splashes += 1);
        }
        assert_eq!(splashes, 1);
        assert_eq!(w.shots[0].impact.unwrap().0, Strike::Water);
        assert_eq!(w.shots[1].impact.unwrap().0, Strike::Land);
    }
}

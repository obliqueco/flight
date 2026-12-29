use super::{
    Kind, Strike,
    decoy::Countermeasures,
    gun::{Aircraft, Gun, Round, nearest},
    surface,
};
use crate::{
    carrier::{self, Ship},
    terrain::Terrain,
    view::Pose,
    world::{PERIOD, orientation},
};
use strata_engine::math::Vec3;

pub const BANDITS: usize = 3;

#[derive(Clone, Copy)]
pub(super) enum Display {
    Fan,
    Roll,
    Fast,
    Climb,
}

// Catapult launch: run-up on the holdback, shuttle stroke, then the climb.
const RUN_UP: f32 = 2.4;
const STROKE: f32 = 120.;
const SHUTTLE_PULL: f32 = 35.3;
const CLIMB_PULL: f32 = 16.;
const CLIMB_PITCH: f32 = 0.2;
const GEAR_SECONDS: f32 = 3.;
const WHEEL_HEIGHT: f32 = 2.6;
const CLIMB_OUT: f32 = 130.;

#[derive(Default)]
pub(super) struct Launch {
    pub cleared: bool,
    pub time: f32,
    pub travel: f32,
}

impl Launch {
    pub fn rolling(&self) -> bool {
        self.time > RUN_UP && self.travel < STROKE
    }
}

pub(super) struct Fighter {
    /// Hostile carrier that launched this jet, if any.
    pub home: Option<usize>,
    pub launch: Option<Launch>,
    /// Station to hold after breaking off, in place of the intruder.
    pub recall: Option<Aircraft>,
    pub gear: f32,
    pub jet: Aircraft,
    pub previous: Aircraft,
    pub health: f32,
    pub gun: Gun,
    pub impact: Option<(Strike, f32)>,
    heading: f32,
    pitch: f32,
    bank: f32,
    roll_rate: f32,
    break_time: f32,
    evade: f32,
    burst: f32,
    cooldown: f32,
    side: f32,
    id: usize,
    low_pass: bool,
    showcase: bool,
    initiative: f32,
    lock: f32,
    defensive_climb: f32,
    blocked: f32,
    pub countermeasures: Option<Countermeasures>,
    pub throttle_cut: f32,
    release_wait: f32,
    pressure: f32,
    reversal: f32,
    extend_first: bool,
    pub display: Option<Display>,
}

pub(super) struct Engagement<'a> {
    pub dt: f32,
    pub time: f32,
    pub player: Aircraft,
    pub threats: &'a [Aircraft],
    pub terrain: &'a Terrain,
    pub wind: Vec3,
    pub attack: bool,
}

fn heading(v: Vec3) -> f32 {
    v.x.atan2(-v.z)
}

fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

impl Fighter {
    pub fn spawn(id: usize, player: Aircraft, terrain: &Terrain) -> Self {
        let (offset, turn, speed) = [
            (Vec3::new(-6., 4., -520.), 0.05, 176.),
            (Vec3::new(-790., 170., -1880.), 1.62, 219.),
            (Vec3::new(1320., -140., -2730.), -1.96, 228.),
        ][id];
        let course = heading(player.nose());
        let heading = course + turn;
        let mut position = player.position + orientation(course, 0., 0.) * offset;
        position.y = position.y.max(surface(position, terrain) + 360.);
        Self::airborne(id, position, heading, speed, false)
    }

    pub fn airborne(id: usize, position: Vec3, heading: f32, speed: f32, low_pass: bool) -> Self {
        let body = orientation(heading, 0., 0.);
        let jet = Aircraft {
            position,
            pose: Pose {
                body,
                velocity: body * Vec3::NEG_Z * speed,
                airspeed: speed,
            },
        };
        Self {
            home: None,
            launch: None,
            recall: None,
            gear: 0.,
            jet,
            previous: jet,
            health: 100.,
            gun: Gun::default(),
            impact: None,
            heading,
            pitch: 0.,
            bank: 0.,
            roll_rate: 0.,
            break_time: [3.6, 1.2, 2.8][id],
            evade: 0.,
            burst: 0.,
            cooldown: 0.,
            side: if id == 1 { -1. } else { 1. },
            id,
            low_pass,
            showcase: false,
            initiative: 0.5,
            lock: 0.,
            defensive_climb: 0.,
            blocked: 0.,
            countermeasures: None,
            throttle_cut: 0.,
            release_wait: 0.,
            pressure: 0.,
            reversal: 0.,
            extend_first: false,
            display: None,
        }
    }

    pub fn showcase(&mut self, pursuing: bool, outward: Vec3) {
        self.showcase = true;
        if self.low_pass {
            self.side = (self.jet.pose.body * Vec3::X).dot(outward).signum();
        }
        self.break_time = if pursuing { 0.45 } else { 0.95 };
    }

    pub fn pilot(&mut self, initiative: f32, reaction: f32, side: f32, extend_first: bool) {
        self.showcase = true;
        self.countermeasures = Some(Countermeasures::default());
        self.initiative = initiative;
        self.extend_first = extend_first;
        self.break_time = reaction;
        self.side = side;
    }

    pub fn defend(&mut self, missile: Vec3, velocity: Vec3, kind: Kind, age: f32) {
        let delta = missile - self.jet.position;
        let range = delta.length();
        let closing = (self.jet.pose.velocity - velocity).dot(delta.normalize_or_zero());
        if self.health <= 0. || age < 0.18 + 0.3 * self.break_time || closing < -10. {
            return;
        }
        let arrival =
            2. * range / (closing.max(0.) + (closing.max(0.).powi(2) + 2. * 140. * range).sqrt());
        if arrival > 3.8 {
            return;
        }
        if self.defensive_climb == 0. {
            self.side = -delta.dot(self.jet.pose.body * Vec3::X).signum();
            self.defensive_climb = if delta.y > 0. && self.jet.position.y > 340. {
                -0.32
            } else {
                0.45
            };
        }
        self.evade = self.evade.max(1.8);
        self.lock = 0.;
        if kind == Kind::Flare {
            self.throttle_cut = 1.6;
        }
        let across = self.jet.nose().dot(delta.normalize_or_zero()).abs() < 0.64;
        let window = match kind {
            Kind::Chaff if across => 1.55,
            Kind::Chaff => 1.08,
            Kind::Flare => 1.38,
        };
        if arrival <= window
            && self.release_wait <= 0.
            && range > super::decoy::TOO_LATE
            && let Some(kit) = &mut self.countermeasures
            && kit.release(kind)
        {
            self.release_wait = 0.94 + self.initiative * 0.38;
        }
    }

    pub fn missile_lock(&mut self, target: Aircraft, dt: f32, terrain: &Terrain) -> bool {
        let delta = target.position - self.jet.position;
        let distance = delta.length();
        let line = delta.normalize_or_zero();
        let closing = (self.jet.pose.velocity - target.pose.velocity).dot(line);
        let aligned = self.jet.nose().dot(line) > 0.94 - self.initiative * 0.11;
        let equipped = self.countermeasures.is_some();
        let safe = if equipped {
            distance - closing.max(0.) * 1.4 > 440.
        } else {
            distance - closing.max(0.) * 0.55 > 170.
        };
        if self.evade > 0.
            || !safe
            || !aligned
            || distance > 1950.
            || !super::combat::clear_sky(self.jet.position, target.position, terrain)
        {
            self.lock = (self.lock - dt * 2.).max(0.);
            return false;
        }
        let prefer_gun = self.gun.fired == 0 && (equipped || distance < 550.);
        self.lock += dt * if prefer_gun { 0.32 } else { 1. };
        let dwell = if equipped {
            2.65 - self.initiative * 0.95
        } else {
            1.65 - self.initiative * 1.1
        };
        self.lock >= dwell && self.burst <= 0.
    }

    pub fn fire_origin(&self) -> Vec3 {
        Vec3::new(if self.id.is_multiple_of(2) { 1. } else { -1. }, 0.25, 5.8)
    }

    pub fn position(&self, fraction: f32) -> Vec3 {
        self.previous.position.lerp(self.jet.position, fraction)
    }

    pub fn on_catapult(id: usize, home: usize, ship: &Ship) -> Self {
        let p = carrier::start(ship.site == 1, false) + ship.sector * PERIOD;
        let jet = Aircraft {
            position: Vec3::new(p.x, carrier::DECK + WHEEL_HEIGHT, p.y),
            pose: Pose {
                body: orientation(0., 0., 0.),
                velocity: Vec3::ZERO,
                airspeed: 0.,
            },
        };
        Self {
            home: Some(home),
            launch: Some(Launch::default()),
            recall: None,
            gear: 1.,
            jet,
            previous: jet,
            health: 100.,
            gun: Gun::default(),
            impact: None,
            heading: 0.,
            pitch: 0.,
            bank: 0.,
            roll_rate: 0.,
            break_time: 0.,
            evade: 0.,
            burst: 0.,
            cooldown: 0.,
            side: if id == 1 { -1. } else { 1. },
            id,
            low_pass: false,
            showcase: false,
            initiative: 0.5,
            lock: 0.,
            defensive_climb: 0.,
            blocked: 0.,
            countermeasures: None,
            throttle_cut: 0.,
            release_wait: 0.,
            pressure: 0.,
            reversal: 0.,
            extend_first: false,
            display: None,
        }
    }

    fn catapult(&mut self, dt: f32) {
        let Some(launch) = &mut self.launch else {
            return;
        };
        if launch.cleared {
            launch.time += dt;
        }
        if launch.time <= RUN_UP {
            return;
        }
        let rolling = launch.rolling();
        let speed = self.jet.pose.airspeed + dt * if rolling { SHUTTLE_PULL } else { CLIMB_PULL };
        launch.travel += speed * dt;
        if !rolling {
            self.pitch += (CLIMB_PITCH - self.pitch) * 1.6 * dt;
            self.gear = (self.gear - dt / GEAR_SECONDS).max(0.);
        }
        let body = orientation(self.heading, self.pitch, 0.);
        self.jet.pose = Pose {
            body,
            velocity: body * Vec3::NEG_Z * speed,
            airspeed: speed,
        };
        self.jet.position += self.jet.pose.velocity * dt;
        if self.jet.position.y > carrier::DECK + CLIMB_OUT && self.gear == 0. {
            self.launch = None;
        }
    }

    pub fn damage(&mut self, amount: f32) -> bool {
        if self.health <= 0. {
            return false;
        }
        self.health = (self.health - amount).max(0.);
        self.evade = 1.7;
        self.health == 0.
    }

    fn clearance(&self, turn: f32, terrain: &Terrain) -> f32 {
        let mut pitch: f32 = -0.68;
        let speed = self.jet.pose.airspeed;
        let duel = self.countermeasures.is_some();
        let samples = if self.low_pass { 4 } else { 16 };
        let deck = super::deck(0);
        let starboard = carrier::rotate(Vec3::X);
        let bow = carrier::rotate(Vec3::NEG_Z);
        for i in 1..=samples {
            let t = i as f32 * 0.42;
            let range = speed * t;
            let direction = orientation(self.heading + 0.5 * turn * t, 0., 0.);
            let p = self.jet.position + direction * Vec3::NEG_Z * range;
            let ground = surface(p, terrain);
            let ship = p - deck;
            let near_deck = duel && ship.dot(starboard).abs() < 62. && ship.dot(bow).abs() < 225.;
            let margin = if near_deck {
                95. + speed * (-self.pitch).max(0.)
            } else if duel && ground == 0. {
                9. + speed * (-self.pitch).max(0.).powi(2) / 0.85
            } else if self.low_pass {
                4. + 1.5 * t
            } else {
                135. + 13. * t + speed * (-self.pitch).max(0.) * 1.25
            };
            let rise = ground + margin - self.jet.position.y;
            pitch = pitch.max(rise.atan2(range));
        }
        pitch
    }

    fn fly(&mut self, fight: &Engagement) -> Option<Round> {
        let dt = fight.dt;
        self.throttle_cut = (self.throttle_cut - dt).max(0.);
        self.release_wait = (self.release_wait - dt).max(0.);
        let target = self.recall.unwrap_or(fight.player);
        let delta = target.position - self.jet.position;
        let range = delta.length();
        let direction = delta.normalize_or_zero();
        let nose = self.jet.nose();
        let chasing = nose.dot(direction);
        let closing = (self.jet.pose.velocity - target.pose.velocity).dot(direction);
        let phase = self.id as f32 * 2.37 + fight.time * 0.83;
        let lead = self.jet.solution(target, fight.wind);
        let mut desired = if range < 1150. {
            lead.direction
        } else {
            (delta + target.pose.velocity * (range / 490.).min(4.5)).normalize_or_zero()
        };
        let on_tail = target.nose().dot(-direction) > 0.96 && chasing < -0.42;
        let opening = self.low_pass || fight.time < self.break_time;
        let duel = self.countermeasures.is_some();
        if duel {
            self.reversal = (self.reversal - dt).max(0.);
            if chasing < -0.35 && target.nose().dot(-direction) > 0.78 && range < 950. {
                self.pressure += dt;
            } else {
                self.pressure = (self.pressure - dt * 0.6).max(0.);
            }
            if self.pressure > 2.4 + 2. * self.initiative && self.reversal == 0. {
                self.pressure = 0.;
                self.side = -self.bank.signum();
                self.reversal = 4.6;
            }
        }
        if opening {
            desired = nose;
        }
        let beat = fight.time - 2.5 - self.id as f32 * 0.26;
        if let Some(display) = self.display {
            let pitch = match display {
                Display::Fan => [0.53, 0.28, 0.12][self.id],
                Display::Roll => 0.15,
                Display::Fast => 0.025,
                Display::Climb => 0.86,
            };
            desired.y = pitch * (beat * 1.4).clamp(0., 1.);
        }
        if !opening && on_tail && range < 1250. && self.reversal == 0. {
            self.evade = self.evade.max(1.);
        }
        if range < 300. && closing > 40. && !duel {
            self.evade = self.evade.max(1.45);
        }
        if self.showcase && !opening && chasing < 0.55 && self.evade <= 0. {
            self.blocked += dt;
        } else {
            self.blocked = 0.;
        }
        let tighten = self.blocked > 1.5 + self.initiative * 2.;
        let disengage = duel && self.blocked > 1.7 && self.extend_first && range < 1350.;
        if tighten {
            desired.y = if self.jet.pose.airspeed > 195. {
                0.4
            } else {
                -0.15
            };
        }
        if disengage {
            desired = nose.with_y(0.26);
        }
        if self.reversal > 0. && self.defensive_climb == 0. {
            self.evade = 0.;
            desired = orientation(
                self.heading + self.side * 1.65,
                if self.reversal > 2.6 { 0.54 } else { -0.25 },
                0.,
            ) * Vec3::NEG_Z;
        } else if self.evade > 0. {
            self.evade -= dt;
            let pitch = if self.defensive_climb != 0. {
                self.defensive_climb
            } else {
                0.32 * phase.sin()
            };
            desired = orientation(self.heading + self.side * 1.6, pitch, 0.) * Vec3::NEG_Z;
        } else {
            self.defensive_climb = 0.;
        }
        if duel && self.defensive_climb == 0. {
            let home = super::deck(0) - self.jet.position;
            let distance = home.with_y(0.).length();
            let pull = ((distance - 1850.) / 1250.).clamp(0., 0.85);
            desired = desired.lerp(home.with_y(0.).normalize_or_zero(), pull);
            if self.jet.position.y > 850. {
                let descent = ((self.jet.position.y - 850.) / 500.).min(0.35);
                desired.y = desired.y.min(0.22 - descent);
            }
            if on_tail && self.reversal == 0. {
                desired.y = ((16. - self.jet.position.y) / 380.).clamp(-0.36, 0.05);
            }
            if self.jet.position.y < carrier::DECK && distance < 470. {
                let bow = carrier::rotate(Vec3::NEG_Z);
                let alignment = nose.dot(bow);
                if alignment.abs() > 0.92 {
                    let lane = bow * alignment.signum();
                    desired = lane.with_y(((13. - self.jet.position.y) / 170.).clamp(-0.06, 0.06));
                }
            }
        }
        let mut clear = true;
        let mut avoiding = false;
        for other in fight.threats {
            let gap = other.position - self.jet.position;
            if gap.length_squared() < 0.01 {
                continue;
            }
            let relative = other.pose.velocity - self.jet.pose.velocity;
            let closest = nearest(gap, gap + relative * if duel { 1.05 } else { 2.6 });
            let separation = if duel { 72. } else { 125. };
            if closest.length_squared() < separation * separation && gap.dot(relative) < 0. {
                let side = if nose.cross(gap).y > 0. { 1. } else { -1. };
                let climb = if gap.y < 0. { 0.41 } else { -0.33 };
                desired = orientation(self.heading + side, climb, 0.) * Vec3::NEG_Z;
                avoiding = true;
            }
            if gap.length() < range - 15. && nearest(gap, gap - nose * range).length() < 26. {
                clear = false;
            }
        }
        let impairment = 1. - self.health / 100.;
        let speed = self.jet.pose.airspeed;
        let limit = (if tighten || self.reversal > 0. {
            84.
        } else {
            70.
        } - 27. * impairment)
            / speed;
        let yaw = wrap(heading(desired) - self.heading);
        let turn = (yaw * 2.15).clamp(-limit, limit);
        let floor = self.clearance(turn, fight.terrain);
        let climb = desired.y.clamp(-1., 1.).asin().max(floor).min(0.91);
        let pitch_rate = if floor > self.pitch { 0.56 } else { 0.32 };
        self.pitch += ((climb - self.pitch) * 2.4).clamp(-0.27, pitch_rate) * dt;
        let bank = (turn * speed / 9.81).atan() + impairment * 0.23 * phase.cos();
        let mut actual_turn = turn;
        if self.showcase {
            let bank = if let Some(display) = self.display {
                let pull = (beat - 0.5).clamp(0., 1.);
                self.side
                    * match display {
                        Display::Fan => [0.38, 1.32, -1.15][self.id] * pull,
                        Display::Roll => 0.,
                        Display::Fast => 0.76 * pull,
                        Display::Climb => 1.23 * (beat - 1.6).clamp(0., 1.),
                    }
            } else if self.low_pass {
                let elapsed = fight.time - 3.1 - self.id as f32 * 0.08;
                self.side * (elapsed * 0.85).clamp(0., 1.05)
            } else {
                bank
            };
            self.roll_rate += (36. * (bank - self.bank) - 12. * self.roll_rate) * dt;
            self.bank += self.roll_rate.clamp(-2.3, 2.3) * dt;
            actual_turn = (9.81 * self.bank.tan() / speed).clamp(-limit, limit);
        } else {
            self.bank += (bank - self.bank).clamp(-2.3 * dt, 2.3 * dt);
        }
        self.heading = wrap(self.heading + actual_turn * dt);
        let cruise = if self.reversal > 0. {
            140.
        } else if self.throttle_cut > 0. {
            155.
        } else if opening {
            speed
        } else if disengage {
            260.
        } else if tighten {
            165.
        } else if self.evade > 0. || range > 1100. {
            245.
        } else {
            let spacing = 510. + (0.5 - self.initiative) * 340.;
            (target.pose.airspeed + (range - spacing) * 0.11).clamp(145., 240.)
        };
        let loss = if self.showcase {
            9.81 * self.pitch.sin() + 0.13 * (actual_turn * speed / 9.81).powi(2)
        } else {
            0.
        };
        let speed =
            speed + (cruise - impairment * 45. - speed).clamp(-18. * dt, 14. * dt) - loss * dt;
        let roll = if matches!(self.display, Some(Display::Roll)) {
            let u = ((beat + 0.4) / 3.1).clamp(0., 1.);
            self.side * std::f32::consts::TAU * u * u * (3. - 2. * u)
        } else {
            0.
        };
        let body = orientation(self.heading, self.pitch, self.bank + roll);
        self.jet.pose = Pose {
            body,
            velocity: body * Vec3::NEG_Z * speed,
            airspeed: speed,
        };
        self.jet.position += self.jet.pose.velocity * dt;
        let ground = surface(self.jet.position, fight.terrain);
        let minimum = ground
            + if self.low_pass {
                5.
            } else if duel && ground == 0. {
                8.
            } else {
                65.
            };
        if self.jet.position.y < minimum {
            self.jet.position.y = minimum;
            self.pitch = self.pitch.max(0.35);
        }
        self.cooldown -= dt;
        self.burst -= dt;
        let aligned = fight.attack
            && self.recall.is_none()
            && !avoiding
            && clear
            && self.evade <= 0.
            && !opening
            && (if duel { 105.0..1350. } else { 170.0..1090. }).contains(&range)
            && lead.miss
                < if duel {
                    13. + 0.095 * range
                } else {
                    8. + 0.013 * range
                }
            && super::combat::clear_sky(self.jet.position, target.position, fight.terrain);
        if aligned && self.cooldown <= 0. {
            let reserve = duel && self.gun.fired > super::gun::AMMO / 3;
            self.burst = if reserve {
                0.125 + 0.025 * self.initiative
            } else if duel {
                0.18 + 0.065 * self.initiative + 0.025 * phase.cos()
            } else if self.showcase && self.gun.fired == 0 {
                0.13 + self.initiative * 0.16
            } else {
                0.38 + 0.09 * phase.cos()
            };
            self.cooldown = if reserve {
                2.1 + 0.4 * phase.sin()
            } else if duel {
                1.05 + 0.32 * phase.sin() + (1. - self.initiative) * 0.6
            } else {
                2.55 + 0.6 * phase.sin()
            };
        }
        self.gun
            .step(dt, aligned && self.burst > 0., self.jet, false)
    }

    pub fn step(&mut self, fight: &Engagement) -> Option<Round> {
        self.previous = self.jet;
        if self.health > 0. && self.launch.is_some() {
            self.catapult(fight.dt);
            return None;
        }
        if self.health > 0. {
            return self.fly(fight);
        }
        let dt = fight.dt;
        self.gun.flash = 0.;
        if let Some((_, age)) = &mut self.impact {
            *age += dt;
            return None;
        }
        let velocity = &mut self.jet.pose.velocity;
        // Disabled AI aircraft retain momentum and residual lifting area.
        // Integrate a rolling moment and damping from relative airflow.
        let air = *velocity - fight.wind;
        let speed = air.length();
        let pressure = 0.5 * 1.225 * speed * speed;
        let up = self.jet.pose.body * Vec3::Y;
        let lift = air.cross(up).cross(air).normalize_or_zero();
        *velocity += (Vec3::NEG_Y * 9.81
            + (lift * 1.8 - air.normalize_or_zero() * 3.1) * (pressure / 11500.))
            * dt;
        self.roll_rate += pressure * (self.side * 3.4 - 0.72 * self.roll_rate) * dt / 11500.;
        self.bank += self.roll_rate * dt;
        self.heading = heading(air);
        self.pitch = air.y.atan2(air.x.hypot(air.z));
        self.jet.pose.airspeed = speed;
        self.jet.pose.body = orientation(self.heading, self.pitch, self.bank);
        self.jet.position += *velocity * dt;
        let height = surface(self.jet.position, fight.terrain);
        if self.jet.position.y <= height + 3. {
            self.jet.position.y = height;
            let kind = if height == 0. {
                Strike::Water
            } else {
                Strike::Land
            };
            self.impact = Some((kind, 0.));
        }
        None
    }
}

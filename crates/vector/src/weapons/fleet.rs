//! Hostile carriers: the airspace they defend, their guns, missile batteries
//! and air wings.
use super::{
    combat::clear_sky,
    deck,
    fighter::{BANDITS, Fighter},
    gun::{Aircraft, Gun, Round},
};
use crate::{
    carrier::{self, FLEET},
    terrain::Terrain,
    view::Pose,
    world::PERIOD,
};
use strata_engine::math::{Vec2, Vec3, Vec3Swizzles};

/// Radius of the airspace a hostile carrier defends, in metres.
pub const ZONE: f32 = 6500.;
/// Distances beyond the zone at which its fighters turn back, then recover.
const BREAK_OFF: f32 = 2500.;
const STAND_DOWN: f32 = 5500.;
/// A jet waits on the catapult once an intruder comes this close to the zone.
const SPOT: f32 = 2500.;
const WING: u32 = 6;
const CATAPULT_CYCLE: f32 = 8.;
/// Kite hits that put a carrier out of action. A full rack can stop both ships.
const TOUGHNESS: u32 = 2;
const RELOAD: f32 = 16.;
const GUN_RANGE: f32 = 1500.;
const BURST: f32 = 0.55;
const GUN_CYCLE: f32 = 2.9;
/// Wreckage burns out before another jet takes over its callsign.
const CLEANUP: f32 = 6.;

pub const HOSTILES: usize = 2;
const FIRST: usize = FLEET.len() - HOSTILES;
pub const HEADER: usize = 4;
pub const FIELDS: usize = 8;
pub const CUES: usize = HEADER + FLEET.len() * FIELDS;

// Bow and quarter gun mounts and the missile launcher, relative to the deck.
const MOUNTS: [Vec3; 2] = [Vec3::new(30., 4., -95.), Vec3::new(-38., 4., 130.)];
const LAUNCHER: Vec3 = Vec3::new(-34., 7., 60.);

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Session {
    /// Scenarios: both of our ships double as inert practice targets.
    #[default]
    Practice,
    Peace,
    War,
}

#[derive(Default)]
pub(super) struct Battery {
    hits: u32,
    launched: u32,
    deck_clear: f32,
    reload: f32,
    burst: f32,
    gun_ready: f32,
    in_range: bool,
    pub gun: Gun,
    pub mount: Option<Aircraft>,
}

impl Battery {
    pub fn disabled(&self) -> bool {
        self.hits >= TOUGHNESS
    }
}

#[derive(Default)]
pub struct Fleet {
    session: Session,
    pub(super) batteries: [Battery; HOSTILES],
    /// Fighter slots that one of our missiles is still chasing.
    pub(super) busy: [bool; BANDITS],
    zone: Option<usize>,
}

pub(super) struct Contact<'a> {
    pub dt: f32,
    pub time: f32,
    pub player: Aircraft,
    pub airborne: bool,
    pub terrain: &'a Terrain,
    pub wind: Vec3,
}

/// Shortest offset between two points in the repeating world.
fn offset(from: Vec3, to: Vec3) -> Vec2 {
    let span = 5. * PERIOD;
    let d = (to - from).xz();
    d - (d / span).round() * span
}

impl Fleet {
    pub fn begin(&mut self, session: Session) {
        *self = Self {
            session,
            ..Self::default()
        };
    }

    pub fn lockable(&self, ship: usize) -> bool {
        match self.session {
            Session::Practice => !FLEET[ship].hostile,
            Session::Peace => false,
            Session::War => ship >= FIRST && !self.batteries[ship - FIRST].disabled(),
        }
    }

    pub(super) fn strike(&mut self, ship: usize) {
        if ship >= FIRST {
            self.batteries[ship - FIRST].hits += 1;
        }
    }

    /// Missile launcher position while the battery is loaded and defending.
    pub(super) fn launcher(&self, battery: usize) -> Option<Vec3> {
        let b = &self.batteries[battery];
        (b.in_range && b.reload <= 0.).then(|| deck(FIRST + battery) + carrier::rotate(LAUNCHER))
    }

    pub(super) fn launched(&mut self, battery: usize) {
        self.batteries[battery].reload = RELOAD;
    }

    /// Runs the hostile ships and returns the number of jets destroyed on deck.
    pub(super) fn step(
        &mut self,
        contact: &Contact,
        fighters: &mut Vec<Fighter>,
        rounds: &mut Vec<Round>,
    ) -> u32 {
        if self.session != Session::War {
            return 0;
        }
        let Contact {
            dt,
            time,
            player,
            airborne,
            terrain,
            wind,
        } = *contact;
        let ranges: [f32; HOSTILES] =
            std::array::from_fn(|i| offset(player.position, deck(FIRST + i)).length());
        self.zone = (0..HOSTILES).find(|&i| ranges[i] < ZONE && !self.batteries[i].disabled());

        let away = |home: Option<usize>, margin| home.is_some_and(|i| ranges[i] > ZONE + margin);
        for bot in fighters.iter_mut() {
            bot.recall = bot.home.filter(|&i| ranges[i] > ZONE + BREAK_OFF).map(|i| {
                // Hold a racetrack over the ship once the intruder has left.
                let (x, z) = (time * 0.1).sin_cos();
                Aircraft {
                    position: deck(FIRST + i) + Vec3::new(1500. * x, 500., 1500. * z),
                    pose: Pose {
                        velocity: Vec3::new(z, 0., -x) * 150.,
                        airspeed: 150.,
                        ..Pose::default()
                    },
                }
            });
        }
        if fighters.iter().all(|bot| away(bot.home, STAND_DOWN)) && self.busy == [false; BANDITS] {
            for bot in fighters.drain(..).filter(|bot| bot.health > 0.) {
                self.batteries[bot.home.unwrap()].launched -= 1;
            }
        }

        let mut lost = 0;
        for (i, battery) in self.batteries.iter_mut().enumerate() {
            let waiting = fighters
                .iter_mut()
                .find(|bot| bot.home == Some(i) && bot.launch.is_some() && bot.health > 0.);
            battery.in_range = airborne && ranges[i] < ZONE && !battery.disabled();
            battery.reload = (battery.reload - dt).max(0.);
            battery.deck_clear = (battery.deck_clear - dt).max(0.);
            if let Some(bot) = waiting {
                battery.deck_clear = CATAPULT_CYCLE;
                let launch = bot.launch.as_mut().unwrap();
                if battery.disabled() && launch.travel == 0. {
                    bot.damage(100.);
                    lost += 1;
                } else {
                    launch.cleared |= ranges[i] < ZONE;
                }
            } else if !battery.disabled()
                && battery.launched < WING
                && battery.deck_clear == 0.
                && ranges[i] < ZONE + SPOT
            {
                let slot = (0..BANDITS).find(|&id| {
                    !self.busy[id]
                        && fighters
                            .get(id)
                            .is_none_or(|bot| bot.impact.is_some_and(|(_, age)| age > CLEANUP))
                });
                if let Some(id) = slot {
                    let bot = Fighter::on_catapult(id, i, &FLEET[FIRST + i]);
                    if id < fighters.len() {
                        fighters[id] = bot;
                    } else {
                        fighters.push(bot);
                    }
                    battery.launched += 1;
                }
            }

            battery.gun_ready -= dt;
            battery.burst -= dt;
            battery.mount = None;
            let mut trigger = false;
            if battery.in_range {
                let mount = MOUNTS
                    .map(|m| deck(FIRST + i) + carrier::rotate(m))
                    .into_iter()
                    .min_by(|a, b| {
                        a.distance(player.position)
                            .total_cmp(&b.distance(player.position))
                    })
                    .unwrap();
                let bearing = (player.position - mount).normalize_or(Vec3::Y);
                let lead = Aircraft::turret(mount, bearing).solution(player, wind);
                trigger = mount.distance(player.position) < GUN_RANGE
                    && lead.time < 1.9
                    && clear_sky(mount, player.position, terrain);
                if trigger && battery.gun_ready <= 0. {
                    battery.gun.fired = 0;
                    battery.burst = BURST;
                    battery.gun_ready = GUN_CYCLE;
                }
                battery.mount = Some(Aircraft::turret(mount, lead.direction));
            }
            let mount = battery.mount.unwrap_or(player);
            if let Some(round) = battery
                .gun
                .step(dt, trigger && battery.burst > 0., mount, false)
            {
                rounds.push(round);
            }
        }
        lost
    }

    /// Uniforms for the moving shuttle: hostiles at sea, ship, travel, fighter.
    pub(super) fn catapult(&self, fighters: &[Fighter]) -> [f32; 4] {
        let mut data = [f32::from(self.session == Session::War), -1., 0., -1.];
        if let Some((slot, bot)) = fighters
            .iter()
            .enumerate()
            .find(|(_, bot)| bot.launch.is_some() && bot.impact.is_none())
        {
            data[1] = (FIRST + bot.home.unwrap_or(0)) as f32;
            data[2] = bot.launch.as_ref().unwrap().travel;
            data[3] = slot as f32;
        }
        data
    }

    pub(super) fn cues(
        &self,
        player: Vec3,
        watching: bool,
        project: impl Fn(Vec3) -> (Vec2, f32),
        out: &mut Vec<f32>,
    ) {
        out.extend([
            f32::from(self.session as u8),
            self.zone.map_or(-1., |i| (FIRST + i) as f32),
            ZONE,
            f32::from(watching),
        ]);
        for (i, ship) in FLEET.iter().enumerate() {
            let war = self.session == Session::War;
            if self.session == Session::Practice || (ship.hostile && !war) {
                out.extend([0.; FIELDS]);
                continue;
            }
            let delta = offset(player, deck(i));
            let mast = player.with_y(0.) + Vec3::new(delta.x, carrier::DECK + 58., delta.y);
            let (marker, angle) = project(mast);
            let (state, aircraft) = if ship.hostile {
                let battery = &self.batteries[i - FIRST];
                let state = if battery.disabled() { 3. } else { 2. };
                (state, (WING - battery.launched) as f32)
            } else {
                (1., 0.)
            };
            out.extend([
                state,
                marker.x,
                marker.y,
                delta.length(),
                angle,
                delta.x,
                delta.y,
                aircraft,
            ]);
        }
    }
}

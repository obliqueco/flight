use super::{
    AIR, BANDITS, Combat, Kind, Missile, Strike,
    combat::clear_sky,
    decoy::{Countermeasures, TOO_LATE},
    fleet::HOSTILES,
    gun::Aircraft,
    surface,
};
use crate::{terrain::Terrain, world::Track};
use strata_engine::math::{Mat4, Vec3};

// Kestrel inner port station in aircraft coordinates.
const STATION: Vec3 = Vec3::new(-3.68, -0.76, 1.035);

const LOCK_SECONDS: f32 = 1.5;
const LAUNCH_DELAY: f32 = 0.65;
const MIN_RANGE: f32 = 1100.;
const MAX_RANGE: f32 = 3800.;
const REATTACK: f32 = 7.;
const SHIP_RANGE: f32 = 5200.;

#[derive(Default)]
pub(super) struct Threat {
    spent: [bool; BANDITS],
    source: Option<usize>,
    dwell: f32,
    cooldown: f32,
    pub missile: Option<Missile>,
    /// Decoy release the missile last judged, and the decoy it follows.
    judged: u32,
    lure: Option<u32>,
}

impl Threat {
    /// Advances one attack. Returns true when a decoy draws the missile away.
    pub fn step(
        &mut self,
        combat: &mut Combat,
        countermeasures: &Countermeasures,
        track: &Track,
        terrain: &Terrain,
        wind: Vec3,
        dt: f32,
    ) -> bool {
        let mut fooled = false;
        let player = combat.player;
        let airborne =
            track.contact.is_none() && player.position.y > surface(player.position, terrain) + 4.;
        self.cooldown = (self.cooldown - dt).max(0.);
        // Each jet leaves its carrier with a full rail.
        for (spent, bot) in self.spent.iter_mut().zip(&combat.fighters) {
            *spent &= bot.launch.is_none();
        }
        if let Some(shot) = &mut self.missile {
            let delta = player.position - shot.position;
            // Once the seeker loses sight, the missile coasts without reacquiring.
            if let Some(id) = self.lure {
                // Fly on blind once the decoy burns out or falls behind.
                let forward = shot.rotation * Vec3::NEG_Z;
                shot.contact = countermeasures
                    .decoys
                    .iter()
                    .find(|d| d.id == id && forward.dot(d.position - shot.position) > 0.)
                    .filter(|_| shot.contact.is_some())
                    .map(|d| d.contact());
            } else if shot.contact.is_some() && shot.impact.is_none() {
                let forward = shot.rotation * Vec3::NEG_Z;
                let tracking = airborne
                    && (delta.length() < 35. || forward.dot(delta.normalize_or_zero()) > 0.55)
                    && clear_sky(shot.position, player.position, terrain);
                shot.contact = tracking.then_some(player);
                let kind = if self.source.is_some_and(|i| i >= BANDITS) {
                    Kind::Chaff
                } else {
                    Kind::Flare
                };
                if tracking
                    && let Some(decoy) =
                        countermeasures.fresh(kind, self.judged, shot.position, forward)
                {
                    self.judged = decoy.salvo;
                    let chance = kind.chance(player, combat.burner, shot.position);
                    let seed = combat.time * 12.9898 + decoy.salvo as f32 * 78.233;
                    let roll = (seed.sin() * 43758.547).rem_euclid(1.);
                    if delta.length() > TOO_LATE && roll < chance {
                        self.lure = Some(decoy.id);
                        shot.contact = Some(decoy.contact());
                        shot.decoyed = true;
                        fooled = true;
                    }
                }
            }
            if shot.step(dt, wind, terrain) == Some(Strike::Player) {
                let local = player.pose.body.conjugate() * (shot.position - player.position);
                combat.missile_hit(local);
            }
            if shot.impact.is_some_and(|(_, age)| age > 3.) {
                self.missile = None;
                self.source = None;
            }
            return fooled;
        }
        if !airborne || self.cooldown > 0. || combat.time < 2. {
            self.source = None;
            self.dwell = 0.;
            return false;
        }
        // Coordinate one attack at a time. Keep the current shooter while it
        // has a firing solution, even when another aircraft gets closer.
        let eligible = |i: usize| {
            if i >= BANDITS {
                return combat.fleet.launcher(i - BANDITS).is_some_and(|p| {
                    (MIN_RANGE..SHIP_RANGE).contains(&p.distance(player.position))
                        && clear_sky(p, player.position, terrain)
                });
            }
            let Some(bot) = combat.fighters.get(i) else {
                return false;
            };
            let delta = player.position - bot.jet.position;
            !self.spent[i]
                && bot.health > 0.
                && bot.launch.is_none()
                && bot.recall.is_none()
                && (MIN_RANGE..MAX_RANGE).contains(&delta.length())
                && bot.jet.nose().dot(delta.normalize_or_zero()) > 0.86
                && clear_sky(bot.jet.position, player.position, terrain)
        };
        let source = self.source.filter(|&i| eligible(i)).or_else(|| {
            (0..HOSTILES)
                .map(|i| BANDITS + i)
                .chain(0..BANDITS)
                .find(|&i| eligible(i))
        });
        if source != self.source {
            self.dwell = 0.;
            self.source = source;
        }
        let Some(i) = source else { return false };
        self.dwell += dt;
        if self.dwell >= LOCK_SECONDS + LAUNCH_DELAY {
            let (jet, station) = if i < BANDITS {
                self.spent[i] = true;
                (combat.fighters[i].jet, STATION)
            } else {
                // Leave the launcher at a steep angle to clear the deck.
                let p = combat.fleet.launcher(i - BANDITS).unwrap();
                combat.fleet.launched(i - BANDITS);
                let level = (player.position - p).with_y(0.).normalize_or(Vec3::NEG_Z);
                let direction = (level + Vec3::Y * 0.8).normalize();
                let mut mount = Aircraft::turret(p, direction);
                mount.position = p;
                (mount, Vec3::ZERO)
            };
            let mut shot = Missile::new(AIR + BANDITS, jet.position, jet.pose, station, Vec3::ZERO);
            shot.contact = Some(player);
            self.missile = Some(shot);
            self.lure = None;
            self.judged = 0;
            self.cooldown = REATTACK;
        }
        false
    }

    #[cfg(test)]
    pub fn engage(&mut self, source: usize, missile: Missile) {
        *self = Self {
            source: Some(source),
            missile: Some(missile),
            ..Self::default()
        };
    }

    pub fn models(&self, combat: &Combat, data: &mut [f32], origin: Vec3, fraction: f32) -> u32 {
        let mut count = 0;
        let mut push = |model: Mat4| {
            data[count * 16..count * 16 + 16].copy_from_slice(&model.to_cols_array());
            count += 1;
        };
        for (i, bot) in combat.fighters.iter().enumerate() {
            if !self.spent[i] && bot.impact.is_none() {
                let rotation = bot.previous.pose.body.slerp(bot.jet.pose.body, fraction);
                let p = bot.previous.position.lerp(bot.jet.position, fraction) - origin;
                push(Mat4::from_rotation_translation(
                    rotation,
                    p + rotation * STATION,
                ));
            }
        }
        if let Some(shot) = &self.missile
            && shot.impact.is_none()
        {
            let p = shot.previous.lerp(shot.position, fraction) - origin;
            push(Mat4::from_rotation_translation(shot.rotation, p));
        }
        count as u32
    }

    pub fn cues(&self, combat: &Combat) -> [f32; 4] {
        let Some(i) = self.source else { return [0.; 4] };
        let (phase, position) = match &self.missile {
            Some(shot) if shot.impact.is_none() && shot.contact.is_some() && !shot.decoyed => {
                (3., shot.position)
            }
            Some(_) => return [0.; 4],
            None => (
                if self.dwell >= LOCK_SECONDS { 2. } else { 1. },
                if i < BANDITS {
                    combat.fighters[i].jet.position
                } else {
                    combat.fleet.launcher(i - BANDITS).unwrap_or(Vec3::ZERO)
                },
            ),
        };
        let local = combat.player.pose.body.conjugate() * (position - combat.player.position);
        [phase, i as f32, local.x.atan2(-local.z), local.length()]
    }
}

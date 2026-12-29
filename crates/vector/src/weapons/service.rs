use super::{STATIONS, Weapons, surface};
use crate::{carrier, terrain::on_airfield, view::Pose, world::Track};
use crate::{terrain::Terrain, weapons::origin};
use strata_engine::math::Vec3Swizzles;

/// Deck crew jobs in the order they are done. Values match src/weapons.ts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Job {
    Repair = 1,
    Missile,
    Cannon,
    Countermeasures,
}

impl Job {
    fn seconds(self) -> f32 {
        match self {
            Self::Repair => 4.,
            // For each missile.
            Self::Missile => 1.6,
            Self::Cannon => 2.,
            Self::Countermeasures => 1.6,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Parked {
    Airfield = 1,
    Carrier,
}

/// Where the jet stands, if it is stopped on its wheels somewhere friendly.
pub(super) fn parked(track: &Track, pose: Pose, terrain: &Terrain) -> Option<Parked> {
    let height = track.pos.y - surface(track.pos + origin(track), terrain);
    // Hostile decks lie outside the home sector.
    if !track.sites()
        || track.contact.is_some()
        || track.gear < 1.
        || height > 3.5
        || pose.velocity.length() > 1.
    {
        return None;
    }
    let p = track.pos.xz();
    if carrier::height(p) == Some(carrier::DECK) {
        Some(Parked::Carrier)
    } else {
        on_airfield(p).then_some(Parked::Airfield)
    }
}

#[derive(Default)]
pub(super) struct Service {
    pub parked: Option<Parked>,
    elapsed: f32,
    completed: u32,
}

impl Weapons {
    /// Stopped on one of our own carriers.
    pub fn on_deck(&self) -> bool {
        self.service.parked == Some(Parked::Carrier)
    }

    pub(super) fn job(&self) -> Option<Job> {
        self.service.parked?;
        if self.combat.health < 100. || self.combat.damage.packed() != 0 {
            Some(Job::Repair)
        } else if self.armed && self.station > 0 {
            Some(Job::Missile)
        } else if self.armed && self.combat.gun.fired > 0 {
            Some(Job::Cannon)
        } else {
            (!self.countermeasures.full()).then_some(Job::Countermeasures)
        }
    }

    pub(super) fn service(&mut self, dt: f32) {
        let Some(job) = self.job() else {
            self.service.elapsed = 0.;
            return;
        };
        self.service.elapsed += dt;
        if self.service.elapsed < job.seconds() {
            return;
        }
        self.service.elapsed = 0.;
        self.service.completed += 1;
        match job {
            Job::Repair => {
                self.combat.health = 100.;
                self.combat.damage = Default::default();
            }
            Job::Missile => self.station = self.station.min(STATIONS) - 1,
            Job::Cannon => self.combat.gun.fired = 0,
            Job::Countermeasures => self.countermeasures.refill(),
        }
    }

    /// Countermeasures and deck service. Match supportFields in src/weapons.ts.
    pub fn support_cues(&self) -> [f32; 8] {
        let job = self.job();
        [
            self.countermeasures.flares as f32,
            self.countermeasures.chaff as f32,
            self.decoyed,
            job.map_or(0., |job| job as u8 as f32),
            job.map_or(0., |job| self.service.elapsed / job.seconds()),
            self.service.completed as f32,
            self.service.parked.map_or(0., |place| place as u8 as f32),
            0.,
        ]
    }
}

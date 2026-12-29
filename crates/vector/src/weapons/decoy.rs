use super::{gun::Aircraft, surface};
use crate::{terrain::Terrain, view::Pose};
use strata_engine::math::Vec3;

/// Releases carried per sortie, and decoys dropped by each release.
pub const STOCK: u32 = 8;
const SALVO: u32 = 4;
const INTERVAL: f32 = 0.11;
/// A missile this close can no longer be drawn away.
pub(super) const TOO_LATE: f32 = 70.;
/// Covers the longest shot, so a release works as soon as the warning sounds.
const SEEKER_RANGE: f32 = 6000.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Draws heat seekers, carried by fighters.
    Flare,
    /// Draws radar missiles, fired by ships.
    Chaff,
}

impl Kind {
    pub fn lifetime(self) -> f32 {
        match self {
            Self::Flare => 3.4,
            Self::Chaff => 4.5,
        }
    }

    /// Chance that one release draws a missile. An afterburner outshines
    /// flares; radar loses a jet flying across its beam inside the chaff.
    pub(super) fn chance(self, player: Aircraft, burner: f32, missile: Vec3) -> f32 {
        match self {
            Self::Flare => 0.88 - 0.5 * burner.clamp(0., 1.),
            Self::Chaff => {
                let sight = (player.position - missile).normalize_or_zero();
                let along = player.pose.velocity.normalize_or_zero().dot(sight).abs();
                0.92 - 0.55 * along
            }
        }
    }
}

pub(super) struct Decoy {
    pub kind: Kind,
    pub id: u32,
    pub salvo: u32,
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
}

impl Decoy {
    pub fn contact(&self) -> Aircraft {
        Aircraft {
            position: self.position,
            pose: Pose {
                velocity: self.velocity,
                ..Pose::default()
            },
        }
    }
}

struct Release {
    kind: Kind,
    left: u32,
    wait: f32,
}

pub struct Countermeasures {
    pub flares: u32,
    pub chaff: u32,
    pub(super) decoys: Vec<Decoy>,
    release: Option<Release>,
    salvo: u32,
    dropped: u32,
}

impl Default for Countermeasures {
    fn default() -> Self {
        Self {
            flares: STOCK,
            chaff: STOCK,
            decoys: Vec::new(),
            release: None,
            salvo: 0,
            dropped: 0,
        }
    }
}

impl Countermeasures {
    pub fn full(&self) -> bool {
        self.flares == STOCK && self.chaff == STOCK
    }

    pub fn refill(&mut self) {
        self.flares = STOCK;
        self.chaff = STOCK;
    }

    pub fn release(&mut self, kind: Kind) -> bool {
        let stock = match kind {
            Kind::Flare => &mut self.flares,
            Kind::Chaff => &mut self.chaff,
        };
        if *stock == 0 || self.release.is_some() {
            return false;
        }
        *stock -= 1;
        self.salvo += 1;
        self.release = Some(Release {
            kind,
            left: SALVO,
            wait: 0.,
        });
        true
    }

    pub(super) fn step(&mut self, dt: f32, player: Aircraft, wind: Vec3, terrain: &Terrain) {
        for decoy in &mut self.decoys {
            decoy.age += dt;
            let air = decoy.velocity - wind;
            let (drag, fall) = match decoy.kind {
                // Light enough to stay in view of the chase camera for a moment.
                Kind::Flare => (0.0012, 9.81),
                Kind::Chaff => (0.005, 0.8),
            };
            decoy.velocity -= (air * (air.length() * drag).min(60.) + Vec3::Y * fall) * dt;
            decoy.position += decoy.velocity * dt;
        }
        self.decoys
            .retain(|d| d.age < d.kind.lifetime() && d.position.y > surface(d.position, terrain));
        let Some(release) = &mut self.release else {
            return;
        };
        release.wait -= dt;
        if release.wait > 0. {
            return;
        }
        release.wait += INTERVAL;
        release.left -= 1;
        let side = if self.dropped.is_multiple_of(2) {
            -1.
        } else {
            1.
        };
        let body = player.pose.body;
        self.decoys.push(Decoy {
            kind: release.kind,
            id: self.dropped,
            salvo: self.salvo,
            position: player.position + body * Vec3::new(side * 1.5, 0.4, 5.4),
            velocity: player.pose.velocity + body * Vec3::new(side * 24., 3., 6.),
            age: 0.,
        });
        self.dropped += 1;
        if release.left == 0 {
            self.release = None;
        }
    }

    /// First decoy of a release this seeker has not judged yet.
    pub(super) fn fresh(
        &self,
        kind: Kind,
        judged: u32,
        missile: Vec3,
        forward: Vec3,
    ) -> Option<&Decoy> {
        self.decoys.iter().find(|d| {
            let delta = d.position - missile;
            d.kind == kind
                && d.salvo > judged
                && delta.length() < SEEKER_RANGE
                && forward.dot(delta.normalize_or_zero()) > 0.55
        })
    }
}

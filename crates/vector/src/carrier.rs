use crate::world::{PERIOD, wrap};
use strata_engine::math::{Vec2, Vec3};

pub const DECK: f32 = 20.;
pub const SITES: [Vec2; 2] = [Vec2::new(200., 2400.), Vec2::new(200., -3200.)];

/// A carrier's berth. Every sector repeats the same deep channel, so a berth
/// that floats at home also floats in any neighbouring sector.
pub struct Ship {
    pub site: usize,
    pub sector: Vec2,
    pub hostile: bool,
}

/// Our two ships, then the hostile fleet, which only sails in some sessions.
pub const FLEET: [Ship; 4] = [
    Ship {
        site: 0,
        sector: Vec2::ZERO,
        hostile: false,
    },
    Ship {
        site: 1,
        sector: Vec2::ZERO,
        hostile: false,
    },
    Ship {
        site: 0,
        sector: Vec2::NEG_Y,
        hostile: true,
    },
    Ship {
        site: 1,
        sector: Vec2::X,
        hostile: true,
    },
];

impl Ship {
    /// Landing point in the unwrapped world.
    pub fn position(&self) -> Vec2 {
        SITES[self.site] + self.sector * PERIOD
    }
}

/// Ship whose hull or deck covers a point in the given sector.
pub fn ship_at(p: Vec2, sector: Vec2, hostiles: bool) -> Option<usize> {
    FLEET.iter().position(|ship| {
        ship.sector == sector
            && (hostiles || !ship.hostile)
            && site_height(p, SITES[ship.site]).is_some()
    })
}

pub fn height_in(p: Vec2, sector: Vec2, hostiles: bool) -> Option<f32> {
    ship_at(p, sector, hostiles).and_then(|i| site_height(p, SITES[FLEET[i].site]))
}

pub const FIRST_WIRE: Vec2 = Vec2::new(1.62, 133.);
pub const WIRE_SPACING: f32 = 12.34;
const PORT_SHUTTLE: Vec2 = Vec2::new(-15.155, 69.595);
pub const NOSE_WHEEL: f32 = 4.97;
pub const HOOK: f32 = 6.;
pub const FINAL: f32 = 1105.;
const WIDTH: usize = 224;
const LENGTH: usize = 704;
const HEIGHTS: &[u8; WIDTH * LENGTH] = include_bytes!("../assets/carrier.bin");

pub fn alignment() -> Vec2 {
    Vec2::new(1., 0.151).normalize()
}

pub fn shuttle() -> Vec2 {
    alignment().rotate(PORT_SHUTTLE - FIRST_WIRE)
}

pub fn start(north: bool, approach: bool) -> Vec2 {
    let site = SITES[usize::from(north)];
    if approach {
        site + Vec2::Y * FINAL
    } else {
        site + shuttle() + Vec2::Y * NOSE_WHEEL
    }
}

pub fn relative(p: Vec2, site: Vec2) -> Vec2 {
    let d = p - site;
    Vec2::new(wrap(d.x), wrap(d.y))
}

pub fn nearest(p: Vec2) -> usize {
    let [south, north] = SITES.map(|site| relative(p, site).length_squared());
    usize::from(north < south)
}

pub fn wire(hook: Vec2, motion: Vec2) -> u8 {
    if motion.y >= 0. || motion.x.abs() > -motion.y * 0.25 {
        return 0;
    }
    for site in SITES {
        let p = relative(hook, site);
        for i in 0..4 {
            let d = p.y + i as f32 * WIRE_SPACING;
            if d <= 0. && d > motion.y && (p.x - motion.x * d / motion.y).abs() <= 11. {
                return i + 1;
            }
        }
    }
    0
}

pub(crate) fn ship_height(p: Vec2) -> Option<f32> {
    let grid = (p * 2. + Vec2::new(WIDTH as f32, LENGTH as f32) * 0.5)
        .floor()
        .as_ivec2();
    let (x, z) = (grid.x as usize, grid.y as usize);
    if x >= WIDTH || z >= LENGTH {
        return None;
    }
    let value = HEIGHTS[z * WIDTH + x];
    (value != 0).then_some(DECK + (f32::from(value) - 1.) * 0.25)
}

pub fn height(p: Vec2) -> Option<f32> {
    SITES.into_iter().find_map(|site| site_height(p, site))
}

fn site_height(p: Vec2, site: Vec2) -> Option<f32> {
    let delta = relative(p, site);
    if delta.x.abs() > 100. || delta.y.abs() > 310. {
        return None;
    }
    let inverse = alignment() * Vec2::new(1., -1.);
    ship_height(FIRST_WIRE + inverse.rotate(delta))
}

pub fn rotate(v: Vec3) -> Vec3 {
    let p = alignment().rotate(Vec2::new(v.x, v.z));
    Vec3::new(p.x, v.y, p.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        crash::Crash,
        terrain::Terrain,
        world::{PERIOD, Track},
    };
    use strata_engine::math::Quat;

    #[test]
    fn launch_lane_clears_deck_edge_equipment_across_the_full_wingspan() {
        for (i, site) in SITES.into_iter().enumerate() {
            let jet = start(i == 1, false);
            assert_eq!(nearest(jet), i);
            assert_eq!(height(jet + Vec2::splat(PERIOD)), Some(DECK));
            assert!(height(site + Vec2::new(6.5, -218.5)).unwrap() > DECK);
            for step in 0..=820 {
                let center = jet - Vec2::Y * (step as f32 * 0.25);
                if step <= 500 {
                    assert_eq!(height(center), Some(DECK));
                }
                for quarter in -28..=28 {
                    let p = center + Vec2::X * (quarter as f32 * 0.25);
                    assert!(height(p).unwrap_or(0.) <= DECK, "obstacle at {p}");
                }
            }
        }
    }

    #[test]
    fn cables_catch_only_forward_crossings_inside_their_span() {
        for site in SITES {
            for i in 0..4 {
                let end = site - Vec2::Y * (i as f32 * WIRE_SPACING + 0.25);
                assert_eq!(wire(end, Vec2::NEG_Y), i + 1);
                assert_eq!(wire(end + Vec2::X * 11.5, Vec2::NEG_Y), 0);
                assert_eq!(wire(end, Vec2::new(0.5, -1.)), 0);
                assert_eq!(wire(end + Vec2::Y, Vec2::Y), 0);
                assert_eq!(wire(end, -0.1 * Vec2::Y), 0);
            }
        }
    }

    #[test]
    fn both_decks_support_landings_and_distinguish_impacts_from_water() {
        let terrain = Terrain::generate();
        for (i, site) in SITES.into_iter().enumerate() {
            let approach = || Track::at_carrier(i == 1, true);
            assert!(terrain.sample(site) < 0.);
            assert_eq!(terrain.surface(site), DECK);
            assert_eq!(terrain.surface(site + 50. * Vec2::Y), 0.);
            let tower = site + alignment().rotate(Vec2::new(27.25, 31.25) - FIRST_WIRE);
            assert!(terrain.surface(tower) > DECK + 30.);
            for (height, sink, crash, caught) in
                [(2.6, 4., false, 1), (2.6, 8., true, 0), (12., 4., false, 0)]
            {
                let mut track = approach();
                track.gear = 1.;
                let altitude = DECK + height;
                let distance = f64::from(FINAL + HOOK) - 0.3;
                assert!(!track.update(1., 0., distance, altitude, Quat::IDENTITY, &terrain));
                assert_eq!(
                    track.update(
                        0.01,
                        0.,
                        90.,
                        altitude - sink * 0.01,
                        Quat::IDENTITY,
                        &terrain
                    ),
                    crash
                );
                assert_eq!(track.wire, caught);
            }
            for (north, surface) in [(0., 0.), (f64::from(FINAL), DECK)] {
                let mut gear_up = approach();
                assert!(gear_up.update(1., 0., north, surface + 1.99, Quat::IDENTITY, &terrain));
                let contact = gear_up.contact.unwrap();
                assert_eq!(contact.y, surface);
                let hit = Crash::new(
                    contact,
                    gear_up.pos,
                    Quat::IDENTITY,
                    Vec3::NEG_Z * 90.,
                    &terrain,
                );
                assert_eq!(hit.water(), surface == 0.);
            }
        }
    }
}

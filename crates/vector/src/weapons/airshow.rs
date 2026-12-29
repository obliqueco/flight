use super::{
    Combat, deck,
    fighter::{BANDITS, Engagement, Fighter},
};
use crate::{carrier, terrain::Terrain, view::View};
use strata_engine::math::Vec3;

const MOUNTS: [Vec3; 4] = [
    Vec3::new(-41., 2.7, -49.),
    Vec3::new(33., 3.2, 97.),
    Vec3::new(-25., 6., 120.),
    Vec3::new(33., 3.5, -66.),
];

pub struct Airshow {
    pub pass: u32,
    pub eye: Vec3,
    forward: Vec3,
    dogfight: bool,
}

impl Airshow {
    pub fn start(combat: &mut Combat, count: usize, dogfight: bool, pass: u32) -> Self {
        let mount = MOUNTS[pass as usize % MOUNTS.len()];
        let eye = deck(0) + carrier::rotate(mount);
        let forward = carrier::rotate(if pass % 4 < 2 { Vec3::NEG_Z } else { Vec3::Z });
        let heading = forward.x.atan2(-forward.z);
        let speed = [235., 255., 390., 214.][pass as usize % MOUNTS.len()];
        let side = carrier::rotate(Vec3::X) * mount.x.signum();
        let start = eye + side * 63. - forward * (speed * 3.2);
        let count = if dogfight { 2 } else { count.clamp(1, BANDITS) };
        combat.time = 0.;
        combat.fighters.clear();
        for id in 0..count {
            let (position, speed) = if dogfight {
                let trail = id as f32;
                (
                    start.with_y(230. + trail * 35.) - forward * (trail * 280.),
                    215. + trail * 30.,
                )
            } else {
                let offset = [0., 16., -16.][id];
                let position = start + side * offset - forward * [0., 16., 24.][id];
                (position.with_y([8., 12., 15.][id]), speed)
            };
            combat
                .fighters
                .push(Fighter::airborne(id, position, heading, speed, !dogfight));
        }
        Self {
            pass,
            eye,
            forward,
            dogfight,
        }
    }

    pub fn step(&mut self, combat: &mut Combat, dt: f32, terrain: &Terrain, wind: Vec3) -> bool {
        combat.time += dt;
        let pair = [combat.fighters[0].jet, combat.fighters.last().unwrap().jet];
        for (id, bot) in combat.fighters.iter_mut().enumerate() {
            let mut target = bot.jet;
            if self.dogfight {
                target = pair[1 - id];
            } else {
                target.position += self.forward * 1800.;
            }
            bot.step(&Engagement {
                dt,
                time: combat.time,
                player: target,
                threats: if self.dogfight { &pair } else { &[] },
                terrain,
                wind,
                attack: false,
            });
        }
        let complete = if self.dogfight {
            combat.time >= 24.
        } else {
            combat
                .fighters
                .iter()
                .all(|bot| (bot.jet.position - self.eye).dot(self.forward) > 640.)
        };
        if complete {
            *self = Self::start(
                combat,
                combat.fighters.len(),
                self.dogfight,
                self.pass.wrapping_add(1),
            );
        }
        complete
    }

    pub fn aim(&self, combat: &Combat, view: &mut View, aspect: f32, fraction: f32) {
        let delta = combat.fighters[0].position(fraction) - self.eye;
        view.eye = self.eye;
        view.look = delta.normalize();
        view.right = view.look.cross(Vec3::Y).normalize_or(self.forward);
        view.up = view.right.cross(view.look);
        let width = if self.dogfight {
            52.
        } else {
            [25., 40., 51.][combat.fighters.len() - 1]
        };
        let span = width / aspect.min(1.85);
        view.tan = (span / delta.length()).hypot(0.045_f32.min(38. / delta.length()));
    }

    pub fn jets(combat: &Combat) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        combat
            .fighters
            .iter()
            .map(|bot| (bot.jet.position, bot.jet.pose.velocity))
    }

    #[cfg(test)]
    pub fn sound(&self, combat: &Combat) -> [f32; 4] {
        let jet = combat.fighters[0].jet;
        let delta = self.eye - jet.position;
        let velocity = jet.pose.velocity;
        let until = delta.dot(velocity) / velocity.length_squared();
        let distance = (delta - velocity * until).length();
        [self.pass as f32, until, distance, jet.pose.airspeed]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acoustics::{
        Objects,
        propagation::{Air, History},
    };
    use crate::view::Rig;
    use std::sync::LazyLock;
    use strata_engine::math::{Vec2, Vec3Swizzles};

    static SEA: LazyLock<Terrain> = LazyLock::new(Terrain::generate);

    #[test]
    fn the_world_solver_receives_three_independent_shocks_and_water_returns() {
        let mut combat = Combat::default();
        let mut show = Airshow::start(&mut combat, 3, false, 2);
        let mut histories: [History; BANDITS] = Default::default();
        let mut booms = [0; BANDITS];
        let objects = Objects::default();
        let mut view = Rig::default().view(show.eye, 1.78, 8, 1.);
        for tick in 0..480 {
            show.step(&mut combat, 1. / 120., &SEA, Vec3::ZERO);
            if tick % 2 != 0 {
                continue;
            }
            show.aim(&combat, &mut view, 1.78, 1.);
            let air = Air {
                time: combat.time,
                eye: view.eye,
                listener: Vec3::ZERO,
                speed: 340.,
                wind: Vec3::ZERO,
            };
            for (i, jet) in combat.engines().enumerate() {
                let data = histories[i].render(&air, Some(jet), &objects, &view, &SEA, true);
                assert!(data.iter().all(|v| v.is_finite()));
                if (jet.position - view.eye).dot(jet.velocity) < 0. {
                    assert!(data.iter().all(|v| *v == 0.));
                }
                if data[crate::acoustics::POINT_SIZE + 3] > 1. {
                    assert!(data[3] > 0. && data[8] > 0.);
                    assert!(
                        Vec3::from_slice(&data[5..8]).length() > Vec3::from_slice(&data).length()
                    );
                    booms[i] += 1;
                }
            }
        }
        assert_eq!(booms, [1; BANDITS]);
    }

    #[test]
    fn a_deck_gimbal_tracks_the_rendered_lead_until_every_jet_has_passed() {
        for count in 1..=3 {
            let mut combat = Combat::default();
            let mut show = Airshow::start(&mut combat, count, false, 0);
            let rig = Rig::default();
            let mut matrices = [0.; BANDITS * 16];
            for pass in 0..5 {
                let eye = show.eye;
                assert_eq!(carrier::height(eye.xz()), Some(carrier::DECK));
                assert!(show.sound(&combat)[1] > 3.);
                let mut crossed = false;
                for tick in 0..1000 {
                    let fraction = (tick % 5) as f32 * 0.25;
                    let mut view = rig.view(eye, 1.78, 8, fraction);
                    show.aim(&combat, &mut view, 1.78, fraction);
                    let models = combat.models(&mut matrices, Vec3::ZERO, fraction);
                    let lead = models[0].unwrap().0;
                    let delta = lead - eye;
                    assert_eq!(view.eye, eye);
                    assert!(
                        view.project(delta, 1.78)
                            .abs_diff_eq(Vec2::splat(0.5), 0.0001)
                    );
                    assert!(view.right.y.abs() < 1e-6);
                    assert!(delta.length() * view.tan < 50.);
                    for (jet, _) in models.into_iter().flatten() {
                        let screen = view.project(jet - eye, 1.78);
                        assert!(
                            (screen - 0.5).abs().max_element() < 0.5,
                            "{pass} {tick} {screen}"
                        );
                        assert_eq!(SEA.surface(jet.xz()), 0.);
                        assert!(jet.y < carrier::DECK);
                    }
                    if tick % 6 == 0 {
                        for i in 1..=delta.length() as usize {
                            let p = eye + view.look * i as f32;
                            assert!(
                                carrier::height(p.xz()).is_none_or(|h| h < p.y),
                                "pass {pass} blocked at {p}"
                            );
                        }
                    }
                    crossed |= delta.length() < 70.;
                    let last = Airshow::jets(&combat)
                        .map(|(p, _)| (p - eye).dot(show.forward))
                        .fold(f32::INFINITY, f32::min);
                    if show.step(&mut combat, 1. / 120., &SEA, Vec3::ZERO) {
                        assert!(crossed && last > 635.);
                        assert_ne!(eye, show.eye);
                        break;
                    }
                }
                assert_eq!(show.pass, pass + 1);
            }
        }
    }
}

use super::{
    AIR, Combat, Kind, Missile, Weapons, deck,
    fighter::{BANDITS, Display, Engagement, Fighter},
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
    next_seed: Option<u32>,
    pub fired: [bool; 2],
    pub launcher: Option<usize>,
    pub gun_report: Option<(Vec3, f32)>,
    rail_report: Option<(Vec3, f32)>,
    subject: usize,
    wreck_focus: f32,
    wreck: Option<usize>,
}

impl Weapons {
    pub fn showcase_audio(&self, show: &Airshow) -> ([f32; 5], [Option<Vec3>; 3]) {
        let motor = self
            .shots
            .iter()
            .filter(|s| s.impact.is_none())
            .max_by(|a, b| a.power().total_cmp(&b.power()));
        let impact = self
            .shots
            .iter()
            .filter_map(|s| s.impact.map(|(_, age)| (s.position, age)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        (
            [
                show.gun_report.map_or(0., |(_, time)| time),
                self.combat.time,
                motor.map_or(0., Missile::power),
                show.rail_report.map_or(0., |(_, time)| time),
                impact.map_or(-1., |(_, age)| age),
            ],
            [
                motor.map(|s| s.position),
                show.rail_report
                    .filter(|(_, t)| self.combat.time - t < 0.5)
                    .map(|(p, _)| p),
                impact.map(|(p, _)| p),
            ],
        )
    }
}

impl Airshow {
    pub fn display(combat: &mut Combat, count: usize, pass: u32) -> Self {
        let show = Self::start(combat, count, false, pass);
        let routine =
            [Display::Fan, Display::Roll, Display::Fast, Display::Climb][pass as usize % 4];
        for (i, bot) in combat.fighters.iter_mut().enumerate() {
            bot.display = Some(routine);
            let lift = match routine {
                Display::Roll => 69. + 5. * i as f32,
                Display::Climb => 23.,
                _ => 0.,
            };
            bot.jet.position.y += lift;
            bot.previous = bot.jet;
        }
        show
    }

    fn camera(pass: u32, dogfight: bool) -> Self {
        let mount = MOUNTS[pass as usize % MOUNTS.len()];
        Self {
            pass,
            eye: deck(0) + carrier::rotate(mount),
            forward: carrier::rotate(if pass % 4 < 2 { Vec3::NEG_Z } else { Vec3::Z }),
            dogfight,
            next_seed: None,
            fired: [false; 2],
            launcher: None,
            gun_report: None,
            rail_report: None,
            subject: 0,
            wreck_focus: 0.,
            wreck: None,
        }
    }

    pub fn duel(combat: &mut Combat, seed: u32) -> Self {
        let mut state = seed;
        let mut roll = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 8) as f32 / 16777216.
        };
        let pass = (roll() * MOUNTS.len() as f32) as u32;
        let mut show = Self::camera(pass, true);
        *combat = Combat::default();
        let outward = carrier::rotate(Vec3::X) * MOUNTS[pass as usize].x.signum();
        let heading = show.forward.x.atan2(-show.forward.z);
        let low = seed.count_ones().is_multiple_of(2);
        let bearing = heading + (roll() - 0.5) * if low { 0.025 } else { 0.52 };
        let axis = Vec3::new(bearing.sin(), 0., -bearing.cos());
        let center = (show.eye + outward * (140. + 310. * roll()) - axis * (380. + 510. * roll()))
            .with_y(250. + 380. * roll());
        let separation = roll();
        let offset_angle = roll() - 0.5;
        let first = usize::from(roll() < 0.5);
        let crossing = roll() < 0.35;
        let gap = if crossing {
            1450. + separation * 510.
        } else {
            330. + separation * 660.
        };
        let angle = offset_angle
            * if low {
                0.035
            } else if crossing {
                0.45
            } else {
                1.3
            };
        for id in 0..2 {
            let sign = if id == first { 1. } else { -1. };
            let offset = axis * (sign * gap * 0.5) + outward * ((roll() - 0.5) * 240.);
            let mut position = center + offset + Vec3::Y * ((roll() - 0.5) * 145.);
            if low {
                let along = if crossing {
                    sign * gap * 0.5
                } else if id == first {
                    -175.
                } else {
                    -175. - gap
                };
                let lane = if id == first { 51. } else { 104. };
                position = (show.eye + outward * lane + axis * along).with_y(if id == first {
                    11. + separation * 6.
                } else {
                    29. + separation * 12.
                });
            }
            let course = bearing
                + sign * angle
                + (roll() - 0.5) * if low { 0.025 } else { 0.22 }
                + if crossing && id == first {
                    std::f32::consts::PI
                } else {
                    0.
                };
            let mut bot = Fighter::airborne(id, position, course, 185. + roll() * 95., false);
            bot.pilot(
                roll(),
                0.12 + roll() * 0.95,
                if roll() < 0.5 { -1. } else { 1. },
                id != first,
            );
            combat.fighters.push(bot);
        }
        show.subject = usize::from(
            combat.fighters[1].jet.position.distance(show.eye)
                < combat.fighters[0].jet.position.distance(show.eye),
        );
        show.next_seed = Some(state);
        show
    }

    pub fn start(combat: &mut Combat, count: usize, dogfight: bool, pass: u32) -> Self {
        let mount = MOUNTS[pass as usize % MOUNTS.len()];
        let show = Self::camera(pass, dogfight);
        let eye = show.eye;
        let forward = show.forward;
        let heading = forward.x.atan2(-forward.z);
        let speed = [235., 255., 390., 214.][pass as usize % MOUNTS.len()];
        let side = carrier::rotate(Vec3::X) * mount.x.signum();
        let start = eye + side * 63. - forward * (speed * 3.2);
        let count = if dogfight { 2 } else { count.clamp(1, BANDITS) };
        *combat = Combat::default();
        for id in 0..count {
            let (position, speed) = if dogfight {
                let trail = (id ^ (pass as usize & 1)) as f32;
                (
                    start.with_y(230. + trail * 6.) - forward * (trail * 360.),
                    215. + trail * 30.,
                )
            } else {
                let offset = [0., 16., -16.][id];
                let position = start + side * offset - forward * [0., 16., 24.][id];
                (position.with_y([8., 12., 15.][id]), speed)
            };
            let mut fighter = Fighter::airborne(id, position, heading, speed, !dogfight);
            fighter.showcase(dogfight && id != (pass as usize & 1), side);
            combat.fighters.push(fighter);
        }
        show
    }

    pub fn step(&mut self, combat: &mut Combat, dt: f32, terrain: &Terrain, wind: Vec3) -> bool {
        combat.time += dt;
        let pair = [combat.fighters[0].jet, combat.fighters.last().unwrap().jet];
        let attack = self.dogfight && combat.fighters.iter().all(|bot| bot.health > 0.);
        for (id, bot) in combat.fighters.iter_mut().enumerate() {
            let mut target = bot.jet;
            if self.dogfight {
                target = pair[1 - id];
            } else {
                target.position += self.forward * 1800.;
            }
            if let Some(mut round) = bot.step(&Engagement {
                dt,
                time: combat.time,
                player: target,
                threats: if self.dogfight { &pair } else { &[] },
                terrain,
                wind,
                attack,
            }) {
                round.opponent = Some(1 - id);
                if self
                    .gun_report
                    .is_none_or(|(_, time)| combat.time - time >= 0.08)
                {
                    self.gun_report = Some((round.position, combat.time));
                }
                combat.rounds.push(round);
            }
        }
        combat.advance_fire(dt, terrain, wind, false, false);
        if self.dogfight {
            let fighters = &combat.fighters;
            if self.wreck.is_none() {
                self.wreck = fighters.iter().position(|bot| bot.health <= 0.);
            }
            if self.wreck.is_some() {
                self.wreck_focus = (self.wreck_focus + dt / 0.95).min(1.);
            } else {
                let current = fighters[self.subject].jet.position - self.eye;
                let other = fighters[1 - self.subject].jet.position - self.eye;
                if current.normalize().dot(other.normalize()) > 0.62
                    && other.length() < current.length() * 0.88
                {
                    self.subject = 1 - self.subject;
                }
            }
        }
        let complete = if self.dogfight {
            combat.time >= 150.
                || combat
                    .fighters
                    .iter()
                    .any(|bot| bot.impact.is_some_and(|(_, age)| age > 2.))
        } else if combat.fighters[0].display.is_some() {
            combat.time
                > if matches!(combat.fighters[0].display, Some(Display::Fast)) {
                    5.2
                } else {
                    7.6
                }
        } else {
            combat
                .fighters
                .iter()
                .all(|bot| (bot.jet.position - self.eye).dot(self.forward) > 640.)
        };
        if complete {
            *self = match self.next_seed {
                Some(seed) => Self::duel(combat, seed),
                None if combat.fighters[0].display.is_some() => {
                    Self::display(combat, combat.fighters.len(), self.pass.wrapping_add(1))
                }
                None => Self::start(
                    combat,
                    combat.fighters.len(),
                    self.dogfight,
                    self.pass.wrapping_add(1),
                ),
            };
        }
        complete
    }

    pub fn ordnance(
        &mut self,
        weapons: &mut Weapons,
        station: Vec3,
        dt: f32,
        terrain: &Terrain,
        wind: Vec3,
    ) {
        if !self.dogfight {
            return;
        }
        let combat = &mut weapons.combat;
        if combat.time == 0. {
            weapons.shots.clear();
            weapons.launched = 0;
            return;
        }
        for missile in &weapons.shots {
            if missile.impact.is_none()
                && !missile.decoyed
                && missile.contact.is_some()
                && let Some(kind) = missile.seeker
            {
                combat.fighters[missile.target - AIR].defend(
                    missile.position,
                    missile.velocity,
                    kind,
                    missile.age,
                );
            }
        }
        for bot in &mut combat.fighters {
            if let Some(kit) = &mut bot.countermeasures {
                kit.step(dt, bot.jet, wind, terrain);
            }
        }
        if combat.fighters.iter().all(|bot| bot.health > 0.) {
            let pair = [combat.fighters[0].jet, combat.fighters[1].jet];
            for (id, bot) in combat.fighters.iter_mut().enumerate() {
                let target = 1 - id;
                if !self.fired[id] && bot.missile_lock(pair[target], dt, terrain) {
                    let mut missile = Missile::new(
                        AIR + target,
                        bot.jet.position,
                        bot.jet.pose,
                        station,
                        Vec3::ZERO,
                    );
                    missile.lateral_limit = 15. * 9.81;
                    let line = (pair[target].position - bot.jet.position).normalize_or_zero();
                    missile.seeker = Some(if pair[target].nose().dot(line) > 0.45 {
                        Kind::Flare
                    } else {
                        Kind::Chaff
                    });
                    missile.contact = Some(pair[target]);
                    self.rail_report = Some((missile.position, combat.time));
                    weapons.shots.push(missile);
                    weapons.launched += 1;
                    self.launcher = Some(id);
                    self.fired[id] = true;
                }
            }
        }
        weapons.advance(dt, wind, terrain, |_, _| {});
    }

    pub fn aim(&self, combat: &Combat, view: &mut View, aspect: f32, fraction: f32) {
        view.eye = self.eye;
        let rays = || {
            combat
                .fighters
                .iter()
                .map(|bot| bot.position(fraction) - self.eye)
        };
        let group = self.dogfight || combat.fighters[0].display.is_some();
        let lead = combat.fighters[0].position(fraction) - self.eye;
        view.look = if group {
            rays()
                .map(|v| v.normalize())
                .sum::<Vec3>()
                .normalize_or(self.forward)
        } else {
            lead.normalize()
        };
        let mut focus = 0.;
        let mut subject = lead;
        if self.dogfight {
            let other = combat.fighters[1].position(fraction) - self.eye;
            let separation = lead.normalize().dot(other.normalize());
            let blend = ((0.62 - separation) / 0.56).clamp(0., 1.);
            focus = blend * blend * (3. - 2. * blend);
            if self.subject == 1 {
                subject = other;
            }
            view.look = view
                .look
                .lerp(subject.normalize(), focus)
                .normalize_or(self.forward);
        }
        view.right = view.look.cross(Vec3::Y).normalize_or(self.forward);
        view.up = view.right.cross(view.look);
        if group {
            view.tan = rays()
                .map(|ray| {
                    let horizontal = (ray.dot(view.right).abs() + 16.) / aspect;
                    let vertical = ray.dot(view.up).abs() + 14.;
                    1.28 * horizontal.max(vertical) / ray.dot(view.look).max(1.)
                })
                .fold(if self.dogfight { 0.018 } else { 0.045 }, f32::max);
            if self.dogfight {
                let close = (32. / subject.length()).hypot(0.045).min(0.93);
                view.tan = view.tan.min(0.93) * (1. - focus) + close * focus;
                if let Some(id) = self.wreck {
                    let bot = &combat.fighters[id];
                    let wreck = bot.position(fraction) - self.eye;
                    let follow = self.wreck_focus * self.wreck_focus * (3. - 2. * self.wreck_focus);
                    let impact = bot.impact.map_or(0., |(_, age)| (age * 3.).min(1.));
                    let span = (25. + 60. * impact) / aspect.min(1.);
                    let zoom = (span / wreck.length()).hypot(0.014).min(0.93);
                    view.tan += (zoom - view.tan) * follow;
                    view.look = view
                        .look
                        .lerp(wreck.normalize(), follow)
                        .normalize_or(self.forward);
                    view.right = view.look.cross(Vec3::Y).normalize_or(self.forward);
                    view.up = view.right.cross(view.look);
                }
            }
        } else {
            let span = [25., 40., 51.][combat.fighters.len() - 1] / aspect.min(1.85);
            view.tan = (span / lead.length()).hypot(0.045_f32.min(38. / lead.length()));
        }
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
    fn camera_follows_either_disabled_jet_and_opens_up_on_impact() {
        for id in 0..2 {
            let mut combat = Combat::default();
            let mut show = Airshow::duel(&mut combat, 42);
            combat.fighters[id].health = 0.;
            combat.fighters[id].jet.position.y = 300.;
            for _ in 0..130 {
                show.step(&mut combat, 1. / 120., &SEA, Vec3::ZERO);
            }
            let mut view = Rig::default().view(show.eye, 1.78, 8, 1.);
            show.aim(&combat, &mut view, 1.78, 1.);
            let delta = combat.fighters[id].jet.position - show.eye;
            assert!(view.look.dot(delta.normalize()) > 0.9999);
            let close = view.tan;
            combat.fighters[id].impact = Some((super::super::Strike::Water, 0.5));
            show.aim(&combat, &mut view, 1.78, 1.);
            assert!(view.tan > close);
        }
    }

    #[test]
    fn duels_skim_water_beside_the_carrier_without_clipping() {
        let mut close = 0;
        let mut nearest = f32::INFINITY;
        let mut lowest = f32::INFINITY;
        let mut jump = 0_f32;
        for seed in 1u32..=40 {
            let mut weapons = Weapons::default();
            let mut show = Airshow::duel(&mut weapons.combat, seed.wrapping_mul(0x9e3779b9));
            let mut skim = false;
            for _ in 0..120 * 45 {
                let dt = 1. / 120.;
                if show.step(&mut weapons.combat, dt, &SEA, Vec3::ZERO) {
                    break;
                }
                show.ordnance(&mut weapons, Vec3::new(-5., -1., 0.), dt, &SEA, Vec3::ZERO);
                for bot in &weapons.combat.fighters {
                    if bot.health <= 0. {
                        continue;
                    }
                    let p = bot.jet.position;
                    let height = p.y - super::super::surface(p, &SEA);
                    jump = jump.max((p.y - bot.previous.position.y).abs());
                    assert!(height >= 7.99);
                    if p.y < carrier::DECK {
                        let distance = p.distance(show.eye);
                        nearest = nearest.min(distance);
                        lowest = lowest.min(p.y);
                        skim |= distance < 100.;
                    }
                }
            }
            close += usize::from(skim);
        }
        println!("close {close} nearest {nearest} lowest {lowest} max vertical step {jump}");
        assert!(close >= 10 && jump < 3.);
    }

    #[test]
    fn display_keeps_the_formation_in_frame_and_clear_of_the_deck() {
        for count in 1..=3 {
            let mut combat = Combat::default();
            let mut show = Airshow::display(&mut combat, count, 0);
            let mut inverted = false;
            let mut peak = 0_f32;
            let mut spread = 0_f32;
            for _ in 0..3600 {
                let mut view = Rig::default().view(show.eye, 1.78, 8, 1.);
                show.aim(&combat, &mut view, 1.78, 1.);
                for (id, bot) in combat.fighters.iter().enumerate() {
                    let p = bot.jet.position;
                    let screen = view.project(p - show.eye, 1.78);
                    assert!((screen - 0.5).abs().max_element() < 0.5);
                    assert!(p.y > 5. && carrier::height(p.xz()).is_none_or(|h| p.y > h + 4.));
                    for other in &combat.fighters[..id] {
                        assert!(p.distance(other.jet.position) > 14.);
                        spread = spread.max(p.distance(other.jet.position));
                    }
                    inverted |= (bot.jet.pose.body * Vec3::Y).y < -0.95;
                    peak = peak.max(p.y);
                }
                if show.step(&mut combat, 1. / 120., &SEA, Vec3::ZERO) && show.pass == 4 {
                    break;
                }
            }
            assert_eq!(show.pass, 4);
            assert!(inverted && peak > 400.);
            assert!(count == 1 || spread > 180.);
        }
    }

    #[test]
    fn sustained_duels_trade_cannon_bursts() {
        let mut durations = Vec::new();
        let mut bursts = 0;
        let mut exchanges = 0;
        let mut quiet = 0;
        let mut longest = 0.;
        let mut releases = [0; 2];
        for seed in 1u32..=40 {
            let mut weapons = Weapons::default();
            let mut show = Airshow::duel(&mut weapons.combat, seed.wrapping_mul(0x9e3779b9));
            let mut fired = [0; 2];
            let mut last = [-1.; 2];
            let mut elapsed = 0.;
            for _ in 0..120 * 150 {
                let dt = 1. / 120.;
                if show.step(&mut weapons.combat, dt, &SEA, Vec3::ZERO) {
                    break;
                }
                show.ordnance(&mut weapons, Vec3::new(-5., -1., 0.), dt, &SEA, Vec3::ZERO);
                elapsed = weapons.combat.time;
                for (i, bot) in weapons.combat.fighters.iter().enumerate() {
                    if bot.gun.fired > fired[i] {
                        bursts += usize::from(elapsed - last[i] > 0.3);
                        last[i] = elapsed;
                        fired[i] = bot.gun.fired;
                    }
                    let kit = bot.countermeasures.as_ref().unwrap();
                    releases[0] += kit
                        .decoys
                        .iter()
                        .filter(|d| d.age == 0. && d.kind == Kind::Flare)
                        .count();
                    releases[1] += kit
                        .decoys
                        .iter()
                        .filter(|d| d.age == 0. && d.kind == Kind::Chaff)
                        .count();
                }
                let gap = elapsed - last[0].max(last[1]);
                longest = f32::max(longest, gap);
                if weapons.combat.fighters.iter().any(|b| b.health <= 0.) {
                    break;
                }
            }
            exchanges += usize::from(fired.iter().all(|n| *n > 0));
            quiet += usize::from(fired == [0, 0]);
            durations.push(elapsed);
        }
        durations.sort_by(f32::total_cmp);
        println!(
            "median {:.1}s min {:.1}s max {:.1}s bursts {bursts} two-way {exchanges} silent {quiet} longest gap {longest:.1}s releases {releases:?}",
            durations[20], durations[0], durations[39]
        );
        assert!(durations[20] >= 90.);
        assert!(bursts >= 320 && exchanges >= 20 && quiet < 4);
    }

    #[test]
    fn live_duels_defeat_both_seekers_and_continue_fighting() {
        let mut diverted = [0; 2];
        let mut launches = 0;
        let mut early_kills = 0;
        let mut followups = 0;
        let mut hits = 0;
        for seed in 1u32..=40 {
            let mut weapons = Weapons::default();
            let mut show = Airshow::duel(&mut weapons.combat, seed.wrapping_mul(0x9e3779b9));
            let mut shots_before = None;
            for _ in 0..5759 {
                let dt = 1. / 120.;
                show.step(&mut weapons.combat, dt, &SEA, Vec3::ZERO);
                show.ordnance(&mut weapons, Vec3::new(-5., -1., 0.), dt, &SEA, Vec3::ZERO);
                let pilots = &weapons.combat.fighters;
                if weapons.shots.iter().any(|s| s.decoyed) {
                    let rounds: u32 = pilots.iter().map(|p| p.gun.fired).sum();
                    shots_before.get_or_insert(rounds);
                }
                if pilots.iter().any(|p| p.health <= 0.) {
                    early_kills += usize::from(weapons.combat.time < 5.);
                    break;
                }
            }
            if let Some(before) = shots_before {
                followups += usize::from(
                    weapons
                        .combat
                        .fighters
                        .iter()
                        .map(|p| p.gun.fired)
                        .sum::<u32>()
                        > before,
                );
            }
            for shot in &weapons.shots {
                launches += 1;
                hits += usize::from(shot.connected());
                if shot.decoyed {
                    assert!(!shot.connected());
                    diverted[usize::from(shot.seeker == Some(Kind::Chaff))] += 1;
                }
            }
        }
        println!(
            "{launches} launches, {hits} hits, diversions [flare, chaff] {diverted:?}, {early_kills} early kills, {followups} gun followups"
        );
        assert!(diverted.iter().all(|&n| n > 0));
        assert!(hits < launches / 2);
        assert!(early_kills < 10 && followups > 0);
    }

    #[test]
    fn independent_pilots_can_both_attack_and_win() {
        let mut wins = [0; 2];
        let mut guns = [0; 2];
        let mut launches = [0; 2];
        let mut longest_stalemate = 0;
        let mut exchanges = 0;
        let mut openings = std::collections::HashSet::new();
        for seed in 1u32..=20 {
            let mut weapons = Weapons::default();
            let mut show = Airshow::duel(&mut weapons.combat, seed.wrapping_mul(0x9e3779b9));
            openings.insert(weapons.combat.fighters[0].jet.position.x.to_bits());
            let mut stale = 0;
            for _ in 0..2879 {
                let dt = 1. / 120.;
                show.step(&mut weapons.combat, dt, &SEA, Vec3::ZERO);
                show.ordnance(&mut weapons, Vec3::new(-5., -1., 0.), dt, &SEA, Vec3::ZERO);
                let pair = &weapons.combat.fighters;
                let line = (pair[1].jet.position - pair[0].jet.position).normalize();
                if pair[0].jet.nose().dot(line) < 0.55 && pair[1].jet.nose().dot(-line) < 0.55 {
                    stale += 1;
                    longest_stalemate = longest_stalemate.max(stale);
                } else {
                    stale = 0;
                }
                if weapons.combat.fighters.iter().any(|bot| bot.health <= 0.) {
                    break;
                }
            }
            exchanges += usize::from(
                weapons
                    .combat
                    .fighters
                    .iter()
                    .enumerate()
                    .all(|(id, bot)| bot.gun.fired > 0 || show.fired[id]),
            );
            for id in 0..2 {
                let bot = &weapons.combat.fighters[id];
                assert!(bot.jet.position.is_finite());
                guns[id] += usize::from(bot.gun.fired > 0);
                launches[id] += usize::from(show.fired[id]);
                wins[id] += usize::from(weapons.combat.fighters[1 - id].health <= 0.);
            }
        }
        println!(
            "wins {wins:?}, gun engagements {guns:?}, launches {launches:?}, exchanges {exchanges}, longest stalemate {}s",
            longest_stalemate as f32 / 120.
        );
        assert_eq!(openings.len(), 20);
        assert!(exchanges > 0);
        assert!(longest_stalemate < 120 * 10);
        assert!(wins.into_iter().chain(guns).chain(launches).all(|n| n > 0));
    }

    #[test]
    fn each_dogfight_releases_a_guided_missile_and_clears_it_on_reset() {
        let mut weapons = Weapons::default();
        let mut show = Airshow::start(&mut weapons.combat, 2, true, 0);
        for pass in 0..4 {
            let mut powered = false;
            let mut hit = false;
            for _ in 0..3000 {
                let dt = 1. / 120.;
                let reset = show.step(&mut weapons.combat, dt, &SEA, Vec3::ZERO);
                show.ordnance(&mut weapons, Vec3::new(-5., -1., 0.), dt, &SEA, Vec3::ZERO);
                if reset {
                    break;
                }
                if let Some(shot) = weapons.shots.first() {
                    powered |= shot.power() > 0.;
                    hit |= shot.connected();
                }
            }
            assert!(powered && hit, "pass {pass}: powered {powered}, hit {hit}");
            assert!(weapons.shots.is_empty());
            assert!(show.launcher.is_none());
        }
    }

    #[test]
    fn dogfight_alternates_attackers_and_resolves_live_rounds() {
        let mut combat = Combat::default();
        for pass in 0..2 {
            let mut show = Airshow::start(&mut combat, 2, true, pass);
            let mut tracer = false;
            for _ in 0..600 {
                show.step(&mut combat, 1. / 120., &SEA, Vec3::ZERO);
                tracer |= combat.rounds.iter().any(|r| r.tracer);
            }
            assert!(tracer);
            assert!(combat.fighters[1 - pass as usize].gun.fired > 0);
            assert!(combat.fighters[pass as usize].health < 100.);
            assert!(combat.fighters[pass as usize].health > 0.);
        }
    }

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

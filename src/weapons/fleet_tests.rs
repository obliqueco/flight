use super::{
    fleet::{FIELDS, HEADER, HOSTILES, ZONE},
    *,
};
use crate::{carrier::FLEET, view::Rig};
use std::sync::LazyLock;

static MAP: LazyLock<Terrain> = LazyLock::new(|| {
    let mut terrain = Terrain::generate();
    terrain.hostiles = true;
    terrain
});
const DT: f32 = 1. / 120.;
const ALPHA: usize = 2;

fn place(track: &mut Track, p: Vec3) {
    track.sector = (p.xz() / PERIOD).round();
    track.pos = p - origin(track);
}

/// A jet south of a hostile carrier, heading north toward it.
fn patrol(session: Session, range: f32, height: f32) -> (Weapons, Track, Pose) {
    let mut w = Weapons::default();
    w.loadout(true);
    w.combat.fleet.begin(session);
    let mut track = Track::default();
    place(
        &mut track,
        deck(ALPHA).with_y(height) + Vec3::new(0., 0., range),
    );
    let pose = Pose {
        velocity: Vec3::NEG_Z * 200.,
        airspeed: 200.,
        ..Pose::default()
    };
    (w, track, pose)
}

fn hold(w: &mut Weapons, track: &Track, pose: Pose, seconds: f32, mut check: impl FnMut(&Weapons)) {
    for _ in 0..(seconds / DT) as usize {
        w.step(DT, track, pose, Vec3::ZERO, &MAP, |_, _| {});
        check(w);
    }
}

fn cues(w: &Weapons, track: &Track, pose: Pose) -> Vec<f32> {
    let mut rig = Rig::default();
    rig.advance(0., pose);
    let view = rig.view(track.pos, 1.6, 0, 1.);
    let mut out = Vec::new();
    w.combat
        .cues(&view, 1.6, origin(track), &MAP, Vec3::ZERO, &mut out);
    out.split_off(out.len() - FLEET_CUES)
}

#[test]
fn only_a_war_puts_hostile_ships_and_aircraft_in_the_world() {
    for session in [Session::Practice, Session::Peace] {
        let (mut w, track, pose) = patrol(session, 3000., 600.);
        hold(&mut w, &track, pose, 20., |w| {
            assert!(w.combat.fighters.is_empty() && w.combat.rounds.is_empty());
            assert_eq!(w.threat_cues(), [0.; 4]);
        });
        assert_eq!(w.combat.catapult(), [0., -1., 0., -1.]);
        let states: Vec<_> = cues(&w, &track, pose)[HEADER..]
            .chunks(FIELDS)
            .map(|ship| ship[0])
            .collect();
        let ours = f32::from(session == Session::Peace);
        assert_eq!(states, [ours, ours, 0., 0.]);
    }
    let mut quiet = Terrain::generate();
    for ship in FLEET.iter().filter(|ship| ship.hostile) {
        let site = carrier::SITES[ship.site];
        assert_eq!(quiet.surface_in(site, ship.sector), 0.);
        quiet.hostiles = true;
        assert_eq!(quiet.surface_in(site, ship.sector), carrier::DECK);
        quiet.hostiles = false;
    }
}

#[test]
fn a_jet_waits_on_deck_until_the_border_is_crossed_then_leaves_by_catapult() {
    let (mut w, mut track, pose) = patrol(Session::War, ZONE + 1000., 600.);
    hold(&mut w, &track, pose, 10., |w| {
        assert_eq!(w.combat.fighters.len(), 1);
        assert!(w.combat.launching().is_none());
    });
    let spot = w.combat.fighters[0].jet.position;
    assert!(carrier::height_in(spot.xz() + Vec2::Y * PERIOD, Vec2::NEG_Y, true).is_some());
    assert_eq!(spot.y, carrier::DECK + 2.6);

    place(
        &mut track,
        deck(ALPHA).with_y(600.) + Vec3::Z * (ZONE - 200.),
    );
    let mut last = spot;
    let mut edge = 0.;
    let mut furthest: f32 = 0.;
    let mut shuttle: f32 = 0.;
    hold(&mut w, &track, pose, 14., |w| {
        let bot = &w.combat.fighters[0];
        let p = bot.jet.position;
        assert!(p.distance(last) <= bot.jet.pose.airspeed * DT + 0.01);
        last = p;
        let above_deck = surface(p, &MAP) == carrier::DECK;
        if above_deck {
            // The nose may start to rise over the last few metres of deck.
            assert!((spot.y..spot.y + 1.).contains(&p.y), "{p}");
            assert!(bot.gear > 0.9);
            edge = bot.jet.pose.airspeed;
        }
        assert!(p.y > surface(p, &MAP) + 2.);
        furthest = furthest.max(spot.z - p.z);
        if above_deck && bot.launch.is_some() {
            assert_eq!(w.combat.catapult()[1], ALPHA as f32);
            shuttle = shuttle.max(w.combat.catapult()[2]);
        }
    });
    assert!((85.0..100.).contains(&edge), "bow speed {edge}");
    assert!(shuttle > 100. && furthest > 600.);
    let bot = &w.combat.fighters[0];
    assert!(bot.launch.is_none() && bot.gear == 0. && bot.jet.position.y > 150.);
}

#[test]
fn hostiles_hold_fire_outside_their_airspace() {
    let (mut w, track, pose) = patrol(Session::War, ZONE + 300., 600.);
    hold(&mut w, &track, pose, 25., |w| {
        assert_eq!(w.threat_cues(), [0.; 4]);
        assert!(w.combat.rounds.is_empty());
    });
    assert_eq!(cues(&w, &track, pose)[1], -1.);
}

#[test]
fn the_ship_warns_then_fires_a_missile_that_clears_its_deck_and_connects() {
    let (mut w, track, pose) = patrol(Session::War, 4000., 700.);
    let mut phases = Vec::new();
    let mut hit = false;
    hold(&mut w, &track, pose, 14., |w| {
        let [phase, source, ..] = w.threat_cues();
        if phase > 0. && phases.last() != Some(&phase) && !hit {
            assert!(source >= BANDITS as f32);
            phases.push(phase);
        }
        if let Some(shot) = &w.threat.missile {
            match shot.impact {
                Some((Strike::Player, _)) => hit = true,
                Some((other, _)) => panic!("launch hit {other:?}"),
                None => {}
            }
        }
    });
    assert!(hit && w.combat.health < 100.);
    assert_eq!(phases, [1., 2., 3.]);
    assert_eq!(cues(&w, &track, pose)[1], ALPHA as f32);
}

#[test]
fn deck_guns_track_a_close_pass_and_leave_distant_jets_alone() {
    for (range, fires) in [(1100., true), (2600., false)] {
        let (mut w, track, mut pose) = patrol(Session::War, range, 300.);
        pose.velocity = Vec3::X * 0.1;
        let mut rounds = 0;
        hold(&mut w, &track, pose, 6., |w| {
            rounds = rounds.max(w.combat.rounds.len());
        });
        assert_eq!(rounds > 10, fires, "{rounds} rounds at {range} m");
        if fires {
            assert!(w.combat.health < 100.);
        }
    }
}

#[test]
fn two_kites_disable_a_carrier_and_our_own_ships_cannot_be_locked() {
    let (mut w, track, pose) = patrol(Session::War, 2500., 400.);
    assert!(!w.combat.fleet.lockable(0) && !w.combat.fleet.lockable(1));
    for expected in [2., 3.] {
        assert!(w.combat.fleet.lockable(ALPHA));
        let mut shot = Missile::new(
            ALPHA,
            origin(&track) + track.pos,
            pose,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        shot.section = 1;
        w.shots.push(shot);
        for _ in 0..1200 {
            w.advance(DT, Vec3::ZERO, &MAP, |_, _| panic!());
        }
        assert_eq!(
            w.shots.last().unwrap().impact.unwrap().0,
            Strike::Ship(ALPHA)
        );
        let ship = HEADER + ALPHA * FIELDS;
        assert_eq!(cues(&w, &track, pose)[ship], expected);
    }
    assert!(!w.combat.fleet.lockable(ALPHA));
    hold(&mut w, &track, pose, 20., |w| {
        assert!(w.combat.fighters.is_empty() && w.threat.missile.is_none());
    });
    assert!(w.combat.fleet.lockable(ALPHA + 1));
}

#[test]
fn a_disabled_carrier_loses_the_jet_waiting_on_its_deck() {
    let (mut w, track, pose) = patrol(Session::War, ZONE + 500., 400.);
    hold(&mut w, &track, pose, 1., |_| {});
    w.combat.fleet.strike(ALPHA);
    w.combat.fleet.strike(ALPHA);
    hold(&mut w, &track, pose, 1., |_| {});
    assert!(w.combat.fighters[0].impact.is_some());
    assert_eq!(w.combat.catapult()[1], -1.);
}

#[test]
fn fighters_scramble_in_turn_pursue_then_go_home_when_the_intruder_leaves() {
    let (mut w, mut track, pose) = patrol(Session::War, 6000., 900.);
    let mut airborne = 0;
    hold(&mut w, &track, pose, 60., |w| {
        let on_deck = w
            .combat
            .fighters
            .iter()
            .filter(|b| b.launch.is_some())
            .count();
        assert!(on_deck <= 1);
        airborne = airborne.max(w.combat.fighters.len());
        w.combat.fighters.iter().for_each(|bot| {
            let p = bot.jet.position;
            assert!(p.is_finite() && p.y > surface(p, &MAP) + 2.);
        });
    });
    assert_eq!(airborne, BANDITS);
    let before = cues(&w, &track, pose)[HEADER + ALPHA * FIELDS + 7];
    place(
        &mut track,
        deck(ALPHA).with_y(900.) + Vec3::Z * (ZONE + 3000.),
    );
    w.threat = Default::default();
    hold(&mut w, &track, pose, 40., |w| {
        assert!(w.combat.fighters.iter().all(|bot| bot.recall.is_some()));
    });
    for bot in &w.combat.fighters {
        assert!(bot.jet.position.xz().distance(deck(ALPHA).xz()) < 4500.);
    }
    place(
        &mut track,
        deck(ALPHA).with_y(900.) + Vec3::Z * (ZONE + 6000.),
    );
    hold(&mut w, &track, pose, 0.1, |_| {});
    assert!(w.combat.fighters.is_empty());
    let after = cues(&w, &track, pose)[HEADER + ALPHA * FIELDS + 7];
    assert_eq!(after, before + BANDITS as f32);
}

#[test]
fn a_new_jet_never_inherits_a_missile_fired_at_the_last_one() {
    let (mut w, track, pose) = patrol(Session::War, 6000., 900.);
    hold(&mut w, &track, pose, 60., |_| {});
    for bot in &mut w.combat.fighters {
        bot.health = 0.;
        bot.impact = Some((Strike::Water, 30.));
    }
    let mut shot = Missile::new(
        AIR,
        track.pos + origin(&track),
        pose,
        Vec3::ZERO,
        Vec3::ZERO,
    );
    shot.velocity = Vec3::Y * 200.;
    w.shots.push(shot);
    hold(&mut w, &track, pose, 9., |w| {
        assert!(w.combat.fighters[0].health == 0.);
    });
    assert!(w.combat.fighters.iter().any(|bot| bot.health > 0.));
}

#[test]
fn the_launch_camera_follows_the_jet_down_the_deck() {
    let (mut w, track, pose) = patrol(Session::War, ZONE - 100., 600.);
    let mut rig = Rig::default();
    rig.advance(0., pose);
    let mut frames = 0;
    hold(&mut w, &track, pose, 9., |w| {
        let Some(bot) = w.combat.launching() else {
            return;
        };
        let mut view = rig.view(track.pos, 1.6, 0, 1.);
        w.follow(&mut view, origin(&track), 1., &MAP);
        let eye = view.eye + origin(&track);
        assert!(eye.y > surface(eye, &MAP) + 1.);
        let p = view.project(bot.jet.position - eye, 1.6);
        assert!(p.distance(Vec2::splat(0.5)) < 0.2, "framed at {p}");
        frames += 1;
    });
    assert!(frames > 500);
    assert_eq!(
        w.cues(&rig.view(track.pos, 1.6, 0, 1.), 1.6, Vec3::ZERO)[13],
        1.
    );
    assert_eq!(HOSTILES, 2);
}

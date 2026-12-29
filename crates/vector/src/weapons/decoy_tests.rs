use super::{decoy::STOCK, gun::AMMO, *};
use crate::terrain::{FIELD_HEIGHT, FIELD_X};
use std::sync::LazyLock;

static MAP: LazyLock<Terrain> = LazyLock::new(Terrain::generate);
const DT: f32 = 1. / 120.;

fn cruise() -> (Weapons, Track, Pose) {
    let mut w = Weapons::default();
    w.loadout(true);
    let mut track = Track::default();
    track.pos = Vec3::Y * 900.;
    let pose = Pose {
        velocity: Vec3::NEG_Z * 210.,
        airspeed: 210.,
        ..Pose::default()
    };
    (w, track, pose)
}

fn tick(w: &mut Weapons, track: &mut Track, pose: Pose) {
    track.pos += pose.velocity * DT;
    w.step(DT, track, pose, Vec3::ZERO, &MAP, |_, _| {});
}

/// Fires at the jet from astern, releases once at 700 m, and reports whether
/// the missile was drawn away and whether the jet was hit.
fn defend(delay: usize, source: usize, kind: Option<Kind>, burner: f32) -> (bool, bool) {
    let (mut w, mut track, pose) = cruise();
    w.combat.burner = burner;
    for _ in 0..delay {
        tick(&mut w, &mut track, pose);
    }
    let p = track.pos + Vec3::Z * 1200.;
    let mut shot = Missile::new(AIR + BANDITS, p, pose, Vec3::ZERO, Vec3::ZERO);
    shot.contact = Some(w.combat.player);
    w.threat.engage(source, shot);
    let mut released = false;
    let mut fooled = false;
    for _ in 0..1500 {
        tick(&mut w, &mut track, pose);
        let Some(shot) = &w.threat.missile else { break };
        if !released && shot.position.distance(track.pos) < 700. {
            released = true;
            if let Some(kind) = kind {
                assert!(w.release(kind, &track, &MAP));
            }
        }
        if w.decoyed > 0. {
            fooled = true;
            assert_eq!(w.threat_cues(), [0.; 4]);
        }
    }
    (fooled, w.combat.health < 100.)
}

fn drawn(source: usize, kind: Kind, burner: f32) -> usize {
    (0..60)
        .filter(|&i| {
            let (fooled, hit) = defend(i, source, Some(kind), burner);
            assert_ne!(fooled, hit, "a missile either follows the decoy or the jet");
            fooled
        })
        .count()
}

#[test]
fn flares_draw_heat_seekers_and_work_best_out_of_afterburner() {
    assert_eq!(defend(0, 0, None, 0.), (false, true));
    let dry = drawn(0, Kind::Flare, 0.);
    let burning = drawn(0, Kind::Flare, 1.);
    assert!(dry > 45, "{dry} of 60 without afterburner");
    assert!((10..40).contains(&burning), "{burning} of 60 burning");
    assert_eq!(drawn(0, Kind::Chaff, 0.), 0);
}

#[test]
fn chaff_draws_ship_missiles_and_works_best_across_the_beam() {
    let astern = drawn(BANDITS, Kind::Chaff, 0.);
    assert!((10..40).contains(&astern), "{astern} of 60 along the beam");
    assert_eq!(drawn(BANDITS, Kind::Flare, 0.), 0);
    let (_, track, pose) = cruise();
    let jet = Aircraft {
        position: track.pos,
        pose,
    };
    let abeam = Kind::Chaff.chance(jet, 0., track.pos + Vec3::X * 900.);
    let ahead = Kind::Chaff.chance(jet, 0., track.pos - Vec3::Z * 900.);
    assert!(abeam > 0.9 && ahead < 0.4);
}

#[test]
fn each_release_spends_one_and_decoys_burn_out() {
    let (mut w, mut track, pose) = cruise();
    let mut releases = 0;
    for _ in 0..1200 {
        releases += u32::from(w.release(Kind::Flare, &track, &MAP));
        tick(&mut w, &mut track, pose);
        assert!(w.countermeasures.decoys.len() <= 48);
        assert!(
            w.countermeasures
                .decoys
                .iter()
                .all(|d| d.position.is_finite())
        );
    }
    assert_eq!(releases, STOCK);
    assert_eq!(w.support_cues()[..2], [0., STOCK as f32]);
    assert!(w.countermeasures.decoys.is_empty());
    track.pos = Vec3::Y * 3.;
    assert!(!w.release(Kind::Chaff, &track, &MAP));
}

fn spent() -> Weapons {
    let mut w = Weapons::default();
    w.loadout(true);
    w.combat.health = 30.;
    w.station = STATIONS;
    w.combat.gun.fired = AMMO;
    w.countermeasures.flares = 0;
    w.countermeasures.chaff = 3;
    let jet = w.combat.player;
    for _ in 0..4 {
        w.combat.damage.strike(jet, Vec3::new(-3.8, 0.1, 1.6));
    }
    for _ in 0..3 {
        w.combat.damage.strike(jet, Vec3::new(1., 0., 6.));
    }
    assert_eq!(w.combat.damage.packed(), 4 | 3 << 16);
    w
}

fn on_deck() -> Track {
    let mut track = Track::at_carrier(false, false);
    track.gear = 1.;
    track.update(
        0.,
        0.,
        0.,
        carrier::DECK + 2.6,
        Quat::IDENTITY,
        &Terrain::generate(),
    );
    track
}

fn wait(w: &mut Weapons, track: &Track, pose: Pose, seconds: f32) -> Vec<f32> {
    let mut jobs = vec![0.];
    for _ in 0..(seconds / DT) as usize {
        w.step(DT, track, pose, Vec3::ZERO, &MAP, |_, _| {});
        let [_, _, _, job, progress, ..] = w.support_cues();
        assert!((0.0..1.).contains(&progress));
        if jobs.last() != Some(&job) {
            jobs.push(job);
        }
    }
    jobs
}

#[test]
fn a_friendly_deck_or_runway_repairs_and_rearms_in_order() {
    let mut field = Track::at_airfield(false);
    field.gear = 1.;
    field.pos = Vec3::new(FIELD_X, FIELD_HEIGHT + 2.6, 0.);
    for (track, place) in [(on_deck(), 2.), (field, 1.)] {
        let mut w = spent();
        let jobs = wait(&mut w, &track, Pose::default(), 15.);
        assert_eq!(jobs, [0., 1., 2., 3., 4., 0.]);
        assert_eq!(w.combat.health, 100.);
        assert_eq!(w.combat.damage.packed(), 0);
        assert_eq!(w.mounted(), Some(STATIONS));
        assert_eq!(w.combat.gun.fired, 0);
        assert!(w.countermeasures.full());
        assert_eq!(w.support_cues()[6], place);
        assert_eq!(w.on_deck(), place == 2.);
    }
}

#[test]
fn service_needs_a_stopped_jet_at_home() {
    let rolling = Pose {
        velocity: Vec3::NEG_Z * 8.,
        ..Pose::default()
    };
    let mut away = on_deck();
    away.sector = Vec2::NEG_Y;
    let mut above = on_deck();
    above.pos.y += 30.;
    for (track, pose) in [
        (on_deck(), rolling),
        (away, Pose::default()),
        (above, Pose::default()),
    ] {
        let mut w = spent();
        assert_eq!(wait(&mut w, &track, pose, 15.), [0.]);
        assert_eq!(w.combat.health, 30.);
        assert_eq!(w.mounted(), Some(0));
    }
    let mut clean = spent();
    clean.loadout(false);
    let jobs = wait(&mut clean, &on_deck(), Pose::default(), 15.);
    assert_eq!(jobs, [0., 1., 4., 0.]);
}

#[test]
fn a_rearmed_jet_launches_four_more_and_keeps_counting() {
    let (mut w, track, pose) = cruise();
    for i in 0..STATIONS * 2 {
        if i == STATIONS {
            w.station = 0;
        }
        w.target = Some(1);
        w.progress = 1.;
        w.cooldown = 0.;
        assert!(w.launch(&track, pose, Vec3::ZERO, &[Vec3::X; STATIONS]));
        w.shots.last_mut().unwrap().impact = Some((Strike::Ship(1), 2.));
        assert!(w.tracked() <= STATIONS);
        assert_eq!(w.fired(), i + 1);
    }
    let mut rig = crate::view::Rig::default();
    rig.advance(0., pose);
    let cues = w.cues(&rig.view(track.pos, 1.6, 0, 1.), 1.6, Vec3::ZERO);
    assert_eq!([cues[0], cues[8], cues[9]], [8., 8., 8.]);
    assert_eq!(w.fire_groups(&mut [0.; 8], Vec2::ZERO, Vec3::X), 1);
}

#[test]
fn decoys_stay_in_front_of_the_chase_camera_long_enough_to_see() {
    for (kind, frames) in [(Kind::Flare, 60), (Kind::Chaff, 35)] {
        let (mut w, mut track, pose) = cruise();
        assert!(w.release(kind, &track, &MAP));
        for _ in 0..frames {
            tick(&mut w, &mut track, pose);
        }
        let behind = w.countermeasures.decoys[0].position.z - track.pos.z;
        assert!((5.0..22.).contains(&behind), "{kind:?} {behind} m behind");
    }
}

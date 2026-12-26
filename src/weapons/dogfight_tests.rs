use super::*;
use crate::{view::Rig, world::orientation};
use std::sync::LazyLock;

static MAP: LazyLock<Terrain> = LazyLock::new(Terrain::generate);
const DT: f32 = 1. / 120.;
const WIND: Vec3 = Vec3::new(9., 0., 4.);

fn sortie() -> (Weapons, Track, Pose) {
    let mut w = Weapons::default();
    let mut track = Track::default();
    track.pos = Vec3::Y * 487.68;
    let pose = Pose {
        body: orientation(0., 0.009, 0.),
        velocity: Vec3::new(9., 0., -206.),
        airspeed: 210.,
    };
    w.loadout(true);
    w.combat.step(0., &track, pose, &MAP, WIND);
    w.combat.scramble(&MAP);
    (w, track, pose)
}

fn tick(w: &mut Weapons, track: &mut Track, pose: Pose) {
    track.pos += pose.velocity * DT;
    w.step(DT, track, pose, WIND, &MAP, |_, _| {});
}

#[test]
fn engagement_survives_the_five_sector_world_wrap() {
    let (mut w, mut track, pose) = sortie();
    track.sector.y = -2.;
    track.pos.z = -PERIOD * 0.5 + 46.;
    w.combat.step(0., &track, pose, &MAP, WIND);
    w.combat.scramble(&MAP);
    w.combat.trigger = true;
    for _ in 0..25 {
        tick(&mut w, &mut track, pose);
    }
    track.pos.z += PERIOD;
    track.sector.y = 2.;
    tick(&mut w, &mut track, pose);
    let player = w.combat.player.position;
    assert!(w.combat.fighters[0].jet.position.distance(player) < 600.);
    assert!(!w.combat.rounds.is_empty());
    assert!(
        w.combat
            .rounds
            .iter()
            .all(|r| r.position.distance(player) < 250.)
    );
}

#[test]
fn cursor_projects_back_to_the_same_pixel_across_roll_and_aspect() {
    let mut rig = Rig::default();
    rig.advance(
        0.,
        Pose {
            body: orientation(0.8, -0.31, 1.2),
            ..Pose::default()
        },
    );
    for aspect in [1.2, 1.8, 2.4] {
        for camera in [0, 1] {
            let view = rig.view(Vec3::Y * 600., aspect, camera, 1.);
            let start = Vec2::new(0.37, 0.48);
            let cursor = view.aim(aspect, None, start);
            let delta = Vec2::new(0.1, -0.09);
            let moved = view.aim(aspect, Some(cursor), delta);
            assert!(view.project(moved, aspect).abs_diff_eq(start + delta, 1e-5));
        }
    }
}

#[test]
fn lead_cue_matches_a_swept_hit_on_a_fast_crossing_target() {
    let (_, track, pose) = sortie();
    let mut jet = Aircraft {
        position: track.pos,
        pose,
    };
    let mut crossing = Aircraft {
        position: track.pos + Vec3::new(-130., 23., -960.),
        pose: Pose {
            body: orientation(std::f32::consts::FRAC_PI_2, 0., 0.),
            velocity: Vec3::new(227., 4., 0.),
            airspeed: 227.,
        },
    };
    assert!(jet.solution(crossing, WIND).miss > 30.);
    for _ in 0..2 {
        let solution = jet.solution(crossing, WIND);
        jet.pose.body = Quat::from_rotation_arc(Vec3::NEG_Z, solution.direction);
    }
    let prediction = jet.solution(crossing, WIND);
    assert!(prediction.miss < 0.1);
    let mut gun = gun::Gun::default();
    let mut shell = loop {
        if let Some(shell) = gun.step(DT, true, jet, true) {
            break shell;
        }
    };
    loop {
        let start = shell.position;
        assert!(shell.step(DT, WIND));
        crossing.position += crossing.pose.velocity * DT;
        if crossing.struck(start, shell.position, DT) {
            break;
        }
    }
    assert!((shell.age - prediction.time).abs() < 0.02);
}

#[test]
fn light_assist_and_the_shoot_cue_agree_on_near_misses_and_wide_shots() {
    for (error, looking_away, hit) in [
        (0.013, false, true),
        (0.013, true, false),
        (0.026, false, false),
        (0.045, false, false),
    ] {
        let (mut w, mut track, mut pose) = sortie();
        let lead = w.combat.player.solution(w.combat.fighters[0].jet, WIND);
        pose.body =
            Quat::from_rotation_arc(Vec3::NEG_Z, lead.direction) * Quat::from_rotation_x(error);
        w.combat.step(0., &track, pose, &MAP, WIND);
        let player = w.combat.player;
        assert!(player.solution(w.combat.fighters[0].jet, WIND).miss > 5.);
        w.combat.sight = Some(if looking_away {
            Vec3::X
        } else {
            lead.direction
        });
        let mut rig = Rig::default();
        rig.advance(0., pose);
        let view = rig.view(track.pos, 1.6, 0, 1.);
        let mut cues = Vec::new();
        w.combat.cues(&view, 1.6, Vec3::ZERO, &MAP, WIND, &mut cues);
        assert_eq!(cues[13 + 6], f32::from(hit));
        w.combat.trigger = true;
        while w.combat.rounds.is_empty() {
            tick(&mut w, &mut track, pose);
            assert!(w.combat.time < 0.2);
        }
        let shot = (w.combat.rounds[0].velocity - pose.velocity).normalize();
        let correction = player.nose().distance(shot);
        assert!(correction < 0.015);
        if looking_away || error > 0.032 {
            assert!(correction < 0.001);
        }
        for i in 0..120 {
            w.combat.trigger = i < 24;
            tick(&mut w, &mut track, pose);
        }
        assert_eq!(w.combat.fighters[0].health < 100., hit);
    }
}

#[test]
fn sustained_fire_spools_up_stops_on_release_and_cannot_reload_by_switching_loadout() {
    let (mut w, mut track, mut pose) = sortie();
    pose.body = Quat::IDENTITY;
    w.combat.trigger = true;
    for _ in 0..120 {
        tick(&mut w, &mut track, pose);
    }
    assert!((90..=94).contains(&w.combat.gun.fired));
    assert!(
        w.combat
            .rounds
            .iter()
            .any(|r| r.tracer && r.velocity.y < 0.)
    );
    w.loadout(false);
    let count = w.combat.gun.fired;
    for _ in 0..250 {
        tick(&mut w, &mut track, pose);
    }
    assert_eq!(w.combat.gun.fired, count);
    assert!(w.combat.rounds.is_empty());
    w.loadout(true);
    w.combat.trigger = true;
    for _ in 0..720 {
        tick(&mut w, &mut track, pose);
    }
    assert_eq!(w.combat.gun.fired, gun::AMMO);
}

#[test]
fn computed_lead_for_a_crossing_jet_scores_hits_then_a_spinning_wreck_reaches_the_surface() {
    let (mut w, mut track, mut pose) = sortie();
    let mut rig = Rig::default();
    for _ in 0..160 {
        let solution = w.combat.player.solution(w.combat.fighters[0].jet, WIND);
        pose.body = Quat::from_rotation_arc(Vec3::NEG_Z, solution.direction);
        w.combat.trigger = true;
        tick(&mut w, &mut track, pose);
    }
    assert_eq!(w.combat.fighters[0].health, 0.);
    w.combat.trigger = false;
    rig.advance(0., pose);
    let view = rig.view(track.pos, 1.6, 0, 1.);
    let mut cues = Vec::new();
    w.combat.cues(&view, 1.6, Vec3::ZERO, &MAP, WIND, &mut cues);
    assert_eq!(cues.len(), 13 + 8 * BANDITS);
    assert_eq!(cues[8], 1.);
    let mut models = [0.; BANDITS * 16];
    let jets = w.combat.models(&mut models, Vec3::ZERO, 0.5);
    assert!(jets[0].is_some() && models.iter().all(|v| v.is_finite()));
    let body = w.combat.fighters[0].jet.pose.body;
    for _ in 0..50 {
        tick(&mut w, &mut track, pose);
    }
    assert!(body.dot(w.combat.fighters[0].jet.pose.body).abs() < 0.85);
    let mut particles = Vec::new();
    for _ in 0..3600 {
        tick(&mut w, &mut track, pose);
        if w.combat.fighters[0].impact.is_some() {
            break;
        }
    }
    w.particles(&view, Vec3::ZERO, 0.5, WIND, &mut particles);
    assert!(!particles.is_empty() && particles.len() < MAX_EFFECTS);
    assert!(w.combat.fighters[0].impact.is_some());
    assert!(w.combat.models(&mut models, Vec3::ZERO, 1.)[0].is_none());
}

#[test]
fn seeker_selects_the_looked_at_jet_and_the_missile_keeps_tracking_after_unlock() {
    let (mut w, mut track, pose) = sortie();
    w.toggle_lock();
    let bot = &mut w.combat.fighters[1];
    bot.jet.position = track.pos + Vec3::new(-480., 53., -1570.);
    w.combat.sight = Some((bot.jet.position - track.pos).normalize());
    for _ in 0..110 {
        tick(&mut w, &mut track, pose);
    }
    assert_eq!(w.target, Some(AIR + 1));
    assert!(w.launch(&track, pose, Vec3::ZERO, &[Vec3::X * 4.; STATIONS]));
    w.toggle_lock();
    for _ in 0..1200 {
        tick(&mut w, &mut track, pose);
    }
    assert_eq!(w.shots[0].impact.unwrap().0, Strike::Fighter(1));
    assert_eq!(w.combat.fighters[1].health, 0.);
    assert_eq!(w.combat.fighters[0].health, 100.);
}

#[test]
fn patrol_avoids_terrain_separates_and_can_shoot_down_an_unmaneuvering_player() {
    let (mut w, mut track, pose) = sortie();
    let mut separation = f32::MAX;
    for _ in 0..120 * 105 {
        tick(&mut w, &mut track, pose);
        for (i, bot) in w.combat.fighters.iter().enumerate() {
            let p = bot.jet.position;
            assert!(p.y > surface(p, &MAP) + 60.);
            for other in &w.combat.fighters[..i] {
                separation = separation.min(p.distance(other.jet.position));
            }
        }
    }
    assert!(separation > 16., "minimum separation: {separation}");
    let shots: Vec<_> = w.combat.fighters.iter().map(|b| b.gun.fired).collect();
    assert_eq!(w.combat.health, 0., "shots per bot: {shots:?}");
}

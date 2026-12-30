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
    assert_eq!(cues.len(), 13 + 8 * BANDITS + FLEET_CUES);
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

#[test]
fn local_hits_damage_independent_systems_and_repair_clears_them() {
    let (mut w, _, _) = sortie();
    let jet = w.combat.player;
    let damage = &mut w.combat.damage;
    for (point, flags) in [
        ([-5., 0., 3.], 1),
        ([5., 0., 3.], 3),
        ([0., 0., -1.], 7),
        ([0., -1., -5.], 15),
    ] {
        damage.strike(jet, Vec3::from_array(point));
        assert_eq!(damage.detailed() >> 24, flags);
    }
    damage.step(10.);
    assert_eq!(damage.leaks().count(), 1);
    *damage = Default::default();
    assert_eq!(damage.leaks().count(), 0);
    assert_eq!(damage.detailed(), 0);
}

#[test]
fn engine_hits_stay_on_the_struck_side() {
    let (mut w, _, _) = sortie();
    let jet = w.combat.player;
    let damage = &mut w.combat.damage;
    for _ in 0..4 {
        damage.strike(jet, Vec3::new(-1., 0., 6.));
    }
    assert_eq!(damage.engines, [3, 0]);
    assert_eq!(damage.detailed() >> 18, 3);
    assert_eq!(damage.exhaust().count(), 1);
    damage.strike(jet, Vec3::new(1., 0., 6.));
    assert_eq!(damage.engines, [3, 1]);
    assert_eq!(damage.detailed() >> 18, 7);
    assert_eq!(damage.exhaust().count(), 2);
}

#[test]
fn swept_hits_distinguish_engine_and_wings_and_skip_missing_rails() {
    let (mut w, _, _) = sortie();
    let jet = w.combat.player;
    let impact = |x: f32| {
        let point = |z| jet.position + jet.pose.body * Vec3::new(x, 0., z);
        jet.impact(point(12.), point(-10.), 0., [false; 2]).unwrap()
    };
    for _ in 0..3 {
        assert!(w.combat.damage.strike(jet, impact(0.)));
    }
    assert_eq!(w.combat.damage.packed(), 3 << 16);
    for side in [-1., 1.] {
        let hit = impact(side * 3.7);
        for _ in 0..4 {
            assert!(w.combat.damage.strike(jet, hit));
        }
        assert!(!w.combat.damage.strike(jet, hit));
        assert_eq!(w.next_station(), if side < 0. { 1 } else { STATIONS });
    }
    assert_eq!(w.combat.damage.packed(), 0x030404);
    assert_eq!(w.mounted(), Some(0));
    let mut matrices = [0.; 48];
    w.combat.wing_transforms(&mut matrices);
    assert!(
        strata_engine::math::Mat4::from_cols_slice(&matrices[16..])
            .abs_diff_eq(strata_engine::math::Mat4::IDENTITY, 0.001)
    );
    w.combat.damage.step(0.1);
    w.combat.wing_transforms(&mut matrices);
    assert!(matrices[30].abs() > 1.);
}

#[test]
fn wingtip_contact_and_sustained_load_can_sever_panels_without_a_crash() {
    let (mut w, mut track, pose) = sortie();
    track.wing_contact = [true, false];
    w.combat.step(DT, &track, pose, &MAP, WIND);
    assert_eq!(w.combat.damage.missing(), [true, false]);
    track.wing_contact = [false; 2];
    let jet = w.combat.player;
    for _ in 0..3 {
        w.combat.damage.strike(jet, Vec3::new(4., 0., 2.));
    }
    track.lift_newtons = 640_000.;
    w.combat.step(DT, &track, pose, &MAP, WIND);
    assert_eq!(w.combat.damage.missing(), [true, false]);
    for _ in 0..30 {
        w.combat.step(DT, &track, pose, &MAP, WIND);
    }
    assert_eq!(w.combat.damage.missing(), [true, true]);
    assert!(track.contact.is_none());
}

#[test]
fn skin_streaks_use_local_airflow_and_independent_leak_times() {
    let mut combat = Combat::default();
    let body = orientation(1.2, -0.31, 0.64);
    let pose = Pose {
        body,
        velocity: WIND + body * Vec3::new(27., -4., -170.),
        airspeed: 230.,
    };
    combat.preview_damage([1, 3, 0, 0]);
    let [across, aft, left, right] = combat.damage.skin_flow(pose, WIND, false);
    assert!((across + 27.).abs() < 0.001 && (aft - 170.).abs() < 0.001);
    assert_eq!([left, right], [1.5, 4.5]);
    combat.damage.step(2.);
    combat.preview_damage([1, 3, 0, 0]);
    assert_eq!(
        combat.damage.skin_flow(pose, WIND, true),
        [0., 230., 0., 2.5]
    );
    combat.preview_damage([1, 0, 0, 0]);
    let still = Pose {
        airspeed: 0.,
        ..pose
    };
    assert_eq!(combat.damage.skin_flow(still, WIND, true), [0.; 4]);
}

#[test]
fn stationary_sandbox_carries_smoke_aft_and_clears_it_after_repair() {
    let mut track = Track::default();
    track.pos = Vec3::Y * 1500.;
    for airspeed in [0., 110.] {
        let mut combat = Combat::default();
        let pose = Pose {
            body: orientation(0.72, 0., 0.),
            velocity: Vec3::ZERO,
            airspeed,
        };
        let tick = |combat: &mut Combat| {
            combat.step(DT, &track, pose, &MAP, WIND);
            combat.ventilate_preview(DT, WIND);
        };
        combat.preview_damage([0, 2, 3, 0]);
        for _ in 0..30 {
            tick(&mut combat);
        }
        for mist in [true, false] {
            let puff = combat.plumes.iter().find(|p| p.mist == mist).unwrap();
            let local =
                pose.body.conjugate() * (puff.position + puff.axis + WIND * puff.age - track.pos);
            assert!(puff.age > 0.15);
            if mist {
                assert!((local.x - 3.9).abs() < 0.001);
                assert!((local.z - 1.6 - airspeed * puff.age).abs() < 0.001);
            } else {
                assert!((local.x + 1.04).abs() < 0.001);
                assert!(local.z > 7.1 + airspeed * puff.age + 1.);
            }
        }
        combat.preview_damage([0; 4]);
        for _ in 0..72 {
            tick(&mut combat);
        }
        assert!(combat.plumes.is_empty());
    }
}

#[test]
fn plumes_follow_damaged_components_and_wing_mist_dissipates() {
    let (mut w, mut track, pose) = sortie();
    w.combat.fighters.clear();
    w.combat.health = 0.;
    for _ in 0..12 {
        tick(&mut w, &mut track, pose);
    }
    assert!(w.combat.plumes.is_empty());
    let player = w.combat.player;
    w.combat.damage.strike(player, Vec3::new(3.8, 0.1, 1.));
    w.combat.damage.strike(player, Vec3::new(-1., 0., 6.));
    for _ in 0..3 {
        tick(&mut w, &mut track, pose);
    }
    let plumes = &w.combat.plumes;
    assert!(
        plumes
            .iter()
            .any(|p| p.mist && p.position.x > track.pos.x + 3.)
    );
    assert!(plumes.iter().any(|p| !p.mist && p.position.x < track.pos.x));
    for _ in 0..360 {
        tick(&mut w, &mut track, pose);
    }
    assert!(!w.combat.plumes.is_empty());
    assert!(w.combat.plumes.iter().all(|p| !p.mist));
    let mut rig = Rig::default();
    rig.advance(0., pose);
    let mut particles = Vec::new();
    w.particles(
        &rig.view(track.pos, 1.6, 0, 1.),
        Vec3::ZERO,
        0.5,
        WIND,
        &mut particles,
    );
    assert!(particles.iter().any(|p| p[10] == 16.));
    assert!(particles.iter().all(|p| p[10] != 14.));
}

#[test]
fn patrol_warns_before_launch_and_guides_a_real_missile_to_contact() {
    let (mut w, mut track, pose) = sortie();
    let mut phases = Vec::new();
    let mut last = 0.;
    let mut closest = f32::MAX;
    for _ in 0..120 * 90 {
        tick(&mut w, &mut track, pose);
        let [phase, _, _, range] = w.threat_cues();
        if phase != last {
            if phase != 0. {
                phases.push(phase);
            }
            last = phase;
        }
        if phase == 3. {
            closest = closest.min(range);
        }
        if w.threat
            .missile
            .as_ref()
            .is_some_and(|m| matches!(m.impact, Some((Strike::Player, _))))
        {
            assert_eq!(phase, 0.);
            assert!(w.combat.damage.packed() > 0 && w.combat.health < 100.);
            assert_eq!(w.fired(), 0);
            assert!(closest < 30.);
            assert!(phases.windows(3).any(|s| s == [1., 2., 3.]));
            return;
        }
    }
    panic!("no missile hit, phases {phases:?}");
}

#[test]
fn turning_out_of_the_seeker_clears_the_inbound_warning() {
    let (mut w, mut track, mut pose) = sortie();
    let mut angle = 0.;
    let mut launched = false;
    let mut broken = false;
    for _ in 0..120 * 45 {
        if launched {
            angle += 0.40 * DT;
            pose.body = orientation(angle, 0., 1.3);
            pose.velocity = pose.body * Vec3::NEG_Z * 210.;
        }
        tick(&mut w, &mut track, pose);
        if w.threat_cues()[0] == 3. {
            launched = true;
        }
        if let Some(m) = &w.threat.missile {
            assert!(
                !matches!(m.impact, Some((Strike::Player, _))),
                "hit while turning at {angle}"
            );
            if m.contact.is_none() && m.impact.is_none() {
                assert_eq!(w.threat_cues(), [0.; 4]);
                broken = true;
                break;
            }
        }
    }
    assert!(launched && broken);
}

#[test]
fn broken_lock_cancels_launch_and_each_fighter_has_one_rail() {
    let (mut w, track, pose) = sortie();
    let mut models = [0.; BANDITS * 16];
    assert_eq!(
        w.hostile_models(&mut models, Vec3::ZERO, 1.),
        BANDITS as u32
    );
    w.combat.time = 4.;
    w.combat.fighters.truncate(1);
    let jet = &mut w.combat.fighters[0].jet;
    jet.position = track.pos + Vec3::Z * 1800.;
    jet.pose = pose;
    for _ in 0..200 {
        w.threat
            .step(&mut w.combat, &w.countermeasures, &track, &MAP, WIND, DT);
    }
    assert_eq!(w.threat_cues()[0], 2.);
    w.combat.fighters[0].jet.pose.body = Quat::from_rotation_y(std::f32::consts::PI);
    for _ in 0..90 {
        w.threat
            .step(&mut w.combat, &w.countermeasures, &track, &MAP, WIND, DT);
    }
    assert_eq!(w.threat_cues(), [0.; 4]);
    assert!(w.threat.missile.is_none());
    w.combat.fighters[0].jet.pose = pose;
    for _ in 0..270 {
        w.threat
            .step(&mut w.combat, &w.countermeasures, &track, &MAP, WIND, DT);
    }
    assert_eq!(w.threat_cues()[0], 3.);
    assert_eq!(w.hostile_models(&mut models, Vec3::ZERO, 1.), 1);
    for _ in 0..3600 {
        w.threat
            .step(&mut w.combat, &w.countermeasures, &track, &MAP, WIND, DT);
    }
    assert_eq!(w.hostile_models(&mut models, Vec3::ZERO, 1.), 0);
    assert_eq!(w.threat_cues(), [0.; 4]);
}

#[test]
fn traffic_tone_only_reports_closing_near_misses() {
    let (mut w, _, _) = sortie();
    w.combat.fighters.truncate(1);
    let player = w.combat.player;
    for (offset, speed, sign) in [
        (25., -250., 1.),
        (-25., -250., -1.),
        (140., -250., 0.),
        (25., 250., 0.),
    ] {
        let jet = &mut w.combat.fighters[0].jet;
        jet.position = player.position + Vec3::new(offset, 0., 300.);
        jet.pose.velocity = player.pose.velocity + Vec3::Z * speed;
        assert_eq!(w.combat.traffic_alert().map_or(0., f32::signum), sign);
    }
}

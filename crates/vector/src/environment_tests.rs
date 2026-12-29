use crate::terrain::{CELL, SIZE, Terrain};
use strata_engine::math::{Vec2, Vec3};
mod daylight {
    use super::*;
    use strata_engine::world::daylight::*;
    #[test]
    fn hills_shade_the_side_away_from_the_light_across_the_seams() {
        let terrain = Terrain::generate();
        let coast = vec![[0; 2]; SIZE * SIZE];
        let mut shades = Shades::new(&terrain, coast, Vec3::new(0.43, 0.275, -0.86));
        assert_eq!(
            shades.texels[0][0],
            ((24. - terrain.at(0, 0)) * 2.).clamp(0., 255.) as u8
        );
        for key in [
            Vec3::new(0.43, 0.275, -0.86),
            Vec3::new(-0.9, 0.2, -0.3),
            Vec3::new(0.9, 0.2, 0.3),
        ] {
            let key = key.normalize();
            assert_eq!(shades.follow(&terrain, key, true), 0..SIZE);
            let height = |x: i32, z: i32| {
                let wrap = |v: i32| v.rem_euclid(SIZE as i32) as usize;
                terrain.at(wrap(x), wrap(z))
            };
            let (mut wrong, mut dark) = (0, 0);
            for i in 0..4000 {
                let (x, z) = (
                    (i * 7919) % SIZE as i32,
                    (i * 104_729 % 1_000_003) % SIZE as i32,
                );
                // March toward the light and find the highest blocking ray.
                let mut shadow = 0_f32;
                for step in 1..700 {
                    let run = step as f32 * 0.75;
                    let level = key.x.hypot(key.z);
                    let px = x as f32 + run * key.x / level;
                    let pz = z as f32 + run * key.z / level;
                    let rise = run * CELL * key.y / level;
                    shadow = shadow.max(height(px.round() as i32, pz.round() as i32) - rise);
                }
                let found = shades.texels[z as usize * SIZE + x as usize][1] as f32 * 8.;
                dark += u32::from(shadow > height(x, z).max(0.) + 24.);
                wrong += u32::from((found - shadow).abs() > 40.);
            }
            assert!(dark > 100, "{dark} shaded");
            assert!(wrong < 80, "{wrong} of 4000 points differ");
        }
    }

    #[test]
    fn a_moving_light_shares_the_work_between_frames() {
        let terrain = Terrain::generate();
        let start = Vec3::new(0.43, 0.275, -0.86).normalize();
        let mut shades = Shades::new(&terrain, vec![[0; 2]; SIZE * SIZE], start);
        assert_eq!(shades.follow(&terrain, start, false), 0..0);
        let key = Vec3::new(0.5, 0.3, -0.8).normalize();
        let mut rows = 0;
        for _ in 0..2 * SIZE / SWEEP + SIZE / UPLOAD {
            rows += shades.follow(&terrain, key, false).len();
        }
        assert_eq!(rows, SIZE);
        let stepped = shades.texels.clone();
        shades.follow(&terrain, key, true);
        assert!(stepped == shades.texels);
    }
}
mod sea {
    use super::*;
    use crate::{carrier, terrain::FIELD_X, world::Track};
    use strata_engine::math::Quat;
    use strata_engine::world::sea::*;
    #[test]
    fn breakers_cross_the_waterline_and_drain_back_off_the_beach() {
        let (terrain, coast) = Terrain::generate_with_coast();
        let mut sea = Sea::new(0., Vec2::X * 14.);
        sea.set_coast(&coast);
        let edge = (0..200)
            .map(|i| Vec2::new(-(i as f32), -180.))
            .find(|&p| terrain.sample(p) > 0.)
            .unwrap();
        let beach = edge - Vec2::X * 2.;
        let ground = terrain.surface(beach);
        assert!(ground > 0.);
        let mut flooded = false;
        let mut drained = false;
        let mut range = [f32::MAX, f32::MIN];
        for tick in 0..120 {
            sea.time = tick as f32 * 0.1;
            let height = sea.height(beach, &terrain, Vec2::ZERO);
            flooded |= height > ground + 0.1;
            drained |= flooded && height == ground;
            let wave = sea.at(edge + Vec2::X * 17., &terrain, Vec2::ZERO);
            range[0] = range[0].min(wave.level);
            range[1] = range[1].max(wave.level);
            for i in -3..90 {
                let p = edge + Vec2::X * i as f32;
                let here = sea.at(p, &terrain, Vec2::ZERO);
                let next = sea.at(p + Vec2::X * 0.02, &terrain, Vec2::ZERO);
                assert!(here.slope.is_finite() && here.flow.is_finite());
                assert!((next.level - here.level).abs() < 0.1);
            }
        }
        assert!(flooded && drained);
        assert!(range[0] < -0.15 && range[1] > 0.4);
    }

    #[test]
    fn contact_follows_crests_and_troughs_but_not_on_the_runway_or_deck() {
        let terrain = Terrain::generate();
        let mut track = Track::default();
        let mut range = [f32::MAX, f32::MIN];
        for tick in 0..120 {
            track.sea = Sea::new(tick as f32 * 0.1, Vec2::Y * 14.);
            let level = track.sea.at(Vec2::ZERO, &terrain, Vec2::ZERO).level;
            range[0] = range[0].min(level);
            range[1] = range[1].max(level);
            let hit = track.update(0., 0., 0., 2., Quat::IDENTITY, &terrain);
            if level > 0. {
                assert!(hit);
                assert_eq!(track.contact.unwrap().y, level);
            } else if level < -0.5 {
                assert!(!hit);
            }
        }
        assert!(range[0] < -0.5 && range[1] > 0.5);
        for p in [Vec2::new(FIELD_X, 0.), carrier::SITES[0]] {
            assert!(terrain.surface(p) > 0.);
            assert_eq!(
                track.sea.height(p, &terrain, Vec2::ZERO),
                terrain.surface(p)
            );
        }
    }
}
mod storm {
    use super::*;
    use strata_engine::world::storm::{SPAN, Storm, UNIFORMS};
    #[test]
    fn clear_breaks_stop_streaks_and_beads_and_move_with_the_clouds() {
        let mut storm = Storm::new(Vec2::new(0.25, 0.81));
        storm.raindrops = 1000;
        storm.peak_rain = 0.5;
        storm.set(0.86, 0.5, 1., true);
        for p in crate::carrier::SITES {
            storm.focus(p);
            assert_eq!(storm.lens_rain, 0.5);
            assert!(storm.drops(500.) > 0);
        }
        let gap = (1..160)
            .map(|i| Vec2::NEG_Y * (i as f32 * 500.))
            .find(|&p| storm.precipitation(p).x == 0.)
            .unwrap();
        storm.focus(gap);
        assert_eq!(storm.drops(500.), 0);
        assert_eq!(storm.beads(1., 500., 210.), 0);
        storm.steering = Vec2::new(4., 13.);
        storm.advance(200., Vec2::ZERO);
        storm.focus(gap + storm.drift + Vec2::splat(SPAN));
        assert_eq!(storm.drops(500.), 0);
        storm.focus(storm.drift);
        assert!(storm.beads(1., 500., 210.) > 0);
    }

    #[test]
    fn lightning_flashes_twice_at_most_and_ends() {
        let mut storm = Storm::default();
        let terrain = Terrain::generate();
        storm.strike(Vec3::X * 8000., Vec2::X * 3000., &terrain, Vec2::ZERO);
        let mut data = [0.; UNIFORMS];
        let (mut peaks, mut last, mut rising) = (0, 0., false);
        for _ in 0..108 {
            data.fill(0.);
            storm.uniforms(
                &mut data,
                Vec3::X * 8000.,
                Vec3::ZERO,
                Vec2::ZERO,
                Vec2::ZERO,
                0,
            );
            if storm.striking() {
                assert!((data[8] - 11000.).abs() < 1.);
            }
            if data[4] > last && !rising {
                peaks += 1;
            }
            rising = data[4] > last;
            last = data[4];
            storm.advance(1. / 120., Vec2::ZERO);
        }
        assert_eq!(peaks, 2);
        assert!(!storm.striking());
        storm.strike(Vec3::ZERO, Vec2::X, &terrain, Vec2::ZERO);
        storm.advance(0.1, Vec2::X);
        storm.restart();
        assert!(!storm.striking());
        assert_eq!(storm.drift, Vec2::ZERO);
    }
}

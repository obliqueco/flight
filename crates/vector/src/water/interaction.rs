use super::{PERIOD, basin_flow, world_delta};
use crate::visibility::Frustum;
use std::collections::VecDeque;
use strata_engine::math::{DVec2, Vec2, Vec3, Vec3Swizzles};

const FRONTS: usize = 32;
const RETURNS: usize = 48;
const TILES: usize = 8;
const TILE_SIZE: f32 = 5.;
pub const UNIFORMS: usize = 4 * (1 + 2 * FRONTS + RETURNS + TILES * TILES);

struct Wave {
    center: Vec2,
    velocity: Vec2,
    strength: f32,
    age: f32,
}

#[derive(Default)]
pub(super) struct Interaction {
    drift: DVec2,
    fronts: VecDeque<Wave>,
    returns: VecDeque<Wave>,
}

impl Interaction {
    pub fn advance(&mut self, dt: f32, wind: Vec2) {
        self.drift += wind.as_dvec2() * dt as f64;
        self.fronts.retain_mut(|w| {
            w.age += dt;
            w.age < 5.
        });
        self.returns.retain_mut(|w| {
            w.age += dt;
            w.center += w.velocity * dt;
            w.age < 1.
        });
    }

    pub fn front(&mut self, center: Vec2, velocity: Vec2, strength: f32) {
        if self.fronts.len() == FRONTS {
            self.fronts.pop_front();
        }
        self.fronts.push_back(Wave {
            center,
            velocity,
            strength,
            age: 0.,
        });
    }

    pub fn reentry(&mut self, center: Vec2, sector: Vec2, strength: f32) {
        if self.returns.len() == 512 {
            self.returns.pop_front();
        }
        self.returns.push_back(Wave {
            center: center + sector * PERIOD,
            velocity: basin_flow(center, sector).1.xz(),
            strength,
            age: 0.,
        });
    }

    pub fn uniforms(&self, data: &mut [f32], eye: Vec3, sector: Vec2, view: &Frustum) {
        let (header, rows) = data.split_at_mut(4);
        header[..2].copy_from_slice(&self.drift.as_vec2().to_array());
        let (fronts, rest) = rows.split_at_mut(FRONTS * 8);
        let mut visible = fronts.as_chunks_mut::<8>().0.iter_mut();
        for w in &self.fronts {
            let delta = w.center - sector * PERIOD - eye.xz();
            let q = eye.xz() + world_delta(delta);
            let speed = w.velocity.length();
            let extent = 17. + 9. * w.age + speed / 6.;
            if (q - eye.xz()).length_squared() > (610. + extent).powi(2) {
                continue;
            }
            if !view.sphere(Vec3::new(q.x, 0., q.y), extent) {
                continue;
            }
            let axis = w.velocity.normalize_or_zero();
            let row = visible.next().unwrap();
            row.copy_from_slice(&[
                q.x,
                q.y,
                w.age,
                w.strength,
                axis.x,
                axis.y,
                speed,
                1. / speed.max(1.),
            ]);
            header[2] += 1.;
        }
        if eye.y > 32. || self.returns.is_empty() {
            return;
        }
        let (hits, tiles) = rest.split_at_mut(RETURNS * 4);
        let origin = (eye.xz() / TILE_SIZE + 0.5).floor() - (TILES / 2) as f32;
        let mut count = 0;
        for w in self.returns.iter().rev() {
            let q = eye.xz() + world_delta(w.center - sector * PERIOD - eye.xz());
            let tile = q / TILE_SIZE - origin;
            let pad = (0.29 + 1.58 * w.age) / TILE_SIZE;
            if tile.min_element() < -pad || tile.max_element() >= TILES as f32 + pad {
                continue;
            }
            if !view.sphere(Vec3::new(q.x, 0., q.y), 4.) {
                continue;
            }
            let lo = (tile - pad).max(Vec2::ZERO).as_uvec2();
            let hi = (tile + pad).min(Vec2::splat((TILES - 1) as f32)).as_uvec2();
            let bins = (lo.y..=hi.y)
                .flat_map(|y| (lo.x..=hi.x).map(move |x| (y as usize * TILES + x as usize) * 4));
            if bins.clone().any(|i| tiles[i + 3] != 0.) {
                continue;
            }
            for i in bins {
                let slot = tiles[i..i + 4].iter_mut().find(|s| **s == 0.).unwrap();
                *slot = (count + 1) as f32;
            }
            hits[count * 4..count * 4 + 4].copy_from_slice(&[q.x, q.y, w.age, w.strength]);
            count += 1;
            if count == RETURNS {
                break;
            }
        }
        header[3] = count as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use strata_engine::math::Mat4;

    fn snapshot(field: &Interaction, eye: Vec2, sector: Vec2) -> [f32; UNIFORMS] {
        let mut data = [0.; UNIFORMS];
        let eye = Vec3::new(eye.x, 0., eye.y);
        let view = Frustum::new(
            Mat4::from_scale(Vec3::splat(0.01)) * Mat4::from_translation(Vec3::Z * 50. - eye),
        );
        field.uniforms(&mut data, eye, sector, &view);
        data
    }

    #[test]
    fn simultaneous_fronts_survive_tile_crossings_without_repeating_in_other_sectors() {
        let mut field = Interaction::default();
        let a = Vec2::X * (0.5 * PERIOD - 1.);
        field.front(a, Vec2::X * 140., 2.);
        field.front(a + Vec2::X * 3., Vec2::ZERO, 0.4);
        field.front(a + Vec2::X * PERIOD, Vec2::ZERO, 1.);
        field.reentry(a, Vec2::ZERO, 0.63);
        let local = snapshot(&field, a, Vec2::ZERO);
        let across = snapshot(&field, -a, Vec2::X);
        assert_eq!(local[2..4], [2., 1.]);
        assert_eq!(across[2..4], local[2..4]);
        assert_eq!(across[4], local[4] - PERIOD);
        assert_eq!(across[12], local[12] - PERIOD);
        assert_eq!(across[4 + FRONTS * 8], a.x - PERIOD);
        let other = snapshot(&field, a, Vec2::X);
        assert_eq!(other[2..4], [1., 0.]);
    }

    #[test]
    fn return_rings_overlap_in_neighboring_tiles_and_drift_with_the_channel() {
        let mut field = Interaction::default();
        for p in [Vec2::splat(-0.01), Vec2::splat(0.01)] {
            field.reentry(p, Vec2::ZERO, 0.4);
        }
        let data = snapshot(&field, Vec2::ZERO, Vec2::ZERO);
        let (tiles, _) = data[4 + FRONTS * 8 + RETURNS * 4..].as_chunks::<4>();
        assert_eq!(tiles.iter().filter(|v| v[1] == 2.).count(), 4);
        let x = -420.;
        let point = Vec2::new(x, crate::terrain::channel(x).0);
        field.reentry(point, Vec2::ZERO, 0.7);
        field.advance(0.5, Vec2::ZERO);
        assert!((field.returns.back().unwrap().center.x - x - 1.05).abs() < 0.001);
        assert_eq!(field.returns[0].center, Vec2::splat(-0.01));
    }

    #[test]
    fn a_full_tile_never_slices_an_overlapping_ring_at_the_boundary() {
        let mut field = Interaction::default();
        field.reentry(Vec2::new(0.05, 2.), Vec2::ZERO, 0.7);
        for _ in 0..4 {
            field.reentry(Vec2::splat(2.), Vec2::ZERO, 0.5);
        }
        let data = snapshot(&field, Vec2::ZERO, Vec2::ZERO);
        let tiles = &data[4 + FRONTS * 8 + RETURNS * 4..];
        assert_eq!(data[3], 4.);
        assert_eq!(tiles.iter().filter(|v| **v != 0.).count(), 4);
    }

    #[test]
    fn saturation_pause_expiry_and_changing_wind_preserve_bounded_history() {
        let mut field = Interaction::default();
        for i in 0..1024 {
            let q = Vec2::new((i % 8) as f32, (i / 8 % 8) as f32) * 4. - 15.;
            field.reentry(q, Vec2::ZERO, 0.5);
            field.front(q, Vec2::ZERO, 0.2);
        }
        assert_eq!(field.returns.len(), 512);
        assert_eq!(field.fronts.len(), FRONTS);
        let read = |field: &Interaction| snapshot(field, Vec2::ZERO, Vec2::ZERO);
        field.advance(0.5, Vec2::X * 4.);
        let sample = read(&field);
        assert_eq!(sample[..4], [2., 0., FRONTS as f32, RETURNS as f32]);
        assert!(sample.iter().all(|x| x.is_finite()));
        field.advance(0., Vec2::Y * 12.);
        assert_eq!(sample, read(&field));
        field.advance(0.5, Vec2::Y * 12.);
        assert_eq!(read(&field)[..4], [2., 6., FRONTS as f32, 0.]);
        field.advance(4., Vec2::ZERO);
        assert_eq!(read(&field)[..4], [2., 6., 0., 0.]);
    }
}

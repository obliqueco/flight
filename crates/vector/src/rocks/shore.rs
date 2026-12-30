use crate::{
    ecology::{hash, noise, scree, smoothstep},
    terrain::{CELL, SIZE, Terrain, on_airfield, subsidence},
    visibility::Frustum,
    world::{PERIOD, wrap},
};
use strata_engine::math::{IVec2, Vec2, Vec3, Vec3Swizzles};
use strata_engine::world::terrain::Terrain as _;

pub type Stone = [f32; 6];
const REACH: f32 = 400.;
const MAX_SCALE: f32 = 1.32;
const WINDOW: i32 = (REACH * MAX_SCALE / CELL) as i32 + 2;

fn reach(radius: f32) -> f32 {
    REACH.min(radius * 240.)
}

struct Beach<'a> {
    terrain: &'a Terrain,
    relief: &'a [[u8; 4]],
    region: Vec2,
}

impl Beach<'_> {
    fn talus(&self, p: Vec2, seed: u32, nearest: f32, stones: &mut Vec<Stone>) {
        let sector = self.region / PERIOD;
        let (h, grade) = self.terrain.surface_plane(p, sector);
        let cover = scree(self.terrain, p, h, grade);
        if cover < 0.08 {
            return;
        }
        let fall = -grade.normalize();
        for i in 0..5u32 {
            let rand = |k: u32| hash(seed ^ 0x7d13, i * 1024 + k);
            if rand(0) > cover {
                continue;
            }
            let anchor = p + Vec2::new(rand(1), rand(2)) * CELL;
            let count = if nearest < reach(0.19) { 96 } else { 13 };
            for j in 0..count {
                let r = |k: u32| rand(4 + j * 4 + k);
                let size = match j {
                    0 => 0.32 + 0.56 * r(0),
                    1..=12 => 0.13 + 0.32 * r(0),
                    _ => 0.032 + 0.158 * r(0).powi(2),
                };
                if nearest >= reach(size) {
                    continue;
                }
                let run = 9. * r(1);
                let at = anchor + fall * run + fall.perp() * ((r(2) - 0.5) * (3. + run));
                let (y, slope) = self.terrain.surface_plane(at, sector);
                if y > 25. && slope.length_squared() < 1.3 {
                    stones.push([at.x, y, at.y, size, slope.x, slope.y]);
                }
            }
        }
    }

    fn scatter(&self, cell: IVec2, nearest: f32, stones: &mut Vec<Stone>) {
        let p = cell.as_vec2() * CELL;
        let grid = (cell + IVec2::splat(SIZE as i32 / 2)).as_uvec2();
        let (i, j) = (grid.x as usize % SIZE, grid.y as usize % SIZE);
        let seed = j * SIZE + i;
        let [_, _, coast, sand] = self.relief[seed];
        let drop = subsidence(p + self.region);
        let h = self.terrain.at(i, j) - drop;
        if h > 38. && nearest < reach(0.88) {
            self.talus(p, seed as u32, nearest, stones);
        }
        if drop == 0. && !(40..=124).contains(&coast) {
            return;
        }
        if !(-32. ..42.).contains(&h) || on_airfield(p + self.region) {
            return;
        }
        let q = Vec2::new(wrap(p.x), wrap(p.y));
        let exposure = 1. - sand as f32 / 255.;
        let patch = noise(q, 131) * 0.65 + noise(q, 479) * 0.35;
        let cover = smoothstep(0.35, 0.74, patch + 0.16 * exposure);
        for group in 0..5u32 {
            let rand = |k: u32| hash(seed as u32, group * 1024 + k);
            if rand(0) >= cover * (0.38 + 0.6 * exposure) {
                continue;
            }
            let mass = rand(3) * (0.46 + 0.54 * exposure) * cover;
            let radius = 0.24 + 3.1 * mass * mass;
            let cobble = 0.26 + 0.18 * radius;
            if nearest >= reach(radius.max(cobble)) {
                continue;
            }
            let anchor = p + Vec2::new(rand(1), rand(2)) * CELL;
            let sweep = Vec2::from_angle(rand(4) * std::f32::consts::TAU);
            let count = if nearest < reach(0.156) {
                144
            } else if nearest < reach(cobble) {
                16
            } else {
                3
            };
            for k in 0..count {
                let r = |n: u32| rand(6 + 5 * k + n);
                let size = match k {
                    0 => radius,
                    1..=2 => radius * (0.31 + 0.48 * r(0)),
                    3..=15 => 0.11 + (cobble - 0.11) * r(0).powi(2),
                    _ => 0.028 + 0.128 * r(0).powi(2),
                };
                if nearest >= reach(size) {
                    continue;
                }
                let span = match k {
                    0 => 0.,
                    1..=2 => 1.5 * radius + 2. * r(1),
                    _ => 2.1 * radius + 6.4 * r(1).powi(2),
                };
                let offset = Vec2::new(r(2) * 2. - 1., r(3) - 0.5);
                let at = anchor + sweep.rotate(offset) * span;
                let (y, slope) = self.terrain.surface_plane(at, self.region / PERIOD);
                if y < -size * 0.32 || y > 3. + r(4) * 6. || on_airfield(at + self.region) {
                    continue;
                }
                stones.push([at.x, y, at.y, size, slope.x, slope.y]);
            }
        }
    }
}

#[derive(Default)]
pub struct Shore {
    center: Option<(IVec2, Vec2)>,
    stones: Vec<Stone>,
    pub levels: [Vec<Stone>; 4],
}

impl Shore {
    pub fn update(
        &mut self,
        terrain: &Terrain,
        relief: &[[u8; 4]],
        region: Vec2,
        eye: Vec3,
        scale: f32,
        frustum: &Frustum,
    ) {
        for level in &mut self.levels {
            level.clear();
        }
        if eye.y > REACH * scale + 12.
            && eye.y - terrain.sample_region(eye.xz(), region / PERIOD) > 620.
        {
            return;
        }
        let center = (eye.xz() / CELL).floor().as_ivec2();
        if self.center != Some((center, region)) {
            self.center = Some((center, region));
            self.stones.clear();
            let beach = Beach {
                terrain,
                relief,
                region,
            };
            for z in -WINDOW..=WINDOW {
                for x in -WINDOW..=WINDOW {
                    let delta = IVec2::new(x, z);
                    let nearest = (delta.as_vec2().length() - std::f32::consts::SQRT_2 - 1.) * CELL
                        / MAX_SCALE;
                    if nearest < REACH {
                        beach.scatter(center + delta, nearest, &mut self.stones);
                    }
                }
            }
        }
        for &stone in &self.stones {
            let point = Vec3::from_slice(&stone);
            let radius = stone[3];
            let d = point.distance(eye) / scale;
            if d >= reach(radius) || !frustum.sphere(point, radius * 2.) {
                continue;
            }
            let level = [8., 24., 72.].partition_point(|cut| d >= radius * cut);
            self.levels[level].push(stone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daylight::Shades;
    use strata_engine::math::Mat4;

    #[test]
    fn scree_refines_on_the_ground_below_cliffs() {
        let (terrain, coast) = Terrain::seeded(Vec2::splat(0.312 * PERIOD));
        let relief = Shades::new(&terrain, coast, Vec3::new(0.6, 0.8, 0.)).texels;
        let beach = Beach {
            terrain: &terrain,
            relief: &relief,
            region: Vec2::ZERO,
        };
        let below_cliff = IVec2::new(-136, 14);
        let cluster = |distance| {
            let mut stones = Vec::new();
            for x in -2..=2 {
                for z in -2..=2 {
                    beach.scatter(below_cliff + IVec2::new(x, z), distance, &mut stones);
                }
            }
            stones
        };
        let near = cluster(0.);
        let far = cluster(120.);
        assert!(near.iter().any(|s| s[3] < 0.08));
        assert!(!far.is_empty() && far.iter().all(|s| s[3] >= 0.5 && near.contains(s)));
        for [x, y, z, _, dx, dz] in near {
            let p = Vec2::new(x, z);
            assert!(y > 25.);
            assert_eq!(terrain.surface_plane(p, Vec2::ZERO), (y, Vec2::new(dx, dz)));
        }
    }

    #[test]
    fn shore_clusters_follow_the_beach_and_refine_without_moving() {
        let (terrain, coast) = Terrain::seeded(Vec2::splat(0.312 * PERIOD));
        let relief = Shades::new(&terrain, coast, Vec3::new(0.6, 0.8, 0.)).texels;
        let mut shore = Shore::default();
        let mut view = |eye: Vec3| {
            let frustum = Frustum::new(
                Mat4::perspective_rh(1., 1.6, 0.5, 1000.)
                    * Mat4::look_to_rh(eye, Vec3::new(-0.1, -0.3, -1.).normalize(), Vec3::Y),
            );
            shore.update(&terrain, &relief, Vec2::ZERO, eye, 1., &frustum);
            shore.levels.clone()
        };
        let eye = Vec3::new(-83., 3.6, 250.);
        let near = view(eye);
        let far = view(eye + Vec3::new(0., 30., 100.));
        assert!(near.iter().all(|level| !level.is_empty()));
        assert!(near.iter().flatten().any(|s| s[3] < 0.08));
        assert!(far.iter().flatten().all(|s| s[3] > 0.08));
        assert!(
            near[0]
                .iter()
                .any(|s| far[2].contains(s) || far[3].contains(s))
        );
        for &[x, y, z, radius, _, _] in near.iter().chain(&far).flatten() {
            let p = Vec2::new(x, z);
            assert!(!on_airfield(p));
            assert_eq!(terrain.sample(p), y);
            assert!((-0.32 * radius..=9.).contains(&y));
        }
        assert_eq!(view(eye), near);
        assert!(view(eye + Vec3::Y * 600.).iter().all(Vec::is_empty));
    }
}

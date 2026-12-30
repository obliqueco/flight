use crate::{
    terrain::{CELL, FIELD_X, RUNWAY_END, SIZE, Terrain},
    world::PERIOD,
};
use std::ops::Range;
use strata_engine::math::{Vec2, Vec3};

#[cfg(test)]
use crate::visibility::Frustum;
pub use strata_engine::spatial::{Grove, smoothstep};
pub(crate) fn hash(x: u32, z: u32) -> f32 {
    let v = x
        .wrapping_mul(374761393)
        .wrapping_add(z.wrapping_mul(668265263));
    let v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    ((v ^ (v >> 16)) >> 8) as f32 / 16777216.
}

pub(crate) fn noise(p: Vec2, frequency: u32) -> f32 {
    let q = (p / PERIOD + 0.5) * frequency as f32;
    let i = q.floor().as_uvec2();
    let f = q - q.floor();
    let t = f * f * (Vec2::splat(3.) - 2. * f);
    let row = |z| {
        hash(i.x % frequency, z % frequency) * (1. - t.x)
            + hash((i.x + 1) % frequency, z % frequency) * t.x
    };
    row(i.y) * (1. - t.y) + row(i.y + 1) * t.y
}

pub struct Habitat {
    pub moisture: f32,
    pub woodland: f32,
    pub patch: f32,
    pub up: f32,
    pub scree: f32,
}

fn shelter(terrain: &Terrain, p: Vec2, h: f32) -> f32 {
    if !(14. ..620.).contains(&h) {
        return 0.;
    }
    let q = (p / CELL + SIZE as f32 * 0.5).round().as_uvec2();
    let (x, z) = (q.x as usize, q.y as usize);
    let flank = |dx: usize, dz: usize| {
        terrain
            .at(x + dx, z + dz)
            .min(terrain.at(x + SIZE - dx, z + SIZE - dz))
    };
    let walls = flank(8, 0)
        .max(flank(0, 8))
        .max(flank(6, 6))
        .max(flank(6, SIZE - 6));
    smoothstep(3., 34., walls - terrain.at(x, z))
}

pub(super) fn scree(terrain: &Terrain, p: Vec2, h: f32, slope: Vec2) -> f32 {
    let grade = slope.length();
    if !(38. ..1050.).contains(&h) || !(0.12..1.04).contains(&grade) {
        return 0.;
    }
    let uphill = slope / grade;
    let foot = terrain.sample(p + 32. * uphill);
    let rim = terrain.sample(p + 112. * uphill);
    smoothstep(0.74, 1.25, (rim - foot) / 80.)
        * smoothstep(0.12, 0.42, grade)
        * (1. - smoothstep(0.73, 1.04, grade))
        * smoothstep(38., 95., h)
}

impl Habitat {
    pub(crate) fn at(terrain: &Terrain, p: Vec2, h: f32) -> Self {
        let slope = Vec2::new(
            terrain.sample(p + Vec2::X * CELL) - terrain.sample(p - Vec2::X * CELL),
            terrain.sample(p + Vec2::Y * CELL) - terrain.sample(p - Vec2::Y * CELL),
        ) / (2. * CELL);
        let up = 1. / (1. + slope.length_squared()).sqrt();
        let hollow = shelter(terrain, p, h);
        let scree = scree(terrain, p, h, slope);
        let basin = noise(p, 11) * 0.67 + noise(p, 41) * 0.33;
        let patch = noise(p, 97) * 0.58 + noise(p, 251) * 0.27 + noise(p, 573) * 0.15;
        let moisture = (0.52
            + 1.25 * (basin - 0.5)
            + 0.24 * (patch - 0.5)
            + 0.21 * up * slope.dot(Vec2::new(0.9, 0.44))
            + 0.21 * hollow
            - 0.22 * smoothstep(380., 940., h))
        .clamp(0., 1.);
        let woodland = smoothstep(0.47, 0.59, patch + 0.6 * (moisture - 0.46) + 0.24 * hollow)
            * smoothstep(0.62, 0.84, up)
            * (1. - 0.96 * scree)
            * smoothstep(12., 30., h)
            * (1. - smoothstep(410. + 70. * hollow, 620., h + 135. * (1. - moisture)));
        Self {
            moisture,
            woodland,
            patch,
            up,
            scree,
        }
    }
}

pub fn habitat_map(terrain: &Terrain) -> Vec<[u8; 4]> {
    (0..SIZE * SIZE)
        .map(|i| {
            let (x, z) = (i % SIZE, i / SIZE);
            let p = Vec2::new(x as f32, z as f32) * CELL - PERIOD * 0.5;
            let h = terrain.at(x, z);
            let region = Habitat::at(terrain, p, h);
            let neighbors = terrain.at(x + 3, z)
                + terrain.at(x + SIZE - 3, z)
                + terrain.at(x, z + 3)
                + terrain.at(x, z + SIZE - 3);
            let exposure = (0.55 + (h - 0.25 * neighbors) / 49.).clamp(0., 1.);
            [region.moisture, region.woodland, region.patch, exposure]
                .map(|v| (v * 255.).round() as u8)
        })
        .collect()
}

pub type Instance = [f32; 4];

const TILES: u32 = 64;
pub const TILE: f32 = PERIOD / TILES as f32;

pub fn scatter(
    terrain: &Terrain,
    steps: u32,
    band: Range<f32>,
    probability: impl Fn(&Habitat, f32) -> f32,
) -> (Vec<Instance>, Vec<Grove>) {
    let mut instances = Vec::new();
    let mut groves = Vec::new();
    for tile in 0..TILES * TILES {
        let x0 = (tile % TILES) * steps;
        let z0 = (tile / TILES) * steps;
        let spacing = TILE / steps as f32;
        let first = instances.len();
        let mut low = Vec3::splat(f32::MAX);
        let mut high = Vec3::splat(f32::MIN);
        for i in 0..steps * steps {
            let x = x0 + i % steps;
            let z = z0 + i / steps;
            let jitter = Vec2::new(hash(x, z), hash(z + 5393, x));
            let p = (Vec2::new(x as f32, z as f32) + jitter) * spacing - PERIOD * 0.5;
            let h = terrain.sample(p);
            if !band.contains(&h) {
                continue;
            }
            let approach = p.y.abs() - RUNWAY_END;
            if (0. ..980.).contains(&approach) && (p.x - FIELD_X).abs() < 51. + 0.044 * approach {
                continue;
            }
            let edge = Vec2::new((p.x - FIELD_X).abs() - 224., p.y.abs() - RUNWAY_END - 128.)
                .max(Vec2::ZERO)
                .length();
            if edge < 164. {
                let fringe = 54. + 82. * noise(p, 49);
                if edge < 16. + jitter.x * fringe || ((p.x - FIELD_X).abs() < 110. && edge < 96.) {
                    continue;
                }
            }
            if hash(x + 7241, z) >= probability(&Habitat::at(terrain, p, h), h) {
                continue;
            }
            let root = Vec3::new(p.x, h, p.y);
            low = low.min(root);
            high = high.max(root);
            instances.push([p.x, h, p.y, hash(x, z + 9871)]);
        }
        let patch = &mut instances[first..];
        if patch.is_empty() {
            continue;
        }
        patch.sort_unstable_by(|a, b| a[3].total_cmp(&b[3]));
        let count = patch.len();
        for (i, instance) in patch.iter_mut().enumerate() {
            instance[3] = i as f32 / count as f32;
        }
        groves.push(Grove {
            center: ((low + high) * 0.5).with_y(high.y),
            extent: (high - low) * 0.5 + Vec3::new(9., 12., 9.),
            first: first as u32,
            count: count as u32,
        });
    }
    (instances, groves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use strata_engine::math::Mat4;

    #[test]
    fn woods_favor_sheltered_ground_and_leave_rock_falls_clear() {
        let terrain = Terrain::generate();
        let mut count = [0; 3];
        let mut cover = [0.; 3];
        for i in (0..SIZE * SIZE).step_by(7) {
            let (x, z) = (i % SIZE, i / SIZE);
            let h = terrain.at(x, z);
            if !(95. ..390.).contains(&h) {
                continue;
            }
            let p = Vec2::new(x as f32, z as f32) * CELL - PERIOD * 0.5;
            let habitat = Habitat::at(&terrain, p, h);
            let class = if habitat.scree > 0.75 {
                2
            } else if habitat.up > 0.85 && habitat.scree < 0.05 {
                usize::from(shelter(&terrain, p, h) > 0.65)
            } else {
                continue;
            };
            count[class] += 1;
            cover[class] += habitat.woodland;
        }
        assert!(count.iter().all(|&n| n > 50), "{count:?}");
        let [open, valley, talus] = std::array::from_fn(|i| cover[i] / count[i] as f32);
        assert!(
            valley > open + 0.15 && talus < 0.2,
            "{open} {valley} {talus}"
        );
    }

    #[test]
    fn habitat_wraps_and_covers_distinct_climates() {
        let terrain = Terrain::generate();
        let map = habitat_map(&terrain);
        let mut counts = [0; 3];
        for (i, &[water, trees, _, _]) in map.iter().enumerate() {
            let h = terrain.at(i % SIZE, i / SIZE);
            if !(12. ..620.).contains(&h) {
                assert_eq!(trees, 0);
            }
            if h > 0. {
                counts[0] += usize::from(water < 80);
                counts[1] += usize::from(water > 170);
                counts[2] += usize::from(trees > 150);
            }
        }
        assert!(counts.iter().all(|&n| n > 5000), "{counts:?}");
        for axis in [Vec2::X, Vec2::Y] {
            let seam = axis * (PERIOD * 0.5);
            let a = Habitat::at(&terrain, seam, 90.);
            let b = Habitat::at(&terrain, -seam, 90.);
            assert_eq!(a.moisture, b.moisture);
            assert_eq!(a.woodland, b.woodland);
        }
    }

    #[test]
    fn scenery_culls_behind_the_camera_and_wraps_across_the_seam() {
        let eye = Vec3::new(0., 20., -8100.);
        let view = |dir| {
            Frustum::new(
                Mat4::perspective_rh(1., 1.6, 0.5, 19000.) * Mat4::look_to_rh(eye, dir, Vec3::Y),
            )
        };
        let grove = Grove {
            center: Vec3::new(0., 20., 8100.),
            extent: Vec3::splat(20.),
            first: 15,
            count: 20,
        };
        assert_eq!(
            grove.visible(&view(Vec3::NEG_Z), eye, 1., |_| 0.5),
            Some((164., 15..25))
        );
        assert!(grove.visible(&view(Vec3::Z), eye, 1., |_| 1.).is_none());
        assert!(grove.visible(&view(Vec3::NEG_Z), eye, 1., |_| 0.).is_none());
    }
}

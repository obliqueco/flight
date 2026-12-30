use crate::{
    ecology::{self, Grove, Instance, TILE, smoothstep},
    terrain::Terrain,
};
use strata_engine::math::Vec2;
#[cfg(test)]
use strata_engine::math::Vec3;

const SPACING: f32 = 7.8;
pub const REACH: f32 = 2450.;
pub const CANOPY_SIZE: u32 = 4096;

pub fn canopy_map(trees: &[Instance], terrain: &Terrain) -> Vec<u8> {
    let size = CANOPY_SIZE as usize;
    let cell = crate::world::PERIOD / size as f32;
    let mut field = Vec::with_capacity(size * size * 4 / 3);
    field.resize(size * size, 0u8);
    for &[x, y, z, _] in trees {
        let p = Vec2::new(x, z) / cell + (size as f32 * 0.5 - 0.5);
        let center = p.round().as_ivec2();
        let seed = x.to_bits().wrapping_mul(1664525) ^ z.to_bits().wrapping_mul(1013904223);
        let woods = ecology::Habitat::at(terrain, Vec2::new(x, z), y).woodland;
        let height = (3. + 15. * (seed >> 16) as f32 / 65536.)
            * (0.38 + 0.62 * smoothstep(0.05, 0.42, woods));
        let radius = (1.7 + height * 0.28) / cell;
        for j in center.y - 2..=center.y + 2 {
            for i in center.x - 2..=center.x + 2 {
                let d = p.distance_squared(Vec2::new(i as f32, j as f32));
                let cover = (1. - d / (radius * radius)).max(0.).sqrt();
                let k = (j as usize % size) * size + i as usize % size;
                field[k] = field[k].max((cover * height * 14.) as u8);
            }
        }
    }
    let mut start = 0;
    let mut width = size;
    while width > 1 {
        for y in (0..width).step_by(2) {
            for x in (0..width).step_by(2) {
                let k = start + y * width + x;
                let sum = [k, k + 1, k + width, k + width + 1]
                    .map(|i| u16::from(field[i]))
                    .into_iter()
                    .sum::<u16>();
                field.push(((sum + 2) / 4) as u8);
            }
        }
        start += width * width;
        width /= 2;
    }
    field
}

pub fn density(distance: f32) -> f32 {
    1. - smoothstep(480., REACH, distance)
}

pub fn plant(terrain: &Terrain) -> (Vec<Instance>, Vec<Grove>) {
    ecology::scatter(terrain, (TILE / SPACING) as u32, 12. ..620., |region, _| {
        let scrub =
            smoothstep(0.37, 0.52, region.patch) * (1. - region.woodland) * (1. - region.scree);
        region.woodland + 0.11 * scrub * smoothstep(0.68, 0.91, region.up)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::on_airfield;

    #[test]
    fn forests_stand_on_land_and_thin_in_rank_order() {
        let terrain = Terrain::generate();
        let (trees, groves) = plant(&terrain);
        assert!((50_000..900_000).contains(&trees.len()), "{}", trees.len());
        for grove in &groves {
            let range = grove.first as usize..(grove.first + grove.count) as usize;
            let grove_trees = &trees[range];
            assert!(grove_trees.is_sorted_by_key(|tree| tree[3]));
            assert!(grove_trees.iter().all(|&[x, y, z, _]| {
                let offset = (Vec3::new(x, y, z) - grove.center).abs();
                y <= grove.center.y && offset.x.max(offset.z) <= TILE * 0.5 + SPACING
            }));
        }
        for &[x, y, z, _] in trees.iter().step_by(17) {
            let p = Vec2::new(x, z);
            assert!(y >= 12. && !on_airfield(p));
            assert_eq!(terrain.sample(p), y);
        }
        assert_eq!(density(100.), 1.);
        assert_eq!(density(REACH), 0.);
    }
}

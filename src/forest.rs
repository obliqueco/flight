use crate::{
    ecology::{self, Grove, Instance, TILE, smoothstep},
    terrain::Terrain,
};
#[cfg(test)]
use glam::{Vec2, Vec3};

const SPACING: f32 = 8.5;
pub const REACH: f32 = 2450.;

pub fn density(distance: f32) -> f32 {
    1. - smoothstep(480., REACH, distance)
}

pub fn plant(terrain: &Terrain) -> (Vec<Instance>, Vec<Grove>) {
    ecology::scatter(terrain, (TILE / SPACING) as u32, 12. ..620., |region, _| {
        region.woodland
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

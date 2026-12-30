use crate::{
    ecology::{self, Grove, Instance, smoothstep},
    terrain::Terrain,
};

pub mod shore;

pub const REACH: f32 = 1600.;

pub fn density(distance: f32) -> f32 {
    1. - smoothstep(240., REACH, distance)
}

pub fn scatter(terrain: &Terrain) -> (Vec<Instance>, Vec<Grove>) {
    ecology::scatter(terrain, 12, 2. ..1900., |region, h| {
        let cliff = 1. - smoothstep(0.48, 0.86, region.up);
        let alpine = smoothstep(290., 760., h);
        let shore = (1. - smoothstep(5., 18., h)) * (1. - smoothstep(0.93, 0.997, region.up));
        let exposed = smoothstep(0.28, 0.76, region.patch);
        ((0.012 + 0.32 * cliff + 0.26 * alpine + 0.84 * shore)
            * (0.22 + exposed)
            * smoothstep(0.43, 0.76, region.up)
            + 0.85 * region.scree)
            * (1. - region.woodland)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::on_airfield;
    use strata_engine::math::Vec2;

    #[test]
    fn rocks_follow_land_and_keep_stable_lod_ranks() {
        let terrain = Terrain::generate();
        let (rocks, outcrops) = scatter(&terrain);
        assert!((10_000..250_000).contains(&rocks.len()), "{}", rocks.len());
        for outcrop in &outcrops {
            let range = outcrop.first as usize..(outcrop.first + outcrop.count) as usize;
            assert!(rocks[range].is_sorted_by_key(|rock| rock[3]));
        }
        for &[x, y, z, _] in rocks.iter().step_by(19) {
            let p = Vec2::new(x, z);
            assert!((2. ..1900.).contains(&y) && !on_airfield(p));
            assert_eq!(terrain.sample(p), y);
        }
        assert_eq!(density(10.), 1.);
        assert_eq!(density(REACH), 0.);
    }
}

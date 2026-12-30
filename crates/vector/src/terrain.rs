use crate::{
    carrier,
    world::{PERIOD, height},
};
use strata_engine::math::Vec2;

#[cfg(test)]
use strata_engine::world::terrain::shore_distance;
pub use strata_engine::world::terrain::{CELL, SIZE};
use strata_engine::world::terrain::{erode, index, ramp};
pub const FIELD_X: f32 = -384.;
pub const FIELD_HEIGHT: f32 = 8.;
pub const RUNWAY_END: f32 = 2240.;

use strata_engine::world::terrain::Terrain as HeightField;
pub(crate) use strata_engine::world::terrain::subsidence;
pub fn on_airfield(p: Vec2) -> bool {
    (p.x - FIELD_X).abs() <= 224. && p.y.abs() <= RUNWAY_END + 128.
}

pub(crate) const LAKE: Vec2 = Vec2::new(-1120., 3080.);
pub(crate) const RADII: Vec2 = Vec2::new(496., 332.);

pub(crate) fn channel(x: f32) -> (f32, f32, f32) {
    let (a, da) = (x * 0.009).sin_cos();
    let (b, db) = (x * 0.021).sin_cos();
    let width = 54. + 12. * (x * 0.017).cos();
    (LAKE.y + 76. * a + 28. * b, 0.684 * da + 0.588 * db, width)
}

fn basin(p: Vec2, h: f32) -> f32 {
    if !(-2100. ..=80.).contains(&p.x) || !(2400. ..=3800.).contains(&p.y) {
        return h;
    }
    let radius = ((p - LAKE) / RADII).length()
        + 0.09 * crate::world::noise(p, 63)
        + 0.04 * crate::world::noise(p, 144);
    let lake = 22. * (radius * radius - 1.);
    let (center, _, width) = channel(p.x);
    let bank = Vec2::new((p.x + 920.).min(0.), p.y - center).length() / width;
    let river = 5. * (bank * bank - 1.);
    let cut = lake.min(river);
    h + (cut.min(h) - h) * (1. - ramp(32., 59., cut)) * (1. - ramp(0., 80., p.x))
}

fn valley_height(p: Vec2, base: f32, elevation: &[u8]) -> f32 {
    if p.x <= 520. || elevation.is_empty() {
        return base;
    }
    let inland = Vec2::new(0.48, 0.87727);
    let uv = Vec2::new(176., 120.) + (inland * (p.x - 860.) + inland.perp() * p.y) / 17.7;
    let edge = uv.min(Vec2::splat(511.) - uv).min_element();
    if edge <= 0. {
        return base;
    }
    let i = (uv.y as usize * 512 + uv.x as usize) * 2;
    let read = |offset: usize| {
        let k = i + offset;
        u16::from_le_bytes([elevation[k], elevation[k + 1]]) as f32
    };
    let row = |k: usize| read(k) + (read(k + 2) - read(k)) * uv.fract().x;
    let height = row(0) + (row(1024) - row(0)) * uv.fract().y;
    let bed = base.min(-50.) * (1. - ramp(0., 4., height));
    let blend = ramp(520., 875., p.x) * ramp(0., 52., edge);
    base + (height + bed - base) * blend
}

fn fracture_ridges(grid: &mut [f32], seed: Vec2) {
    let surface = grid.to_vec();
    for (i, h) in grid.iter_mut().enumerate() {
        if *h < 58. {
            continue;
        }
        let (x, z) = (i % SIZE, i / SIZE);
        let slope = Vec2::new(
            surface[index(x + 2, z)] - surface[index(x + SIZE - 2, z)],
            surface[index(x, z + 2)] - surface[index(x, z + SIZE - 2)],
        ) / (4. * CELL);
        let strength = ramp(0.39, 0.97, slope.length()) * ramp(58., 155., *h);
        if strength == 0. {
            continue;
        }
        let p = Vec2::new(x as f32, z as f32) * CELL - PERIOD * 0.5 + seed;
        let warp = crate::world::noise(p, 45);
        let fold = crate::world::noise(p, 13) + 0.42 * warp;
        let seam = crate::world::noise(p + 217., 133).abs();
        let bed = (*h / 108. + 1.37 * fold + 0.14 * seam).rem_euclid(1.);
        let step = ramp(0.34, 0.65, bed) - bed;
        *h += strength * ((31. + 14. * warp) * step - 11. * (1. - ramp(0., 0.26, seam)));
    }
}

// One periodic grid drives the mesh, collision queries and underwater relief.
pub struct Terrain {
    grid: Vec<f32>,
    /// Whether the hostile carriers are at sea.
    pub hostiles: bool,
}

impl Terrain {
    pub fn generate() -> Self {
        Self::generate_with_coast().0
    }
    pub fn generate_with_coast() -> (Self, Vec<[u8; 2]>) {
        Self::seeded(Vec2::ZERO)
    }
    pub fn seeded(seed: Vec2) -> (Self, Vec<[u8; 2]>) {
        Self::with_elevation(seed, &[])
    }
    pub(crate) fn with_elevation(seed: Vec2, elevation: &[u8]) -> (Self, Vec<[u8; 2]>) {
        assert!(elevation.is_empty() || elevation.len() == 512 * 512 * 2);
        let mut grid = Vec::with_capacity(SIZE * SIZE);
        for z in 0..SIZE {
            for x in 0..SIZE {
                let p = Vec2::new(x as f32, z as f32) * CELL - Vec2::splat(PERIOD / 2.);
                grid.push(valley_height(p, height(p, seed), elevation));
            }
        }

        let coast = erode(
            &mut grid,
            seed,
            |point, h| {
                *h = basin(point, *h);
                let x = point.x - FIELD_X;
                let z = point.y;
                let beyond = z.abs() - RUNWAY_END;
                if beyond > 0. {
                    let clearance = FIELD_HEIGHT + 0.025 * beyond + (x.abs() - 96.).max(0.);
                    *h = h.min(clearance);
                }
                let margin = Vec2::new(x.abs() - 224., beyond - 128.)
                    .max(Vec2::ZERO)
                    .length();
                if margin < 300. && *h > 0. {
                    let point = Vec2::new(x, z) + seed;
                    let fold =
                        crate::world::noise(point, 31) + 0.43 * crate::world::noise(point, 107);
                    let width = (175. + 82. * fold).clamp(80., 300.);
                    let inland = ramp(-120., 60., -x);
                    let grade = ramp(0., 96. + inland * (width - 96.), margin);
                    *h = FIELD_HEIGHT + (*h - FIELD_HEIGHT) * grade;
                }
            },
            |p| {
                Vec2::new((p.x - FIELD_X).abs() - 224., p.y.abs() - RUNWAY_END - 128.)
                    .max(Vec2::ZERO)
                    .length()
            },
        );
        fracture_ridges(&mut grid, seed);
        (
            Self {
                grid,
                hostiles: false,
            },
            coast,
        )
    }
    pub fn at(&self, x: usize, z: usize) -> f32 {
        self.grid[index(x, z)]
    }
    pub fn surface(&self, p: Vec2) -> f32 {
        self.surface_in(p, Vec2::ZERO)
    }
    pub fn surface_in(&self, p: Vec2, sector: Vec2) -> f32 {
        if let Some(deck) = carrier::height_in(p, sector, self.hostiles) {
            return deck;
        }
        self.sample_region(p, sector).max(0.)
    }

    pub fn sample(&self, p: Vec2) -> f32 {
        HeightField::sample(self, p)
    }
    pub fn sample_region(&self, p: Vec2, sector: Vec2) -> f32 {
        HeightField::sample_region(self, p, sector)
    }
}
impl HeightField for Terrain {
    fn at(&self, x: usize, z: usize) -> f32 {
        self.at(x, z)
    }
    fn surface_in(&self, p: Vec2, sector: Vec2) -> f32 {
        self.surface_in(p, sector)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elevation_preserves_height_and_wraps_slopes() {
        let mut terrain = Terrain {
            grid: vec![0.; SIZE * SIZE],
            hostiles: false,
        };
        terrain.grid[0] = 921.75;
        terrain.grid[SIZE - 3] = 96.;
        terrain.grid[3 * SIZE] = 48.;
        terrain.grid[1] = -34.;
        let map = terrain.elevation_map();
        let [lo, hi, x, z] = map[0];
        assert_eq!(u16::from_le_bytes([lo, hi]) as f32 / 16., 921.75);
        assert_eq!([x, z], [192, 96]);
        assert_eq!(map[1][..2], [0, 0]);
        assert_eq!(map[SIZE * 10], [0, 0, 128, 128]);
    }

    #[test]
    fn breakers_follow_the_subcell_shore_across_map_edges() {
        let mut grid = vec![-3.; SIZE * SIZE];
        for z in 0..SIZE {
            for x in 0..16 {
                grid[index(x, z)] = 1.;
            }
        }
        let mut distances = vec![0.; grid.len()];
        shore_distance(&grid, &mut distances);
        for z in [0, SIZE / 2, SIZE - 1] {
            assert_eq!(distances[index(0, z)], -4.);
            assert_eq!(distances[index(SIZE - 1, z)], 12.);
            for offset in 0..8 {
                let a = distances[index(SIZE - 1 - offset, z)];
                assert_eq!(a, 12. + CELL * offset as f32);
                assert_eq!(a, distances[index(16 + offset, z)]);
            }
        }
    }

    #[test]
    fn beaches_leave_the_runway_level_and_extend_into_shallow_water() {
        let (terrain, coast) = Terrain::generate_with_coast();
        let mut beaches = 0;
        let mut shallows = 0;
        for (i, [encoded, cover]) in coast.into_iter().enumerate() {
            let p = Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) * CELL - PERIOD * 0.5;
            let d = encoded as i32 - 96;
            let h = terrain.grid[i];
            if on_airfield(p) {
                assert_eq!(h, FIELD_HEIGHT);
                assert_eq!(cover, 0);
            }
            if d < 0 {
                assert!(h > 0.);
            }
            if d > 0 {
                assert!(h < 0.);
            }
            if !(-160. ..0.).contains(&p.x) || p.y.abs() > 1500. {
                continue;
            }
            if (-48..-12).contains(&d) && cover > 220 && (0. ..5.).contains(&h) {
                beaches += 1;
            }
            if (12..48).contains(&d) && cover > 220 && (-6. ..0.).contains(&h) {
                shallows += 1;
            }
        }
        assert!(beaches > 150 && shallows > 150, "{beaches} {shallows}");
    }

    #[test]
    fn ridge_flow_reverses_and_fades_with_height() {
        let terrain = Terrain::generate();
        let point = Vec2::new(-1480., -2350.);
        let h = terrain.sample(point);
        let wind = Vec2::new(-10., 0.);
        let lift = terrain.ridge_wind(point, h + 50., wind);
        assert!(lift > 0.5);
        assert_eq!(terrain.ridge_wind(point, h + 50., -wind), -lift);
        assert!(terrain.ridge_wind(point, h + 3000., wind).abs() < 0.1);
        assert_eq!(terrain.ridge_wind(point, h, Vec2::ZERO), 0.);
    }

    #[test]
    fn runway_is_level_with_clear_approaches() {
        let terrain = Terrain::generate();
        for z in (-3500..=3500).step_by(8) {
            for dx in [-32., 0., 32.] {
                let p = Vec2::new(FIELD_X + dx, z as f32);
                if on_airfield(p) {
                    assert_eq!(terrain.sample(p), FIELD_HEIGHT);
                } else {
                    assert!(terrain.sample(p) < FIELD_HEIGHT + 0.04 * (p.y.abs() - RUNWAY_END));
                }
            }
        }
    }

    #[test]
    fn seeded_fields_stay_dry_and_decks_only_exist_at_their_berths() {
        for seed in [Vec2::ZERO, Vec2::new(457., 8931.), Vec2::new(12578., 873.)] {
            let mut terrain = Terrain::seeded(seed).0;
            for z in (-2368..=2368).step_by(16) {
                for x in (-224..=224).step_by(16) {
                    let p = Vec2::new(FIELD_X + x as f32, z as f32);
                    assert!(height(p, seed) > 0.);
                    assert_eq!(terrain.sample_region(p, Vec2::ZERO), FIELD_HEIGHT);
                }
            }
            for hostiles in [false, true] {
                terrain.hostiles = hostiles;
                for (i, site) in carrier::SITES.into_iter().enumerate() {
                    for x in -2..=2 {
                        for z in -2..=2 {
                            let sector = Vec2::new(x as f32, z as f32);
                            let berthed = carrier::FLEET.iter().any(|ship| {
                                ship.site == i
                                    && ship.sector == sector
                                    && (hostiles || !ship.hostile)
                            });
                            let h = terrain.surface_in(site, sector);
                            assert_eq!(h, if berthed { carrier::DECK } else { 0. });
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn lake_drains_through_a_continuous_channel() {
        let terrain = Terrain::generate();
        assert!(terrain.sample(Vec2::new(-1120., 3080.)) < -12.);
        for x in (-920..=0).step_by(8) {
            let x = x as f32;
            let z = 3080. + 76. * (x * 0.009).sin() + 28. * (x * 0.021).sin();
            assert!(terrain.sample(Vec2::new(x, z)) < 0., "dry at {x}");
        }
    }

    #[test]
    fn shoreline_and_wrap() {
        let terrain = Terrain::generate();
        assert!(terrain.sample(Vec2::ZERO) < 0.);
        assert!(terrain.sample(Vec2::new(-2010., -2350.)) > 100.);
        assert!(terrain.grid.iter().all(|v| v.is_finite()));
        for z in (0..SIZE).step_by(7) {
            let p = Vec2::new(-PERIOD * 0.5, z as f32 * CELL);
            assert_eq!(terrain.sample(p), terrain.sample(p + Vec2::X * PERIOD));
        }
    }
}

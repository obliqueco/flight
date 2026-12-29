use crate::{
    carrier,
    world::{PERIOD, height},
};
use glam::Vec2;

pub const SIZE: usize = 1024;
pub const CELL: f32 = PERIOD / SIZE as f32;
pub const FIELD_X: f32 = -384.;
pub const FIELD_HEIGHT: f32 = 8.;
pub const RUNWAY_END: f32 = 2240.;

pub(crate) fn subsidence(p: Vec2) -> f32 {
    let span = 5. * PERIOD;
    let q = p - (p / span).round() * span;
    let inland = ramp(4900., 10500., q.length());
    if inland == 0. {
        return 0.;
    }
    let a = q * (std::f32::consts::TAU / span);
    let bend = (a.x * 4. + a.y * 3.).sin();
    let basin = (a.x * 9. - a.y * 5. + bend * 2.).sin()
        + 0.72 * (a.y * 13. + a.x * 6. - bend).cos()
        + 0.38 * (a.x * 23. + a.y * 17.).sin();
    inland * (115. + 155. * basin).max(0.)
}

pub fn on_airfield(p: Vec2) -> bool {
    (p.x - FIELD_X).abs() <= 224. && p.y.abs() <= RUNWAY_END + 128.
}

fn smooth_relief(grid: &mut [f32], scratch: &mut [f32]) {
    for (i, h) in grid.iter().enumerate() {
        let (x, z) = (i % SIZE, i / SIZE);
        scratch[i] = 0.5 * h + 0.25 * (grid[index(x + SIZE - 1, z)] + grid[index(x + 1, z)]);
    }
    for (i, h) in grid.iter_mut().enumerate() {
        let (x, z) = (i % SIZE, i / SIZE);
        let filtered =
            0.5 * scratch[i] + 0.25 * (scratch[index(x, z + SIZE - 1)] + scratch[index(x, z + 1)]);
        let ridge = ramp(180., 640., *h) * ramp(0., 9., *h - filtered);
        *h += (filtered - *h).clamp(-16., 16.) * (1. - 0.85 * ridge);
    }
}

fn ramp(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn carve_spurs(grid: &mut [f32], seed: Vec2, scratch: &mut [f32]) {
    for (radius, frequency, depth) in [(9, 66, 73.), (4, 147, 33.), (2, 313, 15.)] {
        for (i, &h) in grid.iter().enumerate() {
            if h <= 60. {
                continue;
            }
            let (x, z) = (i % SIZE, i / SIZE);
            let slope = Vec2::new(
                grid[index(x + radius, z)] - grid[index(x + SIZE - radius, z)],
                grid[index(x, z + radius)] - grid[index(x, z + SIZE - radius)],
            ) / (2. * radius as f32 * CELL);
            let strength = ramp(60., 330., h) * ramp(0.06, 0.65, slope.length());
            let along = slope.normalize_or_zero() * (CELL * radius as f32 * 0.68);
            let p = Vec2::new(x as f32, z as f32) * CELL + seed;
            let field = |offset| crate::world::noise(p + along * offset, frequency);
            let cut = 0.5 * field(0.) + 0.25 * (field(-1.) + field(1.));
            let gully = 1. - ramp(0., 0.23, cut.abs());
            scratch[i] = h - strength * depth * (0.52 + 0.42 * gully - cut.abs() * 1.77);
        }
        for (h, &eroded) in grid.iter_mut().zip(scratch.iter()) {
            if *h > 60. {
                *h = eroded;
            }
        }
    }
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

fn shore_distance(grid: &[f32], distance: &mut [f32]) {
    distance.fill(160.);
    for (i, &h) in grid.iter().enumerate() {
        let (x, z) = (i % SIZE, i / SIZE);
        for j in [index(x + 1, z), index(x, z + 1)] {
            if (h > 0.) != (grid[j] > 0.) {
                let fraction = h / (h - grid[j]);
                distance[i] = distance[i].min(CELL * fraction);
                distance[j] = distance[j].min(CELL * (1. - fraction));
            }
        }
    }
    for direction in [1, SIZE - 1, 1, SIZE - 1] {
        for k in 0..grid.len() {
            let i = if direction == 1 {
                grid.len() - k - 1
            } else {
                k
            };
            let (x, z) = (i % SIZE, i / SIZE);
            let row = z + direction;
            let axial = distance[index(x + direction, z)].min(distance[index(x, row)]);
            let diagonal = distance[index(x + SIZE - 1, row)].min(distance[index(x + 1, row)]);
            distance[i] = distance[i]
                .min(axial + CELL)
                .min(diagonal + CELL * std::f32::consts::SQRT_2);
        }
    }
    for (d, &height) in distance.iter_mut().zip(grid) {
        if height > 0. {
            *d = -*d;
        }
    }
}

fn beaches(grid: &mut [f32], distance: &mut [f32], heights: &mut [f32]) -> Vec<[u8; 2]> {
    shore_distance(grid, distance);
    heights.copy_from_slice(grid);
    let mut coast = vec![[0; 2]; grid.len()];
    for (i, h) in grid.iter_mut().enumerate() {
        let d = distance[i];
        if !(-96. ..150.).contains(&d) {
            continue;
        }
        let (x, z) = (i % SIZE, i / SIZE);
        let adjacent = |step: usize| {
            [
                index(x + step, z),
                index(x + SIZE - step, z),
                index(x, z + step),
                index(x, z + SIZE - step),
            ]
        };
        let fetch = adjacent(6)
            .into_iter()
            .map(|k| distance[k])
            .fold(d, f32::max);
        let exposure = ramp(12., 84., fetch);
        let p = Vec2::new(x as f32, z as f32) * CELL - PERIOD * 0.5;
        let q = p * (std::f32::consts::TAU / PERIOD);
        let drift = (q.x * 17. + q.y * 23.).sin() + 0.45 * (q.x * 39. - q.y * 31.).cos();
        let ridge = adjacent(4)
            .into_iter()
            .map(|k| heights[k])
            .fold(*h, f32::max);
        let outside = Vec2::new((p.x - FIELD_X).abs() - 224., p.y.abs() - RUNWAY_END - 128.)
            .max(Vec2::ZERO)
            .length();
        let headland = adjacent(5)
            .into_iter()
            .map(|k| distance[k] - d)
            .sum::<f32>()
            * 0.5;
        let rock = ramp(5., 21., headland + 5. * drift);
        let sand =
            (1. - ramp(21., 69., ridge + 11. * drift)) * ramp(0., 28., outside) * (1. - rock);
        coast[i][1] = (if d > 0. { exposure } else { sand } * 255.).round() as u8;
        let width = 54. + 13. * drift;
        let blend = if d < 0. {
            sand * (1. - ramp(width, width + 22., -d))
        } else {
            (0.32 + 0.68 * sand) * (1. - ramp(56., 148., d))
        };
        let grade = if d < 0. {
            0.076 + 0.012 * drift
        } else {
            0.073 + 0.00062 * d
        };
        *h += blend * (-d * grade - *h);
    }
    shore_distance(grid, distance);
    for (i, &d) in distance.iter().enumerate() {
        let (x, z) = (i % SIZE, i / SIZE);
        let average = (distance[index(x + 1, z)]
            + distance[index(x + SIZE - 1, z)]
            + distance[index(x, z + 1)]
            + distance[index(x, z + SIZE - 1)])
            * 0.25;
        let shore = d + (average - d) * 0.72 * ramp(CELL, 44., d);
        coast[i][0] = (shore + 96.).round().clamp(0., 255.) as u8;
    }
    coast
}

// One periodic grid drives the mesh, collision queries and underwater relief.
pub struct Terrain {
    grid: Vec<f32>,
    /// Whether the hostile carriers are at sea.
    pub hostiles: bool,
}

fn index(x: usize, z: usize) -> usize {
    (z % SIZE) * SIZE + x % SIZE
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
        // Route rainfall down the steepest gradient. Concentrated runoff scours
        // gullies and deposits sediment as it slows near the waterline.
        let mut flow = vec![1_f32; grid.len()];
        let mut next = vec![0_f32; grid.len()];
        let mut sediment = vec![0_f32; grid.len()];
        carve_spurs(&mut grid, seed, &mut next);
        for _ in 0..12 {
            next.fill(1.);
            for (i, &h) in grid.iter().enumerate() {
                if h <= 0. {
                    continue;
                }
                let x = i % SIZE;
                let z = i / SIZE;
                let mut low = i;
                for j in [
                    index(x + 1, z),
                    index(x + SIZE - 1, z),
                    index(x, z + 1),
                    index(x, z + SIZE - 1),
                ] {
                    if grid[j] < grid[low] {
                        low = j
                    }
                }
                if low == i {
                    continue;
                }
                next[low] += flow[i] * 0.91;
                let cut = (flow[i].sqrt() * 0.39 * (h - grid[low]) / CELL).min(2.);
                sediment[i] -= cut;
                sediment[low] += cut * if grid[low] < 12. { 0.86 } else { 0.22 };
            }
            for (h, change) in grid.iter_mut().zip(&mut sediment) {
                *h += *change;
                *change = 0.;
            }
            std::mem::swap(&mut flow, &mut next);
        }
        smooth_relief(&mut grid, &mut next);
        // Wave abrasion cuts a bench. Sheltered low-gradient coasts retain more sand.
        for (i, h) in grid.iter_mut().enumerate() {
            if h.abs() < 80. {
                let exposure = 1. - 0.4 * (flow[i] / 12.).min(1.);
                let abrasion = (1. - h.abs() / 80.).powi(2);
                *h -= abrasion * (*h * 0.65 + 10. * exposure);
            }
            let x = (i % SIZE) as f32 * CELL - PERIOD / 2. - FIELD_X;
            let z = (i / SIZE) as f32 * CELL - PERIOD / 2.;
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
                let fold = crate::world::noise(point, 31) + 0.43 * crate::world::noise(point, 107);
                let width = (175. + 82. * fold).clamp(80., 300.);
                let inland = ramp(-120., 60., -x);
                let grade = ramp(0., 96. + inland * (width - 96.), margin);
                *h = FIELD_HEIGHT + (*h - FIELD_HEIGHT) * grade;
            }
        }
        let coast = beaches(&mut grid, &mut next, &mut sediment);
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
    pub fn elevation_map(&self) -> Vec<[u8; 4]> {
        self.grid
            .iter()
            .enumerate()
            .map(|(i, &height)| {
                let (x, z) = (i % SIZE, i / SIZE);
                let [lo, hi] = ((height.max(0.) * 16.) as u16).to_le_bytes();
                let slope = |a: f32, b: f32| (128. + (a - b) * (64. / (6. * CELL))).round() as u8;
                [
                    lo,
                    hi,
                    slope(self.at(x + SIZE - 3, z), self.at(x + 3, z)),
                    slope(self.at(x, z + SIZE - 3), self.at(x, z + 3)),
                ]
            })
            .collect()
    }
    pub fn grass_in_reach(&self, eye: glam::Vec3) -> bool {
        let x = (eye.x / CELL).floor() as i32 + SIZE as i32 / 2;
        let z = (eye.z / CELL).floor() as i32 + SIZE as i32 / 2;
        let minimum = (eye.y - 47.).max(6.);
        (z - 3..=z + 4).any(|j| (x - 3..=x + 4).any(|i| self.at(i as usize, j as usize) >= minimum))
    }
    pub fn horizon_light(&self, x: usize, z: usize, normal: [f32; 3]) -> [u8; 4] {
        let h = self.at(x, z);
        if h < -24. {
            return [255, 0, 0, 0];
        }
        let n = glam::Vec3::from_array(normal).normalize();
        let mut occlusion = 0.;
        let mut bounce = 0.;
        for (dx, dz) in [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ] {
            let axis = Vec2::new(dx as f32, dz as f32);
            let run = axis.length() * CELL;
            let mut horizon = -1.;
            let mut wall = 0.;
            for step in [1, 3, 8, 21, 55] {
                let y = self
                    .at(
                        (x as i32 + dx * step) as usize,
                        (z as i32 + dz * step) as usize,
                    )
                    .max(0.);
                let rise = (y - h) / (step as f32 * run);
                if rise > horizon {
                    horizon = rise;
                    wall = y;
                }
            }
            let facing = axis.normalize().dot(Vec2::new(n.x, n.z));
            let blocked = (facing + n.y * horizon).max(0.).powi(2) / (1. + horizon * horizon);
            let reflectance = 0.12 + 0.1 * ramp(300., 600., wall) + 0.52 * ramp(800., 1150., wall);
            occlusion += blocked;
            bounce += blocked * reflectance;
        }
        let sky = (1. - 1.65 * occlusion / 8.).clamp(0.16, 1.);
        [(sky * 255.) as u8, (bounce * 255. / 8.) as u8, 0, 0]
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
        self.interpolate(p, |_| 0.).0
    }
    pub(crate) fn water_bed(&self, p: Vec2, sector: Vec2, coast: &[u8]) -> Vec2 {
        let q = (p + Vec2::splat(PERIOD * 0.5)) / CELL;
        let f = q - q.floor();
        let x = q.x.floor() as i32 as usize % SIZE;
        let z = q.y.floor() as i32 as usize % SIZE;
        let bed = |x, z| {
            let depth = ((24. - self.at(x, z)) * 2.) as u8 as f32 * 0.5 - 24.;
            let shore = coast.get(index(x, z)).copied().unwrap_or(255) as f32 - 96.;
            Vec2::new(depth, shore)
        };
        let row = |z| bed(x, z).lerp(bed(x + 1, z), f.x);
        row(z).lerp(row(z + 1), f.y) + Vec2::new(1., 2.) * subsidence(p + sector * PERIOD)
    }
    pub fn sample_region(&self, p: Vec2, sector: Vec2) -> f32 {
        self.surface_plane(p, sector).0
    }
    pub(crate) fn surface_plane(&self, p: Vec2, sector: Vec2) -> (f32, Vec2) {
        self.interpolate(p, |v| subsidence(v + sector * PERIOD))
    }
    fn interpolate(&self, p: Vec2, lower: impl Fn(Vec2) -> f32) -> (f32, Vec2) {
        let q = (p + Vec2::splat(PERIOD * 0.5)) / CELL;
        let f = q - q.floor();
        let x = q.x.floor() as i32 as usize;
        let z = q.y.floor() as i32 as usize;
        let (x, z) = (x % SIZE, z % SIZE);
        let origin = p - f * CELL;
        let h = self.at(x, z) - lower(origin);
        let d = self.at(x + 1, z + 1) - lower(origin + CELL);
        let b = self.at(x + 1, z) - lower(origin + Vec2::X * CELL);
        let c = self.at(x, z + 1) - lower(origin + Vec2::Y * CELL);
        // Use the same diagonal as the near-field triangles.
        if f.x + f.y <= 1. {
            (
                h + f.x * (b - h) + f.y * (c - h),
                Vec2::new(b - h, c - h) / CELL,
            )
        } else {
            (
                d + (1. - f.x) * (c - d) + (1. - f.y) * (b - d),
                Vec2::new(d - c, d - b) / CELL,
            )
        }
    }
    /// Estimate air deflected upward on the windward face and downward in
    /// the lee. Wider terrain features affect the flow higher above ground.
    /// The boundary condition for shallow slopes is w = U · grad(height).
    pub fn ridge_wind(&self, point: Vec2, altitude: f32, wind: Vec2) -> f32 {
        let speed = wind.length();
        if speed < 0.01 {
            return 0.;
        }
        let direction = wind / speed;
        let clearance = (altitude - self.sample(point).max(0.)).max(0.);
        let height = |p| self.sample(p).max(0.);
        let mut vertical = 0.;
        // Average slopes at several lengths to avoid turning individual
        // 16 m terrain triangles into sharp gusts. Water is flat.
        for (radius, weight) in [(80., 0.25), (240., 0.45), (640., 0.30)] {
            let span = direction * radius;
            let slope = (height(point + span) - height(point - span)) / (2. * radius);
            vertical += weight * speed * slope.atan().sin() * (-clearance / radius).exp();
        }
        vertical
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

//! Live weather as the renderer sees it: cloud cover, rain, wet surfaces and
//! lightning. `src/weather.ts` decides what the weather does.
use crate::{terrain::Terrain, world::PERIOD};
use glam::{Vec2, Vec3};

const SPAN: f32 = 40960.;
const ORIGIN_RANGE: f32 = 1500.;
const CELLS: [[f32; 4]; 5] = [
    [-450., -12300., 3920., 4760.],
    [15100., -3200., 3700., 6250.],
    [-16600., 1200., 3950., 6750.],
    [6900., 16300., 3560., 5750.],
    [-14800., -16400., 3650., 4800.],
];
pub const UNIFORMS: usize = 24 + 4 * CELLS.len();
/// Cloud base and top in metres, as in `weather.wgsl`.
const BASE: f32 = 670.;
const TOP: f32 = 2680.;
/// The rain fills a box around the camera. The map repeats a whole number of
/// boxes, so drops never jump at its seam.
const BOX: f32 = 128.;
const FALL: f32 = 9.;
const FLASH: f32 = 0.8;
/// Rows of eight texels in the cached sunlight volume.
pub const ROWS: u32 = 32;

struct Bolt {
    top: Vec3,
    ground: f32,
    seed: f32,
    age: f32,
}

#[derive(Default)]
pub struct Storm {
    pub origin: Vec2,
    pub cover: f32,
    pub rain: f32,
    wet: f32,
    pub convection: f32,
    pub peak_rain: f32,
    pub steering: Vec2,
    skin: f32,
    pub raindrops: u32,
    /// How far the clouds have drifted since the start of the flight.
    pub drift: Vec2,
    fallen: Vec3,
    bolt: Option<Bolt>,
    seed: f32,
    beads: f32,
    row: u32,
    fresh: bool,
}

/// One return stroke and one weaker flicker. More would risk a strobe.
fn flash(age: f32) -> f32 {
    let stroke = |start: f32, decay: f32| {
        if age < start {
            0.
        } else {
            (-(age - start) * decay).exp()
        }
    };
    (stroke(0., 9.) + 0.7 * stroke(0.2, 6.)) * (1. - age / FLASH).max(0.)
}

impl Storm {
    pub fn new(seed: Vec2) -> Self {
        Self {
            origin: (seed - 0.5) * ORIGIN_RANGE,
            ..Default::default()
        }
    }

    pub fn set(&mut self, cover: f32, rain: f32, wet: f32, cut: bool) {
        self.fresh |= cut || self.raindrops == 0;
        (self.cover, self.rain, self.wet) = (cover, rain, wet);
        if cut {
            self.bolt = None;
            self.beads = 0.;
        }
    }

    pub fn soak(&mut self, height: f32, speed: f32, dt: f32) {
        let rain = self.rain_at(height);
        let target = (rain * 2.).min(1.);
        if dt == 0. {
            self.skin = target;
            return;
        }
        let rate = if target > self.skin {
            1.2
        } else {
            0.03 + speed.min(400.) * 0.001
        };
        self.skin += (target - self.skin) * (1. - (-rate * dt).exp());
        if self.skin < 0.001 {
            self.skin = 0.;
        }
    }

    pub fn cell(&self, position: Vec2) -> [f32; 4] {
        let mut nearest = [0.; 4];
        let mut best = f32::MAX;
        for [x, z, radius, top] in CELLS {
            let d = Vec2::new(x, z) - position + self.drift - self.origin;
            let delta = d - (d / SPAN).round() * SPAN;
            let distance = delta.length_squared() / (radius * radius);
            if distance < best {
                best = distance;
                nearest = [delta.x, -delta.y, radius, top];
            }
        }
        nearest
    }

    /// Rebuild every row of the sunlight volume in the next frame.
    pub fn redraw(&mut self) {
        self.fresh = true;
    }

    /// Begin a new flight under the same sky.
    pub fn restart(&mut self) {
        self.drift = Vec2::ZERO;
        self.bolt = None;
        self.skin = 0.;
    }

    pub fn strike(&mut self, from: Vec3, offset: Vec2, terrain: &Terrain, sector: Vec2) {
        let point = Vec2::new(from.x, from.z) + offset;
        let crossed = (point / PERIOD).round();
        let ground = terrain.surface_in(point - crossed * PERIOD, sector + crossed);
        let world = point + sector * PERIOD;
        let height = BASE + 0.2 * (TOP - BASE);
        self.seed = (self.seed + 0.618_034).fract();
        self.bolt = Some(Bolt {
            top: Vec3::new(world.x, height.max(ground + 450.), world.y),
            ground,
            seed: self.seed,
            age: 0.,
        });
    }

    pub fn advance(&mut self, dt: f32, wind: Vec2) {
        self.drift += self.steering * dt;
        self.drift -= (self.drift / SPAN).round() * SPAN;
        self.fallen += (Vec3::new(wind.x, 0., wind.y) - Vec3::Y * FALL) * dt;
        self.fallen = self.fallen.map(|v| v.rem_euclid(BOX));
        if let Some(bolt) = &mut self.bolt {
            bolt.age += dt;
            if bolt.age >= FLASH {
                self.bolt = None;
            }
        }
    }

    /// Rain at this height. None falls above the clouds.
    pub fn rain_at(&self, height: f32) -> f32 {
        self.rain * (1. - (height - BASE) / (0.5 * (TOP - BASE))).clamp(0., 1.)
    }

    pub fn striking(&self) -> bool {
        self.bolt.is_some()
    }

    pub fn wet(&self) -> bool {
        self.wet > 0.
    }

    /// Raindrops to draw around a camera at this height.
    pub fn drops(&self, height: f32) -> u32 {
        (self.raindrops as f32 * self.rain_at(height).sqrt()) as u32
    }

    /// New drops to land on the lens this step.
    pub fn beads(&mut self, dt: f32, height: f32, airspeed: f32) -> usize {
        let rate = self.rain_at(height) * (58. + 210. * (airspeed / 180.).min(1.));
        self.beads += rate * dt;
        let count = self.beads as usize;
        self.beads -= count as f32;
        count
    }

    /// Rows of the sunlight volume to rebuild this frame, as (first, count).
    /// Slow changes spread over many frames. A cut rebuilds it all.
    pub fn refresh(&mut self) -> (u32, u32) {
        if std::mem::take(&mut self.fresh) {
            self.row = 0;
            return (0, ROWS);
        }
        self.row = (self.row + 1) % ROWS;
        (self.row, 1)
    }

    pub fn uniforms(
        &self,
        data: &mut [f32],
        eye: Vec3,
        velocity: Vec3,
        wind: Vec2,
        region: Vec2,
        row: u32,
    ) {
        let deck = self.cover * (1. - self.convection);
        data[..4].copy_from_slice(&[deck, self.rain, self.wet, row as f32]);
        data[5] = wind.length();
        if let Some(bolt) = &self.bolt {
            let delta = bolt.top - Vec3::new(region.x, 0., region.y) - eye;
            let near = delta - (delta.with_y(0.) / (5. * PERIOD)).round() * (5. * PERIOD);
            data[4] = flash(bolt.age) / (1. + near.length_squared() / 4.5e7);
            data[6] = bolt.seed;
            data[7] = bolt.ground;
            data[8..11].copy_from_slice(&(eye + near).to_array());
        }
        data[12..15].copy_from_slice(&self.fallen.to_array());
        let speed = Vec3::new(wind.x, -FALL, wind.y) - velocity;
        data[16..19].copy_from_slice(&speed.to_array());
        data[19] = self.skin;
        data[20..24].copy_from_slice(&[
            self.convection,
            self.peak_rain,
            self.steering.x,
            self.steering.y,
        ]);
        data[24..UNIFORMS].copy_from_slice(CELLS.as_flattened());
        data[11] = self.origin.x / ORIGIN_RANGE;
        data[15] = self.origin.y / ORIGIN_RANGE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_northbound_route_crosses_one_drifting_cell_through_the_map_seam() {
        let mut storm = Storm::new(Vec2::splat(0.5));
        storm.steering = Vec2::new(3., 20.);
        let [x, north, radius, _] = storm.cell(Vec2::ZERO);
        assert!(north > 10000. && x.abs() < radius);
        let at_seam = Vec2::NEG_Y * (PERIOD / 2.);
        assert_eq!(
            storm.cell(at_seam),
            storm.cell(at_seam + Vec2::Y * 5. * PERIOD)
        );
        storm.advance(50., Vec2::ZERO);
        let [east, ahead, _, _] = storm.cell(Vec2::NEG_Y * 10000.);
        assert_eq!(east, x + 150.);
        assert_eq!(ahead, north - 11000.);
        assert!(east.hypot(ahead) < radius * 0.42);
        let [east, ahead, r, _] = storm.cell(Vec2::NEG_Y * 18000.);
        assert!(east.hypot(ahead) > r);
    }

    #[test]
    fn water_persists_on_the_skin_and_clears_faster_in_flight() {
        let mut storm = Storm::default();
        storm.set(1., 1., 1., true);
        storm.soak(3100., 200., 0.);
        assert_eq!(storm.skin, 0.);
        storm.soak(300., 200., 3.);
        assert!(storm.skin > 0.9);
        storm.set(1., 0., 1., false);
        storm.soak(300., 0., 5.);
        assert!(storm.skin > 0.75);
        storm.soak(300., 200., 5.);
        assert!((0.1..0.3).contains(&storm.skin));
        storm.restart();
        assert_eq!(storm.skin, 0.);
    }

    #[test]
    fn rain_stops_above_the_clouds_and_costs_nothing_when_dry() {
        let mut storm = Storm {
            raindrops: 1000,
            ..Default::default()
        };
        assert_eq!(storm.drops(100.), 0);
        storm.set(1., 1., 1., false);
        assert_eq!(storm.drops(100.), 1000);
        assert!((1..1000).contains(&storm.drops(1200.)));
        assert_eq!(storm.drops(3000.), 0);
        let count = |storm: &mut Storm, height, speed| -> usize {
            (0..120)
                .map(|_| storm.beads(1. / 120., height, speed))
                .sum()
        };
        assert!(count(&mut storm, 100., 180.) > 3 * count(&mut storm, 100., 0.));
        assert_eq!(count(&mut storm, 3000., 180.), 0);
        assert!(storm.wet());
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

    #[test]
    fn slow_changes_rebuild_the_clouds_in_turn_and_a_cut_rebuilds_them_at_once() {
        let mut storm = Storm {
            raindrops: 1,
            ..Default::default()
        };
        storm.set(0.5, 0., 0., true);
        assert_eq!(storm.refresh(), (0, ROWS));
        let mut rows: Vec<_> = (0..ROWS).map(|_| storm.refresh()).collect();
        storm.redraw();
        assert_eq!(storm.refresh(), (0, ROWS));
        rows.sort_unstable();
        assert_eq!(rows, (0..ROWS).map(|i| (i, 1)).collect::<Vec<_>>());
    }
}

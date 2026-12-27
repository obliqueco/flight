//! Live weather as the renderer sees it: cloud cover, rain, wet surfaces and
//! lightning. `src/weather.ts` decides what the weather does.
use crate::{terrain::Terrain, world::wrap};
use glam::{Vec2, Vec3};

pub const UNIFORMS: usize = 20;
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
    /// From the camera when it struck. Far strikes lie beyond the map tile.
    top: Vec3,
    ground: f32,
    seed: f32,
    age: f32,
}

#[derive(Default)]
pub struct Storm {
    pub cover: f32,
    pub rain: f32,
    wet: f32,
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
    pub fn set(&mut self, cover: f32, rain: f32, wet: f32, cut: bool) {
        self.fresh |= cut || self.raindrops == 0;
        (self.cover, self.rain, self.wet) = (cover, rain, wet);
    }

    /// Rebuild every row of the sunlight volume in the next frame.
    pub fn redraw(&mut self) {
        self.fresh = true;
    }

    /// Begin a new flight under the same sky.
    pub fn restart(&mut self) {
        self.drift = Vec2::ZERO;
        self.bolt = None;
    }

    pub fn strike(&mut self, from: Vec3, offset: Vec2, terrain: &Terrain, sector: Vec2) {
        let p = Vec2::new(wrap(from.x + offset.x), wrap(from.z + offset.y));
        let height = BASE + 0.2 * (TOP - BASE);
        self.seed = (self.seed + 0.618_034).fract();
        self.bolt = Some(Bolt {
            top: Vec3::new(offset.x, height - from.y, offset.y),
            ground: terrain.surface_in(p, sector),
            seed: self.seed,
            age: 0.,
        });
    }

    pub fn advance(&mut self, dt: f32, wind: Vec2) {
        self.drift += wind * dt;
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
        let rate = self.rain_at(height) * (16. + 95. * (airspeed / 180.).min(1.));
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
        data[..4].copy_from_slice(&[self.cover, self.rain, self.wet, row as f32]);
        data[5] = wind.length();
        if let Some(bolt) = &self.bolt {
            let near = bolt.top - velocity * bolt.age;
            data[4] = flash(bolt.age) / (1. + near.length_squared() / 2.5e8);
            data[6] = bolt.seed;
            data[7] = bolt.ground;
            data[8..11].copy_from_slice(&(eye + near).to_array());
        }
        data[12..15].copy_from_slice(&self.fallen.to_array());
        let speed = Vec3::new(wind.x, -FALL, wind.y) - velocity;
        data[16..19].copy_from_slice(&speed.to_array());
        // Puddles stay put on the ground while the map moves in tiles.
        data[11] = region.x;
        data[15] = region.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

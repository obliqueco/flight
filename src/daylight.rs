//! Sun, moon and the shadows that move with them. `src/daytime.ts` runs the
//! clock. One key light serves the whole scene: the sun by day and the moon by
//! night. They swap at twilight, when neither casts any light.
use crate::terrain::{CELL, SIZE, Terrain};
use glam::Vec3;
use std::f32::consts::TAU;

pub const UNIFORMS: usize = 16;
/// Tilt of the sun's path above the northern horizon, in radians.
const TILT: f32 = 0.56;
/// Shadows never stretch further than this height of the key light allows.
const LOWEST: f32 = 0.1;
/// Turn of the key light, in radians, that is worth new shadows.
const TURN: f32 = 0.006;
/// Lines of terrain to shade, and then to upload, in one frame.
const SWEEP: usize = 32;
const UPLOAD: usize = 64;

#[derive(Clone, Copy)]
pub struct Daylight {
    pub sun: Vec3,
    pub key: Vec3,
    /// Key light and ambient light relative to a low morning sun.
    light: Vec3,
    ambient: Vec3,
    night: f32,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Default for Daylight {
    fn default() -> Self {
        Self::at(0.15)
    }
}

impl Daylight {
    /// Phase 0 is sunrise, 0.25 noon, 0.5 sunset and 0.75 midnight.
    pub fn at(phase: f32) -> Self {
        let (up, east) = (phase * TAU).sin_cos();
        let sun = Vec3::new(east, up * TILT.sin(), -up * TILT.cos());
        let height = sun.y;
        let moonlit = height < -0.035;
        let mut key = if moonlit { -sun } else { sun };
        key.y = key.y.max(LOWEST);
        let low = Vec3::new(0.95, 0.48, 0.2);
        let high = Vec3::new(1.04, 1.12, 1.24);
        let light = if moonlit {
            Vec3::new(0.011, 0.02, 0.04) * smooth(0.035, 0.22, -height)
        } else {
            low.lerp(Vec3::ONE, smooth(0.02, 0.27, height))
                .lerp(high, smooth(0.27, 0.5, height))
                * smooth(-0.035, 0.09, height)
        };
        let dark = Vec3::new(0.011, 0.015, 0.027);
        let dusk = Vec3::new(0.4, 0.36, 0.46);
        let ambient = dark
            .lerp(dusk, smooth(-0.22, 0., height))
            .lerp(Vec3::ONE, smooth(-0.02, 0.24, height));
        Self {
            sun,
            key: key.normalize(),
            light,
            ambient,
            night: smooth(0.03, -0.17, height),
        }
    }

    pub fn uniforms(&self, data: &mut [f32]) {
        data[..3].copy_from_slice(&self.key.to_array());
        data[4..7].copy_from_slice(&self.light.to_array());
        data[7] = self.night;
        data[8..11].copy_from_slice(&self.ambient.to_array());
        data[12..15].copy_from_slice(&self.sun.to_array());
    }
}

/// Heights of the shadows that hills cast, swept away from the light one line
/// at a time over a repeating map.
pub struct Shades {
    /// Depth, shadow height, shore distance and sand, as the shaders read them.
    pub texels: Vec<[u8; 4]>,
    horizon: Vec<f32>,
    toward: Vec3,
    line: usize,
}

impl Shades {
    pub fn new(terrain: &Terrain, coast: Vec<[u8; 2]>, toward: Vec3) -> Self {
        let texels = coast
            .into_iter()
            .enumerate()
            .map(|(i, [distance, sand])| {
                let depth = (24. - terrain.at(i % SIZE, i / SIZE)) * 2.;
                [depth.clamp(0., 255.) as u8, 0, distance, sand]
            })
            .collect();
        let mut shades = Self {
            texels,
            horizon: vec![0.; SIZE],
            toward,
            line: 0,
        };
        shades.sweep(terrain, 2 * SIZE);
        shades.line = 3 * SIZE;
        shades
    }

    fn sweep(&mut self, terrain: &Terrain, lines: usize) {
        let d = self.toward;
        let by_row = d.z.abs() >= d.x.abs();
        let (along, across) = if by_row { (d.z, d.x) } else { (d.x, d.z) };
        let slide = across / along.abs();
        let fall = CELL * d.y / along.abs();
        for line in self.line..self.line + lines {
            let at = line % SIZE;
            let at = if along < 0. { at } else { SIZE - 1 - at };
            let offset = (slide * line as f32).rem_euclid(SIZE as f32);
            let shift = offset as usize;
            let fraction = offset.fract();
            if line >= SIZE {
                for i in 0..SIZE {
                    let (x, z) = if by_row { (i, at) } else { (at, i) };
                    let j = (i + shift) % SIZE;
                    let shadow = self.horizon[j] - fall;
                    let next = self.horizon[(j + 1) % SIZE] - fall;
                    let height = shadow + (next - shadow) * fraction;
                    self.texels[z * SIZE + x][1] = (height / 8.).round().clamp(0., 255.) as u8;
                }
            }
            for i in 0..SIZE {
                let (x, z) = if by_row { (i, at) } else { (at, i) };
                let adjacent = if by_row {
                    (x + SIZE - 1, z)
                } else {
                    (x, z + SIZE - 1)
                };
                let height = terrain.at(x, z);
                let blocker = height + (terrain.at(adjacent.0, adjacent.1) - height) * fraction;
                let ray = &mut self.horizon[(i + shift) % SIZE];
                *ray = (*ray - fall).max(blocker);
            }
        }
        self.line += lines;
    }

    /// Follow the light, and return the rows of texels to upload.
    pub fn follow(&mut self, terrain: &Terrain, key: Vec3, cut: bool) -> std::ops::Range<usize> {
        if cut || (self.line >= 3 * SIZE && self.toward.dot(key) < TURN.cos()) {
            self.toward = key;
            self.line = 0;
            self.horizon.fill(0.);
        }
        if cut {
            self.sweep(terrain, 2 * SIZE);
            self.line = 3 * SIZE;
            return 0..SIZE;
        }
        if self.line < 2 * SIZE {
            self.sweep(terrain, SWEEP);
            return 0..0;
        }
        if self.line >= 3 * SIZE {
            return 0..0;
        }
        let row = self.line - 2 * SIZE;
        self.line += UPLOAD;
        row..row + UPLOAD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_never_jumps_and_the_moon_takes_over_in_the_dark() {
        let mut last = Daylight::at(0.);
        let steps = 20_000;
        for i in 1..=steps {
            let now = Daylight::at(i as f32 / steps as f32);
            assert!((now.key.length() - 1.).abs() < 1e-4 && now.key.y > 0.09);
            assert!((now.light - last.light).abs().max_element() < 0.01);
            assert!((now.ambient - last.ambient).abs().max_element() < 0.01);
            if now.key.dot(last.key) < 0.99 {
                assert!(now.light.max_element() < 1e-3 && last.light.max_element() < 1e-3);
            }
            last = now;
        }
        let (noon, midnight) = (Daylight::at(0.25), Daylight::at(0.75));
        assert!(noon.night == 0. && midnight.night == 1.);
        assert!(noon.light.x > 10. * midnight.light.x);
        assert!(midnight.light.min_element() > 0.);
        assert!(midnight.key.y > 0.4);
        let mut data = [0.; UNIFORMS];
        midnight.uniforms(&mut data);
        // The shaders draw the moon opposite the sun, where the key light is.
        assert!(Vec3::from_slice(&data[12..]).dot(Vec3::from_slice(&data)) < -0.999);
        assert_eq!(data[7], 1.);
    }

    #[test]
    fn hills_shade_the_side_away_from_the_light_across_the_seams() {
        let terrain = Terrain::generate();
        let coast = vec![[0; 2]; SIZE * SIZE];
        let mut shades = Shades::new(&terrain, coast, Vec3::new(0.43, 0.275, -0.86));
        assert_eq!(
            shades.texels[0][0],
            ((24. - terrain.at(0, 0)) * 2.).clamp(0., 255.) as u8
        );
        for key in [
            Vec3::new(0.43, 0.275, -0.86),
            Vec3::new(-0.9, 0.2, -0.3),
            Vec3::new(0.9, 0.2, 0.3),
        ] {
            let key = key.normalize();
            assert_eq!(shades.follow(&terrain, key, true), 0..SIZE);
            let height = |x: i32, z: i32| {
                let wrap = |v: i32| v.rem_euclid(SIZE as i32) as usize;
                terrain.at(wrap(x), wrap(z))
            };
            let (mut wrong, mut dark) = (0, 0);
            for i in 0..4000 {
                let (x, z) = (
                    (i * 7919) % SIZE as i32,
                    (i * 104_729 % 1_000_003) % SIZE as i32,
                );
                // March toward the light and find the highest blocking ray.
                let mut shadow = 0_f32;
                for step in 1..700 {
                    let run = step as f32 * 0.75;
                    let level = key.x.hypot(key.z);
                    let px = x as f32 + run * key.x / level;
                    let pz = z as f32 + run * key.z / level;
                    let rise = run * CELL * key.y / level;
                    shadow = shadow.max(height(px.round() as i32, pz.round() as i32) - rise);
                }
                let found = shades.texels[z as usize * SIZE + x as usize][1] as f32 * 8.;
                dark += u32::from(shadow > height(x, z).max(0.) + 24.);
                wrong += u32::from((found - shadow).abs() > 40.);
            }
            assert!(dark > 100, "{dark} shaded");
            assert!(wrong < 80, "{wrong} of 4000 points differ");
        }
    }

    #[test]
    fn a_moving_light_shares_the_work_between_frames() {
        let terrain = Terrain::generate();
        let start = Vec3::new(0.43, 0.275, -0.86).normalize();
        let mut shades = Shades::new(&terrain, vec![[0; 2]; SIZE * SIZE], start);
        assert_eq!(shades.follow(&terrain, start, false), 0..0);
        let key = Vec3::new(0.5, 0.3, -0.8).normalize();
        let mut rows = 0;
        for _ in 0..2 * SIZE / SWEEP + SIZE / UPLOAD {
            rows += shades.follow(&terrain, key, false).len();
        }
        assert_eq!(rows, SIZE);
        let stepped = shades.texels.clone();
        shades.follow(&terrain, key, true);
        assert!(stepped == shades.texels);
    }
}

use crate::view::Pose;
use std::collections::HashMap;
use strata_engine::math::Vec3;

const MAX_BEADS: usize = 2048;
const COLUMNS: usize = 64;
const ROWS: usize = 40;
const TILES: usize = COLUMNS * ROWS;
const MAX_TRACK: f32 = 0.55;
const MARGIN: f32 = 0.05;
pub const BUFFER_SIZE: usize = (1 + TILES + 2 * 12 * MAX_BEADS) * size_of::<[f32; 4]>();

struct Face {
    points: [Vec3; 3],
    normal: Vec3,
    adjacent: [usize; 3],
    area: f32,
}

struct Bead {
    face: usize,
    head: Vec3,
    tail: Vec3,
    velocity: Vec3,
    radius: f32,
    age: f32,
    lifetime: f32,
}

impl Bead {
    fn slide(&mut self, faces: &[Face], force: Vec3, dt: f32) -> bool {
        let n = faces[self.face].normal;
        let pull = force - n * force.dot(n);
        let adhesion = (0.0042 / self.radius).powi(2);
        let drive = pull * (1. - adhesion / pull.length().max(0.001)).max(0.);
        let drag = 18. + 0.048 / self.radius;
        self.velocity += (drive / drag - self.velocity) * (1. - (-drag * dt).exp());
        let mut to = self.head + self.velocity.clamp_length_max(9.) * dt;
        for _ in 0..8 {
            let face = &faces[self.face];
            let n = face.normal;
            to -= n * (to - face.points[0]).dot(n);
            let mut crossing = 1.;
            let mut next = usize::MAX;
            for i in 0..3 {
                let a = face.points[i];
                let inward = n.cross(face.points[(i + 1) % 3] - a);
                let end = (to - a).dot(inward);
                if end < -1e-7 {
                    let start = (self.head - a).dot(inward).max(0.);
                    let t = start / (start - end);
                    if t < crossing {
                        crossing = t;
                        next = face.adjacent[i];
                    }
                }
            }
            self.head = self.head.lerp(to, crossing);
            if crossing == 1. {
                self.tail = self.tail.lerp(self.head, 1. - (-4. * dt).exp());
                self.tail = self.head + (self.tail - self.head).clamp_length_max(MAX_TRACK);
                return true;
            }
            if next == usize::MAX || n.dot(faces[next].normal) < 0.45 {
                return false;
            }
            self.face = next;
            let normal = faces[next].normal;
            self.velocity -= normal * self.velocity.dot(normal);
        }
        false
    }
}

fn tile(p: Vec3) -> usize {
    let x = ((p.x + 8.) * 4.) as usize;
    let z = ((p.z + 10.) * 2.) as usize;
    z.min(ROWS - 1) * COLUMNS + x.min(COLUMNS - 1)
}

pub struct Runoff {
    faces: Vec<Face>,
    beads: Vec<Bead>,
    tiles: Vec<Vec<usize>>,
    data: Vec<[f32; 4]>,
    seed: u32,
    carry: f32,
    air: Vec3,
}

impl Runoff {
    pub fn new(triangles: impl Iterator<Item = [Vec3; 3]>) -> Self {
        let mut faces = Vec::new();
        let mut edges = HashMap::<_, (usize, usize)>::new();
        let mut area = 0.;
        for points in triangles {
            let [a, b, c] = points;
            let cross = (b - a).cross(c - a);
            if cross.length_squared() < 1e-12 {
                continue;
            }
            area += 0.5 * cross.length();
            let id = faces.len();
            faces.push(Face {
                points,
                normal: cross.normalize(),
                adjacent: [usize::MAX; 3],
                area,
            });
            let key = points.map(|p| (p * 10000.).round().as_ivec3());
            for i in 0..3 {
                let (from, to) = (key[i], key[(i + 1) % 3]);
                if let Some((other, side)) = edges.remove(&(to, from)) {
                    faces[other].adjacent[side] = id;
                    faces[id].adjacent[i] = other;
                } else {
                    edges.insert((from, to), (id, i));
                }
            }
        }
        Self {
            faces,
            beads: Vec::with_capacity(MAX_BEADS),
            tiles: vec![Vec::new(); TILES],
            data: vec![[0.; 4]; TILES + 1],
            seed: 0,
            carry: 0.,
            air: Vec3::ZERO,
        }
    }

    pub fn clear(&mut self) {
        self.beads.clear();
        self.carry = 0.;
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }

    fn land(&mut self, incident: Vec3, shear: f32) {
        let area = self.random() * self.faces.last().unwrap().area;
        let face = self.faces.partition_point(|f| f.area < area);
        let exposure = -self.faces[face].normal.dot(incident);
        if exposure <= self.random() {
            return;
        }
        let [a, b, c] = self.faces[face].points;
        let head = a.lerp(b.lerp(c, self.random()), self.random().sqrt());
        let radius = (0.002 + 0.007 * self.random().powi(2)) * (1. - 0.22 * shear);
        let lifetime = (1.6 + 3.7 * self.random()) / (1. + 4. * shear);
        self.beads.push(Bead {
            face,
            head,
            tail: head,
            velocity: Vec3::ZERO,
            radius,
            age: 0.,
            lifetime,
        });
    }

    pub fn advance(
        &mut self,
        dt: f32,
        pose: Pose,
        acceleration: Vec3,
        wind: Vec3,
        rain: f32,
        mut shed: impl FnMut(Vec3, Vec3, f32),
    ) {
        let local = pose.body.conjugate();
        self.air = local * (wind - pose.velocity);
        if dt <= 0. || (self.beads.is_empty() && rain <= 0.) {
            return;
        }
        let gravity = local * (Vec3::NEG_Y * 9.81 - acceleration.clamp_length_max(98.1));
        let speed = self.air.length();
        let shear = (speed / 165.).min(1.);
        let force = gravity + self.air * (0.0045 * speed).min(1.2);
        self.beads.retain_mut(|bead| {
            bead.age += dt;
            if bead.age >= bead.lifetime {
                return false;
            }
            if bead.slide(&self.faces, force, dt) {
                return true;
            }
            if bead.radius > 0.003 {
                shed(
                    pose.body * bead.head,
                    pose.velocity + pose.body * bead.velocity,
                    bead.radius,
                );
            }
            false
        });
        let incident = (self.air.clamp_length_max(26.) - local * Vec3::Y * 9.).normalize_or_zero();
        self.carry += rain * dt * (5600. + 12500. * shear);
        let count = self.carry as usize;
        self.carry -= count as f32;
        for _ in 0..count {
            if self.beads.len() >= MAX_BEADS {
                break;
            }
            self.land(incident, shear);
        }
        for bucket in &mut self.tiles {
            bucket.clear();
        }
        for i in 0..self.beads.len() {
            let (previous, rest) = self.beads.split_at_mut(i);
            let drop = &mut rest[0];
            let bucket = &mut self.tiles[tile(drop.head)];
            if let Some(other) = bucket.iter().copied().find(|&j| {
                let other = &previous[j];
                drop.head.distance_squared(other.head) < (drop.radius + other.radius).powi(2)
            }) {
                let other = &mut previous[other];
                other.radius = (other.radius.powi(3) + drop.radius.powi(3))
                    .cbrt()
                    .min(0.011);
                other.age *= 0.55;
                drop.radius = 0.;
            } else {
                bucket.push(i);
            }
        }
        self.beads.retain(|drop| drop.radius > 0.);
    }

    pub fn tracks(&mut self) -> &[[f32; 4]] {
        for bucket in &mut self.tiles {
            bucket.clear();
        }
        for (i, bead) in self.beads.iter().enumerate() {
            let start = tile(bead.tail.min(bead.head) - MARGIN);
            let end = tile(bead.tail.max(bead.head) + MARGIN);
            for row in start / COLUMNS..=end / COLUMNS {
                for x in start % COLUMNS..=end % COLUMNS {
                    self.tiles[row * COLUMNS + x].push(i);
                }
            }
        }
        self.data.truncate(1 + TILES);
        self.data[0] = self.air.extend(self.air.length()).to_array();
        for (i, bucket) in self.tiles.iter().enumerate() {
            let first = self.data.len();
            for &j in bucket {
                let d = &self.beads[j];
                let strength = (d.age * 16.).min(1.) * ((1. - d.age / d.lifetime) * 3.).min(1.);
                self.data.push(d.head.extend(d.radius).to_array());
                self.data.push(d.tail.extend(strength).to_array());
            }
            self.data[i + 1] = [first as f32, self.data.len() as f32, 0., 0.];
        }
        debug_assert!(self.data.len() * size_of::<[f32; 4]>() <= BUFFER_SIZE);
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::orientation;
    use strata_engine::math::Quat;

    const DT: f32 = 1. / 120.;

    fn wing() -> Runoff {
        let a = Vec3::new(-1., 0., -1.);
        let b = Vec3::new(-1., 0., 1.);
        let c = Vec3::new(1., 0., -1.);
        let d = Vec3::new(1., 0., 1.);
        Runoff::new([[a, b, c], [c, b, d]].into_iter())
    }

    fn drop_at(head: Vec3, radius: f32) -> Bead {
        Bead {
            face: 0,
            head,
            tail: head,
            velocity: Vec3::ZERO,
            radius,
            age: 0.,
            lifetime: 3.,
        }
    }

    fn still() -> Pose {
        Pose {
            body: Quat::IDENTITY,
            velocity: Vec3::ZERO,
            airspeed: 0.,
        }
    }

    #[test]
    fn beads_pin_until_they_merge_and_run_down_the_low_wing() {
        let mut film = wing();
        let bank = Pose {
            body: orientation(0., 0., 0.4),
            ..still()
        };
        let head = Vec3::new(-0.42, 0., -0.26);
        film.beads.push(drop_at(head, 0.002));
        let step = |film: &mut Runoff| {
            film.advance(DT, bank, Vec3::ZERO, Vec3::ZERO, 0., |_, _, _| panic!());
        };
        for _ in 0..8 {
            step(&mut film);
        }
        assert_eq!(film.beads[0].head, head);
        film.beads.push(drop_at(head + Vec3::X * 0.001, 0.002));
        step(&mut film);
        assert_eq!(film.beads.len(), 1);
        assert!((film.beads[0].radius.powi(3) - 2. * 0.002_f32.powi(3)).abs() < 1e-12);
        for _ in 0..50 {
            step(&mut film);
        }
        assert!(film.beads[0].head.x > head.x + 0.005);
        assert!(film.beads[0].head.x > film.beads[0].tail.x);
    }

    #[test]
    fn airflow_drives_water_across_mesh_seams_and_off_the_trailing_edge() {
        let mut film = wing();
        let pose = Pose {
            body: orientation(1.1, 0., 0.),
            velocity: Vec3::ZERO,
            ..still()
        };
        let wind = pose.body * Vec3::Z * 185.;
        film.beads.push(drop_at(Vec3::new(-0.2, 0., -0.6), 0.005));
        let mut shed = Vec::new();
        let mut crossed = false;
        for _ in 0..90 {
            film.advance(DT, pose, Vec3::ZERO, wind, 0., |p, v, _| shed.push((p, v)));
            if let Some(drop) = film.beads.first() {
                crossed |= drop.face == 1;
                assert_eq!(drop.head.y, 0.);
                assert!(drop.head.z >= drop.tail.z);
            }
        }
        assert!(crossed && film.beads.is_empty());
        assert_eq!(shed.len(), 1);
        assert!((pose.body.conjugate() * shed[0].0).abs_diff_eq(Vec3::new(-0.2, 0., 1.), 1e-4));
        assert!(shed[0].1.dot(wind) > 0.);
    }

    #[test]
    fn water_follows_apparent_gravity_and_stays_put_when_paused() {
        let mut film = wing();
        let p = Vec3::new(-0.4, 0., -0.2);
        film.beads.push(drop_at(p, 0.006));
        for _ in 0..20 {
            film.advance(
                DT,
                still(),
                Vec3::X * 9.,
                Vec3::ZERO,
                0.,
                |_, _, _| panic!(),
            );
        }
        assert!(film.beads[0].head.x < p.x);
        let data = film.tracks().to_vec();
        film.advance(0., still(), Vec3::Y, Vec3::ZERO, 1., |_, _, _| panic!());
        assert_eq!(film.tracks(), data);
        for _ in 0..360 {
            film.advance(DT, still(), Vec3::ZERO, Vec3::ZERO, 0., |_, _, _| panic!());
        }
        assert!(film.beads.is_empty());
    }

    #[test]
    fn dry_air_stops_new_drops_and_reset_removes_tracks() {
        let mut film = wing();
        film.advance(DT, still(), Vec3::ZERO, Vec3::ZERO, 1., |_, _, _| panic!());
        assert!(!film.beads.is_empty());
        let head = film.beads[0].head;
        let data = film.tracks();
        let [begin, end, ..] = data[tile(head) + 1];
        assert!(
            data[begin as usize..end as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .any(|pair| Vec3::from_slice(&pair[0]) == head)
        );
        film.clear();
        film.advance(DT, still(), Vec3::ZERO, Vec3::ZERO, 0., |_, _, _| panic!());
        assert_eq!(film.tracks().len(), TILES + 1);
    }
}

use super::{DrawList, Frustum, Terrain, Vertex};
use crate::terrain::{FIELD_HEIGHT, FIELD_X, RUNWAY_END};
use std::ops::Range;
use strata_engine::math::{Quat, Vec2, Vec3, vec3};

type Paint = [u8; 3];
const STEEL: Paint = [104, 119, 124];
const TRIM: Paint = [46, 58, 65];
const GLASS: Paint = [24, 39, 48];
const WHITE: Paint = [218, 218, 204];
const ORANGE: Paint = [248, 77, 18];
const YELLOW: Paint = [242, 177, 30];
const BLACK: Paint = [24, 26, 28];
const METAL: u8 = 0;
const FABRIC: u8 = 1;
const FENCE: u8 = 2;
const APPROACH: u8 = 3;
const EDGE: u8 = 4;
const BEACON: u8 = 5;
const FLOOD: u8 = 6;
const PAPI: u8 = 7;

pub(super) struct Lot {
    indices: Range<u32>,
    center: Vec3,
    extent: Vec3,
    reach: f32,
}

impl Lot {
    pub(super) fn draw(&self, pass: &mut DrawList, view: &Frustum, eye: Vec3, region: Vec2) {
        let center = self.center + vec3(FIELD_X - region.x, FIELD_HEIGHT, -region.y);
        let delta = ((eye - center).abs() - self.extent).max(Vec3::ZERO);
        if delta.length_squared() < self.reach * self.reach && view.intersects(center, self.extent)
        {
            pass.draw_indexed(self.indices.clone(), 0, 0..1);
        }
    }
}

struct Yard<'a> {
    vertices: &'a mut Vec<Vertex>,
    indices: &'a mut Vec<u32>,
}

impl Yard<'_> {
    fn lot(&mut self, reach: f32, build: impl FnOnce(&mut Self)) -> Lot {
        let first = self.vertices.len();
        let start = self.indices.len() as u32;
        build(self);
        let mut low = Vec3::splat(f32::MAX);
        let mut high = Vec3::splat(f32::MIN);
        for v in &self.vertices[first..] {
            let p = Vec3::from(v.pos);
            low = low.min(p);
            high = high.max(p);
        }
        Lot {
            indices: start..self.indices.len() as u32,
            center: (low + high) * 0.5,
            extent: (high - low) * 0.5 + Vec3::splat(6.),
            reach,
        }
    }

    fn place(&mut self, at: Vec3, yaw: f32, build: impl FnOnce(&mut Self)) {
        let first = self.vertices.len();
        build(self);
        let turn = Quat::from_rotation_y(yaw);
        for v in &mut self.vertices[first..] {
            v.pos = (turn * Vec3::from(v.pos) + at).to_array();
            v.normal = (turn * Vec3::from(v.normal)).to_array();
        }
    }

    fn face(&mut self, points: [Vec3; 4], paint: Paint, finish: u8) {
        let [a, b, _, d] = points;
        let normal = (b - a).cross(d - a).normalize_or(Vec3::Y).to_array();
        let i = self.vertices.len() as u32;
        let [r, g, b] = paint;
        self.vertices.extend(points.map(|p| Vertex {
            pos: p.to_array(),
            normal,
            color: [r, g, b, 255],
            uv: [0; 2],
            tangent: [0; 4],
            material: [finish, 0, 0, 0],
        }));
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    fn lamp(&mut self, point: Vec3, paint: Paint, kind: u8) {
        self.face([point; 4], paint, kind);
        for (v, uv) in self.vertices.iter_mut().rev().take(4).zip([
            [0, 65535],
            [65535, 65535],
            [65535, 0],
            [0, 0],
        ]) {
            v.uv = uv;
        }
    }

    fn block(&mut self, center: Vec3, size: Vec3, paint: Paint) {
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| v * size * 0.5);
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for side in [-1., 1.] {
                let c = center + n * side;
                let s = u * side;
                self.face([c - s - v, c + s - v, c + s + v, c - s + v], paint, METAL);
            }
        }
    }

    fn numeral(&mut self, at: Vec3, digit: usize, scale: f32) {
        let mask = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f][digit];
        for (i, (x, y)) in [
            (0., 2.),
            (1., 1.),
            (1., -1.),
            (0., -2.),
            (-1., -1.),
            (-1., 1.),
            (0., 0.),
        ]
        .into_iter()
        .enumerate()
        {
            if mask & (1 << i) != 0 {
                let center = at + vec3(0., y, x) * scale;
                let u = Vec3::Z * scale * if x == 0. { 1.15 } else { 0.24 };
                let v = Vec3::Y * scale * if x == 0. { 0.235 } else { 0.96 };
                self.face(
                    [
                        center - u - v,
                        center + u - v,
                        center + u + v,
                        center - u + v,
                    ],
                    WHITE,
                    METAL,
                );
            }
        }
    }

    fn distance_board(&mut self, thousands: usize) {
        let width = if thousands >= 10 { 2.05 } else { 1.45 };
        for side in [-1., 1.] {
            self.block(vec3(0., 0.2, side * 0.51), vec3(0.16, 0.4, 0.13), STEEL);
        }
        self.block(vec3(0., 1., 0.), vec3(0.22, 1.5, width), BLACK);
        let mut center = vec3(-0.127, 1., 0.);
        if thousands >= 10 {
            self.numeral(center - Vec3::Z * 0.68, 1, 0.26);
            center.z += 0.26;
        } else if thousands == 1 {
            center.z -= 0.26;
        }
        self.numeral(center, thousands % 10, 0.26);
    }

    fn hangar(&mut self, number: usize) {
        let accent = [[175, 56, 25], [29, 82, 112], [189, 114, 35]][number / 3 % 3];
        let open = number % 3 == 1;
        self.block(vec3(18.65, 6., 0.), vec3(0.7, 12., 58.), STEEL);
        self.block(vec3(-18.6, 11., 0.), vec3(0.8, 2., 57.), STEEL);
        self.block(vec3(0., 11.8, 0.), vec3(38., 0.36, 58.), TRIM);
        self.block(vec3(18.2, 4., 0.), vec3(0.1, 8., 55.), TRIM);
        for side in [-1., 1.] {
            self.block(vec3(0., 6., side * 28.55), vec3(38., 12., 0.9), STEEL);
            self.block(vec3(-18.6, 5., side * 26.5), vec3(0.8, 10., 5.), STEEL);
            self.block(vec3(0., 8.8, side * 29.1), vec3(37.8, 1.1, 0.08), accent);
            self.block(vec3(0., 10.3, side * 29.1), vec3(36., 1.26, 0.08), GLASS);
            self.block(vec3(-19.2, 5., side * 24.3), vec3(0.55, 10., 0.65), TRIM);
            for j in 0..7 {
                self.block(
                    vec3(-19.54, 0.3 + j as f32 * 0.48, side * 24.3),
                    vec3(0.15, 0.48, 0.67),
                    if j % 2 == 0 { YELLOW } else { BLACK },
                );
            }
        }
        if open {
            for i in -2..=2 {
                let x = i as f32 * 7.;
                self.block(vec3(x, 10.9, 0.), vec3(0.45, 1.2, 57.), TRIM);
                for z in [-9., 9.] {
                    self.block(vec3(x, 10.23, z), vec3(0.4, 0.14, 3.), WHITE);
                }
            }
            for z in [-18., -12., -6., 0., 6., 12., 18.] {
                self.block(vec3(17.92, 5., z), vec3(0.5, 10., 0.26), STEEL);
            }
            for z in [-13., 13.] {
                self.block(vec3(15.5, 1.5, z), vec3(4., 3., 9.), [124, 106, 74]);
                self.block(vec3(15.5, 2.4, z), vec3(4.1, 0.28, 9.1), YELLOW);
                self.block(vec3(17.9, 6.4, z), vec3(0.6, 1.3, 14.), [175, 194, 202]);
            }
        }
        for i in 0..6 {
            if open && (1..5).contains(&i) {
                continue;
            }
            let door = vec3(-19.3, 5., i as f32 * 8. - 20.);
            self.block(door, vec3(0.2, 10., 7.98), [158, 165, 161]);
            self.block(door + vec3(-0.12, 2., 0.), vec3(0.09, 1.1, 7.4), GLASS);
            for post in [-2., 0., 2.] {
                self.block(door + vec3(-0.18, 2., post), vec3(0.08, 1.1, 0.105), TRIM);
            }
            self.block(door - vec3(0.12, 4.78, 0.), vec3(0.14, 0.44, 7.98), TRIM);
            self.block(door + vec3(-0.12, 0., 3.92), vec3(0.14, 10., 0.16), STEEL);
            self.block(door + vec3(-0.12, 0.65, 0.), vec3(0.14, 0.52, 7.84), accent);
        }
        self.block(vec3(-19.5, 3., 20.), vec3(0.1, 4.9, 6.65), TRIM);
        self.numeral(vec3(-19.6, 3., 18.4), 0, 1.);
        self.numeral(vec3(-19.6, 3., 21.6), number, 1.);
        for z in [-20., -10., 0., 10., 20.] {
            self.block(vec3(-19.45, 11.2, z), vec3(1., 0.32, 1.45), TRIM);
            self.lamp(vec3(-20., 11.12, z), [255, 232, 185], FLOOD);
        }
        self.block(vec3(-19.6, 10.3, 0.), vec3(1.6, 0.45, 51.), accent);
        for side in [-1., 1.] {
            self.block(vec3(-19.12, 6., side * 27.5), vec3(0.28, 12., 0.29), TRIM);
            for i in 0..7 {
                self.block(
                    vec3(i as f32 * 5.8 - 17.4, 5.95, side * 29.05),
                    vec3(0.24, 11.9, 0.25),
                    TRIM,
                );
            }
            let roof = |x: f32, d: f32| vec3(x, 14.8 - 0.1 * d, side * d);
            self.face(
                [
                    roof(-20. * side, 0.),
                    roof(-20. * side, 30.),
                    roof(20. * side, 30.),
                    roof(20. * side, 0.),
                ],
                if number.is_multiple_of(3) {
                    [102, 121, 132]
                } else {
                    [166, 176, 177]
                },
                METAL,
            );
            for x in [-19., 19.] {
                let a = roof(x, 0.);
                let b = roof(x, 28.);
                let c = vec3(x, 12., 0.);
                let points = if x * side > 0. {
                    [a, b, c, c]
                } else {
                    [a, c, c, b]
                };
                self.face(points, STEEL, METAL);
            }
            for x in [-12., 0., 12.] {
                self.face(
                    [
                        roof(x - side, 6.),
                        roof(x - side, 21.),
                        roof(x + side, 21.),
                        roof(x + side, 6.),
                    ]
                    .map(|v| v + Vec3::Y * 0.05),
                    [76, 94, 104],
                    METAL,
                );
            }
            for i in -4..=4 {
                let x = i as f32 * 4.7;
                self.face(
                    [
                        roof(x, 0.),
                        roof(x, 30.),
                        roof(x + side * 0.12, 30.),
                        roof(x + side * 0.12, 0.),
                    ]
                    .map(|v| v + Vec3::Y * 0.024),
                    STEEL,
                    METAL,
                );
            }
        }
        self.block(vec3(0., 14.86, 0.), vec3(40.1, 0.21, 0.65), TRIM);
        self.lamp(vec3(-19., 15.1, 0.), ORANGE, BEACON);
        self.block(vec3(2., 2.3, 36.), vec3(26., 4.6, 14.), [174, 172, 155]);
        self.block(vec3(2., 4.7, 36.), vec3(27., 0.4, 15.), TRIM);
        self.block(vec3(-11.05, 2.6, 36.), vec3(0.16, 1.45, 11.), GLASS);
        self.block(vec3(3., 2.6, 43.06), vec3(11., 1.45, 0.16), GLASS);
        for i in 0..6 {
            let offset = 2. * i as f32 - 5.;
            self.block(vec3(-11.14, 2.6, 36. + offset), vec3(0.12, 1.5, 0.14), TRIM);
            self.block(vec3(3. + offset, 2.6, 43.14), vec3(0.14, 1.5, 0.12), TRIM);
        }
        self.block(vec3(-6., 1.2, 43.1), vec3(1.5, 2.4, 0.25), TRIM);
        self.block(vec3(-6., 2.8, 43.6), vec3(2.5, 0.2, 1.25), accent);
        for x in [3., 9.] {
            self.block(vec3(x, 5.5, 36.), vec3(3., 1.2, 3.), STEEL);
            self.block(vec3(x, 6.1, 36.), vec3(2.5, 0.15, 2.5), TRIM);
        }
    }

    fn wheel(&mut self, x: f32, z: f32, radius: f32) {
        let axle = vec3(x, radius, z);
        let inner = Vec3::X * radius * 0.82 * x.signum();
        let rim = |i: i32| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
            axle + radius * vec3(0., c, s * x.signum())
        };
        self.block(axle, radius * vec3(0.11, 0.8, 0.8), STEEL);
        for i in 0..10 {
            let a = rim(i);
            let b = rim(i + 1);
            self.face([a, a - inner, b - inner, b], BLACK, METAL);
            self.face([a, b, axle, axle], BLACK, METAL);
        }
    }

    fn truck(&mut self, paint: Paint, tanker: bool) {
        self.block(vec3(0., 0.86, 0.), vec3(2.35, 0.7, 6.4), TRIM);
        if tanker {
            self.block(vec3(0., 0.86, 4.55), vec3(2.35, 0.7, 3.), TRIM);
            for j in 0..16 {
                let rim = |i: i32, z: f32| {
                    let (s, c) = (i as f32 * std::f32::consts::PI / 8.).sin_cos();
                    vec3(1.18 * c, 2.04 + 0.95 * s, z)
                };
                let color = if matches!(j, 0 | 7) { ORANGE } else { WHITE };
                self.face(
                    [rim(j, -1.), rim(j + 1, -1.), rim(j + 1, 5.94), rim(j, 5.94)],
                    color,
                    METAL,
                );
                for z in [-1., 5.94] {
                    let center = vec3(0., 2.04, z);
                    let mut points = [rim(j, z), rim(j + 1, z), center, center];
                    if z < 0. {
                        points.swap(0, 1);
                    }
                    self.face(points, STEEL, METAL);
                }
            }
            self.block(vec3(0., 3., 2.5), vec3(0.74, 0.14, 6.2), STEEL);
            for x in [-0.55, 0.55] {
                self.block(vec3(x, 3.32, 2.5), vec3(0.06, 0.06, 6.5), TRIM);
                for z in [-0.72, 2.5, 5.72] {
                    self.block(vec3(x, 3.04, z), vec3(0.05, 0.62, 0.05), TRIM);
                }
            }
        } else {
            self.block(vec3(0., 1.8, 1.), vec3(2.45, 1.7, 4.2), paint);
            self.block(vec3(0., 1.77, 3.12), vec3(2.22, 1.5, 0.08), STEEL);
            self.block(vec3(0., 1.77, 3.19), vec3(0.075, 1.5, 0.1), TRIM);
            self.block(vec3(0., 1.55, 1.), vec3(2.49, 0.19, 4.12), TRIM);
            for z in [-0.99, -0.06, 2.04, 3.02] {
                self.block(vec3(0., 2.11, z), vec3(2.48, 0.98, 0.07), STEEL);
            }
        }
        self.block(vec3(0., 1.25, -2.25), vec3(2.4, 0.9, 2.), paint);
        self.block(vec3(0., 2., -2.25), vec3(2.3, 0.75, 1.9), GLASS);
        self.block(vec3(0., 2.45, -2.25), vec3(2.4, 0.2, 2.), paint);
        self.block(vec3(0., 2.65, -2.25), vec3(1.4, 0.21, 0.3), ORANGE);
        self.block(vec3(0., 1.25, -3.28), vec3(1.35, 0.49, 0.12), BLACK);
        self.block(vec3(0., 0.77, -3.28), vec3(2.42, 0.33, 0.24), STEEL);
        self.block(vec3(0., 2., -3.2), vec3(0.09, 0.79, 0.08), paint);
        for side in [-1., 1.] {
            self.block(vec3(side * 1.16, 2., -3.17), vec3(0.1, 0.79, 0.09), paint);
            self.block(vec3(side * 1.25, 2.18, -3.06), vec3(0.35, 0.08, 0.11), TRIM);
            self.block(vec3(side * 1.42, 2.1, -3.06), vec3(0.15, 0.35, 0.15), BLACK);
            self.block(vec3(side * 0.94, 1.34, -3.28), vec3(0.4, 0.25, 0.12), WHITE);
            self.block(
                vec3(side * 1.02, 0.8, if tanker { 6.1 } else { 3.22 }),
                vec3(0.29, 0.2, 0.11),
                [203, 29, 13],
            );
            for z in if tanker {
                &[-2.1, 3.47, 4.73][..]
            } else {
                &[-2.1, 1.9][..]
            } {
                self.wheel(1.29 * side, *z, 0.51);
            }
        }
    }

    fn windsock(&mut self, z: f32) {
        let pole = vec3(-78., 0., z);
        for i in 0..8 {
            self.block(
                pole + Vec3::Y * (i as f32 + 0.5),
                vec3(0.16, 1., 0.16),
                if i % 2 == 0 { WHITE } else { ORANGE },
            );
        }
        for band in 0..5 {
            let ring = |i: f32, t: f32| {
                let (s, c) = (i * std::f32::consts::TAU / 12.).sin_cos();
                let r = 0.54 - 0.067 * t;
                vec3(r * c, 8. + r * s, z + t * 0.88)
            };
            for i in 0..12 {
                let u = i as f32;
                let v = band as f32;
                self.face(
                    [
                        ring(u, v),
                        ring(u + 1., v),
                        ring(u + 1., v + 1.),
                        ring(u, v + 1.),
                    ],
                    if band % 2 == 0 { ORANGE } else { WHITE },
                    FABRIC,
                );
            }
        }
    }

    fn tug(&mut self) {
        self.block(vec3(0., 0.59, 0.), vec3(2.1, 0.66, 3.85), YELLOW);
        self.block(vec3(0., 0.43, -1.96), vec3(1.8, 0.33, 0.19), BLACK);
        self.block(vec3(0., 1.28, -0.45), vec3(1.7, 0.9, 1.32), GLASS);
        self.block(vec3(0., 1.78, -0.45), vec3(1.9, 0.15, 1.5), WHITE);
        self.block(vec3(0., 1.94, -0.45), vec3(0.27, 0.24, 0.27), ORANGE);
        for x in [-1.13, 1.13] {
            for z in [-1.21, 1.21] {
                self.wheel(x, z, 0.36);
            }
            self.block(vec3(0.76 * x, 1.28, -1.08), vec3(0.11, 0.94, 0.12), TRIM);
        }
        self.block(vec3(0., 0.42, 2.55), vec3(0.17, 0.18, 1.4), TRIM);
        self.block(vec3(0., 0.55, 4.69), vec3(2., 0.4, 3.), STEEL);
        self.block(vec3(0., 1.11, 4.69), vec3(1.74, 0.82, 2.63), WHITE);
        for x in [-0.85, 0.85] {
            for z in [3.57, 5.81] {
                self.wheel(x * 1.24, z, 0.29);
            }
            for z in [3.96, 4.81, 5.45] {
                self.block(vec3(x, 1.14, z), vec3(0.07, 0.88, 0.08), TRIM);
            }
        }
    }

    fn vehicles(&mut self, bay: usize) {
        let color = [YELLOW, WHITE, [195, 52, 25]][bay % 3];
        let turn = if bay.is_multiple_of(2) {
            std::f32::consts::PI
        } else {
            0.
        };
        self.place(vec3(175., 0., 46.), turn, |yard| yard.truck(color, false));
        self.place(vec3(169., 0., 46.), 0., |yard| {
            yard.truck(WHITE, bay % 3 != 2)
        });
        self.place(vec3(150., 0., 39.), std::f32::consts::FRAC_PI_2, Self::tug);
        for x in [149., 158., 165., 179.] {
            self.block(vec3(x, 0.09, 34.), vec3(0.55, 0.18, 0.55), BLACK);
            self.block(vec3(x, 0.4, 34.), vec3(0.28, 0.66, 0.28), ORANGE);
            self.block(vec3(x, 0.59, 34.), vec3(0.3, 0.13, 0.3), WHITE);
        }
    }

    fn tower(&mut self) {
        self.block(vec3(-126., 3., -40.), vec3(32., 6., 64.), [164, 166, 159]);
        self.block(vec3(-126., 6.1, -40.), vec3(33., 0.42, 65.), TRIM);
        for x in [-137., -130., -121.] {
            self.block(vec3(x, 6.82, -20.), vec3(4., 1.12, 5.), STEEL);
            self.block(vec3(x, 7.41, -20.), vec3(3.5, 0.12, 4.5), GLASS);
        }
        for z in [-70., -10.] {
            self.block(vec3(-126., 4.5, z), vec3(32.4, 0.62, 4.1), [148, 51, 28]);
        }
        for z in [-60., -50., -40., -30., -20.] {
            self.block(vec3(-109.9, 2.6, z), vec3(0.35, 5.2, 8.8), [137, 48, 36]);
            self.block(vec3(-109.6, 3.6, z), vec3(0.36, 0.84, 8.1), GLASS);
            self.lamp(vec3(-109.42, 5.61, z), WHITE, FLOOD);
        }
        let tower = vec3(-126., 0., -53.);
        self.block(tower + Vec3::Y * 17., vec3(10., 24., 10.), [186, 182, 165]);
        self.block(tower + Vec3::Y * 17., vec3(10.3, 23., 2.5), TRIM);
        for y in [8., 12., 16., 20., 24.] {
            self.block(tower + Vec3::Y * y, vec3(10.14, 0.85, 10.14), GLASS);
        }
        for (y, span, paint) in [
            (27., 14., TRIM),
            (28., 18., WHITE),
            (29., 16., TRIM),
            (34., 20., TRIM),
            (35., 15., WHITE),
        ] {
            self.block(tower + Vec3::Y * y, vec3(span, 1., span), paint);
        }
        for turn in 0..4 {
            self.place(tower, turn as f32 * std::f32::consts::FRAC_PI_2, |yard| {
                yard.block(vec3(0., 29.42, 8.92), vec3(18., 0.09, 0.1), WHITE);
                yard.block(vec3(0., 34., 10.04), vec3(20., 0.31, 0.11), [163, 41, 17]);
                for x in -4..=4 {
                    yard.block(
                        vec3(x as f32 * 2.22, 28.96, 8.92),
                        vec3(0.08, 0.97, 0.08),
                        WHITE,
                    );
                }
                yard.face(
                    [
                        vec3(-7.5, 29., 7.5),
                        vec3(7.5, 29., 7.5),
                        vec3(9., 33.6, 9.),
                        vec3(-9., 33.6, 9.),
                    ],
                    GLASS,
                    METAL,
                );
                for i in -3..=3 {
                    let x = i as f32;
                    let a = vec3(x * 2.5, 29., 7.58);
                    let b = vec3(x * 3., 33.6, 9.08);
                    yard.face([a, a + Vec3::X * 0.18, b + Vec3::X * 0.18, b], STEEL, METAL);
                }
            });
        }
        for (x, height) in [(-4., 6.), (2., 10.), (5., 4.)] {
            let p = tower + vec3(x, 35., 0.);
            self.block(p + Vec3::Y * (height / 2.), vec3(0.24, height, 0.24), WHITE);
            self.lamp(p + Vec3::Y * height, [255, 32, 12], BEACON);
        }
        for (z, paint) in [(-60., [208, 44, 22]), (-50., [208, 44, 22]), (-30., YELLOW)] {
            self.place(vec3(-99., 0., z), -std::f32::consts::FRAC_PI_2, |yard| {
                yard.truck(paint, false)
            });
        }
    }

    fn fence(&mut self, a: Vec3, b: Vec3) {
        let height = Vec3::Y * 2.32;
        let out = (b - a).normalize().cross(Vec3::Y) * 0.24 + Vec3::Y * 0.32;
        self.face([a, b, b + height, a + height], TRIM, FENCE);
        self.face(
            [a + height, b + height, b + height + out, a + height + out],
            STEEL,
            FENCE,
        );
        let spans = (b.distance(a) / 12.).ceil() as u32;
        for i in 0..spans {
            let p = a.lerp(b, i as f32 / spans as f32);
            self.block(p + height * 0.5, vec3(0.125, 2.4, 0.125), TRIM);
            let across = (b - a).normalize() * 0.085;
            let cap = p + height;
            self.face(
                [cap, cap + across, cap + across + out, cap + out],
                STEEL,
                METAL,
            );
        }
    }

    fn approach(&mut self, terrain: &Terrain, side: f32) {
        let white = [255, 241, 205];
        for row in 1..=20 {
            let z = side * (RUNWAY_END + 30. * row as f32);
            let ground = |x: f32| terrain.sample(Vec2::new(FIELD_X + x, z)).max(0.) - FIELD_HEIGHT;
            let mut bar = |x: f32, count: i32, paint| {
                let half = count as f32 * 1.5;
                let h = if row < 3 {
                    0.04
                } else {
                    ground(x).max(ground(x - half)).max(ground(x + half)) + 0.78
                };
                if row >= 3 {
                    self.block(
                        vec3(x, h - 0.18, z),
                        vec3(2. * half + 0.5, 0.18, 0.28),
                        TRIM,
                    );
                    for post in [x - half, x + half] {
                        let foot = ground(post);
                        self.block(
                            vec3(post, 0.5 * (foot + h) - 0.1, z),
                            vec3(0.15, h - foot, 0.15),
                            ORANGE,
                        );
                    }
                }
                for j in -count..=count {
                    let p = vec3(x + j as f32 * 1.5, h, z);
                    self.block(p, vec3(0.31, 0.22, 0.26), STEEL);
                    self.lamp(p + Vec3::Z * (0.16 * side), paint, APPROACH);
                }
            };
            bar(0., 2, white);
            for flank in [-1., 1.] {
                if row < 10 {
                    bar(10.5 * flank, 1, [255, 42, 19]);
                }
                if row == 5 || row == 10 {
                    bar(6. * flank, 1, white);
                }
                if row == 10 {
                    bar(12. * flank, 2, white);
                }
            }
        }
        for i in 0..4 {
            let p = vec3(
                -side * (52. + i as f32 * 8.),
                0.58,
                side * (RUNWAY_END - 300.),
            );
            self.block(p - Vec3::Y * 0.31, vec3(1.3, 0.54, 0.87), TRIM);
            self.block(p, vec3(1.9, 0.55, 1.16), WHITE);
            for dx in [-0.52, 0., 0.52] {
                self.lamp(p + vec3(dx, 0., side * 0.61), white, PAPI);
            }
        }
    }
}

pub(super) fn build(
    terrain: &Terrain,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
) -> Vec<Lot> {
    let mut yard = Yard { vertices, indices };
    let mut lots = Vec::new();
    for (line, z) in [1750., -1750., 1056.].into_iter().enumerate() {
        let west = line == 2;
        let origin = vec3(if west { 32. } else { 0. }, 0., z);
        let yaw = if west { std::f32::consts::PI } else { 0. };
        lots.push(yard.lot(7440., |yard| {
            yard.place(origin, yaw, |yard| {
                for bay in 0..3 {
                    yard.place(vec3(199., 0., (bay as f32 - 1.) * 128.), 0., |yard| {
                        yard.hangar(line * 3 + bay + 1)
                    });
                }
            })
        }));
        lots.push(yard.lot(1900., |yard| {
            yard.place(origin, yaw, |yard| {
                for bay in 0..3 {
                    yard.place(vec3(0., 0., (bay as f32 - 1.) * 128.), 0., |yard| {
                        yard.vehicles(line * 3 + bay + 1)
                    });
                }
            })
        }));
    }
    lots.push(yard.lot(7440., Yard::tower));
    let end = RUNWAY_END + 112.;
    for x in [-206., 222.] {
        for i in -4..4 {
            let a = vec3(x, 0., end * i as f32 / 4.);
            lots.push(yard.lot(1450., |yard| yard.fence(a, a + Vec3::Z * (end / 4.))));
        }
    }
    for side in [-1., 1.] {
        lots.push(yard.lot(1450., |yard| {
            for x in [-206_f32, 222.] {
                yard.fence(
                    vec3(x, 0., end * side),
                    vec3(54. * x.signum(), 0., end * side),
                );
            }
        }));
        lots.push(yard.lot(5200., |yard| yard.approach(terrain, side)));
        lots.push(yard.lot(3900., |yard| {
            yard.windsock(side * 1600.);
            for n in 1..=14 {
                let z = side * (304.8 * n as f32 - RUNWAY_END);
                let east_exit = side < 0. && matches!(n, 10 | 14);
                let x = if east_exit { -48. } else { -48. * side };
                yard.place(vec3(x, 0., z), side * std::f32::consts::FRAC_PI_2, |yard| {
                    yard.distance_board(n)
                });
            }
            for i in 0..47 {
                let z = side * (i as f32 + 0.5) * 48.;
                for x in [-35., 35.] {
                    let p = vec3(x, 0.23, z);
                    yard.block(p - Vec3::Y * 0.12, vec3(0.23, 0.24, 0.23), YELLOW);
                    yard.lamp(p, [255, 240, 206], EDGE);
                }
                if z.abs() < 2000. && !(670. ..1100.).contains(&z.abs()) {
                    for x in [108., 136.] {
                        if x < 122. || !(1520. ..1980.).contains(&z.abs()) {
                            yard.lamp(vec3(x, 0.22, z), [55, 114, 255], EDGE);
                        }
                    }
                }
            }
            for z in [68., 635., 1240., 1980.] {
                let p = vec3(53., 1., side * z);
                for leg in [-1., 1.] {
                    yard.block(p + vec3(leg, -0.73, 0.), vec3(0.12, 0.54, 0.12), TRIM);
                }
                yard.block(p, vec3(3.2, 1., 0.24), BLACK);
                yard.block(p, vec3(3., 0.83, 0.26), YELLOW);
                yard.block(p, vec3(1.52, 0.19, 0.28), BLACK);
                for i in 0..3 {
                    for sign in [-1., 1.] {
                        yard.block(
                            p + vec3(0.78 - i as f32 * 0.12, sign * i as f32 * 0.11, 0.),
                            vec3(0.17, 0.15, 0.28),
                            BLACK,
                        );
                    }
                }
            }
        }));
    }
    lots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approaches_light_both_thresholds_without_obstructing_the_strip() {
        let terrain = Terrain::generate();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let lots = build(&terrain, &mut vertices, &mut indices);
        let mut rows = [[false; 20]; 2];
        for v in &vertices {
            let [x, y, z] = v.pos;
            if v.material[0] == APPROACH {
                let h = terrain.sample(Vec2::new(FIELD_X + x, z));
                assert!(y + FIELD_HEIGHT > h);
                if x == 0. {
                    let row = ((z.abs() - RUNWAY_END) / 30.) as usize;
                    rows[usize::from(z > 0.)][row - 1] = true;
                }
            }
            if z.abs() <= RUNWAY_END && v.material[0] != FABRIC {
                assert!(x.abs() >= 34., "obstruction at {:?}", v.pos);
            }
        }
        assert!(rows.iter().flatten().all(|&lit| lit));
        for lot in lots {
            assert!(lot.center.is_finite() && lot.extent.is_finite());
            for &index in &indices[lot.indices.start as usize..lot.indices.end as usize] {
                let p = Vec3::from(vertices[index as usize].pos);
                assert!((p - lot.center).abs().cmple(lot.extent).all());
            }
        }
    }
}

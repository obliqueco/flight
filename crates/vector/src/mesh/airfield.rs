use super::Vertex;
use std::ops::Range;
use strata_engine::math::{Vec3, vec3};

type Paint = [u8; 3];
const STEEL: Paint = [104, 119, 124];
const TRIM: Paint = [46, 58, 65];
const GLASS: Paint = [24, 39, 48];
const WHITE: Paint = [218, 218, 204];
const ORANGE: Paint = [248, 77, 18];
const YELLOW: Paint = [242, 177, 30];
const BLACK: Paint = [24, 26, 28];

struct Yard<'a> {
    vertices: &'a mut Vec<Vertex>,
    indices: &'a mut Vec<u32>,
}

impl Yard<'_> {
    fn face(&mut self, points: [Vec3; 4], paint: Paint, fabric: bool) {
        let [a, b, _, d] = points;
        let normal = (b - a).cross(d - a).normalize().to_array();
        let i = self.vertices.len() as u32;
        let [r, g, b] = paint;
        self.vertices.extend(points.map(|p| Vertex {
            pos: p.to_array(),
            normal,
            color: [r, g, b, 255],
            uv: [0; 2],
            tangent: [0; 4],
            material: [u8::from(fabric), 0, 0, 0],
        }));
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    fn block(&mut self, center: Vec3, size: Vec3, paint: Paint) {
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| v * size * 0.5);
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for side in [-1., 1.] {
                let c = center + n * side;
                let s = u * side;
                self.face([c - s - v, c + s - v, c + s + v, c - s + v], paint, false);
            }
        }
    }

    fn hangar(&mut self, z: f32) {
        let p = vec3(199., 0., z);
        self.block(p + Vec3::Y * 6., vec3(38., 12., 58.), STEEL);
        self.block(p + vec3(-19.1, 5., 0.), vec3(0.3, 10., 48.), TRIM);
        for i in 0..6 {
            let door = p + vec3(-19.3, 4.85, i as f32 * 8. - 20.);
            self.block(door, vec3(0.2, 9.7, 7.82), [149, 157, 154]);
            self.block(door + vec3(-0.12, 2., 0.), vec3(0.09, 1.1, 7.4), GLASS);
            for post in [-2., 0., 2.] {
                self.block(door + vec3(-0.18, 2., post), vec3(0.08, 1.1, 0.105), TRIM);
            }
            self.block(door - vec3(0.12, 4.66, 0.), vec3(0.14, 0.38, 7.84), TRIM);
            self.block(door + vec3(-0.32, 6.13, 0.), vec3(0.45, 0.22, 1.05), WHITE);
        }
        self.block(
            p + vec3(-19.6, 10.3, 0.),
            vec3(1.6, 0.45, 51.),
            [153, 56, 31],
        );
        for side in [-1., 1.] {
            self.block(
                p + vec3(-19.12, 6., side * 27.5),
                vec3(0.28, 12., 0.29),
                TRIM,
            );
            for i in 0..7 {
                self.block(
                    p + vec3(i as f32 * 5.8 - 17.4, 5.95, side * 29.05),
                    vec3(0.24, 11.9, 0.25),
                    TRIM,
                );
            }
            let roof = |x: f32, d: f32| p + vec3(x, 14.8 - 0.1 * d, side * d);
            self.face(
                [
                    roof(-20. * side, 0.),
                    roof(-20. * side, 30.),
                    roof(20. * side, 30.),
                    roof(20. * side, 0.),
                ],
                [166, 176, 177],
                false,
            );
            for x in [-19., 19.] {
                let a = roof(x, 0.);
                let b = roof(x, 28.);
                let c = p + vec3(x, 12., 0.);
                let points = if x * side > 0. {
                    [a, b, c, c]
                } else {
                    [a, c, c, b]
                };
                self.face(points, STEEL, false);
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
                    false,
                );
            }
        }
        self.block(p + vec3(2., 2.3, 36.), vec3(26., 4.6, 14.), [174, 172, 155]);
        self.block(p + vec3(2., 4.7, 36.), vec3(27., 0.4, 15.), TRIM);
        self.block(p + vec3(-11.05, 2.6, 36.), vec3(0.16, 1.45, 11.), GLASS);
        for i in 0..6 {
            self.block(
                p + vec3(-11.14, 2.6, 31. + 2. * i as f32),
                vec3(0.12, 1.5, 0.14),
                WHITE,
            );
        }
        self.block(p + vec3(-6., 1.2, 43.1), vec3(1.5, 2.4, 0.25), TRIM);
        for x in [3., 9.] {
            self.block(p + vec3(x, 5.5, 36.), vec3(3., 1.2, 3.), STEEL);
            self.block(p + vec3(x, 6.1, 36.), vec3(2.5, 0.15, 2.5), TRIM);
        }
    }

    fn truck(&mut self, x: f32, z: f32, paint: Paint) {
        let p = vec3(x, 0., z);
        self.block(p + vec3(0., 0.86, 0.), vec3(2.35, 0.7, 6.4), TRIM);
        self.block(p + vec3(0., 1.8, 1.), vec3(2.45, 1.7, 4.2), paint);
        self.block(p + vec3(0., 1.25, -2.25), vec3(2.4, 0.9, 2.), paint);
        self.block(p + vec3(0., 2., -2.25), vec3(2.3, 0.75, 1.9), GLASS);
        self.block(p + vec3(0., 2.45, -2.25), vec3(2.4, 0.2, 2.), paint);
        self.block(p + vec3(0., 2.65, -2.25), vec3(1.4, 0.21, 0.3), ORANGE);
        self.block(p + vec3(0., 1.25, -3.28), vec3(1.35, 0.49, 0.12), BLACK);
        self.block(p + vec3(0., 1.77, 3.12), vec3(2.22, 1.5, 0.08), STEEL);
        self.block(p + vec3(0., 1.77, 3.19), vec3(0.075, 1.5, 0.1), TRIM);
        for side in [-1., 1.] {
            self.block(
                p + vec3(side * 0.94, 1.34, -3.28),
                vec3(0.4, 0.25, 0.12),
                WHITE,
            );
            self.block(
                p + vec3(side * 1.02, 0.8, 3.22),
                vec3(0.29, 0.2, 0.11),
                [203, 29, 13],
            );
            self.block(
                p + vec3(side * 1.23, 1.55, 1.),
                vec3(0.045, 0.19, 4.12),
                TRIM,
            );
            for z in [-2.1, 1.9] {
                let axle = p + vec3(1.03 * side, 0.51, z);
                let rim = |i: f32| {
                    let (s, c) = (i * std::f32::consts::TAU / 10.).sin_cos();
                    axle + vec3(0.26 * side, 0.51 * c, 0.51 * s * side)
                };
                for i in 0..10 {
                    let a = rim(i as f32);
                    let b = rim((i + 1) as f32);
                    let inner = Vec3::X * 0.43 * side;
                    self.face([a, a - inner, b - inner, b], BLACK, false);
                    self.face(
                        [
                            a,
                            b,
                            axle + Vec3::X * 0.26 * side,
                            axle + Vec3::X * 0.26 * side,
                        ],
                        BLACK,
                        false,
                    );
                }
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
                    true,
                );
            }
        }
    }
}

pub(super) fn build(vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>) -> Range<u32> {
    let start = indices.len() as u32;
    let mut yard = Yard { vertices, indices };
    for side in [-1., 1.] {
        yard.hangar(side * 1750.);
        yard.truck(170., side * 1797., YELLOW);
        yard.truck(176., side * 1797., WHITE);
        yard.windsock(side * 1600.);
        for z in [68., 635., 1240., 1940.] {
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
    }
    start..yard.indices.len() as u32
}

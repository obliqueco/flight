use super::{Material, Tracer};
use crate::{
    carrier,
    terrain::{CELL, SIZE, subsidence},
    world::PERIOD,
};
use glam::{IVec2, Vec2, Vec2Swizzles, Vec3, Vec3Swizzles};

#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub point: Vec3,
    pub normal: Vec3,
    pub material: Material,
}

#[derive(Default)]
pub(super) struct Trace {
    pub solid: Option<Hit>,
    pub canopy: Option<Hit>,
    pub foliage: f32,
}

impl Trace {
    pub fn shadow(&self) -> f32 {
        self.solid.map_or_else(
            || 1. - (-0.047 * self.foliage).exp(),
            |hit| match hit.material {
                Material::Steel => 0.9,
                Material::Rock => 0.96,
                _ => 1.,
            },
        )
    }
}

struct Shape {
    root: Vec3,
    radii: Vec3,
    material: Material,
}

fn hash(p: Vec2) -> f32 {
    let mut v = (p.xyx() * Vec3::new(0.1031, 0.1030, 0.0973)).fract_gl();
    v += Vec3::splat(v.dot(v.yzx() + 33.33));
    ((v.x + v.y) * v.z).fract()
}

impl Shape {
    fn tree([x, y, z, _]: [f32; 4]) -> Self {
        let seed = x.to_bits().wrapping_mul(1664525) ^ z.to_bits().wrapping_mul(1013904223);
        let h = 6. + 12. * (seed >> 16) as f32 / 65536.;
        Self {
            root: Vec3::new(x, y, z),
            radii: Vec3::new(0.33, 0.42, 0.33) * h,
            material: Material::Leaves,
        }
    }

    fn rock([x, y, z, _]: [f32; 4]) -> Self {
        let p = Vec2::new(x, z);
        let size = 0.72 + 3.15 * hash(Vec2::new(z, x) * 0.41 + 17.);
        let seed = hash(p * 0.19 + Vec2::new(11.3, 5.7));
        Self {
            root: Vec3::new(x, y, z),
            radii: size * Vec3::new(1., 0.45 + 0.52 * seed, 0.59 + 0.58 * hash(p * 0.53 + 91.)),
            material: Material::Rock,
        }
    }

    fn cells(&self, mut visit: impl FnMut(usize)) {
        let low = ((self.root - self.radii).xz() / CELL).floor().as_ivec2();
        let high = ((self.root + self.radii).xz() / CELL).floor().as_ivec2();
        for z in low.y..=high.y {
            for x in low.x..=high.x {
                visit(index(IVec2::new(x, z)));
            }
        }
    }
}

fn index(cell: IVec2) -> usize {
    (cell.y as usize % SIZE) * SIZE + cell.x as usize % SIZE
}

#[derive(Default)]
pub struct Objects {
    shapes: Vec<Shape>,
    offsets: Vec<u32>,
    ids: Vec<u32>,
}

impl Objects {
    pub fn new(trees: &[[f32; 4]], rocks: &[[f32; 4]]) -> Self {
        let shapes: Vec<_> = trees
            .iter()
            .copied()
            .map(Shape::tree)
            .chain(rocks.iter().copied().map(Shape::rock))
            .collect();
        let mut offsets = vec![0u32; SIZE * SIZE + 1];
        for shape in &shapes {
            shape.cells(|i| offsets[i] += 1);
        }
        let mut count = 0;
        for offset in &mut offsets {
            count += *offset;
            *offset = count;
        }
        let mut ids = vec![0; count as usize];
        for (id, shape) in shapes.iter().enumerate() {
            shape.cells(|i| {
                offsets[i] -= 1;
                ids[offsets[i] as usize] = id as u32;
            });
        }
        Self {
            shapes,
            offsets,
            ids,
        }
    }

    fn in_cell(&self, cell: IVec2) -> impl Iterator<Item = &Shape> {
        let i = index(cell);
        let ids = if self.offsets.is_empty() {
            &[][..]
        } else {
            &self.ids[self.offsets[i] as usize..self.offsets[i + 1] as usize]
        };
        ids.iter().map(|&id| &self.shapes[id as usize])
    }
}

fn traverse(
    start: Vec2,
    dir: Vec2,
    limit: f32,
    mut visit: impl FnMut(IVec2, f32, f32, Vec2) -> bool,
) {
    let mut cell = start.floor().as_ivec2();
    let step = dir.signum();
    let stride = dir.abs().max(Vec2::splat(1e-12)).recip();
    let mut next = (cell.as_vec2() + step.max(Vec2::ZERO) - start).abs() * stride;
    if dir.x == 0. {
        next.x = f32::INFINITY;
    }
    if dir.y == 0. {
        next.y = f32::INFINITY;
    }
    let mut enter = 0.;
    let mut normal = Vec2::ZERO;
    while enter < limit {
        let exit = next.min_element().min(limit);
        if exit > enter && visit(cell, enter, exit, normal) {
            break;
        }
        enter = exit;
        let axis = usize::from(next.y < next.x);
        normal = Vec2::ZERO;
        normal[axis] = -step[axis];
        cell[axis] += step[axis] as i32;
        next[axis] += stride[axis];
    }
}

impl Tracer<'_> {
    fn ship(&self, start: Vec3, dir: Vec3, limit: f32) -> Option<Hit> {
        if start.y.min(start.y + limit * dir.y) > carrier::DECK + 64. {
            return None;
        }
        let inverse = carrier::alignment() * Vec2::new(1., -1.);
        for ship in &carrier::FLEET {
            let delta = start.xz() - ship.position();
            if (ship.hostile && !self.terrain.hostiles)
                || delta.length_squared() > (limit + 320.).powi(2)
            {
                continue;
            }
            let p = carrier::FIRST_WIRE + inverse.rotate(delta);
            let mut found = None;
            traverse(
                p * 2.,
                inverse.rotate(dir.xz()) * 2.,
                limit,
                |cell, a, b, face| {
                    let Some(height) = carrier::ship_height((cell.as_vec2() + 0.5) * 0.5) else {
                        return false;
                    };
                    let (t, normal) = if start.y + a * dir.y < height - 0.002 {
                        (
                            a,
                            carrier::rotate(Vec3::new(face.x, 0., face.y)).normalize_or(Vec3::Y),
                        )
                    } else if dir.y < 0. && start.y + b * dir.y < height {
                        (((height - start.y) / dir.y).max(a), Vec3::Y)
                    } else {
                        return false;
                    };
                    found = Some(Hit {
                        point: start + t * dir,
                        normal,
                        material: Material::Steel,
                    });
                    true
                },
            );
            if found.is_some() {
                return found;
            }
        }
        None
    }

    pub(super) fn trace(&self, start: Vec3, end: Vec3) -> Trace {
        let length = start.distance(end);
        if length < 0.04 || start.y.min(end.y) > 2300. {
            return Trace::default();
        }
        let dir = (end - start) / length;
        let start = start + dir * 0.015;
        let mut limit = length - 0.03;
        let mut result = Trace::default();
        if dir.y < 0. && start.y + dir.y * limit < 0. {
            limit = (start.y / -dir.y).max(0.);
            result.solid = Some(Hit {
                point: start + limit * dir,
                normal: Vec3::Y,
                material: Material::Water,
            });
        }
        if let Some(hit) = self.ship(start, dir, limit) {
            limit = start.distance(hit.point);
            result.solid = Some(hit);
        }
        traverse(
            start.xz() / CELL,
            dir.xz() / CELL,
            limit,
            |cell, a, b, _| {
                let corner = cell.as_vec2() * CELL;
                let grid = cell + IVec2::splat(SIZE as i32 / 2);
                let [x, z] = grid.to_array().map(|v| v as usize % SIZE);
                let heights = [
                    self.terrain.at(x, z),
                    self.terrain.at(x + 1, z),
                    self.terrain.at(x, z + 1),
                    self.terrain.at(x + 1, z + 1),
                ];
                let top = heights.into_iter().fold(f32::MIN, f32::max);
                let low = start.y + (dir.y * a).min(dir.y * b);
                let mut stop = b;
                if low < top {
                    let [h, east, south, far] = std::array::from_fn(|i| {
                        heights[i]
                            - subsidence(corner + Vec2::new((i & 1) as f32, (i >> 1) as f32) * CELL)
                    });
                    let p = start.xz() - corner;
                    for (base, slope, upper) in [
                        (h, Vec2::new(east - h, south - h) / CELL, false),
                        (
                            east + south - far,
                            Vec2::new(far - south, far - east) / CELL,
                            true,
                        ),
                    ] {
                        let closing = slope.dot(dir.xz()) - dir.y;
                        if closing <= 0. {
                            continue;
                        }
                        let t = (start.y - base - slope.dot(p)) / closing;
                        if t < a - 0.001 || t > stop {
                            continue;
                        }
                        let q = p + t * dir.xz();
                        if (q.x + q.y > CELL) != upper {
                            continue;
                        }
                        stop = t.max(a);
                        let point = start + stop * dir;
                        let normal = Vec3::new(-slope.x, 1., -slope.y).normalize();
                        result.solid = Some(Hit {
                            point,
                            normal,
                            material: Material::ground(point, normal),
                        });
                    }
                }
                for shape in self.objects.in_cell(cell) {
                    if low > shape.root.y + 18. {
                        continue;
                    }
                    let root =
                        shape.root.xz() + ((corner - shape.root.xz()) / PERIOD).round() * PERIOD;
                    let y = shape.root.y - subsidence(root);
                    if y < 1. {
                        continue;
                    }
                    let leaves = shape.material == Material::Leaves;
                    let lift = if leaves {
                        1.38 * shape.radii.y
                    } else {
                        -0.16 * shape.radii.x
                    };
                    let center = Vec3::new(root.x, y + lift, root.y);
                    let v = dir / shape.radii;
                    let p = (start + a * dir - center) / shape.radii;
                    let mid = -p.dot(v) / v.length_squared();
                    let d = 1. - (p + mid * v).length_squared();
                    if d <= 0. {
                        continue;
                    }
                    let span = (d / v.length_squared()).sqrt();
                    let entry = (a + mid - span).max(a);
                    let exit = (a + mid + span).min(stop);
                    if exit <= entry {
                        continue;
                    }
                    let point = start + dir * entry;
                    let normal =
                        ((point - center) / (shape.radii * shape.radii)).normalize_or(-dir);
                    let hit = Hit {
                        point,
                        normal,
                        material: shape.material,
                    };
                    if leaves {
                        result.foliage += exit - entry;
                        if result
                            .canopy
                            .is_none_or(|old| start.distance_squared(old.point) > entry * entry)
                        {
                            result.canopy = Some(hit);
                        }
                    } else {
                        stop = entry;
                        result.solid = Some(hit);
                        if result
                            .canopy
                            .is_some_and(|leaf| start.distance_squared(leaf.point) >= entry * entry)
                        {
                            result.canopy = None;
                        }
                    }
                }
                stop < b
            },
        );
        result
    }
}

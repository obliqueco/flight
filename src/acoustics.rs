use crate::{
    carrier,
    terrain::{Terrain, on_airfield},
    view::View,
};
use glam::{Mat3, Vec2, Vec3, Vec3Swizzles};

const MOUNTED: usize = 7;
const SOURCES: usize = MOUNTED + 2;
const REACH: f32 = 540.;
pub const FRAME_SIZE: usize = 5 + 3 + SOURCES * 4 + (MOUNTED + 2) * 5 + 1;

#[derive(Clone, Copy, Default)]
struct Return {
    image: Vec3,
    gain: f32,
    cutoff: f32,
}

struct Scene<'a> {
    terrain: &'a Terrain,
    eye: Vec3,
    step: f32,
}

impl Scene<'_> {
    fn hit(&self, start: Vec3, end: Vec3) -> Option<Vec3> {
        let delta = end - start;
        let steps = (delta.xz().length() / self.step).ceil().max(2.) as usize;
        let step = delta / steps as f32;
        for i in 1..steps {
            let p = start + step * i as f32;
            if p.y + 0.015 < self.terrain.surface(p.xz()) {
                return Some(p - step);
            }
        }
        None
    }

    fn mirror(&self, source: Vec3) -> Option<Return> {
        let mut p = self.eye.lerp(source, 0.5);
        if p.y - self.terrain.surface(p.xz()) > REACH * 0.5 {
            return None;
        }
        for _ in 0..3 {
            let height = self.terrain.surface(p.xz());
            let ship = carrier::height(p.xz()).is_some();
            let (normal, gain, cutoff) = if ship {
                (Vec3::Y, 0.54, 11000.)
            } else if height == 0. {
                (Vec3::Y, 0.46, 6400.)
            } else if on_airfield(p.xz()) {
                (Vec3::Y, 0.41, 8100.)
            } else {
                let slope = |d| self.terrain.surface(p.xz() - d) - self.terrain.surface(p.xz() + d);
                let n = Vec3::new(slope(Vec2::X), 2., slope(Vec2::Y)).normalize();
                (n, 0.25, 2300.)
            };
            p.y = height;
            let a = (self.eye - p).dot(normal);
            let b = (source - p).dot(normal);
            if a <= 0. || b <= 0. {
                return None;
            }
            let image = source - self.eye - 2. * b * normal;
            let length = image.length();
            if length >= REACH {
                return None;
            }
            p = self.eye + image * (a / (a + b));
            if (self.terrain.surface(p.xz()) - p.y).abs() > 0.1 {
                continue;
            }
            if self.hit(self.eye, p).is_some() || self.hit(source, p).is_some() {
                return None;
            }
            return Some(Return {
                image,
                gain: gain * (1. - length / REACH).powi(2),
                cutoff,
            });
        }
        None
    }

    fn scatter(&self, origin: Vec3, right: Vec3) -> [Return; 2] {
        let mut sides = [Return::default(); 2];
        if origin.y > 2300. || self.eye.distance(origin) > REACH {
            return sides;
        }
        for i in 0..16 {
            let (x, z) = (i as f32 * std::f32::consts::TAU / 16.).sin_cos();
            let end = origin + Vec3::new(x, 0.09, z) * 300.;
            let Some(hit) = self.hit(origin, end) else {
                continue;
            };
            let incident = origin.distance(hit);
            let arrival = hit - self.eye;
            let length = incident + arrival.length();
            if incident < 6. || length >= REACH || arrival.length() < 1. {
                continue;
            }
            let side = &mut sides[usize::from(arrival.dot(right) > 0.)];
            let steel = carrier::height(hit.xz()).is_some();
            let gain = (if steel { 0.36 } else { 0.23 }) * (1. - length / REACH);
            if gain > side.gain && self.hit(self.eye, hit).is_none() {
                *side = Return {
                    image: arrival.normalize() * length,
                    gain,
                    cutoff: if steel { 4700. } else { 1900. },
                };
            }
        }
        sides
    }
}

fn hull_shadow(eye: Vec3, source: Vec3) -> f32 {
    let radii = Vec3::new(1.55, 0.87, 6.1);
    let start = eye / radii;
    let delta = (source - eye) / radii;
    let t = (-start.dot(delta) / delta.length_squared().max(1e-6)).clamp(0., 1.);
    let clearance = (start + delta * t).length();
    0.52 * ((1. - clearance) / 0.55).clamp(0., 1.)
}

pub fn append(
    frame: &mut Vec<f32>,
    view: &View,
    wheels: &[f32; 7],
    terrain: &Terrain,
    crashed: bool,
) {
    let basis = Mat3::from_cols(view.right, view.up, -view.look);
    let offsets = view.audio_sources(wheels);
    for offset in offsets {
        frame.extend(offset.to_array());
    }
    let site = carrier::SITES[carrier::nearest(view.position.xz())];
    let near_ship = carrier::relative(view.position.xz(), site).length_squared() < 650_f32.powi(2);
    let scene = Scene {
        terrain,
        eye: view.eye,
        step: if near_ship { 0.5 } else { 3. },
    };
    let local = view.body.conjugate();
    let eye = local * (view.eye - view.position);
    let mut returns = [Return::default(); MOUNTED];
    for (i, &offset) in offsets[1..].iter().enumerate() {
        if offset.length_squared() > 650_f32.powi(2) || (crashed && i != 0) {
            frame.push(0.);
            continue;
        }
        let source = scene.eye + basis * offset;
        let obstruction = if scene.hit(scene.eye, source).is_some() {
            1.
        } else if i == 0 || crashed {
            0.
        } else {
            hull_shadow(eye, local * (source - view.position))
        };
        frame.push(obstruction);
        if i < MOUNTED && !crashed {
            returns[i] = scene.mirror(source).unwrap_or_default();
        }
    }
    let sides = scene.scatter(view.position + Vec3::Y * 0.5, view.right);
    for path in returns.into_iter().chain(sides) {
        frame.extend((basis.transpose() * path.image).to_array());
        frame.extend([path.gain, path.cutoff]);
    }
    frame.push(f32::from(carrier::height(view.position.xz()).is_some()));
    debug_assert_eq!(frame.len(), FRAME_SIZE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        terrain::{FIELD_HEIGHT, FIELD_X},
        view::{Pose, Rig},
        world::PERIOD,
    };
    use std::sync::LazyLock;

    static TERRAIN: LazyLock<Terrain> = LazyLock::new(Terrain::generate);

    fn scene(eye: Vec3) -> Scene<'static> {
        Scene {
            terrain: &TERRAIN,
            eye,
            step: 0.5,
        }
    }

    #[test]
    fn reflected_image_uses_both_legs_and_surface_material() {
        let bounce = |floor| {
            let eye = floor + Vec3::Y * 4.;
            let source = floor + Vec3::new(12., 1., 0.);
            let path = scene(eye).mirror(source).unwrap();
            assert!(path.image.abs_diff_eq(Vec3::new(12., -5., 0.), 1e-4));
            assert_eq!(path.image.length(), 13.);
            assert!(path.image.length() > source.distance(eye));
            path
        };
        let sea = bounce(Vec3::ZERO);
        let runway = bounce(Vec3::new(FIELD_X, FIELD_HEIGHT, 0.));
        assert!(sea.cutoff < runway.cutoff && sea.gain > runway.gain);
        assert!(scene(Vec3::Y * 500.).mirror(Vec3::Y * 520.).is_none());
    }

    #[test]
    fn ship_blocks_low_rays_and_scatters_from_the_side() {
        for site in carrier::SITES {
            let p =
                site + carrier::alignment().rotate(Vec2::new(27.25, 31.25) - carrier::FIRST_WIRE);
            let tower = Vec3::new(p.x, carrier::DECK + 6., p.y);
            let eye = tower - Vec3::X * 35.;
            let far = tower + Vec3::X * 30.;
            let scene = scene(eye);
            assert!(scene.hit(eye, far).is_some());
            assert!(
                scene
                    .hit(eye + Vec3::Y * 100., far + Vec3::Y * 100.)
                    .is_none()
            );
            assert!(scene.mirror(far).is_none());
            let side = scene.scatter(eye + Vec3::Z * 2., Vec3::X)[1];
            assert!(side.gain > 0. && side.image.x > 0. && side.image.length() > 12.);
        }
    }

    #[test]
    fn frame_preserves_camera_basis_and_distinguishes_deck_from_runway() {
        let mut rig = Rig::default();
        rig.advance(0., Pose::default());
        let start = carrier::start(false, false);
        let jet = Vec3::new(start.x, carrier::DECK + 2.5, start.y);
        let render = |pos, mode| {
            let view = rig.view(pos, 1.6, mode, 1.);
            let mut frame = view.cues(1.6).to_vec();
            append(&mut frame, &view, &[0.; 7], &TERRAIN, false);
            assert_eq!(frame.len(), 90);
            assert!(frame[5..].iter().all(|v| v.is_finite()));
            assert!((Vec3::from_slice(&frame[5..8]).length() - 1.).abs() < 1e-5);
            frame
        };
        let deck = render(jet, 0);
        let nose = render(jet, 1);
        assert!(deck[16] < 0. && nose[16] > 0.);
        assert!(deck[36] > 0. && deck[37] == 0.);
        assert_eq!(deck[89], 1.);
        assert_eq!(
            render(Vec3::new(FIELD_X, FIELD_HEIGHT + 2.5, 0.), 0)[89],
            0.
        );
        let wrapped = render(jet + Vec3::X * PERIOD, 0);
        for (a, b) in deck[8..35].iter().zip(&wrapped[8..35]) {
            assert!((a - b).abs() < 0.003);
        }
        for mode in 2..=5 {
            render(jet, mode);
        }
    }
}

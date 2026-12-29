use crate::{
    carrier,
    terrain::{FIELD_X, RUNWAY_END, Terrain, on_airfield},
    view::View,
    world::PERIOD,
};
use strata_engine::math::{Mat3, Vec2, Vec3, Vec3Swizzles};

pub mod propagation;
mod rays;
pub use rays::Objects;

const MOUNTED: usize = 7;
const SOURCES: usize = MOUNTED + 2;
const REACH: f32 = 540.;
pub const FRAME_SIZE: usize = 5 + 3 + SOURCES * 4 + (MOUNTED + 2) * 5 + 1;
pub const POINT_SIZE: usize = 4 * 5;
pub const WORLD_FRAME_SIZE: usize = FRAME_SIZE + 2 * 5 + 4 * POINT_SIZE;

pub fn mounted_gain(view: &View) -> f32 {
    let distance = view.eye.distance(view.position);
    if distance < 0.01 {
        return 0.;
    }
    ((60. - distance) / 20.).clamp(0., 1.)
}

#[derive(Clone, Copy, PartialEq)]
enum Material {
    Steel,
    Water,
    Pavement,
    Soil,
    Rock,
    Leaves,
}

impl Material {
    fn ground(point: Vec3, normal: Vec3) -> Self {
        let x = point.x - FIELD_X;
        let z = point.z.abs();
        if on_airfield(point.xz()) {
            let t = ((z - if point.z > 0. { 845. } else { 685. }) / 236.).clamp(0., 1.);
            let ramp = (x - 122. * t * t * (3. - 2. * t)).abs()
                / (1. + (732. / 236. * t * (1. - t)).powi(2)).sqrt();
            let bend = Vec2::new((x - 61.).abs() - 19., z - 2000.)
                .max(Vec2::ZERO)
                .length();
            if (x.abs() < 43. && z < RUNWAY_END + 76.)
                || ((x - 122.).abs() < 13. && z < 2000.)
                || ((x - 154.).abs() < 45. && (point.z - 1750.).abs() < 206.)
                || (z >= 2000. && (bend - 42.).abs() < 13.)
                || ((x - 61.).abs() < 52. && (z - 875.).abs() < 250. && ramp < 12.)
                || ((x - 61.).abs() < 61. && z < 13.)
            {
                return Self::Pavement;
            }
        }
        if normal.y < 0.76 || point.y > 720. {
            Self::Rock
        } else {
            Self::Soil
        }
    }

    fn response(self) -> (f32, f32, f32) {
        match self {
            Self::Steel => (0.56, 11000., 0.37),
            Self::Water => (0.48, 6400., 0.09),
            Self::Pavement => (0.41, 8100., 0.15),
            Self::Rock => (0.36, 4900., 0.49),
            Self::Soil => (0.21, 2100., 0.42),
            Self::Leaves => (0.13, 1250., 0.73),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Return {
    image: Vec3,
    gain: f32,
    cutoff: f32,
}

struct Tracer<'a> {
    terrain: &'a Terrain,
    eye: Vec3,
    objects: &'a Objects,
}

impl Tracer<'_> {
    fn floor(&self, p: Vec2) -> (f32, bool) {
        let sector = (p / PERIOD).round();
        let local = p - sector * PERIOD;
        if let Some(height) = carrier::height_in(local, sector, self.terrain.hostiles) {
            (height, true)
        } else {
            (self.terrain.sample_region(local, sector).max(0.), false)
        }
    }

    fn mirror(&self, source: Vec3) -> Option<Return> {
        let mut p = self.eye.lerp(source, 0.5);
        let direct = self.eye.distance(source);
        for _ in 0..3 {
            let (height, ship) = self.floor(p.xz());
            p.y = height;
            let (normal, material) = if ship {
                (Vec3::Y, Material::Steel)
            } else if height == 0. {
                (Vec3::Y, Material::Water)
            } else {
                let slope = |d| self.floor(p.xz() - d).0 - self.floor(p.xz() + d).0;
                let n = Vec3::new(slope(Vec2::X), 2., slope(Vec2::Y)).normalize();
                (n, Material::ground(p, n))
            };
            let a = (self.eye - p).dot(normal);
            let b = (source - p).dot(normal);
            if a <= 0. || b <= 0. {
                return None;
            }
            let image = source - self.eye - 2. * b * normal;
            let length = image.length();
            if length - direct >= REACH {
                return None;
            }
            p = self.eye + image * (a / (a + b));
            if (self.floor(p.xz()).0 - p.y).abs() > 0.02 {
                continue;
            }
            let incoming = self.trace(source, p);
            let outgoing = self.trace(self.eye, p);
            if incoming.solid.is_some() || outgoing.solid.is_some() {
                return None;
            }
            let (gain, cutoff, _) = material.response();
            let cover = (-0.047 * (incoming.foliage + outgoing.foliage)).exp();
            return Some(Return {
                image,
                gain: cover * gain * (1. - (length - direct) / REACH).powi(2) * (direct + 10.)
                    / (length + 10.),
                cutoff: cutoff * cover.max(0.15),
            });
        }
        None
    }

    fn scatter(&self, origin: Vec3, right: Vec3) -> [Return; 4] {
        let mut sides = [Return::default(); 4];
        let direct = self.eye.distance(origin);
        let reverse = direct > REACH;
        let (start_point, end_point) = if reverse {
            (self.eye, origin)
        } else {
            (origin, self.eye)
        };
        if start_point.y > 2300. {
            return sides;
        }
        let rays = if reverse { 16 } else { 48 };
        for i in 0..rays {
            let (x, z) = (i as f32 * std::f32::consts::TAU / rays as f32).sin_cos();
            let mut dir = Vec3::new(x, [0.09, -0.36, -0.08][i % 3], z).normalize();
            let initial = dir;
            let mut start = start_point;
            let mut travelled = 0.;
            let mut energy = 1.;
            let mut bandwidth = 19000_f32;
            for depth in 0..2 {
                let ray = self.trace(start, start + dir * (REACH - travelled).min(300.));
                let Some(hit) = ray.canopy.or(ray.solid) else {
                    break;
                };
                let incidence = -dir.dot(hit.normal);
                if incidence <= 0. {
                    break;
                }
                travelled += start.distance(hit.point);
                if travelled >= REACH {
                    break;
                }
                dir += 2. * incidence * hit.normal;
                start = hit.point + hit.normal * 0.04;
                let (reflection, cutoff, diffuse) = hit.material.response();
                bandwidth = bandwidth.min(cutoff) * 0.87;
                energy *= reflection * (0.65 + 0.35 * incidence);
                let arrival = hit.point - end_point;
                let length = travelled + arrival.length();
                let outgoing = -arrival.normalize_or_zero();
                let incoming = if reverse { initial } else { -outgoing };
                let facing = outgoing.dot(hit.normal);
                if length - direct < REACH
                    && facing > 0.
                    && travelled > 2.
                    && arrival.length() > 1.
                    && (depth > 0 || hit.normal.y < 0.96)
                {
                    let side = &mut sides[depth * 2 + usize::from(incoming.dot(right) > 0.)];
                    let lobe = dir.dot(outgoing).max(0.).powi(12);
                    let gain = energy
                        * (diffuse * facing.sqrt() + (1. - diffuse) * lobe)
                        * (1. - (length - direct) / REACH)
                        * (direct + 20.)
                        / (length + 20.);
                    if gain > side.gain {
                        let back = self.trace(end_point, start);
                        let cover = (-0.047 * back.foliage).exp();
                        if back.solid.is_none() && gain * cover > side.gain {
                            *side = Return {
                                image: incoming * length,
                                gain: gain * cover,
                                cutoff: bandwidth * cover.max(0.15),
                            };
                        }
                    }
                }
                energy *= 1. - diffuse;
                if energy < 0.05 || dir.y > 0. && start.y > 2100. {
                    break;
                }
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
    Objects::default().render(frame, view, wheels, terrain, crashed, Vec3::ZERO);
}

impl Objects {
    pub fn point(
        &self,
        view: &View,
        terrain: &Terrain,
        origin: Vec3,
        source: Option<Vec3>,
    ) -> [f32; POINT_SIZE] {
        let Some(source) = source else {
            return [0.; POINT_SIZE];
        };
        let scene = Tracer {
            terrain,
            eye: view.eye + origin,
            objects: self,
        };
        let listener = Mat3::from_cols(view.right, view.up, -view.look).transpose();
        let delta = source - scene.eye;
        let mut data = [0.; POINT_SIZE];
        data[..3].copy_from_slice(&(listener * delta).to_array());
        let shadow = scene.trace(scene.eye, source).shadow();
        data[3] = 1. - 0.9 * shadow;
        data[4] = 19000. * 0.065_f32.powf(shadow);
        let [left, right, late_left, late_right] = scene.scatter(source, view.right);
        let strongest = |a: Return, b: Return| if a.gain > b.gain { a } else { b };
        let echoes = [
            scene.mirror(source).unwrap_or_default(),
            strongest(left, right),
            strongest(late_left, late_right),
        ];
        for (path, out) in echoes.into_iter().zip(data[5..].as_chunks_mut::<5>().0) {
            out[..3].copy_from_slice(&(listener * path.image).to_array());
            out[3] = path.gain;
            out[4] = path.cutoff;
        }
        data
    }

    pub fn append_world(
        &self,
        frame: &mut Vec<f32>,
        view: &View,
        wheels: &[f32; 7],
        terrain: &Terrain,
        crashed: bool,
        air: &propagation::Air,
    ) {
        let origin = air.eye - view.eye;
        let (late, sites) = self.render(frame, view, wheels, terrain, crashed, origin);
        for path in late {
            frame.extend(path.image.to_array());
            frame.extend([path.gain, path.cutoff]);
        }
        let upwind = -air.wind.normalize_or(Vec3::Z);
        let rain = air.eye + Vec3::Y * 5. + upwind * 1.5;
        let gust = air.eye + upwind * 8. + Vec3::Y * 1.2;
        for source in sites.into_iter().chain([Some(rain), Some(gust)]) {
            frame.extend(self.point(view, terrain, origin, source));
        }
        debug_assert_eq!(frame.len(), WORLD_FRAME_SIZE);
    }

    fn render(
        &self,
        frame: &mut Vec<f32>,
        view: &View,
        wheels: &[f32; 7],
        terrain: &Terrain,
        crashed: bool,
        origin: Vec3,
    ) -> ([Return; 2], [Option<Vec3>; 2]) {
        let basis = Mat3::from_cols(view.right, view.up, -view.look);
        let mut offsets = view.audio_sources(wheels);
        let position = view.position + origin;
        let site = carrier::nearest(view.eye.xz());
        if origin != Vec3::ZERO {
            offsets[8] = Vec3::Z * 2000.;
            if !carrier::FLEET.iter().any(|ship| {
                ship.site == site
                    && ship.sector * PERIOD == origin.xz()
                    && (!ship.hostile || terrain.hostiles)
            }) {
                offsets[9] = Vec3::Z * 2000.;
            }
        }
        for offset in offsets {
            frame.extend(offset.to_array());
        }
        let scene = Tracer {
            terrain,
            eye: view.eye + origin,
            objects: self,
        };
        let local = view.body.conjugate();
        let eye = local * (view.eye - view.position);
        let mounted = mounted_gain(view) > 0.;
        let mut returns = [Return::default(); MOUNTED];
        let mut sites = [None; 2];
        for (i, &offset) in offsets[1..].iter().enumerate() {
            if i >= MOUNTED {
                let slot = i - MOUNTED;
                if offset.length() < [1400., 1050.][slot] {
                    sites[slot] = Some(scene.eye + basis * offset);
                }
                frame.push(0.);
                continue;
            }
            if i > 0 && (!mounted || crashed) {
                frame.push(0.);
                continue;
            }
            let source = scene.eye + basis * offset;
            let hull = if i == 0 || !mounted || crashed {
                0.
            } else {
                hull_shadow(eye, local * (source - position))
            };
            let obstruction = scene.trace(scene.eye, source).shadow();
            frame.push(1. - (1. - hull) * (1. - obstruction));
            if i == 0 || (mounted && !crashed) {
                returns[i] = scene.mirror(source).unwrap_or_default();
            }
        }
        let [left, right, late_left, late_right] =
            scene.scatter(position + Vec3::Y * 0.5, view.right);
        let listener = |path: Return| Return {
            image: basis.transpose() * path.image,
            ..path
        };
        for path in returns.into_iter().chain([left, right]).map(listener) {
            frame.extend(path.image.to_array());
            frame.extend([path.gain, path.cutoff]);
        }
        frame.push(f32::from(scene.floor(position.xz()).1));
        debug_assert_eq!(frame.len(), FRAME_SIZE);
        ([listener(late_left), listener(late_right)], sites)
    }
}

#[cfg(test)]
struct Scene<'a> {
    terrain: &'a Terrain,
    eye: Vec3,
    step: f32,
}

#[cfg(test)]
impl Scene<'_> {
    fn tracer(&self) -> Tracer<'_> {
        static EMPTY: std::sync::LazyLock<Objects> = std::sync::LazyLock::new(Objects::default);
        assert_eq!(self.step, 0.5);
        Tracer {
            terrain: self.terrain,
            eye: self.eye,
            objects: &EMPTY,
        }
    }
    fn hit(&self, a: Vec3, b: Vec3) -> Option<rays::Hit> {
        self.tracer().trace(a, b).solid
    }
    fn mirror(&self, p: Vec3) -> Option<Return> {
        self.tracer().mirror(p)
    }
    fn scatter(&self, p: Vec3, right: Vec3) -> [Return; 4] {
        self.tracer().scatter(p, right)
    }
}

#[cfg(test)]
#[expect(
    clippy::chunks_exact_to_as_chunks,
    reason = "Keep the pre-extraction acoustic regression fixtures unchanged"
)]
mod tests {
    use super::*;
    use crate::{
        terrain::{FIELD_HEIGHT, FIELD_X},
        view::{Pose, Rig},
        world::PERIOD,
    };
    use std::sync::LazyLock;

    static TERRAIN: LazyLock<Terrain> = LazyLock::new(Terrain::generate);

    #[test]
    fn solid_rock_blocks_but_crowns_absorb_by_traversed_distance() {
        let eye = Vec3::new(FIELD_X - 20., FIELD_HEIGHT + 5., 0.);
        let end = eye + Vec3::X * 40.;
        let objects = Objects::new(
            &[
                [FIELD_X, FIELD_HEIGHT, 0., 0.],
                [FIELD_X + 12., FIELD_HEIGHT, 0., 0.],
            ],
            &[[FIELD_X, FIELD_HEIGHT, 12., 0.]],
        );
        let tracer = Tracer {
            terrain: &TERRAIN,
            objects: &objects,
            eye,
        };
        let single = tracer.trace(eye, end - Vec3::X * 13.);
        let both = tracer.trace(eye, end);
        assert!(single.canopy.is_some() && single.solid.is_none());
        assert!(single.shadow() > 0. && both.shadow() > single.shadow());
        assert!(
            tracer
                .trace(eye + Vec3::Y * 20., end + Vec3::Y * 20.)
                .shadow()
                == 0.
        );
        let at = Vec3::new(FIELD_X, FIELD_HEIGHT + 0.1, 12.);
        let rock = tracer.trace(at - Vec3::X * 8., at + Vec3::X * 8.);
        assert!(rock.solid.unwrap().material == Material::Rock && rock.shadow() > both.shadow());
        assert!(rock.solid.unwrap().normal.x < 0.);
    }

    #[test]
    fn surface_rays_follow_triangles_and_sea_level() {
        let objects = Objects::default();
        for x in [0., FIELD_X, -1500.75, -3208.5, -6300.25] {
            let eye = Vec3::new(x, 2200., 103.5);
            let tracer = Tracer {
                terrain: &TERRAIN,
                objects: &objects,
                eye,
            };
            let hit = tracer.trace(eye, eye.with_y(-10.)).solid.unwrap();
            let y = TERRAIN.surface(eye.xz());
            assert!((hit.point.y - y).abs() < 0.002);
            assert_eq!(hit.material == Material::Water, y == 0.);
            assert!(hit.normal.y > 0.);
        }
    }

    #[test]
    fn tower_and_deck_produce_separate_second_bounces_only_at_active_berths() {
        let objects = Objects::default();
        let p = carrier::SITES[0]
            + carrier::alignment().rotate(Vec2::new(27.25, 31.25) - carrier::FIRST_WIRE);
        let eye = Vec3::new(p.x - 35., carrier::DECK + 6., p.y);
        let tracer = Tracer {
            terrain: &TERRAIN,
            objects: &objects,
            eye,
        };
        let sides = tracer.scatter(eye + Vec3::Z * 2., Vec3::X);
        assert!(sides[1].gain > 0.);
        assert!(sides[2..].iter().any(|p| p.gain > 0.
            && p.gain < sides[1].gain
            && p.image.length() > 12.
            && p.cutoff < sides[1].cutoff));
        let absent = eye + Vec3::X * PERIOD;
        assert!(tracer.trace(absent, absent + Vec3::X * 70.).solid.is_none());
        let open = Tracer {
            eye: Vec3::new(210., 15., 0.),
            ..tracer
        };
        assert!(open.scatter(open.eye, Vec3::X).iter().all(|p| p.gain == 0.));
    }

    fn scene(eye: Vec3) -> Scene<'static> {
        Scene {
            terrain: &TERRAIN,
            eye,
            step: 0.5,
        }
    }

    #[test]
    fn point_paths_keep_distant_obstructions_and_reflections() {
        let mut view = Rig::default().view(Vec3::ZERO, 1.6, 0, 1.);
        view.eye = Vec3::new(FIELD_X, FIELD_HEIGHT + 5., -1100.);
        let source = view.eye + Vec3::Z * 2200.;
        let paths = |objects: Objects| objects.point(&view, &TERRAIN, Vec3::ZERO, Some(source));
        let clear = paths(Objects::default());
        let covered = paths(Objects::new(&[[FIELD_X, FIELD_HEIGHT, 920., 0.]], &[]));
        assert_eq!(clear[3], 1.);
        assert!(covered[3] < clear[3] && covered[4] < clear[4]);
        assert!(clear[8] > 0. && clear[9] < clear[4]);
        assert!(Vec3::from_slice(&clear[5..]).length() > 2200.);
    }

    #[test]
    fn weather_and_site_emitters_follow_the_listener_and_wind() {
        let mut view = Rig::default().view(Vec3::ZERO, 1.6, 0, 1.);
        let site = carrier::start(true, false);
        view.eye = Vec3::new(site.x, carrier::DECK + 6., site.y);
        let mut frame = view.cues(1.6).to_vec();
        let air = propagation::Air {
            eye: view.eye,
            wind: Vec3::X * 14.,
            speed: 340.,
            time: 0.,
            listener: Vec3::ZERO,
        };
        Objects::default().append_world(&mut frame, &view, &[0.; 7], &TERRAIN, false, &air);
        assert_eq!(frame.len(), WORLD_FRAME_SIZE);
        let mut sources = frame[WORLD_FRAME_SIZE - 4 * POINT_SIZE..].chunks_exact(POINT_SIZE);
        let [apron, deck, rain, wind] = std::array::from_fn(|_| sources.next().unwrap());
        assert!(apron.iter().all(|v| *v == 0.));
        assert!(deck[3] > 0. && rain[3] > 0. && wind[3] > 0.);
        let basis = Mat3::from_cols(view.right, view.up, -view.look);
        assert!((basis * Vec3::from_slice(wind)).x < -7.9);
        assert!((basis * Vec3::from_slice(rain)).y > 4.9);
        for sound in [rain, wind] {
            assert!(sound[8] > 0. && sound[9] < sound[4]);
            assert!(Vec3::from_slice(&sound[5..]).length() > Vec3::from_slice(sound).length());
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

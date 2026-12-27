use crate::{terrain::Terrain, view::View, wake::Billboard};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};

const SECTIONS: [(Vec3, Vec3); 13] = [
    (Vec3::ZERO, Vec3::new(1.9, 0.82, 1.95)),
    (Vec3::new(-4.2, 0., 1.6), Vec3::new(2.4, 0.1, 2.1)),
    (Vec3::new(4.2, 0., 1.6), Vec3::new(2.4, 0.1, 2.1)),
    (Vec3::new(-2., 1.6, 4.), Vec3::new(0.5, 1.5, 2.)),
    (Vec3::new(2., 1.6, 4.), Vec3::new(0.5, 1.5, 2.)),
    (Vec3::new(-2.9, 0., 6.), Vec3::new(1.1, 0.09, 1.4)),
    (Vec3::new(2.9, 0., 6.), Vec3::new(1.1, 0.09, 1.4)),
    (Vec3::new(0., 0.2, -5.), Vec3::new(0.8, 0.95, 3.6)),
    (Vec3::new(0., 0., 3.8), Vec3::new(1.85, 0.55, 1.8)),
    (Vec3::new(-1.04, 0., 6.), Vec3::splat(0.72)),
    (Vec3::new(1.04, 0., 6.), Vec3::splat(0.72)),
    (Vec3::new(-1.2, -0.55, -0.4), Vec3::new(0.72, 0.42, 2.6)),
    (Vec3::new(1.2, -0.55, -0.4), Vec3::new(0.72, 0.42, 2.6)),
];
pub const UNIFORMS: usize = 8 + SECTIONS.len() * 16;

const STEP: f32 = 1. / 120.;

#[derive(Clone, Copy)]
struct Piece {
    position: Vec3,
    rotation: Quat,
    velocity: Vec3,
    spin: Vec3,
    release: f32,
    detached: bool,
    scale: Vec3,
}

fn normal(terrain: &Terrain, point: Vec2) -> Vec3 {
    let slope = |d| terrain.surface(point - d) - terrain.surface(point + d);
    Vec3::new(slope(Vec2::X), 2., slope(Vec2::Y)).normalize()
}

impl Piece {
    fn step(&mut self, origin: Vec3, size: Vec3, terrain: &Terrain, ditching: bool) {
        let p = origin + self.position;
        if p.y < -size.length() {
            return;
        }
        self.velocity.y -= 9.81 * STEP;
        let drag = if self.detached { 0.006 } else { 0.00012 };
        self.velocity /= 1. + drag * self.velocity.length() * STEP;
        self.position += self.velocity * STEP;
        self.rotation = (Quat::from_scaled_axis(self.spin * STEP) * self.rotation).normalize();
        let p = origin + self.position;
        let height = terrain.surface(p.xz());
        let size = size * self.scale;
        if p.y > height.max(0.) + size.length() {
            return;
        }
        let n = if height <= 0. {
            Vec3::Y
        } else {
            normal(terrain, p.xz())
        };
        let local = self.rotation.inverse() * n;
        let support = (local * size).length();
        let penetration = support - (p.y - height.max(0.)) * n.y;
        if penetration <= 0. {
            return;
        }
        let arm = self.rotation * (-local * size * size / support);
        let contact = self.velocity + self.spin.cross(arm);
        let approach = (-contact.dot(n)).max(0.);
        if height <= 0. {
            let immersion = (penetration / (2. * support)).min(1.);
            let resistance = if ditching { 0.019 } else { 0.16 };
            let drag = immersion * resistance * self.velocity.length() * STEP;
            self.velocity /= 1. + drag;
            self.spin /= 1. + 3. * drag;
            if ditching {
                self.velocity.y += (28. * immersion - 6. * self.velocity.y) * STEP;
            } else {
                self.velocity.y -= 7. * immersion * STEP;
            }
            return;
        }
        let lever = arm.cross(n);
        let inertia = size.length_squared() / 4.;
        let restitution = if self.detached { 0.16 } else { 0.035 };
        let impulse = (1. + restitution) * approach / (1. + lever.length_squared() / inertia);
        self.velocity += impulse * n;
        self.spin += lever * (impulse / inertia);
        let tangent = self.velocity.reject_from_normalized(n);
        let friction = 0.62 * impulse + 0.012 * STEP * tangent.length_squared();
        self.velocity -= tangent.clamp_length_max(friction);
        self.spin = self.spin.clamp_length_max(16.) * (-0.035 * impulse - 2.5 * STEP).exp();
        self.position += n * penetration;
        if approach > 18. {
            let crush = ((approach - 18.) / 140.).min(0.85);
            self.scale = self.scale.min(Vec3::ONE - local.abs() * crush);
        }
        if self.velocity.length_squared() < 0.04 && self.spin.length_squared() < 0.04 {
            self.velocity = Vec3::ZERO;
            self.spin = Vec3::ZERO;
        }
    }
}

struct Strike {
    point: Vec3,
    born: f32,
    speed: f32,
}

pub struct Crash {
    age: f32,
    origin: Vec3,
    pieces: [Piece; SECTIONS.len()],
    center: Vec3,
    strength: f32,
    damage: f32,
    incidence: f32,
    normal: Vec3,
    forward: Vec3,
    side: Vec3,
    trail: Vec<Strike>,
}

fn drag(rate: f32, t: f32) -> f32 {
    1. - (-rate * t).exp()
}

fn sequence(mut seed: u32) -> impl FnMut() -> f32 {
    move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    }
}

impl Crash {
    pub fn new(
        origin: Vec3,
        position: Vec3,
        body: Quat,
        velocity: Vec3,
        terrain: &Terrain,
    ) -> Self {
        let horizontal = Vec3::new(velocity.x, 0., velocity.z);
        let forward = horizontal.try_normalize().unwrap_or(Vec3::NEG_Z);
        let side = forward.cross(Vec3::Y);
        let center = position - origin;
        let speed = velocity.length();
        let strength = (speed / 210.).clamp(0.18, 1.8).sqrt();
        let n = normal(terrain, origin.xz());
        let approach = (-velocity.dot(n)).max(0.);
        let incidence = approach / speed.max(1.);
        let skid = velocity.reject_from_normalized(n);
        let loading = approach.hypot(0.145 * skid.length());
        let damage = ((loading - 12.) / 22.).clamp(0., 1.);
        let torque = -center.cross(n * approach - 0.18 * skid) / 105.;
        let pieces = std::array::from_fn(|i| {
            let pivot = body * SECTIONS[i].0;
            let position = center + pivot;
            let limit = match i {
                1..=6 => 0.12,
                9..=12 => 0.38,
                _ => 0.68,
            };
            Piece {
                position,
                rotation: body,
                velocity,
                spin: torque.clamp_length_max(3.5) * damage,
                release: if damage >= limit {
                    position.length() / (32. + approach + 0.12 * speed)
                } else {
                    f32::INFINITY
                },
                detached: false,
                scale: Vec3::ONE,
            }
        });
        let slope =
            |direction: Vec3| terrain.surface((origin - 24. * forward + 24. * direction).xz());
        Self {
            age: 0.,
            origin,
            pieces,
            center,
            strength,
            damage,
            incidence,
            normal: n,
            forward,
            side: if slope(side) <= slope(-side) {
                side
            } else {
                -side
            },
            trail: vec![Strike {
                point: Vec3::ZERO,
                born: 0.,
                speed,
            }],
        }
    }

    pub fn water(&self) -> bool {
        self.origin.y == 0.
    }

    pub fn water_contact(&self, time: f32) -> (Vec2, f32) {
        let index = self
            .trail
            .partition_point(|s| s.born < time)
            .saturating_sub(1);
        let strike = &self.trail[index];
        let point = self.origin + strike.point;
        let speed = if self.water() && point.y == 0. {
            strike.speed
        } else {
            0.
        };
        (point.xz(), speed)
    }

    pub fn inherit_rotation(&mut self, angular: Vec3) {
        for piece in &mut self.pieces {
            piece.spin += angular;
            piece.velocity += angular.cross(piece.position - self.center);
        }
    }

    fn surface(&self, terrain: &Terrain, offset: Vec3) -> f32 {
        terrain.surface((self.origin + offset).xz()) - self.origin.y
    }

    pub fn advance(&mut self, dt: f32, terrain: &Terrain) -> f32 {
        let ticks = |t: f32| (t.min(18.) / STEP).round() as u32;
        for tick in ticks(self.age)..ticks(self.age + dt) {
            let time = tick as f32 * STEP;
            let ditching = self.damage < 0.12;
            let incoming = self.pieces[0].velocity;
            self.pieces[0].step(self.origin, SECTIONS[0].1, terrain, ditching);
            let hull = self.pieces[0];
            let shock = (incoming - hull.velocity).length();
            for (piece, (pivot, size)) in self.pieces.iter_mut().zip(SECTIONS).skip(1) {
                if !piece.detached {
                    let offset = hull.rotation * pivot;
                    if time >= piece.release || (piece.release.is_finite() && shock > 8.) {
                        piece.detached = true;
                        let axis = offset.normalize().cross(piece.velocity);
                        piece.spin += axis * (0.04 * self.damage);
                    } else {
                        piece.position = hull.position + offset;
                        piece.rotation = hull.rotation;
                        piece.velocity = hull.velocity + hull.spin.cross(offset);
                        piece.spin = hull.spin;
                        continue;
                    }
                }
                piece.step(self.origin, size, terrain, false);
            }
            if time < 4. && self.trail.len() < 96 {
                let last = self.trail.last().unwrap().point;
                for (piece, (_, size)) in self.pieces.iter().zip(SECTIONS) {
                    let speed = piece.velocity.length();
                    let mut point = piece.position;
                    if speed < 12. || (point - last).dot(self.forward) < 2.5 {
                        continue;
                    }
                    point.y = self.surface(terrain, point);
                    let clearance = piece.position.y - point.y;
                    let radius = (piece.rotation.inverse() * self.normal * size).length();
                    if (-radius..radius + 0.35).contains(&clearance) {
                        self.trail.push(Strike {
                            point,
                            born: time,
                            speed,
                        });
                        break;
                    }
                }
            }
        }
        self.age += dt;
        self.age
    }

    pub fn visible_wreck(&self) -> bool {
        self.pieces
            .iter()
            .zip(SECTIONS)
            .any(|(piece, (_, size))| self.origin.y + piece.position.y + size.length() > 0.)
    }

    pub fn camera(&self, view: &mut View, aspect: f32, terrain: &Terrain) {
        let t = self.age;
        let pan = drag(1.1, t);
        let travel = drag(3., t);
        let path = self.pieces[0].position;
        let width = path.xz().length();
        let scale = (1.25 / aspect).max(1.).sqrt() * (1. + 0.009 * width);
        let follow = if self.water() { 0.8 - 0.23 * pan } else { 0.92 };
        let mut focus = self.center.lerp(path, follow);
        let floor = self.surface(terrain, focus);
        let initial = self.center.y.max(floor + 2.);
        focus.y = initial + (floor + 7. * self.strength - initial) * travel;
        let mut offset = (self.side * (8. + 43. * pan) - self.forward * (33. - 16. * pan)) * scale;
        offset.y = (8. + 12. * pan) * scale;
        let previous = view.eye - view.position;
        if previous.length() > 12. && previous.dot(self.forward) < 0. {
            offset = previous.lerp(offset, drag(5., t));
        }
        for i in 1..=8 {
            let s = i as f32 / 8.;
            let ground = self.surface(terrain, focus + offset * s);
            offset.y = offset.y.max((ground + 2. - focus.y) / s);
        }
        let shake = self.strength * self.damage * (-6.5 * t).exp();
        let kick = Vec3::new((47. * t).sin(), (68. * t).cos(), (39. * t).sin());
        view.eye = self.origin + focus + offset;
        view.look = (shake * kick - offset).normalize();
        view.right = view.look.cross(Vec3::Y).normalize();
        view.up = view.right.cross(view.look);
        view.tan = 0.51;
        view.position = self.origin;
        view.body = Quat::IDENTITY;
    }

    pub fn uniforms(&self, data: &mut [f32]) {
        let t = self.age;
        let last = self.trail.last().unwrap();
        let wreck = if self.water() {
            last.point
        } else {
            self.pieces[0].position
        };
        data[..4].copy_from_slice(&[t, self.strength, f32::from(self.water()), self.damage]);
        data[4..8].copy_from_slice(&wreck.extend(last.born).to_array());
        for (i, piece) in self.pieces.iter().enumerate() {
            let translation = piece.position - piece.rotation * (SECTIONS[i].0 * piece.scale);
            let transform =
                Mat4::from_scale_rotation_translation(piece.scale, piece.rotation, translation);
            data[8 + i * 16..24 + i * 16].copy_from_slice(&transform.to_cols_array());
        }
    }

    pub fn particles(
        &self,
        view: &View,
        wind: Vec2,
        terrain: &Terrain,
        output: &mut Vec<Billboard>,
    ) {
        output.clear();
        let t = self.age;
        let scale = self.strength;
        let water = self.water();
        let wind = Vec3::new(wind.x, 0., wind.y);
        let ignition = 0.035 + 0.12 * (1. - self.incidence);
        let tangent = self.forward.reject_from_normalized(self.normal);
        let mut emit =
            |p: Vec3, radius: f32, axis: Vec3, opacity: f32, noise: f32, age: f32, kind: f32| {
                let depth = (self.origin + p - view.eye).dot(view.look);
                if opacity > 0.001 && depth > radius {
                    output.push([
                        p.x, p.y, p.z, radius, axis.x, axis.y, axis.z, opacity, noise, age, kind,
                        depth,
                    ]);
                }
            };

        let (spacing, limit) = if water {
            (4, (8. * self.damage).round() as usize)
        } else {
            (1, self.trail.len())
        };
        for strike in self.trail.iter().step_by(spacing).take(limit) {
            let age = t - strike.born;
            if !(0. ..=3.).contains(&age) {
                continue;
            }
            let speed = strike.speed.min(300.);
            let mut random = sequence(391 + (strike.born * 1000.) as u32);
            if water {
                if self.damage < 0.12 || strike.point.y != 0. {
                    continue;
                }
                let velocity = speed
                    * (self.forward * (0.24 + 0.38 * random())
                        + self.side * (0.11 * (random() - 0.5))
                        + Vec3::Y * (0.016 + 0.024 * random()));
                let rate = 0.9 + 1.2 * random();
                let travel = drag(rate, age) / rate;
                let terminal = wind - Vec3::Y * (9.81 / rate);
                let p = strike.point + velocity * travel + terminal * (age - travel);
                if p.y <= 0. {
                    continue;
                }
                let seed = random();
                let length = 0.045 + 0.11 * random().powi(2);
                let angle = std::f32::consts::TAU * seed + age * (5. + 16. * random());
                let axis = Vec3::new(angle.cos(), angle.sin(), random() - 0.5) * length;
                emit(p, length * 0.35, axis, (p.y * 4.).min(1.), seed, age, 2.);
                continue;
            }
            for side in [-1., 1.] {
                let spread = self.side * side;
                for j in 0..5 {
                    let k = random();
                    let u = random();
                    let outward = spread * (0.04 + 0.12 * k);
                    let rise = self.normal * (0.035 + 0.16 * u);
                    let v = speed * (outward + rise + tangent * (0.08 + 0.13 * random()));
                    let travel = drag(1.8, age) / 1.8;
                    let center = strike.point + travel * v + wind * (age - travel) * 0.4;
                    let radius = scale * (1.2 + 3. * age + k);
                    if j == 0 {
                        emit(center, radius, Vec3::Y, 0.8 - age * 0.42, k, age, 4.);
                    } else if self.damage > 0.12 && age > ignition {
                        let p = center.lerp(strike.point, 0.55) + Vec3::Y * 3.5 * age;
                        emit(
                            p,
                            radius,
                            Vec3::Y * 2.,
                            1. - age * 0.34,
                            k,
                            age - ignition,
                            3.,
                        );
                    }
                }
            }
        }

        if !water && t < 4. {
            let mut random = sequence(7193);
            for i in 0..540 {
                let plume = i < 64;
                let chip = !plume && i % 7 == 0;
                let a = i as f32 * 2.39996;
                let radial = self.side * a.cos() + self.forward * a.sin();
                let r = random();
                let speed = random();
                let noise = random();
                let delay = 0.095 * random().powi(2) + if plume { ignition } else { 0. };
                let age = t - delay;
                if age < 0. || (chip || plume) && self.damage < 0.12 {
                    continue;
                }
                let spread = radial.reject_from_normalized(self.normal);
                let ejection = spread * (6. + 28. * speed) + self.normal * (6. + 32. * r);
                let velocity = scale * ejection * (0.72 + self.incidence)
                    + tangent * self.trail[0].speed * (0.08 + noise * 0.21);
                let mut p = self.normal * 0.4;
                let rate = if chip { 0.65 } else { 1.45 };
                p += velocity * drag(rate, age) / rate - Vec3::Y * 4.9 * age * age;
                let tangent = velocity * (-rate * age).exp() - Vec3::Y * 9.8 * age;
                if plume {
                    let fade = (1. - age / 1.9).max(0.);
                    let radius = scale * (1.3 + 3.7 * noise + 3.2 * age);
                    p *= 0.57;
                    p.y += 4.5 * age * age;
                    emit(p, radius, tangent * 0.07, fade, noise, age, 0.);
                } else {
                    let life = if chip { 3. } else { 0.22 + 0.58 * noise };
                    let fade = (1. - age / life).clamp(0., 1.);
                    let (width, axis, kind) = if chip {
                        let angle = a + age * 8.;
                        (
                            0.035 + 0.13 * r,
                            Vec3::new(angle.cos(), angle.sin(), 0.) * 0.22,
                            2.,
                        )
                    } else {
                        (0.024 + 0.045 * noise, tangent * 0.036, 1.)
                    };
                    emit(p, width, axis, fade, noise, age, kind);
                }
            }
        }
        if !water && self.damage > 0.12 {
            let mut random = sequence(517);
            for i in 0..96 {
                let age = (t - ignition + i as f32 * 0.0625) % 6.;
                let noise = random();
                let offset = Vec3::new(random() - 0.5, random(), random() - 0.5);
                if age < 0. || age > t - ignition {
                    continue;
                }
                let mut source = self.pieces[0].position;
                if let Some(hit) = self.trail.iter().find(|s| s.born >= t - age) {
                    source = hit.point;
                }
                source.y = source.y.max(self.surface(terrain, source));
                let p = source
                    + offset * (5. + age * 2.)
                    + (Vec3::Y * 8. + wind * drag(0.6, age) * 0.68) * age;
                let radius = scale * (3.8 + age * 1.95) * (0.75 + noise * 0.6);
                emit(p, radius, Vec3::Y, (1. - age / 6.).sqrt(), noise, age, 3.);
            }
        }
        output.sort_unstable_by(|a, b| b[11].total_cmp(&a[11]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        view::{Pose, Rig},
        wake::MAX_PARTICLES,
        world::{Track, orientation},
    };

    #[test]
    fn gentle_ditch_keeps_the_airframe_together_and_afloat() {
        let terrain = Terrain::generate();
        let mut crash = Crash::new(
            Vec3::ZERO,
            Vec3::Y * 2.,
            Quat::IDENTITY,
            Vec3::new(0., -1., -60.),
            &terrain,
        );
        crash.advance(6., &terrain);
        assert!(crash.pieces.iter().all(|p| !p.detached));
        let hull = crash.pieces[0];
        assert!((0. ..SECTIONS[0].1.y).contains(&hull.position.y));
        assert!(hull.velocity.y.abs() < 0.1 && hull.velocity.length() < 30.);
        assert!(hull.position.z < -100.);
    }

    #[test]
    fn glancing_strike_preserves_roll_and_forward_motion_across_frame_rates() {
        let terrain = Terrain::generate();
        let mut rig = Rig::default();
        rig.advance(0., Pose::default());
        let body = -Quat::from_rotation_z(-2. * STEP);
        rig.advance(
            STEP,
            Pose {
                body,
                ..Pose::default()
            },
        );
        let start = || {
            let mut crash = Crash::new(
                Vec3::ZERO,
                Vec3::Y * 2.,
                body,
                Vec3::new(0., -6., -210.),
                &terrain,
            );
            crash.inherit_rotation(rig.angular_velocity());
            crash
        };
        let mut a = start();
        assert!(a.pieces[1].velocity.y > 0. && a.pieces[2].velocity.y < -12.);
        a.advance(0.5, &terrain);
        let mut b = start();
        for _ in 0..30 {
            b.advance(1. / 60., &terrain);
        }
        assert!(a.trail.last().unwrap().point.z < -45.);
        for (p, q) in a.pieces.iter().zip(b.pieces) {
            assert_eq!(p.position, q.position);
            assert_eq!(p.rotation, q.rotation);
        }
    }

    #[test]
    fn head_on_hit_crushes_and_separates_sections_at_contact() {
        let terrain = Terrain::generate();
        let site = Vec2::new(-2010., -2350.);
        let origin = Vec3::new(site.x, terrain.sample(site), site.y);
        let n = normal(&terrain, site);
        let body = Quat::from_rotation_arc(Vec3::Z, n);
        let mut crash = Crash::new(origin, origin + 10. * n, body, -215. * n, &terrain);
        crash.advance(0.1, &terrain);
        assert!(crash.pieces[1..].iter().all(|p| p.detached));
        assert!(crash.pieces[0].scale.min_element() < 0.5);
        assert!(crash.pieces[0].velocity.length() < 100.);
    }

    #[test]
    fn rolling_gear_strike_starts_at_the_lower_main_wheel() {
        let terrain = Terrain::generate();
        let mut track = Track::default();
        track.gear = 1.;
        let body = orientation(0., 0.015, 0.055);
        assert!(track.update(0., 0., 210., 2.64, body, &terrain));
        let contact = track.contact.unwrap();
        assert!(contact.x > 1. && contact.z > 1.4);
        let mut crash = Crash::new(contact, track.pos, body, Vec3::NEG_Z * 210., &terrain);
        crash.inherit_rotation(body * Vec3::NEG_Z);
        let (left, right) = (&crash.pieces[11], &crash.pieces[12]);
        assert!(right.release < left.release);
        assert!(right.velocity.y < left.velocity.y);
    }

    #[test]
    fn tip_shears_before_root_contact_starts_water_impact() {
        let terrain = Terrain::generate();
        let mut track = Track::default();
        let mut view = Rig::default().view(Vec3::ZERO, 1.6, 1, 1.);
        let mut particles = Vec::new();
        for bank in [-1., 1.] {
            let body = orientation(0., 0., bank);
            assert!(!track.update(0., 0., 210., 5.8, body, &terrain));
            assert_eq!(track.wing_contact, [bank < 0., bank > 0.]);
            assert!(track.update(0., 0., 210., 2.2, body, &terrain));
            let contact = track.contact.unwrap();
            assert_eq!(contact.x.signum(), bank);
            let mut crash = Crash::new(contact, track.pos, body, Vec3::NEG_Z * 210., &terrain);
            assert!(crash.water());
            let mut data = [0.; UNIFORMS];
            crash.uniforms(&mut data);
            for matrix in data[8..].as_chunks::<16>().0 {
                let initial = Mat4::from_rotation_translation(body, track.pos - contact);
                assert!(initial.abs_diff_eq(Mat4::from_cols_array(matrix), 1e-5));
            }
            assert_eq!(crash.pieces[1].release > crash.pieces[2].release, bank > 0.);
            crash.advance(0.65, &terrain);
            crash.camera(&mut view, 1.6, &terrain);
            crash.particles(&view, Vec2::ZERO, &terrain, &mut particles);
            assert!(crash.visible_wreck() && view.eye.y > 0.);
            assert!(!particles.is_empty() && particles.len() <= MAX_PARTICLES);
            assert!(particles.windows(2).all(|p| p[0][11] >= p[1][11]));
            assert!(crash.pieces[1].rotation.dot(crash.pieces[2].rotation).abs() < 0.99);
            crash.advance(7., &terrain);
            crash.particles(&view, Vec2::ZERO, &terrain, &mut particles);
            assert!(particles.is_empty() && !crash.visible_wreck());
        }
    }

    #[test]
    fn vertical_terrain_impact_leaves_a_visible_wreck_and_moving_smoke() {
        let terrain = Terrain::generate();
        let mut track = Track::default();
        let body = orientation(0., -std::f32::consts::FRAC_PI_2, 0.);
        let height = terrain.sample(Vec2::new(-2010., -2350.));
        assert!(track.update(1., -2010., 2350.26, height + 9.9, body, &terrain));
        let contact = track.contact.unwrap();
        assert!(contact.abs_diff_eq(Vec3::new(-2010., height, -2350.), 0.001));
        let mut crash = Crash::new(contact, track.pos, body, Vec3::NEG_Y * 240., &terrain);
        let mut view = Rig::default().view(track.pos, 0.6, 0, 1.);
        let mut particles = Vec::new();
        crash.advance(7., &terrain);
        crash.camera(&mut view, 0.6, &terrain);
        assert!(view.eye.y > terrain.sample(view.eye.xz()));
        assert!(view.look.is_normalized() && view.up.is_normalized());
        assert!(!crash.water() && crash.visible_wreck());
        crash.particles(&view, Vec2::X, &terrain, &mut particles);
        assert!(!particles.is_empty());
        let before = particles.clone();
        crash.advance(0.1, &terrain);
        crash.particles(&view, Vec2::X, &terrain, &mut particles);
        assert_ne!(particles, before);
        assert!(particles.iter().flatten().all(|v| v.is_finite()));
    }
}

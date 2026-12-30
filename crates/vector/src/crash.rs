use crate::{
    carrier,
    sea::Sea,
    terrain::{FIELD_X, RUNWAY_END, Terrain},
    view::View,
    wake::Billboard,
};
use strata_engine::math::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};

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
const TRACK_POINTS: usize = 32;
pub const SCAR_UNIFORMS: usize = 4 + TRACK_POINTS * 4;

const STEP: f32 = 1. / 120.;
const FUSELAGE_BREAKUP: f32 = 0.68;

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
    fn float(&mut self, p: Vec3, size: Vec3, terrain: &Terrain, sea: &Sea, sector: Vec2) {
        let axes = strata_engine::math::Mat3::from_quat(self.rotation);
        let hull = size.with_z(5.85);
        let half = (axes.transpose() * Vec3::Y)
            .abs()
            .dot(hull * Vec3::new(0.5, 0.5, 0.25));
        let dimensions = 2. * hull;
        let mass = 8500.;
        let displaced = 1000. * (2. * size).element_product() / 16.;
        let radiation = 0.18 * (dimensions * 9.81).map(f32::sqrt);
        let mut force = Vec3::ZERO;
        let mut torque = Vec3::ZERO;
        let mut submerged = 0.;
        for i in 0..16 {
            let side = |bit| if i & bit == 0 { -0.5 } else { 0.5 };
            let arm = axes * (Vec3::new(side(1), side(2), (i / 4) as f32 * 0.5 - 0.75) * hull);
            let point = p + arm;
            let water = crate::water::surface(sea, point.xz(), terrain, sector);
            let share = ((water.level - point.y + half) / (2. * half)).clamp(0., 1.);
            if share == 0. {
                continue;
            }
            let wet = displaced * share;
            submerged += wet;
            let relative = axes.transpose() * (self.velocity + self.spin.cross(arm) - water.flow);
            let damping = Vec3::splat(0.55 * relative.length()) + radiation;
            let hold = -wet * relative * Vec3::new(0.45, 1.4, 0.375) * damping / dimensions;
            let push = axes * hold + water.normal() * (9.81 * wet);
            force += push;
            torque += arm.cross(push);
        }
        let heavy = mass + 0.4 * submerged;
        self.velocity += (force + Vec3::Y * (9.81 * (heavy - mass))) * (STEP / heavy);
        let inertia = Vec3::new(16., 24., 8.) * heavy;
        self.spin += axes * ((axes.transpose() * torque) / inertia) * STEP;
        self.spin *= 1. - 0.15 * STEP;
    }

    fn step(
        &mut self,
        origin: Vec3,
        size: Vec3,
        terrain: &Terrain,
        ditching: bool,
        sea: &Sea,
        sector: Vec2,
    ) {
        let p = origin + self.position;
        if !ditching && p.y < -size.length() - 16. {
            return;
        }
        self.velocity.y -= 9.81 * STEP;
        let drag = if self.detached { 0.006 } else { 0.00012 };
        self.velocity /= 1. + drag * self.velocity.length() * STEP;
        self.position += self.velocity * STEP;
        self.rotation = (Quat::from_scaled_axis(self.spin * STEP) * self.rotation).normalize();
        let p = origin + self.position;
        let ground = terrain.surface_in(p.xz(), sector);
        let size = size * self.scale;
        if p.y > ground.max(16.) + size.length() {
            return;
        }
        if ground == 0. && ditching {
            self.float(p, size, terrain, sea, sector);
            return;
        }
        if let Some(water) = crate::water::above(sea, p.xz(), terrain, sector, ground) {
            let n = water.normal().normalize();
            let support = (self.rotation.inverse() * n * size).length();
            let immersion = (0.5 + (water.level - p.y) * n.y / (2. * support)).clamp(0., 1.);
            let relative = self.velocity - water.flow;
            let drag = immersion * 0.16 * relative.length() * STEP;
            self.velocity -= relative * (drag / (1. + drag));
            self.spin /= 1. + 3. * drag;
            self.velocity.y -= 7. * immersion * STEP;
            if ground == 0. {
                return;
            }
        }
        let n = normal(terrain, p.xz());
        let local = self.rotation.inverse() * n;
        let support = (local * size).length();
        let penetration = support - (p.y - ground) * n.y;
        if penetration <= 0. {
            return;
        }
        let arm = self.rotation * (-local * size * size / support);
        let contact = self.velocity + self.spin.cross(arm);
        let approach = (-contact.dot(n)).max(0.);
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
    water: bool,
    sea: Sea,
    sector: Vec2,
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
    #[cfg(test)]
    pub fn new(
        origin: Vec3,
        position: Vec3,
        body: Quat,
        velocity: Vec3,
        terrain: &Terrain,
    ) -> Self {
        Self::on_surface(
            origin,
            position,
            body,
            velocity,
            terrain,
            Sea::default(),
            Vec2::ZERO,
        )
    }

    pub fn on_surface(
        origin: Vec3,
        position: Vec3,
        body: Quat,
        velocity: Vec3,
        terrain: &Terrain,
        sea: Sea,
        sector: Vec2,
    ) -> Self {
        let horizontal = Vec3::new(velocity.x, 0., velocity.z);
        let forward = horizontal.try_normalize().unwrap_or(Vec3::NEG_Z);
        let side = forward.cross(Vec3::Y);
        let center = position - origin;
        let speed = velocity.length();
        let strength = (speed / 210.).clamp(0.18, 1.8).sqrt();
        let ground = terrain.surface_in(origin.xz(), sector);
        let surface = crate::water::above(&sea, origin.xz(), terrain, sector, ground);
        let water = surface.is_some();
        let (n, relative) = if let Some(sample) = surface {
            (sample.normal().normalize(), velocity - sample.flow)
        } else {
            (normal(terrain, origin.xz()), velocity)
        };
        let approach = (-relative.dot(n)).max(0.);
        let incidence = approach / speed.max(1.);
        let skid = relative.reject_from_normalized(n);
        let loading = approach.hypot(0.145 * skid.length());
        let damage = ((loading - 12.) / 22.).clamp(0., 1.);
        let torque = -center.cross(n * approach - 0.18 * skid) / 105.;
        let pieces = std::array::from_fn(|i| {
            let pivot = body * SECTIONS[i].0;
            let position = center + pivot;
            let limit = match i {
                1..=6 => 0.12,
                9..=12 => 0.38,
                _ => FUSELAGE_BREAKUP,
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
            water,
            sea,
            sector,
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

    pub fn fatal(&self) -> bool {
        self.damage >= FUSELAGE_BREAKUP
    }

    pub fn water(&self) -> bool {
        self.water
    }

    fn fire(&self) -> f32 {
        if self.water() {
            return 0.;
        }
        ((self.damage - 0.19) / 0.36).clamp(0., 1.).sqrt()
    }

    fn ignition(&self) -> f32 {
        0.08 + 0.11 * (1. - self.incidence)
    }

    pub fn water_contact(&self, time: f32) -> (Vec2, f32) {
        let index = self
            .trail
            .partition_point(|s| s.born < time)
            .saturating_sub(1);
        let strike = &self.trail[index];
        let point = self.origin + strike.point;
        let speed = if self.water() { strike.speed } else { 0. };
        (point.xz(), speed)
    }

    pub fn contacts(&self) -> impl ExactSizeIterator<Item = (Vec3, Vec3)> + '_ {
        self.trail
            .iter()
            .map(|hit| (self.origin + hit.point, self.forward * hit.speed))
    }

    pub fn inherit_rotation(&mut self, angular: Vec3) {
        for piece in &mut self.pieces {
            piece.spin += angular;
            piece.velocity += angular.cross(piece.position - self.center);
        }
    }

    fn surface(&self, terrain: &Terrain, offset: Vec3) -> f32 {
        crate::water::height(&self.sea, (self.origin + offset).xz(), terrain, self.sector)
            - self.origin.y
    }

    pub fn advance(&mut self, dt: f32, terrain: &Terrain) -> f32 {
        let ticks = |t: f32| (t.min(18.) / STEP).round() as u32;
        let water = self.water();
        for tick in ticks(self.age)..ticks(self.age + dt) {
            let time = tick as f32 * STEP;
            let ditching = self.damage < 0.12;
            let incoming = self.pieces[0].velocity;
            self.sea.time += STEP;
            self.pieces[0].step(
                self.origin,
                SECTIONS[0].1,
                terrain,
                ditching,
                &self.sea,
                self.sector,
            );
            let hull = self.pieces[0];
            let shock = (incoming - hull.velocity).length();
            for (piece, (pivot, size)) in self.pieces.iter_mut().zip(SECTIONS).skip(1) {
                if !piece.detached {
                    let offset = hull.rotation * pivot;
                    let breaking = piece.release.is_finite();
                    if time >= piece.release || (breaking && shock > 8.) {
                        piece.detached = true;
                        let axis = offset.normalize().cross(piece.velocity);
                        piece.spin += axis * (0.04 * self.damage);
                        if !water {
                            let kick = (piece.velocity.length() * 0.12 + shock * 0.28).min(32.);
                            piece.velocity += (offset.normalize() + 0.42 * self.normal)
                                * kick
                                * self.damage.sqrt();
                            piece.spin += offset.cross(self.normal) * (0.15 * kick);
                        }
                    } else {
                        piece.position = hull.position + offset;
                        piece.rotation = hull.rotation;
                        piece.velocity = hull.velocity + hull.spin.cross(offset);
                        piece.spin = hull.spin;
                        continue;
                    }
                }
                piece.step(self.origin, size, terrain, false, &self.sea, self.sector);
            }
            if !water {
                let last = self.trail.last().unwrap().point;
                if (hull.position - last).dot(self.forward) >= 2.5
                    && self.trail.len() < 1 + 3 * (TRACK_POINTS - 1)
                {
                    let mut point = hull.position;
                    point.y = self.surface(terrain, point);
                    let support = (hull.rotation.inverse() * self.normal * SECTIONS[0].1).length();
                    if point.y + self.origin.y > 0. && hull.position.y - point.y <= support + 0.25 {
                        self.trail.push(Strike {
                            point,
                            born: time,
                            speed: hull.velocity.length(),
                        });
                    }
                }
            } else if time < 4. && self.trail.len() < 96 {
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
        let scale = (1.25 / aspect).max(1.).sqrt();
        let follow = if self.water() {
            0.8 - 0.23 * pan
        } else {
            1. - 0.5 * pan / (1. + width / 22.)
        };
        let mut focus = self.center.lerp(path, follow);
        let floor = self.surface(terrain, focus);
        let initial = self.center.y.max(floor + 2.);
        focus.y = initial + (floor + 2.4 + 3. * self.strength - initial) * travel;
        let mut offset = if self.water() {
            (self.side * (8. + 43. * pan) - self.forward * (33. - 16. * pan)
                + Vec3::Y * (8. + 12. * pan))
                * (1. + 0.009 * width)
        } else {
            let spread = drag(0.8, t);
            let angle = 0.74 + 1.28 * spread + 0.24 * drag(0.18, t);
            (self.side * angle.sin() - self.forward * angle.cos())
                * (30. + 15. * spread + 14. * self.damage)
                + Vec3::Y * (6. + 12. * spread)
        } * scale;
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
        view.tan = if self.water() {
            0.51
        } else {
            0.39 + 0.06 * self.damage
        };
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

    pub fn scar_uniforms(&self, data: &mut [f32]) {
        if self.water() {
            return;
        }
        let end = self.trail.len() - 1;
        let count = end.div_ceil(3) + 1;
        data[..4].copy_from_slice(&[self.forward.x, self.forward.z, count as f32, self.fire()]);
        for (i, slot) in data[4..]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .take(count)
            .enumerate()
        {
            let hit = &self.trail[(i * 3).min(end)];
            slot.copy_from_slice(&hit.point.extend(hit.born).to_array());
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
            if age < 0. || (water && age > 3.) {
                continue;
            }
            let speed = strike.speed.min(300.);
            let mut random = sequence(391 + (strike.born * 1000.) as u32);
            if water {
                if self.damage < 0.12 {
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
                if p.y <= strike.point.y {
                    continue;
                }
                let seed = random();
                let length = 0.045 + 0.11 * random().powi(2);
                let angle = std::f32::consts::TAU * seed + age * (5. + 16. * random());
                let axis = Vec3::new(angle.cos(), angle.sin(), random() - 0.5) * length;
                emit(
                    p,
                    length * 0.35,
                    axis,
                    ((p.y - strike.point.y) * 4.).min(1.),
                    seed,
                    age,
                    2.,
                );
                continue;
            }
            let world = self.origin + strike.point;
            let hard = carrier::height(world.xz()).is_some()
                || ((world.x - FIELD_X).abs() < 43. && world.z.abs() < RUNWAY_END + 76.);
            for side in [-1., 1.] {
                let spread = self.side * side;
                let k = random();
                if !hard && strike.speed > 8. {
                    let lift = (age * 12.).min(1.) * (speed / 50.).min(1.);
                    let width = 1.45 + self.damage * 1.4 + k;
                    let mut root = strike.point + spread * width;
                    root.y = self.surface(terrain, root);
                    let mut end = root + tangent * (1.4 + k * 3.8) + spread * (0.5 - k);
                    end.y = self.surface(terrain, end);
                    let height = lift * (0.18 + 0.56 * k) * (0.54 + self.damage);
                    if self.origin.y + root.y.min(end.y) > 0. && height > 0.01 {
                        for face in [-1., 1.] {
                            emit(root, height, end, 1., k, face, 20.);
                        }
                    }
                }
                if age < 3. {
                    let travel = drag(2.1, age) / 2.1;
                    let v = spread * (0.06 + 0.13 * k)
                        + self.normal * (0.024 + 0.074 * k)
                        + tangent * 0.17;
                    let center = strike.point + v * speed * travel + wind * (age - travel) * 0.45;
                    let radius = scale * (1.1 + 3.6 * age + k);
                    let alpha = (1. - age / 3.).powi(2) * (speed / 60.).min(1.);
                    emit(
                        center,
                        radius,
                        tangent * radius,
                        alpha * if hard { 0.19 } else { 0.86 },
                        k,
                        age,
                        4.,
                    );
                }
                for j in 0..7 {
                    let seed = random();
                    let r = random();
                    let v = spread * (0.06 + r * 0.15)
                        + self.normal * (0.018 + seed * 0.07)
                        + tangent * (0.13 + 0.35 * random());
                    let velocity = v * speed;
                    if j < 4 {
                        if age < 0.46 {
                            let p = strike.point + velocity * drag(3., age) / 3.
                                - Vec3::Y * (4.9 * age * age);
                            emit(
                                p,
                                0.014 + 0.027 * r,
                                velocity * 0.019,
                                (1. - age / 0.46) * (speed / 48.).min(1.),
                                seed,
                                age,
                                1.,
                            );
                        }
                    } else {
                        let flight = age.min(1.4);
                        let size = (0.055 + r * 0.27) * scale;
                        let mut p = strike.point + velocity * (drag(3.8, flight) / 3.8)
                            - Vec3::Y * (4.9 * flight * flight);
                        let ground = self.surface(terrain, p);
                        if self.origin.y + ground <= 0. {
                            continue;
                        }
                        p.y = p.y.max(ground + 0.35 * size);
                        let spin = flight.min(0.24 + 0.52 * seed);
                        let axis = (spread + tangent * seed + Vec3::Y * 0.48) * size;
                        let kind = if hard || j == 6 { 2. } else { 19. };
                        emit(p, size, axis, 1., seed, spin, kind);
                    }
                }
            }
        }

        if !water && t < 4. {
            let mut random = sequence(7193);
            for i in 0..310 {
                let chip = i % 4 == 0;
                let a = i as f32 * 2.39996;
                let radial = self.side * a.cos() + self.forward * a.sin();
                let r = random();
                let speed = random();
                let noise = random();
                let delay = 0.095 * random().powi(2);
                let age = t - delay;
                if age < 0. || (chip && self.damage < 0.12) {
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
                if chip {
                    let angle = a + age * 8.;
                    emit(
                        p,
                        0.035 + 0.17 * r,
                        Vec3::new(angle.cos(), angle.sin(), 0.) * 0.28,
                        1. - age / 3.,
                        noise,
                        age,
                        2.,
                    );
                } else {
                    let fade = 1. - age / (0.18 + 0.45 * noise);
                    emit(
                        p,
                        0.018 + 0.037 * noise,
                        tangent * 0.031,
                        fade,
                        noise,
                        age,
                        1.,
                    );
                }
            }
        }
        if self.fire() > 0. && t > self.ignition() {
            self.combustion(terrain, wind, emit);
        }
        output.sort_unstable_by(|a, b| b[11].total_cmp(&a[11]));
    }

    fn combustion(
        &self,
        terrain: &Terrain,
        wind: Vec3,
        mut emit: impl FnMut(Vec3, f32, Vec3, f32, f32, f32, f32),
    ) {
        let t = self.age - self.ignition();
        let fire = self.fire();
        let hull = self.pieces[0].position;
        let mut random = sequence(517);
        for i in 0..12 {
            let k = random();
            let seed = random();
            let age = t - i as f32 * 0.028;
            if !(0. ..2.8).contains(&age) {
                continue;
            }
            let lift = drag(5., age);
            let width = (6. + 10. * k) * fire;
            let lateral = self.side * (seed - 0.5) * width;
            let rush = self.forward * (1. - self.incidence) * self.trail[0].speed;
            let p = lateral * lift
                + rush * (0.09 + i as f32 * 0.017 + 0.18 * lift)
                + Vec3::Y * (width * 0.34 + age * (3. + seed * 4.))
                + wind * age * 0.46;
            let frame = age * (9. + seed * 4.);
            let radius = width * (0.32 + 0.78 * lift + 0.14 * age);
            let fade = (age * 20.).min(1.) * ((24. - frame) / 9.).clamp(0., 1.);
            emit(
                p,
                radius,
                lateral * 0.32 + Vec3::Y,
                fade,
                seed,
                frame,
                if i % 3 == 0 { 11. } else { 10. },
            );
        }
        for (i, hit) in self.trail.iter().enumerate() {
            let k = random();
            let seed = random();
            let age = t - hit.born - seed * seed * 0.6;
            let life = 2.1 + seed * 8.;
            if age <= 0. || age > life || (i > 0 && k < 0.8) {
                continue;
            }
            let mut patch = sequence(8741 + (seed * 65536.) as u32);
            let mut root = hit.point + self.side * ((seed - 0.5) * 6.5);
            root.y = self.surface(terrain, root);
            if self.origin.y + root.y <= 0. {
                continue;
            }
            let burn = (age * 3.).min(1.) * ((life - age) * 0.7).min(1.);
            let height = (1.1 + 3.4 * seed) * fire * burn;
            let lean = wind * 0.058 + Vec3::Y;
            for _ in 0..7 {
                let phase = patch();
                let mut base =
                    root + self.forward * (patch() - 0.5) * 6.2 + self.side * (patch() - 0.5) * 3.7;
                base.y = self.surface(terrain, base);
                if self.origin.y + base.y <= 0. {
                    continue;
                }
                let size = height
                    * (0.33 + 0.87 * patch())
                    * (0.86 + 0.14 * (age * 7. + phase * 19.).sin());
                let frame = phase * 64. + age * (20. + 13. * patch());
                emit(
                    base + lean * size * 0.54,
                    size * 1.19,
                    lean * size * 0.57,
                    burn,
                    phase,
                    frame,
                    12.,
                );
            }
            let rise = (age * 1.4).min(1.);
            emit(
                root + lean * height * 1.92 * rise,
                height * 2.4,
                lean * height * 2.9 * rise,
                burn * 0.95,
                seed,
                seed * 64. + age * 13.,
                13.,
            );
        }
        if self.origin.y + hull.y <= 0. {
            return;
        }
        let mut random = sequence(4207);
        let burn = (t * 4.).min(1.) * ((20. - t) / 7.).clamp(0., 1.);
        for i in 0..11 {
            let seed = random();
            let k = random();
            let angle = i as f32 * 2.4;
            let root =
                hull + self.side * (angle.cos() * 2.8) + self.forward * (angle.sin() * 3.3 - 1.6);
            let height = (2.3 + 4.1 * k) * fire * burn;
            let lean =
                Vec3::Y + wind * 0.031 - self.forward * (self.pieces[0].velocity.length() * 0.018);
            emit(
                root + lean * height * 0.67,
                height * 0.74,
                lean * height,
                burn,
                seed,
                seed * 64. + t * (23. + k * 9.),
                12.,
            );
        }
        for i in 0..84 {
            let age = (t + i as f32 * 0.1) % 8.4;
            let seed = random();
            let wobble = Vec3::new(random() - 0.5, random(), random() - 0.5);
            let born = t - age;
            if !(0. ..20.).contains(&born) {
                continue;
            }
            let source = self
                .trail
                .iter()
                .find(|s| s.born >= born + self.ignition())
                .map_or(hull, |s| s.point);
            let p = source
                + wobble * (2. + age * 2.2)
                + Vec3::Y * (2.2 + age * 6.8)
                + wind * (age * drag(0.7, age) * 0.78);
            let radius = (3.2 + age * 2.35) * (0.78 + seed * 0.58) * (0.53 + fire * 0.6);
            let opacity =
                (1. - age / 8.4).sqrt() * ((20. - born) / 6.).min(1.) * (age * 2.).min(1.);
            emit(p, radius, Vec3::Y * 1.7, opacity, seed, age, 16.);
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::chunks_exact_to_as_chunks,
    reason = "Keep the pre-extraction track regression fixtures unchanged"
)]
mod tests {
    use super::*;
    use crate::{
        view::{Pose, Rig},
        wake::MAX_PARTICLES,
        world::{Track, orientation},
    };

    #[test]
    fn fatal_impacts_follow_fuselage_breakup_not_airspeed_alone() {
        let terrain = Terrain::generate();
        let impact =
            |velocity| Crash::new(Vec3::ZERO, Vec3::Y * 2., Quat::IDENTITY, velocity, &terrain);
        assert!(!impact(Vec3::new(0., -1., -60.)).fatal());
        assert!(!impact(Vec3::new(0., -8., -90.)).fatal());
        assert!(impact(Vec3::new(0., -30., -60.)).fatal());
        assert!(impact(Vec3::new(0., -1., -210.)).fatal());

        let site = Vec2::new(-2010., -2350.);
        let origin = Vec3::new(site.x, terrain.surface(site), site.y);
        let n = normal(&terrain, site);
        assert!(Crash::new(origin, origin + 2. * n, Quat::IDENTITY, -90. * n, &terrain).fatal());
    }

    #[test]
    fn ground_scars_outlast_the_flash_and_fire_only_follows_a_rupture() {
        let terrain = Terrain::generate();
        let origin = Vec3::new(FIELD_X, crate::terrain::FIELD_HEIGHT, RUNWAY_END);
        let impact = |sink: f32| {
            Crash::new(
                origin,
                origin + Vec3::Y * 2.,
                Quat::IDENTITY,
                Vec3::new(0., -sink, -92.),
                &terrain,
            )
        };
        let mut gentle = impact(7.);
        gentle.advance(3., &terrain);
        let mut scar = [0.; SCAR_UNIFORMS];
        gentle.scar_uniforms(&mut scar);
        assert!(scar[2] > 2. && scar[3] == 0.);
        let mut slide = impact(15.);
        assert!(!slide.fatal() && slide.fire() > 0.);
        let mut view = Rig::default().view(origin, 1.6, 0, 1.);
        let mut points = Vec::new();
        for (dt, flash, flames) in [
            (0.06, false, false),
            (0.26, true, true),
            (4., false, true),
            (26., false, false),
        ] {
            slide.advance(dt, &terrain);
            slide.camera(&mut view, 1.6, &terrain);
            slide.particles(&view, Vec2::X * 5., &terrain, &mut points);
            assert_eq!(points.iter().any(|p| matches!(p[10], 10. | 11.)), flash);
            assert_eq!(points.iter().any(|p| p[10] == 12.), flames);
            assert!(points.len() < MAX_PARTICLES && points.iter().flatten().all(|v| v.is_finite()));
        }
        slide.scar_uniforms(&mut scar);
        let count = scar[2] as usize;
        assert!((3..=TRACK_POINTS).contains(&count));
        let tracks = &scar[4..4 + count * 4];
        assert!(tracks.chunks_exact(4).all(|p| p[1].abs() < 0.01));
        assert!(tracks.chunks_exact(4).last().unwrap()[2] < -35.);
        let mut sea = Crash::new(
            Vec3::ZERO,
            Vec3::Y * 2.,
            Quat::IDENTITY,
            Vec3::NEG_Y * 120.,
            &terrain,
        );
        sea.advance(1., &terrain);
        assert_eq!(sea.fire(), 0.);
        let mut water = [0.; SCAR_UNIFORMS];
        sea.scar_uniforms(&mut water);
        assert_eq!(water, [0.; SCAR_UNIFORMS]);
    }

    #[test]
    fn swell_moves_an_intact_hull_and_preserves_water_classification() {
        let terrain = Terrain::generate();
        let sea = Sea::new(0., Vec2::Y * 10.);
        let origin = Vec3::Y * sea.at(Vec2::ZERO, &terrain, Vec2::ZERO).level;
        assert!(origin.y.abs() > 0.01);
        let mut crash = Crash::on_surface(
            origin,
            origin + Vec3::Y * 2.,
            Quat::IDENTITY,
            Vec3::NEG_Y,
            &terrain,
            sea,
            Vec2::ZERO,
        );
        assert!(crash.water() && !crash.fatal());
        assert!(crash.water_contact(0.).1 > 0.);
        let mut low = f32::MAX;
        let mut high = f32::MIN;
        for _ in 0..120 {
            crash.advance(0.1, &terrain);
            let hull = crash.pieces[0];
            assert!(hull.rotation.is_finite() && hull.velocity.is_finite());
            if crash.age > 4. {
                let height = hull.position.y + origin.y;
                low = low.min(height);
                high = high.max(height);
            }
        }
        assert!(low > -4. && high < 4. && high - low > 0.5);
    }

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

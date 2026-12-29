use super::{BANDITS, Kind, Missile, STATIONS, Strike, TAIL, TRAIL_LIFE, Weapons, gun::Aircraft};
use crate::{
    view::{Pose, View},
    wake::Billboard,
    world::orientation,
};
use strata_engine::math::{Mat4, Vec2, Vec3};

pub const MAX_EFFECTS: usize = (STATIONS + 1) * 704 + BANDITS * 384 + 1024 + 48 * 26;
pub const UNIFORMS: usize = STATIONS * 21;
pub const STAGED: usize = 4;
const TRACERS: usize = 12;
pub const STAGED_EFFECTS: usize = (STAGED + 1) * (TRACERS + 1) + STAGED * 2;

fn radial(angle: f32) -> Vec3 {
    let (x, z) = angle.sin_cos();
    Vec3::new(x, 0., z)
}

pub(super) fn burning(t: f32) -> f32 {
    ((t - 0.22) * 2.).clamp(0., 1.) * ((11. - t) / 4.).clamp(0., 1.)
}

struct Effects<'a> {
    view: &'a View,
    origin: Vec3,
    wind: Vec3,
    output: &'a mut Vec<Billboard>,
}

impl Effects<'_> {
    fn emit(&mut self, p: Vec3, radius: f32, axis: Vec3, alpha: f32, [seed, age, kind]: [f32; 3]) {
        let depth = (p - self.origin - self.view.eye).dot(self.view.look);
        if depth <= 0.1 || alpha < 0.001 {
            return;
        }
        let offset = p - self.origin - self.view.position;
        self.output.push([
            offset.x, offset.y, offset.z, radius, axis.x, axis.y, axis.z, alpha, seed, age, kind,
            depth,
        ]);
    }

    fn exhaust(&mut self, shot: &Missile, p: Vec3) {
        let aft = shot.rotation * Vec3::Z;
        let nozzle = p + aft * TAIL;
        let power = shot.power();
        if power > 0. {
            let distance = (nozzle - self.origin - self.view.eye).length();
            let flare = (distance * 0.0056).clamp(0.38, 5.);
            self.emit(
                nozzle + aft * 0.25,
                flare,
                aft * 0.29,
                power.sqrt() * (0.08 + 0.63 * (distance / 80.).min(1.)),
                [0., shot.age, 9.],
            );
        }
        let mut previous = (power > 0.).then_some(nozzle + aft * (1.9 + 2.35 * power));
        for puff in shot.trail.iter().rev() {
            let age = shot.age - puff.time;
            let seed = (puff.time * 37.13).fract();
            let swirl = Vec3::new((puff.time * 13.).cos(), 0.7 + seed, (puff.time * 15.).sin());
            let center = puff.position + (self.wind + swirl) * age;
            if let Some(end) = previous {
                let mid = (center + end) * 0.5;
                let distance = (mid - self.origin - self.view.eye).length();
                let axis = (end - center) * 0.84;
                let width = 0.42 + age.sqrt() * (1.2 + seed) + age * 2.15;
                let fade = ((distance - 4.) / 27.).clamp(0., 1.);
                let clear = shot.impact.map_or(1., |(_, t)| {
                    (1. - t * 2.2 + center.distance(shot.position) * 0.009).clamp(0., 1.)
                });
                let opacity = 0.63 * fade * clear * (1. - age / TRAIL_LIFE).powi(2);
                self.emit(mid, width, axis, opacity, [seed, age, 7.]);
                if age > 0.06 {
                    self.emit(
                        mid + (swirl - Vec3::Y) * width * 0.62,
                        width * 0.81,
                        axis * 0.82,
                        opacity * 0.53,
                        [1. - seed, age, 7.],
                    );
                }
            }
            previous = Some(center);
        }
    }

    fn muzzle(&mut self, jet: Aircraft, flash: f32) {
        if flash > 0. {
            let p = jet.muzzle() + jet.nose() * 1.2;
            let phase = (flash * 270.).sin().abs();
            self.emit(
                p,
                0.85 + phase,
                jet.nose() * 1.5,
                0.48 + phase * 0.5,
                [0., 0., 9.],
            );
        }
    }

    fn nozzle_glow(&mut self, position: Vec3, jet: Aircraft) {
        for x in [-1.04, 1.04] {
            let nozzle = position + jet.pose.body * Vec3::new(x, 0., 7.1);
            self.emit(nozzle, 0.42, -jet.nose() * 0.12, 0.12, [0., 0., 9.]);
        }
    }

    fn burst(&mut self, jet: Aircraft, time: f32) {
        let mut gun = super::gun::Gun::default();
        gun.spool = 1.;
        self.muzzle(jet, 0.038 - time % 0.01);
        for i in 0..TRACERS {
            gun.fired = (time * 100.).floor() as u32 + (TRACERS - i) as u32;
            let Some(mut round) = gun.step(0.01, true, jet, true) else {
                break;
            };
            let age = (time % 0.01) + 0.006 + i as f32 * 0.01;
            round.step(age, self.wind);
            let axis = round.velocity * 0.0036;
            let range = round.position.distance(self.view.eye);
            let width = (range * 0.0015).clamp(0.064, 0.65);
            self.emit(round.position, width, axis, 0.96, [0., age, 1.]);
        }
    }

    fn combat(&mut self, weapons: &Weapons, fraction: f32) {
        let combat = &weapons.combat;
        let mut player = combat.player;
        player.position = self.view.position + self.origin;
        player.pose.body = self.view.body;
        self.muzzle(player, combat.gun.flash);
        for battery in &combat.fleet.batteries {
            if let Some(mount) = battery.mount {
                self.muzzle(mount, battery.gun.flash);
            }
        }
        for (i, bot) in combat.fighters.iter().enumerate() {
            if let Some((kind, age)) = bot.impact {
                self.blast(bot.jet.position, kind, age, 1.1 + i as f32);
                continue;
            }
            self.muzzle(bot.jet, bot.gun.flash);
            let position = bot.previous.position.lerp(bot.jet.position, fraction);
            if bot.health < 35. {
                let air = bot.jet.pose.velocity - self.wind;
                let aft = -air.normalize_or(bot.jet.nose());
                let root = position + bot.jet.pose.body * bot.fire_origin();
                let severity = 1. - bot.health / 35.;
                for j in 0..6 {
                    let seed = (j as f32 * 0.618 + i as f32 * 0.37).fract();
                    let u = (combat.time * (4.8 + seed) + j as f32 / 6.).fract();
                    let drift = Vec3::new((seed * 17.).sin(), 0.65 + seed, (seed * 13.).cos());
                    let travel = u * (4. + 7. * severity);
                    self.emit(
                        root + aft * travel + drift * u * u,
                        (0.54 + u * 0.84) * (0.78 + 0.38 * severity),
                        aft * (1.55 + u * 1.2),
                        (1. - u * u) * 0.49,
                        [seed, 0.12 + u * 0.65, 3.],
                    );
                }
            }
        }
        for round in combat.rounds.iter().filter(|r| r.tracer) {
            let axis = round.velocity * 0.009;
            let p = round.position - axis * (1. - fraction) - axis * 0.56;
            let range = p.distance(self.origin + self.view.eye);
            let width = (range * 0.0016).clamp(0.082, 1.9);
            self.emit(p, width, axis, 0.96, [0., round.age, 1.]);
        }
        for plume in &combat.plumes {
            let age = plume.age;
            let u = age / plume.lifetime();
            let phase = plume.seed * std::f32::consts::TAU;
            let (width, rise, kind) = if plume.mist {
                (0.16 + age * 1.65, 0.1, 17.)
            } else {
                (0.85 + age * 3.5, 2.1, 16.)
            };
            let eddy = Vec3::new(phase.cos(), (phase + age).sin(), phase.sin())
                * width
                * if plume.mist { 0.32 } else { 0.22 * age.min(1.) };
            let p = plume.position + self.wind * age + Vec3::Y * rise * age * age + eddy;
            let distance = p.distance(self.origin + self.view.eye);
            let fade = (1. - u).powi(2) * (distance / (width * 3.)).min(1.);
            self.emit(
                p,
                width,
                plume.axis * if plume.mist { 1.6 } else { 2.7 },
                plume.opacity * fade * if plume.mist { 1. } else { 0.67 },
                [plume.seed, age, kind],
            );
        }
        for trace in &combat.traces {
            let age = trace.age;
            let seed = (trace.position.x * 3.1).fract().abs();
            let mut p = trace.position;
            let (width, axis, alpha) = match trace.kind {
                9. => (0.48, Vec3::ZERO, (1. - age * 24.).max(0.)),
                _ => {
                    p.y += 0.45 + age * 16.;
                    (0.9 + age * 6., Vec3::Y * (0.7 + age * 16.), 1. - age / 0.26)
                }
            };
            self.emit(p, width, axis, alpha, [seed, age, trace.kind]);
        }
    }

    fn decoys(&mut self, weapons: &Weapons, fraction: f32) {
        let fighters = weapons
            .combat
            .fighters
            .iter()
            .filter_map(|bot| bot.countermeasures.as_ref())
            .flat_map(|kit| &kit.decoys);
        for decoy in weapons.countermeasures.decoys.iter().chain(fighters) {
            let t = decoy.age;
            let life = decoy.kind.lifetime();
            let seed = (decoy.id as f32 * 0.618).fract();
            let p = decoy.position - decoy.velocity * ((1. - fraction) / 120.);
            let distance = p.distance(self.origin + self.view.eye);
            let fade = (1. - t / life).clamp(0., 1.);
            match decoy.kind {
                Kind::Flare => {
                    let burn = (t * 12.).min(1.) * (fade * 4.).min(1.);
                    let flicker = 1. + 0.18 * (t * 71. + seed * 9.).sin();
                    let glow = (distance * 0.011).clamp(1.1, 9.) * flicker;
                    self.emit(p, glow, Vec3::ZERO, burn, [0., 0., 9.]);
                    self.emit(p, glow * 0.4, Vec3::ZERO, burn, [0., 0., 9.]);
                    // Drag is steep, so sample the smoke back along the path.
                    for j in 1..=16 {
                        let lag = j as f32 * 0.045;
                        if lag > t {
                            break;
                        }
                        let speed = (decoy.velocity - self.wind).length();
                        let back = decoy.velocity * (lag * (1. + 0.0022 * speed * lag));
                        let q = p - back + Vec3::Y * (1.2 * lag);
                        self.emit(
                            q,
                            0.5 + lag * 2.6,
                            decoy.velocity * 0.03,
                            0.5 * burn * (1. - j as f32 / 17.),
                            [(seed + lag).fract(), lag, 7.],
                        );
                    }
                }
                Kind::Chaff => {
                    let spread = 1.5 + 13. * (1. - (-2.6 * t).exp());
                    self.emit(p, spread, Vec3::ZERO, 0.42 * fade, [seed, t, 17.]);
                    for j in 0..24 {
                        let a = seed * 50. + j as f32 * 2.399963;
                        let k = (a * 0.737).fract();
                        let offset = Vec3::new(a.cos(), 1.6 * k - 0.8, a.sin()) * (spread * k);
                        // Strips flash as they tumble through the sunlight.
                        let glint = (t * (9. + 11. * k) + a).sin().max(0.).powi(2);
                        let size = (distance * 0.0011).clamp(0.2, 1.6);
                        self.emit(p + offset, size, Vec3::ZERO, glint * fade, [k, t, 6.]);
                    }
                }
            }
        }
    }

    fn blast(&mut self, center: Vec3, kind: Strike, t: f32, phase: f32) {
        let water = kind == Strike::Water;
        if t < 0.28 {
            self.emit(
                center + Vec3::Y * 4.,
                22. + 115. * t,
                Vec3::Y,
                (1. - t / 0.28).powi(2),
                [0., t, 9.],
            );
        }
        let airborne = matches!(kind, Strike::Air | Strike::Player | Strike::Fighter(_));
        if t < 0.65 && !airborne {
            let radius = 8. + 67. * (1. - (-3.8 * t).exp());
            self.emit(
                center + Vec3::Y * 0.75,
                radius,
                Vec3::ZERO,
                0.58 * (1. - t / 0.65).powi(2),
                [phase, t, 8.],
            );
        }
        if t < 1.6 && !airborne {
            for i in 0..24 {
                let a = phase + 2.399963 * i as f32;
                let seed = (a * 0.921).fract();
                let d = radial(a);
                let spread = (20. + 17. * seed) * (1. - (-6. * t).exp());
                let p =
                    center + d * spread + Vec3::Y * (1. + 3. * t * seed) + self.wind * (0.24 * t);
                let alpha = (t * 15.).min(1.) * (1. - t / 1.6).powi(2);
                self.emit(
                    p,
                    6. + t * 5.,
                    d * (9. + seed * 5.),
                    alpha * 0.24,
                    [seed, t, if kind == Strike::Land { 4. } else { 15. }],
                );
            }
        }
        if t < 3. {
            for i in 0..10 {
                let a = phase + 2.399963 * i as f32;
                let seed = (a * 0.737).fract();
                let k = (a * 3.291).fract();
                let age = t - if i == 0 { 0. } else { 0.035 + k * k * 0.31 };
                if age < 0. {
                    continue;
                }
                let rise = 1. - (-5. * age).exp();
                let width = if i == 0 { 29. } else { 10. + seed * 10. };
                let radius = width * (0.53 + 0.47 * rise + 0.12 * age);
                let offset = if i == 0 {
                    Vec3::ZERO
                } else {
                    radial(a) * (7. + 12. * k)
                };
                let velocity = self.wind * (0.36 + 0.24 * rise) + Vec3::Y * (7. + 4. * k);
                let p = center
                    + offset * rise
                    + velocity * age
                    + Vec3::Y * (radius * 0.47 + 6. * rise * seed);
                let frame = age * (8.7 + 3.1 * seed) + 1.9 * rise;
                let fade =
                    (age * 18. + f32::from(i == 0)).min(1.) * ((24. - frame) / 10.).clamp(0., 1.);
                let code = if water && i > 1 {
                    7.
                } else if i % 3 == 1 {
                    11.
                } else {
                    10.
                };
                self.emit(
                    p,
                    radius,
                    Vec3::Y * (radius * 0.25) + offset * 0.28,
                    fade,
                    [seed, if code == 7. { age } else { frame }, code],
                );
            }
            self.fragments(center, t, phase, water);
        }
        if matches!(kind, Strike::Ship(_) | Strike::Land) && burning(t) > 0. {
            self.embers(center, t, phase);
        }
    }

    fn fragments(&mut self, center: Vec3, t: f32, phase: f32, water: bool) {
        for i in 0..168 {
            let a = phase + i as f32 * 2.399963;
            let seed = (a * 0.737).fract();
            let k = (a * 3.291).fract();
            let age = t - k * 0.08;
            let chip = i < 24 && !water;
            let life = if chip || water { 2.8 } else { 0.48 + k * 1.27 };
            if !(0.0..life).contains(&age) {
                continue;
            }
            let dir = radial(a);
            let velocity = dir * (38. + 107. * k) + Vec3::Y * (11. + 100. * seed);
            let rate = if chip { 1.85 } else { 2.3 };
            let travel = (1. - (-age * rate).exp()) / rate;
            let pos = center + velocity * travel - Vec3::Y * (4.905 * age * age);
            if pos.y < center.y {
                continue;
            }
            let tangent = velocity * (1. - rate * travel) - Vec3::Y * (9.81 * age);
            let fade = 1. - age / life;
            if chip {
                self.emit(
                    pos,
                    0.24,
                    (dir + Vec3::Y * seed) * 0.65,
                    fade,
                    [seed, age, 2.],
                );
                if i < 10 && age < 1.6 {
                    for j in 0..9 {
                        let u = j as f32 / 9.;
                        let lag = age * u;
                        let p = center.lerp(pos, 1. - u) + (self.wind * 0.56 + Vec3::Y * 7.) * lag;
                        let axis = (pos - center) * 0.085;
                        self.emit(
                            p,
                            0.52 + 2.7 * lag + 1.2 * age,
                            axis,
                            (1. - age / 1.6) * (1. - u) * 0.87,
                            [(k + u).fract(), age, 14.],
                        );
                    }
                }
            } else {
                let width = if water { 0.85 } else { 0.065 + 0.13 * seed };
                self.emit(
                    pos,
                    width,
                    tangent * (0.014 + 0.027 * k),
                    fade.sqrt(),
                    [k, age, if water { 6. } else { 1. }],
                );
            }
        }
    }

    fn embers(&mut self, center: Vec3, t: f32, phase: f32) {
        let burn = burning(t);
        for i in 0..32 {
            let a = phase + 2.399963 * i as f32;
            let seed = (a * 0.921).fract();
            let u = (t * (0.55 + seed * 0.24) + a).fract();
            let velocity = Vec3::Y * (12. + 14. * seed) + self.wind * u;
            let p = center + radial(a + u * 0.43) * (4. + 8. * seed) + velocity * u;
            self.emit(p, 0.085, velocity * 0.016, burn * (1. - u), [seed, u, 1.]);
        }
    }
}

pub fn stage(
    actors: &[f32],
    view: &View,
    wind: Vec3,
    models: &mut [f32],
    output: &mut Vec<Billboard>,
) -> [Option<(Vec3, f32)>; STAGED] {
    let mut effects = Effects {
        view,
        origin: Vec3::ZERO,
        wind,
        output,
    };
    let actor = |position, body| Aircraft {
        position,
        pose: Pose {
            body,
            velocity: Vec3::ZERO,
            airspeed: 0.,
        },
    };
    let time = actors[0];
    if actors[1] > 0. {
        effects.burst(actor(view.position, view.body), time);
    }
    let mut positions = [None; STAGED];
    for (i, values) in actors[2..]
        .as_chunks::<7>()
        .0
        .iter()
        .take(STAGED)
        .enumerate()
    {
        let position = view.position + Vec3::from_slice(values);
        let body = orientation(values[3], values[4], values[5]);
        let jet = actor(position, body);
        let model = Mat4::from_rotation_translation(body, position);
        models[i * 16..i * 16 + 16].copy_from_slice(&model.to_cols_array());
        positions[i] = Some((position, 0.));
        effects.nozzle_glow(position, jet);
        if values[6] > 0. {
            effects.burst(jet, time + 0.003 * (i + 1) as f32);
        }
    }
    positions
}

impl Weapons {
    pub fn fire_groups(&self, data: &mut [f32], wind: Vec2, look: Vec3) -> u32 {
        let mut groups = [0u32; STATIONS];
        let mut count = 0;
        for (i, shot) in self.shots.iter().enumerate() {
            let Some((Strike::Ship(_) | Strike::Land, t)) = shot.impact else {
                continue;
            };
            if !(0.22..17.).contains(&t) {
                continue;
            }
            let mut mask = 1 << i;
            let mut j = 0;
            while j < count {
                let touches = self.shots[..i].iter().enumerate().any(|(k, other)| {
                    groups[j] & (1 << k) != 0
                        && shot.position.distance_squared(other.position) < 60. * 60.
                });
                if touches {
                    mask |= groups[j];
                    count -= 1;
                    groups[j] = groups[count];
                } else {
                    j += 1;
                }
            }
            groups[count] = mask;
            count += 1;
        }
        let depth = |mask: u32| {
            self.shots[mask.trailing_zeros() as usize]
                .position
                .dot(look)
        };
        groups[..count].sort_unstable_by(|a, b| depth(*b).total_cmp(&depth(*a)));
        groups[count..].fill(0);
        data[..4].copy_from_slice(&groups.map(|mask| mask as f32));
        data[4..6].copy_from_slice(&wind.to_array());
        count as u32
    }

    pub fn uniforms(&self, data: &mut [f32], origin: Vec3, fraction: f32) -> u32 {
        let (models, rest) = data.split_at_mut(STATIONS * 16);
        let (lights, motors) = rest.split_at_mut(STATIONS * 4);
        let mut flying = 0;
        for (shot, light) in self.shots.iter().zip(lights.as_chunks_mut::<4>().0) {
            let p = shot.previous.lerp(shot.position, fraction) - origin;
            let source = if let Some((_, age)) = shot.impact {
                (shot.position - origin).extend(age)
            } else {
                let model = Mat4::from_rotation_translation(shot.rotation, p);
                models[flying * 16..flying * 16 + 16].copy_from_slice(&model.to_cols_array());
                motors[flying] = shot.power();
                flying += 1;
                (p + shot.rotation * Vec3::Z * (TAIL + 1.)).extend(-0.01 - shot.power())
            };
            light.copy_from_slice(&source.to_array());
        }
        flying as u32
    }

    pub fn particles(
        &self,
        view: &View,
        origin: Vec3,
        fraction: f32,
        wind: Vec3,
        output: &mut Vec<Billboard>,
    ) {
        let before = output.len();
        let mut effects = Effects {
            view,
            origin,
            wind,
            output,
        };
        effects.combat(self, fraction);
        effects.decoys(self, fraction);
        if let Some(shot) = &self.threat.missile {
            let p = shot.previous.lerp(shot.position, fraction);
            effects.exhaust(shot, p);
            if let Some((kind, age)) = shot.impact {
                effects.blast(shot.position, kind, age, 0.72);
            }
        }
        for (i, shot) in self.shots.iter().enumerate() {
            effects.exhaust(shot, shot.previous.lerp(shot.position, fraction));
            if let Some((kind, age)) = shot.impact {
                effects.blast(shot.position, kind, age, i as f32 * 1.639);
            }
        }
        debug_assert!(output.len() - before <= MAX_EFFECTS);
        output[before..].sort_unstable_by(|a, b| b[11].total_cmp(&a[11]));
    }
}

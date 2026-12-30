use super::{
    fighter::{BANDITS, Engagement, Fighter},
    fleet::{Contact, Fleet},
    gun::{AMMO, Aircraft, Gun, Round, Solution},
    origin, surface,
};
use crate::{
    acoustics::propagation::Jet,
    terrain::{CELL, Terrain},
    view::{Pose, View},
    world::Track,
};
use std::collections::VecDeque;
use strata_engine::math::{Mat4, Vec2, Vec3};

pub(super) struct Trace {
    pub position: Vec3,
    pub age: f32,
    pub kind: f32,
}

/// Shuttle travel available on the deck, in metres.
const LANE: f32 = 120.;
const EMISSION_INTERVAL: f32 = 1. / 60.;
pub(super) struct Plume {
    pub position: Vec3,
    pub axis: Vec3,
    pub age: f32,
    pub opacity: f32,
    pub mist: bool,
    pub seed: f32,
}

impl Plume {
    pub fn lifetime(&self) -> f32 {
        if self.mist { 0.75 } else { 2.4 }
    }
}

pub struct Combat {
    pub(super) plumes: VecDeque<Plume>,
    pub fleet: Fleet,
    pub damage: super::damage::Damage,
    pub health: f32,
    pub trigger: bool,
    pub sight: Option<Vec3>,
    /// Afterburner of the player's jet, from 0 to 1.
    pub burner: f32,
    pub cannon_kill: Option<Vec3>,
    pub(super) fighters: Vec<Fighter>,
    pub(super) player: Aircraft,
    pub(super) gun: Gun,
    pub(super) rounds: Vec<Round>,
    pub(super) traces: VecDeque<Trace>,
    pub(super) time: f32,
    hits: u32,
    downed: u32,
    hit: f32,
    hurt: f32,
    down: f32,
    smoke: f32,
}

impl Default for Combat {
    fn default() -> Self {
        Self {
            fleet: Fleet::default(),
            damage: Default::default(),
            health: 100.,
            trigger: false,
            sight: None,
            burner: 0.,
            cannon_kill: None,
            fighters: Vec::new(),
            player: Aircraft {
                position: Vec3::ZERO,
                pose: Pose::default(),
            },
            gun: Gun::default(),
            rounds: Vec::new(),
            traces: VecDeque::new(),
            plumes: VecDeque::new(),
            time: 0.,
            hits: 0,
            downed: 0,
            hit: 0.,
            hurt: 0.,
            down: 0.,
            smoke: 0.,
        }
    }
}

pub(super) fn clear_sky(start: Vec3, end: Vec3, terrain: &Terrain) -> bool {
    let count = (start.distance(end) / CELL).ceil() as u32;
    (1..count).all(|i| {
        let p = start.lerp(end, i as f32 / count as f32);
        p.y > surface(p, terrain)
    })
}

impl Combat {
    pub fn preview_damage(&mut self, stages: [u8; 4]) {
        self.damage.preview(self.player, stages);
    }

    pub fn ventilate_preview(&mut self, dt: f32, wind: Vec3) {
        let aft = self.player.pose.body * Vec3::Z;
        let decay = (-10. * dt).exp();
        self.plumes.retain_mut(|p| {
            let flow = aft * (self.player.pose.airspeed + if p.mist { 0. } else { 14. });
            if p.age == 0. {
                p.position += p.axis;
                p.axis = -flow * (0.5 * EMISSION_INTERVAL);
                p.position -= p.axis;
                p.opacity *= 0.52;
            } else {
                p.position += (flow - wind) * dt;
                p.opacity *= decay;
            }
            p.opacity > 0.003
        });
    }

    pub fn pick_component(&self, eye: Vec3, ray: Vec3) -> i32 {
        let Some(hit) = self.player.impact(eye, eye + ray * 100., 0., self.damage.missing()) else {
            return -1;
        };
        let side = i32::from(hit.x > 0.);
        if hit.x.abs() >= 2.35 {
            if hit.x.abs() > 4.25 && hit.z > 2.45 { 4 + side } else { side }
        } else if hit.z > 1. {
            2 + side
        } else if hit.z < -3.5 {
            7
        } else {
            6
        }
    }

    pub fn engine_distress(&self, index: usize) -> f32 {
        self.fighters
            .get(index)
            .map_or(0., |bot| 1. - bot.health / 100.)
    }

    pub fn engines(&self) -> impl Iterator<Item = Jet> + '_ {
        self.fighters.iter().map(|bot| {
            let pose = bot.jet.pose;
            let load = if bot.throttle_cut > 0. {
                0.32
            } else if let Some(launch) = &bot.launch {
                0.18 + 0.82 * (launch.time / 2.4).min(1.)
            } else {
                let turn = 1. - (pose.body * Vec3::Y).y.abs();
                (0.29
                    + 0.57 * (pose.airspeed / 250.).powi(2)
                    + 0.002 * pose.velocity.y
                    + 0.24 * turn)
                    .clamp(0.22, 1.)
            };
            Jet {
                position: bot.jet.position,
                velocity: pose.velocity,
                power: load * (bot.health / 100.).sqrt(),
            }
        })
    }

    // Pan a short proximity cue toward the nearest closing aircraft.
    pub fn traffic_alert(&self) -> Option<f32> {
        let mut nearest = 450.;
        let mut alert = None;
        for bot in &self.fighters {
            if bot.impact.is_some() || bot.launch.is_some() {
                continue;
            }
            let delta = bot.jet.position - self.player.position;
            let relative = bot.jet.pose.velocity - self.player.pose.velocity;
            let range = delta.length();
            if range >= nearest || delta.dot(relative) >= 0. {
                continue;
            }
            let pass = super::gun::nearest(delta, delta + relative * 1.8);
            if pass.length_squared() < 90. * 90. {
                nearest = range;
                let side = (self.player.pose.body.conjugate() * delta.normalize_or_zero()).x;
                alert = Some(side.clamp(-1., 1.));
            }
        }
        alert
    }

    pub fn wing_transforms(&self, data: &mut [f32]) {
        self.damage.transforms(self.player, data);
    }

    pub fn scramble(&mut self, terrain: &Terrain) {
        self.fighters = (0..BANDITS)
            .map(|i| Fighter::spawn(i, self.player, terrain))
            .collect();
        self.time = 0.;
        self.downed = 0;
    }

    pub(super) fn missile_hit(&mut self, local: Vec3) {
        // Fragmentation reaches the near wing or the engine from behind.
        // Let component damage and the flight model determine the outcome.
        let hit = if local.z > local.x.abs() {
            Vec3::new(local.x.signum(), 0., 6.)
        } else {
            Vec3::new(if local.x < 0. { -3.8 } else { 3.8 }, 0.1, 1.6)
        };
        let strikes = if local.length() < 9. { 3 } else { 2 };
        for _ in 0..strikes {
            self.damage.strike(self.player, hit);
        }
        self.health = (self.health - 14. * strikes as f32).max(0.);
        self.hurt = 0.48;
    }

    pub(super) fn strike(&mut self, id: usize) {
        if self.fighters[id].damage(100.) {
            self.down = 1.6;
            self.downed += 1;
        }
    }

    /// Jet leaving a hostile deck, from release to the end of its climb-out.
    pub(super) fn launching(&self) -> Option<&Fighter> {
        self.fighters.iter().find(|bot| {
            bot.impact.is_none() && bot.launch.as_ref().is_some_and(|launch| launch.cleared)
        })
    }

    pub fn catapult(&self) -> [f32; 4] {
        self.fleet.catapult(&self.fighters)
    }

    /// Watch a hostile launch from the edge of its deck.
    pub(super) fn watch(&self, view: &mut View, origin: Vec3, fraction: f32) {
        let Some(bot) = self.launching() else { return };
        let travel = bot.launch.as_ref().map_or(0., |launch| launch.travel);
        let jet = bot.previous.position.lerp(bot.jet.position, fraction);
        let start = Vec3::new(
            bot.jet.position.x,
            crate::carrier::DECK,
            bot.jet.position.z + travel.min(LANE),
        );
        let eye = start + Vec3::new(-17., 4.2, -58.);
        view.eye = eye - origin;
        view.look = (jet + Vec3::Y - eye).normalize();
        view.right = view.look.cross(Vec3::Y).normalize_or(Vec3::X);
        view.up = view.right.cross(view.look);
        view.tan = 0.42;
    }

    fn fire_control(&self, terrain: &Terrain, wind: Vec3) -> (Vec3, [Option<Solution>; BANDITS]) {
        const ASSIST: f32 = 0.016;
        let nose = self.player.nose();
        let cursor = self.sight.unwrap_or(nose);
        let mut closest = 2. * ASSIST;
        let mut aim = nose;
        let leads = std::array::from_fn(|i| {
            let bot = self.fighters.get(i)?;
            if bot.health <= 0. || self.player.position.distance(bot.jet.position) >= 1550. {
                return None;
            }
            let lead = self.player.solution(bot.jet, wind);
            if lead.time >= 1.9 || !clear_sky(self.player.position, bot.jet.position, terrain) {
                return None;
            }
            let error = nose.distance(lead.direction);
            if error < closest && cursor.distance(lead.direction) < 0.05 {
                closest = error;
                let weight = 0.9 * (2. - error / ASSIST).min(1.);
                aim = nose.lerp(lead.direction, weight).normalize();
            }
            Some(lead)
        });
        (aim, leads)
    }

    pub fn step(&mut self, dt: f32, track: &Track, pose: Pose, terrain: &Terrain, wind: Vec3) {
        self.damage.step(dt);
        self.time += dt;
        self.hit = (self.hit - dt).max(0.);
        self.hurt = (self.hurt - dt).max(0.);
        self.down = (self.down - dt).max(0.);
        self.player = Aircraft {
            position: track.pos + origin(track),
            pose,
        };
        self.damage.stress(self.player, track, dt);
        let airborne = track.contact.is_none()
            && self.player.position.y > surface(self.player.position, terrain) + 4.;
        if let Some(mut round) = self
            .gun
            .step(dt, self.trigger && airborne, self.player, true)
        {
            let (aim, _) = self.fire_control(terrain, wind);
            round.adjust_aim(self.player, aim);
            self.rounds.push(round);
        }
        let lost = self.fleet.step(
            &Contact {
                dt,
                time: self.time,
                player: self.player,
                airborne,
                terrain,
                wind,
            },
            &mut self.fighters,
            &mut self.rounds,
        );
        self.downed += lost;
        let mut threats = [self.player; BANDITS + 1];
        for (i, bot) in self.fighters.iter().enumerate() {
            threats[i + 1] = bot.jet;
        }
        let fight = Engagement {
            dt,
            time: self.time,
            player: self.player,
            threats: &threats,
            terrain,
            wind,
            attack: airborne,
        };
        for bot in &mut self.fighters {
            if let Some(round) = bot.step(&fight) {
                self.rounds.push(round);
            }
        }
        self.advance_fire(dt, terrain, wind, airborne, track.contact.is_none());
    }

    pub(super) fn advance_fire(
        &mut self,
        dt: f32,
        terrain: &Terrain,
        wind: Vec3,
        airborne: bool,
        player_smoke: bool,
    ) {
        for puff in &mut self.traces {
            puff.age += dt;
        }
        self.traces.retain(|p| p.age < 0.26);
        for plume in &mut self.plumes {
            plume.age += dt;
        }
        self.plumes.retain(|p| p.age < p.lifetime());
        self.smoke -= dt;
        if self.smoke <= 0. {
            self.smoke += EMISSION_INTERVAL;
            let mut emit = |jet: Aircraft, local: Vec3, opacity: f32, mist: bool| {
                // Stretch each sample along the air-relative distance travelled
                // between emissions so a fast pass leaves a connected trail.
                let axis = (jet.pose.velocity - wind) * (0.5 * EMISSION_INTERVAL);
                self.plumes.push_back(Plume {
                    position: jet.position + jet.pose.body * local - axis,
                    axis,
                    opacity,
                    mist,
                    age: 0.,
                    seed: (self.time * 37.1 + local.x * 0.7).fract().abs(),
                });
            };
            if player_smoke {
                for (local, strength) in self.damage.exhaust() {
                    emit(self.player, local, strength, false);
                }
                for (local, strength) in self.damage.leaks() {
                    emit(self.player, local, strength, true);
                }
            }
            for bot in &self.fighters {
                // Steam escapes the catapult slot behind the shuttle.
                if bot.launch.as_ref().is_some_and(|launch| launch.rolling()) {
                    for z in [-4., 2., 9.] {
                        emit(bot.jet, Vec3::new(0., -2.3, z), 0.6, true);
                    }
                }
                if bot.impact.is_none() && bot.health < 65. {
                    emit(bot.jet, bot.fire_origin(), 0.52 - bot.health * 0.005, false);
                }
            }
        }
        self.rounds.retain_mut(|round| {
            let from = round.position;
            if !round.step(dt, wind) {
                return false;
            }
            if let Some(position) = round.ground_hit(from, terrain) {
                self.traces.push_back(Trace {
                    position,
                    age: 0.,
                    kind: if position.y == 0. { 6. } else { 4. },
                });
                return false;
            }
            let mut impact = from;
            if let Some(id) = round.opponent {
                let bot = &mut self.fighters[id];
                if bot.health <= 0. || !bot.jet.struck(from, round.position, dt) {
                    return true;
                }
                bot.damage(if bot.countermeasures.is_some() {
                    6.
                } else {
                    16.
                });
            } else if round.player {
                let Some(bot) = self
                    .fighters
                    .iter_mut()
                    .find(|bot| bot.health > 0. && bot.jet.struck(from, round.position, dt))
                else {
                    return true;
                };
                if bot.damage(16.) {
                    self.cannon_kill = Some(bot.jet.position);
                    self.down = 1.6;
                    self.downed += 1;
                }
                self.hits += 1;
                self.hit = 0.26;
            } else if airborne
                && self
                    .player
                    .impact(from, round.position, dt, self.damage.missing())
                    .is_some_and(|hit| {
                        impact = self.player.position + self.player.pose.body * hit;
                        self.damage.strike(self.player, hit)
                    })
            {
                self.health = (self.health - 7.).max(0.);
                self.hurt = 0.48;
            } else {
                return true;
            }
            self.traces.push_back(Trace {
                position: impact,
                age: 0.,
                kind: 9.,
            });
            false
        });
    }

    /// Writes a matrix per fighter, with gear extension in the unused fourth
    /// row, and returns the position and gear of each visible airframe.
    pub fn models(
        &self,
        data: &mut [f32],
        origin: Vec3,
        fraction: f32,
    ) -> [Option<(Vec3, f32)>; BANDITS] {
        std::array::from_fn(|i| {
            let bot = self.fighters.get(i)?;
            if bot.impact.is_some() {
                return None;
            }
            let p = bot.position(fraction) - origin;
            let rotation = bot.previous.pose.body.slerp(bot.jet.pose.body, fraction);
            let model = Mat4::from_rotation_translation(rotation, p);
            data[i * 16..i * 16 + 16].copy_from_slice(&model.to_cols_array());
            data[i * 16 + 3] = bot.gear;
            Some((p, bot.gear))
        })
    }

    pub fn gun_source(&self, view: &View, origin: Vec3) -> (Option<Vec3>, f32, f32) {
        let mut enemy = 0.;
        let mut emitter = None;
        let mut pan = 0.;
        let guns = self.fighters.iter().map(|bot| (bot.jet, &bot.gun));
        let batteries = self.fleet.batteries.iter();
        for (jet, gun) in guns.chain(batteries.filter_map(|b| Some((b.mount?, &b.gun)))) {
            let delta = jet.position - origin - view.eye;
            let volume = gun.spool / (1. + delta.length_squared() / 360000.);
            if volume > enemy {
                enemy = volume;
                emitter = Some(jet.position);
                pan = delta.normalize_or_zero().dot(view.right);
            }
        }
        (emitter, enemy, pan)
    }

    pub fn cues(
        &self,
        view: &View,
        aspect: f32,
        origin: Vec3,
        terrain: &Terrain,
        wind: Vec3,
        out: &mut Vec<f32>,
    ) -> Option<Vec3> {
        let cursor = view.steering_point(self.sight.unwrap_or(self.player.nose()), aspect);
        let (emitter, enemy, pan) = self.gun_source(view, origin);
        out.extend([
            self.health,
            (AMMO - self.gun.fired) as f32,
            self.gun.spool,
            self.hits as f32,
            self.hit,
            self.hurt,
            self.down,
            self.fighters.len() as f32,
            self.downed as f32,
            cursor.x,
            cursor.y,
            enemy,
            pan,
        ]);
        let (aim, leads) = self.fire_control(terrain, wind);
        for (i, solution) in leads.into_iter().enumerate() {
            let Some(bot) = self
                .fighters
                .get(i)
                .filter(|b| b.health > 0. && b.launch.is_none())
            else {
                out.extend([0.; 8]);
                continue;
            };
            let p = bot.jet.position;
            let to_target = p - origin - view.eye;
            let range = self.player.position.distance(p);
            let mut marker = view.project(to_target, aspect);
            let angle = (-to_target.dot(view.up)).atan2(to_target.dot(view.right));
            let mut lead = Vec2::splat(-2.);
            let mut aligned = false;
            if range > 6400. || (solution.is_none() && !clear_sky(self.player.position, p, terrain))
            {
                out.extend([0.; 8]);
                continue;
            }
            if marker.min_element() < 0.03 || marker.max_element() > 0.97 {
                marker = Vec2::splat(-2.);
            } else if let Some(solution) = solution {
                lead = view.project(solution.direction, aspect);
                let miss = aim.distance(solution.direction) * solution.travel;
                aligned = self.gun.fired < AMMO && miss < 2.25;
            }
            out.extend([
                marker.x,
                marker.y,
                range,
                bot.health,
                lead.x,
                lead.y,
                f32::from(aligned),
                angle,
            ]);
        }
        let project = |p: Vec3| {
            let delta = p - origin - view.eye;
            let mut marker = view.project(delta, aspect);
            if marker.min_element() < 0.03 || marker.max_element() > 0.97 {
                marker = Vec2::splat(-2.);
            }
            let angle = (-delta.dot(view.up)).atan2(delta.dot(view.right));
            (marker, angle)
        };
        let watching = self.launching().is_some();
        self.fleet
            .cues(self.player.position, watching, project, out);
        emitter
    }
}

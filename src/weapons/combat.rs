use super::{
    fighter::{BANDITS, Engagement, Fighter},
    gun::{AMMO, Aircraft, Gun, Round, Solution},
    origin, surface,
};
use crate::{
    terrain::{CELL, Terrain},
    view::{Pose, View},
    world::Track,
};
use glam::{Mat4, Vec2, Vec3};
use std::collections::VecDeque;

pub(super) struct Trace {
    pub position: Vec3,
    pub age: f32,
    pub kind: f32,
}

pub struct Combat {
    pub health: f32,
    pub trigger: bool,
    pub sight: Option<Vec3>,
    pub(super) fighters: Vec<Fighter>,
    pub(super) player: Aircraft,
    pub(super) gun: Gun,
    pub(super) rounds: Vec<Round>,
    pub(super) traces: VecDeque<Trace>,
    pub(super) time: f32,
    hits: u32,
    hit: f32,
    hurt: f32,
    down: f32,
    smoke: f32,
}

impl Default for Combat {
    fn default() -> Self {
        Self {
            health: 100.,
            trigger: false,
            sight: None,
            fighters: Vec::new(),
            player: Aircraft {
                position: Vec3::ZERO,
                pose: Pose::default(),
            },
            gun: Gun::default(),
            rounds: Vec::new(),
            traces: VecDeque::new(),
            time: 0.,
            hits: 0,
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
    pub fn scramble(&mut self, terrain: &Terrain) {
        self.fighters = (0..BANDITS)
            .map(|i| Fighter::spawn(i, self.player, terrain))
            .collect();
        self.time = 0.;
    }

    pub(super) fn strike(&mut self, id: usize) {
        if self.fighters[id].damage(100.) {
            self.down = 1.6;
        }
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
        self.time += dt;
        self.hit = (self.hit - dt).max(0.);
        self.hurt = (self.hurt - dt).max(0.);
        self.down = (self.down - dt).max(0.);
        self.player = Aircraft {
            position: track.pos + origin(track),
            pose,
        };
        let airborne = track.contact.is_none()
            && self.health > 0.
            && self.player.position.y > surface(self.player.position, terrain) + 4.;
        if let Some(mut round) = self
            .gun
            .step(dt, self.trigger && airborne, self.player, true)
        {
            let (aim, _) = self.fire_control(terrain, wind);
            round.adjust_aim(self.player, aim);
            self.rounds.push(round);
        }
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
        for puff in &mut self.traces {
            puff.age += dt;
        }
        self.traces
            .retain(|p| p.age < if p.kind == 14. { 2.6 } else { 0.26 });
        self.smoke -= dt;
        if self.smoke <= 0. {
            self.smoke += 0.04;
            let mut smoke = |jet: Aircraft, hp: f32| {
                if hp < 65. {
                    self.traces.push_back(Trace {
                        position: jet.position - jet.nose() * 6.,
                        age: 0.,
                        kind: 14.,
                    });
                }
            };
            if track.contact.is_none() {
                smoke(self.player, self.health);
            }
            for bot in &self.fighters {
                if bot.impact.is_none() {
                    smoke(bot.jet, bot.health);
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
            if round.player {
                let Some(bot) = self
                    .fighters
                    .iter_mut()
                    .find(|bot| bot.health > 0. && bot.jet.struck(from, round.position, dt))
                else {
                    return true;
                };
                if bot.damage(16.) {
                    self.down = 1.6;
                }
                self.hits += 1;
                self.hit = 0.26;
            } else if airborne && self.player.struck(from, round.position, dt) {
                self.health = (self.health - 7.).max(0.);
                self.hurt = 0.48;
            } else {
                return true;
            }
            self.traces.push_back(Trace {
                position: from,
                age: 0.,
                kind: 9.,
            });
            false
        });
    }

    pub fn models(&self, data: &mut [f32], origin: Vec3, fraction: f32) -> [Option<Vec3>; BANDITS] {
        std::array::from_fn(|i| {
            let bot = self.fighters.get(i)?;
            if bot.impact.is_some() {
                return None;
            }
            let p = bot.previous.position.lerp(bot.jet.position, fraction) - origin;
            let rotation = bot.previous.pose.body.slerp(bot.jet.pose.body, fraction);
            let model = Mat4::from_rotation_translation(rotation, p);
            data[i * 16..i * 16 + 16].copy_from_slice(&model.to_cols_array());
            Some(p)
        })
    }

    pub fn cues(
        &self,
        view: &View,
        aspect: f32,
        origin: Vec3,
        terrain: &Terrain,
        wind: Vec3,
        out: &mut Vec<f32>,
    ) {
        let cursor = view.steering_point(self.sight.unwrap_or(self.player.nose()), aspect);
        let mut enemy = 0.;
        let mut pan = 0.;
        for bot in &self.fighters {
            let delta = bot.jet.position - origin - view.eye;
            let volume = bot.gun.spool / (1. + delta.length_squared() / 360000.);
            if volume > enemy {
                enemy = volume;
                pan = delta.normalize_or_zero().dot(view.right);
            }
        }
        out.extend([
            self.health,
            (AMMO - self.gun.fired) as f32,
            self.gun.spool,
            self.hits as f32,
            self.hit,
            self.hurt,
            self.down,
            self.fighters.len() as f32,
            self.fighters.iter().filter(|bot| bot.health <= 0.).count() as f32,
            cursor.x,
            cursor.y,
            enemy,
            pan,
        ]);
        let (aim, leads) = self.fire_control(terrain, wind);
        for (i, solution) in leads.into_iter().enumerate() {
            let Some(bot) = self.fighters.get(i).filter(|b| b.health > 0.) else {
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
    }
}

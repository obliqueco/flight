use super::{
    Strike,
    gun::{Aircraft, Gun, Round, nearest},
    surface,
};
use crate::{terrain::Terrain, view::Pose, world::orientation};
use glam::Vec3;

pub const BANDITS: usize = 3;

pub(super) struct Fighter {
    pub jet: Aircraft,
    pub previous: Aircraft,
    pub health: f32,
    pub gun: Gun,
    pub impact: Option<(Strike, f32)>,
    heading: f32,
    pitch: f32,
    bank: f32,
    break_time: f32,
    evade: f32,
    burst: f32,
    cooldown: f32,
    side: f32,
    id: usize,
}

pub(super) struct Engagement<'a> {
    pub dt: f32,
    pub time: f32,
    pub player: Aircraft,
    pub threats: &'a [Aircraft],
    pub terrain: &'a Terrain,
    pub wind: Vec3,
    pub attack: bool,
}

fn heading(v: Vec3) -> f32 {
    v.x.atan2(-v.z)
}

fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

impl Fighter {
    pub fn spawn(id: usize, player: Aircraft, terrain: &Terrain) -> Self {
        let (offset, turn, speed) = [
            (Vec3::new(-6., 4., -520.), 0.05, 176.),
            (Vec3::new(-790., 170., -1880.), 1.62, 219.),
            (Vec3::new(1320., -140., -2730.), -1.96, 228.),
        ][id];
        let course = heading(player.nose());
        let heading = course + turn;
        let mut position = player.position + orientation(course, 0., 0.) * offset;
        position.y = position.y.max(surface(position, terrain) + 360.);
        let body = orientation(heading, 0., 0.);
        let jet = Aircraft {
            position,
            pose: Pose {
                body,
                velocity: body * Vec3::NEG_Z * speed,
                airspeed: speed,
            },
        };
        Self {
            jet,
            previous: jet,
            health: 100.,
            gun: Gun::default(),
            impact: None,
            heading,
            pitch: 0.,
            bank: 0.,
            break_time: [3.6, 1.2, 2.8][id],
            evade: 0.,
            burst: 0.,
            cooldown: 0.,
            side: if id == 1 { -1. } else { 1. },
            id,
        }
    }

    pub fn damage(&mut self, amount: f32) -> bool {
        if self.health <= 0. {
            return false;
        }
        self.health = (self.health - amount).max(0.);
        self.evade = 1.7;
        self.health == 0.
    }

    fn clearance(&self, turn: f32, terrain: &Terrain) -> f32 {
        let mut pitch: f32 = -0.68;
        let speed = self.jet.pose.airspeed;
        for i in 1..=16 {
            let t = i as f32 * 0.42;
            let range = speed * t;
            let direction = orientation(self.heading + 0.5 * turn * t, 0., 0.);
            let p = self.jet.position + direction * Vec3::NEG_Z * range;
            let margin = 135. + 13. * t + speed * (-self.pitch).max(0.) * 1.25;
            let rise = surface(p, terrain) + margin - self.jet.position.y;
            pitch = pitch.max(rise.atan2(range));
        }
        pitch
    }

    fn fly(&mut self, fight: &Engagement) -> Option<Round> {
        let dt = fight.dt;
        let target = fight.player;
        let delta = target.position - self.jet.position;
        let range = delta.length();
        let direction = delta.normalize_or_zero();
        let nose = self.jet.nose();
        let chasing = nose.dot(direction);
        let closing = (self.jet.pose.velocity - target.pose.velocity).dot(direction);
        let phase = self.id as f32 * 2.37 + fight.time * 0.83;
        let lead = self.jet.solution(target, fight.wind);
        let mut desired = if range < 1150. {
            lead.direction
        } else {
            (delta + target.pose.velocity * (range / 490.).min(4.5)).normalize_or_zero()
        };
        let on_tail = target.nose().dot(-direction) > 0.96 && chasing < -0.42;
        let opening = fight.time < self.break_time;
        if opening {
            desired = nose;
        }
        if !opening && on_tail && range < 1250. {
            self.evade = self.evade.max(1.);
        }
        if range < 300. && closing > 40. {
            self.evade = self.evade.max(1.45);
        }
        if self.evade > 0. {
            self.evade -= dt;
            desired =
                orientation(self.heading + self.side * 1.6, 0.32 * phase.sin(), 0.) * Vec3::NEG_Z;
        }
        let mut clear = true;
        let mut avoiding = false;
        for other in fight.threats {
            let gap = other.position - self.jet.position;
            if gap.length_squared() < 0.01 {
                continue;
            }
            let relative = other.pose.velocity - self.jet.pose.velocity;
            let closest = nearest(gap, gap + relative * 2.6);
            if closest.length_squared() < 125. * 125. && gap.dot(relative) < 0. {
                let side = if nose.cross(gap).y > 0. { 1. } else { -1. };
                let climb = if gap.y < 0. { 0.41 } else { -0.33 };
                desired = orientation(self.heading + side, climb, 0.) * Vec3::NEG_Z;
                avoiding = true;
            }
            if gap.length() < range - 15. && nearest(gap, gap - nose * range).length() < 26. {
                clear = false;
            }
        }
        let impairment = 1. - self.health / 100.;
        let speed = self.jet.pose.airspeed;
        let limit = (70. - 27. * impairment) / speed;
        let yaw = wrap(heading(desired) - self.heading);
        let turn = (yaw * 2.15).clamp(-limit, limit);
        let floor = self.clearance(turn, fight.terrain);
        let climb = desired.y.clamp(-1., 1.).asin().max(floor).min(0.91);
        let pitch_rate = if floor > self.pitch { 0.56 } else { 0.32 };
        self.pitch += ((climb - self.pitch) * 2.4).clamp(-0.27, pitch_rate) * dt;
        self.heading = wrap(self.heading + turn * dt);
        let bank = (turn * speed / 9.81).atan() + impairment * 0.23 * phase.cos();
        self.bank += (bank - self.bank).clamp(-2.3 * dt, 2.3 * dt);
        let cruise = if opening {
            speed
        } else if self.evade > 0. || range > 1100. {
            245.
        } else {
            (target.pose.airspeed + (range - 510.) * 0.11).clamp(145., 240.)
        };
        let speed = speed + (cruise - impairment * 45. - speed).clamp(-18. * dt, 14. * dt);
        let body = orientation(self.heading, self.pitch, self.bank);
        self.jet.pose = Pose {
            body,
            velocity: body * Vec3::NEG_Z * speed,
            airspeed: speed,
        };
        self.jet.position += self.jet.pose.velocity * dt;
        let minimum = surface(self.jet.position, fight.terrain) + 65.;
        if self.jet.position.y < minimum {
            self.jet.position.y = minimum;
            self.pitch = self.pitch.max(0.35);
        }
        self.cooldown -= dt;
        self.burst -= dt;
        let aligned = fight.attack
            && !avoiding
            && clear
            && self.evade <= 0.
            && !opening
            && (170.0..1090.).contains(&range)
            && lead.miss < 8. + 0.013 * range
            && super::combat::clear_sky(self.jet.position, target.position, fight.terrain);
        if aligned && self.cooldown <= 0. {
            self.burst = 0.38 + 0.09 * phase.cos();
            self.cooldown = 2.55 + 0.6 * phase.sin();
        }
        self.gun
            .step(dt, aligned && self.burst > 0., self.jet, false)
    }

    pub fn step(&mut self, fight: &Engagement) -> Option<Round> {
        self.previous = self.jet;
        if self.health > 0. {
            return self.fly(fight);
        }
        let dt = fight.dt;
        self.gun.flash = 0.;
        if let Some((_, age)) = &mut self.impact {
            *age += dt;
            return None;
        }
        let velocity = &mut self.jet.pose.velocity;
        *velocity += (-Vec3::Y * 9.81 - *velocity * 0.076) * dt;
        self.bank += self.side * dt * 4.2;
        self.heading += self.side * dt * 0.68;
        self.pitch += (-1.2 + self.bank.sin() * 0.34 - self.pitch) * dt;
        self.jet.pose.body = orientation(self.heading, self.pitch, self.bank);
        self.jet.position += *velocity * dt;
        let height = surface(self.jet.position, fight.terrain);
        if self.jet.position.y <= height + 3. {
            self.jet.position.y = height;
            let kind = if height == 0. {
                Strike::Water
            } else {
                Strike::Land
            };
            self.impact = Some((kind, 0.));
        }
        None
    }
}

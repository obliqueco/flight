use super::{Objects, POINT_SIZE};
use crate::{terrain::Terrain, view::View};
use glam::Vec3;
use std::collections::VecDeque;

pub const VOICE: usize = POINT_SIZE + 5;
pub const CHANNELS: usize = 2;
const RANGE: f32 = 8000.;

#[derive(Clone, Copy)]
pub struct Jet {
    pub position: Vec3,
    pub velocity: Vec3,
    pub power: f32,
}

#[derive(Clone, Copy)]
struct Sample {
    time: f32,
    jet: Jet,
}

pub struct Air {
    pub time: f32,
    pub eye: Vec3,
    pub listener: Vec3,
    pub speed: f32,
    pub wind: Vec3,
}

#[derive(Clone, Copy)]
struct Arrival {
    position: Vec3,
    pitch: f32,
    power: f32,
    aspect: f32,
    mach: f32,
}

impl Air {
    fn intercept(&self, b: Sample, a: Option<Sample>, paths: &mut [Option<Arrival>; CHANNELS]) {
        let age = self.time - b.time;
        let span = a.map_or(f32::INFINITY, |s| b.time - s.time);
        if span < 1e-5 {
            return;
        }
        let delta = b.jet.position - self.eye + self.wind * age;
        let velocity =
            a.map_or(b.jet.velocity, |s| (b.jet.position - s.jet.position) / span) - self.wind;
        let c2 = self.speed * self.speed;
        let k = velocity.length_squared() - c2;
        let h = delta.dot(velocity) + c2 * age;
        let d = delta.length_squared() - c2 * age * age;
        let discriminant = h * h - k * d;
        if discriminant < 0. {
            return;
        }
        let q = h + discriminant.sqrt().copysign(h);
        if q.abs() < 1e-6 {
            return;
        }
        for past in [d / q, q / k] {
            if !past.is_finite() || past < 0. || past >= span || self.speed * (past + age) >= RANGE
            {
                continue;
            }
            let offset = delta - velocity * past;
            let ray = offset.normalize_or_zero();
            let radial = self.speed + velocity.dot(ray);
            let path = &mut paths[usize::from(radial < 0.)];
            if path.is_some() {
                continue;
            }
            let pitch = (self.speed + (self.listener - self.wind).dot(ray)).abs()
                / radial.abs().max(0.05 * self.speed);
            let power = a.map_or(b.jet.power, |s| {
                b.jet.power + (s.jet.power - b.jet.power) * (past / span)
            });
            *path = Some(Arrival {
                position: self.eye + offset,
                pitch: pitch.clamp(0.35, 3.5),
                power,
                aspect: velocity.normalize_or_zero().dot(ray),
                mach: velocity.length() / self.speed,
            });
        }
    }
}

#[derive(Default)]
pub struct History {
    samples: VecDeque<Sample>,
    receiver: Option<(Vec3, f32)>,
    inside: bool,
    shock_time: Option<f32>,
}

impl History {
    fn solve(&mut self, air: &Air, jet: Jet) -> ([Option<Arrival>; CHANNELS], bool, bool) {
        let now = air.time;
        if let Some(last) = self.samples.back()
            && (now < last.time
                || now - last.time > 0.5
                || (jet.position - last.jet.position - last.jet.velocity * (now - last.time))
                    .length()
                    > 40.)
        {
            *self = Self::default();
        }
        let cut = self.receiver.is_none_or(|(eye, time)| {
            now - time > 0.25 || (air.eye - eye - air.listener * (now - time)).length() > 40.
        });
        self.receiver = Some((air.eye, now));
        let current = Sample { time: now, jet };
        let mut paths = [None; CHANNELS];
        let mut b = current;
        for &a in self.samples.iter().rev() {
            if (b.time - a.time) < 1e-5 {
                continue;
            }
            let lag = now - b.time;
            if lag * air.speed >= RANGE {
                break;
            }
            let delta = b.jet.position - air.eye + air.wind * lag;
            let travel = (b.jet.position - a.jet.position).length()
                + (b.time - a.time) * (air.speed + air.wind.length());
            if (delta.length() - lag * air.speed).abs() <= travel {
                air.intercept(b, Some(a), &mut paths);
            }
            b = a;
            if paths.iter().all(Option::is_some) {
                break;
            }
        }
        if paths.iter().any(Option::is_none) && (now - b.time) * air.speed < RANGE {
            air.intercept(b, None, &mut paths);
        }
        if self
            .samples
            .back()
            .is_none_or(|last| now - last.time >= 0.024)
        {
            self.samples.push_back(current);
            while self.samples.front().is_some_and(|s| now - s.time > 30.) {
                self.samples.pop_front();
            }
        }
        let inside = paths[1].is_some();
        let shock = !cut
            && !self.inside
            && inside
            && paths[0].is_some()
            && self.shock_time.is_none_or(|last| now - last > 0.45);
        if shock {
            self.shock_time = Some(now);
        }
        self.inside = inside;
        (paths, shock, cut)
    }

    pub fn render(
        &mut self,
        air: &Air,
        jet: Option<Jet>,
        objects: &Objects,
        view: &View,
        terrain: &Terrain,
        audible: bool,
    ) -> [f32; VOICE * CHANNELS] {
        let mut frame = [0.; VOICE * CHANNELS];
        let Some(jet) = jet else {
            *self = Self::default();
            return frame;
        };
        let (paths, shock, cut) = self.solve(air, jet);
        if !audible {
            return frame;
        }
        for (i, path) in paths.into_iter().enumerate() {
            let Some(sound) = path else {
                continue;
            };
            if sound.power <= 0. {
                continue;
            }
            let data = &mut frame[i * VOICE..(i + 1) * VOICE];
            data[..POINT_SIZE].copy_from_slice(&objects.point(
                view,
                terrain,
                air.eye - view.eye,
                Some(sound.position),
            ));
            data[POINT_SIZE] = sound.pitch;
            data[POINT_SIZE + 1] = sound.power;
            data[POINT_SIZE + 2] = sound.aspect;
            data[POINT_SIZE + 3] = if shock && i == 0 { sound.mach } else { 0. };
            data[POINT_SIZE + 4] = f32::from(cut);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listen(time: f32) -> Air {
        Air {
            time,
            eye: Vec3::ZERO,
            listener: Vec3::ZERO,
            speed: 340.,
            wind: Vec3::ZERO,
        }
    }

    fn passing(time: f32, speed: f32) -> Jet {
        let velocity = Vec3::X * speed;
        Jet {
            position: Vec3::Z * 68. + velocity * (time - 3.),
            velocity,
            power: 1.,
        }
    }

    #[test]
    fn subsonic_sound_trails_the_jet_and_pitch_crosses_unity_after_the_visible_pass() {
        let mut history = History::default();
        for i in 0..=360 {
            let time = i as f32 / 60.;
            let jet = passing(time, 230.);
            let ([path, reverse], shock, _) = history.solve(&listen(time), jet);
            let s = path.unwrap();
            assert!(!shock && reverse.is_none());
            let emission = time - s.position.length() / 340.;
            assert!((s.position.x - (emission - 3.) * 230.).abs() < 0.01);
            if i <= 180 {
                assert!(s.pitch > 1.);
            }
            if i == 192 {
                assert!((s.pitch - 1.).abs() < 0.01);
            }
            if i > 193 {
                assert!(s.pitch < 1.);
            }
        }
    }

    #[test]
    fn mach_cone_reaches_the_listener_once_after_closest_approach() {
        for hz in [30, 60, 120] {
            let mut history = History::default();
            let crossing = 3. + 68. * (1. / 340_f32.powi(2) - 1. / 425_f32.powi(2)).sqrt();
            let mut booms = 0;
            for i in 0..5 * hz {
                let time = i as f32 / hz as f32;
                let (paths, shock, _) = history.solve(&listen(time), passing(time, 425.));
                if time < crossing - 0.001 {
                    assert!(paths.iter().all(Option::is_none));
                }
                if time > crossing + 0.001 {
                    assert!(paths.iter().all(Option::is_some));
                }
                if shock {
                    booms += 1;
                    assert!((time - crossing).abs() <= 1.01 / hz as f32);
                }
            }
            assert_eq!(booms, 1);
        }
    }

    #[test]
    fn camera_cuts_into_the_cone_do_not_trigger_a_shock() {
        let mut history = History::default();
        let jet = passing(0., 425.);
        let (front, _, _) = history.solve(&listen(0.), jet);
        assert!(front.iter().all(Option::is_none));
        let air = Air {
            eye: Vec3::NEG_X * 1500.,
            ..listen(0.05)
        };
        let (inside, shock, cut) = history.solve(&air, passing(0.05, 425.));
        assert!(cut && !shock && inside.iter().all(Option::is_some));
    }

    #[test]
    fn matching_receiver_velocity_preserves_pitch_and_no_boom_fires_at_mach_one() {
        let mut history = History::default();
        for i in 0..300 {
            let time = i as f32 / 60.;
            let velocity = Vec3::X * (300. + time * 16.);
            let jet = Jet {
                velocity,
                power: 1.,
                position: Vec3::X * (300. * time + 8. * time * time),
            };
            let air = Air {
                eye: jet.position - Vec3::X * 100.,
                listener: velocity,
                ..listen(time)
            };
            let (paths, shock, _) = history.solve(&air, jet);
            assert!(!shock && paths[1].is_none());
            assert!((paths[0].unwrap().pitch - 1.).abs() < 0.01);
        }
    }

    #[test]
    fn wind_advects_the_front_and_a_thrust_change_arrives_after_travel() {
        let mut history = History::default();
        for i in 0..=400 {
            let time = i as f32 * 0.05;
            let air = Air {
                wind: Vec3::NEG_X * 20.,
                ..listen(time)
            };
            let jet = Jet {
                position: Vec3::X * 3600.,
                velocity: Vec3::ZERO,
                power: if time < 2. { 0.4 } else { 1. },
            };
            let s = history.solve(&air, jet).0[0].unwrap();
            if time < 11.95 {
                assert_eq!(s.power, 0.4);
            }
            if time > 12.05 {
                assert_eq!(s.power, 1.);
            }
            assert!((s.position.x - 3400.).abs() < 0.01);
        }
    }
}

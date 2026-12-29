//! Fixed-step chase rig. Keep directions and local offsets, never filtered
//! world positions (which would jump by a whole tile at the map seam).
use crate::carrier;
use crate::terrain::{FIELD_HEIGHT, FIELD_X, on_airfield};
use crate::world::{orientation, wrap};
use strata_engine::math::{Quat, Vec2, Vec3, Vec3Swizzles};

const PATH_LAG: f32 = 0.38;
const BANK_LAG: f32 = 0.23;
const BANK_FOLLOW: f32 = 0.38;
const CHASE_DISTANCE: f32 = 31.;
const CHASE_HEIGHT: f32 = 7.8;
const LOOK_AHEAD: f32 = 15.;

#[derive(Clone, Copy)]
pub struct Pose {
    pub body: Quat,
    pub velocity: Vec3,
    pub airspeed: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            body: Quat::IDENTITY,
            velocity: Vec3::NEG_Z,
            airspeed: 210.,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Sample {
    pose: Pose,
    boom: Quat,
}

#[derive(Default)]
pub struct Rig {
    pub sight: Option<Vec3>,
    previous: Sample,
    current: Sample,
    step: f32,
}

pub struct View {
    pub body: Quat,
    pub position: Vec3,
    pub eye: Vec3,
    pub look: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub tan: f32,
    velocity: Vec3,
}

fn follow(dt: f32, lag: f32) -> f32 {
    1. - (-dt / lag).exp()
}

fn turn_offset(nose: Vec3, sight: Vec3) -> f32 {
    sight.cross(nose).y.atan2(nose.xz().dot(sight.xz()))
}

fn track_direction(velocity: Vec3, nose: Vec3) -> Vec3 {
    if velocity.length_squared() < 4. {
        nose
    } else {
        velocity.normalize()
    }
}

impl Rig {
    pub fn pose(&self) -> Pose {
        self.current.pose
    }

    pub fn angular_velocity(&self) -> Vec3 {
        if self.step == 0. {
            return Vec3::ZERO;
        }
        let delta = self.current.pose.body * self.previous.pose.body.conjugate();
        let shortest = if delta.w < 0. { -delta } else { delta };
        shortest.to_scaled_axis() / self.step
    }

    pub fn advance(&mut self, dt: f32, pose: Pose) {
        self.step = dt;
        self.previous = self.current;
        let nose = pose.body * Vec3::NEG_Z;
        let track = track_direction(pose.velocity, nose);
        // The boom trails the ground track, allowing the nose to lead it in
        // a pull or slide across it in a slip. Keep some nose reference.
        let mut target = track.lerp(nose, 0.22).normalize();
        let (lag, bank_follow) = if let Some(sight) = self.sight {
            let turn = turn_offset(nose, sight).clamp(-0.65, 0.65);
            let pan = (turn - turn.clamp(-0.045, 0.045)) * 0.6;
            target = Quat::from_rotation_y(-pan) * target;
            (0.19, 0.18)
        } else {
            (PATH_LAG, BANK_FOLLOW)
        };
        let old = self.previous.boom;
        let forward = if dt == 0. {
            target
        } else {
            (old * Vec3::NEG_Z)
                .lerp(target, follow(dt, lag))
                .normalize()
        };
        // Transport the camera's up axis through vertical flight. Gradually
        // recover the horizon when the aircraft comes out of the vertical.
        let transport = Quat::from_rotation_arc(old * Vec3::NEG_Z, forward) * old;
        let up = transport * Vec3::Y;
        let horizon = Vec3::Y - forward * forward.y;
        let strength = horizon.length();
        let target_up = horizon
            .normalize_or_zero()
            .lerp(pose.body * Vec3::Y, bank_follow);
        let twist = forward.dot(up.cross(target_up)).atan2(up.dot(target_up));
        let amount = if dt == 0. {
            1.
        } else {
            follow(dt * strength, BANK_LAG)
        };
        let boom = (Quat::from_axis_angle(forward, twist * amount) * transport).normalize();
        self.current = Sample { pose, boom };
        if dt == 0. {
            self.previous = self.current;
        }
    }

    pub fn position(&self, pos: Vec3, fraction: f32) -> Vec3 {
        pos - self.current.pose.velocity * (self.step * (1. - fraction.clamp(0., 1.)))
    }

    pub fn view(&self, pos: Vec3, aspect: f32, mode: u32, fraction: f32) -> View {
        // Use the same substep time for the airframe, horizon and camera.
        let t = fraction.clamp(0., 1.);
        let a = self.previous;
        let b = self.current;
        let body = a.pose.body.slerp(b.pose.body, t);
        let velocity = a.pose.velocity.lerp(b.pose.velocity, t);
        let position = self.position(pos, t);
        let nose = body * Vec3::NEG_Z;
        let boom = a.boom.slerp(b.boom, t);
        let trail = boom * Vec3::NEG_Z;
        let vertical = boom * Vec3::Y;
        let scale = (1.45 / aspect).max(1.);
        let speed = (b.pose.airspeed - 210.) / 210.;
        let t = ((38. - position.y) / 31.).clamp(0., 1.);
        let near = t * t * (3. - 2. * t);
        let tan = match mode {
            0 => 0.45 + 0.09 * speed.clamp(-0.65, 1.) + 0.11 * near,
            4 => 0.345,
            _ => 0.45,
        };
        let (offset, look, reference) = match mode {
            // A body-fixed pilot's eye rolls all the way through inverted flight.
            1 => (body * Vec3::new(0., 1.6, -4.), nose, body * Vec3::Y),
            2 => {
                let offset = boom * Vec3::new(21., 6., 14.) * scale;
                (offset, vertical * scale - offset, vertical)
            }
            3 => {
                let offset = boom * Vec3::new(22., 6.8, -29.) * scale;
                (offset, -trail * 16. * scale - offset, vertical)
            }
            4 => {
                let mut offset = body * Vec3::new(13.8, -4.2, -12.6) * scale;
                let floor = if on_airfield(position.xz()) {
                    FIELD_HEIGHT
                } else {
                    carrier::height((position + offset).xz()).unwrap_or(0.)
                };
                offset.y = offset.y.max(floor + 1.1 - position.y);
                (
                    offset,
                    body * Vec3::new(0., -0.35, -1.9) - offset,
                    body * Vec3::Y,
                )
            }
            5 => {
                let site = carrier::SITES[carrier::nearest(position.xz())];
                let delta = carrier::relative(site, position.xz());
                let deck = Vec3::new(delta.x + 18., carrier::DECK - position.y, delta.y - 132.);
                let focus = deck * (1. - ((deck.length() - 105.) / 320.).clamp(0., 1.));
                let boom = Vec3::new(222., 142., 145.) * scale;
                (focus + boom, -boom, Vec3::Y)
            }
            _ => {
                let height = CHASE_HEIGHT - near * 5.;
                let distance = CHASE_DISTANCE + near * 2.;
                let offset = (vertical * height - trail * distance) * scale;
                let aim = track_direction(velocity, nose).lerp(nose, 0.35);
                (
                    offset,
                    (aim * LOOK_AHEAD + vertical * (2.6 - 6.3 * near)) * scale - offset,
                    vertical,
                )
            }
        };
        let eye = position + offset;
        let look = look.normalize();
        let right = look.cross(reference).normalize();
        View {
            body,
            position,
            eye,
            look,
            right,
            up: right.cross(look),
            tan,
            velocity,
        }
    }
}

impl View {
    pub fn sweep(&self, aspect: f32, cursor: Vec3, movement: Vec2) -> Vec3 {
        let nose = self.body * Vec3::NEG_Z;
        let turn = turn_offset(nose, cursor);
        let dx = movement.x * 2. * self.tan * aspect;
        let travel = (turn / (1. + turn.abs()) + dx).clamp(-0.66, 0.66);
        let heading = nose.x.atan2(-nose.z) + travel / (1. - travel.abs());
        let pitch = cursor.y.clamp(-1., 1.).asin() - movement.y * 2. * self.tan;
        orientation(heading, pitch.clamp(-1.5, 1.5), 0.) * Vec3::NEG_Z
    }

    pub fn steering_point(&self, dir: Vec3, aspect: f32) -> Vec2 {
        let offset = Vec2::new(dir.dot(self.right) / aspect, -dir.dot(self.up));
        let depth = dir.dot(self.look).max(0.001);
        let point = offset * (0.5 / (depth * self.tan));
        Vec2::splat(0.5) + point * (0.46 / point.abs().max_element().max(0.46))
    }

    pub fn aim(&self, aspect: f32, cursor: Option<Vec3>, movement: Vec2) -> Vec3 {
        let mut point = movement;
        if let Some(direction) = cursor {
            point += if direction.dot(self.look) > 0.001 {
                self.project(direction, aspect)
            } else {
                self.project(self.body * Vec3::NEG_Z, aspect)
            };
        }
        let point = point.clamp(Vec2::splat(0.025), Vec2::splat(0.975)) * 2. - Vec2::ONE;
        (self.look + (self.right * (point.x * aspect) - self.up * point.y) * self.tan).normalize()
    }

    pub fn audio_sources(&self, wheels: &[f32; 7]) -> [Vec3; 10] {
        let listener = |v: Vec3| Vec3::new(v.dot(self.right), v.dot(self.up), -v.dot(self.look));
        let center = self.position - self.eye;
        let mounted = |offset| listener(center + self.body * offset);
        let apron = Vec3::new(FIELD_X + 156., FIELD_HEIGHT + 3., 1790.) - self.eye;
        let site = carrier::SITES[carrier::nearest(self.eye.xz())];
        let deck = carrier::relative(site, self.eye.xz())
            + carrier::alignment().rotate(Vec2::new(12., 35.) - carrier::FIRST_WIRE);
        [
            listener(self.body * Vec3::Z),
            listener(center),
            mounted(Vec3::new(0., -0.85, -2.6)),
            mounted(Vec3::new(-1.04, 0., 6.97)),
            mounted(Vec3::new(1.04, 0., 6.97)),
            mounted(Vec3::new(-1.304, -2.172 + wheels[1], 1.53)),
            mounted(Vec3::new(1.304, -2.172 + wheels[2], 1.53)),
            mounted(Vec3::new(0., -2.284 + wheels[0], -4.97)),
            listener(Vec3::new(wrap(apron.x), apron.y, wrap(apron.z))),
            listener(Vec3::new(deck.x, carrier::DECK + 2. - self.eye.y, deck.y)),
        ]
    }

    // Project directions at infinity in the same camera basis as the sky.
    // Return viewport fractions, independent of device pixel ratio.
    pub(crate) fn project(&self, dir: Vec3, aspect: f32) -> Vec2 {
        let depth = dir.dot(self.look);
        if depth <= 0.001 {
            return Vec2::splat(-2.);
        }
        Vec2::splat(0.5)
            + Vec2::new(dir.dot(self.right) / aspect, -dir.dot(self.up))
                * (0.5 / (depth * self.tan))
    }

    pub fn cues(&self, aspect: f32) -> [f32; 5] {
        let nose = self.project(self.body * Vec3::NEG_Z, aspect);
        let path = self.project(self.velocity, aspect);
        let wing = self.body * Vec3::X;
        let roll = (-wing.dot(self.up)).atan2(wing.dot(self.right));
        [nose.x, nose.y, roll, path.x, path.y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chase_sweeps_past_the_frame_and_back_across_heading_wrap() {
        let mut rig = Rig::default();
        let aspect = 1.6;
        for side in [-1., 1.] {
            let body = orientation(side * 3.1, 0.05, 0.);
            let nose = body * Vec3::NEG_Z;
            rig.advance(
                0.,
                Pose {
                    body,
                    velocity: nose * 210.,
                    airspeed: 210.,
                },
            );
            let view = rig.view(Vec3::Y * 480., aspect, 0, 1.);
            let small = Vec2::new(side * 0.005, -0.005);
            let near = view.sweep(aspect, nose, small);
            let point = view.steering_point(near, aspect);
            assert!(point.abs_diff_eq(view.project(nose, aspect) + small, 0.0003));
            let swipe = Vec2::new(side * 0.44, 0.);
            let far = view.sweep(aspect, nose, swipe);
            assert!(turn_offset(nose, far) * side > std::f32::consts::FRAC_PI_2);
            let edge = view.steering_point(far, aspect);
            assert!(((edge.x - 0.5) * side - 0.46).abs() < 1e-5);
            assert!(view.sweep(aspect, far, -swipe).abs_diff_eq(nose, 1e-5));
        }
    }

    #[test]
    fn audio_tracks_the_listener_airframe_and_fixed_apron() {
        let mut rig = Rig::default();
        rig.advance(0., Pose::default());
        let start = Vec3::new(FIELD_X, FIELD_HEIGHT + 2.5, 2050.);
        let sources = |pos, mode| rig.view(pos, 1.6, mode, 1.).audio_sources(&[0.; 7]);
        let chase = sources(start, 0);
        let nose = sources(start, 1);
        let gear = sources(start, 4);
        assert!(chase[3].z < 0. && nose[3].z > 0.);
        assert!(chase[3].x < 0. && chase[4].x > 0.);
        assert!(gear[6].length() < gear[5].length() && gear[5].length() < chase[5].length());
        assert!(chase[0].dot(chase[3]) < 0. && nose[0].dot(nose[3]) > 0.);
        let moved = sources(start + Vec3::X * 1600., 0);
        assert_eq!(moved[..8], chase[..8]);
        assert!(moved[8].length() > chase[8].length() + 900.);
        let down_runway = sources(start - Vec3::Z * 1600., 0);
        for i in 0..8 {
            assert!(down_runway[i].abs_diff_eq(chase[i], 0.0001));
        }
        assert!(down_runway[8].z > 0. && chase[8].z < 0.);
        let crash_site = start - Vec3::Z * 60.;
        let mut view = rig.view(start, 1.6, 0, 1.);
        view.position = crash_site;
        assert!(view.audio_sources(&[0.; 7])[1].length() > 90.);
    }

    #[test]
    fn chase_separates_attitude_from_path() {
        let mut rig = Rig::default();
        let mut pose = Pose {
            velocity: Vec3::NEG_Z * 210.,
            ..Pose::default()
        };
        rig.advance(0., pose);
        pose.body = orientation(0.1, 0.15, 0.7);
        rig.advance(1. / 120., pose);
        let v = rig.view(Vec3::ZERO, 1.6, 0, 1.);
        let [x, y, roll, dx, dy] = v.cues(1.6);
        assert!(x > dx + 0.05 && y < dy - 0.1 && roll > 0.6);
        let pilot = rig.view(Vec3::ZERO, 1.6, 1, 1.);
        assert!(pilot.up.abs_diff_eq(pose.body * Vec3::Y, 1e-5));
        assert!(pilot.cues(1.6)[2].abs() < 1e-5);
    }

    #[test]
    fn vertical_loop_and_seam_keep_view_continuous() {
        let mut rig = Rig::default();
        let mut last = Vec3::Y;
        for i in 0..=1440 {
            let body = Quat::from_rotation_x(i as f32 * std::f32::consts::TAU / 1440.);
            let velocity = body * Vec3::NEG_Z * 210.;
            rig.advance(
                1. / 120.,
                Pose {
                    body,
                    velocity,
                    airspeed: 210.,
                },
            );
            let view = rig.view(Vec3::Z * if i < 720 { 8191. } else { -8191. }, 1.6, 0, 0.5);
            assert!(view.up.dot(last) > 0.99);
            assert!((view.eye - view.position).length() < 34.);
            assert!(view.cues(1.6).iter().all(|v| v.is_finite()));
            last = view.up;
        }
    }
}

use super::{Objects, POINT_SIZE};
use crate::{terrain::Terrain, view::View};
pub use strata_engine::audio::{Air, CHANNELS, Emitter as Jet};
use strata_engine::math::Vec3Swizzles;
pub const VOICE: usize = POINT_SIZE + 7;
#[derive(Default)]
pub struct History {
    engine: strata_engine::audio::History,
    damage: std::collections::VecDeque<(f32, f32)>,
}
impl History {
    pub fn condition(&mut self, time: f32, damage: f32) {
        if self.damage.back().is_none_or(|&(_, last)| last != damage) {
            self.damage.push_back((time, damage));
        }
        while self.damage.get(1).is_some_and(|&(t, _)| t < time - 36.) {
            self.damage.pop_front();
        }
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
        let (paths, shock, cut) = self.engine.solve(air, jet);
        if cut && let Some(latest) = self.damage.back().copied() {
            self.damage.clear();
            self.damage.push_back((f32::NEG_INFINITY, latest.1));
        }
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
            let emitted = air.time - sound.position.distance(air.eye) / air.speed;
            data[POINT_SIZE + 5] = self
                .damage
                .iter()
                .rev()
                .find(|(t, _)| *t <= emitted)
                .map_or(0., |&(_, damage)| damage);
            let height = sound.position.y;
            let sector = (sound.position.xz() / crate::world::PERIOD).round();
            if height < 38.
                && terrain.surface_in(sound.position.xz() - sector * crate::world::PERIOD, sector)
                    == 0.
            {
                data[POINT_SIZE + 6] = (1. - height / 38.).clamp(0., 1.).powi(2)
                    * (jet.velocity.length() / 220.).min(1.5);
            }
        }
        frame
    }
}

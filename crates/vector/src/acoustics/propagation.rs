use super::{Objects, POINT_SIZE};
use crate::{terrain::Terrain, view::View};
pub use strata_engine::audio::{Air, CHANNELS, Emitter as Jet};
pub const VOICE: usize = POINT_SIZE + 5;
#[derive(Default)]
pub struct History(strata_engine::audio::History);
impl History {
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
        let (paths, shock, cut) = self.0.solve(air, jet);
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

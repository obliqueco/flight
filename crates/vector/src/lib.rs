pub mod acoustics;
pub mod carrier;
mod crash;
mod ecology;
#[cfg(test)]
mod environment_tests;
mod forest;
mod game;
mod heat;
mod lens;
mod mesh;
mod rocks;
mod runoff;
mod spray;
pub mod terrain;
pub mod view;
pub mod wake;
mod water;
mod weapons;
pub mod world;

pub use game::{Game, Textures, shader};
pub use mesh::{carrier_maps, jet_maps};
use strata_engine::{
    visibility,
    world::{daylight, sea, storm},
};

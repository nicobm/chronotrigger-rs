//! `native/ct/src/world`: the overworld map, its scripts, objects, effects,
//! travel and the shared text program.

pub mod context;
pub mod dactyl;
pub mod effects;
pub mod epoch;
pub mod geometry;
pub mod lines;
pub mod main_loop;
pub mod map;
pub mod objects;
pub mod people;
pub mod script;
pub mod tables;
pub mod text;
pub mod touch;
pub mod types;

#[cfg(test)]
pub(crate) mod test_support;

pub use context::{TouchChoice, WorldCtx, NO_TARGET};
pub use tables::WorldTables;
pub use text::{TextState, TextWriter};
pub use types::WorldState;

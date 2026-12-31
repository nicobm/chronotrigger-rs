//! `native/ct/src/video`: the picture model, view, per-line values and
//! drawing. The console video registers are replaced by typed Rust state.

pub mod draw;
pub mod lines;
pub mod picture;
pub mod scenery;
pub mod view;

pub use lines::*;
pub use picture::*;
pub use view::View;

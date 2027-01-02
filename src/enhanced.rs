//! Native/enhanced modules kept separate from the SNES-original target.
//!
//! The upstream `native/ct` project adds features that were not in the 1995
//! SNES game: wide-window scenery, a pause screen and quick save, PlayStation
//! movies with their neural enhancement, mid-play language switching,
//! keyboard typing, and phone/tablet touch metadata. They are retained here
//! for later use, but the core runtime and the SNES-original ledger target do
//! not depend on them.
//!
//! The modules keep their original paths inside the crate while this module
//! gives the enhanced group a single explicit namespace without deleting the
//! work or changing the SNES-original core.

pub use crate::btlgfx::battle_language;
pub use crate::data::tables::touch_texts;
pub use crate::field::{event_movies, map_rooms, map_sides, touch as field_touch};
pub use crate::input::typing;
pub use crate::input::touch;
pub use crate::input::touch_signs;
pub use crate::input::touch_art;
pub use crate::input::touch_asked;
pub use crate::input::touch_draw;
pub use crate::input::touch_game;
pub use crate::movie;
pub use crate::pause;
pub use crate::scene::touch as scene_touch;
pub use crate::system::quick_save;
pub use crate::world::touch as world_touch;
pub use crate::video::scenery;

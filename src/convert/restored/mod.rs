//! `convert/restored`: the third script, Restored: the English one made whole
//! by the Japanese (`docs/ct/native/RESTORED.md`).
//!
//! * `ds` — the DS version's English texts
//! * `letters` — the letters of the three versions as characters
//! * `markup` — cartridge text written so that it can be read, and back again
//! * `layout` — lines and pages for the dialogue window
//! * `sources` — the three scripts side by side
//! * `decisions` — what was decided for each text
//! * `build` — the sections of `game.dat` that Restored has of its own

pub mod build;
pub mod check;
pub mod decisions;
pub mod dialogue;
pub mod ds;
pub mod layout;
pub mod letters;
pub mod lists;
pub mod manifest;
pub mod markup;
pub mod pictures;
pub mod recipe;
pub mod review;
pub mod sources;
pub mod terms;
pub mod touch;

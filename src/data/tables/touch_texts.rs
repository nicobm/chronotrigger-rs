//! Constants from `native/ct/src/data/touch_texts.h` and its small
//! `NewWords` table shape. `touch_texts_make` itself is UI text rewriting and is
//! intentionally left to the touch-controls port.

use super::field::DIALOGUE_LISTS;

/// `MENU_NOTICES`: the notice list stands in for dialogue list 26.
pub const MENU_NOTICES: usize = DIALOGUE_LISTS;
pub const TEXTS_MOST: usize = 40;
pub const BYTES_MOST: usize = 8192;

/// One replacement of words in a dialogue or menu-notice text (`NewWords`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewWords {
    pub list: u8,
    pub number: u16,
    pub from: u16,
    pub bytes: u16,
    pub words: &'static str,
}

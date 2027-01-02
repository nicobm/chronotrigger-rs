//! `native/ct/src/input`: keyboard, controller, typing and pad mapping.

pub mod controls;
pub mod pads;
pub mod touch;
pub mod touch_art;
pub mod touch_asked;
pub mod touch_draw;
pub mod touch_game;
pub mod touch_signs;
pub mod typing;

pub use controls::{ACTIONS, Action, Bindings, Controls};
pub use pads::{BUTTON_A, BUTTON_B, BUTTON_DOWN, BUTTON_L, BUTTON_LEFT, BUTTON_R, BUTTON_RIGHT, BUTTON_SELECT, BUTTON_START, BUTTON_UP, BUTTON_X, BUTTON_Y, Buttons, PadsState};

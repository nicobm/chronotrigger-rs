//! `native/ct/src/input/pads.c`: the game's pad buttons derived from the
//! player's controls and touch state.

use crate::input::controls::{ACTION_PAUSE, ACTIONS, Action, Controls};
use crate::input::touch::TouchState;
use crate::input::typing::TypingState;

pub type Buttons = u16;

pub const BUTTON_R: Buttons = 0x0010;
pub const BUTTON_L: Buttons = 0x0020;
pub const BUTTON_X: Buttons = 0x0040;
pub const BUTTON_A: Buttons = 0x0080;
pub const BUTTON_RIGHT: Buttons = 0x0100;
pub const BUTTON_LEFT: Buttons = 0x0200;
pub const BUTTON_DOWN: Buttons = 0x0400;
pub const BUTTON_UP: Buttons = 0x0800;
pub const BUTTON_START: Buttons = 0x1000;
pub const BUTTON_SELECT: Buttons = 0x2000;
pub const BUTTON_Y: Buttons = 0x4000;
pub const BUTTON_B: Buttons = 0x8000;
pub const BUTTONS_DIRECTIONS: Buttons = 0x0F00;
pub const BUTTONS_ALL: Buttons = 0xFFF0;

const ACTION_BUTTONS: [Buttons; ACTIONS] = [
    BUTTON_UP,
    BUTTON_DOWN,
    BUTTON_LEFT,
    BUTTON_RIGHT,
    BUTTON_A,
    BUTTON_B,
    BUTTON_X,
    BUTTON_Y,
    BUTTON_L,
    BUTTON_R,
    BUTTON_SELECT,
    0,
];

/// The pad's mapping from actions to buttons (`action_buttons`).
pub fn action_button(action: Action) -> Buttons {
    ACTION_BUTTONS.get(action.index()).copied().unwrap_or(0)
}

fn one_way(mut both: Buttons) -> Buttons {
    if both & (BUTTON_LEFT | BUTTON_RIGHT) == (BUTTON_LEFT | BUTTON_RIGHT) {
        both &= !(BUTTON_LEFT | BUTTON_RIGHT);
    }
    if both & (BUTTON_UP | BUTTON_DOWN) == (BUTTON_UP | BUTTON_DOWN) {
        both &= !(BUTTON_UP | BUTTON_DOWN);
    }
    both
}

fn buttons_of(actions: u16, typing: &TypingState) -> Buttons {
    let mut of = 0;
    for action in 0..ACTIONS {
        if actions >> action & 1 != 0 {
            of |= ACTION_BUTTONS.get(action).copied().unwrap_or(0);
        }
    }
    let typing_on = typing.on();
    if (typing_on && actions >> ACTION_PAUSE & 1 != 0)
        || ((of & BUTTON_SELECT) != 0 && (typing_on || (of & BUTTON_B) != 0))
    {
        of |= BUTTON_START;
    }
    one_way(of)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadButtons {
    pub held: Buttons,
    pub pressed: Buttons,
    pub repeating: Buttons,
    pub before: Buttons,
    pub bare: Buttons,
}

#[derive(Clone, Debug, Default)]
pub struct PadsState {
    held: Buttons,
    touched: Buttons,
    pub buttons: PadButtons,
}

impl PadsState {
    pub fn read(&mut self, controls: &Controls, touch: &TouchState, typing: &TypingState) {
        self.held = buttons_of(controls.held(), typing);
        self.touched = one_way(touch.held());
        if self.touched & BUTTONS_DIRECTIONS != 0 {
            self.held &= !BUTTONS_DIRECTIONS;
        }
    }

    #[must_use]
    pub fn pad_buttons(&self, pad: usize) -> Buttons {
        if pad == 0 { self.held } else { 0 }
    }

    #[must_use]
    pub fn pad_touched(&self, pad: usize) -> Buttons {
        if pad == 0 { self.touched } else { 0 }
    }

    #[must_use]
    pub fn pad_held(&self, pad: usize) -> Buttons {
        self.pad_buttons(pad) | self.pad_touched(pad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_directions_cancel_and_typing_maps_select_to_start() {
        assert_eq!(one_way(BUTTON_LEFT | BUTTON_RIGHT | BUTTON_UP), BUTTON_UP);
        assert_eq!(one_way(BUTTON_UP | BUTTON_DOWN), 0);
        let mut typing = TypingState::default();
        // Hold typing on via next(): asked lasts four updates.
        let _ = typing.next_letter();
        assert!(typing.on());
        let maps = buttons_of(1 << Action::Map.index(), &typing);
        assert_eq!(maps & BUTTON_SELECT, BUTTON_SELECT);
        assert_eq!(maps & BUTTON_START, BUTTON_START);
        assert_eq!(buttons_of(1 << Action::Confirm.index(), &typing), BUTTON_A);
    }

    #[test]
    fn action_button_table_matches_pads_h() {
        assert_eq!(action_button(Action::Up), BUTTON_UP);
        assert_eq!(action_button(Action::Pause), 0);
    }
}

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
    BUTTON_START,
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

/// `WORK_CONFIRM`, `WORK_MENU`, `WORK_CANCEL`, `WORK_DASH`, `WORK_EXCHANGE`,
/// `WORK_MAP`, `WORK_PAGE_UP`, `WORK_PAGE_DOWN` in menus.
pub const WORK_CONFIRM: Buttons = BUTTON_A;
pub const WORK_MENU: Buttons = BUTTON_X;
pub const WORK_CANCEL: Buttons = BUTTON_B;
pub const WORK_DASH: Buttons = BUTTON_START;
pub const WORK_EXCHANGE: Buttons = BUTTON_Y;
pub const WORK_MAP: Buttons = BUTTON_SELECT;
pub const WORK_PAGE_UP: Buttons = BUTTON_R;
pub const WORK_PAGE_DOWN: Buttons = BUTTON_L;

/// The default in-game button layout (`first_layout` in `menu/memory_setup.c`),
/// in the format of `game.settings.buttons`.
pub const FIRST_LAYOUT: [u8; 8] = [0x80, 0x08, 0x40, 0x08, 0x02, 0x04, 0x10, 0x20];

const WORKS: [Buttons; 8] = [
    WORK_CONFIRM,
    WORK_CANCEL,
    WORK_MENU,
    WORK_DASH,
    WORK_MAP,
    WORK_EXCHANGE,
    WORK_PAGE_UP,
    WORK_PAGE_DOWN,
];

fn button_of(setting: u8) -> Buttons {
    const UPPER: u8 = 0xF0;
    const LOWER: u8 = 0x0F;
    const LOWER_ON_PAD: u32 = 12;
    Buttons::from(setting & UPPER)
        | (Buttons::from(setting & LOWER) << LOWER_ON_PAD)
}

/// `MenuTranslateWord`: turns buttons into the menu works a layout gives them;
/// directions stay as they are.
#[must_use]
pub fn menu_translate_word(held: Buttons, layout: &[u8; 8]) -> Buttons {
    let mut done = held & BUTTONS_DIRECTIONS;
    for (work, &setting) in WORKS.iter().zip(layout) {
        let wanted = button_of(setting);
        if wanted != 0 && (held & wanted) == wanted {
            done |= work;
        }
    }
    done
}

/// The state of `menu/frame_interrupt.c` pad reading (`MenuReadJoypad`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuPadState {
    pub pad_now: Buttons,
    pub pad_new: Buttons,
    pub pad_again: Buttons,
    pub frame_count: u8,
    pub repeat_afresh: bool,
    pub leave_button_held: bool,
    pub button_repeat_wait: u8,
    pub button_repeat_next: u8,
    pub repeat_stage: u8,
}

impl MenuPadState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            button_repeat_wait: 1,
            button_repeat_next: 1,
            repeat_stage: 1,
            ..Self::default()
        }
    }

    /// `MenuReadJoypad`: updates `buttons` from the pad and the game's
    /// settings layout. Touch controls are empty on the desktop target.
    pub fn read_joypad(
        &mut self,
        pads: &PadsState,
        layout: &[u8; 8],
        buttons: &mut PadButtons,
    ) {
        let before = self.pad_now;
        let mut again = false;
        self.pad_now = pads.pad_held(0);
        self.pad_new = self.pad_now & !before;
        if (self.pad_now & before) == 0 {
            self.button_repeat_wait = self.button_repeat_next;
        } else {
            self.button_repeat_wait = self.button_repeat_wait.saturating_sub(1);
            if self.button_repeat_wait == 0 {
                again = true;
                self.button_repeat_wait = self.button_repeat_next;
            }
        }
        self.pad_again = if again { self.pad_now } else { self.pad_new };
        buttons.bare = self.pad_now;
        buttons.before = buttons.held;
        buttons.held = menu_translate_word(pads.pad_buttons(0), layout)
            | menu_translate_word(pads.pad_touched(0), &FIRST_LAYOUT);
        buttons.pressed = buttons.held & !buttons.before;
        buttons.repeating = if again {
            buttons.held
        } else {
            buttons.pressed
        };
    }

    /// `MenuFrameInput`: reads the pad and handles held-button repeat and the
    /// Start+Cancel leave gesture.
    pub fn frame_input(&mut self, pads: &PadsState, layout: &[u8; 8], buttons: &mut PadButtons) {
        const REPEAT_WAITS: [u8; 2] = [5, 32];
        if self.repeat_afresh {
            self.button_repeat_next = 1;
            self.button_repeat_wait = 1;
        }
        self.read_joypad(pads, layout, buttons);
        if (self.pad_now & !BUTTON_START) == 0 {
            self.repeat_stage = 1;
        } else if self.pad_again != 0 {
            self.repeat_stage = self.repeat_stage.saturating_sub(1);
        }
        self.button_repeat_next = REPEAT_WAITS
            .get(usize::from(self.repeat_stage))
            .copied()
            .unwrap_or(1);
        self.repeat_afresh = false;
        if (self.pad_now & BUTTON_START) != 0 && (buttons.held & WORK_CANCEL) != 0 {
            self.leave_button_held = true;
        }
    }

    /// `MenuFrameWork`: what the menus do before their tasks have their turns:
    /// the pad, the playing clock and the effect pause count.
    pub fn frame_work(
        &mut self,
        pads: &PadsState,
        layout: &[u8; 8],
        buttons: &mut PadButtons,
        game: &mut crate::system::game::Game,
        play_time_stopped: bool,
        effect_pause: &mut u8,
    ) {
        self.frame_count = self.frame_count.wrapping_add(1);
        self.frame_input(pads, layout, buttons);
        crate::system::game::play_time_goes_on(game, play_time_stopped);
        if *effect_pause != 0 {
            *effect_pause -= 1;
        }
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
    fn menu_layout_translates_confirm_and_directions() {
        let held = BUTTON_A | BUTTON_UP;
        let out = menu_translate_word(held, &FIRST_LAYOUT);
        assert_eq!(out & WORK_CONFIRM, WORK_CONFIRM);
        assert_eq!(out & (BUTTON_UP | BUTTON_DOWN), BUTTON_UP);
        // FIRST_LAYOUT confirm is A (0x80); no other work is triggered by A.
        assert_eq!(out & WORK_CANCEL, 0);
        assert_eq!(button_of(0x80), BUTTON_A);
    }

    #[test]
    fn action_button_table_matches_pads_h() {
        assert_eq!(action_button(Action::Up), BUTTON_UP);
        assert_eq!(action_button(Action::Pause), BUTTON_START);
    }

    #[test]
    fn menu_frame_work_counts_frame_clock_and_effect_pause() {
        let mut state = MenuPadState::new();
        let pads = PadsState::default();
        let mut buttons = PadButtons::default();
        let mut game = crate::system::game::Game::default();
        game.time.frames = 59;
        let mut pause = 2;
        state.frame_work(
            &pads,
            &FIRST_LAYOUT,
            &mut buttons,
            &mut game,
            false,
            &mut pause,
        );
        assert_eq!(state.frame_count, 1);
        assert_eq!(game.time.frames, 0);
        assert_eq!(game.time.seconds, 1);
        assert_eq!(pause, 1);
        state.repeat_afresh = true;
        state.frame_work(
            &pads,
            &FIRST_LAYOUT,
            &mut buttons,
            &mut game,
            true,
            &mut pause,
        );
        assert_eq!(state.frame_count, 2);
        assert_eq!(game.time.frames, 0);
        assert_eq!(state.button_repeat_wait, 1);
        assert_eq!(pause, 0);
    }
}

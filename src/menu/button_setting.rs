//! `button_setting.c`: the player's own buttons on the settings screen:
//! giving buttons to commands, and showing the layout.

use crate::data::tables::CHARACTERS;
use crate::input::BUTTON_START;
use crate::menu::settings_screen::SettingsHost;
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_at, menu_cell, menu_show, MenuPart, MenuState, FIRST_LAYOUT, GOES_RIGHT,
    LETTER_BLANK, MENU_ROW, PRESSED_DOWN, PRESSED_UP,
};
use crate::system::game::Game;

pub const BUTTON_FOR_CONFIRM: usize = 0;
pub const BUTTON_FOR_CANCEL: usize = 1;
pub const BUTTON_FOR_MENU: usize = 2;
pub const BUTTON_FOR_DASH: usize = 3;
pub const BUTTON_FOR_MAP: usize = 4;
pub const BUTTON_FOR_WARP: usize = 5;
pub const BUTTON_FOR_PAGE_UP: usize = 6;
pub const BUTTON_FOR_PAGE_DOWN: usize = 7;
pub const PAD_ACTIONS: usize = 8;
pub const PLACE_FIRST_BUTTON: u8 = 15;
pub const PLACE_LAST_BUTTON: u8 = 20;
pub const LAYOUT_A: u8 = 0x80;
pub const LAYOUT_X: u8 = 0x40;
pub const LAYOUT_L: u8 = 0x20;
pub const LAYOUT_R: u8 = 0x10;
pub const LAYOUT_B: u8 = 0x08;
pub const LAYOUT_Y: u8 = 0x04;
pub const LAYOUT_SELECT: u8 = 0x02;
pub const LAYOUT_START: u8 = 0x01;
const COMMANDS_SHOWN: usize = (PLACE_LAST_BUTTON - PLACE_FIRST_BUTTON + 1) as usize;
const LETTERS_COLUMN: usize = 26;
const LETTERS_ROW: usize = 13;

fn letter_place(command: usize) -> u16 {
    menu_at(0, LETTERS_COLUMN, LETTERS_ROW + 2 * command)
}

fn blank() -> crate::video::lines::Cell {
    menu_cell(u16::from(LETTER_BLANK), 0)
}

/// `MenuButtonLetter`: finds the letter of a button.
pub fn menu_button_letter(button: u8, jp: bool) -> crate::video::lines::Cell {
    const BITS: [u8; 7] = [
        LAYOUT_A,
        LAYOUT_X,
        LAYOUT_L,
        LAYOUT_R,
        LAYOUT_B,
        LAYOUT_Y,
        LAYOUT_SELECT,
    ];
    const ENGLISH: [u8; 7] = [0xA0, 0xB7, 0xAB, 0xB1, 0xA1, 0xB8, 0xB2];
    const JAPANESE: [u8; 7] = [0xF1, 0x3E, 0xF4, 0xF5, 0xF2, 0xF3, 0x3F];
    for (n, &bit) in BITS.iter().enumerate() {
        if button & bit != 0 {
            return menu_cell(u16::from(if jp { JAPANESE[n] } else { ENGLISH[n] }), 0);
        }
    }
    blank()
}

/// `MenuButtonsWrite`: writes the button of each of the first six commands on
/// the settings screen, and blanks behind it. Where the screen has no buttons
/// it writes nothing.
pub fn menu_buttons_write(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    can_change: bool,
) {
    if !can_change {
        return;
    }
    for (command, &button) in game
        .settings
        .buttons
        .iter()
        .take(COMMANDS_SHOWN)
        .enumerate()
    {
        let at = letter_place(command);
        let cell = menu_button_letter(button, text.jp);
        if let Some(slot) = state.cell_mut(at) {
            *slot = cell;
        }
        for offset in [1u16, 2] {
            if let Some(slot) = state.cell_mut(at.wrapping_add(offset)) {
                *slot = blank();
            }
        }
    }
}

/// `MenuButtonsWriteChange`: shows what a change of buttons would do.
fn menu_buttons_write_change(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    new_layout: &[u8; PAD_ACTIONS],
    under_hand: u8,
) {
    const ARROW: u16 = 0x31;
    for command in 0..COMMANDS_SHOWN {
        let at = letter_place(command);
        let changed = command == usize::from(under_hand)
            || new_layout[command] != game.settings.own_layout[command];
        if let Some(slot) = state.cell_mut(at.wrapping_add(1)) {
            *slot = if changed { menu_cell(ARROW, 0) } else { blank() };
        }
        if let Some(slot) = state.cell_mut(at.wrapping_add(2)) {
            *slot = if changed {
                menu_button_letter(new_layout[command], text.jp)
            } else {
                blank()
            };
        }
    }
}

/// `MenuButtonsShow`, `MenuButtonsPutInForce`: makes the game use the
/// standard buttons, or the player's own if that is set, and shows them.
pub fn menu_buttons_show(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    can_change: bool,
) {
    game.settings.buttons = if game.settings.own_buttons {
        game.settings.own_layout
    } else {
        FIRST_LAYOUT
    };
    menu_buttons_write(state, text, game, can_change);
}

/// `MenuButtonsSet`, `MenuButtonsSwap`: sets a command's button and takes it
/// from the commands that may not share it.
fn menu_buttons_set(
    new_layout: &mut [u8; PAD_ACTIONS],
    game: &Game,
    command: usize,
    button: u8,
    mut other: u8,
) -> u8 {
    const RIVAL: fn(usize) -> u8 = |action| 1u8 << action;
    let rivals: [u8; PAD_ACTIONS] = [
        !RIVAL(BUTTON_FOR_CONFIRM),
        !(RIVAL(BUTTON_FOR_CANCEL) | RIVAL(BUTTON_FOR_DASH)),
        RIVAL(BUTTON_FOR_CONFIRM)
            | RIVAL(BUTTON_FOR_CANCEL)
            | RIVAL(BUTTON_FOR_DASH)
            | RIVAL(BUTTON_FOR_MAP)
            | RIVAL(BUTTON_FOR_WARP),
        RIVAL(BUTTON_FOR_CONFIRM) | RIVAL(BUTTON_FOR_MENU) | RIVAL(BUTTON_FOR_WARP),
        RIVAL(BUTTON_FOR_CONFIRM)
            | RIVAL(BUTTON_FOR_CANCEL)
            | RIVAL(BUTTON_FOR_MENU)
            | RIVAL(BUTTON_FOR_WARP),
        RIVAL(BUTTON_FOR_CONFIRM)
            | RIVAL(BUTTON_FOR_CANCEL)
            | RIVAL(BUTTON_FOR_MENU)
            | RIVAL(BUTTON_FOR_DASH)
            | RIVAL(BUTTON_FOR_MAP),
        RIVAL(BUTTON_FOR_CONFIRM) | RIVAL(BUTTON_FOR_CANCEL) | RIVAL(BUTTON_FOR_PAGE_DOWN),
        RIVAL(BUTTON_FOR_CONFIRM) | RIVAL(BUTTON_FOR_CANCEL) | RIVAL(BUTTON_FOR_PAGE_UP),
    ];
    let old = game.settings.buttons[command];
    new_layout[command] = button;
    for n in (0..PAD_ACTIONS).rev() {
        if (rivals[command] >> n) & 1 != 0 && new_layout[n] == button {
            new_layout[n] = old;
            other = n as u8;
        }
    }
    other
}

/// `MenuButtonsShoulders`: settles which commands have the two shoulder
/// buttons after a change.
fn menu_buttons_shoulders(new_layout: &mut [u8; PAD_ACTIONS]) {
    let taken = new_layout[BUTTON_FOR_CONFIRM] | new_layout[BUTTON_FOR_CANCEL];
    if new_layout[BUTTON_FOR_PAGE_DOWN] == LAYOUT_R {
        new_layout[BUTTON_FOR_PAGE_DOWN] = new_layout[BUTTON_FOR_PAGE_UP];
    }
    if taken & LAYOUT_R == 0 {
        new_layout[BUTTON_FOR_PAGE_UP] = LAYOUT_R;
    }
    if new_layout[BUTTON_FOR_PAGE_UP] == LAYOUT_L {
        new_layout[BUTTON_FOR_PAGE_UP] = new_layout[BUTTON_FOR_PAGE_DOWN];
    }
    if taken & LAYOUT_L == 0 {
        new_layout[BUTTON_FOR_PAGE_DOWN] = LAYOUT_L;
    }
}

/// `MenuButtonsGive`: gives a button to the command under the hand and swaps
/// it with the command that had it.
fn menu_buttons_give(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    new_layout: &mut [u8; PAD_ACTIONS],
    command: u8,
    button: u8,
) {
    *new_layout = game.settings.own_layout;
    let other = menu_buttons_set(
        new_layout,
        game,
        usize::from(command),
        button,
        BUTTON_FOR_CONFIRM as u8,
    );
    let second_button = new_layout[usize::from(other)];
    let _ = menu_buttons_set(
        new_layout,
        game,
        usize::from(other),
        second_button,
        other,
    );
    menu_buttons_shoulders(new_layout);
    menu_buttons_write_change(state, text, game, new_layout, command);
}

fn next_button(button: u8) -> u8 {
    const ROUND: [u8; 7] = [
        LAYOUT_A,
        LAYOUT_B,
        LAYOUT_X,
        LAYOUT_Y,
        LAYOUT_R,
        LAYOUT_L,
        LAYOUT_SELECT,
    ];
    for (n, &candidate) in ROUND.iter().enumerate() {
        if candidate & button != 0 {
            return ROUND[(n + 1) % ROUND.len()];
        }
    }
    0
}

/// `MenuButtonsStep`: while the player's own buttons are set: changes the
/// button of the command under the hand.
pub fn menu_buttons_step(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    new_layout: &mut [u8; PAD_ACTIONS],
    can_change: bool,
    host: &mut dyn SettingsHost,
) {
    let command = state
        .cursor
        .menu_cursor
        .wrapping_sub(PLACE_FIRST_BUTTON);
    if state.pad_new & BUTTON_START != 0 {
        host.menu_cursor_sound(state);
        game.settings.own_layout = FIRST_LAYOUT;
        *new_layout = FIRST_LAYOUT;
        menu_buttons_show(state, text, game, can_change);
    } else if state.cursor.pressed_directions & (PRESSED_UP | PRESSED_DOWN) != 0 {
        host.menu_cursor_sound(state);
        game.settings.own_layout = *new_layout;
        menu_buttons_show(state, text, game, can_change);
    }
    if state.cursor.direction_number == GOES_RIGHT && usize::from(command) < COMMANDS_SHOWN {
        let button = next_button(new_layout[usize::from(command)]);
        if button != 0 {
            menu_buttons_give(state, text, game, new_layout, command, button);
            host.menu_cursor_sound(state);
        }
    }
    menu_show(state, MenuPart::Layer1Text, text.jp);
    let _ = (CHARACTERS, MENU_ROW);
}

#[cfg(test)]
mod tests {
    use crate::video::picture::Picture;
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::{MenuState, PRESSED_DOWN};
    use crate::video::picture::VideoResources;

    struct Host;
    impl SettingsHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_setting_text_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState) {}
        fn menu_settings_load_window(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _resources: &mut VideoResources, _picture: &mut Picture) {}
        fn menu_sound_mono(&mut self, _state: &mut MenuState, _mono: bool) {}
    }

    #[test]
    fn buttons_write_change_and_step_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let text = MenuTextState::default();
        let mut game = Game::default();
        game.settings.buttons = FIRST_LAYOUT;
        let mut host = Host;
        menu_buttons_write(&mut state, &text, &game, true);
        assert_eq!(state.cell(menu_at(0, 26, 13)).tile as u8, 0xA0);
        let mut layout = game.settings.own_layout;
        game.settings.own_layout = FIRST_LAYOUT;
        let other = menu_buttons_set(&mut layout, &game, 0, LAYOUT_B, 0);
        assert_eq!(other, BUTTON_FOR_CONFIRM as u8);
        assert_eq!(layout[0], LAYOUT_B);
        menu_buttons_shoulders(&mut layout);
        assert_eq!(layout[6], LAYOUT_R);
        assert_eq!(layout[7], LAYOUT_L);
        state.pad_new = BUTTON_START;
        state.cursor.direction_number = crate::menu::GOES_LEFT;
        state.cursor.menu_cursor = PLACE_FIRST_BUTTON;
        menu_buttons_step(&mut state, &text, &mut game, &mut layout, true, &mut host);
        assert_eq!(game.settings.own_layout, FIRST_LAYOUT);
        state.pad_new = 0;
        state.cursor.direction_number = GOES_RIGHT;
        state.cursor.pressed_directions = PRESSED_DOWN;
        menu_buttons_step(&mut state, &text, &mut game, &mut layout, true, &mut host);
        assert_eq!(game.settings.own_layout, FIRST_LAYOUT);
        assert_eq!(layout[0], LAYOUT_B);
    }
}

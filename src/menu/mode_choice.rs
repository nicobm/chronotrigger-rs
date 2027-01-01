//! `mode_choice.c`: the choice of the battle mode at the beginning of a new
//! game, active or waiting: its screen, the hand and the text about each mode.
//! It comes before the screen for the first name.

use crate::menu::picture_transfers::menu_build_window_shading;
use crate::menu::picture_fade::menu_fade_out;
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_at, menu_colours, menu_show, MenuPart, MenuState, MENU_CONFIRM, MENU_ROW,
    SLOT_BAR, SLOT_FIGURES, SLOT_SECOND_HAND, SLOT_TEXT, TILES_MODE,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::video::picture::Picture;

const CHOICE_ACTIVE: u8 = 0;
const CHOICE_WAIT: u8 = 1;
const NOTICE_FIRST_MODE: u8 = 1;
const MODE_TILES: u16 = 48;
const FIRST_ASKED_FOR: u16 = 0x180;
const LINES_SHADING: u8 = 0;
const LINES_LETTERS: u8 = 2;

/// What the mode screen asks of the commands, buttons, help and tasks.
pub trait ModeHost {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        list: usize,
    );
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    #[allow(clippy::too_many_arguments)]
    fn menu_help_start(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        number: u8,
        column: u8,
        row: u8,
        rows: u8,
        seen_row: u8,
        speed: u8,
    );
    fn menu_tasks_stop(&mut self, slots: u16);
}

fn own_tiles(state: &mut MenuState) {
    const ROWS: usize = 8;
    for row in 0..ROWS {
        for column in 0..MENU_ROW {
            let at = menu_at(1, column, row);
            if let Some(cell) = state.cell_mut(at)
                && cell.tile >= FIRST_ASKED_FOR
                && cell.tile < FIRST_ASKED_FOR + MODE_TILES
            {
                cell.tile = TILES_MODE + cell.tile - FIRST_ASKED_FOR;
            }
        }
    }
}

/// `MenuModeDraw`: draws the screen of a new game in which the battle mode
/// is chosen.
pub fn menu_mode_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    picture: &mut Picture,
    mode_colours: &[u16],
    host: &mut dyn ModeHost,
) {
    const COLOURS: usize = 64;
    const COLOUR_COUNT: usize = 16;
    const HELP_SCROLL: i16 = 1;
    state.cursor.menu_cursor = CHOICE_ACTIVE;
    text.help_text_shown = 0;
    host.menu_commands_run(state, text, 60);
    own_tiles(state);
    menu_build_window_shading(state);
    menu_colours(
        picture,
        COLOURS,
        mode_colours.get(..COLOUR_COUNT).unwrap_or(&[]),
    );
    picture.layer[2].scroll_y = HELP_SCROLL;
    state.lines_on = (1 << LINES_SHADING) | (1 << LINES_LETTERS);
    menu_show(state, MenuPart::Layer1, text.jp);
    menu_show(state, MenuPart::Layer2, text.jp);
}

fn menu_mode_explain(state: &mut MenuState, text: &mut MenuTextState, host: &mut dyn ModeHost) {
    const COLUMN: usize = 4;
    const ROWS: u8 = 8;
    const SEEN_ROW: u8 = 17;
    const LETTERS_A_FRAME: u8 = 2;
    let notice = NOTICE_FIRST_MODE + state.cursor.menu_cursor;
    if notice != text.help_text_shown {
        text.help_text_shown = notice;
        text.help_speed = LETTERS_A_FRAME;
        host.menu_help_start(
            state,
            text,
            notice,
            COLUMN as u8,
            0,
            ROWS,
            SEEN_ROW,
            text.help_speed,
        );
        text.help_speed = 1;
    }
}

/// `MenuModeStep`: the step of a new game in which the battle mode is chosen:
/// active or waiting.
pub fn menu_mode_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn ModeHost,
) -> Flow {
    const CHOOSE: u16 = 0;
    const DARKER: u16 = 1;
    const STEP_NAME: u8 = 3;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSE {
        host.menu_read_buttons(state);
        menu_mode_explain(state, text, host);
        if state.cursor.menu_buttons & MENU_CONFIRM == 0 {
            if state.cursor.cursor_before != state.cursor.menu_cursor {
                host.menu_cursor_sound(state);
            }
            return chain.leave(at, keep, flow_done());
        }
        game.settings.active_mode = state.cursor.menu_cursor == CHOICE_ACTIVE;
        state.menu_step = STEP_NAME;
        let slots = (1u16 << SLOT_TEXT)
            | (1u16 << SLOT_BAR)
            | (1u16 << SLOT_FIGURES)
            | (1u16 << SLOT_SECOND_HAND);
        host.menu_tasks_stop(slots);
        at = DARKER;
    }
    let flow = if menu_fade_out(chain, picture) == Flow::Waits {
        flow_wait()
    } else {
        flow_done()
    };
    let _ = CHOICE_WAIT;
    chain.leave(at, keep, flow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::{MenuState, MENU_CONFIRM};
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        helped: Vec<(u8, u8, u8, u8, u8, u8)>,
        stopped: Vec<u16>,
    }
    impl ModeHost for Host {
        fn menu_commands_run(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            list: usize,
        ) {
            self.commands.push(list);
        }
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = MENU_CONFIRM;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_help_start(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            text: u8,
            column: u8,
            row: u8,
            rows: u8,
            seen_row: u8,
            speed: u8,
        ) {
            self.helped.push((text, column, row, rows, seen_row, speed));
        }
        fn menu_tasks_stop(&mut self, slots: u16) {
            self.stopped.push(slots);
        }
    }

    #[test]
    fn mode_draw_explain_and_step_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut picture = Picture::new();
        let mut game = Game::default();
        let colours = [0x1234u16; 16];
        let mut host = Host {
            commands: Vec::new(),
            helped: Vec::new(),
            stopped: Vec::new(),
        };
        menu_mode_draw(&mut state, &mut text, &mut picture, &colours, &mut host);
        assert_eq!(host.commands, vec![60]);
        assert_eq!(picture.colours[64], 0x1234);
        assert_eq!(state.cursor.menu_cursor, CHOICE_ACTIVE);
        if let Some(cell) = state.cell_mut(menu_at(1, 0, 0)) {
            cell.tile = 0x180;
        }
        let mut chain = FlowChain::new();
        let flow = menu_mode_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut host,
        );
        assert_eq!(flow, Flow::Waits);
        assert!(game.settings.active_mode);
        assert_eq!(state.menu_step, 3);
        assert!(!host.helped.is_empty());
        assert_eq!(host.stopped.len(), 1);
        let flow = menu_mode_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
    }
}

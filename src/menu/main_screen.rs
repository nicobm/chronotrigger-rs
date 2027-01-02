//! `main_screen.c`: the first screen of the menu: its six choices, and the
//! panel of each before it is opened.

use crate::video::picture::VideoResources;
use crate::menu::pad_cursor::menu_sprite_show;
use crate::menu::picture_transfers::menu_lines_put;
use crate::menu::text_codes::MenuTextState;
use crate::menu::text_numbers::menu_time_write;
use crate::menu::{
    menu_at, menu_cell, menu_colours, menu_show, MenuPart, MenuState, LOOK_FIRST_PALETTE,
    LOOK_HFLIP, LOOK_IN_FRONT, LOOK_VFLIP, MENU_ROW, SLOT_BAR, SLOT_FIGURES,
    SLOT_SECOND_HAND, SLOT_TEXT, SPRITES_CHOICES, SPRITE_TILE_ARROW,
};
use crate::system::flow::{flow_done, Flow};
use crate::system::game::Game;
use crate::video::picture::Picture;

pub const MAIN_CHOICES: u8 = 6;
const CHOICE_EQUIPMENT: u8 = 0;
const SCREEN_MAIN: u8 = 0;
const SCREEN_LEAVE: u8 = 15;
const PANEL_TASKS: u8 = (1 << SLOT_TEXT)
    | (1 << SLOT_BAR)
    | (1 << SLOT_FIGURES)
    | (1 << SLOT_SECOND_HAND);
const PICTURE_DOTS: i32 = 16;
const PICTURES_LEFT: i32 = 0x50;
const PICTURES_TOP: i32 = 0x70;
const PICTURE_PALETTE: u8 = 1;
const MARK_PALETTE: u8 = 7;
const PALETTE_COLOURS: usize = 16;
const SPRITE_COLOURS: usize = 128;
const MEMBERS_IN_SIGHT: u8 = 3;
const LINES_SHADING: u8 = 0;
const EDGES_LINE: u8 = 1;
const BELOW_PICTURE: u8 = 227;

/// The colours the main choices draw with.
pub struct MainColours<'a> {
    pub dull_choice: &'a [u16],
    pub choice: &'a [[u16; 8]],
    pub edge: &'a [u16],
}

/// What the main screen asks of the panels, commands and cursor.
pub trait MainHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_task_stop(&mut self, slots: u8);
    fn menu_start_fade_in(&mut self, state: &mut MenuState);
    fn menu_show_panel(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
        resources: &mut VideoResources,
        choice: u8,
    );
    fn menu_return_panel(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
        choice: u8,
    );
}

fn menu_place_choices(state: &mut MenuState, picture: &mut Picture, colours: &MainColours<'_>) {
    const FIRST_TILE: u16 = 4;
    const TILES_WIDE: u16 = 2;
    const BRIGHT: u16 = 0x20;
    let below = MAIN_CHOICES;
    let above = MAIN_CHOICES + 1;
    let x = PICTURES_LEFT + i32::from(state.main_choice) * PICTURE_DOTS + 1;
    let look = LOOK_IN_FRONT | (MARK_PALETTE * LOOK_FIRST_PALETTE);
    for choice in 0..MAIN_CHOICES {
        let tile = FIRST_TILE
            + u16::from(choice) * TILES_WIDE
            + if choice == state.main_choice { BRIGHT } else { 0 };
        menu_sprite_show(
            picture,
            usize::from(SPRITES_CHOICES + choice),
            PICTURES_LEFT + i32::from(choice) * PICTURE_DOTS,
            PICTURES_TOP,
            tile,
            LOOK_IN_FRONT | (PICTURE_PALETTE * LOOK_FIRST_PALETTE),
        );
    }
    menu_sprite_show(
        picture,
        usize::from(SPRITES_CHOICES + below),
        x,
        PICTURES_TOP + PICTURE_DOTS,
        SPRITE_TILE_ARROW,
        look,
    );
    menu_sprite_show(
        picture,
        usize::from(SPRITES_CHOICES + above),
        x,
        PICTURES_TOP - PICTURE_DOTS,
        SPRITE_TILE_ARROW,
        look | LOOK_VFLIP,
    );
    let edge_start = SPRITE_COLOURS
        + (usize::from(MARK_PALETTE) + 1) * PALETTE_COLOURS
        - 3;
    menu_colours(picture, edge_start, colours.edge.get(..3).unwrap_or(&[]));
}

fn menu_draw_choices(
    state: &mut MenuState,
    text: &mut MenuTextState,
    picture: &mut Picture,
    colours: &MainColours<'_>,
    host: &mut dyn MainHost,
) {
    let colours_start = SPRITE_COLOURS + usize::from(PICTURE_PALETTE) * PALETTE_COLOURS;
    host.menu_commands_run(state, text, 0);
    state.lines_on |= (1 << LINES_SHADING) | (1 << EDGES_LINE);
    state.cursor.menu_cursor = state.main_choice;
    let edge = state.edge_table;
    menu_lines_put(state, EDGES_LINE, 0, &edge, edge.count);
    menu_colours(
        picture,
        colours_start,
        colours.dull_choice.get(..8).unwrap_or(&[]),
    );
    let choice = usize::from(state.main_choice);
    if let Some(choice_colours) = colours.choice.get(choice) {
        menu_colours(picture, colours_start + 8, choice_colours);
    }
    menu_place_choices(state, picture, colours);
}

fn menu_show_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn MainHost,
    colours: &MainColours<'_>,
) {
    let choice = state.main_choice;
    host.menu_show_panel(state, text, game, picture, resources, choice);
    menu_draw_choices(state, text, picture, colours, host);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

fn menu_return_to_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn MainHost,
    colours: &MainColours<'_>,
) {
    let choice = state.main_choice;
    host.menu_return_panel(state, text, game, picture, choice);
    menu_draw_choices(state, text, picture, colours, host);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// `MenuDrawBackground`: draws the box of the six choices, which stands ready
/// below the page that is seen, and the pattern behind everything.
pub fn menu_draw_background(state: &mut MenuState, picture: &mut Picture, jp: bool) {
    const ROWS: usize = 6;
    const COLUMNS: usize = 16;
    const STANDS_READY: usize = 38;
    const PATTERN: u16 = 0x3A0;
    const PATTERN_SIDE: usize = 2;
    const PATTERN_ROWS: usize = 32;
    const TILES: [[u16; 3]; 3] = [
        [0x3A4, 0x3A5, 0x3A6],
        [0x3A7, 0x3AC, 0x3A8],
        [0x3A9, 0x3AA, 0x3AB],
    ];
    let look = 7 * LOOK_FIRST_PALETTE;
    for row in 0..ROWS {
        let of = TILES[if row == 0 {
            0
        } else if row < ROWS - 1 {
            1
        } else {
            2
        }];
        let at = menu_at(2, 0, STANDS_READY + row);
        if let Some(cell) = state.cell_mut(at) {
            *cell = menu_cell(of[0], LOOK_IN_FRONT | look);
        }
        for column in 1..COLUMNS - 1 {
            if let Some(cell) = state.cell_mut(at.wrapping_add(column as u16)) {
                *cell = menu_cell(of[1], LOOK_IN_FRONT | look);
            }
        }
        if let Some(cell) = state.cell_mut(at.wrapping_add((COLUMNS - 1) as u16)) {
            *cell = menu_cell(of[2], LOOK_IN_FRONT | look);
        }
    }
    for row in 0..PATTERN_ROWS {
        for column in 0..MENU_ROW {
            let tile = PATTERN + (row % PATTERN_SIDE * PATTERN_SIDE + column % PATTERN_SIDE) as u16;
            if let Some(cell) = state.cell_mut(menu_at(1, column, row)) {
                *cell = menu_cell(tile, look);
            }
        }
    }
    picture.side_ground_on = true;
    picture.side_ground_line = 0;
    for (row, row_cells) in picture.side_ground.iter_mut().enumerate() {
        for (column, cell) in row_cells.iter_mut().enumerate() {
            let tile = PATTERN + (row % PATTERN_SIDE * PATTERN_SIDE + column % PATTERN_SIDE) as u16;
            *cell = menu_cell(tile, look);
        }
    }
    menu_show(state, MenuPart::Layer2, jp);
}

fn join_scroll(row: &mut u8, scroll: &mut u8) {
    *row = if *row + *scroll < MEMBERS_IN_SIGHT {
        *row + *scroll
    } else {
        0
    };
    *scroll = 0;
}

fn forget_hands(state: &mut MenuState, text: &mut MenuTextState, game: &Game) {
    if !game.settings.menu_cursor_kept {
        text.bag_cursor = 0;
        text.bag_scroll = 0;
        state.member_cursor = 0;
        state.member_scroll = 0;
        state.settings.settings_line = 0;
        state.tech.tech_kind = 0;
        state.tech.tech_member_cursor = 0;
        state.tech.tech_member_scroll = 0;
    }
    state.order.order_cursor = 0;
    state.order.order_list_scroll = 0;
}

/// `MenuMainBegin`: step 0 of the first screen: draws it and has it come up
/// out of the dark.
#[allow(clippy::too_many_arguments)]
pub fn menu_main_begin(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    colours: &MainColours<'_>,
    host: &mut dyn MainHost,
) -> Flow {
    if text.members_count == 0 {
        state.menu_screen = SCREEN_LEAVE;
        state.menu_step = 0;
        return flow_done();
    }
    if !game.settings.menu_cursor_kept {
        state.main_choice = 0;
    }
    forget_hands(state, text, game);
    join_scroll(&mut state.member_cursor, &mut state.member_scroll);
    join_scroll(
        &mut state.tech.tech_member_cursor,
        &mut state.tech.tech_member_scroll,
    );
    menu_draw_background(state, picture, text.jp);
    menu_show_panel(state, text, game, picture, resources, host, colours);
    state.menu_step = state.menu_step.wrapping_add(1);
    host.menu_start_fade_in(state);
    flow_done()
}

#[allow(clippy::too_many_arguments)]
fn show_other_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn MainHost,
    choice: u8,
    colours: &MainColours<'_>,
) {
    state.main_choice = choice;
    forget_hands(state, text, game);
    host.menu_task_stop(PANEL_TASKS);
    menu_show_panel(state, text, game, picture, resources, host, colours);
    host.menu_cursor_sound(state);
}

fn places_on_pictures(state: &mut MenuState, open: bool) {
    for choice in 0..MAIN_CHOICES {
        if let Some(place) = state.hand_places.get_mut(usize::from(choice)) {
            place.x = (PICTURES_LEFT + i32::from(choice) * PICTURE_DOTS) as u8;
            place.y = if open { PICTURES_TOP as u8 } else { BELOW_PICTURE };
        }
    }
    state.cursor.cursor_hidden = true;
}

/// `MenuMainChoose`: step 1 of the first screen: the player goes along the
/// choices, opens one, or leaves the menu.
#[allow(clippy::too_many_arguments)]
pub fn menu_main_choose(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    colours: &MainColours<'_>,
    host: &mut dyn MainHost,
) -> Flow {
    const TIME_COLUMN: usize = 8;
    const TIME_ROW: usize = 22;
    places_on_pictures(state, true);
    let choice = state.main_choice;
    state.cursor.menu_cursor = choice;
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & crate::menu::MENU_CONFIRM != 0 {
        let cursor = state.cursor.menu_cursor;
        if cursor != choice {
            show_other_panel(state, text, game, picture, resources, host, cursor, colours);
        }
        places_on_pictures(state, false);
        host.menu_commands_run(state, text, 1);
        state.menu_screen = state.main_choice + 1;
        state.menu_step = 0;
    } else if state.cursor.menu_buttons & crate::menu::MENU_CANCEL != 0 {
        state.menu_screen = SCREEN_LEAVE;
        state.menu_step = 0;
    } else if state.cursor.menu_cursor != choice {
        let cursor = state.cursor.menu_cursor;
        show_other_panel(state, text, game, picture, resources, host, cursor, colours);
    } else if choice == CHOICE_EQUIPMENT {
        let _ = menu_time_write(
            state,
            text,
            menu_at(0, TIME_COLUMN, TIME_ROW),
            &game.time,
        );
        menu_show(state, MenuPart::Layer1Text, text.jp);
    }
    flow_done()
}

/// `MenuBackToMain`: goes back from one of the screens to the first one.
pub fn menu_back_to_main(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    colours: &MainColours<'_>,
    host: &mut dyn MainHost,
) {
    state.menu_screen = SCREEN_MAIN;
    state.menu_step = 1;
    host.menu_task_stop(PANEL_TASKS);
    menu_return_to_panel(state, text, game, picture, host, colours);
    host.menu_cursor_sound(state);
}

const _: () = {
    let _ = LOOK_HFLIP;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::{MenuState, MENU_CONFIRM};
    use crate::video::picture::VideoResources;

    struct Host {
        panels: Vec<u8>,
        commands: Vec<usize>,
        stops: usize,
    }
    impl MainHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = MENU_CONFIRM;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_task_stop(&mut self, _slots: u8) {
            self.stops += 1;
        }
        fn menu_start_fade_in(&mut self, _state: &mut MenuState) {}
        fn menu_show_panel(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
            _resources: &mut VideoResources,
            choice: u8,
        ) {
            self.panels.push(choice);
        }
        fn menu_return_panel(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
            choice: u8,
        ) {
            self.panels.push(choice);
        }
    }

    #[test]
    fn main_screen_draws_background_choices_and_steps() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut text = MenuTextState {
            members_count: 1,
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        let dull = [1u16; 8];
        let choice = [[2u16; 8]; 6];
        let edge = [3u16; 3];
        let colours = MainColours {
            dull_choice: &dull,
            choice: &choice,
            edge: &edge,
        };
        let mut host = Host {
            panels: Vec::new(),
            commands: Vec::new(),
            stops: 0,
        };
        let flow = menu_main_begin(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut resources,
            &colours,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, 1);
        assert_eq!(host.panels, vec![0]);
        assert_eq!(picture.side_ground[0][0].tile, 0x3A0);
        assert_eq!(picture.colours[144], 1);
        assert_eq!(picture.colours[152], 2);
        assert!(picture.sprites[usize::from(SPRITES_CHOICES)].shown);
        let flow = menu_main_choose(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut resources,
            &colours,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_screen, 1);
        assert!(host.commands.contains(&1));
        state.menu_screen = 1;
        state.menu_step = 2;
        menu_back_to_main(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &colours,
            &mut host,
        );
        assert_eq!(state.menu_screen, 0);
        assert_eq!(state.menu_step, 1);
        assert_eq!(host.stops, 1);
    }
}

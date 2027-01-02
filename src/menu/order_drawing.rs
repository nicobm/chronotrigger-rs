//! `order_drawing.c`: drawing the party's order: the windows and figures of
//! the active members and of those who wait, and which of them can be moved.

use crate::video::picture::VideoResources;
use crate::data::tables::CHARACTERS;
use crate::menu::bag_items::menu_copy_chosen_member;
use crate::menu::order_moves::menu_order_settle;
use crate::menu::order_screen::{
    OrderHost, MEMBER_ROWS, ORDER_EMPTY, ORDER_FIXED, ROWS_IN_SIGHT,
};
use crate::menu::picture_transfers::menu_build_window_shading;
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::menu_text_rows_colour;
use crate::menu::{
    menu_at, menu_colours, menu_show, half_as_bright, MenuFigure, MenuPart, MenuState,
    FIGURES_PERSONS, FIGURE_SHOP, LOOK_FIRST_PALETTE, SLOT_BAR, SLOT_SECOND_HAND,
};
use crate::system::game::{member_there, story_byte, Game, MARCHERS, PARTY};
use crate::video::picture::Picture;

pub const FIRST_WAITING: u8 = 3;
pub const FIRST_ALONE: u8 = 9;
const PANELS: usize = 12;
const DULL_COLOURS: usize = 64;
const COLUMN_ALONE: u8 = 0x38;
const LINES_WHILE_GLIDING: u8 = 2;
const DULL_COLOUR_LINES: u8 = 64 / 16 * LOOK_FIRST_PALETTE;

#[derive(Clone, Copy, Debug, Default)]
struct Panel {
    column: u8,
    row: u8,
    x: i16,
    y: i16,
}

const PANEL_DATA: [Panel; PANELS] = [
    Panel { column: 0, row: 0, x: 0x74, y: 0x38 },
    Panel { column: 0, row: 6, x: 0x74, y: 0x68 },
    Panel { column: 0, row: 12, x: 0x74, y: 0x98 },
    Panel { column: 16, row: 0, x: 0x8C, y: 0x38 },
    Panel { column: 16, row: 6, x: 0x8C, y: 0x68 },
    Panel { column: 16, row: 12, x: 0x8C, y: 0x98 },
    Panel { column: 16, row: 18, x: 0x8C, y: 0xC8 },
    Panel { column: 16, row: 30, x: 0x8C, y: 0x08 },
    Panel { column: 16, row: 54, x: 0x8C, y: 0xF8 },
    Panel { column: 6, row: 0, x: 0xA8, y: 0x38 },
    Panel { column: 6, row: 6, x: 0xA8, y: 0x68 },
    Panel { column: 6, row: 12, x: 0xA8, y: 0x98 },
];

fn has_to_stay(game: &Game, character: u8) -> bool {
    const FIRST_CHARACTER: u8 = 0x80;
    if character >= 8 {
        return false;
    }
    game.story[story_byte::MEMBERS_WHO_STAY] & (FIRST_CHARACTER >> character) != 0
}

/// `MenuOrderList`: makes the list of the places in the party.
pub fn menu_order_list(state: &mut MenuState, text: &MenuTextState, game: &Game) {
    state.order.order_places.fill(ORDER_EMPTY);
    state.order.movable_active = 0;
    state.order.movable_reserve = 0;
    let mut found = 0usize;
    for place in 0..PARTY {
        if member_there(game, place) {
            let fixed = has_to_stay(game, game.march[place]);
            if let Some(slot) = state.order.order_places.get_mut(found) {
                *slot = place as u8 | if fixed { ORDER_FIXED } else { 0 };
            }
            found += 1;
            if !fixed {
                state.order.movable_active += 1;
            }
        }
    }
    if !text.active_members_only {
        for place in PARTY..MARCHERS {
            if member_there(game, place) {
                let at = PARTY + usize::from(state.order.movable_reserve);
                if let Some(slot) = state.order.order_places.get_mut(at) {
                    *slot = place as u8;
                }
                state.order.movable_reserve += 1;
            }
        }
    }
}

fn place_figure(state: &mut MenuState, character: u8, panel: &Panel) {
    if let Some(figure) = state.figures.get_mut(usize::from(character % CHARACTERS as u8)) {
        figure.there = true;
        figure.x = panel.x;
        figure.y = panel.y;
    }
}

/// `MenuOrderDrawPanel`: writes what a member's window says and gives the
/// member's figure its place.
pub fn menu_order_draw_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn OrderHost,
    panel: u8,
) {
    let Some(panel_data) = PANEL_DATA.get(usize::from(panel)) else {
        text.member_row = text.member_row.wrapping_add(1);
        return;
    };
    if menu_copy_chosen_member(game, text) {
        let at = menu_at(
            0,
            usize::from(panel_data.column),
            usize::from(panel_data.row),
        );
        host.menu_draw_member_window(state, text, at);
        let shown = text.member_shown;
        place_figure(state, shown, panel_data);
    }
    text.member_row = text.member_row.wrapping_add(1);
}

fn menu_order_draw_panels(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn OrderHost,
) {
    text.member_row = text
        .party_count
        .wrapping_add(state.order.order_list_scroll);
    for n in 0..usize::from(ROWS_IN_SIGHT) {
        if usize::from(state.order.order_list_scroll) + n >= usize::from(state.order.movable_reserve) {
            break;
        }
        menu_order_draw_panel(state, text, game, host, FIRST_WAITING + n as u8);
    }
    text.member_row = 0;
    let first = if text.active_members_only { FIRST_ALONE } else { 0 };
    for n in 0..usize::from(text.party_count) {
        menu_order_draw_panel(state, text, game, host, first + n as u8);
    }
}

/// `MenuOrderPlaceFigures`, `MenuOrderClearFigures`: puts the figures of all
/// shown members at their places again, and takes all others away.
pub fn menu_order_place_figures(state: &mut MenuState, text: &MenuTextState, game: &Game) {
    for slot in 0..CHARACTERS {
        if let Some(figure) = state.figures.get_mut(slot) {
            figure.there = false;
            figure.hidden = false;
            figure.movement = 0;
        }
    }
    let first = if text.active_members_only { FIRST_ALONE } else { 0 };
    for n in 0..usize::from(text.party_count) {
        let character = text.member_list.get(n).copied().unwrap_or(0);
        if let Some(panel) = PANEL_DATA.get(usize::from(first + n as u8)) {
            place_figure(state, character, panel);
        }
    }
    for n in 0..usize::from(ROWS_IN_SIGHT) {
        let row = usize::from(state.order.order_list_scroll) + n;
        if row >= usize::from(state.order.movable_reserve) {
            break;
        }
        let place = state
            .order
            .order_places
            .get(PARTY + row)
            .copied()
            .unwrap_or(ORDER_EMPTY);
        let character = game.march.get(usize::from(place)).copied().unwrap_or(0);
        if let Some(panel) = PANEL_DATA.get(usize::from(FIRST_WAITING) + n) {
            place_figure(state, character, panel);
        }
    }
}

/// `MenuOrderMarkFixed`: shows the active members who have to stay, and
/// places with nobody, in darker colours.
pub fn menu_order_mark_fixed(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn OrderHost,
) {
    const FIRST_ROW: usize = 2;
    const COLUMN: usize = 2;
    const WIDTH: u8 = 14;
    const ALONE_COLUMN: usize = 8;
    const ALONE_WIDTH: u8 = 16;
    let column = if text.active_members_only {
        ALONE_COLUMN
    } else {
        COLUMN
    };
    let width = if text.active_members_only {
        ALONE_WIDTH
    } else {
        WIDTH
    };
    for place in 0..PARTY {
        let row = FIRST_ROW + place * MEMBER_ROWS;
        let of = state
            .order
            .order_places
            .get(place)
            .copied()
            .unwrap_or(ORDER_EMPTY);
        if of & (ORDER_EMPTY | ORDER_FIXED) == 0 {
            continue;
        }
        if of & ORDER_EMPTY == 0 {
            let character = game
                .march
                .get(usize::from(of & !ORDER_FIXED))
                .copied()
                .unwrap_or(0);
            host.menu_figure_light(state, text, game, picture, character, true);
        }
        menu_text_rows_colour(
            state,
            menu_at(0, column, row),
            width,
            MEMBER_ROWS as u8,
            DULL_COLOUR_LINES,
        );
        menu_text_rows_colour(
            state,
            menu_at(1, column, row),
            width,
            MEMBER_ROWS as u8,
            DULL_COLOUR_LINES,
        );
    }
}

fn write_question(state: &mut MenuState, text: &mut MenuTextState, game: &Game, resources: &mut VideoResources, host: &mut dyn OrderHost) {
    if text.jp {
        state.base = menu_at(0, 0, 0);
        host.menu_commands_run(
            state,
            text,
            if text.things_taken_away {
                crate::data::tables::enums::MenuList::OrderCannot as usize
            } else {
                crate::data::tables::enums::MenuList::OrderWhom as usize
            },
        );
        return;
    }
    host.menu_write_question(state, text, game, resources);
}

fn menu_order_draw_both(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn OrderHost,
) {
    const ASKS: u8 = 0x48;
    const X: i16 = 0x20;
    const Y: i16 = 0xCA;
    host.menu_commands_run(state, text, crate::data::tables::enums::MenuList::Order as usize);
    write_question(state, text, game, resources, host);
    if let Some(asks) = state.figures.get_mut(FIGURE_SHOP) {
        *asks = MenuFigure {
            list: FIGURES_PERSONS,
            number: ASKS,
            x: X,
            y: Y,
            ..MenuFigure::default()
        };
    }
    host.menu_figure_load(state, picture, game, FIGURE_SHOP as u8);
}

fn halve_colours(picture: &mut Picture) {
    for n in 0..24 {
        let value = picture.colours[n];
        picture.colours[DULL_COLOURS + n] = half_as_bright(value);
    }
}

/// `MenuOrderDraw`, `MenuOrderDrawActive`: draws the party's order, as the
/// first screen's panel and for the exchange of members.
#[allow(clippy::too_many_arguments)]
pub fn menu_order_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn OrderHost,
    choice_colours: &[u16],
    second_letter_colours: &[u16],
) {
    const CHOICE_COLOURS: usize = 96;
    const SECOND_LETTERS: usize = 32;
    const LETTER_COLOURS: usize = 4;
    const COLOURS: usize = 8;
    host.menu_figures_clear(state);
    if text.active_members_only {
        host.menu_commands_run(
            state,
            text,
            crate::data::tables::enums::MenuList::ActiveAlone as usize,
        );
    } else {
        menu_order_draw_both(state, text, game, picture, resources, host);
    }
    menu_colours(
        picture,
        CHOICE_COLOURS,
        choice_colours.get(..COLOURS).unwrap_or(&[]),
    );
    menu_colours(
        picture,
        SECOND_LETTERS,
        second_letter_colours
            .get(..LETTER_COLOURS)
            .unwrap_or(&[]),
    );
    host.menu_figure_colours(state, text, game, picture);
    halve_colours(picture);
    menu_order_list(state, text, game);
    menu_order_draw_panels(state, text, game, host);
    host.menu_figures_task_start(state);
    menu_order_mark_fixed(state, text, game, picture, host);
    menu_build_window_shading(state);
    state.lines_on = 1;
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_show(state, MenuPart::Layer3Title, text.jp);
}

/// `MenuOrderClose`: makes the panel out of the screen for the order.
pub fn menu_order_close(state: &mut MenuState, host: &mut dyn OrderHost) {
    state.lines_on = 1;
    host.menu_figures_task_start(state);
}

fn start_arrows(state: &mut MenuState, text: &MenuTextState, host: &mut dyn OrderHost) {
    const COLUMN: u8 = 0xEC;
    const LINE: u8 = 0x12;
    const ALL_LINES: u16 = 0xA400;
    let _ = text;
    if state.order.movable_reserve <= ROWS_IN_SIGHT {
        state.second_hand.scroll_bar_end = 0;
        return;
    }
    let end = (state.order.movable_reserve - ROWS_IN_SIGHT) * MEMBER_ROWS as u8;
    state.second_hand.scroll_bar_end = end;
    state.second_hand.scroll_bar_position =
        state.order.order_list_scroll * MEMBER_ROWS as u8;
    state.second_hand.scroll_bar_column = COLUMN;
    state.second_hand.scroll_bar_line = LINE;
    state.second_hand.scroll_bar_step = if end != 0 { ALL_LINES / u16::from(end) } else { 0 };
    host.menu_start_scroll_bar(state);
}

/// `MenuOrderOpen`: gives the hand to the party's order: its places, the
/// arrows of a list that is longer than its window, and the first member who
/// can be moved.
pub fn menu_order_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn OrderHost,
) {
    const TITLE_IN_SIGHT: i16 = 0x1F0;
    host.menu_commands_run(
        state,
        text,
        crate::data::tables::enums::MenuList::OrderChoose as usize,
    );
    crate::menu::pad_cursor::menu_hide_sprites(picture);
    state.lines_on = 1;
    picture.layer[2].scroll_y = TITLE_IN_SIGHT;
    host.menu_figure_colours(state, text, game, picture);
    halve_colours(picture);
    menu_order_mark_fixed(state, text, game, picture, host);
    if text.active_members_only {
        for place in 0..PARTY {
            if let Some(slot) = state.hand_places.get_mut(place) {
                slot.x = COLUMN_ALONE;
            }
        }
        state.hand_place_count = PARTY as u8;
        state.mix.window[0][0] = 0x40;
        state.mix.window[0][1] = 0xBF;
    }
    start_arrows(state, text, host);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer3Title, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_order_settle(state, text, game, host);
    let _ = (SLOT_BAR, SLOT_SECOND_HAND, LINES_WHILE_GLIDING);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::order_screen::{OrderHost, NO_PLACE};
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host;
    impl OrderHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_order_hand(&mut self, _state: &mut MenuState, _picture: &Picture) {}
        fn menu_list_members(&mut self, _game: &Game, _text: &mut MenuTextState) {}
        fn menu_draw_member_window(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _at: u16) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, _slot: u8) {}
        fn menu_figure_light(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _picture: &mut Picture, _slot: u8, _dark: bool) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _picture: &mut Picture) {}
        fn menu_figures_clear(&mut self, _state: &mut MenuState) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_write_question(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _resources: &mut VideoResources) {}
    }

    #[test]
    fn order_list_marks_fixed_places_and_draws() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut text = MenuTextState {
            party_count: 1,
            member_list: [0; crate::system::game::MARCHERS + 1],
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        game.march = [0, crate::system::game::NOBODY, crate::system::game::NOBODY, 1, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY];
        game.story[story_byte::MEMBERS_WHO_STAY] = 0x80;
        menu_order_list(&mut state, &text, &game);
        assert_eq!(state.order.movable_active, 0);
        assert_eq!(state.order.movable_reserve, 1);
        assert_eq!(state.order.order_places[0], ORDER_FIXED);
        menu_order_mark_fixed(&mut state, &text, &game, &mut Picture::new(), &mut Host);
        menu_order_place_figures(&mut state, &text, &game);
        assert!(state.figures[1].there);
        let mut host = Host;
        menu_order_draw(
            &mut state,
            &mut text,
            &game,
            &mut picture,
            &mut resources,
            &mut host,
            &[1; 8],
            &[2; 4],
        );
        assert_eq!(state.lines_on, 1);
        assert_eq!(picture.colours[96], 1);
        assert_eq!(state.order.order_first, NO_PLACE);
        menu_order_close(&mut state, &mut host);
    }
}

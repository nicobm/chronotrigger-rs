//! `order_moves.c`: moving about in the party's order: the exchange of two
//! members, the hand among the active ones and those who wait, and the
//! gliding of the list of those.

use crate::data::tables::CHARACTERS;
use crate::menu::order_drawing::{
    menu_order_draw_panel, menu_order_list, menu_order_place_figures,
};
use crate::menu::order_screen::{
    OrderHost, MEMBER_ROWS, ORDER_EMPTY, ORDER_FIXED, ROWS_IN_SIGHT,
};
use crate::menu::tile_blocks::{menu_copy, menu_swap};
use crate::menu::{
    menu_at, menu_show, MenuPart, MenuState, HAND_EDGE, MENU_HANDS, MENU_ROW, PRESSED_EDGE,
    PRESSED_UP,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{member_there, Game, MARCHERS, PARTY};

const FIGURE_STANDS: u8 = 0;
const FIGURE_UNDER_HAND: u8 = 1;
const FIGURE_TAKEN: u8 = 0x0B;
const COLUMN_ACTIVE: usize = 0x03;
const COLUMN_WAITING: usize = 0x13;
const COLUMN_ALONE: usize = 0x09;
const FIRST_ROW: usize = 2;
const NAME_WIDTH: u8 = 10;
const LINES_WHILE_GLIDING: u8 = 2;
const KEPT_COLUMN: usize = 2;
const KEPT_ROW: usize = 32;
const WINDOW_ROWS: u8 = 5;

fn menu_order_panel_place(text: &MenuTextState, place: u8) -> u16 {
    let waits = place >= PARTY as u8;
    let row = FIRST_ROW
        + if waits {
            usize::from(place - PARTY as u8)
        } else {
            usize::from(place)
        } * MEMBER_ROWS;
    let column = if text.active_members_only {
        COLUMN_ALONE
    } else if waits {
        COLUMN_WAITING
    } else {
        COLUMN_ACTIVE
    };
    menu_at(0, column, row)
}

use crate::menu::text_codes::MenuTextState;

/// `MenuOrderExchange`: exchanges the member who was taken with the one under
/// the hand, in the marching order and on the screen.
pub fn menu_order_exchange(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    host: &mut dyn OrderHost,
) {
    let first = game
        .march
        .get(usize::from(state.order.order_first))
        .copied()
        .unwrap_or(0);
    let second = game
        .march
        .get(usize::from(state.order.order_second))
        .copied()
        .unwrap_or(0);
    if let Some(slot) = game.march.get_mut(usize::from(state.order.order_first)) {
        *slot = second;
    }
    if let Some(slot) = game.march.get_mut(usize::from(state.order.order_second)) {
        *slot = first;
    }
    host.menu_list_members(game, text);
    let mut row = state.second_hand.second_hand_row;
    let mut in_sight = true;
    if row >= PARTY as u8 {
        row = row.wrapping_add(
            state.second_hand.second_hand_list_scroll.wrapping_sub(state.order.order_list_scroll),
        );
        in_sight = row >= PARTY as u8 && row < PARTY as u8 + ROWS_IN_SIGHT;
    }
    let from = if in_sight {
        menu_order_panel_place(text, row)
    } else {
        menu_at(0, KEPT_COLUMN, KEPT_ROW)
    };
    let to = menu_order_panel_place(text, state.order.order_cursor);
    menu_swap(state, from, to, NAME_WIDTH, WINDOW_ROWS);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_order_list(state, text, game);
    menu_order_place_figures(state, text, game);
}

fn show_figure(state: &mut MenuState, game: &Game, place: u8, movement: u8) {
    if usize::from(place) < MARCHERS && member_there(game, usize::from(place)) {
        let character = usize::from(game.march[usize::from(place)] % CHARACTERS as u8);
        if let Some(figure) = state.figures.get_mut(character) {
            figure.movement = movement;
        }
    }
}

fn menu_order_show_figures(state: &mut MenuState, game: &Game) {
    for place in 0..MARCHERS as u8 {
        show_figure(state, game, place, FIGURE_STANDS);
    }
    let order_place = state.order.order_place;
    let order_first = state.order.order_first;
    show_figure(state, game, order_place, FIGURE_UNDER_HAND);
    show_figure(state, game, order_first, FIGURE_TAKEN);
}

fn menu_order_scroll_figures(state: &mut MenuState, text: &MenuTextState, game: &Game, step: i16) {
    let _ = text;
    for n in 0..usize::from(state.order.movable_reserve) {
        let place = state
            .order
            .order_places
            .get(PARTY + n)
            .copied()
            .unwrap_or(ORDER_EMPTY);
        let character = usize::from(game.march.get(usize::from(place)).copied().unwrap_or(0) % CHARACTERS as u8);
        if let Some(figure) = state.figures.get_mut(character) {
            figure.y = figure.y.wrapping_sub(step);
            figure.movement = FIGURE_STANDS;
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct OrderScrollKeep {
    way: i8,
    copy_row: u8,
    left: u8,
}

/// `MenuOrderScroll`, `MenuOrderScrollFrames`: glides the list of those who
/// wait by a window when the hand leaves it at the top or the bottom.
fn menu_order_scroll(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn OrderHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const ABOVE: u8 = 7;
    const BELOW: u8 = 8;
    const COPY_ROW: usize = 32;
    const HEIGHT: u8 = (ROWS_IN_SIGHT as usize * MEMBER_ROWS) as u8;
    const DOTS: i16 = 8;
    const STEPS: u8 = MEMBER_ROWS as u8;
    let (mut at, mut keep) = chain.enter::<OrderScrollKeep>();
    if at == BEGIN {
        let up = state.cursor.pressed_directions & PRESSED_UP != 0;
        state.cursor.menu_cursor = if up {
            PARTY as u8
        } else {
            PARTY as u8 + ROWS_IN_SIGHT - 1
        };
        let end = if up {
            state.order.order_list_scroll == 0
        } else {
            state.order.order_list_scroll + ROWS_IN_SIGHT >= state.order.movable_reserve
        };
        if end {
            return chain.leave(at, keep, flow_done());
        }
        keep.way = if up { -1 } else { 1 };
        keep.copy_row = if up {
            (COPY_ROW + MEMBER_ROWS) as u8
        } else {
            COPY_ROW as u8
        };
        keep.left = STEPS;
        state.order.order_list_scroll = state
            .order
            .order_list_scroll
            .wrapping_add(keep.way as u8);
        state.second_hand.second_hand_shift = i16::from(keep.way)
            * MEMBER_ROWS as i16
            * DOTS;
        let cursor = state.cursor.menu_cursor;
        text.member_row = cursor
            .wrapping_sub(PARTY as u8)
            .wrapping_add(state.order.order_list_scroll)
            .wrapping_add(text.party_count);
        menu_order_draw_panel(state, text, game, host, if up { ABOVE } else { BELOW });
        state.lines_on |= 1 << LINES_WHILE_GLIDING;
        menu_copy(
            state,
            menu_at(0, COLUMN_WAITING, usize::from(keep.copy_row)),
            menu_at(0, COLUMN_WAITING, FIRST_ROW),
            NAME_WIDTH,
            HEIGHT,
        );
        at = GLIDING;
    }
    if at == GLIDING {
        keep.left = keep.left.wrapping_sub(1);
        keep.copy_row = keep.copy_row.wrapping_add(keep.way as u8);
        state.second_hand.second_hand_shift = state
            .second_hand
            .second_hand_shift
            .wrapping_sub(i16::from(keep.way) * DOTS);
        state.second_hand.scroll_bar_position = state
            .second_hand
            .scroll_bar_position
            .wrapping_add(keep.way as u8);
        menu_order_scroll_figures(state, text, game, i16::from(keep.way) * DOTS);
        menu_copy(
            state,
            menu_at(0, COLUMN_WAITING, FIRST_ROW),
            menu_at(0, COLUMN_WAITING, usize::from(keep.copy_row)),
            NAME_WIDTH,
            HEIGHT,
        );
        menu_show(state, MenuPart::Layer1Text, text.jp);
        if keep.left != 0 {
            return chain.leave(at, keep, flow_wait());
        }
        state.second_hand.second_hand_shift = 0;
        menu_order_place_figures(state, text, game);
        host.menu_cursor_sound(state);
    }
    chain.leave(at, keep, flow_done())
}

fn place_under_hand(state: &MenuState) -> u8 {
    let cursor = state.cursor.menu_cursor;
    let at = if usize::from(cursor) < PARTY {
        usize::from(cursor)
    } else {
        usize::from(cursor) + usize::from(state.order.order_list_scroll)
    };
    state
        .order
        .order_places
        .get(at)
        .copied()
        .unwrap_or(ORDER_EMPTY)
}

fn menu_order_skip(state: &mut MenuState) {
    let cursor = usize::from(state.cursor.menu_cursor);
    let place = state
        .hand_places
        .get(cursor % MENU_HANDS)
        .copied()
        .unwrap_or_default();
    let waits = cursor >= PARTY;
    if (if waits {
        state.order.movable_reserve
    } else {
        state.order.movable_active
    }) == 0
    {
        state.cursor.menu_cursor = if waits {
            ((cursor - PARTY) % PARTY) as u8
        } else {
            (cursor + PARTY) as u8
        };
    } else {
        let way = if state.cursor.pressed_directions & PRESSED_UP != 0 {
            place.up
        } else {
            place.down
        };
        state.cursor.menu_cursor = way & !HAND_EDGE;
    }
}

/// `MenuOrderMove`: puts the hand on a member who can be moved after the pad
/// was read, and shows with the figures who is under it.
pub fn menu_order_move(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn OrderHost,
) -> Flow {
    if state.order.movable_reserve > ROWS_IN_SIGHT
        && state.cursor.pressed_directions & PRESSED_EDGE != 0
        && menu_order_scroll(chain, state, text, game, host) == Flow::Waits
    {
        return flow_wait();
    }
    menu_order_settle(state, text, game, host);
    flow_done()
}

/// `MenuOrderSettle`: puts the hand on a member who can be moved.
pub fn menu_order_settle(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn OrderHost,
) {
    state.second_hand.second_hand_shift = 0;
    if state.order.movable_active + state.order.movable_reserve == 0 {
        state.cursor.menu_cursor = 0;
        state.order.order_place = ORDER_FIXED;
    } else {
        state.order.order_place = place_under_hand(state);
        while state.order.order_place & (ORDER_EMPTY | ORDER_FIXED) != 0 {
            menu_order_skip(state);
            state.order.order_place = place_under_hand(state);
        }
    }
    menu_order_show_figures(state, game);
    state.lines_on &= !(1 << LINES_WHILE_GLIDING);
    state.cursor.cursor_mirrored = state.cursor.menu_cursor >= PARTY as u8;
    state.order.order_cursor = state.cursor.menu_cursor;
    menu_show(state, MenuPart::Layer3Title, text.jp);
    let _ = host;
}

/// `MenuOrderMoveHand`: the same, with the sound of the hand when it has
/// moved.
pub fn menu_order_move_hand(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn OrderHost,
) -> Flow {
    if menu_order_move(chain, state, text, game, host) == Flow::Waits {
        return flow_wait();
    }
    if state.cursor.cursor_before != state.cursor.menu_cursor {
        host.menu_cursor_sound(state);
    }
    flow_done()
}

const _: () = {
    let _ = (MENU_ROW, FIGURE_STANDS);
};

#[cfg(test)]
mod tests {
    use crate::video::picture::Picture;
    use super::*;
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
        fn menu_list_members(&mut self, game: &Game, text: &mut MenuTextState) {
            let _ = (game, text);
        }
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
    fn order_moves_exchange_and_settle_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            party_count: 0,
            member_list: [0; crate::system::game::MARCHERS + 1],
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        game.march = [0, 1, 2, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY];
        menu_order_list(&mut state, &text, &game);
        assert_eq!(state.order.movable_active, 3);
        state.order.order_places[0] = 0;
        state.order.order_places[1] = 1;
        state.order.order_first = 0;
        state.order.order_second = 1;
        let mut host = Host;
        menu_order_exchange(&mut state, &mut text, &mut game, &mut host);
        state.cursor.menu_cursor = 0;
        state.order.order_places[0] = 0;
        state.order.order_place = 0;
        menu_order_settle(&mut state, &mut text, &game, &mut host);
        assert_eq!(state.order.order_place, 0);
        let _ = (menu_at, menu_copy, menu_swap, menu_show, Flow::Done, FIGURE_UNDER_HAND, FIGURE_TAKEN);
    }
}

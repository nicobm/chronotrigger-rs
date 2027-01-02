//! `order_screen.c`: the screen for the party's order: taking a member and
//! putting the member in another place. The screen for the exchange of
//! members has the same steps but the first.

use crate::video::picture::VideoResources;
use crate::video::picture::Picture;
use crate::data::tables::CHARACTERS;
use crate::menu::order_drawing::menu_order_open;
use crate::menu::order_moves::{menu_order_exchange, menu_order_move_hand};
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::menu_copy;
use crate::menu::{
    menu_at, MenuState, SLOT_SECOND_HAND,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, MARCHERS, PARTY};

pub const ORDER_EMPTY: u8 = 0x80;
pub const ORDER_FIXED: u8 = 0x40;
pub const NO_PLACE: u8 = 0xFF;
pub const ROWS_IN_SIGHT: u8 = 4;
pub const MEMBER_ROWS: usize = 6;
pub const SCREEN_MAIN: u8 = 0;
pub const SCREEN_LEAVE: u8 = 15;

/// The order screen's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuOrderState {
    pub order_places: [u8; MARCHERS],
    pub movable_active: u8,
    pub movable_reserve: u8,
    pub order_place: u8,
    pub order_first: u8,
    pub order_second: u8,
    pub order_list_scroll: u8,
    pub order_cursor: u8,
}

impl Default for MenuOrderState {
    fn default() -> Self {
        Self {
            order_places: [ORDER_EMPTY; MARCHERS],
            movable_active: 0,
            movable_reserve: 0,
            order_place: ORDER_EMPTY,
            order_first: NO_PLACE,
            order_second: NO_PLACE,
            order_list_scroll: 0,
            order_cursor: 0,
        }
    }
}

/// What the order screen asks of the menu commands, figures and second hand.
pub trait OrderHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_back_to_main(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture);
    fn menu_task_stop(&mut self, slots: u16);
    fn menu_start_order_hand(&mut self, state: &mut MenuState, picture: &Picture);
    fn menu_list_members(&mut self, game: &Game, text: &mut MenuTextState);
    fn menu_draw_member_window(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        at: u16,
    );
    fn menu_figure_load(&mut self, state: &mut MenuState, picture: &mut Picture, game: &Game, slot: u8);
    fn menu_figure_light(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
        picture: &mut Picture,
        slot: u8,
        dark: bool,
    );
    fn menu_figure_colours(&mut self, state: &mut MenuState, text: &MenuTextState, game: &Game, picture: &mut Picture);
    fn menu_figures_clear(&mut self, state: &mut MenuState);
    fn menu_figures_task_start(&mut self, state: &mut MenuState);
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState);
    fn menu_write_question(&mut self, state: &mut MenuState, text: &MenuTextState, game: &Game, resources: &mut VideoResources);
}

/// `MenuOrderForget`: forgets which member was taken, puts the second hand
/// away, and lets the figures stand.
pub fn menu_order_forget(state: &mut MenuState, host: &mut dyn OrderHost) {
    state.order.order_first = NO_PLACE;
    state.order.order_second = NO_PLACE;
    host.menu_task_stop(1u16 << SLOT_SECOND_HAND);
    for slot in 0..CHARACTERS {
        if let Some(figure) = state.figures.get_mut(slot) {
            figure.movement = 0;
        }
    }
}

/// `MenuOrderFindPlace`, `MenuOrderNextPlace`: puts the hand on the first
/// member who can be moved, and goes on a step.
pub fn menu_order_find_place(state: &mut MenuState, text: &mut MenuTextState, place: u8) {
    const IN_SIGHT: usize = 7;
    state.cursor.menu_cursor = 0;
    for n in 0..IN_SIGHT {
        let at = (usize::from(place) + n) % IN_SIGHT;
        let of = state
            .order
            .order_places
            .get(if at < PARTY { at } else { at + usize::from(state.order.order_list_scroll) })
            .copied()
            .unwrap_or(ORDER_EMPTY);
        if of & (ORDER_EMPTY | ORDER_FIXED) == 0 {
            state.cursor.menu_cursor = at as u8;
            break;
        }
    }
    state.order.order_first = NO_PLACE;
    state.order.order_second = NO_PLACE;
    state.menu_step = state.menu_step.wrapping_add(1);
    let _ = text;
}

/// `MenuOrderStart`: step 0 of the screen for the party's order.
pub fn menu_order_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut crate::video::picture::Picture,
    host: &mut dyn OrderHost,
) -> Flow {
    if state.order.movable_active + state.order.movable_reserve < 2 {
        state.menu_screen = SCREEN_MAIN;
        state.menu_step = 1;
        host.menu_sound_one(state);
        return flow_done();
    }
    let cursor = state.order.order_cursor;
    menu_order_find_place(state, text, cursor);
    host.menu_cursor_sound(state);
    menu_order_open(state, text, game, picture, host);
    flow_done()
}

/// `MenuOrderTake`: takes the member under the hand, to be put in another
/// place. A second hand stays there.
pub fn menu_order_take(state: &mut MenuState, text: &mut MenuTextState, picture: &Picture, host: &mut dyn OrderHost) {
    const WAITING_COLUMN: usize = 0x13;
    const KEPT_COLUMN: usize = 2;
    const KEPT_ROW: usize = 32;
    const FIRST_ROW: usize = 2;
    const WIDTH: u8 = 10;
    host.menu_cursor_sound(state);
    let cursor = state.order.order_cursor;
    state.second_hand.second_hand_list_scroll = state.order.order_list_scroll;
    state.cursor.menu_cursor = cursor;
    state.second_hand.second_hand_row = cursor;
    if cursor >= PARTY as u8 {
        let row = FIRST_ROW + usize::from(cursor - PARTY as u8) * MEMBER_ROWS;
        menu_copy(
            state,
            menu_at(0, KEPT_COLUMN, KEPT_ROW),
            menu_at(0, WAITING_COLUMN, row),
            WIDTH,
            MEMBER_ROWS as u8,
        );
    }
    state.order.order_first = state.order.order_place;
    state.menu_step = state.menu_step.wrapping_add(1);
    host.menu_start_order_hand(state, picture);
    let _ = text;
}

/// `MenuOrderTakeStep`, `MenuOrderLeave`: step 1 of the screen for the
/// party's order: choosing the member to move, or going back.
pub fn menu_order_take_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn OrderHost,
) -> Flow {
    const ASK: u16 = 0;
    const MOVE: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == ASK {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & crate::menu::MENU_CONFIRM != 0 {
            menu_order_take(state, text, picture, host);
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & crate::menu::MENU_CANCEL != 0 {
            menu_order_forget(state, host);
            host.menu_back_to_main(state, text, game, picture);
            return chain.leave(at, keep, flow_done());
        }
        at = MOVE;
    }
    let flow = if at == MOVE {
        if menu_order_move_hand(chain, state, text, game, host) == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        }
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

/// `MenuOrderPutStep`: step 2 of the screen for the party's order and of the
/// exchange of members: choosing where the member who was taken goes.
pub fn menu_order_put_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    host: &mut dyn OrderHost,
) -> Flow {
    const ASK: u16 = 0;
    const MOVE: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == ASK {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & (crate::menu::MENU_CONFIRM | crate::menu::MENU_CANCEL) != 0 {
            if state.cursor.menu_buttons & crate::menu::MENU_CONFIRM != 0
                && state.order.order_place & ORDER_FIXED == 0
            {
                state.order.order_second = state.order.order_place;
                menu_order_exchange(state, text, game, host);
            }
            host.menu_cursor_sound(state);
            state.cursor.menu_cursor = state.order.order_cursor;
            state.menu_step = state.menu_step.wrapping_sub(1);
            menu_order_forget(state, host);
            return chain.leave(at, keep, flow_done());
        }
        at = MOVE;
    }
    let flow = if at == MOVE {
        if menu_order_move_hand(chain, state, text, game, host) == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        }
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        stopped: usize,
    }
    impl OrderHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {
            self.stopped += 1;
        }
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
    fn find_place_forget_and_start_steps_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        state.order.order_places[0] = ORDER_FIXED;
        state.order.order_places[1] = 1;
        state.order.order_places[2] = 2;
        menu_order_find_place(&mut state, &mut text, 0);
        assert_eq!(state.cursor.menu_cursor, 1);
        assert_eq!(state.order.order_first, NO_PLACE);
        let mut host = Host { stopped: 0 };
        menu_order_forget(&mut state, &mut host);
        assert_eq!(host.stopped, 1);
        state.order.movable_active = 0;
        state.order.movable_reserve = 0;
        let game = Game::default();
        let mut picture = crate::video::picture::Picture::new();
        let flow = menu_order_start(&mut state, &mut text, &game, &mut picture, &mut host);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_screen, SCREEN_MAIN);
    }
}

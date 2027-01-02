//! `item_list.c`: the bag's list on the item screen: moving the hand in it,
//! turning and gliding it, and writing its rows. English has one thing in a
//! row, Japanese two side by side.

use crate::video::picture::VideoResources;
use crate::data::tables::items::{ItemFacts, ItemUse, FIRST_USED_ITEM, ITEMS, USE_SHELTER};
use crate::data::format::BlockSet;
use crate::data::tables::text::NAME_ROW;
use crate::menu::list_slide::{menu_list_slide_end, menu_list_slide_show, menu_list_slide_start};
use crate::menu::pad_cursor::menu_list_edge;
use crate::menu::text_codes::{menu_letter_write, MenuTextState};
use crate::menu::text_numbers::{menu_item_name_write, menu_number_write};
use crate::menu::tile_blocks::{menu_fill, menu_letter_cell_public};
use crate::menu::{
    menu_at, menu_show, number_digits, MenuPart, MenuState, BAG_PLACES, BAG_ROWS_IN_SIGHT,
    ITEM_FOR_MENU, LETTER_BLANK, LOOK_FIRST_PALETTE, PRESSED_DOWN, PRESSED_EDGE,
    PRESSED_LEFT, PRESSED_RIGHT, PRESSED_UP,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::video::lines::Cell;

pub const FIRST_ROW: usize = 5;
pub const ROWS_APART: usize = 2;
pub const LINES_OF_LIST: u8 = 3;
pub const FIRST_RUN: u8 = 2;
pub const ROW_LINES: i16 = 12;

/// What the item list asks of the cursor, help and page modules.
pub trait ItemListHost {
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_help_show(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &Game, resources: &mut VideoResources, item: u8);
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool;
}

/// The item state used by the list.
pub fn bag_places_a_row(text: &MenuTextState) -> u8 {
    if text.jp { 2 } else { 1 }
}

/// Whether an item does something when it is used here.
#[must_use]
pub fn item_usable_here(
    text: &MenuTextState,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item: u8,
) -> bool {
    if usize::from(item) >= ITEMS {
        return false;
    }
    let Some(facts) = item_facts.get(usize::from(item)) else {
        return false;
    };
    if facts.flags & ITEM_FOR_MENU == 0 {
        return false;
    }
    let shelter = usize::from(item) >= FIRST_USED_ITEM
        && item_uses
            .get(usize::from(item) - FIRST_USED_ITEM)
            .is_some_and(|use_| use_.kind & USE_SHELTER != 0);
    !(shelter && text.no_shelter_here)
}

/// `MenuItemListWrite`, `MenuItemListDrawPlace`: writes the thing at one
/// place of the bag with its count, in English with what kind of thing it is.
#[allow(clippy::too_many_arguments)]
pub fn menu_item_list_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    place: usize,
    at: u16,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
) -> u16 {
    const USABLE_LOOK: u8 = 2 * LOOK_FIRST_PALETTE;
    const COUNT_SIGN: u8 = 0x2D;
    const KIND_LETTERS: u8 = 9;
    let place_in_bag = place % BAG_PLACES;
    let item = game.bag_items[place_in_bag];
    let mut at = at;
    if item == 0 || usize::from(item) >= ITEMS {
        let count = if text.jp { 12 } else { 24 };
        for _ in 0..count {
            at = menu_letter_write(state, text, at, LETTER_BLANK, 0);
        }
        return at;
    }
    if item_usable_here(text, item_facts, item_uses, item) {
        text.letter_look |= USABLE_LOOK;
    }
    at = menu_item_name_write(state, text, at, item, item_names);
    if let Some(slot) = state.cell_mut(at) {
        *slot = menu_letter_cell_public(COUNT_SIGN, text.letter_look);
    }
    at = at.wrapping_add(1);
    at = menu_number_write(
        state,
        text,
        at,
        u32::from(game.bag_counts[place_in_bag]),
        number_digits(2),
    );
    if text.jp {
        return at;
    }
    at = at.wrapping_add(1);
    menu_fill(state, at, u16::from(KIND_LETTERS), Cell::default());
    let kind = item_kinds.get(usize::from(item)).unwrap_or(&[]);
    crate::menu::text_codes::menu_text_write(state, text, at, kind, KIND_LETTERS)
}

/// `MenuItemListDrawRow`: writes one row of the list, counted from the first
/// that is seen, into a row of the page counted the same way.
#[allow(clippy::too_many_arguments)]
fn menu_item_list_draw_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    row: usize,
    page_row: usize,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
) {
    const GAP: u16 = 2;
    let places = usize::from(bag_places_a_row(text));
    let place = (usize::from(text.bag_scroll) + row) * places;
    let column = if text.jp { 3 } else { 5 };
    let mut at = menu_at(0, column, FIRST_ROW + page_row * ROWS_APART);
    for n in 0..places {
        at = menu_item_list_write(
            state,
            text,
            game,
            place + n,
            at,
            item_facts,
            item_uses,
            item_names,
            item_kinds,
        )
        .wrapping_add(GAP);
    }
}

/// `MenuItemListDraw`: writes the ten rows of the bag that are on the screen.
#[allow(clippy::too_many_arguments)]
pub fn menu_item_list_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
) {
    for row in 0..usize::from(BAG_ROWS_IN_SIGHT) {
        menu_item_list_draw_row(
            state,
            text,
            game,
            row,
            row,
            item_facts,
            item_uses,
            item_names,
            item_kinds,
        );
    }
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `MenuItemListRedrawRow`: writes the row of the thing that is used again,
/// after its count has changed.
#[allow(clippy::too_many_arguments)]
pub fn menu_item_list_redraw_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
) {
    let places = usize::from(bag_places_a_row(text));
    let row = usize::from(text.bag_cursor) / places.max(1);
    menu_item_list_draw_row(
        state,
        text,
        game,
        row,
        row,
        item_facts,
        item_uses,
        item_names,
        item_kinds,
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

fn menu_item_list_keep_cursor(state: &mut MenuState, text: &mut MenuTextState, host: &mut dyn ItemListHost) {
    text.bag_cursor = state.cursor.menu_cursor;
    if state.cursor.menu_cursor != state.cursor.cursor_before {
        host.menu_cursor_sound(state);
    }
}

/// `MenuItemListShow`, `MenuItemListHelp`: shows what the thing under the
/// hand is, and keeps the hand's place.
pub fn menu_item_list_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    host: &mut dyn ItemListHost,
) {
    let place = usize::from(text.bag_scroll)
        .wrapping_mul(usize::from(bag_places_a_row(text)))
        .wrapping_add(usize::from(state.cursor.menu_cursor))
        % BAG_PLACES;
    text.item_place = place as u8;
    text.item_chosen = game.bag_items[place];
    let item = text.item_chosen;
    host.menu_help_show(state, text, game, resources, item);
    menu_item_list_keep_cursor(state, text, host);
}

fn goes_down(state: &mut MenuState, text: &MenuTextState) -> bool {
    let pressed = state.cursor.pressed_directions;
    if pressed & (PRESSED_DOWN | PRESSED_UP) != 0 {
        return pressed & PRESSED_DOWN != 0;
    }
    usize::from(state.cursor.menu_cursor) / usize::from(bag_places_a_row(text)) != 0
}

/// `MenuItemListScroll`: takes the list on by a row when the hand wants to
/// leave it: gets the glide ready.
#[allow(clippy::too_many_arguments)]
fn menu_item_list_scroll(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ItemListHost,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
) -> bool {
    let down = goes_down(state, text);
    let scroll = text.bag_scroll;
    if (down && scroll >= state.cursor.list_last_top) || (!down && scroll == 0) {
        return false;
    }
    if state.cursor.pressed_directions & (PRESSED_LEFT | PRESSED_RIGHT) != 0 {
        state.cursor.menu_cursor ^= 1;
        state.cursor.cursor_before = state.cursor.menu_cursor;
    }
    state.cursor.pressed_directions = PRESSED_EDGE | if down { PRESSED_DOWN } else { PRESSED_UP };
    state.list_slide.lines = LINES_OF_LIST;
    state.list_slide.first_run = FIRST_RUN;
    state.list_slide.rows = BAG_ROWS_IN_SIGHT;
    let pressed = state.cursor.pressed_directions;
    let mut wait = state.button_repeat_wait;
    menu_list_slide_start(state, pressed, &mut wait);
    state.button_repeat_wait = wait;
    if state.repeat_afresh {
        state.list_slide.frames = 1;
    }
    text.bag_scroll = if down {
        text.bag_scroll.wrapping_add(1)
    } else {
        text.bag_scroll.wrapping_sub(1)
    };
    state.second_hand.scroll_bar_position = text.bag_scroll;
    state.second_hand.second_hand_shift = if down { ROW_LINES } else { -ROW_LINES };
    let row = if down {
        usize::from(BAG_ROWS_IN_SIGHT) - 1
    } else {
        0
    };
    menu_item_list_draw_row(
        state,
        text,
        game,
        row,
        usize::from(BAG_ROWS_IN_SIGHT),
        item_facts,
        item_uses,
        item_names,
        item_kinds,
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
    host.menu_cursor_sound(state);
    true
}

fn glide(state: &mut MenuState) -> bool {
    state.list_slide.distance = state
        .list_slide
        .distance
        .wrapping_add(state.list_slide.step);
    state.second_hand.second_hand_shift = state
        .second_hand
        .second_hand_shift
        .wrapping_sub(state.list_slide.step);
    state.list_slide.frames = state.list_slide.frames.wrapping_sub(1);
    if state.list_slide.frames == 0 {
        return false;
    }
    menu_list_slide_show(state);
    true
}

/// `MenuItemListMove`: moves the hand in the bag's list, behind
/// MenuReadButtons: by pages, by rows, and with the list at its edges.
#[allow(clippy::too_many_arguments)]
pub fn menu_item_list_move(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
    host: &mut dyn ItemListHost,
) -> Flow {
    const MOVE: u16 = 0;
    const GLIDE: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = if at == MOVE {
        let places = bag_places_a_row(text);
        let column = state.cursor.menu_cursor % places.max(1);
        state.cursor.list_top = text.bag_scroll;
        let paged = host.menu_page_list(state);
        state.cursor.menu_cursor |= column;
        if paged {
            text.bag_scroll = state.cursor.list_top;
            menu_item_list_draw(
                state,
                text,
                game,
                item_facts,
                item_uses,
                item_names,
                item_kinds,
            );
            menu_item_list_keep_cursor(state, text, host);
            flow_done()
        } else {
            let pad_now = state.pad_now;
            let mut repeat = state.repeat_afresh;
            let edge = menu_list_edge(state, pad_now, &mut repeat);
            state.repeat_afresh = repeat;
            if !edge
                || !menu_item_list_scroll(
                    state,
                    text,
                    game,
                    host,
                    item_facts,
                    item_uses,
                    item_names,
                    item_kinds,
                )
            {
                menu_item_list_show(state, text, game, resources, host);
                flow_done()
            } else if glide(state) {
                at = GLIDE;
                flow_wait()
            } else {
                state.second_hand.second_hand_shift = 0;
                menu_list_slide_end(state);
                menu_item_list_draw(
                    state,
                    text,
                    game,
                    item_facts,
                    item_uses,
                    item_names,
                    item_kinds,
                );
                menu_item_list_show(state, text, game, resources, host);
                flow_done()
            }
        }
    } else if at == GLIDE {
        if glide(state) {
            flow_wait()
        } else {
            state.second_hand.second_hand_shift = 0;
            menu_list_slide_end(state);
            menu_item_list_draw(
                state,
                text,
                game,
                item_facts,
                item_uses,
                item_names,
                item_kinds,
            );
            menu_item_list_show(state, text, game, resources, host);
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
    use crate::data::tables::items::ItemFacts as Facts;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::{MenuState, PRESSED_EDGE};
    use crate::video::picture::VideoResources;

    struct Host {
        helps: Vec<u8>,
        sounds: usize,
    }
    impl ItemListHost for Host {
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {
            self.sounds += 1;
        }
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, item: u8) {
            self.helps.push(item);
        }
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool {
            false
        }
    }

    #[test]
    fn item_list_draws_rows_scrolls_and_glides() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let item_facts = vec![Facts::default(); 242];
        let item_uses = vec![ItemUse::default(); 86];
        let item_names = vec![[0u8; NAME_ROW]; 242];
        let kinds = BlockSet::from_parts(vec![0, 0], &[]);
        game.bag_items[0] = 1;
        game.bag_counts[0] = 2;
        menu_item_list_draw(
            &mut state,
            &mut text,
            &game,
            &item_facts,
            &item_uses,
            &item_names,
            &kinds,
        );
        assert_eq!(state.cell(menu_at(0, 5, 5)).tile, 0x2D);
        let mut host = Host {
            helps: Vec::new(),
            sounds: 0,
        };
        state.cursor.menu_cursor = 0;
        menu_item_list_show(&mut state, &mut text, &game, &mut resources, &mut host);
        assert_eq!(text.item_place, 0);
        assert_eq!(host.helps, vec![1]);
        state.cursor.list_last_top = 3;
        state.cursor.pressed_directions = PRESSED_DOWN | PRESSED_EDGE;
        state.cursor.list_can_scroll = true;
        state.pad_now = 0;
        let mut chain = FlowChain::new();
        let flow = menu_item_list_move(
            &mut chain,
            &mut state,
            &mut text,
            &game,
            &mut resources,
            &item_facts,
            &item_uses,
            &item_names,
            &kinds,
            &mut host,
        );
        assert_eq!(flow, Flow::Waits);
        assert_eq!(text.bag_scroll, 1);
        assert_eq!(host.sounds, 1);
    }
}

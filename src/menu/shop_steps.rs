//! `shop_steps.c`: the shop from step to step: choosing between buying and
//! selling, the two lists and how they move, how many, and putting on what was
//! bought.

use crate::video::picture::VideoResources;
use crate::data::format::BlockSet;
use crate::data::tables::items::{FigureRaise, ItemFacts};
use crate::data::tables::text::NAME_ROW;
use crate::menu::bag_items::{
    menu_bag_add, menu_bag_take, menu_copy_chosen_member, menu_count_wearers, worn_item,
    ItemClass,
};
use crate::menu::member_values::menu_update_member_values;
use crate::menu::pad_cursor::menu_list_edge;
use crate::menu::shop_count::{shop_count_close, shop_count_move, shop_count_open};
use crate::menu::shop_lists::{
    shop_buy_open, shop_buy_write, shop_buy_write_row, shop_count_owned, shop_make_sell_list,
    shop_open, shop_sell_open, shop_sell_write, shop_sell_write_row, ShopHost,
    SHOP_ARROW, SHOP_BUY, SHOP_COUNT, SHOP_FIRST_TO_WEAR, SHOP_ROWS_IN_SIGHT, SHOP_SELL,
    LIST_SHOP_COMMANDS,
};
use crate::menu::shop_members::{
    class_in_row, shop_draw_worn, shop_equipment_close, shop_equipment_list,
    shop_equipment_open, shop_equipment_turn, shop_members_close, shop_members_open,
    shop_show_change, shop_try_on,
};
use crate::menu::shop_sums::{shop_buy_most, shop_money_add, shop_money_take, shop_sell_most};
use crate::menu::list_slide::menu_list_slide;
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_show, MenuPart, MenuState, MENU_CANCEL, MENU_CONFIRM, MOST_OF_ONE, NO_ROW,
    PRESSED_DOWN, PRESSED_UP, SLOT_BAR, SLOT_SECOND_HAND,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::video::picture::Picture;

const STEP_COMMAND: u8 = 1;
const STEP_BUY: u8 = 2;
const STEP_SELL: u8 = 3;
const STEP_SELL_COUNT: u8 = 4;
const STEP_BUY_COUNT: u8 = 5;
const SOUND_MONEY: u8 = 0x55;
const SOUND_PUT_ON: u8 = 0xB5;

/// The tables and state the shop steps run on.
pub struct ShopTables<'a> {
    pub item_facts: &'a [ItemFacts],
    pub item_names: &'a [[u8; NAME_ROW]],
    pub figure_raises: &'a [FigureRaise],
    pub bare_hand_attack: &'a [u16],
}

/// The data that a shop's opening needs beyond `ShopTables`.
pub struct ShopStartData<'a> {
    pub menu_shop_wares: &'a BlockSet<'a>,
    pub letter_colours: &'a [u16],
    pub low_colours: &'a [u16],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShopKind {
    Buy,
    Sell,
}

fn goes_up_or_down(state: &MenuState) -> bool {
    state.cursor.pressed_directions & (PRESSED_UP | PRESSED_DOWN) != 0
}

fn moved_sound(state: &mut MenuState, host: &mut dyn ShopHost) {
    if state.cursor.cursor_before != state.cursor.menu_cursor {
        host.menu_cursor_sound(state);
    }
}

/// `moved_sound_wide`: the original compares the whole cursor words while
/// the list is sliding, including the byte behind each cursor.
fn moved_sound_wide(state: &mut MenuState, host: &mut dyn ShopHost) {
    if state.cursor.cursor_before != state.cursor.menu_cursor
        || state.cursor.cursor_before_high != state.cursor.menu_cursor_high
    {
        host.menu_cursor_sound(state);
    }
}

fn choice_has_arrow(host: &mut dyn ShopHost, shown: bool) {
    host.menu_task_hold(SLOT_SECOND_HAND, !shown);
}


fn list_length(state: &MenuState, kind: ShopKind) -> u8 {
    match kind {
        ShopKind::Buy => state.shop.ware_count,
        ShopKind::Sell => state.shop.sell_count,
    }
}

fn list_cursor(state: &MenuState, kind: ShopKind) -> u8 {
    match kind {
        ShopKind::Buy => state.shop.buy_cursor,
        ShopKind::Sell => state.shop.sell_cursor,
    }
}

fn set_list_cursor(state: &mut MenuState, kind: ShopKind, value: u8) {
    match kind {
        ShopKind::Buy => state.shop.buy_cursor = value,
        ShopKind::Sell => state.shop.sell_cursor = value,
    }
}

fn list_scroll(state: &MenuState, kind: ShopKind) -> u8 {
    match kind {
        ShopKind::Buy => state.shop.buy_scroll,
        ShopKind::Sell => state.shop.sell_scroll,
    }
}

fn set_list_scroll(state: &mut MenuState, kind: ShopKind, value: u8) {
    match kind {
        ShopKind::Buy => state.shop.buy_scroll = value,
        ShopKind::Sell => state.shop.sell_scroll = value,
    }
}

fn list_item(state: &MenuState, kind: ShopKind, row: usize) -> (u8, u8) {
    match kind {
        ShopKind::Buy => (
            state.shop.shop_wares.get(row).copied().unwrap_or(0),
            state.shop.shop_wares_owned.get(row).copied().unwrap_or(0),
        ),
        ShopKind::Sell => (
            state.shop.sell_items.get(row).copied().unwrap_or(0),
            state.shop.sell_item_counts.get(row).copied().unwrap_or(0),
        ),
    }
}

fn list_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &ShopTables<'_>,
    kind: ShopKind,
) {
    match kind {
        ShopKind::Buy => shop_buy_write(state, text, tables.item_names),
        ShopKind::Sell => shop_sell_write(
            state,
            text,
            tables.item_facts,
            tables.item_names,
        ),
    }
}

fn list_write_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &ShopTables<'_>,
    kind: ShopKind,
    row: u8,
) {
    match kind {
        ShopKind::Buy => shop_buy_write_row(state, text, row, tables.item_names),
        ShopKind::Sell => shop_sell_write_row(
            state,
            text,
            row,
            tables.item_facts,
            tables.item_names,
        ),
    }
}

/// `ShopStart`: the shop opens: it is drawn, an arrow blinks at the choice,
/// and the screen lights up.
#[allow(clippy::too_many_arguments)]
pub fn shop_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    start: &ShopStartData<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    const BLINK_FRAMES: u8 = 7;
    shop_open(
        state,
        text,
        game,
        picture,
        resources,
        start.menu_shop_wares,
        tables.item_facts,
        tables.figure_raises,
        tables.bare_hand_attack,
        start.letter_colours,
        start.low_colours,
        host,
    );
    state.second_hand.second_hand_row = SHOP_ARROW;
    host.menu_start_shop_hand(state);
    state.second_hand.second_hand_speed = BLINK_FRAMES;
    state.menu_step = state.menu_step.wrapping_add(1);
    host.menu_start_fade_in(state);
    flow_done()
}

fn open_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) {
    choice_has_arrow(host, false);
    text.shop_row_shown = NO_ROW;
    host.menu_cursor_sound(state);
    if state.cursor.menu_cursor == SHOP_BUY {
        state.menu_step = STEP_BUY;
        shop_buy_open(state, text, game, tables.item_names, host);
    } else {
        state.menu_step = STEP_SELL;
        shop_sell_open(
            state,
            text,
            game,
            tables.item_facts,
            tables.item_names,
            host,
        );
    }
}

/// `ShopCommandStep`: the choice between buying and selling.
pub fn shop_command_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const LEAVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            open_list(state, text, &*game, tables, host);
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CANCEL == 0 {
            if goes_up_or_down(state) {
                choice_has_arrow(host, false);
                shop_members_open(state, text, &*game, picture, host);
            }
            moved_sound(state, host);
            return chain.leave(at, keep, flow_done());
        }
        at = LEAVING;
    }
    let flow = if host.menu_leave(chain, state, text, game, picture) == Flow::Waits {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

fn shop_back_to_commands(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
    place: u8,
) {
    state.cursor.menu_cursor = place;
    text.shop_ware = 0;
    crate::menu::shop_members::shop_show_members(
        state,
        text,
        game,
        host,
        tables.item_facts,
        tables.figure_raises,
        tables.bare_hand_attack,
    );
    host.menu_cursor_sound(state);
    host.menu_commands_run(state, text, LIST_SHOP_COMMANDS);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    host.menu_task_stop(1u16 << SLOT_BAR);
    choice_has_arrow(host, true);
    state.menu_step = STEP_COMMAND;
    crate::menu::shop_count::shop_no_explanation(state, text, game, resources, host);
}

fn move_rows(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
    kind: ShopKind,
) -> bool {
    const SLIDING_LINES: u8 = 1;
    const FIRST_RUN: u8 = 1;
    let scroll = list_scroll(state, kind);
    let cursor = state.cursor.menu_cursor;
    let chosen = usize::from(scroll) + usize::from(cursor);
    let length = list_length(state, kind);
    state.cursor.list_top = scroll;
    if host.menu_page_list(state) {
        set_list_scroll(state, kind, state.cursor.list_top);
        list_write(state, text, tables, kind);
        return false;
    }
    let pad_now = state.pad_now;
    let mut repeat = state.repeat_afresh;
    let edge = menu_list_edge(state, pad_now, &mut repeat);
    state.repeat_afresh = repeat;
    if !edge || chosen == 0 || chosen + 1 >= usize::from(length) {
        return false;
    }
    let scroll = if state.cursor.pressed_directions & PRESSED_DOWN != 0 {
        scroll.wrapping_add(1)
    } else {
        scroll.wrapping_sub(1)
    };
    set_list_scroll(state, kind, scroll);
    state.cursor.list_top = scroll;
    state.second_hand.scroll_bar_position = scroll;
    host.menu_cursor_sound(state);
    if state.repeat_afresh {
        list_write(state, text, tables, kind);
        return false;
    }
    let row = state.cursor.menu_cursor;
    list_write_row(
        state,
        text,
        tables,
        kind,
        row,
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
    state.list_slide.lines = SLIDING_LINES;
    state.list_slide.first_run = FIRST_RUN;
    state.list_slide.rows = SHOP_ROWS_IN_SIGHT;
    true
}

fn show_ware(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
    kind: ShopKind,
) {
    let row = list_scroll(state, kind).wrapping_add(state.cursor.menu_cursor);
    let cursor = state.cursor.menu_cursor;
    set_list_cursor(state, kind, cursor);
    let (item, owned) = list_item(state, kind, usize::from(row));
    text.shop_ware = item;
    text.shop_ware_owned = owned;
    host.menu_help_show(state, text, game, resources, item);
    if row != text.shop_row_shown {
        text.shop_row_shown = row;
        crate::menu::shop_members::shop_show_members(
            state,
            text,
            game,
            host,
            tables.item_facts,
            tables.figure_raises,
            tables.bare_hand_attack,
        );
    }
    moved_sound(state, host);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

#[allow(clippy::too_many_arguments)]
fn move_in_list(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
    kind: ShopKind,
) -> Flow {
    const MOVING: u16 = 0;
    const SLIDING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == MOVING {
        if !move_rows(state, text, tables, host, kind) {
            show_ware(state, text, game, resources, tables, host, kind);
            return chain.leave(at, keep, flow_done());
        }
        at = SLIDING;
    }
    if at == SLIDING {
        let pressed = state.cursor.pressed_directions;
        let mut wait = state.button_repeat_wait;
        let repeat = state.repeat_afresh;
        let flow = menu_list_slide(chain, state, pressed, &mut wait, repeat);
        state.button_repeat_wait = wait;
        if flow == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
    }
    list_write(state, text, tables, kind);
    show_ware(state, text, game, resources, tables, host, kind);
    chain.leave(at, keep, flow_done())
}

fn ask_how_many(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
    step: u8,
) {
    if state.shop_sums.pieces_most == 0 {
        host.menu_sound_one(state);
        return;
    }
    host.menu_cursor_sound(state);
    state.second_hand.scroll_bar_off = true;
    state.menu_step = step;
    shop_count_open(
        state,
        text,
        game,
        tables.item_facts,
        tables.item_names,
        host,
    );
}

/// `ShopBuyStep`: a ware is chosen to buy.
pub fn shop_buy_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        let ware = text.shop_ware;
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            let have = usize::from(text.shop_ware_owned)
                + usize::from(menu_count_wearers(game, text, ware));
            let room = if ware != 0 && have < usize::from(MOST_OF_ONE) {
                usize::from(MOST_OF_ONE) - have
            } else {
                0
            };
            state.cursor.menu_cursor = state.shop.buy_cursor;
            let mut sums = state.shop_sums.clone();
            shop_buy_most(game, text, &mut sums, ware);
            if usize::from(sums.pieces_most) > room {
                sums.pieces_most = room as u8;
            }
            state.shop_sums = sums;
            ask_how_many(state, text, game, tables, host, STEP_BUY_COUNT);
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            let place = SHOP_BUY;
            shop_back_to_commands(state, text, game, resources, tables, host, place);
            return chain.leave(at, keep, flow_done());
        }
        at = MOVING;
    }
    let flow = if at == MOVING {
        move_in_list(chain, state, text, game, resources, tables, host, ShopKind::Buy)
    } else {
        flow_done()
    };
    if flow == Flow::Waits {
        chain.leave(at, keep, flow_wait())
    } else {
        chain.leave(at, keep, flow_done())
    }
}

/// `ShopSellStep`: something in the bag is chosen to sell.
pub fn shop_sell_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            state.cursor.menu_cursor = state.shop.sell_cursor;
            if text.shop_ware != 0 && text.shop_ware_owned != 0 {
                let mut sums = state.shop_sums.clone();
                shop_sell_most(game, text, &mut sums, tables.item_facts, text.shop_ware);
                if sums.pieces_most > text.shop_ware_owned {
                    sums.pieces_most = text.shop_ware_owned;
                }
                state.shop_sums = sums;
                ask_how_many(state, text, game, tables, host, STEP_SELL_COUNT);
            } else {
                host.menu_sound_one(state);
            }
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            let place = SHOP_SELL;
            shop_back_to_commands(state, text, game, resources, tables, host, place);
            return chain.leave(at, keep, flow_done());
        }
        at = MOVING;
    }
    let flow = if at == MOVING {
        move_in_list(chain, state, text, game, resources, tables, host, ShopKind::Sell)
    } else {
        flow_done()
    };
    if flow == Flow::Waits {
        chain.leave(at, keep, flow_wait())
    } else {
        chain.leave(at, keep, flow_done())
    }
}

fn count_is_answered(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn ShopHost,
) -> bool {
    state.cursor.cursor_stays = true;
    host.menu_read_buttons(state);
    state.cursor.menu_cursor = SHOP_COUNT;
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        return true;
    }
    let sums = state.shop_sums.clone();
    shop_count_move(state, text, &sums, host);
    false
}

fn back_to_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ShopHost,
    kind: ShopKind,
    step: u8,
) {
    host.menu_cursor_sound(state);
    state.second_hand.scroll_bar_off = false;
    state.menu_step = step;
    state.cursor.menu_cursor = list_cursor(state, kind);
    shop_count_close(state, text, game);
}

/// `ShopBuyCountStep`: it is chosen how many of a ware to buy.
pub fn shop_buy_count_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    if !count_is_answered(state, text, host) {
        return flow_wait();
    }
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        let ware = text.shop_ware;
        let pieces = text.text_pieces;
        menu_bag_add(game, ware, pieces);
        shop_money_take(game, text);
        shop_count_owned(state, game);
        host.menu_sound_play(state, SOUND_MONEY);
    }
    back_to_list(state, text, game, host, ShopKind::Buy, STEP_BUY);
    let _ = tables;
    flow_done()
}

/// `ShopSellCountStep`: it is chosen how many to sell.
pub fn shop_sell_count_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    if !count_is_answered(state, text, host) {
        return flow_wait();
    }
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        let ware = text.shop_ware;
        let pieces = text.text_pieces;
        menu_bag_take(game, ware, pieces);
        shop_money_add(game, text);
        host.menu_sound_play(state, SOUND_MONEY);
    }
    back_to_list(state, text, game, host, ShopKind::Sell, STEP_SELL);
    shop_make_sell_list(state, text, game, tables.item_facts);
    shop_sell_write(state, text, tables.item_facts, tables.item_names);
    flow_done()
}

/// `ShopMemberStep`: the hand is on the party's members, to change what one of
/// them wears.
#[allow(clippy::too_many_arguments)]
pub fn shop_member_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        host.menu_cursor_sound(state);
        shop_equipment_open(state, text, game, picture, resources, host, tables.item_facts);
        state.menu_step = state.menu_step.wrapping_add(1);
        return flow_done();
    }
    if state.cursor.menu_buttons & MENU_CANCEL == 0 && !goes_up_or_down(state) {
        moved_sound(state, host);
        return flow_wait();
    }
    host.menu_cursor_sound(state);
    choice_has_arrow(host, true);
    shop_members_close(state, text, game, picture, host);
    flow_done()
}

/// `ShopWornStep`: one of the four things that a member wears is chosen.
#[allow(clippy::too_many_arguments)]
pub fn shop_worn_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        state.cursor.menu_cursor = state.cursor.cursor_before;
        if text.wearable_count == 0 {
            host.menu_sound_one(state);
            return flow_done();
        }
        host.menu_cursor_sound(state);
        state.cursor.menu_cursor = SHOP_FIRST_TO_WEAR;
        state.menu_step = state.menu_step.wrapping_add(1);
        return flow_done();
    }
    if state.cursor.menu_buttons & MENU_CANCEL != 0 {
        host.menu_cursor_sound(state);
        shop_equipment_close(state, text, game, picture, host);
        state.menu_step = state.menu_step.wrapping_sub(1);
        return flow_done();
    }
    if shop_equipment_turn(state, text, game, picture, host)
        || state.cursor.menu_cursor != state.cursor.cursor_before
    {
        shop_equipment_list(state, text, game, host, tables.item_facts);
    }
    moved_sound(state, host);
    flow_wait()
}

fn put_on(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) {
    let class = ItemClass::from_u8(text.equipment_place);
    let item = worn_item(&text.member_copy, class);
    let index = usize::from(text.member_shown);
    if let Some(character) = game.characters.get(index).cloned() {
        let mut who = character;
        crate::menu::bag_items::menu_put_on(game, &mut who, class, item);
        if let Some(slot) = game.characters.get_mut(index) {
            *slot = who;
        }
    }
    host.menu_sound_play(state, SOUND_PUT_ON);
    menu_update_member_values(
        game,
        text,
        tables.item_facts,
        tables.figure_raises,
        tables.bare_hand_attack,
    );
    shop_draw_worn(state, text, host);
}

/// `ShopPutOnStep`: something in the bag is chosen for a member to wear.
#[allow(clippy::too_many_arguments)]
pub fn shop_put_on_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    resources: &mut VideoResources,
    tables: &ShopTables<'_>,
    host: &mut dyn ShopHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
            if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
                put_on(state, text, game, tables, host);
            }
            host.menu_cursor_sound(state);
            let _ = menu_copy_chosen_member(game, text);
            shop_show_change(
                state,
                text,
                game,
                resources,
                host,
                0,
                tables.item_facts,
                tables.figure_raises,
                tables.bare_hand_attack,
            );
            state.menu_step = state.menu_step.wrapping_sub(1);
            let class = class_in_row(text.equipment_place);
            state.cursor.menu_cursor = class as u8;
            shop_equipment_list(state, text, game, host, tables.item_facts);
            return chain.leave(at, keep, flow_done());
        }
        at = MOVING;
    }
    let flow = if at == MOVING {
        if host.menu_equip_scroll_items(chain, state, text, game, tables.item_facts, tables.figure_raises, tables.bare_hand_attack, tables.item_names) == Flow::Waits {
            flow_wait()
        } else {
            let slid = state.cursor.list_top != text.wearable_scroll;
            shop_try_on(
                state,
                text,
                game,
                resources,
                host,
                tables.item_facts,
                tables.figure_raises,
                tables.bare_hand_attack,
            );
            if slid {
                moved_sound_wide(state, host);
            } else {
                moved_sound(state, host);
            }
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
    use crate::data::tables::items::{ItemFacts as Facts, ITEMS};
    use crate::menu::shop_count::ShopCountHost;
    use crate::menu::shop_lists::ShopHost;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        buttons: u8,
        sounds: usize,
    }
    impl ShopCountHost for Host {
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {
            self.sounds += 1;
        }
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, _item: u8) {}
    }
    impl ShopHost for Host {
        fn menu_figures_clear(&mut self, _state: &mut MenuState) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_figure_light(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _picture: &mut Picture, _slot: u8, _dark: bool) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _picture: &mut Picture) {}
        fn menu_draw_worn(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _at: u16) {}
        fn menu_mark_place(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _at: u16) {}
        fn menu_equip_make_list(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _item_facts: &[ItemFacts]) {}
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = self.buttons;
        }
        fn menu_task_hold(&mut self, _slot: u8, _held: bool) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_shop_hand(&mut self, _state: &mut MenuState) {}
        fn menu_start_fade_in(&mut self, _state: &mut MenuState) {}
        fn menu_leave(&mut self, _chain: &mut FlowChain, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) -> Flow { Flow::Done }
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
        fn menu_equip_scroll_items(&mut self, _chain: &mut FlowChain, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _item_facts: &[ItemFacts], _figure_raises: &[FigureRaise], _bare_hand_attack: &[u16], _item_names: &[[u8; crate::data::tables::text::NAME_ROW]]) -> Flow { Flow::Done }
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool { false }
    }

    #[test]
    fn shop_command_buy_and_count_steps_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut game = Game::default();
        let mut text = MenuTextState {
            shop_ware: 5,
            shop_ware_owned: 1,
            pieces_most: 3,
            ..MenuTextState::default()
        };
        let facts = vec![Facts::default(); ITEMS];
        let names = vec![[0u8; crate::data::tables::text::NAME_ROW]; ITEMS];
        let tables = ShopTables {
            item_facts: &facts,
            item_names: &names,
            figure_raises: &[],
            bare_hand_attack: &[],
        };
        let wares = BlockSet::from_parts(vec![0, 1], &[5]);
        let start = ShopStartData {
            menu_shop_wares: &wares,
            letter_colours: &[],
            low_colours: &[],
        };
        let mut host = Host {
            commands: Vec::new(),
            buttons: MENU_CONFIRM,
            sounds: 0,
        };
        let flow = shop_start(&mut state, &mut text, &game, &mut picture, &mut resources, &tables, &start, &mut host);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, 1);
        state.cursor.menu_cursor = SHOP_BUY;
        let mut chain = FlowChain::new();
        let flow = shop_command_step(&mut chain, &mut state, &mut text, &mut game, &mut picture, &tables, &mut host);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, STEP_BUY);
        assert!(!host.commands.is_empty());
        let flow = shop_buy_count_step(&mut state, &mut text, &mut game, &tables, &mut host);
        assert_eq!(flow, Flow::Done);
    }

    #[test]
    fn sliding_list_sound_uses_two_cursor_bytes() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let facts = vec![Facts::default(); ITEMS];
        let names = vec![[0u8; crate::data::tables::text::NAME_ROW]; ITEMS];
        let tables = ShopTables {
            item_facts: &facts,
            item_names: &names,
            figure_raises: &[],
            bare_hand_attack: &[],
        };
        let mut host = Host {
            commands: Vec::new(),
            buttons: 0,
            sounds: 0,
        };
        state.cursor.menu_cursor = 4;
        state.cursor.cursor_before = 4;
        state.cursor.menu_cursor_high = 4;
        state.cursor.cursor_before_high = 0;
        state.cursor.list_top = 1;
        text.wearable_scroll = 0;
        text.wearable_count = 0;
        let mut chain = FlowChain::new();
        let flow = shop_put_on_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut resources,
            &tables,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.sounds, 1);

        state.cursor.menu_cursor_high = 0;
        host.sounds = 0;
        let mut chain = FlowChain::new();
        let flow = shop_put_on_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut resources,
            &tables,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.sounds, 0);
    }
}

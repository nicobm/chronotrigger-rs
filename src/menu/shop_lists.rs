//! `shop_lists.c`: the shop as it opens, with its wares, its prices and who is
//! with the party; and the two lists, of what is for sale and of what in the
//! bag can be sold.

use crate::video::picture::VideoResources;
use crate::data::format::BlockSet;
use crate::data::tables::items::{FigureRaise, ItemFacts, ITEM_NOT_FOR_SALE, ITEMS};
use crate::data::tables::menus::{HandPlace, MenuList, SHOPS};
use crate::data::tables::text::NAME_ROW;
use crate::data::tables::CHARACTERS;
use crate::menu::pad_cursor::{menu_hide_sprites, menu_list_size};
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::shop_count::{shop_no_explanation, ShopCountHost};
use crate::menu::shop_sums::{shop_pays_for, shop_price_of};
use crate::menu::text_codes::{menu_letter_write, MenuTextState};
use crate::menu::text_numbers::{menu_item_name_write, menu_number_write};
use crate::menu::{
    half_as_bright, menu_at, menu_cell, menu_colours, menu_show, number_digits, MenuPart,
    MenuState, BAG_PLACES, LOOK_IN_FRONT, MENU_HANDS, NO_ROW, SCROLL_TOP, SHIFTS_SECOND,
};
use crate::system::flow::Flow;
use crate::system::flow::FlowChain;
use crate::system::game::Game;
use crate::video::picture::{Picture, SHOW_1, SHOW_2};

pub const SHOP_ROWS_IN_SIGHT: u8 = 8;
pub const SHOP_BUY: u8 = 8;
pub const SHOP_SELL: u8 = 9;
pub const SHOP_COUNT: u8 = 10;
pub const SHOP_ARROW: u8 = 11;
pub const SHOP_FIRST_MEMBER: u8 = 12;
pub const SHOP_FIRST_TO_WEAR: u8 = 4;
pub const LIST_SHOP: usize = MenuList::Shop as usize;
pub const LIST_SHOP_COMMANDS: usize = MenuList::ShopCommands as usize;
pub const LIST_SHOP_BUY: usize = MenuList::ShopBuy as usize;
pub const LIST_SHOP_SELL: usize = MenuList::ShopSell as usize;
pub const LIST_SHOP_MEMBERS: usize = MenuList::ShopMembers as usize;
pub const LIST_SHOP_COUNT: usize = MenuList::ShopCount as usize;
pub const LIST_SHOP_EQUIPMENT: usize = MenuList::ShopEquipment as usize;
pub const LIST_SHOP_COMPARED: usize = MenuList::ShopCompared as usize;
pub const LIST_SHOP_FACTS: usize = MenuList::ShopFacts as usize;

/// The shop's lists and hand places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuShopState {
    pub shop_wares: [u8; BAG_PLACES],
    pub shop_wares_owned: [u8; BAG_PLACES],
    pub ware_count: u8,
    pub buy_cursor: u8,
    pub buy_scroll: u8,
    pub sell_items: [u8; BAG_PLACES],
    pub sell_item_counts: [u8; BAG_PLACES],
    pub sell_count: u8,
    pub sell_cursor: u8,
    pub sell_scroll: u8,
    pub shop_member_place: u8,
    pub choice_place: u8,
    pub places_put_by: [HandPlace; MENU_HANDS],
    pub place_count_put_by: u8,
}

impl Default for MenuShopState {
    fn default() -> Self {
        Self {
            shop_wares: [0; BAG_PLACES],
            shop_wares_owned: [0; BAG_PLACES],
            ware_count: 0,
            buy_cursor: 0,
            buy_scroll: 0,
            sell_items: [0; BAG_PLACES],
            sell_item_counts: [0; BAG_PLACES],
            sell_count: 0,
            sell_cursor: 0,
            sell_scroll: 0,
            shop_member_place: SHOP_FIRST_MEMBER,
            choice_place: 0,
            places_put_by: [HandPlace::default(); MENU_HANDS],
            place_count_put_by: 0,
        }
    }
}

/// What the shop asks of the menus' commands, figures, tasks and equipment.
pub trait ShopHost: ShopCountHost {
    fn menu_figures_clear(&mut self, state: &mut MenuState);
    fn menu_figures_task_start(&mut self, state: &mut MenuState);
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState);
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
    fn menu_draw_worn(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16);
    fn menu_mark_place(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16);
    fn menu_equip_make_list(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        item_facts: &[ItemFacts],
    );
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_task_hold(&mut self, slot: u8, held: bool);
    fn menu_task_stop(&mut self, slots: u16);
    fn menu_start_shop_hand(&mut self, state: &mut MenuState);
    fn menu_start_fade_in(&mut self, state: &mut MenuState);
    fn menu_leave(&mut self, chain: &mut FlowChain, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture) -> Flow;
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_sound_play(&mut self, state: &mut MenuState, effect: u8);
    #[allow(clippy::too_many_arguments)]
    fn menu_equip_scroll_items(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        item_facts: &[ItemFacts],
        figure_raises: &[FigureRaise],
        bare_hand_attack: &[u16],
        item_names: &[[u8; NAME_ROW]],
    ) -> Flow;
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool;
}

/// `ShopMakeMembers`: lists who is with the party for the shop, and has the
/// hand go round from the last of them to the first and back.
pub fn shop_make_members(state: &mut MenuState, text: &mut MenuTextState) {
    let last = SHOP_FIRST_MEMBER + text.members_shown_count.saturating_sub(1);
    text.shop_member_count = 0;
    for n in 0..usize::from(text.members_count).min(CHARACTERS) {
        if usize::from(text.shop_member_count) >= CHARACTERS {
            break;
        }
        let Some(member) = text.member_list.get(n).copied() else {
            break;
        };
        text.shop_members[usize::from(text.shop_member_count)] = member;
        text.shop_member_count += 1;
    }
    if let Some(place) = state.hand_places.get_mut(usize::from(SHOP_FIRST_MEMBER)) {
        place.left = last;
    }
    if let Some(place) = state.hand_places.get_mut(usize::from(last)) {
        place.right = SHOP_FIRST_MEMBER;
    }
    state.hand_place_count = last.wrapping_add(1);
}

/// `ShopCountWares`: takes the wares of a shop from the list of all shops.
pub fn shop_count_wares(state: &mut MenuState, shop: u8, menu_shop_wares: &BlockSet<'_>) {
    let index = if usize::from(shop) < SHOPS {
        usize::from(shop)
    } else {
        0
    };
    let wares = menu_shop_wares.get(index).unwrap_or(&[]);
    state.shop.shop_wares.fill(0);
    let mut count = 0usize;
    for &ware in wares {
        if ware == 0 || count >= BAG_PLACES {
            break;
        }
        state.shop.shop_wares[count] = ware;
        count += 1;
    }
    state.shop.ware_count = count as u8;
}

/// `ShopMakePrices`: works out the prices of the shop's wares.
pub fn shop_make_prices(state: &mut MenuState, game: &Game, item_facts: &[ItemFacts]) {
    for n in 0..usize::from(state.shop.ware_count) {
        let item = state.shop.shop_wares[n];
        let price = shop_price_of(game, item_facts, item);
        if let Some(slot) = state.shop_sums.prices.get_mut(usize::from(item)) {
            *slot = price;
        }
    }
}

/// `ShopPlaceFigures`: puts everybody's figure into the shop's lower part, and
/// beside it the two signs before the numbers.
pub fn shop_place_figures(state: &mut MenuState, text: &MenuTextState, host: &mut dyn ShopHost) {
    const FIGURE_X: i16 = 32;
    const FIGURE_Y: i16 = 192;
    const COLUMN: usize = 2;
    const COLUMNS_APART: usize = 4;
    const ROW: usize = 24;
    const WEAPON_SIGNS: u16 = 0x20;
    const DEFENCE_SIGN: u16 = 0x2E;
    host.menu_figures_clear(state);
    let count = usize::from(text.shop_member_count).min(text.shop_members.len());
    for (n, &member) in text.shop_members.iter().take(count).enumerate() {
        if let Some(figure) = state.figures.get_mut(usize::from(member)) {
            figure.there = true;
            figure.x = ((n + 1) as i16) * FIGURE_X;
            figure.y = FIGURE_Y;
            figure.movement = 0;
        }
        let at = menu_at(0, COLUMN + n * COLUMNS_APART, ROW);
        if let Some(cell) = state.cell_mut(at) {
            *cell = menu_cell(WEAPON_SIGNS | u16::from(member), LOOK_IN_FRONT);
        }
        if let Some(cell) = state.cell_mut(at.wrapping_add(crate::menu::MENU_ROW as u16)) {
            *cell = menu_cell(DEFENCE_SIGN, 0);
        }
    }
}

fn load_colours(picture: &mut Picture, letter_colours: &[u16], low_colours: &[u16]) {
    const COLOURS: usize = 4;
    const LETTERS: usize = 2 * 16;
    const LOW: usize = 7 * 16;
    const HALF_AS_BRIGHT: usize = 4 * 16;
    for half in [0usize, COLOURS] {
        menu_colours(
            picture,
            LETTERS + half,
            letter_colours.get(..COLOURS).unwrap_or(&[]),
        );
        menu_colours(
            picture,
            LOW + half,
            low_colours.get(..COLOURS).unwrap_or(&[]),
        );
    }
    for n in 0..24 {
        let value = picture.colours[n];
        picture.colours[HALF_AS_BRIGHT + n] = half_as_bright(value);
    }
}

/// `ShopOpen`: draws the shop as it is when it opens. Its number is
/// member_row.
#[allow(clippy::too_many_arguments)]
pub fn shop_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    menu_shop_wares: &BlockSet<'_>,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
    letter_colours: &[u16],
    low_colours: &[u16],
    host: &mut dyn ShopHost,
) {
    const FACTS_COLUMN: u8 = 2;
    const FACTS_COLUMNS: u8 = 11;
    const LINES: u8 = 0x2F;
    let shop = text.member_row;
    state.shop.shop_member_place = SHOP_FIRST_MEMBER;
    state.cursor.menu_cursor = SHOP_BUY;
    state.shop.buy_cursor = 0;
    state.shop.buy_scroll = 0;
    state.shop.sell_cursor = 0;
    state.shop.sell_scroll = 0;
    text.shop_ware = 0;
    text.shop_ware_owned = 0;
    text.shop_row_shown = NO_ROW;
    menu_hide_sprites(picture);
    host.menu_commands_run(state, text, LIST_SHOP);
    shop_make_members(state, text);
    shop_count_wares(state, shop, menu_shop_wares);
    shop_make_prices(state, game, item_facts);
    text.help_text_anew = true;
    shop_no_explanation(state, text, game, resources, host);
    load_colours(picture, letter_colours, low_colours);
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        FACTS_COLUMN,
        FACTS_COLUMNS,
        SHOW_1 | SHOW_2,
        SCROLL_TOP,
    );
    shop_place_figures(state, text, host);
    host.menu_figures_task_start(state);
    crate::menu::shop_members::shop_show_members(
        state,
        text,
        game,
        host,
        item_facts,
        figure_raises,
        bare_hand_attack,
    );
    picture.layer[1].scroll_y = SCROLL_TOP;
    state.lines_on = LINES;
    menu_show(state, MenuPart::Layer3Bottom, text.jp);
    menu_show(state, MenuPart::Layer1, text.jp);
    menu_show(state, MenuPart::Layer2, text.jp);
}

/// `ShopBarSize`: sets a list up by its length and the row it begins with.
fn shop_bar_size(state: &mut MenuState, length: u16, scroll: &mut u8) {
    const BAR_LINES: u16 = 0x5400;
    state.cursor.list_first_cursor = 0;
    menu_list_size(state, SHOP_ROWS_IN_SIGHT, length, BAR_LINES);
    if state.cursor.menu_cursor > state.cursor.list_last_cursor {
        state.cursor.menu_cursor = state.cursor.list_last_cursor;
    }
    if *scroll > state.cursor.list_last_top {
        *scroll = state.cursor.list_last_top;
    }
    state.cursor.list_top = *scroll;
    state.second_hand.scroll_bar_position = *scroll;
}

fn start_arrows(state: &mut MenuState, text: &MenuTextState, host: &mut dyn ShopHost) {
    const LINE: u8 = 0x2A;
    state.second_hand.scroll_bar_column = if text.jp { 0xE8 } else { 0xF0 };
    state.second_hand.scroll_bar_line = LINE;
    host.menu_start_scroll_bar(state);
    let _ = SHOP_ARROW;
    let _ = SHOP_FIRST_MEMBER;
    let _ = SHOP_BUY;
    let _ = SHOP_SELL;
}

/// `ShopWriteWare`: writes the name and the price of a ware, or blanks.
fn shop_write_ware(
    state: &mut MenuState,
    text: &mut MenuTextState,
    mut at: u16,
    item: u8,
    price: u32,
    item_names: &[[u8; NAME_ROW]],
) {
    const DIGITS: u8 = 5;
    if item == 0 {
        for _ in 0..if text.jp { 15 } else { 16 } {
            at = menu_letter_write(state, text, at, crate::menu::LETTER_BLANK, 0);
        }
        return;
    }
    at = menu_item_name_write(state, text, at, item, item_names);
    let offset = if text.jp { 1 } else { 0 };
    let _ = menu_number_write(
        state,
        text,
        at.wrapping_add(offset),
        price,
        number_digits(DIGITS),
    );
}

/// `ShopCountOwned`: finds how many of each ware are in the bag. After a
/// place that has the ware with a count of 0 the original goes on looking for
/// that count (so for empty places) instead of the ware.
pub fn shop_count_owned(state: &mut MenuState, game: &Game) {
    for n in 0..usize::from(state.shop.ware_count) {
        let mut wanted = state.shop.shop_wares[n];
        let mut owned = 0u8;
        for place in 0..BAG_PLACES {
            if game.bag_items[place] == wanted {
                owned = game.bag_counts[place];
                wanted = owned;
                if owned != 0 {
                    break;
                }
            }
        }
        state.shop.shop_wares_owned[n] = owned;
    }
}

/// `ShopBuyOpen`: opens the list of wares to buy.
pub fn shop_buy_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_names: &[[u8; NAME_ROW]],
    host: &mut dyn ShopHost,
) {
    text.help_text_anew = true;
    host.menu_commands_run(state, text, LIST_SHOP_BUY);
    if !game.settings.menu_cursor_kept {
        state.shop.buy_cursor = 0;
        state.shop.buy_scroll = 0;
    }
    state.cursor.menu_cursor = state.shop.buy_cursor;
    let mut scroll = state.shop.buy_scroll;
    shop_bar_size(state, u16::from(state.shop.ware_count), &mut scroll);
    state.shop.buy_scroll = scroll;
    shop_count_owned(state, game);
    shop_buy_write(state, text, item_names);
    start_arrows(state, text, host);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `ShopBuyWrite`: writes the rows of the list of wares to buy that are in
/// sight.
pub fn shop_buy_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    item_names: &[[u8; NAME_ROW]],
) {
    for row in 0..SHOP_ROWS_IN_SIGHT {
        shop_buy_write_row(state, text, row, item_names);
    }
}

/// `ShopBuyWriteRow`: writes one row of the list of wares to buy.
pub fn shop_buy_write_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    row: u8,
    item_names: &[[u8; NAME_ROW]],
) {
    let at = menu_at(0, 14, 5 + usize::from(row) * 2);
    let n = usize::from(state.shop.buy_scroll) + usize::from(row);
    let item = if n < usize::from(state.shop.ware_count) {
        state.shop.shop_wares[n]
    } else {
        0
    };
    let price = u32::from(
        state
            .shop_sums
            .prices
            .get(usize::from(item))
            .copied()
            .unwrap_or(0),
    );
    shop_write_ware(state, text, at, item, price, item_names);
}

/// `ShopSellOpen`: opens the list of what can be sold.
pub fn shop_sell_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_facts: &[ItemFacts],
    item_names: &[[u8; NAME_ROW]],
    host: &mut dyn ShopHost,
) {
    text.help_text_anew = true;
    host.menu_commands_run(state, text, LIST_SHOP_SELL);
    if !game.settings.menu_cursor_kept {
        state.shop.sell_cursor = 0;
        state.shop.sell_scroll = 0;
    }
    state.cursor.menu_cursor = state.shop.sell_cursor;
    shop_make_sell_list(state, text, game, item_facts);
    shop_sell_write(state, text, item_facts, item_names);
    start_arrows(state, text, host);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `ShopMakeSellList`: lists the things in the bag that the shop buys.
pub fn shop_make_sell_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_facts: &[ItemFacts],
) {
    state.shop.sell_items.fill(0);
    state.shop.sell_item_counts.fill(0);
    state.shop.sell_count = 0;
    for place in 0..BAG_PLACES {
        let item = game.bag_items[place];
        if item != 0
            && usize::from(item) < ITEMS
            && game.bag_counts[place] != 0
            && item_facts
                .get(usize::from(item))
                .is_none_or(|facts| facts.flags & ITEM_NOT_FOR_SALE == 0)
        {
            let at = usize::from(state.shop.sell_count);
            if at >= BAG_PLACES {
                break;
            }
            state.shop.sell_items[at] = item;
            state.shop.sell_item_counts[at] = game.bag_counts[place];
            state.shop.sell_count += 1;
        }
    }
    let mut scroll = state.shop.sell_scroll;
    shop_bar_size(state, u16::from(state.shop.sell_count), &mut scroll);
    state.shop.sell_scroll = scroll;
    let _ = text;
}

/// `ShopSellWrite`: writes the rows of the list of things to sell.
pub fn shop_sell_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    item_names: &[[u8; NAME_ROW]],
) {
    for row in 0..SHOP_ROWS_IN_SIGHT {
        shop_sell_write_row(state, text, row, item_facts, item_names);
    }
}

/// `ShopSellWriteRow`: writes one row of the list of things to sell.
pub fn shop_sell_write_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    row: u8,
    item_facts: &[ItemFacts],
    item_names: &[[u8; NAME_ROW]],
) {
    let at = menu_at(0, 14, 5 + usize::from(row) * 2);
    let n = usize::from(state.shop.sell_scroll) + usize::from(row);
    let item = if n < usize::from(state.shop.sell_count) {
        state.shop.sell_items[n]
    } else {
        0
    };
    let price = u32::from(shop_pays_for(item_facts, item));
    shop_write_ware(state, text, at, item, price, item_names);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::ItemFacts as Facts;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host;
    impl ShopCountHost for Host {
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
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
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_task_hold(&mut self, _slot: u8, _held: bool) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_shop_hand(&mut self, _state: &mut MenuState) {}
        fn menu_start_fade_in(&mut self, _state: &mut MenuState) {}
        fn menu_leave(&mut self, _chain: &mut FlowChain, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) -> Flow { Flow::Done }
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
        fn menu_equip_scroll_items(&mut self, _chain: &mut FlowChain, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _item_facts: &[ItemFacts], _figure_raises: &[FigureRaise], _bare_hand_attack: &[u16], _item_names: &[[u8; NAME_ROW]]) -> Flow { Flow::Done }
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool { false }
    }

    #[test]
    fn shop_lists_open_buy_sell_and_count_wares() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut game = Game::default();
        let wares = BlockSet::from_parts(vec![0, 2], &[5, 6]);
        let facts = vec![Facts::default(); ITEMS];
        let names = vec![[0u8; NAME_ROW]; ITEMS];
        let mut text = MenuTextState {
            members_count: 2,
            members_shown_count: 1,
            member_list: [0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            member_row: 0,
            ..MenuTextState::default()
        };
        let mut host = Host;
        shop_open(
            &mut state,
            &mut text,
            &game,
            &mut picture,
            &mut resources,
            &wares,
            &facts,
            &[],
            &[],
            &[1; 4],
            &[2; 4],
            &mut host,
        );
        assert_eq!(state.shop.ware_count, 2);
        assert_eq!(state.shop.shop_wares[0], 5);
        assert_eq!(text.shop_member_count, 2);
        assert_eq!(state.hand_place_count, SHOP_FIRST_MEMBER + 1);
        game.bag_items[0] = 5;
        game.bag_counts[0] = 3;
        shop_buy_open(&mut state, &mut text, &game, &names, &mut host);
        assert_eq!(state.shop.buy_scroll, 0);
        shop_count_owned(&mut state, &game);
        assert_eq!(state.shop.shop_wares_owned[0], 3);
        shop_sell_open(&mut state, &mut text, &game, &facts, &names, &mut host);
        assert_eq!(state.shop.sell_count, 1);
        assert_eq!(state.shop.sell_items[0], 5);

        // With a count of 0 at the first place of the ware the original
        // searches for the 0 count (an empty place) rather than the ware.
        let mut game = Game::default();
        game.bag_items[0] = 5;
        game.bag_counts[0] = 0;
        game.bag_items[1] = 5;
        game.bag_counts[1] = 3;
        state.shop.ware_count = 1;
        state.shop.shop_wares[0] = 5;
        shop_count_owned(&mut state, &game);
        assert_eq!(state.shop.shop_wares_owned[0], 0);
    }
}

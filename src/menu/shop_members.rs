//! `shop_members.c`: the party's members in the shop: who can wear a ware
//! and what it would change, and changing what one of them wears without
//! leaving the shop.

use crate::video::picture::VideoResources;
use crate::data::tables::items::{FigureRaise, ItemFacts};
use crate::data::tables::menus::SHOP_HUNDREDS;
use crate::menu::bag_items::{
    menu_copy_chosen_member, menu_copy_member, menu_count_wearers, worn_item_mut, ItemClass,
};
use crate::menu::member_values::{
    menu_can_wear, menu_double_evasion, menu_work_out_values,
};
use crate::menu::shop_lists::{
    ShopHost, SHOP_FIRST_MEMBER, SHOP_FIRST_TO_WEAR, SHOP_ROWS_IN_SIGHT,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::text_numbers::menu_number_write;
use crate::menu::tile_blocks::{menu_fill, menu_text_rows_colour};
use crate::menu::{
    menu_at, menu_cell, menu_show, number_digits, MenuPart, MenuState, LOOK_FIRST_PALETTE,
    LOOK_IN_FRONT, MENU_ROW, SCROLL_TOP, SLOT_BAR, TILES_SHOP_NUMBERS,
};
use crate::menu::pad_cursor::menu_list_size;
use crate::system::game::Game;
use crate::video::picture::{Picture, SHOW_2};

const MEMBER_COLUMN: usize = 2;
const MEMBER_COLUMNS: u8 = 4;
const MEMBER_ROW: usize = 24;
const LOOK_DARK: u8 = 4 * LOOK_FIRST_PALETTE;
const WORN_PLACES: u8 = 4;
const ROWS: usize = 2;

/// The four rows of what is worn stand in another order than the classes:
/// weapon, helmet, armour, accessory.
#[must_use]
pub fn class_in_row(row: u8) -> ItemClass {
    if row == 1 {
        ItemClass::Helmet
    } else if row == 2 {
        ItemClass::Armour
    } else {
        ItemClass::from_u8(row)
    }
}

fn member_at(member: u8) -> u16 {
    menu_at(
        0,
        MEMBER_COLUMN + usize::from(member) * usize::from(MEMBER_COLUMNS),
        MEMBER_ROW,
    )
}

/// `ShopWriteValue`: writes a number from 0 to 255 in two tiles, in colours
/// that say whether it is more or less than another one or the same.
pub fn shop_write_value(state: &mut MenuState, at: u16, value: u8, now: u8) {
    const SAME: u8 = 0;
    const LESS: u8 = 7 * LOOK_FIRST_PALETTE;
    const MORE: u8 = 2 * LOOK_FIRST_PALETTE;
    const TEN: u8 = 10;
    const WITHOUT_ZERO: u8 = 100;
    let look = LOOK_IN_FRONT
        | if value == now {
            SAME
        } else if value < now {
            LESS
        } else {
            MORE
        };
    let right = if value < TEN {
        value + WITHOUT_ZERO
    } else {
        value % WITHOUT_ZERO
    };
    let left_tile = TILES_SHOP_NUMBERS + SHOP_HUNDREDS as u16 + u16::from(value / TEN);
    let right_tile = TILES_SHOP_NUMBERS + u16::from(right);
    if let Some(cell) = state.cell_mut(at) {
        *cell = menu_cell(left_tile, look);
    }
    if let Some(cell) = state.cell_mut(at.wrapping_add(1)) {
        *cell = menu_cell(right_tile, look);
    }
}

/// `ShopShowValues`: writes the attack and the defence of the one in the copy
/// as they would be, and a sign for a member who wears the ware.
pub fn shop_show_values(state: &mut MenuState, text: &MenuTextState, member: u8) {
    const SIGN_ROW: usize = 2;
    const SIGN_WORN: u16 = 0x38;
    let at = member_at(member).wrapping_add(1);
    if text
        .shop_member_wears
        .get(usize::from(member))
        .copied()
        .unwrap_or(false)
        && let Some(cell) = state.cell_mut(menu_at(
            0,
            MEMBER_COLUMN + usize::from(member) * usize::from(MEMBER_COLUMNS),
            SIGN_ROW,
        ))
    {
        *cell = menu_cell(SIGN_WORN, LOOK_IN_FRONT);
    }
    shop_write_value(state, at, text.new_attack, text.member_copy.attack);
    shop_write_value(
        state,
        at.wrapping_add(MENU_ROW as u16),
        text.new_defence,
        text.member_copy.defence,
    );
}

/// `ShopShowMembers`: shows for the ware under the hand who can wear it, who
/// does, and what it would change.
#[allow(clippy::too_many_arguments)]
pub fn shop_show_members(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ShopHost,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    const SIGN_COLUMNS: u16 = 28;
    const SIGN_ROW: usize = 2;
    const STANDS: u8 = 0;
    const MOVES: u8 = 0x0B;
    let owned = menu_at(0, 9, 14);
    let worn = menu_at(0, 10, 17);
    let class = crate::menu::bag_items::menu_item_class(text.shop_ware);
    let wearers = menu_count_wearers(game, text, text.shop_ware);
    let fill_at = menu_at(0, MEMBER_COLUMN, SIGN_ROW);
    menu_fill(state, fill_at, SIGN_COLUMNS, menu_cell(0, LOOK_IN_FRONT));
    menu_fill(state, owned, 2, menu_cell(0, 0));
    menu_fill(state, worn, 1, menu_cell(0, 0));
    if text.shop_ware != 0 {
        let _ = menu_number_write(
            state,
            text,
            owned,
            u32::from(text.shop_ware_owned),
            number_digits(2),
        );
        let _ = menu_number_write(
            state,
            text,
            worn,
            u32::from(wearers),
            number_digits(1),
        );
    }
    for member in 0..usize::from(text.shop_member_count) {
        let character = text.shop_members[member];
        if let Some(figure) = state.figures.get_mut(usize::from(character)) {
            figure.movement = STANDS;
        }
        menu_copy_member(game, text, character);
        text.new_attack = text.member_copy.attack;
        text.new_defence = text.member_copy.defence;
        let can_wear = text.shop_ware != 0
            && (class as u8) < WORN_PLACES
            && menu_can_wear(text, item_facts, text.shop_ware);
        if can_wear {
            if let Some(figure) = state.figures.get_mut(usize::from(character)) {
                figure.movement = MOVES;
            }
            let shop_ware = text.shop_ware;
            if let Some(worn) = worn_item_mut(&mut text.member_copy, class) {
                *worn = shop_ware;
            }
            menu_work_out_values(text, item_facts, figure_raises, bare_hand_attack);
        }
        shop_show_values(state, text, member as u8);
    }
    let _ = host;
}

/// `ShopMemberLines`: gives the two lines of a member's numbers their colours.
pub fn shop_member_lines(state: &mut MenuState, member: u8, width: u8, look: u8) {
    menu_text_rows_colour(state, member_at(member), width, ROWS as u8, look);
}

/// `ShopMembersOpen`: takes the hand from the shop's choice to the party's
/// members, to the one it was at last. Those whom it cannot reach are dark.
pub fn shop_members_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn ShopHost,
) {
    const STEP_MEMBERS: u8 = 6;
    state.shop.choice_place = state.cursor.menu_cursor;
    state.menu_step = STEP_MEMBERS;
    state.cursor.menu_cursor = state.shop.shop_member_place;
    for member in usize::from(text.members_shown_count)..usize::from(text.shop_member_count) {
        let character = text.shop_members[member];
        host.menu_figure_light(state, text, game, picture, character, true);
        shop_member_lines(state, member as u8, MEMBER_COLUMNS, LOOK_DARK);
    }
    host.menu_commands_run(state, text, crate::menu::shop_lists::LIST_SHOP_MEMBERS);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `ShopMembersClose`: goes back to the choice between buying and selling.
pub fn shop_members_close(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn ShopHost,
) {
    const STEP_COMMAND: u8 = 1;
    const ALL_COLUMNS: u8 = 28;
    host.menu_figure_colours(state, text, game, picture);
    shop_member_lines(state, 0, ALL_COLUMNS, 0);
    state.shop.shop_member_place = state.cursor.menu_cursor;
    state.cursor.menu_cursor = state.shop.choice_place;
    state.menu_step = STEP_COMMAND;
    host.menu_commands_run(state, text, crate::menu::shop_lists::LIST_SHOP_COMMANDS);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `ShopMembersLight`: shows all members alike, or all dark but the one in
/// member_row.
pub fn shop_members_light(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn ShopHost,
    others_dark: bool,
) {
    let count = usize::from(text.members_shown_count).min(usize::from(text.shop_member_count));
    for member in 0..count {
        let dark = others_dark && member as u8 != text.member_row;
        shop_member_lines(
            state,
            member as u8,
            MEMBER_COLUMNS,
            if dark { LOOK_DARK } else { 0 },
        );
        let character = text.shop_members[member];
        host.menu_figure_light(state, text, game, picture, character, dark);
    }
}

fn worn_at(text: &MenuTextState) -> u16 {
    const ROW: usize = 32;
    menu_at(0, if text.jp { 21 } else { 18 }, ROW)
}

/// `ShopDrawWorn`: writes the names of what the member wears.
pub fn shop_draw_worn(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn ShopHost,
) {
    let at = worn_at(text).wrapping_add(MENU_ROW as u16);
    host.menu_draw_worn(state, text, at);
}

fn show_equipment(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ShopHost,
) {
    let _ = menu_copy_chosen_member(game, text);
    host.menu_commands_run(state, text, crate::menu::shop_lists::LIST_SHOP_EQUIPMENT);
    shop_draw_worn(state, text, host);
}

/// `ShopEquipmentOpen`: opens the equipment of the member under the hand.
#[allow(clippy::too_many_arguments)]
pub fn shop_equipment_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn ShopHost,
    item_facts: &[ItemFacts],
) {
    const LINES: u8 = 0x55;
    const WINDOWS_LINE: i16 = 255;
    text.text_looks.fill(0);
    state.shop.places_put_by = state.hand_places;
    state.shop.place_count_put_by = state.hand_place_count;
    text.member_row = state
        .cursor
        .menu_cursor
        .wrapping_sub(SHOP_FIRST_MEMBER);
    show_equipment(state, text, game, host);
    state.cursor.menu_cursor = 0;
    shop_equipment_list(state, text, game, host, item_facts);
    state.lines_on = LINES;
    picture.layer[1].scroll_y = WINDOWS_LINE;
    text.help_text_anew = true;
    host.menu_help_show(state, text, game, resources, 0);
    shop_members_light(state, text, game, picture, host, true);
}

/// `ShopEquipmentClose`: the window is taken away, and the hand is at the
/// member again.
pub fn shop_equipment_close(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn ShopHost,
) {
    const LINES: u8 = 0x2F;
    state.hand_places = state.shop.places_put_by;
    state.hand_place_count = state.shop.place_count_put_by;
    shop_members_light(state, text, game, picture, host, false);
    state.cursor.menu_cursor = text.member_row.wrapping_add(SHOP_FIRST_MEMBER);
    state.lines_on = LINES;
    picture.layer[1].scroll_y = SCROLL_TOP;
    host.menu_task_stop(1u16 << SLOT_BAR);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `ShopEquipmentMark`: marks the place of the equipment that the hand is on.
fn shop_equipment_mark(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn ShopHost,
) {
    let class = class_in_row(state.cursor.menu_cursor);
    text.equipment_place = class as u8;
    let at = worn_at(text);
    host.menu_mark_place(state, text, at);
}

/// `ShopEquipmentList`: shows the list of what fits the place of the
/// equipment that the hand is on.
pub fn shop_equipment_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ShopHost,
    item_facts: &[ItemFacts],
) {
    const ARROWS_COLUMN: u8 = 0x68;
    const ARROWS_LINE: u8 = 0x2A;
    shop_equipment_mark(state, text, host);
    state.second_hand.scroll_bar_column = ARROWS_COLUMN;
    state.second_hand.scroll_bar_line = ARROWS_LINE;
    host.menu_equip_make_list(state, text, game, item_facts);
    menu_show(state, MenuPart::Layer1Middle, text.jp);
}

/// `ShopEquipmentTurn`: goes to the next or the last member with the page
/// buttons while the equipment is open, round at both ends.
pub fn shop_equipment_turn(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn ShopHost,
) -> bool {
    const MEMBERS_PAGE: u8 = 0x02;
    const MEMBERS_PAGE_DOWN: u8 = 0x01;
    let members = text.members_shown_count.min(text.shop_member_count);
    let before = text.member_row;
    if state.cursor.menu_buttons & (MEMBERS_PAGE | MEMBERS_PAGE_DOWN) == 0 || members == 0 {
        return false;
    }
    let step = if state.cursor.menu_buttons & MEMBERS_PAGE != 0 {
        1
    } else {
        members - 1
    };
    text.member_row = text.member_row.wrapping_add(step) % members;
    if text.member_row == before {
        return false;
    }
    host.menu_cursor_sound(state);
    show_equipment(state, text, game, host);
    shop_members_light(state, text, game, picture, host, true);
    true
}

/// `ShopTryOn`: shows what the thing under the hand in the list would change
/// if the member wore it.
#[allow(clippy::too_many_arguments)]
pub fn shop_try_on(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    host: &mut dyn ShopHost,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    let n = usize::from(text.wearable_scroll)
        + usize::from(state.cursor.menu_cursor)
        - usize::from(SHOP_FIRST_TO_WEAR);
    let _ = menu_copy_chosen_member(game, text);
    if n < usize::from(text.wearable_count) {
        let item = text.wearable_items[n];
        let class = ItemClass::from_u8(text.equipment_place);
        if let Some(worn) = worn_item_mut(&mut text.member_copy, class) {
            *worn = item;
        }
        shop_show_change(
            state,
            text,
            game,
            resources,
            host,
            item,
            item_facts,
            figure_raises,
            bare_hand_attack,
        );
    }
}

/// `ShopShowChange`: works out what the member is worth with what the copy
/// wears, and shows which values get better or worse.
#[allow(clippy::too_many_arguments)]
pub fn shop_show_change(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    host: &mut dyn ShopHost,
    item: u8,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    const SAME: u8 = 0;
    const BETTER: u8 = 2 * LOOK_FIRST_PALETTE;
    const WORSE: u8 = 7 * LOOK_FIRST_PALETTE;
    let now = text.member_copy.with_gear;
    menu_work_out_values(text, item_facts, figure_raises, bare_hand_attack);
    menu_double_evasion(text);
    let compared = [
        (text.new_abilities.power, now.power),
        (text.new_abilities.speed, now.speed),
        (text.new_abilities.evasion, now.evasion),
        (text.new_abilities.magic, now.magic),
        (text.new_abilities.stamina, now.stamina),
        (text.new_abilities.accuracy, now.accuracy),
        (text.new_abilities.magic_defence, now.magic_defence),
    ];
    for (n, &(new, old)) in compared.iter().enumerate() {
        if let Some(slot) = text.text_looks.get_mut(n) {
            *slot = if new == old {
                SAME
            } else if new > old {
                BETTER
            } else {
                WORSE
            };
        }
    }
    let member_row = text.member_row;
    shop_show_values(state, text, member_row);
    host.menu_commands_run(state, text, crate::menu::shop_lists::LIST_SHOP_COMPARED);
    host.menu_help_show(state, text, game, resources, item);
    menu_show(state, MenuPart::Layer1Middle, text.jp);
    let _ = (game, SHOP_ROWS_IN_SIGHT, menu_list_size, SHOW_2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::ItemFacts as Facts;
    use crate::data::tables::text::NAME_ROW;
    use crate::menu::shop_count::ShopCountHost;
    use crate::menu::shop_lists::ShopHost;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::system::flow::{Flow, FlowChain};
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
    fn shop_members_values_and_equipment_open_close_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let game = Game::default();
        let mut text = MenuTextState {
            member_row: 0,
            shop_member_count: 1,
            shop_members: [0; 7],
            shop_ware: 0,
            ..MenuTextState::default()
        };
        let facts = vec![Facts::default(); 242];
        let mut host = Host;
        shop_show_members(&mut state, &mut text, &game, &mut host, &facts, &[], &[]);
        shop_members_open(&mut state, &mut text, &game, &mut picture, &mut host);
        assert_eq!(state.menu_step, 6);
        shop_members_close(&mut state, &mut text, &game, &mut picture, &mut host);
        assert_eq!(state.menu_step, 1);
        state.cursor.menu_cursor = SHOP_FIRST_MEMBER;
        shop_equipment_open(&mut state, &mut text, &game, &mut picture, &mut resources, &mut host, &facts);
        assert_eq!(state.lines_on, 0x55);
        assert_eq!(picture.layer[1].scroll_y, 255);
        shop_equipment_close(&mut state, &mut text, &game, &mut picture, &mut host);
        assert_eq!(state.lines_on, 0x2F);
        assert_eq!(state.cursor.menu_cursor, SHOP_FIRST_MEMBER);
        let _ = (shop_write_value, shop_member_lines, shop_members_light, shop_draw_worn, shop_equipment_turn, shop_try_on, shop_show_change);
    }
}

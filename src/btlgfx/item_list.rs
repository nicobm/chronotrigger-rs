//! `item_list.c`: the window of the items: the lines in view, and moving
//! through them. English has an item in a line and Japanese two.

use crate::btlgfx::command_window::is_member;
use crate::btlgfx::menus::{
    BATTLE_ITEMS, ITEMS_APART, LAST_ITEM_TOP, MenusState, PAGE_ITEMS, TEXT_GREY,
    TEXT_WHITE, WINDOW_NONE,
};
use crate::btlgfx::numbers::{
    battle_gfx_blank_zeros, battle_gfx_split_marks, battle_gfx_two_digits,
};
use crate::data::tables::text::{ITEM_NAMES, NAME_ROW};

/// The tables that drawing the item list needs.
pub struct ItemListContext<'a> {
    pub menus: &'a mut MenusState,
    pub item_names: &'a [[u8; NAME_ROW]],
    pub command_words: &'a [[[u8; 7]; 6]],
    pub japanese: bool,
}

fn list_columns(japanese: bool) -> usize {
    MenusState::list_columns(japanese)
}

fn list_rows_in_view(japanese: bool) -> usize {
    MenusState::list_rows_in_view(japanese)
}

/// `may_use`: the active member may use it: some things are for certain
/// members alone.
fn may_use(menus: &MenusState, item: &crate::btlgfx::menus::BattleItem) -> bool {
    const FIRST_MEMBER: u8 = 0x80;
    let active = menus.battle_menu.active;
    !item.unusable
        || (is_member(active)
            && (item.users & (FIRST_MEMBER >> usize::from(active))) != 0)
}

/// `BattleGfxDrawItemLine`: draws an item at its place in the window: its
/// name and how many there are, grey when the active member cannot use it.
fn battle_gfx_draw_item_line(
    context: &mut ItemListContext<'_>,
    item: &crate::btlgfx::menus::BattleItem,
    line: usize,
    half: usize,
) {
    const NAME: usize = 3;
    const LETTER_TIMES: u8 = 0x5F;
    const WORD_COLUMN: usize = 22;
    const WORD_ROW: usize = 5;
    const WORD_AT: usize = 2;
    const WORD_LETTERS: usize = 4;
    let letters = if context.japanese { 9 } else { 10 };
    let first = NAME + half * ITEMS_APART;
    let row = 2 * line + 1;
    let sign = first + if context.japanese { 9 } else { 11 };
    let colour = if may_use(context.menus, item) {
        TEXT_WHITE
    } else {
        TEXT_GREY
    };
    if item.count == 0
        || item.item == 0
        || usize::from(item.item) >= ITEM_NAMES
        || usize::from(item.item) >= context.item_names.len()
    {
        return;
    }
    let skip = if context.japanese { 0 } else { 1 };
    let name = battle_gfx_split_marks(
        &context.item_names[usize::from(item.item)][skip..],
        letters,
    );
    context
        .menus
        .window_name(PAGE_ITEMS, line, first, &name, letters, colour);
    let mut count = battle_gfx_two_digits(u16::from(item.count));
    battle_gfx_blank_zeros(&mut count);
    context
        .menus
        .put_letter(PAGE_ITEMS, row, sign, LETTER_TIMES, colour);
    context.menus.window_letters(
        PAGE_ITEMS,
        row,
        sign + 1,
        &count.digits[2..],
        2,
        colour,
    );
    if !context.japanese
        && let Some(words) = context.command_words.first()
        && let Some(line) = words.get(WORD_ROW)
        && let Some(word) = line.get(WORD_AT..WORD_AT + WORD_LETTERS)
    {
        context.menus.window_letters(
            PAGE_ITEMS,
            row,
            WORD_COLUMN,
            word,
            WORD_LETTERS,
            colour,
        );
    }
}

/// `BattleGfxDrawItemList`: draws the lines of the item window that are in
/// view.
pub fn battle_gfx_draw_item_list(context: &mut ItemListContext<'_>) {
    let japanese = context.japanese;
    context.menus.window_page_clear(PAGE_ITEMS);
    for row in 0..list_rows_in_view(japanese) {
        let place = usize::from(context.menus.battle_menu.item_hand.top) + row;
        if place < BATTLE_ITEMS {
            let item = context.menus.battle_items[place];
            battle_gfx_draw_item_line(
                context,
                &item,
                row / list_columns(japanese),
                row % list_columns(japanese),
            );
        }
    }
    context.menus.battle_menu.item_hand_drawn = crate::btlgfx::menus::ListPlace {
        row: WINDOW_NONE,
        top: WINDOW_NONE,
    };
}

/// `BattleGfxItemListUp`: moves the list one line up, unless its first line
/// is at the top.
pub fn battle_gfx_item_list_up(context: &mut ItemListContext<'_>) {
    let step = list_columns(context.japanese) as u8;
    let top = context.menus.battle_menu.item_hand.top;
    context.menus.battle_menu.item_hand.top = top.saturating_sub(step);
    battle_gfx_draw_item_list(context);
}

/// `BattleGfxItemListDown`: moves the list one line down, as far as it goes.
pub fn battle_gfx_item_list_down(context: &mut ItemListContext<'_>) {
    if context.menus.battle_menu.item_hand.top < LAST_ITEM_TOP {
        let step = list_columns(context.japanese) as u8;
        let top = context.menus.battle_menu.item_hand.top;
        context.menus.battle_menu.item_hand.top = top.saturating_add(step);
        battle_gfx_draw_item_list(context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::{BattleItem, FIELD_OVER_LETTERS, LETTER_BLANK};

    #[test]
    fn item_lines_show_name_count_and_move_through_list() {
        let mut menus = MenusState::default();
        menus.battle_items[10] = BattleItem {
            item: 1,
            count: 3,
            unusable: false,
            users: 0,
            reach: 0,
        };
        menus.battle_menu.item_hand.top = 10;
        let mut names = vec![[0u8; NAME_ROW]; ITEM_NAMES];
        names[1][0] = 0x20;
        names[1][1] = 0x41;
        let mut words = vec![[[0u8; 7]; 6]; 2];
        words[0][5][2] = 0x50;
        let mut context = ItemListContext {
            menus: &mut menus,
            item_names: &names,
            command_words: &words,
            japanese: false,
        };
        battle_gfx_draw_item_list(&mut context);
        assert_eq!(
            context.menus.window_text[PAGE_ITEMS][1][3].tile,
            FIELD_OVER_LETTERS + 0x81
        );
        assert_eq!(
            context.menus.window_text[PAGE_ITEMS][1][3 + 11].tile,
            FIELD_OVER_LETTERS + 0x5F
        );
        context.menus.battle_items[10] = BattleItem {
            item: 1,
            count: 3,
            unusable: true,
            users: 0x80,
            reach: 0,
        };
        battle_gfx_draw_item_list(&mut context);
        assert_eq!(
            context.menus.window_text[PAGE_ITEMS][1][3].palette,
            TEXT_WHITE
        );
        battle_gfx_item_list_down(&mut context);
        assert_eq!(context.menus.battle_menu.item_hand.top, 11);
        battle_gfx_item_list_up(&mut context);
        assert_eq!(context.menus.battle_menu.item_hand.top, 10);
        let _ = (LETTER_BLANK, list_rows_in_view(true));
    }
}

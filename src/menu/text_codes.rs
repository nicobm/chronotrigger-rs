//! `text_codes.c`: the menus' texts: the letters, and the codes among them
//! that place, colour and fill in names and numbers.

use crate::data::format::BlockSet;
use crate::data::tables::enums::MenuTextCodes;
use crate::data::tables::{CHARACTERS, NAME_LETTERS};
use crate::menu::text_numbers::menu_number_write;
use crate::menu::{
    menu_letter_cell, number_digits, MenuState, LETTER_BLANK, LOOK_IN_FRONT, LOOK_PAGE,
    LOOK_PALETTE, MENU_ROW, TEXT_ONE_ROW,
};
use crate::system::game::{Abilities, Character, BAG_PLACES, CHARACTERS as GAME_CHARACTERS, MARCHERS};
use crate::video::lines::Cell;

pub const TEXT_LOOKS: usize = 11;
pub const LOOK_FEW_HP: u8 = 11;
pub const LOOK_NEXT_TECHNIQUE: u8 = 12;
pub const LOOK_PLAIN: u8 = 13;

pub const VALUE_NAME: u8 = 0;
pub const VALUE_LEVEL: u8 = 1;
pub const VALUE_HP: u8 = 2;
pub const VALUE_HP_MOST: u8 = 3;
pub const VALUE_MP: u8 = 4;
pub const VALUE_MP_MOST: u8 = 5;
pub const VALUE_ATTACK: u8 = 6;
pub const VALUE_DEFENCE: u8 = 7;
pub const VALUE_POWER: u8 = 8;
pub const VALUE_STAMINA: u8 = 9;
pub const VALUE_SPEED: u8 = 10;
pub const VALUE_MAGIC: u8 = 11;
pub const VALUE_ACCURACY: u8 = 12;
pub const VALUE_EVASION: u8 = 13;
pub const VALUE_MAGIC_DEFENCE: u8 = 14;
pub const VALUE_EXPERIENCE: u8 = 15;
pub const VALUE_NEXT_LEVEL: u8 = 16;
pub const VALUE_NEXT_TECHNIQUE: u8 = 17;
pub const VALUE_NEW_POWER: u8 = 18;
pub const VALUE_NEW_STAMINA: u8 = 19;
pub const VALUE_NEW_SPEED: u8 = 20;
pub const VALUE_NEW_MAGIC: u8 = 21;
pub const VALUE_NEW_ACCURACY: u8 = 22;
pub const VALUE_NEW_EVASION: u8 = 23;
pub const VALUE_NEW_MAGIC_DEFENCE: u8 = 24;
pub const VALUE_NEW_ATTACK: u8 = 25;
pub const VALUE_NEW_DEFENCE: u8 = 26;
pub const VALUE_NEW_HP_MOST: u8 = 27;
pub const VALUE_MONEY_SHOWN: u8 = 28;
pub const VALUE_MONEY: u8 = 29;
pub const VALUE_SLOT_MONEY: u8 = 30;
pub const VALUE_SLOT_SAVES: u8 = 31;
pub const VALUE_COST: u8 = 32;
pub const VALUE_COUNT: u8 = 33;
pub const VALUE_PIECES: u8 = 34;
pub const VALUE_TRADE_SUM: u8 = 35;
pub const VALUE_ENTERED_NAME: u8 = 36;
pub const VALUE_WEARER: u8 = 64;

pub const TEXT_END: u8 = 0;
pub const TEXT_FIRST_LETTER: u8 = 16;

/// The text-side globals of the menus.
#[derive(Clone, Debug)]
pub struct MenuTextState {
    pub jp: bool,
    pub letter_look: u8,
    pub text_slot_money: u32,
    pub text_trade_sum: u32,
    pub text_slot_saves: u16,
    pub text_cost: u8,
    pub text_count: u8,
    pub text_pieces: u8,
    pub text_entered_name: [u8; NAME_LETTERS],
    pub text_names: [[u8; NAME_LETTERS]; CHARACTERS],
    pub work_text: [u8; 32],
    pub text_sign: Cell,
    pub text_looks: [u8; TEXT_LOOKS],
    pub hit_points_look: u8,
    pub next_technique_look: u8,
    pub member_copy: Character,
    pub member_name: [u8; NAME_LETTERS],
    pub new_abilities: Abilities,
    pub new_attack: u8,
    pub new_defence: u8,
    pub new_most_hit_points: u16,
    pub money: u32,
    pub money_shown: u32,
    pub member_shown: u8,
    pub member_row: u8,
    pub member_is_waiting: bool,
    pub member_list: [u8; MARCHERS + 1],
    pub member_places: [u8; MARCHERS],
    pub party_count: u8,
    pub members_count: u8,
    pub members_shown_count: u8,
    pub low_hit_points: [u16; GAME_CHARACTERS],
    pub wearable_items: [u8; BAG_PLACES],
    pub wearable_counts: [u8; BAG_PLACES],
    pub wearable_count: u8,
    pub wearable_scroll: u8,
    pub equipment_place: u8,
    pub bag_hidden: bool,
    pub bag_put_by: bool,
    pub items_put_by: [u8; BAG_PLACES],
    pub counts_put_by: [u8; BAG_PLACES],
    pub shop_member_wears: [bool; GAME_CHARACTERS],
    pub shop_members: [u8; GAME_CHARACTERS],
    pub shop_member_count: u8,
    pub things_taken_away: bool,
    pub not_on_world_map: bool,
    pub no_shelter_here: bool,
    pub active_members_only: bool,
    pub bag_cursor: u8,
    pub bag_scroll: u8,
    pub item_chosen: u8,
    pub item_place: u8,
    pub first_place: u8,
    pub shop_ware: u8,
    pub shop_ware_owned: u8,
    pub shop_row_shown: u8,
    pub pieces_most: u8,
    pub piece_price: u32,
    pub help_text_shown: u8,
    pub help_text_anew: bool,
    pub help_speed: u8,
    pub place_and_member_before: u8,
    pub saved_new_game_plus: bool,
    pub saved_rounds: u8,
    pub saved_last_place: u8,
    pub last_saved_place: u8,
}

impl Default for MenuTextState {
    fn default() -> Self {
        Self {
            jp: false,
            letter_look: 0,
            text_slot_money: 0,
            text_trade_sum: 0,
            text_slot_saves: 0,
            text_cost: 0,
            text_count: 0,
            text_pieces: 0,
            text_entered_name: [0; NAME_LETTERS],
            text_names: [[0; NAME_LETTERS]; CHARACTERS],
            work_text: [0; 32],
            text_sign: Cell::default(),
            text_looks: [0; TEXT_LOOKS],
            hit_points_look: 0,
            next_technique_look: 0,
            member_copy: Character::default(),
            member_name: [0; NAME_LETTERS],
            new_abilities: Abilities::default(),
            new_attack: 0,
            new_defence: 0,
            new_most_hit_points: 0,
            money: 0,
            money_shown: 0,
            member_shown: 0,
            member_row: 0,
            member_is_waiting: false,
            member_list: [0; MARCHERS + 1],
            member_places: [0; MARCHERS],
            party_count: 0,
            members_count: 0,
            members_shown_count: 0,
            low_hit_points: [0; GAME_CHARACTERS],
            wearable_items: [0; BAG_PLACES],
            wearable_counts: [0; BAG_PLACES],
            wearable_count: 0,
            wearable_scroll: 0,
            equipment_place: 0,
            bag_hidden: false,
            bag_put_by: false,
            items_put_by: [0; BAG_PLACES],
            counts_put_by: [0; BAG_PLACES],
            shop_member_wears: [false; GAME_CHARACTERS],
            shop_members: [0; GAME_CHARACTERS],
            shop_member_count: 0,
            things_taken_away: false,
            not_on_world_map: false,
            no_shelter_here: false,
            active_members_only: false,
            bag_cursor: 0,
            bag_scroll: 0,
            item_chosen: 0,
            item_place: 0,
            first_place: 0,
            shop_ware: 0,
            shop_ware_owned: 0,
            shop_row_shown: 0xFF,
            pieces_most: 0,
            piece_price: 0,
            help_text_shown: 0,
            help_text_anew: false,
            help_speed: 1,
            place_and_member_before: 0xFF,
            saved_new_game_plus: false,
            saved_rounds: 0,
            saved_last_place: 0xFF,
            last_saved_place: 0xFF,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Writing {
    at: u16,
    line: u16,
    mode: u8,
    left: u8,
}

/// `MenuTextSplitKana`: splits a kana with a voicing mark into the plain
/// kana and the mark, which goes into the row above.
fn menu_text_split_kana(letter: &mut u8) -> u8 {
    const VOICED: u8 = 0x40;
    const HALF_VOICED: u8 = 0x69;
    const OTHERS: u8 = 0x73;
    const MARK_VOICED: u8 = 0x71;
    const MARK_HALF_VOICED: u8 = 0x72;
    const VOICED_FROM: u8 = 0xC0;
    const HALF_VOICED_FROM: u8 = 0xE9;
    if *letter < VOICED || *letter >= OTHERS {
        return LETTER_BLANK;
    }
    if *letter >= HALF_VOICED {
        *letter = letter.wrapping_sub(HALF_VOICED_FROM);
        return MARK_HALF_VOICED;
    }
    *letter = letter.wrapping_sub(VOICED_FROM);
    MARK_VOICED
}

/// `MenuLetterWrite`: writes one letter as letter_look says.
pub fn menu_letter_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    at: u16,
    letter: u8,
    how: u8,
) -> u16 {
    if how & TEXT_ONE_ROW == 0 {
        let mut letter = letter;
        let above = if text.jp {
            menu_text_split_kana(&mut letter)
        } else {
            LETTER_BLANK
        };
        if text.jp || letter == LETTER_BLANK {
            let above_at = at.wrapping_sub(MENU_ROW as u16);
            if let Some(slot) = state.cell_mut(above_at) {
                *slot = menu_letter_cell(above, text.letter_look);
            }
        }
        if let Some(slot) = state.cell_mut(at) {
            *slot = menu_letter_cell(letter, text.letter_look);
        }
        return at.wrapping_add(1);
    }
    if let Some(slot) = state.cell_mut(at) {
        *slot = menu_letter_cell(letter, text.letter_look);
    }
    at.wrapping_add(1)
}

/// Same as `MenuLetterWrite` but usable by the number writer without a full
/// text state.
pub fn menu_letter_cell_for(letter: u8, look: u8) -> Cell {
    menu_letter_cell(letter, look)
}

fn value_of(text: &MenuTextState, value: u8) -> u32 {
    let of = &text.member_copy;
    match value {
        VALUE_LEVEL => u32::from(of.level),
        VALUE_HP => u32::from(of.hp),
        VALUE_HP_MOST => u32::from(of.hp_most_with_gear),
        VALUE_MP => u32::from(of.mp),
        VALUE_MP_MOST => u32::from(of.mp_most),
        VALUE_ATTACK => u32::from(of.attack),
        VALUE_DEFENCE => u32::from(of.defence),
        VALUE_POWER => u32::from(of.with_gear.power),
        VALUE_STAMINA => u32::from(of.with_gear.stamina),
        VALUE_SPEED => u32::from(of.with_gear.speed),
        VALUE_MAGIC => u32::from(of.with_gear.magic),
        VALUE_ACCURACY => u32::from(of.with_gear.accuracy),
        VALUE_EVASION => u32::from(of.with_gear.evasion),
        VALUE_MAGIC_DEFENCE => u32::from(of.with_gear.magic_defence),
        VALUE_EXPERIENCE => of.experience,
        VALUE_NEXT_LEVEL => u32::from(of.experience_wanted),
        VALUE_NEXT_TECHNIQUE => u32::from(of.points_wanted),
        VALUE_NEW_POWER => u32::from(text.new_abilities.power),
        VALUE_NEW_STAMINA => u32::from(text.new_abilities.stamina),
        VALUE_NEW_SPEED => u32::from(text.new_abilities.speed),
        VALUE_NEW_MAGIC => u32::from(text.new_abilities.magic),
        VALUE_NEW_ACCURACY => u32::from(text.new_abilities.accuracy),
        VALUE_NEW_EVASION => u32::from(text.new_abilities.evasion),
        VALUE_NEW_MAGIC_DEFENCE => u32::from(text.new_abilities.magic_defence),
        VALUE_NEW_ATTACK => u32::from(text.new_attack),
        VALUE_NEW_DEFENCE => u32::from(text.new_defence),
        VALUE_NEW_HP_MOST => u32::from(text.new_most_hit_points),
        VALUE_MONEY_SHOWN => text.money_shown,
        VALUE_MONEY => text.money,
        VALUE_SLOT_MONEY => text.text_slot_money,
        VALUE_SLOT_SAVES => u32::from(text.text_slot_saves),
        VALUE_COST => u32::from(text.text_cost),
        VALUE_COUNT => u32::from(text.text_count),
        VALUE_PIECES => u32::from(text.text_pieces),
        VALUE_TRADE_SUM => text.text_trade_sum,
        _ => 0,
    }
}

fn name_of(text: &MenuTextState, value: u8) -> &[u8] {
    if value >= VALUE_WEARER {
        let at = usize::from(value - VALUE_WEARER);
        return text.text_names.get(at).map_or(&[], <[u8; NAME_LETTERS]>::as_slice);
    }
    if value == VALUE_ENTERED_NAME {
        &text.text_entered_name
    } else {
        &text.member_name
    }
}

fn look_of(text: &MenuTextState, number: u8) -> u8 {
    if usize::from(number) < TEXT_LOOKS {
        return text.text_looks.get(usize::from(number)).copied().unwrap_or(0);
    }
    if number == LOOK_FEW_HP {
        text.hit_points_look
    } else if number == LOOK_NEXT_TECHNIQUE {
        text.next_technique_look
    } else {
        0
    }
}

fn byte_at(text: &[u8], at: usize) -> u8 {
    text.get(at).copied().unwrap_or(TEXT_END)
}

/// `MenuTextName`: code 5: writes a name in a field five letters wide.
fn menu_text_name(state: &mut MenuState, text: &mut MenuTextState, to: &mut Writing, value: u8) {
    const FIELD: u16 = (NAME_LETTERS - 1) as u16;
    let left = FIELD as u8;
    let mut name = Writing {
        at: to.at,
        line: to.line,
        mode: if text.jp { 0 } else { TEXT_ONE_ROW },
        left,
    };
    let source = name_of(text, value).to_vec();
    run(state, text, &mut name, &source, 0);
    while name.at < to.at.wrapping_add(FIELD) {
        name.at = menu_letter_write(state, text, name.at, LETTER_BLANK, name.mode);
    }
    to.at = to.at.wrapping_add(FIELD);
}

/// `MenuTextNumberBelow`: code 12: writes a number of two digits, or two
/// marks when it is as high as it can be.
fn menu_text_number_below(state: &mut MenuState, text: &mut MenuTextState, to: &mut Writing, limit: u8, value: u8) {
    const NUMBER_LIMITS: [u32; 7] = [99, 16, 99, 99, 99, 99, 99];
    const MARK: u8 = 0x2F;
    const TWO_DIGITS: u8 = 2;
    let number = value_of(text, value);
    let max = NUMBER_LIMITS[usize::from(limit) % NUMBER_LIMITS.len()];
    if number < max {
        to.at = menu_number_write(state, text, to.at, number, number_digits(TWO_DIGITS));
        return;
    }
    for _ in 0..TWO_DIGITS {
        if let Some(slot) = state.cell_mut(to.at) {
            *slot = menu_letter_cell(MARK, text.letter_look);
        }
        to.at = to.at.wrapping_add(1);
    }
}

/// `MenuTextCode`: follows a code in a text and gives back the cursor behind
/// it.
fn menu_text_code(
    state: &mut MenuState,
    text: &mut MenuTextState,
    to: &mut Writing,
    source: &[u8],
    mut at: usize,
) -> usize {
    const LINE_ROWS: u16 = 2;
    let code = byte_at(source, at);
    at += 1;
    if code == MenuTextCodes::NewLine as u8 {
        let step = if to.mode & TEXT_ONE_ROW != 0 {
            MENU_ROW as u16
        } else {
            LINE_ROWS * MENU_ROW as u16
        };
        to.line = to.line.wrapping_add(step);
        to.at = to.line;
        return at;
    }
    if code == MenuTextCodes::GoTo as u8 {
        to.line = state.base.wrapping_add(
            (u16::from(byte_at(source, at + 1)) * MENU_ROW as u16)
                .wrapping_add(u16::from(byte_at(source, at))),
        );
        to.at = to.line;
        return at + 2;
    }
    if code == MenuTextCodes::Number as u8 {
        to.at = menu_number_write(
            state,
            text,
            to.at,
            value_of(text, byte_at(source, at)),
            byte_at(source, at + 1),
        );
        return at + 2;
    }
    if code == MenuTextCodes::Insert as u8 {
        let insert = text.work_text;
        run(state, text, to, &insert, 0);
        return at;
    }
    if code == MenuTextCodes::Name as u8 {
        let value = byte_at(source, at);
        menu_text_name(state, text, to, value);
        return at + 1;
    }
    if code == MenuTextCodes::Palette as u8 {
        let number = byte_at(source, at);
        text.letter_look = (text.letter_look & !LOOK_PALETTE) | (look_of(text, number) & LOOK_PALETTE);
        return at + 1;
    }
    if code == MenuTextCodes::Sign as u8 {
        if let Some(slot) = state.cell_mut(to.at) {
            *slot = text.text_sign;
        }
        to.at = to.at.wrapping_add(1);
        to.left = to.left.wrapping_sub(1);
        return at;
    }
    if code == MenuTextCodes::Blanks as u8 {
        let count = byte_at(source, at);
        for _ in 0..count {
            to.at = menu_letter_write(state, text, to.at, LETTER_BLANK, to.mode);
        }
        return at + 1;
    }
    if code == MenuTextCodes::Mode as u8 {
        to.mode = byte_at(source, at);
        return at + 1;
    }
    if code == MenuTextCodes::Look as u8 {
        text.letter_look = byte_at(source, at);
        return at + 1;
    }
    if code == MenuTextCodes::NumberBelow as u8 {
        let limit = byte_at(source, at);
        let value = byte_at(source, at + 1);
        menu_text_number_below(state, text, to, limit, value);
        return at + 2;
    }
    at
}

/// `MenuTextRun`: writes letters and follows codes until the text ends or
/// enough letters are written.
fn run(state: &mut MenuState, text: &mut MenuTextState, to: &mut Writing, source: &[u8], mut at: usize) {
    let mut guard = 0usize;
    while byte_at(source, at) != TEXT_END {
        guard += 1;
        if guard > 4096 {
            break;
        }
        let code = byte_at(source, at);
        if code < TEXT_FIRST_LETTER {
            let next = menu_text_code(state, text, to, source, at);
            if next <= at {
                at += 1;
            } else {
                at = next;
            }
            continue;
        }
        to.at = menu_letter_write(state, text, to.at, code, to.mode);
        at += 1;
        to.left = to.left.wrapping_sub(1);
        if to.left == 0 {
            break;
        }
    }
}

/// `MenuTextWrite`: writes a text on a page. At the end the letters are
/// plain again, on the same page of tiles and before the layers behind them
/// if they were.
pub fn menu_text_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    at: u16,
    source: &[u8],
    how: u8,
) -> u16 {
    let mut to = Writing {
        at,
        line: at,
        mode: how & TEXT_ONE_ROW,
        left: how & !TEXT_ONE_ROW,
    };
    run(state, text, &mut to, source, 0);
    text.letter_look &= LOOK_PAGE | LOOK_IN_FRONT;
    to.at
}

/// `MenuTextShow`: writes one of the menus' fixed texts. Window command 6
/// does it.
pub fn menu_text_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    texts: &BlockSet<'_>,
    number: u8,
    column: u8,
    row: u8,
    how: u8,
) {
    let at = state.base.wrapping_add(
        (u16::from(row) * MENU_ROW as u16).wrapping_add(u16::from(column)),
    );
    let source = texts.get(usize::from(number)).unwrap_or(&[]);
    let _ = menu_text_write(state, text, at, source, how);
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_numbers::{menu_item_name_write, menu_number_write, menu_tech_name_write, menu_time_write};
    use crate::data::tables::text::NAME_PICTURE;
    use crate::menu::{menu_at, NUMBER_ZERO_BLANK, NUMBER_ZEROS};

    fn state() -> (MenuState, MenuTextState) {
        let mut resources = crate::video::picture::VideoResources::new();
        (MenuState::new(&mut resources), MenuTextState::default())
    }

    #[test]
    fn letters_kana_and_kana_marks_go_into_cells() {
        let (mut cells, mut text) = state();
        text.letter_look = 0x28;
        let at = menu_letter_write(&mut cells, &mut text, 64, 0x41, 0);
        assert_eq!(at, 65);
        assert_eq!(cells.cell(64).tile, 0x41);
        assert_eq!(cells.cell(64).palette, 2);
        assert_eq!(cells.cell(64).priority, 1);
        assert_eq!(cells.cell(64 - MENU_ROW as u16).tile, 0);
        let _ = menu_letter_write(&mut cells, &mut text, 64, LETTER_BLANK, 0);
        assert_eq!(cells.cell(64 - MENU_ROW as u16).tile, LETTER_BLANK as u16);
        assert_eq!(cells.cell(64).tile, LETTER_BLANK as u16);
        text.jp = true;
        let at = menu_letter_write(&mut cells, &mut text, 64, 0x45, 0);
        assert_eq!(at, 65);
        assert_eq!(cells.cell(64).tile, 0x85);
        assert_eq!(cells.cell(64 - MENU_ROW as u16).tile, 0x71);
        let _ = menu_letter_write(&mut cells, &mut text, 64, 0x45, TEXT_ONE_ROW);
    }

    #[test]
    fn text_codes_write_letters_names_numbers_and_colours() {
        let (mut cells, mut text) = state();
        text.text_looks[2] = 0x04;
        text.member_name = [0x61, 0x62, 0, 0, 0, 0];
        text.member_copy.level = 7;
        text.text_sign = Cell {
            tile: 0x99,
            palette: 1,
            ..Cell::default()
        };
        let text_bytes = [
            MenuTextCodes::Look as u8,
            0x28,
            0x41,
            MenuTextCodes::Palette as u8,
            2,
            0x42,
            MenuTextCodes::NewLine as u8,
            0x43,
            MenuTextCodes::Name as u8,
            VALUE_NAME,
            MenuTextCodes::Blanks as u8,
            2,
            MenuTextCodes::Sign as u8,
            MenuTextCodes::Number as u8,
            VALUE_LEVEL,
            NUMBER_ZEROS | number_digits(2),
            MenuTextCodes::Mode as u8,
            TEXT_ONE_ROW,
            MenuTextCodes::NumberBelow as u8,
            0,
            VALUE_NEW_HP_MOST,
            MenuTextCodes::Insert as u8,
            MenuTextCodes::GoTo as u8,
            3,
            3,
            0x44,
            MenuTextCodes::End as u8,
        ];
        text.work_text[0] = 0x7A;
        text.work_text[1] = MenuTextCodes::End as u8;
        let start = menu_at(0, 0, 2);
        let end = menu_text_write(&mut cells, &mut text, start, &text_bytes, 0);
        assert_eq!(cells.cell(start).tile, 0x41);
        assert_eq!(cells.cell(start).palette, 2);
        assert_eq!(cells.cell(start + 1).tile, 0x42);
        assert_eq!(cells.cell(start + 1).palette, 1);
        let second_line = start + 2 * MENU_ROW as u16;
        assert_eq!(cells.cell(second_line).tile, 0x43);
        assert_eq!(cells.cell(second_line + 1).tile, 0x61);
        assert_eq!(cells.cell(second_line + 2).tile, 0x62);
        for offset in 3..=7 {
            assert_eq!(cells.cell(second_line + offset).tile, LETTER_BLANK as u16);
        }
        assert_eq!(cells.cell(second_line + 8).tile, 0x99);
        assert_eq!(cells.cell(second_line + 9).tile, 0xD4);
        assert_eq!(cells.cell(second_line + 10).tile, 0xD4 + 7);
        assert_eq!(cells.cell(second_line + 11).tile, LETTER_BLANK as u16);
        assert_eq!(cells.cell(second_line + 12).tile, 0xD4);
        assert_eq!(cells.cell(second_line + 13).tile, 0x7A);
        let goto = cells.cell(menu_at(0, 3, 3));
        assert_eq!(goto.tile, 0x44);
        assert_eq!(end, menu_at(0, 3, 3) + 1);
        assert_eq!(text.letter_look, LOOK_IN_FRONT);
    }

    #[test]
    fn number_time_and_name_writers_use_table_names() {
        let (mut cells, mut text) = state();
        let at = menu_number_write(&mut cells, &mut text, 0, 7, number_digits(2));
        assert_eq!(at, 2);
        assert_eq!(cells.cell(0).tile, LETTER_BLANK as u16);
        assert_eq!(cells.cell(1).tile, 0xD4 + 7);
        let at = menu_number_write(&mut cells, &mut text, 0, 7, NUMBER_ZEROS | number_digits(2));
        assert_eq!(at, 2);
        assert_eq!(cells.cell(0).tile, 0xD4);
        let at = menu_number_write(
            &mut cells,
            &mut text,
            0,
            0,
            NUMBER_ZERO_BLANK | number_digits(2),
        );
        assert_eq!(at, 2);
        assert_eq!(cells.cell(1).tile, LETTER_BLANK as u16);

        let time = crate::system::game::PlayTime {
            hour_tens: 0,
            hour_ones: 1,
            minute_tens: 2,
            minute_ones: 3,
            ..Default::default()
        };
        let at = menu_time_write(&mut cells, &mut text, 10, &time);
        assert_eq!(at, 15);
        assert_eq!(cells.cell(10).tile, 0xD4);
        assert_eq!(cells.cell(11).tile, 0xD5);
        assert_eq!(cells.cell(12).tile, 0x2D);
        assert_eq!(cells.cell(13).tile, 0xD4 + 2);
        assert_eq!(cells.cell(14).tile, 0xD4 + 3);

        let item_names = vec![[0x41, 0x42, 0, 0, 0, 0, 0, 0, 0, 0, 0]];
        let at = menu_item_name_write(&mut cells, &mut text, 20, 0, &item_names);
        assert_eq!(at, 22);
        assert_eq!(cells.cell(20).tile, 0x41);
        assert_eq!(cells.cell(21).tile, 0x42);

        let tech_names = vec![[NAME_PICTURE, 0x51, 0x52, 0, 0, 0, 0, 0, 0, 0, 0]];
        let at = menu_tech_name_write(&mut cells, &mut text, 30, 0, true, &tech_names);
        assert_eq!(at, 33);
        assert_eq!(cells.cell(30).tile, 0x2F);
        let at = menu_tech_name_write(&mut cells, &mut text, 30, 0, false, &tech_names);
        assert_eq!(at, 32);
        assert_eq!(cells.cell(30).tile, 0x51);

        let texts = BlockSet::from_parts(vec![0, 4], &[0x41, 0x42, 0, 0]);
        cells.base = 100;
        menu_text_show(&mut cells, &mut text, &texts, 0, 2, 1, 0);
        assert_eq!(cells.cell(100 + MENU_ROW as u16 + 2).tile, 0x41);
    }
}

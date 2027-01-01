//! `text_numbers.c`: numbers in the menus' texts, the time played, and the
//! names of items and techniques.

use crate::data::tables::text::{NAME_PICTURE, NAME_ROW};
use crate::menu::text_codes::{menu_letter_cell_for, MenuTextState};
use crate::menu::{
    number_digits, MenuState, LETTER_BLANK, NUMBER_BYTES, NUMBER_ZERO_BLANK, NUMBER_ZEROS,
};
use crate::system::game::PlayTime;

const DIGITS: u8 = 4;
const DIGITS_BITS: u8 = 7;
const TEN: u32 = 10;

/// `MenuNumberWrite`: writes a number in decimal digits, the highest first.
/// In front of it are blanks, or zeros when `how` asks for them; the last
/// digit is there even when it is 0, unless `how` says so.
pub fn menu_number_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    mut at: u16,
    mut number: u32,
    how: u8,
) -> u16 {
    let digits = (how >> DIGITS & DIGITS_BITS) + 1;
    let bytes = u32::from(how & NUMBER_BYTES);
    let mut blanks = how & NUMBER_ZEROS == 0;
    let mut place = 1u32;
    if bytes != 0 {
        let bits = bytes * 8;
        number &= (1u32 << bits).wrapping_sub(1);
    }
    for _ in 1..digits {
        place = place.wrapping_mul(TEN);
    }
    while place != 0 {
        let digit = (number / place % TEN) as u8;
        if place == 1 && how & NUMBER_ZERO_BLANK == 0 {
            blanks = false;
        }
        blanks = blanks && digit == 0;
        let cell = if blanks {
            menu_letter_cell_for(LETTER_BLANK, text.letter_look)
        } else {
            let base = if text.jp { 0x73 } else { 0xD4 };
            menu_letter_cell_for(digit + base, text.letter_look)
        };
        if let Some(slot) = state.cell_mut(at) {
            *slot = cell;
        }
        at = at.wrapping_add(1);
        place /= TEN;
    }
    at
}

/// `MenuTimeWrite`: writes the time played: hours and minutes with a mark
/// between them. From a hundred hours on it stays at 99 and 59.
pub fn menu_time_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    mut at: u16,
    time: &PlayTime,
) -> u16 {
    const MOST_HOURS: u32 = 99;
    const MOST_MINUTES: u32 = 59;
    const COLON: u8 = 0x2D;
    const HOW: u8 = NUMBER_ZEROS;
    let how = HOW | number_digits(2);
    let mut hours = u32::from(time.hour_tens) * 10 + u32::from(time.hour_ones);
    let mut minutes = u32::from(time.minute_tens) * 10 + u32::from(time.minute_ones);
    if time.past_hundred_hours {
        hours = MOST_HOURS;
        minutes = MOST_MINUTES;
    }
    at = menu_number_write(state, text, at, hours, how);
    if let Some(slot) = state.cell_mut(at) {
        *slot = menu_letter_cell_for(COLON, text.letter_look);
    }
    at = at.wrapping_add(1);
    menu_number_write(state, text, at, minutes, how)
}

/// `MenuItemNameWrite`: writes an item's name, all the letters it can have.
pub fn menu_item_name_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    at: u16,
    item: u8,
    item_names: &[[u8; NAME_ROW]],
) -> u16 {
    let name = item_names.get(usize::from(item)).map_or(&[][..], <[u8; NAME_ROW]>::as_slice);
    let how = if text.jp { 9 } else { 11 };
    crate::menu::text_codes::menu_text_write(state, text, at, name, how)
}

/// `MenuTechNameWrite`: the same for a technique. The sign that some have as
/// their first letter can be left out.
pub fn menu_tech_name_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    at: u16,
    technique: u8,
    picture: bool,
    technique_names: &[[u8; NAME_ROW]],
) -> u16 {
    let mut name = technique_names
        .get(usize::from(technique))
        .map_or(&[][..], <[u8; NAME_ROW]>::as_slice);
    let mut letters = if text.jp { 8 } else { 11 };
    if !picture && name.first() == Some(&NAME_PICTURE) {
        name = name.get(1..).unwrap_or(&[]);
        letters -= 1;
    }
    crate::menu::text_codes::menu_text_write(state, text, at, name, letters)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::NUMBER_ZEROS;

    #[test]
    fn number_writer_places_digits_and_blanks() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let at = menu_number_write(&mut state, &mut text, 4, 12, number_digits(3));
        assert_eq!(at, 7);
        assert_eq!(state.cell(4).tile, LETTER_BLANK as u16);
        assert_eq!(state.cell(5).tile, 0xD4 + 1);
        assert_eq!(state.cell(6).tile, 0xD4 + 2);
        let at = menu_number_write(
            &mut state,
            &mut text,
            8,
            9,
            NUMBER_ZEROS | number_digits(2),
        );
        assert_eq!(at, 10);
        assert_eq!(state.cell(8).tile, 0xD4);
        assert_eq!(state.cell(9).tile, 0xD4 + 9);
    }
}

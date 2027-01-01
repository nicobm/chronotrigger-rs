//! `event_variables.c`: event commands that set the scripts' variables and
//! the story's bytes, and reckon with them.

use crate::field::object_heading::field_random;
use crate::field::{
    event_byte, event_go_on, event_low_byte, event_variable, event_variable_mut, event_word,
    EventNext, FieldState,
};
use crate::system::game::{story_byte, Game, STORY_BYTES};

fn low_byte_at(state: &FieldState, at: u16) -> u8 {
    event_variable(state, at) as u8
}

fn bit_of(number: u8) -> u8 {
    1u8 << (number & 7)
}

fn story_at(game: &Game, at: u16) -> u8 {
    game.story.get(usize::from(at)).copied().unwrap_or(0)
}

fn set_story(game: &mut Game, at: u16, value: u8) {
    if let Some(slot) = game.story.get_mut(usize::from(at)) {
        *slot = value;
    }
}

/// `EventSetByte`: event command $4F.
#[must_use]
pub fn event_set_byte(state: &mut FieldState, at: u16) -> EventNext {
    let value = event_byte(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventSetWord`: event command $50.
#[must_use]
pub fn event_set_word(state: &mut FieldState, at: u16) -> EventNext {
    let value = event_word(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(3)) {
        *variable = value;
    }
    event_go_on(at.wrapping_add(4))
}

/// `EventCopyByte`: event command $51.
#[must_use]
pub fn event_copy_byte(state: &mut FieldState, at: u16) -> EventNext {
    let value = low_byte_at(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventCopyWord`: event command $52.
#[must_use]
pub fn event_copy_word(state: &mut FieldState, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        *variable = value;
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventGetFlagByte`: event command $53.
#[must_use]
pub fn event_get_flag_byte(state: &mut FieldState, game: &Game, at: u16) -> EventNext {
    let value = story_at(game, event_word(state, at.wrapping_add(1)));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(3)) {
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(4))
}

/// `EventGetFlagWord`: event command $54.
#[must_use]
pub fn event_get_flag_word(state: &mut FieldState, game: &Game, at: u16) -> EventNext {
    let which = event_word(state, at.wrapping_add(1));
    let low = story_at(game, which);
    let high = story_at(game, which.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(3)) {
        *variable = u16::from(low) | (u16::from(high) << 8);
    }
    event_go_on(at.wrapping_add(4))
}

/// `EventGetStory`: event command $55.
#[must_use]
pub fn event_get_story(state: &mut FieldState, game: &Game, at: u16) -> EventNext {
    let progress = game
        .story
        .get(story_byte::PROGRESS)
        .copied()
        .unwrap_or(0);
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        event_low_byte(variable, progress);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetFlagByte`: event command $56.
#[must_use]
pub fn event_set_flag_byte(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let value = event_byte(state, at.wrapping_add(1));
    set_story(game, event_word(state, at.wrapping_add(2)), value);
    event_go_on(at.wrapping_add(4))
}

/// `EventPutFlagByte`: event command $58.
#[must_use]
pub fn event_put_flag_byte(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    let value = low_byte_at(state, at.wrapping_add(1));
    set_story(game, event_word(state, at.wrapping_add(2)), value);
    event_go_on(at.wrapping_add(4))
}

/// `EventPutFlagWord`: event command $59.
#[must_use]
pub fn event_put_flag_word(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1));
    let which = event_word(state, at.wrapping_add(2));
    set_story(game, which, value as u8);
    set_story(game, which.wrapping_add(1), (value >> 8) as u8);
    event_go_on(at.wrapping_add(4))
}

/// `EventSetStory`: event command $5A.
#[must_use]
pub fn event_set_story(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let value = event_byte(state, at.wrapping_add(1));
    if let Some(slot) = game.story.get_mut(story_byte::PROGRESS) {
        *slot = value;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventAddNumber`: event command $5B.
#[must_use]
pub fn event_add_number(state: &mut FieldState, at: u16) -> EventNext {
    let add = event_byte(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        let value = (*variable as u8).wrapping_add(add);
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventAddByte`: event command $5D.
#[must_use]
pub fn event_add_byte(state: &mut FieldState, at: u16) -> EventNext {
    let add = low_byte_at(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        let value = (*variable as u8).wrapping_add(add);
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventAddWord`: event command $5E.
#[must_use]
pub fn event_add_word(state: &mut FieldState, at: u16) -> EventNext {
    let add = event_variable(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        *variable = variable.wrapping_add(add);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventSubtractNumber`: event command $5F.
#[must_use]
pub fn event_subtract_number(state: &mut FieldState, at: u16) -> EventNext {
    let minus = event_byte(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        let value = (*variable as u8).wrapping_sub(minus);
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventSubtractWord`: event command $60.
#[must_use]
pub fn event_subtract_word(state: &mut FieldState, at: u16) -> EventNext {
    let minus = event_word(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(3)) {
        *variable = variable.wrapping_sub(minus);
    }
    event_go_on(at.wrapping_add(4))
}

/// `EventSubtractByte`: event command $61.
#[must_use]
pub fn event_subtract_byte(state: &mut FieldState, at: u16) -> EventNext {
    let minus = low_byte_at(state, at.wrapping_add(1));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        let value = (*variable as u8).wrapping_sub(minus);
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventSetBit`: event command $63.
#[must_use]
pub fn event_set_bit(state: &mut FieldState, at: u16) -> EventNext {
    let bit = bit_of(event_byte(state, at.wrapping_add(1)));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        *variable |= u16::from(bit);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventClearBit`: event command $64.
#[must_use]
pub fn event_clear_bit(state: &mut FieldState, at: u16) -> EventNext {
    let bit = bit_of(event_byte(state, at.wrapping_add(1)));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        *variable &= !u16::from(bit);
    }
    event_go_on(at.wrapping_add(3))
}

fn change_flag(state: &FieldState, game: &mut Game, at: u16, on: bool) {
    const SECOND_HALF: u8 = 0x80;
    let bit = event_byte(state, at.wrapping_add(1));
    let first = event_byte(state, at.wrapping_add(2));
    let index = usize::from(first)
        + if bit & SECOND_HALF != 0 {
            STORY_BYTES / 2
        } else {
            0
        };
    if let Some(flags) = game.story.get_mut(index) {
        if on {
            *flags |= bit_of(bit);
        } else {
            *flags &= !bit_of(bit);
        }
    }
}

/// `EventSetFlag`: event command $65.
#[must_use]
pub fn event_set_flag(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    change_flag(state, game, at, true);
    event_go_on(at.wrapping_add(3))
}

/// `EventClearFlag`: event command $66.
#[must_use]
pub fn event_clear_flag(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    change_flag(state, game, at, false);
    event_go_on(at.wrapping_add(3))
}

fn change_low_byte(
    state: &mut FieldState,
    at: u16,
    value: impl FnOnce(u8) -> u8,
) -> EventNext {
    let current = low_byte_at(state, at.wrapping_add(2));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        event_low_byte(variable, value(current));
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventAndNumber`: event command $67.
#[must_use]
pub fn event_and_number(state: &mut FieldState, at: u16) -> EventNext {
    let mask = event_byte(state, at.wrapping_add(1));
    change_low_byte(state, at, |value| value & mask)
}

/// `EventOrNumber`: event command $69.
#[must_use]
pub fn event_or_number(state: &mut FieldState, at: u16) -> EventNext {
    let mask = event_byte(state, at.wrapping_add(1));
    change_low_byte(state, at, |value| value | mask)
}

/// `EventXorNumber`: event command $6B.
#[must_use]
pub fn event_xor_number(state: &mut FieldState, at: u16) -> EventNext {
    let mask = event_byte(state, at.wrapping_add(1));
    change_low_byte(state, at, |value| value ^ mask)
}

/// `EventShiftRight`: event command $6F.
#[must_use]
pub fn event_shift_right(state: &mut FieldState, at: u16) -> EventNext {
    let places = event_byte(state, at.wrapping_add(1));
    let value = low_byte_at(state, at.wrapping_add(2));
    let shifted = if places == 0 || places > 7 {
        0
    } else {
        value >> places
    };
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        event_low_byte(variable, shifted);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventIncrementByte`: event command $71.
#[must_use]
pub fn event_increment_byte(state: &mut FieldState, at: u16) -> EventNext {
    change_low_byte(state, at.wrapping_sub(1), |value| value.wrapping_add(1))
}

/// `EventIncrementWord`: event command $72.
#[must_use]
pub fn event_increment_word(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        *variable = variable.wrapping_add(1);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventDecrementByte`: event command $73.
#[must_use]
pub fn event_decrement_byte(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        let value = (*variable as u8).wrapping_sub(1);
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetByteToOne`: event command $75.
#[must_use]
pub fn event_set_byte_to_one(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        event_low_byte(variable, 1);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetWordToOne`: event command $76.
#[must_use]
pub fn event_set_word_to_one(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        *variable = 1;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetByteToZero`: event command $77.
#[must_use]
pub fn event_set_byte_to_zero(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        event_low_byte(variable, 0);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventRandom`: event command $7F.
#[must_use]
pub fn event_random(
    state: &mut FieldState,
    random_numbers: &[u8],
    at: u16,
) -> EventNext {
    let value = field_random(state, random_numbers);
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;

    #[test]
    fn variable_and_story_commands_read_and_write() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        state.script_data[1] = 0x34;
        state.script_data[2] = 0;
        let _ = event_set_byte(&mut state, 0);
        assert_eq!(state.event_variables[0], 0x0034);
        state.script_data[1] = 0xAA;
        state.script_data[2] = 0xBB;
        state.script_data[3] = 1;
        let _ = event_set_word(&mut state, 0);
        assert_eq!(state.event_variables[1], 0xBBAA);
        state.script_data[1] = 1;
        state.script_data[2] = 2;
        let _ = event_copy_word(&mut state, 0);
        assert_eq!(state.event_variables[2], 0xBBAA);
        game.story[0x0010] = 0x77;
        state.script_data[1] = 0x10;
        state.script_data[2] = 0;
        state.script_data[3] = 0;
        let _ = event_get_flag_byte(&mut state, &game, 0);
        assert_eq!(state.event_variables[0], 0x0077);
        state.script_data[1] = 1;
        state.script_data[2] = 0x20;
        state.script_data[3] = 0;
        let _ = event_put_flag_word(&mut state, &mut game, 0);
        assert_eq!(game.story[0x20], 0xAA);
        assert_eq!(game.story[0x21], 0xBB);
        state.script_data[1] = 0x80 | 3;
        state.script_data[2] = 4;
        let _ = event_set_flag(&state, &mut game, 0);
        assert_eq!(game.story[256 + 4], 0x08);
        let _ = event_clear_flag(&state, &mut game, 0);
        assert_eq!(game.story[256 + 4], 0x00);
        state.script_data[1] = 6;
        state.script_data[2] = 2;
        let _ = event_add_number(&mut state, 0);
        assert_eq!(state.event_variables[2] as u8, 0xAAu8.wrapping_add(6));
        state.script_data[1] = 0xF0;
        state.script_data[2] = 2;
        let _ = event_and_number(&mut state, 0);
        assert_eq!(
            state.event_variables[2] as u8,
            0xAAu8.wrapping_add(6) & 0xF0
        );
        state.script_data[1] = 1;
        state.script_data[2] = 3;
        let _ = event_set_bit(&mut state, 0);
        assert_eq!(state.event_variables[3], 0x0002);
        state.script_data[1] = 1;
        let _ = event_set_word_to_one(&mut state, 0);
        assert_eq!(state.event_variables[1], 1);
        state.script_data[1] = 1;
        let _ = event_set_byte_to_zero(&mut state, 0);
        assert_eq!(state.event_variables[1], 0);
        let random = [0u8, 7, 9];
        state.script_data[1] = 0;
        let _ = event_random(&mut state, &random, 0);
        assert_eq!(state.event_variables[0], 0x0007);
        let mut fresh = FieldState::default();
        fresh.script_data[1] = 0;
        let _ = event_random(&mut fresh, &random, 0);
        assert_eq!(fresh.event_variables[0] as u8, 7);
        assert_eq!(fresh.field_random_index, 1);
    }
}

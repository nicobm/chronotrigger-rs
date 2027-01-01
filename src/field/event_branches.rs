//! `event_branches.c`: event commands that jump in the script, always or
//! if a comparison does not hold.

use crate::field::event_compare::{event_compare_bytes, event_compare_words};
use crate::field::{
    event_byte, event_go_on, event_if, event_variable, event_word, EventNext, FieldState,
};
use crate::system::game::story_byte;
use crate::system::game::{Game, STORY_BYTES};

/// `EventJumpForward`: jumps ahead in the script.
#[must_use]
pub fn event_jump_forward(state: &FieldState, at: u16) -> EventNext {
    let distance = u16::from(event_byte(state, at.wrapping_add(1)));
    event_go_on(at.wrapping_add(1).wrapping_add(distance))
}

/// `EventJumpBack`: jumps back in the script.
#[must_use]
pub fn event_jump_back(state: &FieldState, at: u16) -> EventNext {
    let distance = u16::from(event_byte(state, at.wrapping_add(1)));
    event_go_on(at.wrapping_add(1).wrapping_sub(distance))
}

/// `EventIfByte`: variable low byte compared with a byte.
#[must_use]
pub fn event_if_byte(state: &FieldState, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1)) as u8;
    let way = event_byte(state, at.wrapping_add(3));
    let other = event_byte(state, at.wrapping_add(2));
    event_if(
        state,
        event_compare_bytes(way, value, other),
        at.wrapping_add(4),
    )
}

/// `EventIfWord`: variable compared with a 16-bit word.
#[must_use]
pub fn event_if_word(state: &FieldState, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1));
    let other = event_word(state, at.wrapping_add(2));
    let way = event_byte(state, at.wrapping_add(4));
    event_if(
        state,
        event_compare_words(way, value, other),
        at.wrapping_add(5),
    )
}

/// `EventIfVariableByte`: low bytes of two variables compared.
#[must_use]
pub fn event_if_variable_byte(state: &FieldState, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1)) as u8;
    let other = event_variable(state, at.wrapping_add(2)) as u8;
    let way = event_byte(state, at.wrapping_add(3));
    event_if(
        state,
        event_compare_bytes(way, value, other),
        at.wrapping_add(4),
    )
}

/// `EventIfVariableWord`: two whole variables compared.
#[must_use]
pub fn event_if_variable_word(state: &FieldState, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1));
    let other = event_variable(state, at.wrapping_add(2));
    let way = event_byte(state, at.wrapping_add(3));
    event_if(
        state,
        event_compare_words(way, value, other),
        at.wrapping_add(4),
    )
}

/// `EventIfFlags`: a byte of the story compared with a byte.
#[must_use]
pub fn event_if_flags(state: &FieldState, game: &Game, at: u16) -> EventNext {
    const SECOND_HALF: u8 = 0x80;
    let way = event_byte(state, at.wrapping_add(3));
    let flags = usize::from(event_byte(state, at.wrapping_add(1)))
        + if way & SECOND_HALF != 0 {
            STORY_BYTES / 2
        } else {
            0
        };
    let story = game.story.get(flags).copied().unwrap_or(0);
    event_if(
        state,
        event_compare_bytes(way & !SECOND_HALF, story, event_byte(state, at.wrapping_add(2))),
        at.wrapping_add(4),
    )
}

/// `EventIfStoryBefore`: goes on if the story has not yet reached a point.
#[must_use]
pub fn event_if_story_before(state: &FieldState, game: &Game, at: u16) -> EventNext {
    let progress = game.story[story_byte::PROGRESS];
    event_if(
        state,
        progress < event_byte(state, at.wrapping_add(1)),
        at.wrapping_add(2),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;
    use crate::system::game::Game;

    #[test]
    fn jumps_and_branches_follow_the_script_bytes() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        state.script_data[1] = 3;
        assert_eq!(event_jump_forward(&state, 0).at, 4);
        state.script_data[11] = 3;
        assert_eq!(event_jump_back(&state, 10).at, 8);
        state.script_data[1] = 0;
        state.script_data[2] = 5;
        state.script_data[3] = 0;
        state.script_data[4] = 4;
        state.event_variables[0] = 5;
        let next = event_if_byte(&state, 0);
        assert_eq!(next.at, 5);
        assert!(next.more);
        state.script_data[4] = 2;
        state.event_variables[0] = 6;
        let next = event_if_byte(&state, 0);
        assert_eq!(next.at, 6);
        state.script_data[10] = 0x01;
        state.script_data[11] = 0x02;
        state.script_data[12] = 0;
        state.script_data[13] = 4;
        state.event_variables[1] = 0x0201;
        assert_eq!(event_if_word(&state, 9).at, 15);
        game.story[story_byte::PROGRESS] = 3;
        state.script_data[20] = 5;
        state.script_data[21] = 2;
        assert_eq!(event_if_story_before(&state, &game, 19).at, 22);
        assert!(event_if_story_before(&state, &game, 19).more);
    }
}

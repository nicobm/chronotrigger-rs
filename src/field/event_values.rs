//! `event_values.c`: event commands that fetch values for the script: the
//! answer of the last question, the party's leader, where an object stands and
//! which way it faces, and a byte of the game's own state.

use crate::data::tables::field::EventMemory;
use crate::field::object_ahead::{object_column, object_row};
use crate::field::{
    event_byte, event_go_on, event_if, event_low_byte, event_member_at, event_object_at,
    event_variable, event_variable_mut, event_word, EventNext, FieldState,
};
use crate::system::game::Game;

/// What the value commands ask of the game's own state.
pub trait FieldMemoryHost {
    fn event_memory_get(&self, memory: EventMemory, which: u16) -> u8;
}

/// `EventResultFromVariable`: event command $19.
#[must_use]
pub fn event_result_from_variable(state: &mut FieldState, at: u16) -> EventNext {
    let value = event_variable(state, at.wrapping_add(1));
    if let Some(object) = state
        .field_objects
        .get_mut(usize::from(state.current_object))
    {
        object.result = value;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventResultFromFlags`: event command $1C.
#[must_use]
pub fn event_result_from_flags(
    state: &mut FieldState,
    memory: &dyn FieldMemoryHost,
    at: u16,
) -> EventNext {
    let which = event_word(state, at.wrapping_add(1));
    let low = memory.event_memory_get(EventMemory::Story, which);
    let high = memory.event_memory_get(EventMemory::Story, which.wrapping_add(1));
    if let Some(object) = state
        .field_objects
        .get_mut(usize::from(state.current_object))
    {
        object.result = u16::from(low) | (u16::from(high) << 8);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventIfResult`: event command $1A.
#[must_use]
pub fn event_if_result(state: &FieldState, at: u16) -> EventNext {
    let result = state
        .field_objects
        .get(usize::from(state.current_object))
        .map_or(0, |object| object.result as u8);
    event_if(
        state,
        result == event_byte(state, at.wrapping_add(1)),
        at.wrapping_add(2),
    )
}

/// `EventGetLeader`: event command $20.
#[must_use]
pub fn event_get_leader(state: &mut FieldState, game: &Game, at: u16) -> EventNext {
    let leader = game.march.first().copied().unwrap_or(0);
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(1)) {
        event_low_byte(variable, leader);
    }
    event_go_on(at.wrapping_add(2))
}

fn store_place(state: &mut FieldState, object: Option<usize>, at: u16) -> EventNext {
    if let Some(object) = object.and_then(|index| state.field_objects.get(index)) {
        let column = object_column(object);
        let row = object_row(object);
        if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
            event_low_byte(variable, column);
        }
        if let Some(variable) = event_variable_mut(state, at.wrapping_add(3)) {
            event_low_byte(variable, row);
        }
    }
    event_go_on(at.wrapping_add(4))
}

/// `EventGetPlace`: event command $21.
#[must_use]
pub fn event_get_place(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    store_place(state, Some(object), at)
}

/// `EventGetMemberPlace`: event command $22.
#[must_use]
pub fn event_get_member_place(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_member_at(state, at.wrapping_add(1));
    store_place(state, object, at)
}

fn store_facing(state: &mut FieldState, object: Option<usize>, at: u16) -> EventNext {
    if let Some(facing) = object
        .and_then(|index| state.field_objects.get(index))
        .map(|object| object.facing)
        && let Some(variable) = event_variable_mut(state, at.wrapping_add(2))
    {
        event_low_byte(variable, facing);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventGetFacing`: event command $23.
#[must_use]
pub fn event_get_facing(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    store_facing(state, Some(object), at)
}

/// `EventGetMemberFacing`: event command $24.
#[must_use]
pub fn event_get_member_facing(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_member_at(state, at.wrapping_add(1));
    store_facing(state, object, at)
}

/// `EventSetSpriteTime`: event command $47, passed over.
#[must_use]
pub fn event_set_sprite_time(state: &FieldState, at: u16) -> EventNext {
    let _ = state;
    event_go_on(at.wrapping_add(2))
}

/// `EventReadByte`: event command $48.
#[must_use]
pub fn event_read_byte(
    state: &mut FieldState,
    memory: &dyn FieldMemoryHost,
    at: u16,
) -> EventNext {
    let what = event_byte(state, at.wrapping_add(1));
    let which = event_word(state, at.wrapping_add(2));
    let value = EventMemory::from_u8(what)
        .map_or(0, |memory_number| memory.event_memory_get(memory_number, which));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(4)) {
        event_low_byte(variable, value);
    }
    event_go_on(at.wrapping_add(5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, FieldState};
    use crate::system::game::Game;

    struct Memory {
        values: Vec<(EventMemory, u16, u8)>,
    }
    impl FieldMemoryHost for Memory {
        fn event_memory_get(&self, memory: EventMemory, which: u16) -> u8 {
            self.values
                .iter()
                .find(|&&(m, w, _)| m == memory && w == which)
                .map_or(0, |&(_, _, value)| value)
        }
    }

    #[test]
    fn value_commands_read_result_leader_place_facing_and_memory() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let memory = Memory {
            values: vec![
                (EventMemory::Story, 1, 0x34),
                (EventMemory::Story, 2, 0x12),
                (EventMemory::Money, 3, 0x56),
            ],
        };
        state.current_object = 0;
        state.event_variables[0] = 0xABCD;
        state.script_data[1] = 0;
        let next = event_result_from_variable(&mut state, 0);
        assert_eq!(next.at, 2);
        assert_eq!(state.field_objects[0].result, 0xABCD);
        state.script_data[1] = 1;
        state.script_data[2] = 0;
        let next = event_result_from_flags(&mut state, &memory, 0);
        assert_eq!(next.at, 3);
        assert_eq!(state.field_objects[0].result, 0x1234);
        state.script_data[1] = 0x34;
        state.script_data[2] = 2;
        assert_eq!(event_if_result(&state, 0).at, 3);
        state.script_data[1] = 0x00;
        state.script_data[2] = 2;
        assert_eq!(event_if_result(&state, 0).at, 4);
        game.march[0] = 4 | 0x80;
        state.script_data[11] = 0;
        let next = event_get_leader(&mut state, &game, 10);
        assert_eq!(next.at, 12);
        assert_eq!(state.event_variables[0], 0xAB84);
        assert_eq!(state.event_variables[0] as u8, 0x84);
        state.field_objects[2] = FieldObject {
            x: 0x0300 | 0x80,
            y: 0x0400 | 0xFF,
            facing: 3,
            ..FieldObject::default()
        };
        state.script_data[21] = 4;
        state.script_data[22] = 0;
        state.script_data[23] = 1;
        let next = event_get_place(&mut state, 20);
        assert_eq!(next.at, 24);
        assert_eq!(state.event_variables[0] as u8, 3);
        assert_eq!(state.event_variables[1] as u8, 4);
        state.script_data[31] = 4;
        state.script_data[32] = 0;
        let next = event_get_facing(&mut state, 30);
        assert_eq!(next.at, 33);
        assert_eq!(state.event_variables[0] as u8, 3);
        state.field_party.members[0] = 2;
        state.script_data[41] = 0;
        state.script_data[42] = 1;
        let next = event_get_member_place(&mut state, 40);
        assert_eq!(next.at, 44);
        assert_eq!(state.event_variables[1] as u8, 3);
        assert_eq!(state.event_variables[2 - 1], 3);
        state.script_data[51] = 0;
        state.script_data[52] = 2;
        let next = event_get_member_facing(&mut state, 50);
        assert_eq!(next.at, 53);
        assert_eq!(state.event_variables[2] as u8, 3);
        state.script_data[61] = EventMemory::Money as u8;
        state.script_data[62] = 3;
        state.script_data[63] = 0;
        state.script_data[64] = 0;
        state.script_data[65] = 0;
        assert_eq!(event_read_byte(&mut state, &memory, 60).at, 65);
        assert_eq!(state.event_variables[0] as u8, 0x56);
        assert_eq!(event_set_sprite_time(&state, 60).at, 62);
    }
}

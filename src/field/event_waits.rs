//! `event_waits.c`: event commands that only let time pass.

use crate::field::{event_byte, event_go_on, event_stop, EventNext, FieldState};

fn wait_turns(state: &mut FieldState, turns: u8, at: u16, command_bytes: u16) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(object) = state.field_objects.get_mut(current) else {
        return event_stop(at);
    };
    if object.wait_turns < turns {
        object.wait_turns = object.wait_turns.wrapping_add(1);
        return event_stop(at);
    }
    let mut next = at;
    if object.wait_turns == turns {
        next = at.wrapping_add(command_bytes);
    }
    object.wait_turns = 0;
    event_go_on(next)
}

/// `EventWait`: waits for a number of the object's turns.
#[must_use]
pub fn event_wait(state: &mut FieldState, at: u16) -> EventNext {
    let turns = event_byte(state, at.wrapping_add(1));
    wait_turns(state, turns, at, 2)
}

/// `EventWait4`: waits for 4 turns.
#[must_use]
pub fn event_wait4(state: &mut FieldState, at: u16) -> EventNext {
    wait_turns(state, 4, at, 1)
}

/// `EventWait8`: waits for 8 turns.
#[must_use]
pub fn event_wait8(state: &mut FieldState, at: u16) -> EventNext {
    wait_turns(state, 8, at, 1)
}

/// `EventWait16`: waits for 16 turns.
#[must_use]
pub fn event_wait16(state: &mut FieldState, at: u16) -> EventNext {
    wait_turns(state, 16, at, 1)
}

/// `EventWait32`: waits for 32 turns.
#[must_use]
pub fn event_wait32(state: &mut FieldState, at: u16) -> EventNext {
    wait_turns(state, 32, at, 1)
}

/// `EventEndTurn`: the object is done for this frame.
#[must_use]
pub fn event_end_turn(at: u16) -> EventNext {
    event_stop(at.wrapping_add(1))
}

/// `EventStayHere`: the script stays at this command for ever.
#[must_use]
pub fn event_stay_here(at: u16) -> EventNext {
    event_stop(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;

    #[test]
    fn waits_count_object_turns_and_advance() {
        let mut state = FieldState::default();
        state.script_data[11] = 2;
        let first = event_wait(&mut state, 10);
        assert!(!first.more);
        assert_eq!(first.at, 10);
        assert_eq!(state.field_objects[0].wait_turns, 1);
        let second = event_wait(&mut state, 10);
        assert!(!second.more);
        assert_eq!(state.field_objects[0].wait_turns, 2);
        let third = event_wait(&mut state, 10);
        assert!(third.more);
        assert_eq!(third.at, 12);
        assert_eq!(state.field_objects[0].wait_turns, 0);
        let four = event_wait4(&mut state, 20);
        assert!(!four.more);
        assert_eq!(state.field_objects[0].wait_turns, 1);
        assert!(!event_end_turn(5).more);
        assert_eq!(event_end_turn(5).at, 6);
        assert!(!event_stay_here(7).more);
        assert_eq!(event_stay_here(7).at, 7);
    }
}

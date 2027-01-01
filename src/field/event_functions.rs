//! `event_functions.c`: event commands that start another object's functions,
//! and the one that ends a function.

use crate::field::{
    event_byte, event_function, event_go_on, event_member_at, event_object_at, event_stop,
    EventNext, FieldState, EVENT_LEVELS, NO_OBJECT,
};

const LEVEL_IDLE: usize = EVENT_LEVELS - 1;
const CALL_BYTES: u16 = 3;

#[derive(Clone, Copy)]
struct Call {
    level: u8,
    function: u8,
}

fn call_at(state: &FieldState, at: u16) -> Call {
    let what = event_byte(state, at.wrapping_add(2));
    Call {
        level: what >> 4,
        function: what & 15,
    }
}

/// What the function commands ask of the event runner.
pub trait FieldEventFunctionsHost {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    );
}

fn can_be_called(state: &FieldState, object: Option<usize>) -> bool {
    match object.and_then(|index| state.field_objects.get(index)) {
        Some(object) => !object.out_of_play && !object.script_off,
        None => false,
    }
}

fn begin(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    object: usize,
    call: Call,
) {
    let countdown = state.field_objects[object].script_countdown;
    let number = object as u8;
    let at = event_function(state, number, call.function);
    host.event_begin_function(state, number, call.level, at);
    if let Some(object) = state.field_objects.get_mut(object) {
        object.script_countdown = countdown;
    }
}

/// `EventReturn`: event command $00.
#[must_use]
pub fn event_return(state: &mut FieldState, at: u16) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.level >= LEVEL_IDLE as u8 {
        return event_stop(at);
    }
    let level = usize::from(object.level);
    if let Some(object) = state.field_objects.get_mut(current) {
        if let Some(slot) = object.saved_at.get_mut(level) {
            *slot = 0;
        }
        let mut next = level + 1;
        while next < LEVEL_IDLE && object.saved_at.get(next).copied().unwrap_or(0) == 0 {
            next += 1;
        }
        object.level = next as u8;
        let saved = object.saved_at.get(next).copied().unwrap_or(0);
        if saved == 0 {
            event_stop(at)
        } else {
            event_go_on(saved)
        }
    } else {
        event_stop(at)
    }
}

fn call(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    object: Option<usize>,
    at: u16,
) -> EventNext {
    let call = call_at(state, at);
    if let Some(number) = object
        && can_be_called(state, Some(number))
        && !state.field_objects[number].functions_off
    {
        let level = state.field_objects[number].level;
        if call.level < level {
            begin(state, host, number, call);
        } else if call.level > level
            && call.level < EVENT_LEVELS as u8
            && state.field_objects[number].saved_at[usize::from(call.level)] == 0
        {
            let start = event_function(state, number as u8, call.function);
            state.field_objects[number].saved_at[usize::from(call.level)] = start;
        }
    }
    event_go_on(at.wrapping_add(CALL_BYTES))
}

fn call_wait_start(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    object: Option<usize>,
    at: u16,
) -> EventNext {
    let call = call_at(state, at);
    if let Some(number) = object
        && state.field_objects[number].functions_off
    {
        return event_stop(at);
    }
    if let Some(number) = object
        && can_be_called(state, Some(number))
    {
        if call.level >= state.field_objects[number].level {
            return event_stop(at);
        }
        begin(state, host, number, call);
    }
    event_go_on(at.wrapping_add(CALL_BYTES))
}

fn call_wait_end(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    object: Option<usize>,
    at: u16,
) -> EventNext {
    let caller = usize::from(state.current_object);
    let call = call_at(state, at);
    if !state.field_objects[caller].awaits_call {
        if let Some(number) = object
            && state.field_objects[number].functions_off
        {
            return event_stop(at);
        }
        let Some(number) = object else {
            return event_go_on(at.wrapping_add(CALL_BYTES));
        };
        if !can_be_called(state, Some(number)) {
            return event_go_on(at.wrapping_add(CALL_BYTES));
        }
        if call.level < state.field_objects[number].level {
            begin(state, host, number, call);
            state.field_objects[caller].awaits_call = true;
        }
        return event_stop(at);
    }
    if let Some(number) = object
        && can_be_called(state, Some(number))
        && call.level >= state.field_objects[number].level
    {
        return event_stop(at);
    }
    state.field_objects[caller].awaits_call = false;
    event_go_on(at.wrapping_add(CALL_BYTES))
}

fn object_called(state: &FieldState, at: u16) -> Option<usize> {
    event_object_at(state, at.wrapping_add(1)).into()
}

fn member_called(state: &FieldState, at: u16) -> Option<usize> {
    event_member_at(state, at.wrapping_add(1))
}

/// `EventCall`: event command $02.
#[must_use]
pub fn event_call(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    at: u16,
) -> EventNext {
    let object = object_called(state, at);
    call(state, host, object, at)
}

/// `EventCallWaitStart`: event command $03.
#[must_use]
pub fn event_call_wait_start(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    at: u16,
) -> EventNext {
    let object = object_called(state, at);
    call_wait_start(state, host, object, at)
}

/// `EventCallWaitEnd`: event command $04.
#[must_use]
pub fn event_call_wait_end(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    at: u16,
) -> EventNext {
    let object = object_called(state, at);
    call_wait_end(state, host, object, at)
}

/// `EventCallMember`: event command $05.
#[must_use]
pub fn event_call_member(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    at: u16,
) -> EventNext {
    let object = member_called(state, at);
    call(state, host, object, at)
}

/// `EventCallMemberWaitStart`: event command $06.
#[must_use]
pub fn event_call_member_wait_start(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    at: u16,
) -> EventNext {
    let object = member_called(state, at);
    call_wait_start(state, host, object, at)
}

/// `EventCallMemberWaitEnd`: event command $07.
#[must_use]
pub fn event_call_member_wait_end(
    state: &mut FieldState,
    host: &mut dyn FieldEventFunctionsHost,
    at: u16,
) -> EventNext {
    let object = member_called(state, at);
    call_wait_end(state, host, object, at)
}

const _: () = {
    let _ = NO_OBJECT;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, FieldState};

    struct Host {
        begun: Vec<(u8, u8, u16)>,
    }
    impl FieldEventFunctionsHost for Host {
        fn event_begin_function(
            &mut self,
            state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            if let Some(object) = state.field_objects.get_mut(usize::from(object)) {
                object.level = level;
            }
            self.begun.push((object, level, at));
        }
    }

    #[test]
    fn calls_levels_waits_and_return_work() {
        let mut state = FieldState::default();
        let mut host = Host { begun: Vec::new() };
        state.current_object = 0;
        state.field_objects[0] = FieldObject {
            level: 4,
            script_countdown: 9,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            level: 2,
            script_countdown: 5,
            ..FieldObject::default()
        };
        state.script_data[21] = 2;
        state.script_data[22] = 0x10;
        let next = event_call(&mut state, &mut host, 20);
        assert!(next.more);
        assert_eq!(next.at, 23);
        assert_eq!(host.begun[0], (1, 1, 0));
        assert_eq!(state.field_objects[1].script_countdown, 5);
        assert_eq!(state.field_objects[1].level, 1);
        state.script_data[32] = 2;
        state.script_data[33] = 0x00;
        let next = event_call_wait_start(&mut state, &mut host, 31);
        assert!(next.more);
        assert_eq!(next.at, 34);
        assert_eq!(host.begun[1], (1, 0, 2));
        let next = event_call_wait_start(&mut state, &mut host, 31);
        assert!(!next.more);
        assert_eq!(next.at, 31);
        state.field_objects[1].level = 2;
        state.script_data[41] = 2;
        state.script_data[42] = 0x00;
        let next = event_call_wait_end(&mut state, &mut host, 40);
        assert!(!next.more);
        assert!(state.field_objects[0].awaits_call);
        state.field_objects[1].level = 4;
        let next = event_call_wait_end(&mut state, &mut host, 40);
        assert!(next.more);
        assert_eq!(next.at, 43);
        assert!(!state.field_objects[0].awaits_call);
        state.field_objects[0].level = 5;
        state.field_objects[0].saved_at[7] = 0x1234;
        let next = event_return(&mut state, 50);
        assert!(next.more);
        assert_eq!(next.at, 0x1234);
        assert_eq!(state.field_objects[0].level, 7);
        let next = event_return(&mut state, 51);
        assert!(!next.more);
        assert_eq!(next.at, 51);
        state.field_objects[1].functions_off = true;
        let next = event_call(&mut state, &mut host, 20);
        assert!(next.more);
        assert_eq!(next.at, 23);
    }
}

//! `event_object_switches.c`: commands that switch an object, its script or
//! its functions on and off, and set how it moves.

use crate::field::{
    event_byte, event_go_on, event_object_at, event_stop, EventNext, FieldState,
};

/// `EventFunctionsOff`: the object no longer answers.
#[must_use]
pub fn event_functions_off(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.functions_off = true;
    }
    event_go_on(at.wrapping_add(1))
}

/// `EventFunctionsOn`: the object answers again.
#[must_use]
pub fn event_functions_on(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.functions_off = false;
    }
    event_go_on(at.wrapping_add(1))
}

/// `EventRemoveObject`: takes an object out of play for good.
#[must_use]
pub fn event_remove_object(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(object) {
        object.out_of_play = true;
        object.drawing_state = 0;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventScriptOff`: switches an object's script off.
#[must_use]
pub fn event_script_off(state: &mut FieldState, at: u16) -> EventNext {
    let number = event_object_at(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(number) {
        object.script_off = true;
    }
    if number == usize::from(state.current_object) {
        event_stop(at.wrapping_add(2))
    } else {
        event_go_on(at.wrapping_add(2))
    }
}

/// `EventScriptOn`: switches an object's script on again.
#[must_use]
pub fn event_script_on(state: &mut FieldState, at: u16) -> EventNext {
    let number = event_object_at(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(number) {
        object.script_off = false;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetMoveSwitches`: sets what may stop the object when it walks.
#[must_use]
pub fn event_set_move_switches(state: &mut FieldState, at: u16) -> EventNext {
    const CLOSED_GROUND: u8 = 0x01;
    const OBJECTS: u8 = 0x02;
    let switches = event_byte(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.keeps_off_closed = switches & CLOSED_GROUND != 0;
        object.stops_for_objects = switches & OBJECTS != 0;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetArrival`: sets how exactly the object's walks end.
#[must_use]
pub fn event_set_arrival(state: &mut FieldState, at: u16) -> EventNext {
    const MID_TILE: u8 = 0x01;
    const EXACTLY: u8 = 0x02;
    let how = event_byte(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.arrives_mid_tile = how & MID_TILE != 0;
        object.arrives_exactly = how & EXACTLY != 0;
    }
    event_go_on(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;

    #[test]
    fn switches_change_objects_and_current_stop() {
        let mut state = FieldState {
            object_count: 2,
            current_object: 0,
            ..FieldState::default()
        };
        state.script_data[1] = 2;
        state.script_data[2] = 2;
        state.script_data[3] = 3;
        let _ = event_functions_off(&mut state, 0);
        assert!(state.field_objects[0].functions_off);
        let _ = event_functions_on(&mut state, 0);
        assert!(!state.field_objects[0].functions_off);
        assert!(event_remove_object(&mut state, 1).more);
        assert!(state.field_objects[1].out_of_play);
        assert_eq!(state.field_objects[1].drawing_state, 0);
        assert!(event_script_off(&mut state, 1).more);
        assert!(state.field_objects[1].script_off);
        state.script_data[2] = 0;
        assert!(!event_script_off(&mut state, 1).more);
        assert!(state.field_objects[0].script_off);
        state.script_data[1] = 0;
        let _ = event_script_on(&mut state, 0);
        assert!(!state.field_objects[0].script_off);
        state.script_data[5] = 3;
        let _ = event_set_move_switches(&mut state, 4);
        assert!(state.field_objects[0].keeps_off_closed);
        assert!(state.field_objects[0].stops_for_objects);
        state.script_data[7] = 3;
        let _ = event_set_arrival(&mut state, 6);
        assert!(state.field_objects[0].arrives_mid_tile);
        assert!(state.field_objects[0].arrives_exactly);
    }
}

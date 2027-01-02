//! `event_player_control.c`: event commands that hand a party member over to
//! the player, and what happens when a pushable object is walked into.

use crate::field::object_ahead::{object_column, object_row};
use crate::field::object_move::object_is_party;
use crate::field::{
    event_function, event_stop, EventNext, FieldMap, FieldState, WalkStep, FACE_DOWN,
    FACE_LEFT, FACE_RIGHT, FACE_UP, FACINGS, LAYER_1, NO_OBJECT, OBJECT_LEADER,
    OWN_SCRIPT_PUSH, OWN_SCRIPT_PUSH_TILE,
};

/// What the player-control commands ask of the party-follow code and the
/// event runner.
pub trait FieldPlayerControlHost {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    );
    fn party_leader_step(&mut self, state: &mut FieldState, walk_step: &WalkStep);
    fn party_follower_step(&mut self, state: &mut FieldState, member: u8, walk_step: &WalkStep);
}

fn push(
    state: &mut FieldState,
    field_map: &FieldMap,
    host: &mut dyn FieldPlayerControlHost,
    number: u8,
) {
    const WAYS: [[i32; 2]; FACINGS] = [
        [0, -1],
        [0, 1],
        [-1, 0],
        [1, 0],
    ];
    let Some(object) = state.field_objects.get(usize::from(number)).cloned() else {
        return;
    };
    let leader_member = state.field_party.members[0];
    if state.field_party.push_under_way
        || object.level == 0
        || !object.can_be_pushed
        || leader_member == NO_OBJECT
    {
        return;
    }
    let Some(leader) = state.field_objects.get(usize::from(leader_member)).cloned() else {
        return;
    };
    let way = WAYS[usize::from(leader.facing % FACINGS as u8)];
    // The original only checks the upper and left map edges; the other two
    // are allowed to run off the map.
    if (way[1] < 0 && object_row(&object) == 0)
        || (way[0] < 0 && object_column(&object) == 0)
    {
        return;
    }
    let column = i32::from(object_column(&object)) + way[0];
    let row = i32::from(object_row(&object)) + way[1];
    let closed = usize::try_from(row)
        .ok()
        .and_then(|r| field_map.ground.get(r))
        .and_then(|line| usize::try_from(column).ok().and_then(|c| line.get(c)))
        .is_some_and(|ground| ground.closed_to_objects);
    if closed {
        return;
    }
    let _ = LAYER_1;
    if let Some(slot) = state.script_data.get_mut(usize::from(OWN_SCRIPT_PUSH_TILE)) {
        *slot = column as u8;
    }
    if let Some(slot) = state
        .script_data
        .get_mut(usize::from(OWN_SCRIPT_PUSH_TILE) + 1)
    {
        *slot = row as u8;
    }
    host.event_begin_function(state, number, 0, OWN_SCRIPT_PUSH);
    state.field_party.push_under_way = true;
}

fn touch(
    state: &mut FieldState,
    field_map: &FieldMap,
    host: &mut dyn FieldPlayerControlHost,
    number: u8,
) {
    const TOUCHED: u8 = 2;
    let Some(object) = state.field_objects.get(usize::from(number)).cloned() else {
        return;
    };
    if object.functions_off || object.out_of_play || object.script_off {
        return;
    }
    if object.level > TOUCHED {
        let at = event_function(state, number, TOUCHED);
        host.event_begin_function(state, number, TOUCHED, at);
    }
    push(state, field_map, host, number);
}

/// `EventControl`: this party member is moved by the player from now on.
pub fn event_control(
    state: &mut FieldState,
    field_map: &FieldMap,
    field_view_align: u8,
    walk_step: &WalkStep,
    host: &mut dyn FieldPlayerControlHost,
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if field_view_align != 0 || !object_is_party(&object) {
        return event_stop(at);
    }
    if let Some(object) = state.field_objects.get_mut(current) {
        object.steps_left = 1;
    }
    if object.object_type != OBJECT_LEADER {
        host.party_follower_step(state, object.object_type, walk_step);
        return event_stop(at);
    }
    host.party_leader_step(state, walk_step);
    if state.field_party.talk != NO_OBJECT {
        touch(state, field_map, host, state.field_party.talk);
    }
    event_stop(at)
}

/// `EventControlOnce`: the player moves the party for one frame.
pub fn event_control_once(
    state: &mut FieldState,
    field_map: &FieldMap,
    field_view_align: u8,
    walk_step: &WalkStep,
    host: &mut dyn FieldPlayerControlHost,
    at: u16,
) -> EventNext {
    let _ = event_control(state, field_map, field_view_align, walk_step, host, at);
    event_stop(at.wrapping_add(1))
}

const _: () = {
    let _ = (FACE_UP, FACE_DOWN, FACE_LEFT, FACE_RIGHT);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldObject, FieldState, MapLayer};

    struct Host {
        begun: Vec<(u8, u8, u16)>,
        leader_steps: usize,
        follower_steps: Vec<u8>,
    }
    impl FieldPlayerControlHost for Host {
        fn event_begin_function(
            &mut self,
            _state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            self.begun.push((object, level, at));
        }
        fn party_leader_step(&mut self, _state: &mut FieldState, _walk_step: &WalkStep) {
            self.leader_steps += 1;
        }
        fn party_follower_step(
            &mut self,
            _state: &mut FieldState,
            member: u8,
            _walk_step: &WalkStep,
        ) {
            self.follower_steps.push(member);
        }
    }

    #[test]
    fn control_pushes_and_touches_objects() {
        let mut state = FieldState::default();
        state.field_party.members = [0, 1, NO_OBJECT];
        state.object_count = 2;
        state.field_objects[0] = FieldObject {
            object_type: crate::field::OBJECT_LEADER,
            x: 0x0100,
            y: 0x0100,
            facing: crate::field::FACE_RIGHT,
            on_screen: true,
            stops_for_objects: true,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            object_type: crate::field::OBJECT_PERSON,
            x: 0x0200,
            y: 0x0100,
            can_be_pushed: true,
            level: 1,
            functions_off: false,
            script_off: false,
            ..FieldObject::default()
        };
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer {
            columns: 64,
            rows: 64,
            ..MapLayer::default()
        };
        state.field_party.talk = 1;
        let mut host = Host {
            begun: Vec::new(),
            leader_steps: 0,
            follower_steps: Vec::new(),
        };
        let walk_step = WalkStep::default();
        let next = event_control(&mut state, &map, 0, &walk_step, &mut host, 10);
        assert_eq!(next.at, 10);
        assert_eq!(state.field_objects[0].steps_left, 1);
        assert_eq!(host.leader_steps, 1);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_PUSH_TILE)], 3);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_PUSH_TILE) + 1], 1);
        assert!(!host.begun.is_empty());
        assert!(state.field_party.push_under_way);
        let next = event_control_once(&mut state, &map, 0, &walk_step, &mut host, 10);
        assert_eq!(next.at, 11);

        // Only the upper and left edges stop a push; right and down may run off.
        state.field_party.push_under_way = false;
        state.script_data[usize::from(OWN_SCRIPT_PUSH_TILE)] = 0;
        state.script_data[usize::from(OWN_SCRIPT_PUSH_TILE) + 1] = 0;
        state.field_objects[1].x = 0x3F00;
        state.field_objects[1].y = 0x0100;
        state.field_objects[0].facing = crate::field::FACE_RIGHT;
        let _ = event_control(&mut state, &map, 0, &walk_step, &mut host, 10);
        assert!(state.field_party.push_under_way);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_PUSH_TILE)], 64);
        state.field_party.push_under_way = false;
        state.field_objects[1].x = 0x0100;
        state.field_objects[1].y = 0x3F00;
        state.field_objects[0].facing = crate::field::FACE_DOWN;
        let _ = event_control(&mut state, &map, 0, &walk_step, &mut host, 10);
        assert!(state.field_party.push_under_way);
        assert_eq!(
            state.script_data[usize::from(OWN_SCRIPT_PUSH_TILE) + 1],
            64
        );
        state.field_party.push_under_way = false;
        state.field_objects[1].x = 0;
        state.field_objects[1].y = 0x0100;
        state.field_objects[0].facing = crate::field::FACE_LEFT;
        let _ = event_control(&mut state, &map, 0, &walk_step, &mut host, 10);
        assert!(!state.field_party.push_under_way);
        state.field_objects[1].x = 0x0100;
        state.field_objects[1].y = 0;
        state.field_objects[0].facing = crate::field::FACE_UP;
        let _ = event_control(&mut state, &map, 0, &walk_step, &mut host, 10);
        assert!(!state.field_party.push_under_way);
    }
}

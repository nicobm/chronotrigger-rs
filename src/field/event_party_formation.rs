//! `event_party_formation.c`: event commands that send the party members to
//! places of their own and bring them together again.

use crate::field::{
    event_byte, event_go_on, event_stop, party_object, EventNext, FieldState, OWN_SCRIPT_GATHER,
    OWN_SCRIPT_WALK, OWN_SCRIPT_WALK_APART, PARTY_ALL_STARTED, PARTY_IS_THERE, PARTY_ONE_GOES,
    PARTY_STAYS, PARTY_TWO_GO,
};
use crate::system::game::PARTY;

const GOAL_COLUMN: u16 = 8;
const GOAL_ROW: u16 = 9;
const GOAL_FACING: u16 = 11;

/// What the party-formation commands ask of the event runner and trail code.
pub trait FieldPartyFormationHost {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    );
    fn party_trail_restart(&mut self, state: &mut FieldState);
}

fn set_goal(state: &mut FieldState, script: u16, at: u16) {
    const TILE: u8 = 0x7F;
    const TOP_BIT: u8 = 0x80;
    let column = event_byte(state, at);
    let row = event_byte(state, at.wrapping_add(1));
    let base_column = usize::from(script.wrapping_add(GOAL_COLUMN));
    let base_row = usize::from(script.wrapping_add(GOAL_ROW));
    let base_facing = usize::from(script.wrapping_add(GOAL_FACING));
    if let Some(slot) = state.script_data.get_mut(base_column) {
        *slot = column & TILE;
    }
    if let Some(slot) = state.script_data.get_mut(base_row) {
        *slot = row & TILE;
    }
    let facing = (if column & TOP_BIT != 0 { 2 } else { 0 })
        + (if row & TOP_BIT != 0 { 1 } else { 0 });
    if let Some(slot) = state.script_data.get_mut(base_facing) {
        *slot = facing;
    }
}

fn party_under_way(state: &FieldState) -> bool {
    for member in 0..PARTY {
        if let Some(object) = party_object(state, member)
            && state
                .field_objects
                .get(object)
                .is_some_and(|object| object.level == 0)
        {
            return true;
        }
    }
    false
}

/// `EventSendParty`: the leader and followers walk to a tile each and turn.
pub fn event_send_party(
    state: &mut FieldState,
    host: &mut dyn FieldPartyFormationHost,
    at: u16,
) -> EventNext {
    const LENGTH: u16 = 7;
    let mut on_their_way = 0usize;
    if state.field_party.sending != PARTY_STAYS {
        if state.field_party.sending < PARTY_ALL_STARTED {
            return event_stop(at);
        }
        host.party_trail_restart(state);
        if party_under_way(state) {
            return event_stop(at);
        }
        state.field_party.sending = PARTY_STAYS;
        return event_stop(at.wrapping_add(LENGTH));
    }
    state.field_party.player_control = false;
    while on_their_way < PARTY && party_object(state, on_their_way).is_some() {
        let script = OWN_SCRIPT_WALK
            .wrapping_add((on_their_way as u16).wrapping_mul(OWN_SCRIPT_WALK_APART));
        set_goal(
            state,
            script,
            at.wrapping_add(1)
                .wrapping_add(2u16.wrapping_mul(on_their_way as u16)),
        );
        let member = state.field_party.members[on_their_way];
        host.event_begin_function(state, member, 0, script);
        on_their_way += 1;
    }
    state.field_party.sending = PARTY_ALL_STARTED.wrapping_sub(on_their_way as u8);
    event_stop(at)
}

/// `EventGatherParty`: the followers walk to the leader and follow again.
pub fn event_gather_party(
    state: &mut FieldState,
    host: &mut dyn FieldPartyFormationHost,
    at: u16,
) -> EventNext {
    if party_object(state, 1).is_none() {
        return event_stop(at.wrapping_add(1));
    }
    if state.field_party.gather_command {
        if state.field_party.gathering < PARTY_IS_THERE {
            return event_stop(at);
        }
        state.field_party.gather_command = false;
        host.party_trail_restart(state);
        return event_go_on(at.wrapping_add(1));
    }
    let second = state.field_party.members[1];
    host.event_begin_function(state, second, 0, OWN_SCRIPT_GATHER);
    state.field_party.gathering = PARTY_ONE_GOES;
    if party_object(state, 2).is_some() {
        let third = state.field_party.members[2];
        host.event_begin_function(state, third, 0, OWN_SCRIPT_GATHER);
        state.field_party.gathering = PARTY_TWO_GO;
    }
    state.field_party.gather_command = true;
    event_stop(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldState, NO_OBJECT};

    struct Host {
        begun: Vec<(u8, u8, u16)>,
        restarts: usize,
    }
    impl FieldPartyFormationHost for Host {
        fn event_begin_function(
            &mut self,
            _state: &mut FieldState,
            object: u8,
            level: u8,
            at: u16,
        ) {
            self.begun.push((object, level, at));
        }
        fn party_trail_restart(&mut self, _state: &mut FieldState) {
            self.restarts += 1;
        }
    }

    #[test]
    fn send_and_gather_party_start_scripts_and_wait() {
        let mut state = FieldState::default();
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_party.characters = [0; 7];
        state.field_objects[0].level = 1;
        state.field_objects[1].level = 1;
        state.script_data[1] = 0x12;
        state.script_data[2] = 0x34;
        state.script_data[3] = 0x56;
        state.script_data[4] = 0x78;
        let mut host = Host {
            begun: Vec::new(),
            restarts: 0,
        };
        let next = event_send_party(&mut state, &mut host, 0);
        assert!(!next.more);
        assert_eq!(state.field_party.sending, PARTY_ALL_STARTED - 2);
        assert_eq!(host.begun[0], (0, 0, OWN_SCRIPT_WALK));
        assert_eq!(host.begun[1].0, 1);
        state.field_party.sending = PARTY_ALL_STARTED;
        let next = event_send_party(&mut state, &mut host, 0);
        assert_eq!(next.at, 7);
        assert_eq!(state.field_party.sending, PARTY_STAYS);
        assert_eq!(host.restarts, 1);
        let next = event_gather_party(&mut state, &mut host, 20);
        assert!(!next.more);
        assert!(state.field_party.gather_command);
        assert_eq!(state.field_party.gathering, PARTY_ONE_GOES);
        state.field_party.gathering = PARTY_IS_THERE;
        let next = event_gather_party(&mut state, &mut host, 20);
        assert!(next.more);
        assert_eq!(next.at, 21);
        assert!(!state.field_party.gather_command);
    }
}

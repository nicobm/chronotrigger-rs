//! `event_run.c`: running the objects' scripts: whose turn it is, how long a
//! turn lasts, and the ways the game itself starts one of an object's
//! functions.

use crate::field::event_movies::{WAY_MOVIE, WAY_NONE};
use crate::field::{
    event_byte, event_function, event_go_on, event_low_byte, EventNext, FieldState,
    EVENT_COMMANDS_A_TURN, EVENT_LEVELS, FIELD_OBJECTS, OBJECT_LEADER, OWN_SCRIPT_GATHER,
};

const LEVEL_TALK: u8 = 1;
const LEVEL_IDLE: u8 = (EVENT_LEVELS - 1) as u8;
const VARIABLE_SENDING: u16 = 0xFE;
const VARIABLE_GATHERING: u16 = 0xFF;

/// What the script runner asks of the command dispatcher and movies.
pub trait FieldEventRunHost {
    fn run_command(&mut self, state: &mut FieldState, at: u16) -> EventNext;
    fn event_movie_before(&mut self, state: &mut FieldState, at: u16) -> bool;
}

fn run_command(
    state: &mut FieldState,
    host: &mut dyn FieldEventRunHost,
    at: u16,
) -> EventNext {
    let sending_before = state.field_party.sending;
    let gathering_before = state.field_party.gathering;
    if let Some(variable) = state.event_variables.get_mut(usize::from(VARIABLE_SENDING)) {
        event_low_byte(variable, sending_before);
    }
    if let Some(variable) = state.event_variables.get_mut(usize::from(VARIABLE_GATHERING)) {
        event_low_byte(variable, gathering_before);
    }
    let next = host.run_command(state, at);
    let sending_now = state
        .event_variables
        .get(usize::from(VARIABLE_SENDING))
        .copied()
        .unwrap_or(0) as u8;
    if sending_now != sending_before {
        state.field_party.sending = sending_now;
    }
    let gathering_now = state
        .event_variables
        .get(usize::from(VARIABLE_GATHERING))
        .copied()
        .unwrap_or(0) as u8;
    if gathering_now != gathering_before {
        state.field_party.gathering = gathering_now;
    }
    next
}

fn place_is_left(state: &FieldState) -> bool {
    state.field_leaves.way != WAY_NONE && state.field_leaves.way != WAY_MOVIE
}

fn run_to_end(
    state: &mut FieldState,
    host: &mut dyn FieldEventRunHost,
    at: &mut u16,
) -> bool {
    while event_byte(state, *at) != 0 {
        if host.event_movie_before(state, *at) {
            return false;
        }
        *at = run_command(state, host, *at).at;
        if place_is_left(state) {
            return false;
        }
    }
    true
}

/// `EventRunPlaceScript`: runs the script of the place itself, object 0, from
/// its second function up to the first 0 command.
pub fn event_run_place_script(state: &mut FieldState, host: &mut dyn FieldEventRunHost) {
    let mut at = event_function(state, 0, 1);
    state.current_object = 0;
    let _ = run_to_end(state, host, &mut at);
}

/// `EventRestartObject`: runs an object's start-up part and forgets whatever
/// else its script was doing.
pub fn event_restart_object(
    state: &mut FieldState,
    object: u8,
    host: &mut dyn FieldEventRunHost,
) {
    let mut at = event_function(state, object, 0);
    state.current_object = object;
    if run_to_end(state, host, &mut at) {
        at = at.wrapping_add(1);
    }
    let index = usize::from(object);
    if let Some(of) = state.field_objects.get_mut(index) {
        of.script_at = at;
        of.saved_at.fill(0);
        of.level = LEVEL_IDLE;
    }
}

fn is_due(object: &mut crate::field::FieldObject) -> bool {
    if object.script_off {
        return false;
    }
    if object.script_countdown != 0 {
        object.script_countdown = object.script_countdown.wrapping_sub(1);
    }
    object.script_countdown == 0
}

fn restart_countdown(state: &mut FieldState, object: usize) {
    if let Some(of) = state.field_objects.get_mut(object) {
        of.script_countdown = of.script_delay;
    }
}

fn queue_alone(state: &mut FieldState, object: u8) {
    state.script_queue_first = object;
    state.script_queue_last = object;
    restart_countdown(state, usize::from(object));
    if let Some(of) = state.field_objects.get_mut(usize::from(object)) {
        of.in_queue = true;
    }
}

/// `EventQueueObjects`: decides which objects' scripts have a turn in this
/// frame.
pub fn event_queue_objects(state: &mut FieldState) {
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for n in 0..count {
        let Some(object) = state.field_objects.get_mut(n) else {
            continue;
        };
        if !is_due(object) {
            continue;
        }
        let object_type = object.object_type;
        let out_of_play = object.out_of_play;
        let number = n as u8;
        if object_type == OBJECT_LEADER && !out_of_play {
            if number != state.script_queue_first {
                let end = state.script_queue_first;
                if end & 0x80 != 0 {
                    queue_alone(state, number);
                } else {
                    state.script_queue_next[n] = end;
                    state.script_queue_first = number;
                    restart_countdown(state, n);
                    if let Some(of) = state.field_objects.get_mut(n) {
                        of.in_queue = true;
                    }
                }
            }
        } else if !out_of_play
            && number != state.script_queue_last
            && state.script_queue_next[n] & 0x80 != 0
        {
            let end = state.script_queue_last;
            if end & 0x80 != 0 {
                queue_alone(state, number);
            } else {
                if let Some(slot) = state.script_queue_next.get_mut(usize::from(end)) {
                    *slot = number;
                }
                state.script_queue_last = number;
                restart_countdown(state, n);
                if let Some(of) = state.field_objects.get_mut(n) {
                    of.in_queue = true;
                }
            }
        }
    }
}

fn run_object(
    state: &mut FieldState,
    number: u8,
    host: &mut dyn FieldEventRunHost,
) {
    let index = usize::from(number);
    let Some(script_at) = state.field_objects.get(index).map(|object| object.script_at) else {
        return;
    };
    let mut next = event_go_on(script_at);
    state.current_object = number;
    let mut left = EVENT_COMMANDS_A_TURN;
    while next.more && left != 0 {
        if host.event_movie_before(state, next.at) {
            break;
        }
        next = run_command(state, host, next.at);
        if state.field_leaves.way != WAY_NONE {
            break;
        }
        left = left.wrapping_sub(1);
    }
    if let Some(object) = state.field_objects.get_mut(index) {
        object.script_at = next.at;
    }
}

/// `EventRunQueue`: gives all objects that are due their turns: the leader
/// first, the others in their order.
pub fn event_run_queue(state: &mut FieldState, host: &mut dyn FieldEventRunHost) {
    loop {
        if state.field_leaves.way != WAY_NONE {
            break;
        }
        if state.script_queue_first & 0x80 != 0 {
            break;
        }
        let number = state.script_queue_first;
        if number != state.script_queue_last {
            let next = state
                .script_queue_next
                .get(usize::from(number))
                .copied()
                .unwrap_or(0xFF);
            state.script_queue_first = next;
            if let Some(slot) = state.script_queue_next.get_mut(usize::from(number)) {
                *slot = 0xFF;
            }
        } else {
            if let Some(slot) = state.script_queue_next.get_mut(usize::from(number)) {
                *slot = 0xFF;
            }
            state.script_queue_first = 0xFF;
            state.script_queue_last = 0xFF;
        }
        if let Some(of) = state.field_objects.get_mut(usize::from(number)) {
            of.in_queue = false;
        }
        run_object(state, number, host);
        if state.field_leaves.way != WAY_NONE {
            break;
        }
    }
}

/// `EventBeginFunction`: has an object run a function at a level of its own
/// from now on.
pub fn event_begin_function(state: &mut FieldState, object: u8, level: u8, at: u16) {
    let Some(of) = state.field_objects.get_mut(usize::from(object)) else {
        return;
    };
    let old_level = usize::from(of.level);
    if let Some(slot) = of.saved_at.get_mut(old_level) {
        *slot = of.script_at;
    }
    of.script_at = at;
    of.level = level;
    of.command_under_way = false;
    of.steps_left = 0;
    of.script_countdown = 0;
}

/// `EventTalkToObject`: starts the function an object has for being talked to
/// or looked at.
pub fn event_talk_to_object(state: &mut FieldState, object: u8) {
    let can = state
        .field_objects
        .get(usize::from(object))
        .is_some_and(|of| {
            !of.functions_off && !of.out_of_play && !of.script_off && of.level > LEVEL_TALK
        });
    if !can {
        return;
    }
    let at = event_function(state, object, 1);
    event_begin_function(state, object, LEVEL_TALK, at);
}

/// `EventStartGathering`: makes one of the party's followers run the game's
/// own little script that goes to the leader.
pub fn event_start_gathering(state: &mut FieldState, object: u8) {
    let can = state
        .field_objects
        .get(usize::from(object))
        .is_some_and(|of| !of.out_of_play && of.level != 0);
    if can {
        event_begin_function(state, object, 0, OWN_SCRIPT_GATHER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::event_movies::WAY_NONE;
    use crate::field::{event_stop, FieldObject, FieldState, OBJECT_LEADER, OBJECT_PERSON};

    struct Host {
        log: Vec<(u8, u16)>,
        stop_on: Option<u16>,
        leave_on: Option<u16>,
        movie_on: Option<u16>,
        set_sending: Option<(u8, u8)>,
    }
    impl FieldEventRunHost for Host {
        fn run_command(&mut self, state: &mut FieldState, at: u16) -> EventNext {
            self.log.push((state.current_object, at));
            if self.leave_on == Some(at) {
                state.field_leaves.leave(2, 0);
            }
            if let Some((sending, gathering)) = self.set_sending {
                if let Some(v) = state.event_variables.get_mut(usize::from(VARIABLE_SENDING)) {
                    event_low_byte(v, sending);
                }
                if let Some(v) = state.event_variables.get_mut(usize::from(VARIABLE_GATHERING)) {
                    event_low_byte(v, gathering);
                }
            }
            if event_byte(state, at) == 0 {
                event_stop(at)
            } else if self.stop_on == Some(at) {
                event_stop(at.wrapping_add(1))
            } else {
                event_go_on(at.wrapping_add(1))
            }
        }
        fn event_movie_before(&mut self, _state: &mut FieldState, at: u16) -> bool {
            self.movie_on == Some(at)
        }
    }

    fn make_host() -> Host {
        Host {
            log: Vec::new(),
            stop_on: None,
            leave_on: None,
            movie_on: None,
            set_sending: None,
        }
    }

    #[test]
    fn script_queue_turns_and_function_starts_work() {
        let mut state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        state.field_party.sending = 2;
        state.field_party.gathering = 3;
        let mut host = make_host();
        host.set_sending = Some((7, 8));
        state.script_data[2] = 100;
        state.script_data[3] = 0;
        state.script_data[100] = 1;
        state.script_data[101] = 1;
        state.script_data[102] = 0;
        event_run_place_script(&mut state, &mut host);
        assert_eq!(state.current_object, 0);
        assert_eq!(state.field_party.sending, 7);
        assert_eq!(state.field_party.gathering, 8);
        assert_eq!(host.log, vec![(0, 100), (0, 101)]);
        state.script_data[32] = 200;
        state.script_data[33] = 0;
        state.script_data[200] = 1;
        state.script_data[201] = 0;
        host.log.clear();
        host.set_sending = None;
        event_restart_object(&mut state, 1, &mut host);
        assert_eq!(state.current_object, 1);
        assert_eq!(state.field_objects[1].script_at, 202);
        assert_eq!(state.field_objects[1].level, LEVEL_IDLE);
        assert!(state.field_objects[1].saved_at.iter().all(|&slot| slot == 0));
        assert_eq!(host.log, vec![(1, 200)]);
        state.field_objects[1].script_at = 0;
        host.movie_on = Some(200);
        event_restart_object(&mut state, 1, &mut host);
        assert_eq!(state.field_objects[1].script_at, 200);
        host.movie_on = None;
        let mut leave_host = make_host();
        leave_host.leave_on = Some(200);
        event_restart_object(&mut state, 1, &mut leave_host);
        assert_eq!(state.field_objects[1].script_at, 201);
        state.field_leaves.way = WAY_NONE;
        let mut queue_state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        queue_state.field_objects[0] = FieldObject {
            script_delay: 3,
            script_countdown: 0,
            object_type: OBJECT_PERSON,
            ..FieldObject::default()
        };
        queue_state.field_objects[1] = FieldObject {
            script_delay: 4,
            script_countdown: 2,
            object_type: OBJECT_LEADER,
            ..FieldObject::default()
        };
        event_queue_objects(&mut queue_state);
        assert!(queue_state.field_objects[0].in_queue);
        assert_eq!(queue_state.field_objects[0].script_countdown, 3);
        assert!(!queue_state.field_objects[1].in_queue);
        assert_eq!(queue_state.field_objects[1].script_countdown, 1);
        event_queue_objects(&mut queue_state);
        assert!(queue_state.field_objects[1].in_queue);
        assert_eq!(queue_state.field_objects[1].script_countdown, 4);
        assert_eq!(queue_state.field_objects[0].script_countdown, 2);
        queue_state.field_objects[0].script_at = 300;
        queue_state.field_objects[1].script_at = 400;
        queue_state.script_data[300] = 1;
        queue_state.script_data[301] = 0;
        queue_state.script_data[400] = 1;
        queue_state.script_data[401] = 0;
        let mut queue_host = make_host();
        event_run_queue(&mut queue_state, &mut queue_host);
        assert_eq!(queue_host.log, vec![(1, 400), (1, 401), (0, 300), (0, 301)]);
        assert_eq!(queue_state.field_objects[1].script_at, 401);
        assert_eq!(queue_state.field_objects[0].script_at, 301);
        assert!(!queue_state.field_objects[0].in_queue);
        assert!(!queue_state.field_objects[1].in_queue);
        queue_state.field_objects[0].script_delay = 0;
        queue_state.field_objects[0].script_countdown = 0;
        queue_state.field_objects[1].script_delay = 0;
        queue_state.field_objects[1].script_countdown = 0;
        queue_state.field_objects[0].script_at = 300;
        queue_state.field_objects[1].script_at = 400;
        event_queue_objects(&mut queue_state);
        let mut leave_host = make_host();
        leave_host.leave_on = Some(400);
        event_run_queue(&mut queue_state, &mut leave_host);
        assert_eq!(leave_host.log, vec![(1, 400)]);
        queue_state.field_leaves.way = WAY_NONE;
        queue_state.script_queue_first = crate::field::NO_OBJECT;
        queue_state.script_queue_last = crate::field::NO_OBJECT;
        queue_state.script_queue_next.fill(crate::field::NO_OBJECT);
        let mut turn_state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        turn_state.field_objects[0] = FieldObject {
            script_at: 500,
            ..FieldObject::default()
        };
        turn_state.script_data[500..510].fill(1);
        let mut turn_host = make_host();
        run_object(&mut turn_state, 0, &mut turn_host);
        assert_eq!(turn_state.field_objects[0].script_at, 505);
        turn_state.field_objects[0].script_at = 500;
        let mut stop_host = make_host();
        stop_host.stop_on = Some(501);
        run_object(&mut turn_state, 0, &mut stop_host);
        assert_eq!(turn_state.field_objects[0].script_at, 502);
        let mut function_state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        function_state.field_objects[0] = FieldObject {
            script_at: 50,
            level: 4,
            command_under_way: true,
            steps_left: 5,
            script_countdown: 6,
            ..FieldObject::default()
        };
        event_begin_function(&mut function_state, 0, 1, 99);
        assert_eq!(function_state.field_objects[0].saved_at[4], 50);
        assert_eq!(function_state.field_objects[0].script_at, 99);
        assert_eq!(function_state.field_objects[0].level, 1);
        assert!(!function_state.field_objects[0].command_under_way);
        assert_eq!(function_state.field_objects[0].steps_left, 0);
        assert_eq!(function_state.field_objects[0].script_countdown, 0);
        function_state.script_data[2] = 150;
        function_state.script_data[3] = 0;
        function_state.field_objects[0].script_at = 70;
        function_state.field_objects[0].level = 2;
        event_talk_to_object(&mut function_state, 0);
        assert_eq!(function_state.field_objects[0].saved_at[2], 70);
        assert_eq!(function_state.field_objects[0].script_at, 150);
        assert_eq!(function_state.field_objects[0].level, 1);
        let before = function_state.field_objects[0].script_at;
        event_talk_to_object(&mut function_state, 0);
        assert_eq!(function_state.field_objects[0].script_at, before);
        function_state.field_objects[0].level = 3;
        function_state.field_objects[0].script_at = 80;
        event_start_gathering(&mut function_state, 0);
        assert_eq!(function_state.field_objects[0].saved_at[3], 80);
        assert_eq!(function_state.field_objects[0].script_at, OWN_SCRIPT_GATHER);
        assert_eq!(function_state.field_objects[0].level, 0);
    }

    #[test]
    fn queued_middle_object_becoming_leader_cycles_and_drops_the_tail() {
        let mut state = FieldState {
            object_count: 3,
            ..FieldState::default()
        };
        for index in 0..3 {
            state.field_objects[index] = FieldObject {
                object_type: if index == 2 {
                    OBJECT_LEADER
                } else {
                    OBJECT_PERSON
                },
                script_delay: 0,
                script_countdown: 0,
                script_at: 100 + index as u16 * 100,
                ..FieldObject::default()
            };
            let base = 100 + index as u16 * 100;
            state.script_data[usize::from(base)] = 1;
            state.script_data[usize::from(base + 1)] = 0;
        }
        event_queue_objects(&mut state);
        assert_eq!(
            (state.script_queue_first, state.script_queue_last),
            (2, 1)
        );
        assert_eq!(state.script_queue_next[2], 0);
        assert_eq!(state.script_queue_next[0], 1);
        state.field_objects[0].object_type = OBJECT_LEADER;
        state.field_objects[1].script_off = true;
        state.field_objects[2].script_off = true;
        state.field_objects[0].script_countdown = 0;
        event_queue_objects(&mut state);
        assert_eq!(state.script_queue_first, 0);
        assert_eq!(state.script_queue_next[0], 2);
        assert_eq!(state.script_queue_next[2], 0);
        let mut host = make_host();
        event_run_queue(&mut state, &mut host);
        // The changed middle leader runs first and again through the cycle;
        // the trailing object 1 is lost.
        assert_eq!(
            host.log,
            vec![(0, 100), (0, 101), (2, 300), (2, 301), (0, 101)]
        );
    }
}

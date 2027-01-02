//! `event_object_jumps.c`: event commands that move an object in one go:
//! jumps, and steps in a direction for a number of frames.

use crate::data::tables::field::QUARTER_STEPS;
use crate::field::event_object_animation::{object_animate_stand, object_animate_walk};
use crate::field::object_ahead::{object_column, object_row};
use crate::field::object_heading::{
    object_direction_to, object_step_by_direction, object_step_on_ground,
};
use crate::field::{
    event_byte, event_go_on, event_stop, event_variable, EventNext, FieldMap, FieldState, TileSpot,
    TILE_PLACES,
};

const NOT_CHECKED: u8 = 0x80;

fn take_off(object: &mut crate::field::FieldObject, frames: u8, fall: u8) {
    object.fall = fall;
    object.steps_left = frames;
    let change = (i32::from(frames) * i32::from(fall)) >> 1;
    object.step_y = (i32::from(object.step_y) - change) as i16;
    object.command_under_way = true;
    object.jumps = true;
}

fn frames_over(tiles: i32, step: i32) -> u8 {
    if tiles == 0 || step == 0 {
        return 0;
    }
    (tiles.abs() * TILE_PLACES / step.abs()) as u8
}

fn has_landed(object: &mut crate::field::FieldObject) -> bool {
    if object.steps_left != 0 {
        return false;
    }
    object.command_under_way = false;
    object.jumps = false;
    true
}

/// `EventJumpToTile`: command $7A.
pub fn event_jump_to_tile(
    state: &mut FieldState,
    quarter_directions: &[[u8; QUARTER_STEPS]],
    sine_table: &[i8],
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    let from = TileSpot {
        column: object_column(&object),
        row: object_row(&object),
    };
    let to = TileSpot {
        column: event_byte(state, at.wrapping_add(1)),
        row: event_byte(state, at.wrapping_add(2)),
    };
    let fall = event_byte(state, at.wrapping_add(3));
    if object.command_under_way {
        if has_landed(&mut object) {
            state.field_objects[current] = object;
            return event_go_on(at.wrapping_add(4));
        }
        return event_stop(at);
    }
    let direction = object_direction_to(from, to, quarter_directions);
    object_step_by_direction(&mut object, direction, sine_table);
    let across = to.column != from.column && object.step_x != 0;
    let down = to.row != from.row && object.step_y != 0;
    if across {
        let frames = frames_over(
            i32::from(to.column) - i32::from(from.column),
            i32::from(object.step_x),
        );
        take_off(&mut object, frames, fall);
    } else if down {
        let frames = frames_over(
            i32::from(to.row) - i32::from(from.row),
            i32::from(object.step_y),
        );
        take_off(&mut object, frames, fall);
    } else {
        take_off(&mut object, fall, fall);
    }
    state.field_objects[current] = object;
    event_stop(at)
}

/// `EventJumpBySpeed`: command $7B.
pub fn event_jump_by_speed(state: &mut FieldState, at: u16) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.command_under_way {
        if has_landed(&mut object) {
            state.field_objects[current] = object;
            return event_go_on(at.wrapping_add(5));
        }
        return event_stop(at);
    }
    let step_x = event_byte(state, at.wrapping_add(1));
    let step_y = event_byte(state, at.wrapping_add(2));
    object.step_x = ((object.step_x as u16 & 0xFF00) | u16::from(step_x)) as i16;
    object.step_y = ((object.step_y as u16 & 0xFF00) | u16::from(step_y)) as i16;
    object.fall = event_byte(state, at.wrapping_add(3));
    object.steps_left = event_byte(state, at.wrapping_add(4));
    object.command_under_way = true;
    object.jumps = true;
    state.field_objects[current] = object;
    event_stop(at)
}

fn is_over(object: &mut crate::field::FieldObject) -> bool {
    if object.steps_left != 0 {
        return false;
    }
    object.command_under_way = false;
    true
}

fn go_in_direction(
    state: &mut FieldState,
    object: &mut crate::field::FieldObject,
    field_map: &FieldMap,
    direction: u8,
    frames: u8,
    sine_table: &[i8],
    random_numbers: &[u8],
) {
    object.walk_state = NOT_CHECKED;
    object.steps_left = frames;
    object.command_under_way = true;
    object_step_on_ground(
        object,
        direction,
        field_map,
        state,
        sine_table,
        random_numbers,
    );
}

/// `EventMoveInDirection`: command $92.
pub fn event_move_in_direction(
    state: &mut FieldState,
    field_map: &FieldMap,
    facing_of_angle: &[u8],
    sine_table: &[i8],
    random_numbers: &[u8],
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.command_under_way {
        if !is_over(&mut object) {
            return event_stop(at);
        }
        object_animate_stand(&mut object);
        state.field_objects[current] = object;
        return event_go_on(at.wrapping_add(3));
    }
    let direction = event_byte(state, at.wrapping_add(1));
    object.facing = facing_of_angle
        .get(usize::from(direction))
        .copied()
        .unwrap_or(0);
    let frames = event_byte(state, at.wrapping_add(2));
    go_in_direction(
        state,
        &mut object,
        field_map,
        direction,
        frames,
        sine_table,
        random_numbers,
    );
    object_animate_walk(&mut object);
    state.field_objects[current] = object;
    event_stop(at)
}

fn slide(
    state: &mut FieldState,
    field_map: &FieldMap,
    direction: u8,
    frames: u8,
    sine_table: &[i8],
    random_numbers: &[u8],
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.command_under_way {
        if is_over(&mut object) {
            state.field_objects[current] = object;
            return event_go_on(at.wrapping_add(3));
        }
        return event_stop(at);
    }
    go_in_direction(
        state,
        &mut object,
        field_map,
        direction,
        frames,
        sine_table,
        random_numbers,
    );
    state.field_objects[current] = object;
    event_stop(at)
}

/// `EventSlideInDirection`: command $9C.
pub fn event_slide_in_direction(
    state: &mut FieldState,
    field_map: &FieldMap,
    sine_table: &[i8],
    random_numbers: &[u8],
    at: u16,
) -> EventNext {
    slide(
        state,
        field_map,
        event_byte(state, at.wrapping_add(1)),
        event_byte(state, at.wrapping_add(2)),
        sine_table,
        random_numbers,
        at,
    )
}

/// `EventSlideByVariables`: command $9D.
pub fn event_slide_by_variables(
    state: &mut FieldState,
    field_map: &FieldMap,
    sine_table: &[i8],
    random_numbers: &[u8],
    at: u16,
) -> EventNext {
    let direction = event_variable(state, at.wrapping_add(1)) as u8;
    let frames = event_variable(state, at.wrapping_add(2)) as u8;
    slide(
        state,
        field_map,
        direction,
        frames,
        sine_table,
        random_numbers,
        at,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldObject, FieldState};

    #[test]
    fn jump_and_direction_commands_move_objects_and_wait() {
        let mut state = FieldState {
            current_object: 0,
            object_count: 2,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            x: 0x0100,
            y: 0x0100,
            speed: 0x10,
            ..FieldObject::default()
        };
        let mut quarter = [[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        quarter[0][1] = 0;
        let mut sine = vec![0i8; 256];
        sine[0x40] = 127;
        state.script_data[1] = 2;
        state.script_data[2] = 1;
        state.script_data[3] = 2;
        let next = event_jump_to_tile(&mut state, &quarter, &sine, 0);
        assert!(!next.more);
        assert!(state.field_objects[0].jumps);
        assert!(state.field_objects[0].command_under_way);
        assert_eq!(state.field_objects[0].steps_left, 36);
        assert_eq!(state.field_objects[0].step_y, -36);
        assert!(!event_jump_to_tile(&mut state, &quarter, &sine, 0).more);
        state.field_objects[0].steps_left = 0;
        let next = event_jump_to_tile(&mut state, &quarter, &sine, 0);
        assert_eq!(next.at, 4);
        assert!(!state.field_objects[0].jumps);
        assert!(!state.field_objects[0].command_under_way);
        state.field_objects[0].step_x = -36;
        state.script_data[11] = 4;
        state.script_data[12] = (-3i8) as u8;
        state.script_data[13] = 2;
        state.script_data[14] = 5;
        let next = event_jump_by_speed(&mut state, 10);
        assert!(!next.more);
        // Only the low bytes are written, so the previous negative high byte stays.
        assert_eq!(state.field_objects[0].step_x as u16, 0xFF04);
        assert_eq!(state.field_objects[0].step_y as u16, 0xFFFD);
        assert_eq!(state.field_objects[0].fall, 2);
        assert_eq!(state.field_objects[0].steps_left, 5);
        state.field_objects[0].steps_left = 0;
        let next = event_jump_by_speed(&mut state, 10);
        assert_eq!(next.at, 15);
        assert!(!state.field_objects[0].jumps);
        // A positive high byte turns a negative low byte into a large positive step.
        state.field_objects[0].step_x = 0x0004;
        state.field_objects[0].step_y = 0x0000;
        state.script_data[11] = (-4i8) as u8;
        state.script_data[12] = 0x80;
        let next = event_jump_by_speed(&mut state, 10);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].step_x, 0x00FC);
        assert_eq!(state.field_objects[0].step_y as u16, 0x0080);
        state.field_objects[0].steps_left = 0;
        let _ = event_jump_by_speed(&mut state, 10);
        let map = FieldMap {
            layers: [crate::field::MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..crate::field::MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let mut facing = vec![0u8; 256];
        facing[1] = 2;
        state.script_data[21] = 1;
        state.script_data[22] = 3;
        let next = event_move_in_direction(
            &mut state,
            &map,
            &facing,
            &sine,
            &[],
            20,
        );
        assert!(!next.more);
        assert_eq!(state.field_objects[0].facing, 2);
        assert_eq!(state.field_objects[0].steps_left, 3);
        assert_eq!(state.field_objects[0].walk_state, NOT_CHECKED);
        assert!(state.field_objects[0].command_under_way);
        state.field_objects[0].steps_left = 0;
        let next = event_move_in_direction(
            &mut state,
            &map,
            &facing,
            &sine,
            &[],
            20,
        );
        assert_eq!(next.at, 23);
        assert!(!state.field_objects[0].command_under_way);
        state.script_data[31] = 1;
        state.script_data[32] = 4;
        let next = event_slide_in_direction(&mut state, &map, &sine, &[], 30);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 4);
        state.field_objects[0].steps_left = 0;
        assert_eq!(
            event_slide_in_direction(&mut state, &map, &sine, &[], 30).at,
            33
        );
        state.event_variables[0] = 1;
        state.event_variables[1] = 6;
        state.script_data[41] = 0;
        state.script_data[42] = 1;
        let next = event_slide_by_variables(&mut state, &map, &sine, &[], 40);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 6);
    }
}

//! `event_object_walk.c`: event commands that make an object go somewhere: to a
//! tile, to another object, or to a member of the party.

use crate::data::tables::field::QUARTER_STEPS;
use crate::field::event_object_animation::{object_animate_stand, object_animate_walk};
use crate::field::object_ahead::{
    object_column, object_find_blocker, object_row,
};
use crate::field::object_heading::{
    object_direction_to, object_step_on_ground,
};
use crate::field::{
    event_byte, event_go_on, event_member_at, event_object_at, event_stop, event_variable,
    EventNext, FieldMap, FieldObject, FieldState, TileSpot, STEP_DOT,
};

const SIDESTEP: u8 = 0x30;
const TILE_MIDDLE: u16 = 0x80;
const TILE_FOOT: u16 = 0xF0;
const WHOLE_DOTS: u16 = 0xFFF0;

/// The tables and map that the walk commands read.
pub struct WalkTables<'a> {
    pub quarter_directions: &'a [[u8; QUARTER_STEPS]],
    pub sine_table: &'a [i8],
    pub facing_of_angle: &'a [u8],
    pub random_numbers: &'a [u8],
    pub field_map: &'a FieldMap,
}

fn tile_of(object: &FieldObject) -> TileSpot {
    TileSpot {
        column: object_column(object),
        row: object_row(object),
    }
}

fn dot_towards(own: u16, goal: u16) -> i16 {
    if own == goal {
        0
    } else if goal > own {
        STEP_DOT as i16
    } else {
        -(STEP_DOT as i16)
    }
}

fn object_step_to_middle(object: &mut FieldObject) -> bool {
    object.step_x = dot_towards(object.x & 0xF0, TILE_MIDDLE);
    object.step_y = dot_towards(object.y & 0xF0, TILE_FOOT);
    if object.step_x == 0 && object.step_y == 0 {
        return false;
    }
    object.steps_left = 1;
    true
}

fn object_step_onto_object(object: &mut FieldObject, other: &FieldObject) -> bool {
    object.step_x = dot_towards(object.x & WHOLE_DOTS, other.x & WHOLE_DOTS);
    object.step_y = dot_towards(object.y & WHOLE_DOTS, other.y & WHOLE_DOTS);
    if object.step_x == 0 && object.step_y == 0 {
        return false;
    }
    object.steps_left = 1;
    object.walk_state = 1;
    true
}

fn facing_at(tables: &WalkTables<'_>, direction: u8) -> u8 {
    tables
        .facing_of_angle
        .get(usize::from(direction))
        .copied()
        .unwrap_or(0)
}

fn step_towards(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    current: usize,
    goal: TileSpot,
    frames: u8,
    turns: bool,
) {
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return;
    };
    let mut direction = object_direction_to(tile_of(&object), goal, tables.quarter_directions);
    if turns {
        object.facing = facing_at(tables, direction);
    }
    state.field_objects[current] = object;
    if object_find_blocker(state, current) {
        direction = direction.wrapping_add(SIDESTEP);
        if turns
            && let Some(object) = state.field_objects.get_mut(current)
        {
            object.facing = facing_at(tables, direction);
        }
    }
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return;
    };
    object.steps_left = frames;
    object.walk_state = frames;
    object_step_on_ground(
        &mut object,
        direction,
        tables.field_map,
        state,
        tables.sine_table,
        tables.random_numbers,
    );
    if turns {
        object_animate_walk(&mut object);
    }
    state.field_objects[current] = object;
}

fn step_until_turn(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    current: usize,
    goal: TileSpot,
    turns: bool,
) -> EventNext {
    let frames = state
        .field_objects
        .get(current)
        .map_or(0, |object| object.script_delay);
    step_towards(state, tables, current, goal, frames, turns);
    event_stop(0)
}

fn step_for_frames(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    current: usize,
    goal: TileSpot,
    frames: u8,
    at: u16,
) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(current) {
        object.command_under_way = true;
    }
    step_towards(state, tables, current, goal, frames, true);
    event_stop(at)
}

fn on_tile(object: &FieldObject, goal: TileSpot) -> bool {
    object_column(object) == goal.column && object_row(object) == goal.row
}

fn still_centring(object: &mut FieldObject) -> bool {
    object.arrives_mid_tile && object_step_to_middle(object)
}

fn tile_named(state: &FieldState, at: u16) -> TileSpot {
    TileSpot {
        column: event_byte(state, at),
        row: event_byte(state, at.wrapping_add(1)),
    }
}

fn tile_in_variables(state: &FieldState, at: u16) -> TileSpot {
    TileSpot {
        column: event_variable(state, at) as u8,
        row: event_variable(state, at.wrapping_add(1)) as u8,
    }
}

fn walk_to_tile(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    goal: TileSpot,
    turns: bool,
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.steps_left != 0 {
        return event_stop(at);
    }
    if !on_tile(&object, goal) {
        let mut next = step_until_turn(state, tables, current, goal, turns);
        next.at = at;
        return next;
    }
    if still_centring(&mut object) {
        if turns {
            object_animate_walk(&mut object);
        }
        state.field_objects[current] = object;
        return event_stop(at);
    }
    if turns {
        object_animate_stand(&mut object);
    }
    state.field_objects[current] = object;
    event_go_on(at.wrapping_add(3))
}

/// `EventWalkToTile`: command $96.
pub fn event_walk_to_tile(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let goal = tile_named(state, at.wrapping_add(1));
    walk_to_tile(state, tables, goal, true, at)
}

/// `EventWalkToTileByVariables`: command $97.
pub fn event_walk_to_tile_by_variables(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let goal = tile_in_variables(state, at.wrapping_add(1));
    walk_to_tile(state, tables, goal, true, at)
}

/// `EventSlideToTile`: command $A0.
pub fn event_slide_to_tile(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let goal = tile_named(state, at.wrapping_add(1));
    walk_to_tile(state, tables, goal, false, at)
}

/// `EventSlideToTileByVariables`: command $A1.
pub fn event_slide_to_tile_by_variables(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let goal = tile_in_variables(state, at.wrapping_add(1));
    walk_to_tile(state, tables, goal, false, at)
}

/// `EventStepToTile`: command $9A.
pub fn event_step_to_tile(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    let goal = tile_named(state, at.wrapping_add(1));
    if object.command_under_way {
        if object.steps_left != 0 {
            return event_stop(at);
        }
    } else if !on_tile(&object, goal) {
        let frames = event_byte(state, at.wrapping_add(3));
        return step_for_frames(state, tables, current, goal, frames, at);
    } else if still_centring(&mut object) {
        object_animate_walk(&mut object);
        state.field_objects[current] = object;
        return event_stop(at);
    }
    object.command_under_way = false;
    object_animate_stand(&mut object);
    state.field_objects[current] = object;
    event_go_on(at.wrapping_add(4))
}

fn within_one(own: u8, goal: u8) -> bool {
    own == goal || own.wrapping_add(1) == goal || own.wrapping_sub(1) == goal
}

fn beside(object: &FieldObject, other: &FieldObject) -> bool {
    within_one(object_row(object), object_row(other))
        && within_one(object_column(object), object_column(other))
}

fn can_be_reached(other: Option<&FieldObject>) -> bool {
    other.is_some_and(|other| !other.out_of_play)
}

fn still_closing_in(object: &mut FieldObject, other: &FieldObject) -> bool {
    object.arrives_exactly && object_step_onto_object(object, other)
}

fn go_after(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    other: Option<usize>,
    turns: bool,
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.steps_left != 0 {
        return event_stop(at);
    }
    let other_object = other.and_then(|index| state.field_objects.get(index).cloned());
    if can_be_reached(other_object.as_ref())
        && let Some(other_object) = other_object.as_ref()
        && !beside(&object, other_object)
    {
        let mut next = step_until_turn(state, tables, current, tile_of(other_object), turns);
        next.at = at;
        return next;
    }
    if let Some(other_object) = other_object.as_ref()
        && can_be_reached(Some(other_object))
        && beside(&object, other_object)
        && still_closing_in(&mut object, other_object)
    {
        if turns {
            object_animate_walk(&mut object);
        }
        state.field_objects[current] = object;
        return event_stop(at);
    }
    if turns {
        object_animate_stand(&mut object);
    }
    state.field_objects[current] = object;
    event_go_on(at.wrapping_add(2))
}

/// `EventWalkToObject`: command $94.
pub fn event_walk_to_object(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let other = event_object_at(state, at.wrapping_add(1));
    go_after(state, tables, Some(other), true, at)
}

/// `EventWalkToMember`: command $95.
pub fn event_walk_to_member(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let other = event_member_at(state, at.wrapping_add(1));
    go_after(state, tables, other, true, at)
}

/// `EventSlideToObject`: command $9E.
pub fn event_slide_to_object(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let other = event_object_at(state, at.wrapping_add(1));
    go_after(state, tables, Some(other), false, at)
}

/// `EventSlideToMember`: command $9F.
pub fn event_slide_to_member(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let other = event_member_at(state, at.wrapping_add(1));
    go_after(state, tables, other, false, at)
}

/// `EventFollowObject`: command $B5.
pub fn event_follow_object(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let _ = event_walk_to_object(state, tables, at);
    event_stop(at)
}

/// `EventFollowMember`: command $B6.
pub fn event_follow_member(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let next = event_walk_to_member(state, tables, at);
    EventNext {
        at,
        more: next.more,
    }
}

fn step_after(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    other: Option<usize>,
    at: u16,
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    let other_object = other.and_then(|index| state.field_objects.get(index).cloned());
    if object.command_under_way {
        if object.steps_left != 0 {
            return event_stop(at);
        }
        object.command_under_way = false;
        state.field_objects[current] = object;
        return event_go_on(at.wrapping_add(3));
    }
    if can_be_reached(other_object.as_ref())
        && let Some(other_object) = other_object.as_ref()
    {
        if !beside(&object, other_object) {
            let frames = event_byte(state, at.wrapping_add(2));
            return step_for_frames(state, tables, current, tile_of(other_object), frames, at);
        }
        if still_closing_in(&mut object, other_object) {
            object_animate_walk(&mut object);
            state.field_objects[current] = object;
            return event_stop(at);
        }
    }
    object_animate_stand(&mut object);
    state.field_objects[current] = object;
    event_go_on(at.wrapping_add(3))
}

/// `EventStepToObject`: command $98.
pub fn event_step_to_object(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let other = event_object_at(state, at.wrapping_add(1));
    step_after(state, tables, Some(other), at)
}

/// `EventStepToMember`: command $99.
pub fn event_step_to_member(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    let other = event_member_at(state, at.wrapping_add(1));
    step_after(state, tables, other, at)
}

/// `EventKeepNearMember`: command $8F.
pub fn event_keep_near_member(
    state: &mut FieldState,
    tables: &WalkTables<'_>,
    at: u16,
) -> EventNext {
    const NEAR_LEFT: u8 = 1;
    const NEAR_RIGHT: u8 = 14;
    const NEAR_TOP: u8 = 1;
    const NEAR_FOOT: u8 = 13;
    let current = usize::from(state.current_object);
    let Some(mut object) = state.field_objects.get(current).cloned() else {
        return event_stop(at);
    };
    if object.steps_left != 0 {
        return event_stop(at);
    }
    let member = event_member_at(state, at.wrapping_add(1))
        .and_then(|index| state.field_objects.get(index).cloned());
    if can_be_reached(member.as_ref())
        && let Some(member) = member.as_ref()
        && !beside(&object, member)
    {
        let column = object_column(&object).wrapping_sub(tables.field_map.view_left() >> 1);
        let row = object_row(&object).wrapping_sub(tables.field_map.view_top() >> 1);
        if column <= NEAR_LEFT || column >= NEAR_RIGHT || row <= NEAR_TOP || row >= NEAR_FOOT {
            let mut next = step_until_turn(state, tables, current, tile_of(member), true);
            next.at = at;
            return next;
        }
    }
    object_animate_stand(&mut object);
    state.field_objects[current] = object;
    event_go_on(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldObject, FieldState, MapLayer, ANIMATION_STAND, ANIMATION_WALK, FACE_DOWN, FACE_RIGHT, NO_OBJECT};

    fn tables<'a>(
        quarter: &'a [[u8; QUARTER_STEPS]],
        sine: &'a [i8],
        facing: &'a [u8],
        random: &'a [u8],
        map: &'a FieldMap,
    ) -> WalkTables<'a> {
        WalkTables {
            quarter_directions: quarter,
            sine_table: sine,
            facing_of_angle: facing,
            random_numbers: random,
            field_map: map,
        }
    }

    #[test]
    fn walk_slide_step_after_and_keep_near_commands_work() {
        let mut state = FieldState {
            current_object: 0,
            object_count: 3,
            ..FieldState::default()
        };
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_objects[0] = FieldObject {
            x: 0x0100,
            y: 0x0100,
            speed: 0x10,
            script_delay: 2,
            facing: FACE_DOWN,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            x: 0x0100,
            y: 0x0100,
            speed: 0x10,
            ..FieldObject::default()
        };
        state.field_objects[2] = FieldObject {
            x: 0x0300,
            y: 0x0100,
            ..FieldObject::default()
        };
        let mut quarter = [[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        quarter[0][1] = 0;
        let mut sine = vec![0i8; 256];
        sine[0x40] = 127;
        let mut facing = vec![0u8; 256];
        facing[0] = FACE_RIGHT;
        let map = FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let random = [0u8, 0, 0];
        let walk = tables(&quarter, &sine, &facing, &random, &map);
        state.script_data[1] = 2;
        state.script_data[2] = 1;
        let next = event_walk_to_tile(&mut state, &walk, 0);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 2);
        assert_eq!(state.field_objects[0].walk_state, 2);
        assert_eq!(state.field_objects[0].step_x, 7);
        assert_eq!(state.field_objects[0].facing, FACE_RIGHT);
        assert_eq!(state.field_objects[0].animation, ANIMATION_WALK);
        state.field_objects[0].x = 0x0200;
        state.field_objects[0].steps_left = 0;
        state.field_objects[0].arrives_mid_tile = true;
        let next = event_walk_to_tile(&mut state, &walk, 0);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 1);
        assert_eq!(state.field_objects[0].step_x, 0x10);
        assert_eq!(state.field_objects[0].step_y, 0x10);
        state.field_objects[0].x = 0x0280;
        state.field_objects[0].y = 0x01F0;
        state.field_objects[0].steps_left = 0;
        let next = event_walk_to_tile(&mut state, &walk, 0);
        assert!(next.more);
        assert_eq!(next.at, 3);
        assert_eq!(state.field_objects[0].animation, ANIMATION_STAND);
        state.field_objects[0].x = 0x0100;
        state.field_objects[0].y = 0x0100;
        state.field_objects[0].facing = FACE_DOWN;
        state.event_variables[0] = 2;
        state.event_variables[1] = 1;
        state.script_data[11] = 0;
        state.script_data[12] = 1;
        let next = event_slide_to_tile_by_variables(&mut state, &walk, 10);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].facing, FACE_DOWN);
        assert_eq!(state.field_objects[0].step_x, 7);
        state.field_objects[0].steps_left = 0;
        state.field_objects[0].x = 0x0100;
        state.field_objects[0].y = 0x0100;
        state.script_data[21] = 2;
        state.script_data[22] = 1;
        state.script_data[23] = 3;
        state.script_data[24] = 0;
        let next = event_step_to_tile(&mut state, &walk, 20);
        assert!(!next.more);
        assert!(state.field_objects[0].command_under_way);
        assert_eq!(state.field_objects[0].steps_left, 3);
        state.field_objects[0].steps_left = 0;
        let next = event_step_to_tile(&mut state, &walk, 20);
        assert_eq!(next.at, 24);
        assert!(!state.field_objects[0].command_under_way);
        state.field_objects[0].x = 0x0100;
        state.field_objects[0].y = 0x0100;
        state.script_data[31] = 4;
        let next = event_walk_to_object(&mut state, &walk, 30);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 2);
        state.field_objects[0].x = 0x0200;
        state.field_objects[0].y = 0x0100;
        state.field_objects[0].steps_left = 0;
        state.field_objects[0].arrives_exactly = true;
        state.script_data[31] = 4;
        let next = event_walk_to_object(&mut state, &walk, 30);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 1);
        assert_eq!(state.field_objects[0].walk_state, 1);
        assert_eq!(state.field_objects[0].step_x, 0x10);
        state.field_objects[0].x = 0x0300;
        state.field_objects[0].steps_left = 0;
        let next = event_walk_to_object(&mut state, &walk, 30);
        assert!(next.more);
        assert_eq!(next.at, 32);
        state.field_objects[0].x = 0x0100;
        state.field_objects[0].y = 0x0100;
        state.field_objects[0].arrives_exactly = false;
        state.script_data[41] = 4;
        state.script_data[42] = 5;
        let next = event_step_to_object(&mut state, &walk, 40);
        assert!(!next.more);
        assert!(state.field_objects[0].command_under_way);
        state.field_objects[0].steps_left = 0;
        let next = event_step_to_object(&mut state, &walk, 40);
        assert!(next.more);
        assert_eq!(next.at, 43);
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_objects[0].x = 0x0100;
        state.field_objects[0].y = 0x0100;
        state.field_objects[0].steps_left = 0;
        state.field_objects[0].command_under_way = false;
        state.field_objects[2].x = 0x0900;
        state.field_objects[2].y = 0x0900;
        state.script_data[51] = 4;
        let next = event_follow_object(&mut state, &walk, 50);
        assert!(!next.more);
        assert_eq!(next.at, 50);
        state.field_objects[0].steps_left = 0;
        state.script_data[61] = 0;
        let next = event_follow_member(&mut state, &walk, 60);
        assert!(next.more);
        assert_eq!(next.at, 60);
        state.field_party.members = [0, 2, NO_OBJECT];
        state.field_objects[0].x = 0x0100;
        state.field_objects[0].y = 0x0100;
        state.field_objects[0].steps_left = 0;
        state.field_objects[0].command_under_way = false;
        let map_edge = FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let edge_walk = tables(&quarter, &sine, &facing, &random, &map_edge);
        state.field_objects[1].x = 0x0300;
        state.field_objects[1].y = 0x0100;
        state.script_data[71] = 2;
        let next = event_keep_near_member(&mut state, &edge_walk, 70);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].steps_left, 2);
        state.field_objects[0].x = 0x0500;
        state.field_objects[0].y = 0x0500;
        state.field_objects[0].steps_left = 0;
        state.field_objects[2].x = 0x0900;
        state.field_objects[2].y = 0x0900;
        let next = event_keep_near_member(&mut state, &edge_walk, 70);
        assert!(next.more);
        assert_eq!(next.at, 72);
    }
}

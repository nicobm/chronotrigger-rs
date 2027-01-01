//! `event_object_facing.c`: event commands that turn an object.

use crate::data::tables::field::QUARTER_STEPS;
use crate::field::object_ahead::{object_column, object_row};
use crate::field::object_heading::object_direction_to;
use crate::field::{
    event_byte, event_go_on, event_member_at, event_object_at, event_stop, event_variable,
    EventNext, FieldState, TileSpot, FACE_DOWN, FACE_LEFT, FACE_RIGHT, FACE_UP,
    FACINGS, NO_OBJECT,
};

fn turn_object(state: &mut FieldState, object: usize, side: u8, next: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(object) {
        object.facing = side % FACINGS as u8;
        object.pose_ticks = 0;
    }
    event_stop(next)
}

fn turn_current(state: &mut FieldState, side: u8, next: u16) -> EventNext {
    let object = usize::from(state.current_object);
    turn_object(state, object, side, next)
}

/// `EventFaceUp`: event command $0F.
pub fn event_face_up(state: &mut FieldState, at: u16) -> EventNext {
    turn_current(state, FACE_UP, at.wrapping_add(1))
}

/// `EventFaceDown`: event command $17.
pub fn event_face_down(state: &mut FieldState, at: u16) -> EventNext {
    turn_current(state, FACE_DOWN, at.wrapping_add(1))
}

/// `EventFaceLeft`: event command $1B.
pub fn event_face_left(state: &mut FieldState, at: u16) -> EventNext {
    turn_current(state, FACE_LEFT, at.wrapping_add(1))
}

/// `EventFaceRight`: event command $1D.
pub fn event_face_right(state: &mut FieldState, at: u16) -> EventNext {
    turn_current(state, FACE_RIGHT, at.wrapping_add(1))
}

/// `EventFace`: the object turns to the side the command gives.
pub fn event_face(state: &mut FieldState, at: u16) -> EventNext {
    let side = event_byte(state, at.wrapping_add(1));
    turn_current(state, side, at.wrapping_add(2))
}

/// `EventFaceByVariable`: the object turns to the side of a variable.
pub fn event_face_by_variable(state: &mut FieldState, at: u16) -> EventNext {
    let side = event_variable(state, at.wrapping_add(1)) as u8;
    turn_current(state, side, at.wrapping_add(2))
}

fn turn_other(state: &mut FieldState, at: u16, side: u8) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    turn_object(state, object, side, at.wrapping_add(2))
}

/// `EventFaceOtherUp`: turns another object to face up.
pub fn event_face_other_up(state: &mut FieldState, at: u16) -> EventNext {
    turn_other(state, at, FACE_UP)
}

/// `EventFaceOtherDown`: turns another object to face down.
pub fn event_face_other_down(state: &mut FieldState, at: u16) -> EventNext {
    turn_other(state, at, FACE_DOWN)
}

/// `EventFaceOtherLeft`: turns another object to face left.
pub fn event_face_other_left(state: &mut FieldState, at: u16) -> EventNext {
    turn_other(state, at, FACE_LEFT)
}

/// `EventFaceOtherRight`: turns another object to face right.
pub fn event_face_other_right(state: &mut FieldState, at: u16) -> EventNext {
    turn_other(state, at, FACE_RIGHT)
}

#[allow(clippy::too_many_arguments)]
fn turn_towards(
    state: &mut FieldState,
    other: Option<usize>,
    at: u16,
    quarter_directions: &[[u8; QUARTER_STEPS]],
    facing_of_angle: &[u8],
) -> EventNext {
    let current = usize::from(state.current_object);
    let Some(object) = state.field_objects.get(current).cloned() else {
        return event_go_on(at.wrapping_add(2));
    };
    let Some(other_index) = other else {
        return event_go_on(at.wrapping_add(2));
    };
    let Some(other) = state.field_objects.get(other_index) else {
        return event_go_on(at.wrapping_add(2));
    };
    if other.out_of_play {
        return event_go_on(at.wrapping_add(2));
    }
    let mut from = TileSpot {
        column: object_column(&object),
        row: object_row(&object),
    };
    let mut to = TileSpot {
        column: object_column(other),
        row: object_row(other),
    };
    if from.column == to.column && from.row == to.row {
        from = TileSpot {
            column: object.x as u8,
            row: object.y as u8,
        };
        to = TileSpot {
            column: other.x as u8,
            row: other.y as u8,
        };
    }
    let direction = object_direction_to(from, to, quarter_directions);
    let side = facing_of_angle
        .get(usize::from(direction))
        .copied()
        .unwrap_or(0);
    turn_object(state, current, side, at.wrapping_add(2))
}

/// `EventFaceObject`: turns the current object toward another object.
#[allow(clippy::too_many_arguments)]
pub fn event_face_object(
    state: &mut FieldState,
    at: u16,
    quarter_directions: &[[u8; QUARTER_STEPS]],
    facing_of_angle: &[u8],
) -> EventNext {
    let other = event_object_at(state, at.wrapping_add(1));
    turn_towards(state, Some(other), at, quarter_directions, facing_of_angle)
}

/// `EventFaceMember`: turns the current object toward a party member.
pub fn event_face_member(
    state: &mut FieldState,
    at: u16,
    quarter_directions: &[[u8; QUARTER_STEPS]],
    facing_of_angle: &[u8],
) -> EventNext {
    let other = event_member_at(state, at.wrapping_add(1));
    turn_towards(state, other, at, quarter_directions, facing_of_angle)
}

const _: () = {
    let _ = NO_OBJECT;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;

    #[test]
    fn facing_sides_variables_and_members_work() {
        let mut state = FieldState::default();
        state.field_party.members[0] = 1;
        state.script_data[1] = 3;
        let next = event_face_up(&mut state, 0);
        assert_eq!(state.field_objects[0].facing, FACE_UP);
        assert_eq!(next.at, 1);
        assert!(!next.more);
        event_face_down(&mut state, 0);
        assert_eq!(state.field_objects[0].facing, FACE_DOWN);
        event_face_left(&mut state, 0);
        assert_eq!(state.field_objects[0].facing, FACE_LEFT);
        event_face_right(&mut state, 0);
        assert_eq!(state.field_objects[0].facing, FACE_RIGHT);
        event_face(&mut state, 0);
        assert_eq!(state.field_objects[0].facing, 3);
        state.script_data[1] = 0;
        state.event_variables[0] = 2;
        event_face_by_variable(&mut state, 0);
        assert_eq!(state.field_objects[0].facing, 2);
        state.script_data[1] = 2;
        event_face_other_down(&mut state, 0);
        assert_eq!(state.field_objects[1].facing, FACE_DOWN);
        state.script_data[1] = 0;
        let tables = [[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let angles = [0u8; 256];
        let next = event_face_member(&mut state, 0, &tables, &angles);
        assert!(!next.more);
    }
}

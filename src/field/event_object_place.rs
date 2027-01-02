//! `event_object_place.c`: commands that place objects, set movement
//! properties and show or hide them.

use crate::field::object_ahead::{object_column, object_row};
use crate::field::{
    event_byte, event_go_on, event_object_at, event_stop, event_variable, object_to_tile,
    EventNext, FieldMap, FieldObject, FieldState, DEPTH_BEHIND, DEPTH_BEFORE, DEPTH_ORDINARY,
    LAYER_1, TILE_PLACES,
};

const TILE_MIDDLE: u8 = 0x80;
const TILE_FOOT: u8 = 0xFF;
const ORDINARY_PRIORITY: u8 = 2;
const PRIORITY_IN_FRONT: u8 = 3;
const KEPT_BACK: i8 = -1;
const HIDDEN: i8 = 0;
const SHOWN: i8 = 1;

/// `EventSetSolidity`: bit 0 stops others, bit 1 allows pushing.
pub fn event_set_solidity(state: &mut FieldState, at: u16) -> EventNext {
    const SOLID: u8 = 0x01;
    const CAN_BE_PUSHED: u8 = 0x02;
    let how = event_byte(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.solid = how & SOLID != 0;
        object.can_be_pushed = how & CAN_BE_PUSHED != 0;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetScriptSpeed`: sets how often the object's script gets a turn.
pub fn event_set_script_speed(state: &mut FieldState, at: u16) -> EventNext {
    let delay = event_byte(state, at.wrapping_add(1)).wrapping_add(1);
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.script_delay = delay;
        object.script_countdown = delay;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetWalkSpeed`: sets how fast the object walks.
pub fn event_set_walk_speed(state: &mut FieldState, at: u16) -> EventNext {
    let speed = event_byte(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.speed = speed;
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventSetWalkSpeedByVariable`: the same from one of the script's variables.
pub fn event_set_walk_speed_by_variable(state: &mut FieldState, at: u16) -> EventNext {
    let speed = event_variable(state, at.wrapping_add(1)) as u8;
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.speed = speed;
    }
    event_go_on(at.wrapping_add(2))
}

fn follow_ground(state: &mut FieldState, object_index: usize, field_map: &FieldMap) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    if !object.depth_by_ground {
        return;
    }
    let layer = &field_map.layers[LAYER_1];
    let column = object_column(&object) & layer.column_mask;
    let row = object_row(&object) & layer.row_mask;
    let ground = field_map
        .ground
        .get(usize::from(row))
        .and_then(|line| line.get(usize::from(column)))
        .copied()
        .unwrap_or_default();
    // The original swaps which ground bit belongs to the upper and lower
    // halves for every object.
    let upper = ground.lower_in_front;
    let lower = ground.upper_in_front;
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.upper_priority = if upper {
            PRIORITY_IN_FRONT
        } else {
            ORDINARY_PRIORITY
        };
        object.lower_priority = if lower {
            PRIORITY_IN_FRONT
        } else {
            ORDINARY_PRIORITY
        };
    }
}

/// `EventPlaceOnTile`: puts the object on a tile, at the middle of its lower
/// edge.
pub fn event_place_on_tile(state: &mut FieldState, field_map: &FieldMap, at: u16) -> EventNext {
    let column = event_byte(state, at.wrapping_add(1));
    let row = event_byte(state, at.wrapping_add(2));
    let current = usize::from(state.current_object);
    if let Some(object) = state.field_objects.get_mut(current) {
        object_to_tile(object, column, row, TILE_MIDDLE, TILE_FOOT);
    }
    follow_ground(state, current, field_map);
    event_go_on(at.wrapping_add(3))
}

/// `EventPlaceOnTileByVariables`: puts the object on the tile named by two
/// variables.
pub fn event_place_on_tile_by_variables(
    state: &mut FieldState,
    field_map: &FieldMap,
    at: u16,
) -> EventNext {
    let column = event_variable(state, at.wrapping_add(1)) as u8;
    let row = event_variable(state, at.wrapping_add(2)) as u8;
    let current = usize::from(state.current_object);
    if let Some(object) = state.field_objects.get_mut(current) {
        let in_x = object.x as u8;
        object_to_tile(object, column, row, in_x, TILE_FOOT);
    }
    follow_ground(state, current, field_map);
    event_go_on(at.wrapping_add(3))
}

/// `EventPlaceExactly`: puts the object at an exact place.
pub fn event_place_exactly(state: &mut FieldState, field_map: &FieldMap, at: u16) -> EventNext {
    let x = crate::field::event_word(state, at.wrapping_add(1));
    let y = crate::field::event_word(state, at.wrapping_add(3));
    let current = usize::from(state.current_object);
    if let Some(object) = state.field_objects.get_mut(current) {
        object.x = x;
        object.y = y;
    }
    follow_ground(state, current, field_map);
    event_go_on(at.wrapping_add(5))
}

/// `EventSetPriority`: says which layers the object stands before.
pub fn event_set_priority(state: &mut FieldState, field_map: &FieldMap, at: u16) -> EventNext {
    const BEHIND_OTHERS: u8 = 0x04;
    const BEFORE_OTHERS: u8 = 0x08;
    const BY_GROUND: u8 = 0x80;
    let rule = event_byte(state, at.wrapping_add(1));
    let current = usize::from(state.current_object);
    if let Some(object) = state.field_objects.get_mut(current) {
        object.depth_list = if rule & BEHIND_OTHERS != 0 {
            DEPTH_BEHIND
        } else if rule & BEFORE_OTHERS != 0 {
            DEPTH_BEFORE
        } else {
            DEPTH_ORDINARY
        };
        object.depth_by_ground = rule & BY_GROUND != 0;
        if !object.depth_by_ground {
            object.lower_priority = (rule >> 4) & 3;
            object.upper_priority = rule & 3;
        }
        object.pose = crate::field::NO_POSE;
        object.pose_ticks = 0;
    }
    if state
        .field_objects
        .get(current)
        .is_some_and(|object| object.depth_by_ground)
    {
        follow_ground(state, current, field_map);
    }
    event_go_on(at.wrapping_add(2))
}

fn set_shown(state: &mut FieldState, object: usize, showing: i8, next: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(object) {
        object.drawing_state = showing;
    }
    event_stop(next)
}

/// `EventShowObject`: shows the object.
pub fn event_show_object(state: &mut FieldState, at: u16) -> EventNext {
    let current = usize::from(state.current_object);
    set_shown(state, current, SHOWN, at.wrapping_add(1))
}

/// `EventHideObject`: hides the object.
pub fn event_hide_object(state: &mut FieldState, at: u16) -> EventNext {
    let current = usize::from(state.current_object);
    set_shown(state, current, HIDDEN, at.wrapping_add(1))
}

/// `EventHideObject80`: hides the object and keeps it back for a battle.
pub fn event_hide_object80(state: &mut FieldState, at: u16) -> EventNext {
    let current = usize::from(state.current_object);
    set_shown(state, current, KEPT_BACK, at.wrapping_add(1))
}

/// `EventShowOther`: shows another object.
pub fn event_show_other(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    set_shown(state, object, SHOWN, at.wrapping_add(2))
}

/// `EventHideOther`: hides another object.
pub fn event_hide_other(state: &mut FieldState, at: u16) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    set_shown(state, object, HIDDEN, at.wrapping_add(2))
}

const _: () = {
    let _ = (FieldObject::default, TILE_PLACES);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldState, MapLayer};

    #[test]
    fn place_properties_and_showing_work() {
        let mut state = FieldState::default();
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer {
            columns: 64,
            rows: 64,
            column_mask: 63,
            row_mask: 63,
            ..MapLayer::default()
        };
        state.script_data[1] = 3;
        event_set_solidity(&mut state, 0);
        assert!(state.field_objects[0].solid);
        assert!(state.field_objects[0].can_be_pushed);
        state.script_data[5] = 4;
        event_set_script_speed(&mut state, 4);
        assert_eq!(state.field_objects[0].script_delay, 5);
        assert_eq!(state.field_objects[0].script_countdown, 5);
        state.script_data[7] = 12;
        event_set_walk_speed(&mut state, 6);
        assert_eq!(state.field_objects[0].speed, 12);
        state.script_data[1] = 0;
        state.event_variables[0] = 10;
        event_set_walk_speed_by_variable(&mut state, 0);
        assert_eq!(state.field_objects[0].speed, 10);
        state.script_data[10] = 3;
        state.script_data[11] = 4;
        event_place_on_tile(&mut state, &map, 9);
        assert_eq!(object_column(&state.field_objects[0]), 3);
        assert_eq!(object_row(&state.field_objects[0]), 4);
        state.script_data[14] = 1;
        state.script_data[15] = 2;
        state.script_data[16] = 4;
        state.script_data[17] = 0;
        event_place_exactly(&mut state, &map, 13);
        assert_eq!(state.field_objects[0].x, 0x0201);
        assert_eq!(state.field_objects[0].y, 0x0004);
        state.script_data[20] = 0x84;
        event_set_priority(&mut state, &map, 19);
        assert!(state.field_objects[0].depth_by_ground);
        assert_eq!(state.field_objects[0].pose, crate::field::NO_POSE);
        event_hide_object(&mut state, 30);
        assert_eq!(state.field_objects[0].drawing_state, HIDDEN);
        event_hide_object80(&mut state, 30);
        assert_eq!(state.field_objects[0].drawing_state, KEPT_BACK);
        event_show_object(&mut state, 30);
        assert_eq!(state.field_objects[0].drawing_state, SHOWN);
        state.script_data[31] = 2;
        event_hide_other(&mut state, 30);
        assert_eq!(state.field_objects[1].drawing_state, HIDDEN);
    }

    #[test]
    fn follow_ground_uses_the_original_swapped_priorities() {
        use crate::data::tables::field::MapGround;
        use crate::field::{GLINT, OBJECT_PERSON};
        let mut state = FieldState::default();
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer {
            column_mask: 63,
            row_mask: 63,
            ..MapLayer::default()
        };
        map.ground[4][3] = MapGround {
            upper_in_front: true,
            lower_in_front: false,
            ..MapGround::default()
        };
        state.field_objects[0] = FieldObject {
            x: 0x0380,
            y: 0x04FF,
            depth_by_ground: true,
            object_type: OBJECT_PERSON,
            kind: GLINT,
            ..FieldObject::default()
        };
        state.script_data[1] = 3;
        state.script_data[2] = 4;
        event_place_on_tile(&mut state, &map, 0);
        assert_eq!(state.field_objects[0].upper_priority, 2);
        assert_eq!(state.field_objects[0].lower_priority, 3);
        state.field_objects[0].kind = 0;
        state.field_objects[0].depth_by_ground = true;
        event_place_on_tile(&mut state, &map, 0);
        assert_eq!(state.field_objects[0].upper_priority, 2);
        assert_eq!(state.field_objects[0].lower_priority, 3);
    }
}

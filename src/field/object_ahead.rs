//! `object_ahead.c`: what stands in an object's way, and four tests of where
//! an object is by the scrolling limits.

use crate::field::{
    FieldMap, FieldObject, FieldState, FACE_DOWN, FACE_LEFT, FACE_UP, FIELD_OBJECTS,
    NO_OBJECT, TILE_PLACES,
};

/// `object_column`: the tile column an object stands in.
#[must_use]
pub const fn object_column(object: &FieldObject) -> u8 {
    (object.x >> 8) as u8
}

/// `object_row`: the tile row an object stands in.
#[must_use]
pub const fn object_row(object: &FieldObject) -> u8 {
    (object.y >> 8) as u8
}

/// `ObjectReachedLowerEdge`: whether an object stands below the lower limit.
#[must_use]
pub fn object_reached_lower_edge(object: &FieldObject, field_map: &FieldMap) -> bool {
    object_row(object) > field_map.limits.bottom
}

/// `ObjectReachedUpperEdge`: whether an object stands at or above the upper
/// limit.
#[must_use]
pub fn object_reached_upper_edge(object: &FieldObject, field_map: &FieldMap) -> bool {
    field_map.limits.top + 1 >= object_row(object)
}

/// `ObjectReachedRightEdge`: whether an object stands at or beyond the right
/// limit.
#[must_use]
pub fn object_reached_right_edge(object: &FieldObject, field_map: &FieldMap) -> bool {
    object_column(object) >= field_map.limits.right
}

/// `ObjectReachedLeftEdge`: whether an object stands at or before the left
/// limit.
#[must_use]
pub fn object_reached_left_edge(object: &FieldObject, field_map: &FieldMap) -> bool {
    field_map.limits.left >= object_column(object)
}

fn is_ahead(object: &FieldObject, other: &FieldObject) -> bool {
    let right = i32::from((other.x.wrapping_sub(object.x)) as i16);
    let down = i32::from((other.y.wrapping_sub(object.y)) as i16);
    let (along, aside) = match object.facing {
        FACE_UP => (-down, right),
        FACE_DOWN => (down, right),
        FACE_LEFT => (-right, down),
        _ => (right, down),
    };
    along > 0
        && along < TILE_PLACES
        && aside > -TILE_PLACES
        && aside < TILE_PLACES
}

/// `ObjectFindBlocker`: whether another solid object stands within a tile
/// ahead of an object.
#[must_use]
pub fn object_find_blocker(state: &FieldState, object_index: usize) -> bool {
    let Some(object) = state.field_objects.get(object_index) else {
        return false;
    };
    if !object.on_screen || !object.stops_for_objects {
        return false;
    }
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for number in (1..count).rev() {
        if number == object_index {
            continue;
        }
        let Some(other) = state.field_objects.get(number) else {
            continue;
        };
        if other.on_screen && !other.out_of_play && other.solid && is_ahead(object, other) {
            return true;
        }
    }
    false
}

const _: () = {
    let _ = NO_OBJECT;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldObject, FieldState, ScrollLimits};

    #[test]
    fn edges_and_ahead_blocker_work() {
        let map = FieldMap {
            limits: ScrollLimits {
                left: 2,
                right: 8,
                top: 3,
                bottom: 10,
            },
            ..FieldMap::default()
        };
        let object = FieldObject {
            x: 0x0500,
            y: 0x0B00,
            ..FieldObject::default()
        };
        assert_eq!(object_column(&object), 5);
        assert_eq!(object_row(&object), 11);
        assert!(object_reached_lower_edge(&object, &map));
        assert!(!object_reached_upper_edge(&object, &map));
        assert!(!object_reached_right_edge(&object, &map));
        assert!(!object_reached_left_edge(&object, &map));
        let mut state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            x: 0x0500,
            y: 0x0500,
            facing: crate::field::FACE_RIGHT,
            on_screen: true,
            stops_for_objects: true,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            x: 0x0500 + 0x80,
            y: 0x0500,
            on_screen: true,
            solid: true,
            ..FieldObject::default()
        };
        assert!(object_find_blocker(&state, 0));
        state.field_objects[1].solid = false;
        assert!(!object_find_blocker(&state, 0));
        state.field_objects[0].on_screen = false;
        assert!(!object_find_blocker(&state, 0));
    }
}

//! `object_move.c`: objects moving on the map: a step of the frame added to
//! the place, and the place on the screen that comes of it.

use crate::field::{
    FieldMap, FieldObject, LAYER_1, OBJECT_THIRD,
};

pub fn object_is_party(object: &FieldObject) -> bool {
    object.object_type <= OBJECT_THIRD && !object.out_of_play
}

fn step_in_tile(object: &mut FieldObject, place: u16, step: i16) -> u16 {
    let to = place.wrapping_add(step as u16);
    if to >> 8 != place >> 8 {
        object.steps_left = 0;
        return place;
    }
    to
}

/// `ObjectMove`, `ObjectMoveMember`, `ObjectMoveInArc`: moves an object by
/// its step, as long as its walk lasts.
pub fn object_move(object: &mut FieldObject) {
    const ANY_EDGE: u8 = 0x80;
    if object.steps_left == 0 {
        return;
    }
    object.steps_left = object.steps_left.wrapping_sub(1);
    if object.jumps {
        object.step_y = object.step_y.wrapping_add(i16::from(object.fall));
    } else if !object_is_party(object) {
        if object.walk_state == 0 {
            object.x = step_in_tile(object, object.x, object.step_x);
            object.y = step_in_tile(object, object.y, object.step_y);
            return;
        }
        if object.walk_state < ANY_EDGE {
            object.walk_state = 0;
        }
    }
    object.x = object.x.wrapping_add(object.step_x as u16);
    object.y = object.y.wrapping_add(object.step_y as u16);
}

/// `ObjectScreenPlace`: works out where on the original's screen an object
/// stands, in dots.
pub fn object_screen_place(object: &mut FieldObject, field_map: &FieldMap) {
    let view = &field_map.layers[LAYER_1];
    let x = i32::from((object.x as i16) >> 4);
    let y = i32::from((object.y as i16) >> 4);
    object.screen_x = (x - view.x) as i16;
    object.screen_y = (y - view.y) as i16;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldObject, MapLayer};

    #[test]
    fn objects_move_with_edges_jumps_and_screen_place() {
        let mut object = FieldObject {
            object_type: crate::field::OBJECT_PERSON,
            steps_left: 2,
            walk_state: 0,
            x: 0x01FD,
            step_x: 4,
            ..FieldObject::default()
        };
        object_move(&mut object);
        assert_eq!(object.x, 0x01FD);
        assert_eq!(object.steps_left, 0);
        let mut object = FieldObject {
            object_type: crate::field::OBJECT_PERSON,
            steps_left: 2,
            walk_state: 1,
            x: 0x0105,
            step_x: 4,
            ..FieldObject::default()
        };
        object_move(&mut object);
        assert_eq!(object.x, 0x0109);
        assert_eq!(object.walk_state, 0);
        let mut jumping = FieldObject {
            steps_left: 1,
            jumps: true,
            fall: 3,
            step_y: 1,
            ..FieldObject::default()
        };
        object_move(&mut jumping);
        assert_eq!(jumping.step_y, 4);
        assert_eq!(jumping.y, 4);
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer {
            x: 16,
            y: 8,
            ..MapLayer::default()
        };
        let mut view = FieldObject {
            x: 0x01A0,
            y: 0x00F0,
            ..FieldObject::default()
        };
        object_screen_place(&mut view, &map);
        assert_eq!(view.screen_x, 0x1A - 16);
        assert_eq!(view.screen_y, 0x0F - 8);
    }
}

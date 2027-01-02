//! `object_rows.c`: the drawing order of the objects, a list for each row of
//! the screen.

use crate::field::{
    FieldObject, FieldState, FIELD_OBJECTS, NO_OBJECT, OBJECT_ROW_END, OBJECT_ROW_FIRST,
};

/// `NO_ROW` in the field's objects.
pub const NO_ROW_FIELD: i16 = -0x4000;

fn row_of(object: &FieldObject) -> i16 {
    let row = i32::from(object.screen_y >> 2);
    if row < OBJECT_ROW_FIRST {
        return OBJECT_ROW_FIRST as i16;
    }
    if row >= OBJECT_ROW_END {
        OBJECT_ROW_END as i16 - 1
    } else {
        row as i16
    }
}

fn row_index(row: i16) -> Option<usize> {
    let index = i32::from(row) - OBJECT_ROW_FIRST;
    usize::try_from(index).ok().filter(|&index| {
        index < (OBJECT_ROW_END - OBJECT_ROW_FIRST) as usize
    })
}

/// `ObjectRowLeave`: takes an object out of the list of its row.
pub fn object_row_leave(state: &mut FieldState, object_index: usize) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    if object.row == NO_ROW_FIELD {
        return;
    }
    if object.before == NO_OBJECT {
        if let Some(index) = row_index(object.row)
            && let Some(head) = state.row_first.get_mut(index)
        {
            *head = object.after;
        }
    } else {
        if let Some(before) = state.field_objects.get_mut(usize::from(object.before)) {
            before.after = object.after;
        }
        if object.after == NO_OBJECT {
            // The original writes the preceding object number to
            // object_before_in_row + 0x80, which aliases object_on_screen[0].
            if let Some(first) = state.field_objects.first_mut() {
                first.on_screen = object.before != 0;
            }
        } else if let Some(after) = state.field_objects.get_mut(usize::from(object.after)) {
            after.before = object.before;
        }
    }
    if object.after != NO_OBJECT
        && let Some(after) = state.field_objects.get_mut(usize::from(object.after))
    {
        after.before = object.before;
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.before = NO_OBJECT;
        object.after = NO_OBJECT;
        object.row = NO_ROW_FIELD;
    }
}

/// `ObjectRowEnter`: puts an object at the head of the list of the row it
/// stands in.
pub fn object_row_enter(state: &mut FieldState, object_index: usize) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    if object.row != NO_ROW_FIELD {
        return;
    }
    let row = row_of(&object);
    let Some(index) = row_index(row) else {
        return;
    };
    let head = state.row_first.get(index).copied().unwrap_or(NO_OBJECT);
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.row = row;
        object.before = NO_OBJECT;
        object.after = head;
    }
    if head != NO_OBJECT
        && let Some(next) = state.field_objects.get_mut(usize::from(head))
    {
        next.before = object_index as u8;
    }
    if let Some(head) = state.row_first.get_mut(index) {
        *head = object_index as u8;
    }
}

/// `ObjectListsClear`: empties the drawing lists.
pub fn object_lists_clear(state: &mut FieldState) {
    state.row_first.fill(NO_OBJECT);
    for object in state.field_objects.iter_mut().take(FIELD_OBJECTS) {
        object.before = NO_OBJECT;
        object.after = NO_OBJECT;
        object.row = NO_ROW_FIELD;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;

    #[test]
    fn objects_enter_leave_and_clear_row_lists() {
        let mut state = FieldState::default();
        object_lists_clear(&mut state);
        state.field_objects[0].screen_y = 0x40;
        state.field_objects[1].screen_y = 0x43;
        object_row_enter(&mut state, 0);
        object_row_enter(&mut state, 1);
        let row = (0x40 >> 2) as i16;
        let index = usize::try_from(i32::from(row) - OBJECT_ROW_FIRST).unwrap_or(0);
        assert_eq!(state.row_first[index], 1);
        assert_eq!(state.field_objects[1].after, 0);
        assert_eq!(state.field_objects[0].before, 1);
        assert_eq!(state.field_objects[0].row, row);
        object_row_leave(&mut state, 0);
        assert_eq!(state.row_first[index], 1);
        assert_eq!(state.field_objects[1].after, NO_OBJECT);
        assert_eq!(state.field_objects[0].row, NO_ROW_FIELD);
        object_lists_clear(&mut state);
        assert!(state.row_first.iter().all(|&head| head == NO_OBJECT));
    }

    #[test]
    fn leaving_the_tail_writes_the_first_objects_on_screen_flag() {
        let mut state = FieldState::default();
        object_lists_clear(&mut state);
        state.field_objects[0].on_screen = true;
        state.field_objects[1].screen_y = 0x40;
        state.field_objects[2].screen_y = 0x40;
        object_row_enter(&mut state, 2);
        object_row_enter(&mut state, 1);
        assert_eq!(state.field_objects[1].after, 2);
        object_row_leave(&mut state, 2);
        assert_eq!(state.field_objects[1].after, NO_OBJECT);
        // The preceding object is 1, so object 0 counts as on screen.
        assert!(state.field_objects[0].on_screen);
    }
}

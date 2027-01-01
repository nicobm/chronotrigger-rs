//! `walk_pad.c`: walking by the pad.

use crate::field::{WalkStep, STEP_DOT};
use crate::input::pads::{
    Buttons, BUTTON_DOWN, BUTTON_LEFT, BUTTON_RIGHT, BUTTON_UP, WORK_DASH,
};

/// `MapWalkByPad`: turns the pad into the leader's walking: a dot a frame,
/// or two with the button for running held.
pub fn map_walk_by_pad(
    walk_step: &mut WalkStep,
    field_view_align: u8,
    leader_present: bool,
    held: Buttons,
) {
    let right = held & BUTTON_RIGHT != 0;
    let left = held & BUTTON_LEFT != 0;
    let down = held & BUTTON_DOWN != 0;
    let up = held & BUTTON_UP != 0;
    let pace = if held & WORK_DASH != 0 {
        2 * STEP_DOT
    } else {
        STEP_DOT
    };
    if field_view_align != 0
        || !leader_present
        || (right && left)
        || (down && up)
    {
        return;
    }
    let x = (i32::from(right) - i32::from(left)) * pace;
    let y = (i32::from(down) - i32::from(up)) * pace;
    walk_step.pad_x = x as i8;
    walk_step.pad_y = y as i8;
    walk_step.x = walk_step.x.wrapping_add(x as i16);
    walk_step.y = walk_step.y.wrapping_add(y as i16);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::WalkStep;
    use crate::input::pads::{BUTTON_DOWN, BUTTON_RIGHT};

    #[test]
    fn pad_sets_step_and_dash_doubles_it() {
        let mut step = WalkStep::default();
        map_walk_by_pad(&mut step, 0, true, BUTTON_RIGHT | BUTTON_DOWN);
        assert_eq!((step.pad_x, step.pad_y), (16, 16));
        assert_eq!((step.x, step.y), (16, 16));
        map_walk_by_pad(
            &mut step,
            0,
            true,
            WORK_DASH | BUTTON_RIGHT | BUTTON_DOWN,
        );
        assert_eq!((step.pad_x, step.pad_y), (32, 32));
        assert_eq!((step.x, step.y), (48, 48));
        map_walk_by_pad(&mut step, 1, true, BUTTON_RIGHT);
        assert_eq!((step.pad_x, step.pad_y), (32, 32));
    }
}

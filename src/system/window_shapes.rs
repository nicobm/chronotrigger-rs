//! `native/ct/src/system/window_shapes.h`: shapes of light and darkness that
//! open and close over a picture.

pub use crate::system::circle_window::{
    window_circle, window_radius_for_picture, window_round_draw, window_round_span,
};
pub use crate::system::four_corner_window::{
    window_corners_go_on, window_four_corners, WindowCorner,
};
pub use crate::system::window_wipe::{
    system_random, system_random_frame, system_random_word, window_wipe_draw, window_wipe_going,
    window_wipe_start, window_wipe_step, window_wipe_steps, RandomState, WipeState, WipeWay,
};
pub use crate::video::picture::{RoundForm, WindowRound, WindowSpan};

use crate::video::lines::{LINE_WIN1_LEFT, LINE_WIN1_RIGHT, LINE_WIN2_LEFT, LINE_WIN2_RIGHT};
use crate::video::picture::{Picture, Window};

/// `WindowShapeOff`: the window has no shape of its own any more and nothing
/// is inside it.
pub fn window_shape_off(picture: &mut Picture, window: usize) {
    picture.window_edges_off(window);
    let (left, right) = if window == 0 {
        (LINE_WIN1_LEFT, LINE_WIN1_RIGHT)
    } else {
        (LINE_WIN2_LEFT, LINE_WIN2_RIGHT)
    };
    picture.lines_off(left);
    picture.lines_off(right);
    if let Some(slot) = picture.window.get_mut(window) {
        *slot = Window { left: 1, right: 0 };
    }
}

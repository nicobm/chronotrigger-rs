//! `window_table_copies.c`: a window that stays as it was.

use crate::btlgfx::screen::{BattleBounds, BattleWindows};

/// `BattleGfxRepeatWindow`: gives one window the shape it had in the frame
/// before.
pub fn battle_gfx_repeat_window(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
) {
    // The original copied eight blocks of 27 lines, 216 lines in all, and
    // left the last 8 lines of the screen out of the copy.
    let last = bounds.last_line.min(215);
    for line in bounds.first_line..=last {
        let value = windows.window_row_before(window, line).copied();
        if let Some(value) = value
            && let Some(row) = windows.window_row_mut(window, line)
        {
            *row = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::screen::window_straight;
    use crate::video::picture::WindowEdge;

    #[test]
    fn repeat_restores_the_noted_rows() {
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 223,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        let edge = WindowEdge {
            left: 3.0,
            right: 20.0,
        };
        windows.window_rows_fill(0, 0, 224, edge, bounds);
        windows.window_rows_note(bounds);
        windows.window_rows_fill(0, 0, 224, WindowEdge::default(), bounds);
        battle_gfx_repeat_window(&mut windows, 0, bounds);
        assert_eq!(windows.window_row(0, 2), Some(&window_straight(edge)));
        assert_eq!(windows.window_row(0, 215), Some(&window_straight(edge)));
        // The last 8 lines are not copied in the original.
        assert_eq!(windows.window_row(0, 216), Some(&window_straight(WindowEdge::default())));
        assert_eq!(windows.window_row(0, 223), Some(&window_straight(WindowEdge::default())));
    }
}

//! `window_table_copies.c`: a window that stays as it was.

use crate::btlgfx::screen::{BattleBounds, BattleWindows};

/// `BattleGfxRepeatWindow`: gives one window the shape it had in the frame
/// before.
pub fn battle_gfx_repeat_window(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
) {
    for line in bounds.first_line..=bounds.last_line {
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
            last_line: 4,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        let edge = WindowEdge {
            left: 3.0,
            right: 20.0,
        };
        windows.window_rows_fill(0, 0, 5, edge, bounds);
        windows.window_rows_note(bounds);
        windows.window_rows_fill(0, 0, 5, WindowEdge::default(), bounds);
        battle_gfx_repeat_window(&mut windows, 0, bounds);
        assert_eq!(windows.window_row(0, 2), Some(&window_straight(edge)));
    }
}

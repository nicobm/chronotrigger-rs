//! `window_line.c`: a window cut by a slanting line through the screen's
//! middle.

use crate::btlgfx::screen::{BattleBounds, BattleWindows, edge_nothing, edge_whole};
use crate::btlgfx::window_triangles::battle_gfx_slope;
use crate::video::picture::{
    PICTURE_LEFT, PICTURE_RIGHT, SCREEN_LINES, SCREEN_WIDTH, WindowEdge, WindowRow,
};

fn held(x: f32) -> f32 {
    x.clamp(PICTURE_LEFT as f32 + 1.0, PICTURE_RIGHT as f32 - 1.0)
}

/// `BattleGfxDrawLineWindow`: one window covers all the picture on one side
/// of `slanting_line`.
pub fn battle_gfx_draw_line_window(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
) {
    const MIDDLE_ACROSS: i32 = SCREEN_WIDTH as i32 / 2;
    const MIDDLE_DOWN: i32 = SCREEN_LINES as i32 / 2;
    let border = windows.slanting_line.border;
    let x = if border.x == SCREEN_WIDTH as i16 - 1 {
        SCREEN_WIDTH as i32
    } else {
        i32::from(border.x)
    };
    let y = if border.y == SCREEN_LINES as i16 - 1 {
        SCREEN_LINES as i32
    } else {
        i32::from(border.y)
    };
    let slope = battle_gfx_slope((x - MIDDLE_ACROSS) as f32, (y - MIDDLE_DOWN) as f32);
    if y == MIDDLE_DOWN {
        if x > MIDDLE_ACROSS {
            // A line straight to the right (direction 0) only writes the
            // lower half as not covered; the upper half keeps whatever shape
            // this table had before.
            windows.window_rows_fill(
                window,
                MIDDLE_DOWN,
                bounds.last_line + 1,
                edge_nothing(),
                bounds,
            );
        } else {
            windows.window_rows_fill(
                window,
                bounds.first_line,
                MIDDLE_DOWN,
                edge_nothing(),
                bounds,
            );
            windows.window_rows_fill(
                window,
                MIDDLE_DOWN,
                bounds.last_line + 1,
                edge_whole(),
                bounds,
            );
        }
        return;
    }
    for line in bounds.first_line..=bounds.last_line {
        let upper = held(MIDDLE_ACROSS as f32 + (line - MIDDLE_DOWN) as f32 * slope);
        let lower = held(MIDDLE_ACROSS as f32 + (line + 1 - MIDDLE_DOWN) as f32 * slope);
        let row = if y > MIDDLE_DOWN {
            WindowRow {
                upper: WindowEdge {
                    left: upper,
                    right: PICTURE_RIGHT as f32,
                },
                lower: WindowEdge {
                    left: lower,
                    right: PICTURE_RIGHT as f32,
                },
            }
        } else {
            WindowRow {
                upper: WindowEdge {
                    left: PICTURE_LEFT as f32,
                    right: upper,
                },
                lower: WindowEdge {
                    left: PICTURE_LEFT as f32,
                    right: lower,
                },
            }
        };
        if let Some(slot) = windows.window_row_mut(window, line) {
            *slot = row;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::Point;

    #[test]
    fn horizontal_line_fills_above_or_below() {
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 223,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        let stale = crate::btlgfx::screen::window_straight(crate::video::picture::WindowEdge {
            left: 7.0,
            right: 9.0,
        });
        if let Some(row) = windows.window_row_mut(0, 111) {
            *row = stale;
        }
        windows.slanting_line.border = Point { x: 200, y: 112 };
        battle_gfx_draw_line_window(&mut windows, 0, bounds);
        // Straight to the right: the upper half keeps the shape it had.
        assert_eq!(windows.window_row(0, 111), Some(&stale));
        assert_eq!(windows.window_row(0, 112), Some(&crate::btlgfx::screen::window_straight(edge_nothing())));
        windows.slanting_line.border = Point { x: 50, y: 112 };
        battle_gfx_draw_line_window(&mut windows, 0, bounds);
        assert_eq!(windows.window_row(0, 111), Some(&crate::btlgfx::screen::window_straight(edge_nothing())));
        assert_eq!(windows.window_row(0, 112), Some(&crate::btlgfx::screen::window_straight(edge_whole())));
    }

    #[test]
    fn slanting_line_cuts_each_row_apart() {
        let bounds = BattleBounds {
            first_line: 100,
            last_line: 120,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        windows.slanting_line.border = Point { x: 255, y: 150 };
        battle_gfx_draw_line_window(&mut windows, 1, bounds);
        let row = windows.window_row(1, 115).copied().unwrap_or_default();
        assert!(row.upper.left > 128.0);
        assert_eq!(row.upper.right, PICTURE_RIGHT as f32);
        assert!(row.lower.left > row.upper.left);
    }
}

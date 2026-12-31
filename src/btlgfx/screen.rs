//! The battle screen's window rows and the shared shape state
//! (`btlgfx_screen_state.c`, `btlgfx_screen.h`).

use crate::btlgfx::ways::Point;
use crate::video::lines::{LINES_FIRST, LINES_KEPT, LINES_LAST};
use crate::video::picture::{WindowEdge, WindowRow};

/// `FinePoint`: a corner between dots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FinePoint {
    pub x: f32,
    pub y: f32,
}

/// `SlantingLine`: the point on the picture's border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlantingLine {
    pub border: Point,
}

/// The battle's own first and last picture lines (with the field slide).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleBounds {
    pub first_line: i32,
    pub last_line: i32,
}

/// `WindowRow` tables for the two windows, current and before the frame.
#[derive(Clone, Debug)]
pub struct BattleWindows {
    pub rows: [Vec<WindowRow>; 2],
    pub before: [Vec<WindowRow>; 2],
    pub slanting_line: SlantingLine,
    pub beam_corners: [[FinePoint; 4]; 2],
}

impl Default for BattleWindows {
    fn default() -> Self {
        Self {
            rows: [
                vec![WindowRow::default(); LINES_KEPT],
                vec![WindowRow::default(); LINES_KEPT],
            ],
            before: [
                vec![WindowRow::default(); LINES_KEPT],
                vec![WindowRow::default(); LINES_KEPT],
            ],
            slanting_line: SlantingLine::default(),
            beam_corners: [[FinePoint::default(); 4]; 2],
        }
    }
}

fn line_index(line: i32) -> usize {
    let within = line.clamp(LINES_FIRST, LINES_LAST);
    (within - LINES_FIRST) as usize
}

#[must_use]
pub const fn edge_whole() -> WindowEdge {
    WindowEdge {
        left: crate::video::picture::PICTURE_LEFT as f32,
        right: crate::video::picture::PICTURE_RIGHT as f32,
    }
}

#[must_use]
pub const fn edge_nothing() -> WindowEdge {
    WindowEdge {
        left: 0.0,
        right: 0.0,
    }
}

#[must_use]
pub const fn window_straight(edge: WindowEdge) -> WindowRow {
    WindowRow {
        upper: edge,
        lower: edge,
    }
}

impl BattleWindows {
    #[must_use]
    pub fn window_row(&self, window: usize, line: i32) -> Option<&WindowRow> {
        self.rows.get(window)?.get(line_index(line))
    }

    pub fn window_row_mut(&mut self, window: usize, line: i32) -> Option<&mut WindowRow> {
        self.rows.get_mut(window)?.get_mut(line_index(line))
    }

    #[must_use]
    pub fn window_row_before(&self, window: usize, line: i32) -> Option<&WindowRow> {
        self.before.get(window)?.get(line_index(line))
    }

    /// `window_rows_note`: copies the rows for the next frame's echoes.
    pub fn window_rows_note(&mut self, bounds: BattleBounds) {
        for window in 0..2 {
            for line in bounds.first_line..=bounds.last_line {
                let index = line_index(line);
                if let (Some(&value), Some(slot)) = (
                    self.rows.get(window).and_then(|rows| rows.get(index)),
                    self.before.get_mut(window).and_then(|rows| rows.get_mut(index)),
                ) {
                    *slot = value;
                }
            }
        }
    }

    /// `window_rows_fill`: straight edges on the rows from `first` up to `end`.
    pub fn window_rows_fill(
        &mut self,
        window: usize,
        first: i32,
        end: i32,
        edge: WindowEdge,
        bounds: BattleBounds,
    ) {
        let from = first.max(bounds.first_line);
        let to = end.min(bounds.last_line + 1);
        for line in from..to {
            if let Some(row) = self.window_row_mut(window, line) {
                *row = window_straight(edge);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_fill_clamp_to_bounds_and_note_copies() {
        let bounds = BattleBounds {
            first_line: 4,
            last_line: 8,
        };
        let mut windows = BattleWindows::default();
        let edge = WindowEdge {
            left: 2.0,
            right: 30.0,
        };
        windows.window_rows_fill(1, 0, 20, edge, bounds);
        assert_eq!(windows.window_row(1, 4), Some(&window_straight(edge)));
        assert_eq!(windows.window_row(1, 8), Some(&window_straight(edge)));
        assert_eq!(
            windows.window_row(1, 3),
            Some(&WindowRow::default())
        );
        windows.window_rows_note(bounds);
        assert_eq!(windows.window_row_before(1, 5), Some(&window_straight(edge)));
        assert_eq!(
            windows.window_row_before(1, 3),
            Some(&WindowRow::default())
        );
    }
}

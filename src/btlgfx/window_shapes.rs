//! `window_shapes.c`: windows cut to shapes with straight sides.

use crate::btlgfx::screen::{BattleBounds, BattleWindows, FinePoint};
use crate::btlgfx::window_triangles::battle_gfx_slope;
use crate::video::picture::{PICTURE_LEFT, PICTURE_RIGHT, WindowEdge, WindowRow};

fn edges_at(corners: &[FinePoint], height: f32) -> WindowEdge {
    let mut left = PICTURE_RIGHT as f32;
    let mut right = PICTURE_LEFT as f32;
    for from in corners {
        for to in corners {
            if from.y > height || to.y < height {
                continue;
            }
            let x = from.x + (height - from.y) * battle_gfx_slope(to.x - from.x, to.y - from.y);
            if x < left {
                left = x;
            }
            if x > right {
                right = x;
            }
        }
    }
    WindowEdge {
        left,
        right: right + 1.0,
    }
}

/// `window_hull`: fills a window between some corners, from the highest to
/// the lowest row they reach.
pub fn window_hull(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint],
    bounds: BattleBounds,
) {
    let Some(first_corner) = corners.first().copied() else {
        return;
    };
    let mut top = first_corner.y;
    let mut foot = first_corner.y;
    for corner in corners.iter().skip(1) {
        top = top.min(corner.y);
        foot = foot.max(corner.y);
    }
    let first = top.max(bounds.first_line as f32).round() as i32;
    let end = foot.min((bounds.last_line + 1) as f32).round() as i32;
    for line in first..end {
        let upper = edges_at(corners, (line as f32).max(top));
        let lower = edges_at(corners, ((line + 1) as f32).min(foot));
        if let Some(row) = windows.window_row_mut(window, line) {
            *row = WindowRow { upper, lower };
        }
    }
}

/// `BattleGfxDrawShape`: draws the shape held in the window's beam corners.
pub fn battle_gfx_draw_shape(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
) {
    let corners = windows
        .beam_corners
        .get(window)
        .copied()
        .unwrap_or_default();
    window_hull(windows, window, &corners, bounds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hull_fills_rows_between_corners() {
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 20,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        let corners = [
            FinePoint { x: 2.0, y: 4.0 },
            FinePoint { x: 10.0, y: 4.0 },
            FinePoint { x: 2.0, y: 10.0 },
            FinePoint { x: 10.0, y: 10.0 },
        ];
        window_hull(&mut windows, 0, &corners, bounds);
        let row = windows.window_row(0, 4).copied().unwrap_or_default();
        assert_eq!(row.upper.left, 2.0);
        assert_eq!(row.upper.right, 11.0);
        let row = windows.window_row(0, 9).copied().unwrap_or_default();
        assert_eq!(row.lower.left, 2.0);
        assert_eq!(row.lower.right, 11.0);
        assert_eq!(windows.window_row(0, 3), Some(&WindowRow::default()));
        windows.beam_corners[1] = corners;
        battle_gfx_draw_shape(&mut windows, 1, bounds);
        assert_eq!(windows.window_row(1, 5), windows.window_row(0, 5));
    }
}

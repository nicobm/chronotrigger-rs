//! `window_triangles.c`: triangles and falling beams cut out with a window.

use crate::btlgfx::screen::{BattleBounds, BattleWindows, FinePoint};
use crate::btlgfx::window_shapes::window_hull;

/// `BattleGfxSlope`: how far a side goes across on each row.
#[must_use]
pub fn battle_gfx_slope(across: f32, down: f32) -> f32 {
    if down == 0.0 { 0.0 } else { across / down }
}

/// `BattleGfxDrawTriangle`: cuts a window to a triangle.
pub fn battle_gfx_draw_triangle(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint; 3],
    bounds: BattleBounds,
) {
    window_hull(windows, window, corners, bounds);
}

/// `BattleGfxDrawFallingBeam`: cuts a window to a beam coming down from the
/// picture's upper edge.
pub fn battle_gfx_draw_falling_beam(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint; 3],
    bounds: BattleBounds,
) {
    let above = bounds.first_line as f32;
    let beam = [
        FinePoint {
            x: corners[0].x,
            y: above,
        },
        FinePoint {
            x: corners[1].x,
            y: above,
        },
        corners[0],
        corners[1],
    ];
    window_hull(windows, window, &beam, bounds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_and_beams_cut_windows() {
        assert_eq!(battle_gfx_slope(10.0, 0.0), 0.0);
        assert_eq!(battle_gfx_slope(10.0, 2.0), 5.0);
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 20,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        let corners = [
            FinePoint { x: 0.0, y: 2.0 },
            FinePoint { x: 10.0, y: 2.0 },
            FinePoint { x: 5.0, y: 10.0 },
        ];
        battle_gfx_draw_triangle(&mut windows, 0, &corners, bounds);
        assert_ne!(windows.window_row(0, 5), Some(&Default::default()));
        let mut windows = BattleWindows::default();
        let beam = [
            FinePoint { x: 4.0, y: 10.0 },
            FinePoint { x: 8.0, y: 10.0 },
            FinePoint { x: 0.0, y: 0.0 },
        ];
        battle_gfx_draw_falling_beam(&mut windows, 1, &beam, bounds);
        let row = windows.window_row(1, 0).copied().unwrap_or_default();
        assert_eq!(row.upper.left, 4.0);
        assert_eq!(row.upper.right, 9.0);
    }
}

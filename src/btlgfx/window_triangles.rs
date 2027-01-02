//! `window_triangles.c`: triangles and falling beams cut out with a window.

use crate::btlgfx::screen::{BattleBounds, BattleWindows, FinePoint};
use crate::btlgfx::window_shapes::{
    corner_of, draw_shape_lines, side_slope, write_window_row,
};

type Corner = [u8; 2];

/// `BattleGfxSlope`: how far a side goes across on each row.
#[must_use]
pub fn battle_gfx_slope(across: f32, down: f32) -> f32 {
    if down == 0.0 { 0.0 } else { across / down }
}

fn swap_corner(corners: &mut [Corner], one: usize, other: usize) {
    corners.swap(one, other);
}

fn order_corners(corners: &mut [Corner], first: usize, second: usize, coordinate: usize) {
    if corners[first][coordinate] >= corners[second][coordinate] {
        swap_corner(corners, first, second);
    }
}

fn sort_down(corners: &mut [Corner; 3]) {
    order_corners(corners, 0, 1, 1);
    order_corners(corners, 1, 2, 1);
    order_corners(corners, 0, 1, 1);
}

#[derive(Clone, Copy, Default)]
struct Edges {
    left: u16,
    right: u16,
}

#[derive(Clone, Copy, Default)]
struct TriangleDraw {
    first_line: u8,
    middle_line: u8,
    last_line: u8,
    first_slope: i16,
    second_slope: i16,
    third_slope: i16,
    edges: Edges,
}

fn side_sign(slope: i16) -> u8 {
    u8::from(slope < 0)
}

fn level_top(corners: &mut [Corner; 3]) -> TriangleDraw {
    order_corners(corners, 0, 1, 0);
    let first = side_slope(corners[0], corners[2]);
    let second = side_slope(corners[1], corners[2]);
    let last = corners[2][1];
    TriangleDraw {
        first_line: corners[0][1],
        middle_line: last,
        last_line: last,
        first_slope: first,
        second_slope: second,
        third_slope: 0,
        edges: Edges {
            left: u16::from(corners[0][0]) << 8,
            right: u16::from(corners[1][0]) << 8,
        },
    }
}

fn from_top_corner(corners: &[Corner; 3]) -> Edges {
    let left = u16::from(corners[0][0]) << 8;
    Edges { left, right: left }
}

fn level_bottom(corners: &[Corner; 3]) -> TriangleDraw {
    let first = side_slope(corners[0], corners[1]);
    let second = side_slope(corners[0], corners[2]);
    let last = corners[2][1];
    TriangleDraw {
        first_line: corners[0][1],
        middle_line: last,
        last_line: last,
        first_slope: first,
        second_slope: second,
        third_slope: 0,
        edges: from_top_corner(corners),
    }
}

fn top_sides(corners: &mut [Corner; 3]) -> u8 {
    let first = side_slope(corners[0], corners[1]);
    let first_sign = side_sign(first);
    let second = side_slope(corners[0], corners[2]);
    if side_sign(second) == first_sign && first as u16 >= second as u16 {
        swap_corner(corners, 1, 2);
        return side_sign(second);
    }
    side_sign(second)
}

fn lower_side(draw: &mut TriangleDraw, upper: Corner, lower: Corner) {
    draw.third_slope = side_slope(upper, lower);
    draw.middle_line = upper[1];
    draw.last_line = lower[1];
}

fn triangle_lines(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
    mut corners: [Corner; 3],
) {
    sort_down(&mut corners);
    let mut at = TriangleDraw::default();
    let mut turn_right = false;
    if corners[0][1] == corners[1][1] {
        at = level_top(&mut corners);
    } else {
        order_corners(&mut corners, 1, 2, 0);
        if corners[1][1] == corners[2][1] {
            at = level_bottom(&corners);
            at.first_line = corners[0][1];
        } else {
            let _ = top_sides(&mut corners);
            let last = corners[2][1];
            let second = corners[1][1];
            turn_right = last < second;
            if !turn_right {
                lower_side(&mut at, corners[1], corners[2]);
            } else {
                lower_side(&mut at, corners[2], corners[1]);
            }
            at.edges = from_top_corner(&corners);
            at.first_line = corners[0][1];
            at.first_slope = side_slope(corners[0], corners[1]);
            at.second_slope = side_slope(corners[0], corners[2]);
        }
    }
    let mut line = i32::from(at.first_line);
    let mut left = at.edges.left;
    let mut right = at.edges.right;
    let count0 = at.middle_line.wrapping_sub(at.first_line);
    draw_shape_lines(
        windows,
        window,
        bounds,
        &mut line,
        &mut left,
        &mut right,
        at.first_slope,
        at.second_slope,
        count0,
    );
    let count1 = at.last_line.wrapping_sub(at.middle_line);
    if turn_right {
        draw_shape_lines(
            windows,
            window,
            bounds,
            &mut line,
            &mut left,
            &mut right,
            at.first_slope,
            at.third_slope,
            count1,
        );
    } else {
        draw_shape_lines(
            windows,
            window,
            bounds,
            &mut line,
            &mut left,
            &mut right,
            at.third_slope,
            at.second_slope,
            count1,
        );
    }
}

/// `BattleGfxDrawTriangle`: cuts a window to a triangle.
pub fn battle_gfx_draw_triangle(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint; 3],
    bounds: BattleBounds,
) {
    draw_triangle_hull(windows, window, corners, bounds);
}

pub(crate) fn draw_triangle_hull(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint],
    bounds: BattleBounds,
) {
    let mut bytes = [[0u8; 2]; 3];
    for (slot, point) in bytes.iter_mut().zip(corners.iter().copied()) {
        *slot = corner_of(point);
    }
    triangle_lines(windows, window, bounds, bytes);
}

fn falling_beam_lines(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
    corners: [Corner; 3],
) {
    let mut corners = corners;
    if corners[0][1] >= corners[1][1] {
        corners[2][1] = corners[1][1];
        corners[2][0] = corners[0][0];
    } else {
        corners[2][1] = corners[0][1];
        corners[2][0] = corners[1][0];
    }
    sort_down(&mut corners);
    let mut at = TriangleDraw::default();
    if corners[0][1] == corners[1][1] {
        at = level_top(&mut corners);
    } else {
        order_corners(&mut corners, 1, 2, 0);
        if corners[1][1] == corners[2][1] {
            at = level_bottom(&corners);
            at.first_line = corners[0][1];
        } else {
            let _ = top_sides(&mut corners);
            lower_side(&mut at, corners[1], corners[2]);
            at.edges = from_top_corner(&corners);
            at.first_line = corners[0][1];
            at.first_slope = side_slope(corners[0], corners[1]);
            at.second_slope = side_slope(corners[0], corners[2]);
        }
    }
    // BattleGfxBeamAbove: all lines above the beam get its top edges.
    let left_dot = at.edges.left >> 8;
    let right_dot = at.edges.right >> 8;
    for line in 0..i32::from(at.first_line) {
        write_window_row(windows, window, bounds, line, left_dot << 8, right_dot << 8);
    }
    let mut line = i32::from(at.first_line);
    let mut left = at.edges.left;
    let mut right = at.edges.right;
    let count0 = at.middle_line.wrapping_sub(at.first_line);
    draw_shape_lines(
        windows,
        window,
        bounds,
        &mut line,
        &mut left,
        &mut right,
        at.first_slope,
        at.second_slope,
        count0,
    );
    let count1 = at.last_line.wrapping_sub(at.middle_line);
    draw_shape_lines(
        windows,
        window,
        bounds,
        &mut line,
        &mut left,
        &mut right,
        at.third_slope,
        at.second_slope,
        count1,
    );
}

/// `BattleGfxDrawFallingBeam`: cuts a window to a beam coming down from the
/// picture's upper edge.
pub fn battle_gfx_draw_falling_beam(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint; 3],
    bounds: BattleBounds,
) {
    let mut bytes = [[0u8; 2]; 3];
    for (slot, point) in bytes.iter_mut().zip(corners.iter().copied()) {
        *slot = corner_of(point);
    }
    falling_beam_lines(windows, window, bounds, bytes);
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

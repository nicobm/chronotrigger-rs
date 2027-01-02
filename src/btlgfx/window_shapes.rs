//! `window_shapes.c`: windows cut to shapes with straight sides.

use crate::btlgfx::screen::{BattleBounds, BattleWindows, FinePoint};
use crate::video::picture::{WindowEdge, WindowRow};

type Corner = [u8; 2];

pub(crate) fn corner_byte(value: f32) -> u8 {
    value.round() as i32 as u8
}

pub(crate) fn corner_of(point: FinePoint) -> Corner {
    [corner_byte(point.x), corner_byte(point.y)]
}

/// `BattleGfxSideSlope` / `BattleGfxSlope`: the sides go across by this
/// many 256ths of a dot for each line down.
pub(crate) fn side_slope(upper: Corner, lower: Corner) -> i16 {
    let lines = lower[1].wrapping_sub(upper[1]);
    let from = upper[0];
    let to = lower[0];
    let way = if to >= from {
        to.wrapping_sub(from)
    } else {
        from.wrapping_sub(to)
    };
    let dividend = u16::from(way) << 8;
    let quotient = if lines == 0 {
        0xFFFFu16
    } else {
        dividend / u16::from(lines)
    };
    if to >= from {
        quotient as i16
    } else {
        quotient.wrapping_neg() as i16
    }
}

fn add_edge(edge: u16, slope: i16, carry: &mut bool) -> u16 {
    let sum = u32::from(edge) + u32::from(slope as u16) + u32::from(*carry);
    *carry = sum > 0xFFFF;
    sum as u16
}

/// Writes one line of the original window table: its left byte and the
/// byte after its right edge.
pub(crate) fn write_window_row(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
    line: i32,
    left: u16,
    right: u16,
) {
    if line < bounds.first_line || line > bounds.last_line {
        return;
    }
    let left_dot = (left >> 8) as u8;
    let right_dot = (right >> 8) as u8;
    let edge = WindowEdge {
        left: f32::from(left_dot),
        right: f32::from(right_dot) + 1.0,
    };
    if let Some(row) = windows.window_row_mut(window, line) {
        *row = WindowRow {
            upper: edge,
            lower: edge,
        };
    }
}

/// `draw_lines` of the shape and triangle drawing: the carry is never
/// cleared from one sum to the next, but is reset for each stretch.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_shape_lines(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
    line: &mut i32,
    left: &mut u16,
    right: &mut u16,
    left_slope: i16,
    right_slope: i16,
    count: u8,
) {
    if count == 0 {
        return;
    }
    let mut carry = false;
    for _ in 0..count {
        *left = add_edge(*left, left_slope, &mut carry);
        *right = add_edge(*right, right_slope, &mut carry);
        write_window_row(windows, window, bounds, *line, *left, *right);
        *line += 1;
    }
}

fn swap_corner(one: &mut Corner, other: &mut Corner) {
    std::mem::swap(one, other);
}

fn sort_corners(corners: &mut [Corner; 4]) {
    for _ in 0..4 {
        for pair in 0..3 {
            if corners[pair][1] >= corners[pair + 1][1] {
                let (left, right) = corners.split_at_mut(pair + 1);
                swap_corner(&mut left[pair], &mut right[0]);
            }
        }
    }
}

/// `BattleGfxFourSlopes`: first, third, top and fourth side slopes.
fn four_slopes(corners: &[Corner; 4]) -> [i16; 4] {
    [
        side_slope(corners[0], corners[2]),
        side_slope(corners[2], corners[3]),
        side_slope(corners[0], corners[1]),
        side_slope(corners[1], corners[3]),
    ]
}

fn fill_shape(
    windows: &mut BattleWindows,
    window: usize,
    bounds: BattleBounds,
    points: &[FinePoint],
) {
    let Some(first) = points.first().copied() else {
        return;
    };
    let mut corners = [[0u8; 2]; 4];
    for (slot, point) in corners.iter_mut().zip(points.iter().copied()) {
        *slot = corner_of(point);
    }
    if points.len() < 4 {
        for slot in corners.iter_mut().skip(points.len()) {
            *slot = corner_of(first);
        }
    }
    sort_corners(&mut corners);
    let mut line;
    let mut left;
    let mut right;
    if corners[0][1] == corners[1][1] {
        if corners[0][0] >= corners[1][0] {
            let (one, two) = corners.split_at_mut(1);
            swap_corner(&mut one[0], &mut two[0]);
        }
        if corners[2][0] >= corners[3][0] {
            let (one, two) = corners.split_at_mut(3);
            swap_corner(&mut one[2], &mut two[0]);
        }
        let slopes = four_slopes(&corners);
        line = i32::from(corners[0][1]);
        let count = corners[3][1].wrapping_sub(corners[1][1]);
        left = u16::from(corners[0][0]) << 8;
        right = u16::from(corners[1][0]) << 8;
        draw_shape_lines(
            windows,
            window,
            bounds,
            &mut line,
            &mut left,
            &mut right,
            slopes[0],
            slopes[3],
            count,
        );
        return;
    }
    let top_line = i32::from(corners[0][1]);
    if corners[2][0] < corners[1][0] {
        let slopes = four_slopes(&corners);
        let count0 = corners[1][1].wrapping_sub(corners[0][1]);
        let count1 = corners[2][1].wrapping_sub(corners[1][1]);
        let count2 = corners[3][1].wrapping_sub(corners[2][1]);
        line = top_line;
        left = u16::from(corners[0][0]) << 8;
        right = left;
        draw_shape_lines(
            windows, window, bounds, &mut line, &mut left, &mut right,
            slopes[0], slopes[2], count0,
        );
        draw_shape_lines(
            windows, window, bounds, &mut line, &mut left, &mut right,
            slopes[0], slopes[3], count1,
        );
        draw_shape_lines(
            windows, window, bounds, &mut line, &mut left, &mut right,
            slopes[1], slopes[3], count2,
        );
        return;
    }
    {
        let (middle, rest) = corners.split_at_mut(2);
        swap_corner(&mut middle[1], &mut rest[0]);
    }
    let slopes = four_slopes(&corners);
    let count0 = corners[2][1].wrapping_sub(corners[0][1]);
    let count1 = corners[1][1].wrapping_sub(corners[2][1]);
    let count2 = corners[3][1].wrapping_sub(corners[1][1]);
    line = top_line;
    left = u16::from(corners[0][0]) << 8;
    right = left;
    draw_shape_lines(
        windows, window, bounds, &mut line, &mut left, &mut right,
        slopes[0], slopes[2], count0,
    );
    draw_shape_lines(
        windows, window, bounds, &mut line, &mut left, &mut right,
        slopes[1], slopes[2], count1,
    );
    draw_shape_lines(
        windows, window, bounds, &mut line, &mut left, &mut right,
        slopes[1], slopes[3], count2,
    );
}

/// `window_hull`: fills a window between some corners, from the highest to
/// the lowest row they reach.
pub fn window_hull(
    windows: &mut BattleWindows,
    window: usize,
    corners: &[FinePoint],
    bounds: BattleBounds,
) {
    match corners.len() {
        3 => crate::btlgfx::window_triangles::draw_triangle_hull(windows, window, corners, bounds),
        _ => fill_shape(windows, window, bounds, corners),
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
    fill_shape(windows, window, bounds, &corners);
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

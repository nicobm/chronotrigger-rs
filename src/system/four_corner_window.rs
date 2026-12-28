//! `native/ct/src/system/four_corner_window.c`: a window with four free
//! corners, a beam or a tilted frame.

use crate::video::lines::{LINES_FIRST, LINES_LAST};
use crate::video::picture::{Picture, WindowEdge, WindowRow};
use crate::video::view::View;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowCorner {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cut {
    left: f32,
    right: f32,
    any: bool,
}

impl Cut {
    fn take(&mut self, column: f32) {
        if self.any {
            self.left = self.left.min(column);
            self.right = self.right.max(column);
        } else {
            self.left = column;
            self.right = column;
            self.any = true;
        }
    }
}

fn side_crosses(from: WindowCorner, to: WindowCorner, edge: f32, cut: &mut Cut) {
    let (upper, lower) = if from.y <= to.y {
        (from, to)
    } else {
        (to, from)
    };
    if edge < upper.y || edge > lower.y {
        return;
    }
    if upper.y == lower.y {
        cut.take(from.x);
        cut.take(to.x);
        return;
    }
    cut.take(upper.x + (lower.x - upper.x) * (edge - upper.y) / (lower.y - upper.y));
}

fn edge_at(corners: &[WindowCorner; 4], height: f32) -> WindowEdge {
    let mut cut = Cut::default();
    for side in 0..4 {
        side_crosses(corners[side], corners[(side + 1) % 4], height, &mut cut);
    }
    if cut.any && cut.right > cut.left {
        WindowEdge {
            left: cut.left,
            right: cut.right + 1.0,
        }
    } else {
        WindowEdge {
            left: 0.0,
            right: 0.0,
        }
    }
}

/// `WindowFourCorners`: draws a window with four corners anywhere.
pub fn window_four_corners(picture: &mut Picture, window: usize, corners: &[WindowCorner; 4]) {
    let mut top = corners[0].y;
    let mut bottom = corners[0].y;
    for corner in corners.iter().skip(1) {
        top = top.min(corner.y);
        bottom = bottom.max(corner.y);
    }
    if top > 0.0 {
        top += 1.0;
    }
    let rows = picture.window_rows(window);
    for row in LINES_FIRST..=LINES_LAST {
        let upper = row as f32;

        let lower = (row + 1) as f32;
        let upper_clamped = upper.max(top);
        let lower_clamped = lower.min(bottom);
        let index = (row - LINES_FIRST) as usize;
        if let Some(slot) = rows.get_mut(index) {
            *slot = if lower_clamped - upper_clamped >= 0.5 {
                WindowRow {
                    upper: edge_at(corners, upper_clamped),
                    lower: edge_at(corners, lower_clamped),
                }
            } else {
                WindowRow::default()
            };
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rim {
    Left,
    Right,
    Top,
    Bottom,
}

fn on_rim(corner: WindowCorner, rim: Rim) -> bool {
    match rim {
        Rim::Left => corner.x <= 0.0,
        Rim::Right => corner.x >= 255.0,
        Rim::Top => corner.y <= 0.0,
        Rim::Bottom => corner.y >= 223.0,
    }
}

fn moved_out(picture: &Picture, view: &View, inner: WindowCorner, mut corner: WindowCorner, rim: Rim) -> WindowCorner {
    let across = corner.x - inner.x;
    let down = corner.y - inner.y;
    match rim {
        Rim::Left | Rim::Right => {
            let to = if rim == Rim::Left {
                (picture.first_column(view) - 1) as f32
            } else {
                (picture.last_column(view) + 1) as f32
            };
            if (rim == Rim::Left && to >= corner.x) || (rim == Rim::Right && to <= corner.x) {
                return corner;
            }
            if (rim == Rim::Left && across < 0.0) || (rim == Rim::Right && across > 0.0) {
                corner.y = inner.y + down * (to - inner.x) / across;
            }
            corner.x = to;
            corner
        }
        Rim::Top | Rim::Bottom => {
            let to = if rim == Rim::Top {
                (picture.first_line(view) - 1) as f32
            } else {
                (picture.last_line(view) + 1) as f32
            };
            if (rim == Rim::Top && to >= corner.y) || (rim == Rim::Bottom && to <= corner.y) {
                return corner;
            }
            if (rim == Rim::Top && down < 0.0) || (rim == Rim::Bottom && down > 0.0) {
                corner.x = inner.x + across * (to - inner.y) / down;
            }
            corner.y = to;
            corner
        }
    }
}

/// `WindowCornersGoOn`: a shape cut off by the screen's edge goes on to the
/// window's edge.
pub fn window_corners_go_on(picture: &Picture, view: &View, corners: &mut [WindowCorner; 4]) {
    for rim in [Rim::Left, Rim::Right, Rim::Top, Rim::Bottom] {
        for side in 0..4 {
            let one = side;
            let other = (side + 1) % 4;
            let before = corners[(side + 3) % 4];
            let after = corners[(side + 2) % 4];
            if on_rim(corners[one], rim)
                && on_rim(corners[other], rim)
                && !(on_rim(before, rim) && on_rim(after, rim))
            {
                corners[one] = moved_out(picture, view, before, corners[one], rim);
                corners[other] = moved_out(picture, view, after, corners[other], rim);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_window_covers_its_columns() {
        let mut picture = Picture::new();
        let corners = [
            WindowCorner { x: 10.0, y: 10.0 },
            WindowCorner { x: 50.0, y: 10.0 },
            WindowCorner { x: 50.0, y: 40.0 },
            WindowCorner { x: 10.0, y: 40.0 },
        ];
        window_four_corners(&mut picture, 0, &corners);
        let row = picture.window_row(0, 20);
        assert!((row.upper.left - 10.0).abs() < 0.01);
        assert!((row.upper.right - 51.0).abs() < 0.01);
        let outside = picture.window_row(0, 60);
        assert!(outside.upper.left >= outside.upper.right);
    }
}

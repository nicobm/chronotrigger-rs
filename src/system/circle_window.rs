//! `native/ct/src/system/circle_window.c`: round windows.

use crate::video::lines::{LINES_FIRST, LINES_LAST};
use crate::video::picture::{Picture, RoundForm, WindowEdge, WindowRound, WindowSpan};
use crate::video::view::View;

const OUTSIDE: i32 = -1;

fn root(value: u32) -> u32 {
    let mut result = 0u32;
    let mut bit = 1u32 << 15;
    while bit != 0 {
        let larger = result | bit;
        if larger.saturating_mul(larger) <= value {
            result = larger;
        }
        bit >>= 1;
    }
    result
}

fn reach_of(radius: u16, away: i32) -> i32 {
    let square = u32::from(radius) * u32::from(radius);
    if away < 0 || away >= i32::from(radius) {
        return OUTSIDE;
    }
    let away_u = away as u32;
    let near_middle = root(4 * square.saturating_sub(4 * away_u * away_u)).div_ceil(2) as i32;
    if away <= near_middle {
        return near_middle;
    }
    root(square.saturating_sub(away_u * away_u + away_u)) as i32
}

fn span_about(x: i16, reach: i32) -> WindowSpan {
    if reach == OUTSIDE {
        return WindowSpan::NOTHING;
    }
    WindowSpan {
        left: (i32::from(x) - reach) as i16,
        right: (i32::from(x) + reach) as i16,
    }
}

/// `WindowRoundSpan`: what a round shape covers of one line, in whole columns.
#[must_use]
pub fn window_round_span(shape: &WindowRound, line: i32) -> WindowSpan {
    let y = i32::from(shape.y);
    let away = if line < y { y - 1 - line } else { line - y };
    let below = line >= y;
    match shape.form {
        RoundForm::FlatBelow => {
            span_about(shape.x, reach_of(shape.radius, if below { 2 * away + 1 } else { away }))
        }
        RoundForm::Flat => span_about(shape.x, reach_of(shape.radius, 2 * away + 1)),
        RoundForm::Long => {
            if below && away < i32::from(shape.length) {
                span_about(
                    shape.x,
                    if shape.radius != 0 {
                        reach_of(shape.radius, 0)
                    } else {
                        0
                    },
                )
            } else {
                span_about(
                    shape.x,
                    reach_of(shape.radius, if below { away - i32::from(shape.length) } else { away }),
                )
            }
        }
        RoundForm::Circle => span_about(shape.x, reach_of(shape.radius, away)),
    }
}

fn half_width(shape: &WindowRound, edge: i32) -> f32 {
    let radius = f32::from(shape.radius);
    let mut away = (edge - i32::from(shape.y)) as f32;
    match shape.form {
        RoundForm::FlatBelow => {
            if away > 0.0 {
                away *= 2.0;
            }
        }
        RoundForm::Flat => away *= 2.0,
        RoundForm::Long => {
            if away >= 0.0 && away <= f32::from(shape.length) {
                return if radius > 0.0 { radius } else { 0.5 };
            }
            if away > 0.0 {
                away -= f32::from(shape.length);
            }
        }
        RoundForm::Circle => {}
    }
    if radius > away.abs() {
        (radius * radius - away * away).sqrt()
    } else {
        0.0
    }
}

/// `WindowRoundDraw`: draws a round shape into a window for all of the
/// picture's lines.
pub fn window_round_draw(picture: &mut Picture, window: usize, shape: &WindowRound) {
    let middle = f32::from(shape.x) + 0.5;
    let origin = LINES_FIRST;
    let edges = picture.window_edges(window);
    for edge in LINES_FIRST..=LINES_LAST + 1 {
        let half = half_width(shape, edge);
        let index = (edge - origin) as usize;
        if let Some(slot) = edges.get_mut(index) {
            *slot = WindowEdge {
                left: middle - half,
                right: middle + half,
            };
        }
    }
}

pub fn window_circle(picture: &mut Picture, window: usize, middle_x: i16, middle_y: i16, radius: u16) {
    let shape = WindowRound {
        form: RoundForm::Circle,
        x: middle_x,
        y: middle_y,
        radius,
        length: 0,
    };
    window_round_draw(picture, window, &shape);
}

fn farthest_corner(
    middle_x: i16,
    middle_y: i16,
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
) -> u32 {
    let across = (i32::from(middle_x) - left).max(right - i32::from(middle_x));
    let down = (i32::from(middle_y) - top).max(bottom - i32::from(middle_y));
    root((across * across + down * down) as u32) + 1
}

/// `WindowRadiusForPicture`: the radius for a circle that grows to `full`, or
/// shrinks from it, to hold the whole picture there.
#[must_use]
pub fn window_radius_for_picture(
    picture: &Picture,
    view: &View,
    middle_x: i16,
    middle_y: i16,
    radius: u16,
    full: u16,
) -> u16 {
    let screen = farthest_corner(middle_x, middle_y, 0, 255, 0, 223);
    let whole = farthest_corner(
        middle_x,
        middle_y,
        picture.first_column(view),
        picture.last_column(view),
        picture.first_line(view),
        picture.last_line(view),
    );
    if u32::from(full) < screen || whole <= u32::from(full) {
        radius
    } else {
        ((u32::from(radius) * whole + u32::from(full) - 1) / u32::from(full)) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_span_has_expected_symmetry() {
        let shape = WindowRound {
            form: RoundForm::Circle,
            x: 128,
            y: 112,
            radius: 32,
            length: 0,
        };
        let span = window_round_span(&shape, 112);
        assert_eq!(span.left + span.right, 256);
        assert!(span.right - span.left > 60);
        let top = window_round_span(&shape, 112 - 31);
        assert!(top.left <= top.right);
        assert!(window_round_span(&shape, 112 - 33).is_empty());
    }

    #[test]
    fn flat_long_forms_behave_as_documented() {
        let shape = WindowRound {
            form: RoundForm::Long,
            x: 100,
            y: 50,
            radius: 10,
            length: 20,
        };
        let middle = window_round_span(&shape, 60);
        assert_eq!(middle.left, 90);
        assert_eq!(middle.right, 110);
        let zero = WindowRound {
            form: RoundForm::Long,
            x: 100,
            y: 50,
            radius: 0,
            length: 20,
        };
        let line = window_round_span(&zero, 60);
        assert_eq!(line.left, 100);
        assert_eq!(line.right, 100);
    }

    #[test]
    fn draw_round_writes_edges_centered() {
        let mut picture = Picture::new();
        window_circle(&mut picture, 0, 128, 112, 16);
        let edge = picture.window_edge_at(0, 112);
        assert!((edge.left - 112.5).abs() < 0.01);
        assert!((edge.right - 144.5).abs() < 0.01);
    }
}

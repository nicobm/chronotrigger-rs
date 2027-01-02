//! `native/ct/src/system/circle_window.c`: round windows.

use crate::video::lines::{LINES_FIRST, LINES_LAST};
use crate::video::picture::{Picture, RoundForm, WindowEdge, WindowRound, WindowSpan};
use crate::video::view::View;

const OUTSIDE: i32 = -1;
const CIRCLE_LINES: usize = 224;
const CLOSED_LINE: [u8; 2] = [1, 0];

fn add16(a: u16, b: u16, carry: &mut bool) -> u16 {
    let total = u32::from(a) + u32::from(b) + u32::from(*carry);
    *carry = total > 0xFFFF;
    total as u16
}

fn sub16(a: u16, b: u16, carry: &mut bool) -> u16 {
    add16(a, !b, carry)
}

fn write_edges(
    table: &mut [[u8; 2]; CIRCLE_LINES],
    line: i32,
    reach: u16,
    center_x: u16,
    carry: &mut bool,
    clean: bool,
) {
    let mut left = add16(reach.wrapping_neg(), center_x, carry);
    if left & 0x8000 != 0 {
        left = 0;
    }
    if clean {
        *carry = false;
    }
    let mut right = add16(reach, center_x, carry);
    *carry = right >= 0xFF;
    if right.wrapping_sub(0xFF) & 0x8000 == 0 {
        right = 0xFF;
    }
    if let Ok(index) = usize::try_from(line)
        && let Some(slot) = table.get_mut(index)
    {
        slot[0] = left as u8;
        slot[1] = right as u8;
    }
}

fn close_lines(table: &mut [[u8; 2]; CIRCLE_LINES], from: usize) {
    for slot in table.iter_mut().skip(from) {
        *slot = CLOSED_LINE;
    }
}

fn close_top(table: &mut [[u8; 2]; CIRCLE_LINES], count: usize) {
    for slot in table.iter_mut().take(count) {
        *slot = CLOSED_LINE;
    }
}

fn squash_half(
    table: &mut [[u8; 2]; CIRCLE_LINES],
    from: i32,
    to: i32,
    step: i32,
    count: u16,
) {
    if count == 0 {
        return;
    }
    let mut from = from;
    let mut to = to;
    let mut strokes = count;
    loop {
        let source = usize::try_from(from)
            .ok()
            .and_then(|index| table.get(index).copied())
            .unwrap_or(CLOSED_LINE);
        if let Ok(dest) = usize::try_from(to)
            && let Some(slot) = table.get_mut(dest)
        {
            *slot = source;
        }
        from += 2 * step;
        to += step;
        strokes = strokes.wrapping_sub(1);
        if strokes == 0 {
            break;
        }
    }
    // `left = radius >> 1; left++` empty lines are written after the copies.
    let mut empty = count.wrapping_add(1);
    while empty != 0 {
        if let Ok(dest) = usize::try_from(to)
            && let Some(slot) = table.get_mut(dest)
        {
            *slot = CLOSED_LINE;
        }
        to += step;
        empty = empty.wrapping_sub(1);
    }
}

/// `SystemCircleWindow`: the original's line table for a circle or a circle
/// pressed flat below its middle. Its carry flows from one edge sum into the
/// next, so an edge can lie a column off.
fn original_circle_table(
    center_x: u16,
    center_y: u16,
    radius: u16,
    shape: u8,
) -> [[u8; 2]; CIRCLE_LINES] {
    let mut table = [[1u8, 0u8]; CIRCLE_LINES];
    let radius = radius & 0xFF;
    let center_x = center_x & 0xFF;
    let center_y = center_y & 0xFF;
    if radius == 0 {
        return table;
    }
    let mut carry = false;
    let mut error = radius.wrapping_shl(1);
    error = sub16(3, error, &mut carry);
    let mut middle_offset = i32::from(center_y) * 2;
    let mut down = radius;
    let mut across = 0u16;
    let mut sub_carry = false;
    loop {
        let relative = center_y
            .wrapping_sub(down)
            .wrapping_sub(1)
            .wrapping_add(u16::from(sub_carry));
        let line = i32::from(relative as i16);
        carry = false;
        write_edges(&mut table, line, across, center_x, &mut carry, false);
        let old_down = down;
        let line2 = middle_offset - 2;
        middle_offset = line2;
        let second_line = line2 / 2;
        write_edges(&mut table, second_line, old_down, center_x, &mut carry, true);
        let mut sum = error;
        if sum & 0x8000 != 0 {
            carry = ((across >> 14) & 1) != 0;
            sum = add16(across.wrapping_shl(2), 6, &mut carry);
        } else {
            down = down.wrapping_sub(1);
            sum = sub16(across, old_down, &mut carry);
            carry = ((sum >> 14) & 1) != 0;
            sum = add16(sum.wrapping_shl(2), 10, &mut carry);
        }
        error = add16(sum, error, &mut carry);
        let old = across;
        across = across.wrapping_add(1);
        sub_carry = down >= old;
        let on = down.wrapping_sub(old) & 0x8000 == 0;
        if !on {
            break;
        }
    }
    let half = shape & 0x7F;
    if half > 1 {
        return table;
    }
    let mut from = i32::from(center_y);
    let mut to = i32::from(center_y);
    let mut count = radius.wrapping_add(1);
    if half == 1 {
        count >>= 1;
        if count == 0 {
            return table;
        }
    }
    loop {
        from -= if half == 1 { 2 } else { 1 };
        let source = usize::try_from(from)
            .ok()
            .and_then(|index| table.get(index).copied())
            .unwrap_or(CLOSED_LINE);
        if let Ok(dest) = usize::try_from(to)
            && let Some(slot) = table.get_mut(dest)
        {
            *slot = source;
        }
        to += 1;
        count = count.wrapping_sub(1);
        if count == 0 {
            break;
        }
    }
    if shape & 0x80 != 0 {
        return table;
    }
    let mut lines = if half == 1 { radius >> 1 } else { radius };
    lines = lines.wrapping_add(center_y);
    if lines < 223 {
        close_lines(&mut table, usize::from(lines));
    }
    let top = center_y.wrapping_sub(radius);
    if top != 1 && (top.wrapping_sub(1) & 0x8000) == 0 {
        close_top(&mut table, usize::from(top).min(CIRCLE_LINES));
    }
    table
}

fn flat_table(center_x: u16, center_y: u16, radius: u16) -> [[u8; 2]; CIRCLE_LINES] {
    let mut table = original_circle_table(center_x, center_y, radius, 0);
    let count = (radius & 0xFF) >> 1;
    if count != 0 {
        let y = i32::from(center_y & 0xFF);
        squash_half(&mut table, y - 2, y - 1, -1, count);
        squash_half(&mut table, y + 1, y, 1, count);
    }
    table
}

fn table_for(shape: &WindowRound) -> Option<[[u8; 2]; CIRCLE_LINES]> {
    let x = shape.x as u16;
    let y = shape.y as u16;
    match shape.form {
        RoundForm::Circle => Some(original_circle_table(x, y, shape.radius, 0)),
        RoundForm::FlatBelow => Some(original_circle_table(x, y, shape.radius, 1)),
        RoundForm::Flat => Some(flat_table(x, y, shape.radius)),
        RoundForm::Long => None,
    }
}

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
    if let Some(table) = table_for(shape) {
        let index = usize::try_from(line).ok();
        let Some([left, right]) = index.and_then(|index| table.get(index).copied()) else {
            return WindowSpan::NOTHING;
        };
        if left == 1 && right == 0 {
            return WindowSpan::NOTHING;
        }
        return WindowSpan {
            left: i16::from(left),
            right: i16::from(right),
        };
    }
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
    let table = table_for(shape);
    let edges = picture.window_edges(window);
    for edge in LINES_FIRST..=LINES_LAST + 1 {
        let value = if let Some(table) = table
            && let Ok(index) = usize::try_from(edge)
            && let Some([left, right]) = table.get(index).copied()
        {
            WindowEdge {
                left: f32::from(left),
                right: f32::from(right) + 1.0,
            }
        } else {
            let half = half_width(shape, edge);
            WindowEdge {
                left: middle - half,
                right: middle + half,
            }
        };
        let index = (edge - origin) as usize;
        if let Some(slot) = edges.get_mut(index) {
            *slot = value;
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
        // The original's round table stores the left and last covered column;
        // the picture edge keeps the boundary one past the last column.
        assert!((edge.left - 112.0).abs() < 0.01);
        assert!((edge.right - 145.0).abs() < 0.01);
    }
}

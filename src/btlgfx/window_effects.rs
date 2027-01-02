//! `window_effects.c`: light shapes that open and close windows.

use crate::btlgfx::numbers::shape_sine;
use crate::btlgfx::screen::{
    BattleBounds, BattleWindows, EffectState, FinePoint, edge_nothing, edge_whole,
};
use crate::btlgfx::ways::Point;
use crate::btlgfx::window_shapes::battle_gfx_draw_shape;
use crate::btlgfx::window_triangles::battle_gfx_slope;
use crate::video::picture::{PICTURE_LEFT, PICTURE_RIGHT, SCREEN_LINES, SCREEN_WIDTH, WindowEdge};

const SHAPES_FOOT: i32 = 212;

fn shapes_end(bounds: BattleBounds) -> i32 {
    if bounds.last_line >= SCREEN_LINES as i32 {
        bounds.last_line + 1
    } else {
        SHAPES_FOOT
    }
}

/// `BattleGfxScreenSwingBeam`: draws a swaying beam that ends on the action's
/// first point.
pub fn battle_gfx_screen_swing_beam(
    windows: &mut BattleWindows,
    state: &EffectState,
    window: usize,
    bounds: BattleBounds,
    action_points: &[Point],
) {
    const SWING: f32 = 40.0;
    const MIDDLE: f32 = 176.0;
    const WIDE: i32 = 32;
    let target = action_points.first().copied().unwrap_or_default();
    let above = bounds.first_line as f32;
    let foot = f32::from(target.x) - WIDE as f32 / 2.0;
    let mut top = MIDDLE + SWING * shape_sine(state.frames);
    if target.y > 0 {
        top += above * battle_gfx_slope(foot - top, f32::from(target.y));
    }
    if let Some(corners) = windows.beam_corners.get_mut(window) {
        *corners = [
            FinePoint { x: top, y: above },
            FinePoint {
                x: top + WIDE as f32,
                y: above,
            },
            FinePoint {
                x: foot,
                y: f32::from(target.y),
            },
            FinePoint {
                x: foot + WIDE as f32,
                y: f32::from(target.y),
            },
        ];
    }
    battle_gfx_draw_shape(windows, window, bounds);
}

/// `BattleGfxScreenCrossBar`: opens one bar of the cross over the action's
/// first point.
pub fn battle_gfx_screen_cross_bar(
    windows: &mut BattleWindows,
    state: &mut EffectState,
    across: bool,
    bounds: BattleBounds,
    action_points: &[Point],
) {
    const UPRIGHT_FULL: u8 = 8;
    const ACROSS_FULL: u8 = 9;
    let target = action_points.first().copied().unwrap_or_default();
    if across {
        let end = i32::from(target.y) + i32::from(state.bar_across);
        windows.window_rows_fill(
            1,
            i32::from(target.y) - i32::from(state.bar_across),
            end.min(shapes_end(bounds)),
            edge_whole(),
            bounds,
        );
        if state.bar_across < ACROSS_FULL {
            state.bar_across += 1;
        }
    } else {
        windows.window_rows_fill(
            0,
            bounds.first_line,
            shapes_end(bounds),
            WindowEdge {
                left: f32::from(target.x - i16::from(state.bar_upright)),
                right: f32::from(target.x + i16::from(state.bar_upright) + 1),
            },
            bounds,
        );
        if state.bar_upright < UPRIGHT_FULL {
            state.bar_upright += 1;
        }
    }
}

/// `BattleGfxScreenKeepPoints`: puts a triangle's corners on the action's
/// first three points.
pub fn battle_gfx_screen_keep_points(
    state: &mut EffectState,
    triangle: usize,
    action_points: &[Point],
) {
    let Some(target) = state.screen_triangles.get_mut(triangle) else {
        return;
    };
    for (corner, point) in target
        .corners
        .iter_mut()
        .zip(action_points.iter().copied())
    {
        *corner = FinePoint {
            x: f32::from(point.x),
            y: f32::from(point.y),
        };
    }
}

/// `BattleGfxScreenNarrowBand`: changes the band's distance from both sides.
pub fn battle_gfx_screen_narrow_band(state: &mut EffectState, by: i8) {
    state.band_side = (i32::from(state.band_side) + i32::from(by)) as u8;
}

/// `BattleGfxScreenMiddleBand`: draws the band across the picture's middle.
pub fn battle_gfx_screen_middle_band(
    windows: &mut BattleWindows,
    state: &mut EffectState,
    by: i8,
    bounds: BattleBounds,
) {
    const MIDDLE: i32 = SHAPES_FOOT / 2;
    const MIDDLE_ACROSS: f32 = SCREEN_WIDTH as f32 / 2.0;
    let half = i32::from(state.band_half_height) + i32::from(by);
    let away = f32::from(state.band_side) / MIDDLE_ACROSS;
    let left = bounds.first_column as f32;
    let right = (bounds.last_column + 1) as f32;
    state.band_half_height = half.clamp(0, MIDDLE) as u8;
    let open = f32::from(state.band_half_height) / MIDDLE as f32;
    let first = (MIDDLE as f32 - open * (MIDDLE - bounds.first_line) as f32).round() as i32;
    let end = (MIDDLE as f32 + open * (shapes_end(bounds) - MIDDLE) as f32).round() as i32;
    windows.window_rows_fill(
        0,
        first,
        end,
        WindowEdge {
            left: left + away * (MIDDLE_ACROSS - left),
            right: right - away * (right - MIDDLE_ACROSS),
        },
        bounds,
    );
}

/// `BattleGfxFillWindows`: closes or opens the two windows.
pub fn battle_gfx_fill_windows(windows: &mut BattleWindows, way: u8, bounds: BattleBounds) {
    let first = bounds.first_line;
    let end = bounds.last_line + 1;
    match way {
        0 => {
            windows.window_rows_fill(0, first, end, edge_nothing(), bounds);
            windows.window_rows_fill(1, first, end, edge_nothing(), bounds);
        }
        1 => windows.window_rows_fill(0, first, end, edge_nothing(), bounds),
        2 => windows.window_rows_fill(1, first, end, edge_nothing(), bounds),
        3 => windows.window_rows_fill(0, first, end, edge_whole(), bounds),
        _ => {}
    }
}


/// `BattleGfxEchoWindow`: gives the second window the shape the first one had
/// a frame ago.
pub fn battle_gfx_echo_window(windows: &mut BattleWindows) {
    let source = windows.before[0].clone();
    if source.len() == windows.rows[1].len() {
        windows.rows[1].clone_from_slice(&source);
    }
}

fn mirror_edge(edge: WindowEdge) -> WindowEdge {
    if edge.left >= edge.right {
        return edge_nothing();
    }
    let full_left = edge.left <= PICTURE_LEFT as f32;
    let full_right = edge.right >= PICTURE_RIGHT as f32;
    if full_left && full_right {
        return edge_whole();
    }
    WindowEdge {
        left: if full_right {
            PICTURE_LEFT as f32
        } else {
            SCREEN_WIDTH as f32 - edge.right
        },
        right: if full_left {
            PICTURE_RIGHT as f32
        } else {
            SCREEN_WIDTH as f32 - edge.left
        },
    }
}

/// `BattleGfxScreenMirrorWindow`: gives the second window the shape the first
/// one had a frame ago, turned left for right from the given half-line down.
pub fn battle_gfx_screen_mirror_window(windows: &mut BattleWindows, operands: &[u8]) {
    let start = usize::from(operands.first().copied().unwrap_or(0)) / 2;
    let source = windows.before[0].clone();
    for (line, row) in source.iter().enumerate() {
        if line < start {
            continue;
        }
        if let Some(slot) = windows.rows[1].get_mut(line) {
            *slot = crate::video::picture::WindowRow {
                upper: mirror_edge(row.upper),
                lower: mirror_edge(row.lower),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> BattleBounds {
        BattleBounds {
            first_line: 0,
            last_line: 223,
            first_column: 0,
            last_column: 255,
        }
    }

    #[test]
    fn swing_beam_and_cross_bar_fill_windows() {
        let bounds = bounds();
        let mut windows = BattleWindows::default();
        let mut state = EffectState::default();
        let action_points = [
            Point { x: 120, y: 140 },
            Point { x: 30, y: 60 },
            Point { x: 40, y: 70 },
        ];
        battle_gfx_screen_swing_beam(&mut windows, &state, 0, bounds, &action_points);
        assert_ne!(windows.window_row(0, 0), Some(&Default::default()));
        windows.window_rows_fill(0, 0, 224, WindowEdge::default(), bounds);
        state.bar_across = 1;
        battle_gfx_screen_cross_bar(&mut windows, &mut state, true, bounds, &action_points);
        assert_eq!(state.bar_across, 2);
        assert_eq!(
            windows.window_row(1, 140),
            Some(&crate::btlgfx::screen::window_straight(edge_whole()))
        );
        state.bar_upright = 1;
        battle_gfx_screen_cross_bar(&mut windows, &mut state, false, bounds, &action_points);
        assert_eq!(state.bar_upright, 2);
        let row = windows.window_row(0, 5).copied().unwrap_or_default();
        assert_eq!(row.upper.left, 119.0);
        assert_eq!(row.upper.right, 122.0);
    }

    #[test]
    fn bands_points_and_window_fill_work() {
        let bounds = bounds();
        let mut windows = BattleWindows::default();
        let mut state = EffectState::default();
        let action_points = [
            Point { x: 1, y: 2 },
            Point { x: 3, y: 4 },
            Point { x: 5, y: 6 },
        ];
        battle_gfx_screen_keep_points(&mut state, 1, &action_points);
        assert_eq!(
            state.screen_triangles[1].corners[2],
            FinePoint { x: 5.0, y: 6.0 }
        );
        battle_gfx_screen_narrow_band(&mut state, -4);
        assert_eq!(state.band_side, 0xFC);
        state.band_side = 64;
        state.band_half_height = 50;
        battle_gfx_screen_middle_band(&mut windows, &mut state, 20, bounds);
        assert_eq!(state.band_half_height, 70);
        assert_ne!(windows.window_row(0, 106), Some(&Default::default()));
        battle_gfx_fill_windows(&mut windows, 3, bounds);
        assert_eq!(windows.window_row(0, 106), Some(&crate::btlgfx::screen::window_straight(edge_whole())));
        battle_gfx_fill_windows(&mut windows, 0, bounds);
        assert_eq!(windows.window_row(0, 106), Some(&crate::btlgfx::screen::window_straight(edge_nothing())));
        assert_eq!(windows.window_row(1, 106), Some(&crate::btlgfx::screen::window_straight(edge_nothing())));
    }
}

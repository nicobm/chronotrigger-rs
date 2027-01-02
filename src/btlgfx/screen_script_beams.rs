//! `screen_script_beams.c`: opcodes of the screen's scripts for beams that
//! go from one point of the action to another, and for lines that turn about
//! the middle of the screen.

use crate::btlgfx::screen::{
    BattleBounds, BattleWindows, FinePoint, ScreenScript,
};
use crate::btlgfx::window_line::battle_gfx_draw_line_window;
use crate::btlgfx::window_shapes::battle_gfx_draw_shape;
use crate::btlgfx::window_triangles::battle_gfx_draw_triangle;
use crate::btlgfx::scripts::{ACTION_POINTS, ScriptState};
use crate::btlgfx::ways::Point;
use crate::video::picture::SCREEN_LINES;

const PAIR: usize = 2;
const SECOND_PAIR: usize = 1;
const PAIRS: usize = ACTION_POINTS / PAIR;
const SHAPES_FOOT: i32 = 212;

/// The state that the beam and turning-line opcodes read and change.
pub struct BeamScriptContext<'a> {
    pub script: &'a mut ScriptState,
    pub windows: &'a mut BattleWindows,
    pub bounds: BattleBounds,
    pub margin: i16,
    pub screen_edge_points: &'a [[u8; 2]],
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn pair_points(script: &ScriptState, pair: usize) -> [Point; PAIR] {
    let start = if pair < PAIRS { pair } else { 0 } * PAIR;
    let mut points = [Point::default(); PAIR];
    for (n, slot) in points.iter_mut().enumerate() {
        if let Some(point) = script.action_show.points.get(start + n) {
            *slot = *point;
        }
    }
    points
}

fn set_pair_points(script: &mut ScriptState, pair: usize, points: [Point; PAIR]) {
    let start = if pair < PAIRS { pair } else { 0 } * PAIR;
    for (n, point) in points.into_iter().enumerate() {
        if let Some(slot) = script.action_show.points.get_mut(start + n) {
            *slot = point;
        }
    }
}

fn within(place: i32, least: i32, most: i32) -> i16 {
    place.clamp(least, most) as i16
}

fn within_or_beyond(place: i32, margin: i16, bounds: BattleBounds) -> i16 {
    const CLOSE: i32 = 40;
    const BEYOND: i32 = 8;
    let left = bounds.first_column;
    let right = bounds.last_column;
    let close = i32::from(margin).min(CLOSE);
    if place < left + close {
        (left - BEYOND) as i16
    } else if place > right - close {
        (right + BEYOND) as i16
    } else {
        place as i16
    }
}

fn keep_pair(script: &mut ScriptState, bounds: BattleBounds, margin: i16, pair: usize) {
    const FROM_EDGE: i32 = 8;
    let lowest_lines = SCREEN_LINES as i32 - SHAPES_FOOT;
    let mut points = pair_points(script, pair);
    for point in &mut points {
        point.x = if margin > 0 {
            within_or_beyond(i32::from(point.x), margin, bounds)
        } else {
            within(
                i32::from(point.x),
                bounds.first_column + FROM_EDGE,
                bounds.last_column + 1 - FROM_EDGE,
            )
        };
        point.y = within(
            i32::from(point.y),
            bounds.first_line + FROM_EDGE,
            bounds.last_line + 1 - lowest_lines,
        );
    }
    set_pair_points(script, pair, points);
}

/// `BattleGfxKeepFirstPairOnScreen`: keeps the first two points of the
/// action in the picture.
pub fn battle_gfx_keep_first_pair_on_screen(
    script: &mut ScriptState,
    bounds: BattleBounds,
    margin: i16,
) {
    keep_pair(script, bounds, margin, 0);
}

fn half_width_across(points: &[Point; PAIR], half_width: i16) -> FinePoint {
    let across = f32::from(points[1].x) - f32::from(points[0].x);
    let down = f32::from(points[1].y) - f32::from(points[0].y);
    let length = (across * across + down * down).sqrt();
    let half = f32::from(half_width);
    if length == 0.0 {
        return FinePoint { x: 0.0, y: half };
    }
    FinePoint {
        x: half * down / length,
        y: -half * across / length,
    }
}

fn beside(point: Point, way: FinePoint, times: f32) -> FinePoint {
    FinePoint {
        x: f32::from(point.x) + times * way.x,
        y: f32::from(point.y) + times * way.y,
    }
}

/// `BattleGfxScreenConeToTarget`: draws a cone with the first window that
/// widens towards the second point of a pair.
pub fn battle_gfx_screen_cone_to_target(
    context: &mut BeamScriptContext<'_>,
    operands: &[u8],
) {
    const HALF_WIDTH: usize = 14;
    let pair = usize::from(operand(operands, 1));
    let points = pair_points(context.script, pair);
    battle_gfx_keep_first_pair_on_screen(context.script, context.bounds, context.margin);
    let width = half_width_across(
        &pair_points(context.script, SECOND_PAIR),
        context.script.script.variables[HALF_WIDTH],
    );
    let corners = [
        beside(points[1], width, 1.0),
        beside(points[1], width, -1.0),
        FinePoint {
            x: f32::from(points[0].x),
            y: f32::from(points[0].y),
        },
    ];
    battle_gfx_draw_triangle(context.windows, 0, &corners, context.bounds);
}

fn battle_gfx_draw_beam(
    context: &mut BeamScriptContext<'_>,
    window: usize,
    points: &[Point; PAIR],
    width: FinePoint,
) {
    for end in 0..PAIR {
        if let Some(corners) = context.windows.beam_corners.get_mut(window) {
            corners[2 * end] = beside(points[end], width, 1.0);
            corners[2 * end + 1] = beside(points[end], width, -1.0);
        }
    }
    battle_gfx_draw_shape(context.windows, window, context.bounds);
}

/// `BattleGfxScreenBeamBetweenPoints`: draws a beam of even width between a
/// pair of points kept in the picture.
pub fn battle_gfx_screen_beam_between_points(
    context: &mut BeamScriptContext<'_>,
    operands: &[u8],
) {
    let pair = usize::from(operand(operands, 1));
    keep_pair(context.script, context.bounds, context.margin, pair);
    let points = pair_points(context.script, pair);
    let width = half_width_across(&points, context.script.script.variables[14]);
    let window = usize::from(operand(operands, 0) & 1);
    battle_gfx_draw_beam(context, window, &points, width);
}

/// `BattleGfxScreenBeamAlongSecondPair`: draws a beam between a pair of
/// points whose width lies across the direction of the second pair.
pub fn battle_gfx_screen_beam_along_second_pair(
    context: &mut BeamScriptContext<'_>,
    operands: &[u8],
) {
    let pair = usize::from(operand(operands, 1));
    battle_gfx_keep_first_pair_on_screen(context.script, context.bounds, context.margin);
    let points = pair_points(context.script, pair);
    let width = half_width_across(
        &pair_points(context.script, SECOND_PAIR),
        context.script.script.variables[14],
    );
    let window = usize::from(operand(operands, 0) & 1);
    battle_gfx_draw_beam(context, window, &points, width);
}

/// `BattleGfxPointDirection`: keeps the first pair of points on the screen
/// and works out the direction between the points of a pair. The beam
/// drawing here works the direction out from the pair itself, so this opcode
/// only needs to keep the first pair in the picture.
pub fn battle_gfx_screen_point_direction(
    context: &mut BeamScriptContext<'_>,
    _operands: &[u8],
) {
    battle_gfx_keep_first_pair_on_screen(
        context.script,
        context.bounds,
        context.margin,
    );
}

/// `BattleGfxScreenTurningLine`: turns a line about the middle of the screen
/// like the hand of a clock, and cuts a window along it, or sets where it
/// stands.
pub fn battle_gfx_screen_turning_line(
    own: &mut ScreenScript,
    operands: &[u8],
    context: &mut BeamScriptContext<'_>,
) {
    const SECOND_LINE: u8 = 0x02;
    const ONLY_SETS: u8 = 0x80;
    let line = if operand(operands, 2) & SECOND_LINE != 0 {
        1
    } else {
        0
    };
    if operand(operands, 2) & ONLY_SETS != 0 {
        if let Some(slot) = own.line_ends.get_mut(line) {
            *slot = operand(operands, 0);
        }
        return;
    }
    let position = own
        .line_ends
        .get(line)
        .copied()
        .unwrap_or(0)
        .wrapping_add(operand(operands, 1));
    if let Some(slot) = own.line_ends.get_mut(line) {
        *slot = position;
    }
    let border = context
        .screen_edge_points
        .get(usize::from(position))
        .copied()
        .unwrap_or([0, 0]);
    context.windows.slanting_line.border = Point {
        x: i16::from(border[0]),
        y: i16::from(border[1]),
    };
    battle_gfx_draw_line_window(context.windows, line, context.bounds);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::ActionShow;

    fn bounds() -> BattleBounds {
        BattleBounds {
            first_column: 0,
            last_column: 255,
            first_line: 0,
            last_line: 223,
        }
    }

    #[test]
    fn pairs_are_kept_and_beams_fill_corners() {
        let mut script = ScriptState {
            action_show: ActionShow {
                points: [
                    Point { x: -10, y: 2 },
                    Point { x: 270, y: 250 },
                    Point { x: 10, y: 50 },
                    Point { x: 50, y: 50 },
                    Point::default(),
                    Point::default(),
                ],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        script.script.variables[14] = 10;
        let mut windows = BattleWindows::default();
        let edges = vec![[0u8; 2]; 256];
        let mut context = BeamScriptContext {
            script: &mut script,
            windows: &mut windows,
            bounds: bounds(),
            margin: 0,
            screen_edge_points: &edges,
        };
        battle_gfx_screen_beam_between_points(&mut context, &[0, 1]);
        assert_eq!(
            context.script.action_show.points[2],
            Point { x: 10, y: 50 }
        );
        assert_eq!(
            context.script.action_show.points[3],
            Point { x: 50, y: 50 }
        );
        let corners = context.windows.beam_corners[0];
        assert!((corners[0].x - 10.0).abs() < 1e-3);
        assert!((corners[0].y - 40.0).abs() < 1e-3);
        assert!((corners[1].y - 60.0).abs() < 1e-3);
        assert!((corners[2].x - 50.0).abs() < 1e-3);
        assert!((corners[3].y - 60.0).abs() < 1e-3);
        context.script.script.variables[14] = 8;
        battle_gfx_screen_cone_to_target(&mut context, &[0, 1]);
        let row = context.windows.window_row(0, 45).copied().unwrap_or_default();
        assert!(row.upper.left < row.upper.right);

        context.script.action_show.points[0] = Point { x: -70, y: -20 };
        context.script.action_show.points[1] = Point { x: 350, y: 260 };
        context.margin = 100;
        context.bounds = BattleBounds {
            first_column: -100,
            last_column: 355,
            first_line: -16,
            last_line: 239,
        };
        battle_gfx_keep_first_pair_on_screen(
            context.script,
            context.bounds,
            context.margin,
        );
        assert_eq!(
            context.script.action_show.points[0],
            Point { x: -108, y: -8 }
        );
        assert_eq!(
            context.script.action_show.points[1],
            Point { x: 363, y: 228 }
        );
    }

    #[test]
    fn turning_line_sets_border_and_cuts_window() {
        let mut script = ScriptState::default();
        let mut windows = BattleWindows::default();
        let mut edges = vec![[0u8; 2]; 256];
        edges[5] = [200, 112];
        let mut context = BeamScriptContext {
            script: &mut script,
            windows: &mut windows,
            bounds: bounds(),
            margin: 0,
            screen_edge_points: &edges,
        };
        let mut own = ScreenScript {
            line_ends: [3, 0],
            ..ScreenScript::default()
        };
        battle_gfx_screen_turning_line(&mut own, &[0, 2, 0], &mut context);
        assert_eq!(own.line_ends[0], 5);
        assert_eq!(
            context.windows.slanting_line.border,
            Point { x: 200, y: 112 }
        );
        // A line straight to the right leaves the upper half as it was.
        assert_eq!(
            context.windows.window_row(0, 111),
            Some(&crate::btlgfx::screen::window_straight(
                crate::btlgfx::screen::edge_nothing()
            ))
        );
        battle_gfx_screen_turning_line(&mut own, &[9, 0, 0x82], &mut context);
        assert_eq!(own.line_ends[1], 9);
    }
}

//! `screen_script_circle.c`: opcodes of the screen's scripts for the two
//! circles that windows are cut to, each with a middle, a radius and a style
//! of its own.

use crate::btlgfx::screen::{BattleBounds, BattleWindows, ScreenCircle};
use crate::btlgfx::screen_script_beams::battle_gfx_keep_first_pair_on_screen;
use crate::btlgfx::scripts::{ACTION_POINTS, ScriptState};
use crate::video::picture::{
    PICTURE_LEFT, PICTURE_RIGHT, SCREEN_LINES, SCREEN_WIDTH, WindowEdge, WindowRow,
};

const SHAPES_FOOT: i16 = 212;

/// For each circle: whether it covers the original's whole screen, and the
/// greatest radius it had meanwhile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CircleOpening {
    pub covers: bool,
    pub most: u8,
}

/// `openings[2]` of `screen_script_circle.c`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CircleDrawState {
    pub openings: [CircleOpening; 2],
}

/// The state that the circle opcodes read and change.
pub struct CircleScriptContext<'a> {
    pub script: &'a mut ScriptState,
    pub circles: &'a mut [ScreenCircle; 2],
    pub windows: &'a mut BattleWindows,
    pub draw: &'a mut CircleDrawState,
    pub bounds: BattleBounds,
    pub margin: i16,
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn circle_index(operands: &[u8]) -> usize {
    usize::from(operand(operands, 0) & 1)
}

fn shapes_end(bounds: BattleBounds) -> i32 {
    if bounds.last_line >= SCREEN_LINES as i32 {
        bounds.last_line + 1
    } else {
        i32::from(SHAPES_FOOT)
    }
}

fn window_dots(first: i32, last: i32) -> WindowEdge {
    WindowEdge {
        left: if first <= 0 {
            PICTURE_LEFT as f32
        } else {
            first as f32
        },
        right: if last >= SCREEN_WIDTH as i32 - 1 {
            PICTURE_RIGHT as f32
        } else {
            (last + 1) as f32
        },
    }
}

/// `BattleGfxScreenRadiusFromVariable`: gives a circle the radius that the
/// animation script counts up in the last shared variable.
pub fn battle_gfx_screen_radius_from_variable(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    const RADIUS: usize = 15;
    let index = circle_index(operands);
    if let Some(circle) = context.circles.get_mut(index) {
        circle.radius = context.script.script.variables[RADIUS] as u8;
    }
}

/// `BattleGfxScreenCircleShrink`: makes a circle smaller, down to nothing.
pub fn battle_gfx_screen_circle_shrink(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    const STEP: usize = 9;
    let index = circle_index(operands);
    if let Some(circle) = context.circles.get_mut(index) {
        let radius = i32::from(circle.radius)
            - i32::from(context.script.script.variables[STEP]);
        circle.radius = if radius < 0 { 0 } else { radius as u8 };
    }
}

/// `BattleGfxScreenCircleGrow`: makes a circle larger, up to its full
/// radius.
pub fn battle_gfx_screen_circle_grow(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    const STEP: usize = 12;
    const FULL: usize = 14;
    let index = circle_index(operands);
    if let Some(circle) = context.circles.get_mut(index) {
        let radius = i32::from(circle.radius)
            + i32::from(context.script.script.variables[STEP]);
        let full = i32::from(context.script.script.variables[FULL]);
        circle.radius = if radius < full {
            radius as u8
        } else {
            full as u8
        };
    }
}

/// `BattleGfxScreenCircleStyle`: chooses how a circle is drawn.
pub fn battle_gfx_screen_circle_style(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    let index = circle_index(operands);
    let style = operand(operands, 0) >> 4;
    if let Some(circle) = context.circles.get_mut(index) {
        circle.style = style;
    }
}

/// `BattleGfxScreenCircleOnTarget`: puts a circle's middle on one of the
/// action's points.
pub fn battle_gfx_screen_circle_on_target(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    const WHICH_POINT: u8 = 0x7F;
    let index = usize::from(operand(operands, 0) >> 7);
    let point = usize::from(operand(operands, 0) & WHICH_POINT);
    battle_gfx_keep_first_pair_on_screen(
        context.script,
        context.bounds,
        context.margin,
    );
    if point < ACTION_POINTS
        && let Some(position) = context.script.action_show.points.get(point).copied()
        && let Some(circle) = context.circles.get_mut(index)
    {
        circle.x = position.x;
        circle.y = position.y;
    }
}

/// `BattleGfxScreenCircleMove`: moves a circle and changes its radius.
pub fn battle_gfx_screen_circle_move(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    let index = circle_index(operands);
    let across = i16::from(operand(operands, 1) as i8);
    let down = i16::from(operand(operands, 2) as i8);
    let radius = operand(operands, 3);
    if let Some(circle) = context.circles.get_mut(index) {
        // The original added the places and the radius in bytes and kept the
        // middle at or above line 211: a circle moved past the top edge came
        // back at line 211.
        circle.x = i16::from((circle.x as u8).wrapping_add(across as u8));
        let moved_y = (circle.y as u8).wrapping_add(down as u8);
        circle.y = i16::from(moved_y.min(0xD3));
        circle.radius = circle.radius.wrapping_add(radius);
    }
}

/// `BattleGfxScreenCircleSet`: sets a circle.
pub fn battle_gfx_screen_circle_set(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    let index = circle_index(operands);
    if let Some(circle) = context.circles.get_mut(index) {
        *circle = ScreenCircle {
            x: i16::from(operand(operands, 1)),
            y: i16::from(operand(operands, 2)),
            radius: operand(operands, 3),
            style: operand(operands, 0) >> 4,
        };
    }
    if let Some(opening) = context.draw.openings.get_mut(index) {
        opening.covers = false;
    }
}

/// The six ways to draw a circle: how many times its radius it reaches to
/// each side, above its middle and below it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CircleForm {
    across: f32,
    up: f32,
    down: f32,
    column: bool,
}

const FORMS: [CircleForm; 6] = [
    CircleForm {
        across: 1.0,
        up: 1.0,
        down: 1.0,
        column: false,
    },
    CircleForm {
        across: 1.0,
        up: 1.0,
        down: 0.5,
        column: false,
    },
    CircleForm {
        across: 1.0,
        up: 1.0,
        down: 0.5,
        column: true,
    },
    CircleForm {
        across: 1.0,
        up: 2.0,
        down: 2.0,
        column: false,
    },
    CircleForm {
        across: 2.0,
        up: 1.0,
        down: 1.0,
        column: false,
    },
    CircleForm {
        across: 2.0,
        up: 2.0,
        down: 2.0,
        column: false,
    },
];

/// A circle as it is drawn: its middle and how far it reaches, in dots.
struct Oval {
    x: f32,
    y: f32,
    across: f32,
    up: f32,
    down: f32,
    column: bool,
}

fn times_to_reach(oval: &Oval, x: f32, y: f32) -> f32 {
    let across = (x - oval.x) / oval.across;
    let mut down = (y - oval.y) / if y < oval.y { oval.up } else { oval.down };
    if oval.column && y < oval.y {
        down = 0.0;
    }
    (across * across + down * down).sqrt()
}

fn times_to_cover(oval: &Oval, left: i32, top: i32, right: i32, end: i32) -> f32 {
    let upper = times_to_reach(oval, left as f32, top as f32)
        .max(times_to_reach(oval, right as f32, top as f32));
    let lower = times_to_reach(oval, left as f32, end as f32)
        .max(times_to_reach(oval, right as f32, end as f32));
    upper.max(lower)
}

fn growth(
    number: usize,
    radius: u8,
    oval: &Oval,
    bounds: BattleBounds,
    draw: &mut CircleDrawState,
) -> f32 {
    const LAST_LINES: i32 = 222;
    let screen = times_to_cover(oval, 0, 0, SCREEN_WIDTH as i32, LAST_LINES);
    let whole = times_to_cover(
        oval,
        bounds.first_column,
        bounds.first_line,
        bounds.last_column + 1,
        bounds.last_line + 1,
    )
    .max(1.0);
    if screen > 1.0 {
        if let Some(opening) = draw.openings.get_mut(number) {
            opening.covers = false;
        }
        return 1.0;
    }
    let Some(opening) = draw.openings.get_mut(number) else {
        return 1.0;
    };
    if !opening.covers || radius >= opening.most {
        opening.covers = true;
        opening.most = radius;
        return whole;
    }
    let leaves_at = f32::from(radius) * screen;
    let most = f32::from(opening.most);
    1.0 + (whole - 1.0) * (f32::from(radius) - leaves_at) / (most - leaves_at)
}

fn edges_at(oval: &Oval, height: f32) -> WindowEdge {
    let mut down = ((height - oval.y).abs() / if height < oval.y { oval.up } else { oval.down })
        .min(1.0);
    if oval.column && height < oval.y {
        down = 0.0;
    }
    let mut half = oval.across * (1.0 - down * down).sqrt();
    if oval.column && height < oval.y {
        half = oval.across;
    }
    WindowEdge {
        left: oval.x - half,
        right: oval.x + half,
    }
}

fn battle_gfx_draw_circle(context: &mut CircleScriptContext<'_>, number: usize) {
    const RADIUS_ROUND: u8 = 128;
    let Some(circle) = context.circles.get(number).copied() else {
        return;
    };
    let radius = circle.radius % RADIUS_ROUND;
    let Some(form) = FORMS.get(usize::from(circle.style)).copied() else {
        return;
    };
    if radius == 0 {
        return;
    }
    let mut oval = Oval {
        x: f32::from(circle.x) + 0.5,
        y: f32::from(circle.y),
        across: form.across * f32::from(radius) + 0.5,
        up: form.up * f32::from(radius),
        down: form.down * f32::from(radius),
        column: form.column,
    };
    let times = growth(number, radius, &oval, context.bounds, context.draw);
    oval.across *= times;
    oval.up *= times;
    oval.down *= times;
    let first = if oval.column {
        context.bounds.first_line
    } else {
        (oval.y - oval.up).round() as i32
    }
    .max(context.bounds.first_line);
    let end = ((oval.y + oval.down).round() as i32).min(context.bounds.last_line + 1);
    for line in first..end {
        if let Some(row) = context.windows.window_row_mut(number, line) {
            *row = WindowRow {
                upper: edges_at(&oval, line as f32),
                lower: edges_at(&oval, (line + 1) as f32),
            };
        }
    }
}

/// `BattleGfxScreenDrawCircle`: draws a circle in its style.
pub fn battle_gfx_screen_draw_circle(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    battle_gfx_draw_circle(context, circle_index(operands));
}

/// `BattleGfxScreenDrawSquare`: draws a square with a circle's middle and
/// radius.
pub fn battle_gfx_screen_draw_square(
    context: &mut CircleScriptContext<'_>,
    operands: &[u8],
) {
    let across_index = circle_index(operands);
    let Some(across) = context.circles.get(across_index).copied() else {
        return;
    };
    let Some(down) = context.circles.first().copied() else {
        return;
    };
    let mut first = i32::from(down.y) - i32::from(down.radius);
    let mut end = i32::from(down.y) + i32::from(down.radius);
    if across.radius == 0 {
        return;
    }
    if first <= 0 {
        first = context.bounds.first_line;
    }
    if end >= i32::from(SHAPES_FOOT) && end < shapes_end(context.bounds) {
        end = shapes_end(context.bounds);
    }
    let edge = window_dots(
        i32::from(across.x) - i32::from(across.radius),
        i32::from(across.x) + i32::from(across.radius),
    );
    context
        .windows
        .window_rows_fill(0, first, end, edge, context.bounds);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::ActionShow;
    use crate::btlgfx::ways::Point;

    fn bounds() -> BattleBounds {
        BattleBounds {
            first_column: 0,
            last_column: 255,
            first_line: 0,
            last_line: 223,
        }
    }

    fn context<'a>(
        script: &'a mut ScriptState,
        circles: &'a mut [ScreenCircle; 2],
        windows: &'a mut BattleWindows,
        draw: &'a mut CircleDrawState,
    ) -> CircleScriptContext<'a> {
        CircleScriptContext {
            script,
            circles,
            windows,
            draw,
            bounds: bounds(),
            margin: 0,
        }
    }

    #[test]
    fn circles_set_move_grow_shrink_and_target() {
        let mut script = ScriptState {
            action_show: ActionShow {
                points: [
                    Point { x: 10, y: 10 },
                    Point { x: 20, y: 20 },
                    Point { x: 70, y: 80 },
                    Point::default(),
                    Point::default(),
                    Point::default(),
                ],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        script.script.variables[15] = 20;
        script.script.variables[14] = 30;
        script.script.variables[12] = 3;
        script.script.variables[9] = 2;
        let mut circles = [ScreenCircle::default(); 2];
        let mut windows = BattleWindows::default();
        let mut draw = CircleDrawState::default();
        let mut context = context(&mut script, &mut circles, &mut windows, &mut draw);
        battle_gfx_screen_radius_from_variable(&mut context, &[0]);
        assert_eq!(context.circles[0].radius, 20);
        battle_gfx_screen_circle_shrink(&mut context, &[0]);
        assert_eq!(context.circles[0].radius, 18);
        battle_gfx_screen_circle_grow(&mut context, &[0]);
        assert_eq!(context.circles[0].radius, 21);
        battle_gfx_screen_circle_style(&mut context, &[0x21]);
        assert_eq!(context.circles[1].style, 2);
        battle_gfx_screen_circle_set(&mut context, &[0x30, 100, 120, 20]);
        assert_eq!(context.circles[0].style, 3);
        assert_eq!((context.circles[0].x, context.circles[0].y), (100, 120));
        assert_eq!(context.circles[0].radius, 20);
        assert!(!context.draw.openings[0].covers);
        battle_gfx_screen_circle_move(&mut context, &[0, 5, 0xFB, 2]);
        assert_eq!(
            (
                context.circles[0].x,
                context.circles[0].y,
                context.circles[0].radius
            ),
            (105, 115, 22)
        );
        battle_gfx_screen_circle_move(&mut context, &[0, 0, 100, 1]);
        assert_eq!(context.circles[0].y, 211);
        context.circles[0].y = 0;
        battle_gfx_screen_circle_move(&mut context, &[0, 0, 0xFF, 0]);
        assert_eq!(context.circles[0].y, 211);
        battle_gfx_screen_circle_on_target(&mut context, &[2]);
        assert_eq!((context.circles[0].x, context.circles[0].y), (70, 80));
    }

    #[test]
    fn circles_and_squares_cut_windows() {
        let mut script = ScriptState::default();
        let mut circles = [ScreenCircle::default(); 2];
        circles[0] = ScreenCircle {
            x: 128,
            y: 112,
            radius: 10,
            style: 0,
        };
        let mut windows = BattleWindows::default();
        let mut draw = CircleDrawState::default();
        let mut context = context(&mut script, &mut circles, &mut windows, &mut draw);
        battle_gfx_screen_draw_circle(&mut context, &[0]);
        let row = context.windows.window_row(0, 112).copied().unwrap_or_default();
        assert!((row.upper.left - 118.0).abs() < 1e-3);
        assert!((row.upper.right - 139.0).abs() < 1e-3);
        assert!(row.lower.left > row.upper.left);

        context.circles[0] = ScreenCircle {
            x: 120,
            y: 100,
            radius: 20,
            style: 0,
        };
        context.circles[1] = ScreenCircle {
            x: 50,
            y: 60,
            radius: 10,
            style: 0,
        };
        battle_gfx_screen_draw_square(&mut context, &[1]);
        let row = context.windows.window_row(0, 80).copied().unwrap_or_default();
        assert_eq!(row.upper.left, 40.0);
        assert_eq!(row.upper.right, 61.0);
        assert_eq!(row.lower.left, 40.0);
        let row = context.windows.window_row(0, 119).copied().unwrap_or_default();
        assert_eq!(row.upper.left, 40.0);
        assert_eq!(row.upper.right, 61.0);
        assert_eq!(
            context.windows.window_row(0, 79),
            Some(&WindowRow::default())
        );
    }
}

//! `screen_script_triangle.c`: opcodes of the screen's scripts for the two
//! triangles that windows are cut to.

use crate::btlgfx::effect_arithmetic::{
    SpacePoint, battle_gfx_effect_sine_times, battle_gfx_half_sine,
    battle_gfx_squeezed_sine, battle_gfx_turn_point,
};
use crate::btlgfx::screen::{
    BattleBounds, BattleWindows, EffectState, FinePoint, ScreenTriangle,
};
use crate::btlgfx::figures::FIRST_ENEMY;
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{QUARTER_TURN, WaysState};
use crate::btlgfx::window_effects::battle_gfx_screen_keep_points;
use crate::btlgfx::window_triangles::{
    battle_gfx_draw_falling_beam, battle_gfx_draw_triangle, battle_gfx_slope,
};
use crate::data::tables::battle_gfx::ModelCorner;
use crate::video::picture::{SCREEN_LINES, SCREEN_WIDTH};

const CORNERS: usize = 3;
const WHOLE: u8 = 255;
const MODEL: u8 = 0x0F;
const MODELS: usize = 7;
const SHAPES_FOOT: i32 = 212;

/// The state that the triangle opcodes read and change.
pub struct TriangleScriptContext<'a> {
    pub script: &'a ScriptState,
    pub effect: &'a mut EffectState,
    pub windows: &'a mut BattleWindows,
    pub ways: &'a WaysState,
    pub bounds: BattleBounds,
    pub battle_sines: &'a [u8],
    pub triangle_models: &'a [[ModelCorner; 4]],
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn triangle_index(operands: &[u8]) -> usize {
    usize::from(operand(operands, 0) & 1)
}

fn shapes_end(bounds: BattleBounds) -> i32 {
    if bounds.last_line >= SCREEN_LINES as i32 {
        bounds.last_line + 1
    } else {
        SHAPES_FOOT
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Border {
    None,
    Left,
    Right,
    Top,
    Foot,
}

fn border_of(corner: FinePoint) -> Border {
    if corner.x == 0.0 {
        Border::Left
    } else if corner.x == (SCREEN_WIDTH - 1) as f32 {
        Border::Right
    } else if corner.y == 0.0 {
        Border::Top
    } else if corner.y == SHAPES_FOOT as f32 {
        Border::Foot
    } else {
        Border::None
    }
}

fn moved_out(
    corner: FinePoint,
    from: FinePoint,
    border: Border,
    bounds: BattleBounds,
) -> FinePoint {
    let x = if border == Border::Left {
        bounds.first_column as f32
    } else {
        bounds.last_column as f32
    };
    let y = if border == Border::Top {
        bounds.first_line as f32
    } else {
        shapes_end(bounds) as f32
    };
    if border == Border::Left || border == Border::Right {
        FinePoint {
            x,
            y: corner.y
                + (x - corner.x) * battle_gfx_slope(corner.y - from.y, corner.x - from.x),
        }
    } else {
        FinePoint {
            x: corner.x
                + (y - corner.y) * battle_gfx_slope(corner.x - from.x, corner.y - from.y),
            y,
        }
    }
}

fn corners_in_picture(
    corners: &[FinePoint; CORNERS],
    drawn: &mut [FinePoint; CORNERS],
    bounds: BattleBounds,
) {
    for n in 0..CORNERS {
        let next = (n + 1) % CORNERS;
        let last = (n + 2) % CORNERS;
        let border = border_of(corners[n]);
        let with_next = border_of(corners[next]) == border;
        let with_last = border_of(corners[last]) == border;
        drawn[n] = if border == Border::None || (with_next && with_last) {
            corners[n]
        } else if with_next || with_last {
            moved_out(
                corners[n],
                corners[if with_next { last } else { next }],
                border,
                bounds,
            )
        } else {
            moved_out(corners[n], corners[n], border, bounds)
        };
    }
}

/// `BattleGfxScreenDrawTriangle`: draws a triangle with its corners as they
/// are.
pub fn battle_gfx_screen_draw_triangle(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get(number).copied() else {
        return;
    };
    let mut drawn = [FinePoint::default(); CORNERS];
    corners_in_picture(&triangle.corners, &mut drawn, context.bounds);
    battle_gfx_draw_triangle(context.windows, number, &drawn, context.bounds);
}

fn draw_scaled(context: &mut TriangleScriptContext<'_>, number: usize) {
    let Some(triangle) = context.effect.screen_triangles.get(number).copied() else {
        return;
    };
    let scale = f32::from(triangle.scale) / f32::from(WHOLE);
    let mut drawn = [FinePoint::default(); CORNERS];
    corners_in_picture(&triangle.corners, &mut drawn, context.bounds);
    for corner in &mut drawn {
        corner.x = f32::from(triangle.x) + (corner.x - f32::from(triangle.x)) * scale;
        corner.y = f32::from(triangle.y) + (corner.y - f32::from(triangle.y)) * scale;
    }
    battle_gfx_draw_triangle(context.windows, number, &drawn, context.bounds);
}

/// `BattleGfxScreenDrawScaledTriangle`: draws a triangle with its scale.
pub fn battle_gfx_screen_draw_scaled_triangle(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    draw_scaled(context, triangle_index(operands));
}

/// `BattleGfxScreenDrawBeamTriangle`: draws a beam that comes down from above
/// between the first two corners of a triangle.
pub fn battle_gfx_screen_draw_beam_triangle(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get(number).copied() else {
        return;
    };
    battle_gfx_draw_falling_beam(context.windows, number, &triangle.corners, context.bounds);
}

/// `BattleGfxScreenTriangleOnTargets`: puts a triangle's corners on the first
/// three points of the action.
pub fn battle_gfx_screen_triangle_on_targets(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let action_points = context.script.action_show.points;
    battle_gfx_screen_keep_points(context.effect, number, &action_points);
}

/// `BattleGfxScreenTriangleToEnemyHeight`: moves a triangle's middle up or
/// down to the height of the first enemy.
pub fn battle_gfx_screen_triangle_to_enemy_height(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    const USUAL_HEIGHT: i32 = 0x6F;
    let number = triangle_index(operands);
    let enemy_y = context
        .ways
        .figure_mover(FIRST_ENEMY)
        .map_or(0, |mover| i32::from(mover.y) & 0xFF);
    let difference = ((USUAL_HEIGHT - enemy_y) & 0xFF) as u8;
    if let Some(triangle) = context.effect.screen_triangles.get_mut(number) {
        triangle.y = i16::from((triangle.y as u8).wrapping_sub(difference));
    }
}

/// `BattleGfxScreenTriangleOnParty`: puts a triangle's corners on the three
/// members of the party.
pub fn battle_gfx_screen_triangle_on_party(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    for (member, corner) in triangle.corners.iter_mut().enumerate().take(CORNERS) {
        if let Some(mover) = context.ways.figure_mover(member) {
            *corner = FinePoint {
                x: f32::from(mover.x),
                y: f32::from(mover.y),
            };
        }
    }
}

fn halfway(from: u8, to: u8) -> u8 {
    let half = if from >= to {
        (from - to) >> 1
    } else {
        ((to - from) >> 1).wrapping_neg()
    };
    to.wrapping_add(half)
}

fn keep_apart(first: &mut u8, second: u8) {
    let gap = first.wrapping_sub(second);
    if !(0x04..0xFC).contains(&gap) {
        *first = first.wrapping_add(4);
    }
}

fn order_ends(left: &mut [u8; 2], right: &mut [u8; 2]) {
    if left[0] >= right[0] {
        std::mem::swap(left, right);
    }
}

fn line_slope(left: [u8; 2], right: [u8; 2]) -> i16 {
    let across = right[0].wrapping_sub(left[0]);
    let end = right[1];
    let start = left[1];
    let dividend = if end >= start {
        u16::from(end - start) << 8
    } else {
        u16::from(start - end) << 8
    };
    let quotient = if across == 0 {
        0xFFFFu16
    } else {
        dividend / u16::from(across)
    };
    if end >= start {
        quotient as i16
    } else {
        quotient.wrapping_neg() as i16
    }
}

fn height_at_edge(left: [u8; 2], slope: i16) -> u16 {
    let across = left[0];
    let magnitude = slope.unsigned_abs();
    let product = u32::from(across) * u32::from(magnitude);
    let mut high = ((product >> 8) & 0xFFFF) as u16;
    if slope < 0 {
        high = high.wrapping_neg();
    }
    u16::from(left[1]).wrapping_sub(high)
}

fn scale_division(numerator: &mut u16, divisor: &mut u16) -> bool {
    let mut number = *numerator;
    let mut up = 0u32;
    while up < 8 && number & 0x8000 == 0 {
        number = number.wrapping_shl(1);
        up += 1;
    }
    if up == 0 {
        *divisor >>= 8;
        return true;
    }
    *numerator = numerator.wrapping_shl(up);
    if up == 8 {
        return false;
    }
    let original = *divisor;
    *divisor = original >> (8 - up);
    (original >> (7 - up)) & 1 != 0
}

fn divide_words(mut dividend: u16, divisor: u16, mut carry: bool) -> u16 {
    if dividend == 0 || divisor == 0 {
        return 0;
    }
    let mut remainder = 0u16;
    let mut quotient = 0u16;
    for _ in 0..16 {
        let sum = (u32::from(dividend) << 1) | u32::from(carry);
        dividend = sum as u16;
        carry = sum > 0xFFFF;
        let sum = (u32::from(remainder) << 1) | u32::from(carry);
        remainder = sum as u16;
        let subtracted = u32::from(remainder) + u32::from(!divisor) + 1;
        remainder = subtracted as u16;
        carry = subtracted > 0xFFFF;
        if !carry {
            remainder = remainder.wrapping_add(divisor);
        }
        let sum = (u32::from(quotient) << 1) | u32::from(carry);
        quotient = sum as u16;
        carry = sum > 0xFFFF;
    }
    quotient
}

fn corner_byte(value: f32) -> u8 {
    value.round() as i32 as u8
}

/// `BattleGfxTriangleMiddle`: works out the middle of a triangle from its
/// corners, and sets its scale back to the whole.
///
/// The original found it as the crossing of two medians in fixed-point
/// arithmetic, moving side midpoints apart by four dots when they lay too
/// close; the middle could therefore be up to four dots beside the true one.
pub fn battle_gfx_triangle_middle(triangle: &mut ScreenTriangle) {
    let corners = triangle.corners;
    triangle.scale = WHOLE;
    let c0 = [corner_byte(corners[0].x), corner_byte(corners[0].y)];
    let c1 = [corner_byte(corners[1].x), corner_byte(corners[1].y)];
    let c2 = [corner_byte(corners[2].x), corner_byte(corners[2].y)];
    let mut mid01 = [halfway(c0[0], c1[0]), halfway(c0[1], c1[1])];
    let mut end_0 = c2;
    let mut mid02 = [halfway(c0[0], c2[0]), halfway(c0[1], c2[1])];
    let mut end_1 = c1;
    keep_apart(&mut mid01[0], mid02[0]);
    keep_apart(&mut mid01[1], mid02[1]);
    order_ends(&mut mid01, &mut end_0);
    order_ends(&mut mid02, &mut end_1);
    let slope0 = line_slope(mid01, end_0);
    let slope1 = line_slope(mid02, end_1);
    let height0 = height_at_edge(mid01, slope0);
    let height1 = height_at_edge(mid02, slope1);
    let rise = height1.wrapping_sub(height0);
    let mut negative = rise & 0x8000 != 0;
    let mut numerator = if negative { rise.wrapping_neg() } else { rise };
    let mut run = (slope0 as u16).wrapping_sub(slope1 as u16);
    if run & 0x8000 != 0 {
        run = run.wrapping_neg();
        negative = !negative;
    }
    let mut divisor = run;
    let carry = scale_division(&mut numerator, &mut divisor);
    let mut quotient = divide_words(numerator, divisor, carry);
    if negative {
        quotient = quotient.wrapping_neg();
    }
    let across = (quotient & 0xFF) as u8;
    triangle.x = i16::from(across);
    let product = u32::from(across) * u32::from(slope0 as u16);
    let down = ((product >> 8) & 0xFFFF) as u16;
    let sum = down.wrapping_add(height0);
    triangle.y = i16::from((sum & 0xFF) as u8);
}

/// `BattleGfxScreenTriangleMiddle`: sets a triangle's middle from its corners.
pub fn battle_gfx_screen_triangle_middle(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    if let Some(triangle) = context.effect.screen_triangles.get_mut(number) {
        battle_gfx_triangle_middle(triangle);
    }
}

/// `BattleGfxScreenTriangleSet`: sets a triangle with three equal sides.
pub fn battle_gfx_screen_triangle_set(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    const ANGLES: [u8; CORNERS] = [0xC0, 0x15, 0x6A];
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    triangle.x = i16::from(operand(operands, 1));
    triangle.y = i16::from(operand(operands, 2));
    for corner in 0..CORNERS {
        triangle.distances[corner] = operand(operands, 3);
        triangle.angles[corner] = ANGLES[corner];
    }
    triangle.squeeze_x = QUARTER_TURN;
    triangle.squeeze_y = QUARTER_TURN;
}

/// `BattleGfxScreenTriangleCorners`: sets the shape of a triangle.
pub fn battle_gfx_screen_triangle_corners(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    for corner in 0..CORNERS {
        triangle.angles[corner] = operand(operands, 1 + corner);
        triangle.distances[corner] = operand(operands, 1 + CORNERS + corner);
    }
}

/// `BattleGfxScreenSolidSet`: sets the three angles by which a triangle is
/// turned in space.
pub fn battle_gfx_screen_solid_set(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    for (axis, turn) in triangle.turns.iter_mut().enumerate().take(CORNERS) {
        *turn = operand(operands, 1 + axis);
    }
    triangle.depth = 0;
    triangle.scale = WHOLE;
}

/// `BattleGfxScreenTriangleScale`: changes a triangle's scale.
pub fn battle_gfx_screen_triangle_scale(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    if let Some(triangle) = context.effect.screen_triangles.get_mut(number) {
        triangle.scale = triangle.scale.wrapping_add(operand(operands, 1));
    }
}

/// `BattleGfxScreenSaveTriangles`: puts both triangles away in one of eight
/// places.
pub fn battle_gfx_screen_save_triangles(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let slot = usize::from(operand(operands, 0)) % context.effect.saved_triangles.len();
    if let Some(saved) = context.effect.saved_triangles.get_mut(slot) {
        *saved = context.effect.screen_triangles;
    }
}

/// `BattleGfxScreenLoadTriangles`: brings both triangles back from one of
/// eight places.
pub fn battle_gfx_screen_load_triangles(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let slot = usize::from(operand(operands, 0)) % context.effect.saved_triangles.len();
    if let Some(saved) = context.effect.saved_triangles.get(slot).copied() {
        context.effect.screen_triangles = saved;
    }
}

fn battle_gfx_flat_triangle(triangle: &mut ScreenTriangle) {
    for corner in 0..CORNERS {
        let angle = triangle.angles[corner];
        let distance = f32::from(triangle.distances[corner]);
        triangle.corners[corner] = FinePoint {
            x: f32::from(triangle.x)
                + battle_gfx_squeezed_sine(angle, distance, triangle.squeeze_x),
            y: f32::from(triangle.y)
                + battle_gfx_squeezed_sine(
                    angle.wrapping_add(QUARTER_TURN),
                    distance,
                    triangle.squeeze_y,
                ),
        };
    }
}

/// `BattleGfxScreenTriangleMove`: moves, grows, squeezes and turns a triangle
/// in the plane.
pub fn battle_gfx_screen_triangle_move(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    triangle.x = triangle.x.wrapping_add(i16::from(operand(operands, 1) as i8));
    triangle.y = triangle.y.wrapping_add(i16::from(operand(operands, 2) as i8));
    for corner in 0..CORNERS {
        triangle.distances[corner] = triangle.distances[corner].wrapping_add(operand(operands, 3));
        triangle.angles[corner] = triangle.angles[corner].wrapping_add(operand(operands, 6));
    }
    triangle.squeeze_x = triangle.squeeze_x.wrapping_add(operand(operands, 4));
    triangle.squeeze_y = triangle.squeeze_y.wrapping_add(operand(operands, 5));
    battle_gfx_flat_triangle(triangle);
}

/// `BattleGfxScreenTriangleGrow`: lets the three corners move outwards up to
/// a limit.
pub fn battle_gfx_screen_triangle_grow(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let limit = operand(operands, 1);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    for (corner, slot) in triangle.distances.iter_mut().enumerate().take(CORNERS) {
        let distance = slot.wrapping_add(operand(operands, 2 + corner));
        if distance < limit {
            *slot = distance;
        }
    }
}

fn corner_from_point(triangle: &mut ScreenTriangle, corner: usize, point: SpacePoint) {
    let turned = battle_gfx_turn_point(point, triangle.turns);
    triangle.corners[corner] = FinePoint {
        x: f32::from(triangle.x) + turned.x,
        y: f32::from(triangle.y) + turned.y,
    };
}

fn battle_gfx_turn_triangle(triangle: &mut ScreenTriangle) {
    for corner in 0..CORNERS {
        let angle = triangle.angles[corner];
        let distance = f32::from(triangle.distances[corner]);
        let point = SpacePoint {
            x: battle_gfx_half_sine(angle, distance),
            y: battle_gfx_half_sine(angle.wrapping_add(QUARTER_TURN), distance),
            depth: f32::from(triangle.depth as i8),
        };
        corner_from_point(triangle, corner, point);
    }
}

/// `BattleGfxScreenTriangleMoveSolid`: moves, grows and turns a triangle in
/// space.
pub fn battle_gfx_screen_triangle_move_solid(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    triangle.x = triangle.x.wrapping_add(i16::from(operand(operands, 1) as i8));
    triangle.y = triangle.y.wrapping_add(i16::from(operand(operands, 2) as i8));
    triangle.depth = triangle.depth.wrapping_add(operand(operands, 3));
    for n in 0..CORNERS {
        triangle.distances[n] = triangle.distances[n].wrapping_add(operand(operands, 4));
        triangle.turns[n] = triangle.turns[n].wrapping_add(operand(operands, 5 + n));
    }
    triangle.scale = triangle.scale.wrapping_add(operand(operands, 8));
    battle_gfx_turn_triangle(triangle);
}

/// `BattleGfxScreenTriangleRock`: lets a triangle rock in space about all
/// three axes.
pub fn battle_gfx_screen_triangle_rock(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    const HEIGHTS: [u8; CORNERS] = [32, 32, 36];
    let number = triangle_index(operands);
    let sines = context.battle_sines;
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    for axis in 0..CORNERS {
        triangle.angles[axis] = triangle.angles[axis].wrapping_add(operand(operands, 1 + axis));
        triangle.turns[axis] = operand(operands, 4 + axis).wrapping_add(
            battle_gfx_effect_sine_times(sines, triangle.angles[axis], HEIGHTS[axis]) as u8,
        );
    }
}

/// `BattleGfxScreenSolidTurn`: turns a triangle in space and moves it nearer
/// or farther.
pub fn battle_gfx_screen_solid_turn(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let Some(triangle) = context.effect.screen_triangles.get_mut(number) else {
        return;
    };
    for (axis, turn) in triangle.turns.iter_mut().enumerate().take(CORNERS) {
        *turn = turn.wrapping_add(operand(operands, 1 + axis));
    }
    triangle.depth = triangle.depth.wrapping_add(operand(operands, 4));
}

fn battle_gfx_draw_solid(
    context: &mut TriangleScriptContext<'_>,
    number: usize,
    model: usize,
    depth: i32,
) {
    if model >= MODELS {
        return;
    }
    if let Some(triangle) = context.effect.screen_triangles.get_mut(number) {
        for corner in 0..CORNERS {
            let from = context
                .triangle_models
                .get(model)
                .and_then(|line| line.get(corner))
                .copied()
                .unwrap_or_default();
            corner_from_point(
                triangle,
                corner,
                SpacePoint {
                    x: f32::from(from.across),
                    y: f32::from(from.down),
                    depth: (i32::from(from.depth) + depth) as f32,
                },
            );
        }
    }
    draw_scaled(context, number);
}

/// `BattleGfxScreenSolidModel`: draws a triangle as one of the models in
/// space.
pub fn battle_gfx_screen_solid_model(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    let depth = i32::from(
        context
            .effect
            .screen_triangles
            .get(number)
            .map_or(0, |triangle| triangle.depth)
            as i8,
    );
    let model = usize::from(operand(operands, 0) & MODEL);
    battle_gfx_draw_solid(context, number, model, depth);
}

/// `BattleGfxScreenSolidThirdModel`: draws a triangle as the third model in
/// space.
pub fn battle_gfx_screen_solid_third_model(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    const THIRD_MODEL: usize = 2;
    let number = triangle_index(operands);
    let depth = i32::from(
        context
            .effect
            .screen_triangles
            .get(number)
            .map_or(0, |triangle| triangle.depth)
            as i8,
    );
    battle_gfx_draw_solid(context, number, THIRD_MODEL, depth);
}

/// `BattleGfxScreenSolidSpin`: draws a triangle as a model in space that
/// spins by itself.
pub fn battle_gfx_screen_solid_spin(
    context: &mut TriangleScriptContext<'_>,
    operands: &[u8],
) {
    let number = triangle_index(operands);
    if let Some(triangle) = context.effect.screen_triangles.get_mut(number) {
        triangle.turns[0] = triangle.turns[0].wrapping_add(2);
        triangle.turns[1] = triangle.turns[1].wrapping_add(1);
        triangle.turns[2] = triangle.turns[2].wrapping_add(1);
    }
    let model = usize::from(operand(operands, 0) & MODEL);
    battle_gfx_draw_solid(context, number, model, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::ActionShow;
    use crate::btlgfx::ways::{Mover, Point};

    #[test]
    fn triangle_set_corners_moves_and_saves_work() {
        let script = ScriptState {
            action_show: ActionShow {
                points: [
                    Point { x: 10, y: 20 },
                    Point { x: 30, y: 20 },
                    Point { x: 20, y: 40 },
                    Point::default(),
                    Point::default(),
                    Point::default(),
                ],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        let mut effect = EffectState::default();
        let mut windows = BattleWindows::default();
        let mut ways = WaysState::default();
        for (member, mover) in ways.movers.iter_mut().enumerate().take(3) {
            *mover = Mover {
                x: 10 + member as i16 * 10,
                y: 20 + member as i16 * 5,
                ..Mover::default()
            };
        }
        let sines = vec![0u8; 256];
        let mut models = vec![[ModelCorner::default(); 4]; MODELS];
        models[2][0] = ModelCorner {
            across: 10,
            down: 20,
            depth: 5,
            end: 0,
        };
        let bounds = BattleBounds {
            first_column: 0,
            last_column: 255,
            first_line: 0,
            last_line: 223,
        };
        let mut context = TriangleScriptContext {
            script: &script,
            effect: &mut effect,
            windows: &mut windows,
            ways: &ways,
            bounds,
            battle_sines: &sines,
            triangle_models: &models,
        };
        battle_gfx_screen_triangle_set(&mut context, &[0, 100, 90, 40]);
        let triangle = context.effect.screen_triangles[0];
        assert_eq!((triangle.x, triangle.y), (100, 90));
        assert_eq!(triangle.distances, [40; 3]);
        assert_eq!(triangle.angles, [0xC0, 0x15, 0x6A]);
        assert_eq!((triangle.squeeze_x, triangle.squeeze_y), (64, 64));
        battle_gfx_screen_triangle_move(&mut context, &[0, 5, 0xFB, 2, 1, 1, 1]);
        assert_eq!(context.effect.screen_triangles[0].x, 105);
        assert_eq!(context.effect.screen_triangles[0].y, 85);
        assert_eq!(context.effect.screen_triangles[0].distances, [42; 3]);
        battle_gfx_screen_triangle_corners(&mut context, &[0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(context.effect.screen_triangles[0].angles, [1, 2, 3]);
        assert_eq!(context.effect.screen_triangles[0].distances, [4, 5, 6]);
        battle_gfx_screen_triangle_on_party(&mut context, &[0]);
        assert_eq!(
            context.effect.screen_triangles[0].corners[1],
            FinePoint { x: 20.0, y: 25.0 }
        );
        battle_gfx_screen_triangle_on_targets(&mut context, &[0]);
        assert_eq!(
            context.effect.screen_triangles[0].corners[2],
            FinePoint { x: 20.0, y: 40.0 }
        );
        battle_gfx_screen_triangle_middle(&mut context, &[0]);
        assert_eq!(
            (
                context.effect.screen_triangles[0].x,
                context.effect.screen_triangles[0].y
            ),
            (255, 40)
        );
        battle_gfx_screen_solid_set(&mut context, &[0, 1, 2, 3]);
        assert_eq!(context.effect.screen_triangles[0].turns, [1, 2, 3]);
        assert_eq!(context.effect.screen_triangles[0].depth, 0);
        assert_eq!(context.effect.screen_triangles[0].scale, 255);
        battle_gfx_screen_triangle_scale(&mut context, &[0, 5]);
        assert_eq!(context.effect.screen_triangles[0].scale, 4);
        battle_gfx_screen_save_triangles(&mut context, &[3]);
        context.effect.screen_triangles[0].x = 999;
        battle_gfx_screen_load_triangles(&mut context, &[3]);
        assert_eq!(context.effect.screen_triangles[0].x, 255);
    }

    #[test]
    fn triangle_drawing_and_space_ops_use_windows_and_models() {
        let script = ScriptState::default();
        let mut effect = EffectState::default();
        effect.screen_triangles[0].corners = [
            FinePoint { x: 0.0, y: 1.0 },
            FinePoint { x: 0.0, y: 159.0 },
            FinePoint { x: 192.0, y: 80.0 },
        ];
        let mut windows = BattleWindows::default();
        let ways = WaysState::default();
        let sines = vec![0u8; 256];
        let mut models = vec![[ModelCorner::default(); 4]; MODELS];
        models[2][0] = ModelCorner {
            across: 10,
            down: 20,
            depth: 5,
            end: 0,
        };
        let bounds = BattleBounds {
            first_column: 0,
            last_column: 255,
            first_line: 0,
            last_line: 223,
        };
        let mut context = TriangleScriptContext {
            script: &script,
            effect: &mut effect,
            windows: &mut windows,
            ways: &ways,
            bounds,
            battle_sines: &sines,
            triangle_models: &models,
        };
        battle_gfx_screen_draw_triangle(&mut context, &[0]);
        assert_ne!(
            context.windows.window_row(0, 80),
            Some(&Default::default())
        );
        battle_gfx_screen_draw_scaled_triangle(&mut context, &[0]);
        battle_gfx_screen_triangle_move_solid(&mut context, &[0, 1, 1, 2, 4, 5, 6, 7, 8]);
        assert_eq!(context.effect.screen_triangles[0].depth, 2);
        assert_eq!(context.effect.screen_triangles[0].turns, [5, 6, 7]);
        assert_eq!(context.effect.screen_triangles[0].scale, 8);
        battle_gfx_screen_triangle_rock(&mut context, &[0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(context.effect.screen_triangles[0].turns, [4, 5, 6]);
        battle_gfx_screen_solid_turn(&mut context, &[0, 1, 2, 3, 4]);
        assert_eq!(context.effect.screen_triangles[0].depth, 6);
        battle_gfx_screen_triangle_grow(&mut context, &[0, 20, 2, 2, 2]);
        battle_gfx_screen_solid_model(&mut context, &[2]);
        assert_eq!(context.effect.screen_triangles[0].scale, 8);
        battle_gfx_screen_solid_third_model(&mut context, &[0]);
        battle_gfx_screen_solid_spin(&mut context, &[2]);
        assert_eq!(context.effect.screen_triangles[0].turns, [7, 8, 10]);
    }
}

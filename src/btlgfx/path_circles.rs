//! `path_circles.c`: movers that go round a point, walk on in one
//! direction, and figures that shake.

use crate::btlgfx::figures::{
    FIGHTERS, FIRST_ENEMY, FigureMotionState, ORDER_BEHIND, ORDER_BEFORE, SEVENTH_ENEMY,
};
use crate::btlgfx::numbers::battle_gfx_sine_times;
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::ways::{
    HALF_TURN, Mover, Point, QUARTER_TURN, WaysData, WaysState, mover_place,
};
use crate::video::picture::{SCREEN_LINES, SCREEN_WIDTH};

const MARGIN: i32 = 16;

fn way_round(angle: u8, width: i32, height: i32, data: &WaysData<'_>) -> Point {
    Point {
        x: battle_gfx_sine_times(
            angle.wrapping_add(QUARTER_TURN),
            width,
            data.fine_sine_table,
        ),
        y: battle_gfx_sine_times(angle, height, data.fine_sine_table),
    }
}

fn is_at_edge(place: Point, left: i32, right: i32, top: i32, bottom: i32) -> bool {
    let x = i32::from(place.x);
    let y = i32::from(place.y);
    x < left + MARGIN || x > right - MARGIN || y < top + MARGIN || y > bottom
}

fn walk_on(mover: &mut Mover, bounds: BattleBounds, data: &WaysData<'_>) {
    if mover.over {
        return;
    }
    let place = mover_place(mover);
    let is_out = is_at_edge(
        place,
        0,
        SCREEN_WIDTH as i32 - 1,
        0,
        SCREEN_LINES as i32 - 1,
    );
    if is_at_edge(
        place,
        bounds.first_column,
        bounds.last_column,
        bounds.first_line,
        bounds.last_line,
    ) || (is_out && mover.walked == 0)
        || (!is_out && {
            mover.steps_left = mover.steps_left.wrapping_sub(1);
            mover.steps_left == 0
        })
    {
        mover.over = true;
        return;
    }
    // The original let the distance walked wrap at 256 and added it to the
    // starting place in a byte, so a longer walk went round.
    mover.walked = mover.walked.wrapping_add(mover.speed);
    mover.heading = mover.walk_heading;
    let way = way_round(
        mover.walk_heading,
        i32::from(mover.walked),
        i32::from(mover.walked),
        data,
    );
    mover.x = ((i32::from(mover.from.x) + i32::from(way.x)) as u8) as i16;
    mover.y = ((i32::from(mover.from.y) + i32::from(way.y)) as u8) as i16;
}

/// `BattleGfxFigureFlyOut`: a figure walks on in its direction.
pub fn battle_gfx_figure_fly_out(
    ways: &mut WaysState,
    number: usize,
    bounds: BattleBounds,
    data: &WaysData<'_>,
) {
    if let Some(mover) = ways.figure_mover_mut(number) {
        walk_on(mover, bounds, data);
    }
}

/// `BattleGfxEffectFlyOut`: an effect sprite walks on in its direction.
pub fn battle_gfx_effect_fly_out(
    ways: &mut WaysState,
    number: usize,
    bounds: BattleBounds,
    data: &WaysData<'_>,
) {
    if let Some(mover) = ways.sprite_mover_mut(number) {
        walk_on(mover, bounds, data);
    }
}

fn turn_on(mover: &mut Mover, half_as_high: bool, data: &WaysData<'_>) -> Point {
    let radius = i32::from(mover.circle.radius);
    mover.circle.angle = mover.circle.angle.wrapping_add(mover.circle.turn as u8);
    mover.circle.steps = mover.circle.steps.wrapping_sub(1);
    if mover.circle.steps == 0 {
        mover.over = true;
    }
    way_round(
        mover.circle.angle,
        radius,
        if half_as_high { radius / 2 } else { radius },
        data,
    )
}

fn turn_figure(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    number: usize,
    half_as_high: bool,
    data: &WaysData<'_>,
) {
    let Some(mover) = ways.figure_mover_mut(number) else {
        return;
    };
    if mover.over {
        return;
    }
    let way = turn_on(mover, half_as_high, data);
    if let Some(x) = figures.shifts.x.get_mut(number) {
        *x = way.x as i8;
    }
    if let Some(y) = figures.shifts.y.get_mut(number) {
        *y = way.y as i8;
    }
}

fn turn_sprite(mover: &mut Mover, half_as_high: bool, data: &WaysData<'_>) {
    let way = turn_on(mover, half_as_high, data);
    // The original wrote the place's low byte only, so it goes round at 256.
    mover.x = ((i32::from(mover.circle.middle.x) + i32::from(way.x)) as u8) as i16;
    mover.y = ((i32::from(mover.circle.middle.y) + i32::from(way.y)) as u8) as i16;
}

/// `BattleGfxFigureCircle`: a figure moves a step round its circle.
pub fn battle_gfx_figure_circle(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    number: usize,
    data: &WaysData<'_>,
) {
    turn_figure(ways, figures, number, false, data);
}

/// `BattleGfxFigureOval`: a figure moves a step round its oval.
pub fn battle_gfx_figure_oval(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    number: usize,
    data: &WaysData<'_>,
) {
    turn_figure(ways, figures, number, true, data);
}

/// `BattleGfxEffectCircle`: an effect sprite moves a step round its circle.
pub fn battle_gfx_effect_circle(
    ways: &mut WaysState,
    number: usize,
    data: &WaysData<'_>,
) {
    let Some(mover) = ways.sprite_mover_mut(number) else {
        return;
    };
    if !mover.over {
        turn_sprite(mover, false, data);
    }
}

/// `BattleGfxEffectOrbit`: an effect sprite moves round a fighter on a half
/// high oval and chooses whether to be drawn before or behind him.
pub fn battle_gfx_effect_orbit(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    number: usize,
    data: &WaysData<'_>,
) {
    let angle_before = ways.sprite_mover(number).map(|mover| mover.circle.angle);
    let Some(mover) = ways.sprite_mover_mut(number) else {
        return;
    };
    if mover.over {
        return;
    }
    if let Some(sprite) = figures.effect_sprites.get_mut(number)
        && usize::from(sprite.order_figure) < FIGHTERS
        && let Some(slot) = sprite.order.get_mut(usize::from(sprite.order_figure))
    {
        *slot = if angle_before.unwrap_or(0) < HALF_TURN {
            ORDER_BEFORE
        } else {
            ORDER_BEHIND
        };
    }
    turn_sprite(mover, true, data);
}

/// `BattleGfxShake`: shakes a figure for a number of frames.
pub fn battle_gfx_shake(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    number: usize,
    data: &WaysData<'_>,
) {
    let Some(mover) = ways.figure_mover_mut(number) else {
        return;
    };
    let Some(shake) = figures.shakes.get_mut(number) else {
        return;
    };
    shake.frames = shake.frames.wrapping_sub(1);
    if shake.frames == 0 {
        if let (Some(x), Some(y)) = (
            figures.shifts.x.get_mut(number),
            figures.shifts.y.get_mut(number),
        ) {
            *x = 0;
            *y = 0;
        }
        mover.moving = false;
    } else {
        shake.countdown = shake.countdown.wrapping_sub(1);
        if shake.countdown == 0 {
            shake.countdown = shake.delay;
            shake.other_side = !shake.other_side;
            let shift = if shake.other_side {
                Point { x: 0, y: 0 }
            } else {
                let width = i32::from(shake.width);
                way_round(mover.heading, width, width, data)
            };
            if let (Some(x), Some(y)) = (
                figures.shifts.x.get_mut(number),
                figures.shifts.y.get_mut(number),
            ) {
                *x = shift.x as i8;
                *y = shift.y as i8;
            }
        }
    }
    if number == FIRST_ENEMY && figures.joined_enemy {
        let x = figures.shifts.x.get(number).copied().unwrap_or(0);
        let y = figures.shifts.y.get(number).copied().unwrap_or(0);
        if let Some(slot) = figures.shifts.x.get_mut(SEVENTH_ENEMY) {
            *slot = x;
        }
        if let Some(slot) = figures.shifts.y.get_mut(SEVENTH_ENEMY) {
            *slot = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigureShake;
    use crate::btlgfx::ways::MOVER_FIGURES;
    use crate::data::tables::field::QUARTER_STEPS;

    fn fixture() -> (Vec<u8>, Vec<[u8; QUARTER_STEPS]>, Vec<u8>) {
        let mut fine = vec![0u8; 1024];
        for (index, slot) in fine.iter_mut().enumerate() {
            let angle = index / 4;
            *slot = match angle {
                0 | 128 => 0,
                64 => 255,
                192 => 255,
                _ => 64,
            };
        }
        (fine, vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS], vec![0u8; 256])
    }

    fn data<'a>(
        fine: &'a [u8],
        quarter: &'a [[u8; QUARTER_STEPS]],
        facing: &'a [u8],
    ) -> WaysData<'a> {
        WaysData {
            fine_sine_table: fine,
            quarter_directions: quarter,
            facing_of_angle: facing,
        }
    }

    #[test]
    fn walking_and_circles_move_places_and_shifts() {
        let (fine, quarter, facing) = fixture();
        let data = data(&fine, &quarter, &facing);
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 223,
            first_column: 0,
            last_column: 255,
        };
        let mut ways = WaysState::default();
        let mut figures = FigureMotionState::default();
        let mut mover = Mover {
            x: 40,
            y: 40,
            from: Point { x: 40, y: 40 },
            speed: 8,
            steps_left: 2,
            walk_heading: 64,
            moving: true,
            ..Mover::default()
        };
        ways.movers[0] = mover;
        battle_gfx_figure_fly_out(&mut ways, 0, bounds, &data);
        assert_eq!(ways.figure_mover(0).map(|mover| mover.x), Some(40));
        assert_eq!(ways.figure_mover(0).map(|mover| mover.y), Some(47));
        battle_gfx_figure_fly_out(&mut ways, 0, bounds, &data);
        assert!(ways.figure_mover(0).is_some_and(|mover| mover.over));

        mover = Mover {
            circle: crate::btlgfx::ways::MoverCircle {
                middle: Point { x: 50, y: 60 },
                angle: 0,
                turn: 64,
                radius: 10,
                steps: 2,
            },
            ..Mover::default()
        };
        ways.movers[MOVER_FIGURES] = mover;
        battle_gfx_effect_circle(&mut ways, 0, &data);
        let mover = ways.sprite_mover(0).expect("sprite mover");
        assert_eq!(mover.circle.angle, 64);
        assert_eq!((mover.x, mover.y), (50, 69));
        assert!(!mover.over);

        ways.movers[1] = Mover {
            circle: crate::btlgfx::ways::MoverCircle {
                middle: Point { x: 50, y: 60 },
                angle: 0,
                turn: 64,
                radius: 10,
                steps: 2,
            },
            ..Mover::default()
        };
        battle_gfx_figure_circle(&mut ways, &mut figures, 1, &data);
        assert_eq!(figures.shifts.x[1], 0);
        assert_eq!(figures.shifts.y[1], 9);
        battle_gfx_effect_orbit(&mut ways, &mut figures, 0, &data);
        assert_eq!(figures.effect_sprites[0].order[0], ORDER_BEFORE);
        ways.movers[MOVER_FIGURES] = Mover {
            circle: crate::btlgfx::ways::MoverCircle {
                middle: Point { x: 250, y: 60 },
                angle: 0,
                turn: 0,
                radius: 10,
                steps: 2,
            },
            ..Mover::default()
        };
        battle_gfx_effect_circle(&mut ways, 0, &data);
        let mover = ways.sprite_mover(0).expect("sprite mover");
        assert_eq!((mover.x, mover.y), (3, 60));
    }

    #[test]
    fn shake_switches_sides_and_joined_enemy_follows() {
        let (fine, quarter, facing) = fixture();
        let data = data(&fine, &quarter, &facing);
        let mut ways = WaysState::default();
        let mut figures = FigureMotionState::default();
        ways.movers[FIRST_ENEMY] = Mover {
            heading: 64,
            moving: true,
            ..Mover::default()
        };
        figures.shakes[FIRST_ENEMY] = FigureShake {
            frames: 3,
            width: 4,
            countdown: 1,
            delay: 2,
            other_side: true,
        };
        figures.joined_enemy = true;
        battle_gfx_shake(&mut ways, &mut figures, FIRST_ENEMY, &data);
        assert_eq!(figures.shifts.y[FIRST_ENEMY], 3);
        assert_eq!(figures.shifts.y[SEVENTH_ENEMY], 3);
        battle_gfx_shake(&mut ways, &mut figures, FIRST_ENEMY, &data);
        assert_eq!(figures.shifts.y[FIRST_ENEMY], 3);
        battle_gfx_shake(&mut ways, &mut figures, FIRST_ENEMY, &data);
        assert_eq!(figures.shifts.y[FIRST_ENEMY], 0);
        assert!(!ways.figure_mover(FIRST_ENEMY).is_some_and(|mover| mover.moving));
    }
}

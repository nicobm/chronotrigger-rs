//! `path_lines.c`: straight ways and leaps along them for figures and
//! effect sprites.

use crate::btlgfx::path_sums::battle_gfx_is_near;
use crate::btlgfx::ways::{
    FigureShifts, LeapPart, Mover, Point, WaysState, mover_place,
};

const FULL_SPEED: i32 = 0xFFFF;
const HEIGHT_BITS: u32 = 16;
const HIGH_LEAP_STEPS: u32 = 4;

fn go_along(mover: &mut Mover) {
    mover.moved_x = mover.moved_x.wrapping_add(i32::from(mover.step_x));
    mover.moved_y = mover.moved_y.wrapping_add(i32::from(mover.step_y));
}

fn place_on_way(mover: &Mover) -> Point {
    // The original kept a mover's place in a byte, so a way of more than
    // 255 dots came round on the other side.
    Point {
        x: ((i32::from(mover.from.x) + (mover.moved_x >> 8)) as u8) as i16,
        y: ((i32::from(mover.from.y) + (mover.moved_y >> 8)) as u8) as i16,
    }
}

fn put_at(mover: &mut Mover, place: Point) {
    mover.x = place.x;
    mover.y = place.y;
}

fn turn_leap(mover: &mut Mover) -> bool {
    if !mover.falling {
        if mover.rise < i32::from(mover.gravity) {
            mover.rise = 0;
            mover.falling = true;
            return true;
        }
        mover.rise -= i32::from(mover.gravity);
        return false;
    }
    mover.rise = mover.rise.wrapping_add(i32::from(mover.gravity));
    if mover.rise > FULL_SPEED {
        mover.rise = i32::from(mover.first_rise);
        mover.falling = false;
    }
    false
}

fn leap_on(mover: &mut Mover, steps: u32) -> bool {
    let mut top = false;
    for _ in 0..steps {
        top |= turn_leap(mover);
        if mover.falling {
            mover.height = mover.height.wrapping_sub(mover.rise);
        } else {
            mover.height = mover.height.wrapping_add(mover.rise);
        }
    }
    top
}

fn leap_shift(mover: &Mover) -> i32 {
    let mut dots = mover.height >> HEIGHT_BITS;
    if mover.leap_height == 0 {
        dots *= 2;
    }
    if mover.leap_downwards { dots } else { -dots }
}

fn shift_of_figure(dots: i32) -> i8 {
    // The original wrote the whole dots as a byte: a height of more than
    // 255 dots went round.
    dots as u8 as i8
}

fn last_step(left: &mut u8) -> bool {
    if *left == 0 {
        true
    } else {
        *left = left.wrapping_sub(1);
        *left == 0
    }
}

fn step_line(mover: &mut Mover) {
    if mover.over {
        return;
    }
    if mover.line_steps != 0 {
        go_along(mover);
        let place = place_on_way(mover);
        put_at(mover, place);
    }
    mover.over = last_step(&mut mover.line_steps);
}

/// `BattleGfxFigureLine`: a figure's step along a straight line.
pub fn battle_gfx_figure_line(ways: &mut WaysState, number: usize) {
    if let Some(mover) = ways.figure_mover_mut(number) {
        step_line(mover);
    }
}

/// `BattleGfxEffectLine`: an effect sprite's step along a straight line.
pub fn battle_gfx_effect_line(ways: &mut WaysState, number: usize) {
    if let Some(mover) = ways.sprite_mover_mut(number) {
        step_line(mover);
    }
}

/// `BattleGfxFigureLeapLine`: a figure's step along a line while leaping.
pub fn battle_gfx_figure_leap_line(
    ways: &mut WaysState,
    shifts: &mut FigureShifts,
    number: usize,
) {
    let Some(mover) = ways.figure_mover_mut(number) else {
        return;
    };
    if mover.over {
        return;
    }
    if mover.leap_steps != 0 {
        go_along(mover);
        leap_on(mover, u32::from(mover.speed));
        let place = place_on_way(mover);
        put_at(mover, place);
        if let Some(shift) = shifts.y.get_mut(number) {
            *shift = shift_of_figure(leap_shift(mover));
        }
    }
    if last_step(&mut mover.leap_steps) {
        if let Some(shift) = shifts.y.get_mut(number) {
            *shift = 0;
        }
        mover.over = true;
    }
}

fn put_sprite(mover: &mut Mover) {
    let mut place = place_on_way(mover);
    place.y = ((i32::from(place.y) + leap_shift(mover)) as u8) as i16;
    put_at(mover, place);
}

/// `BattleGfxEffectLeapLine`: an effect sprite's step along a line while
/// leaping.
pub fn battle_gfx_effect_leap_line(ways: &mut WaysState, number: usize) {
    let Some(mover) = ways.sprite_mover_mut(number) else {
        return;
    };
    if mover.over {
        return;
    }
    if mover.leap_steps != 0 {
        go_along(mover);
        leap_on(mover, u32::from(mover.speed));
        put_sprite(mover);
    }
    mover.over = last_step(&mut mover.leap_steps);
}

fn step_high_leap(mover: &mut Mover, close: bool) -> bool {
    if mover.falling {
        if mover.leap_part != LeapPart::Falls {
            if close {
                mover.over = true;
                mover.leap_part = LeapPart::Falls;
                return false;
            }
        } else if battle_gfx_is_near(mover_place(mover), mover.goal, 1) {
            mover.over = true;
            return false;
        }
    }
    go_along(mover);
    if leap_on(mover, HIGH_LEAP_STEPS) {
        mover.over = true;
        if mover.leap_part == LeapPart::Rises {
            mover.leap_part = LeapPart::IsAbove;
        }
    }
    true
}

/// `BattleGfxFigureLeapTo`: a figure leaps high and comes down on its goal.
pub fn battle_gfx_figure_leap_to(
    ways: &mut WaysState,
    shifts: &mut FigureShifts,
    number: usize,
) {
    const CLOSE: i32 = 16;
    const LOW: i8 = -24;
    let Some(mover) = ways.figure_mover_mut(number) else {
        return;
    };
    let shift_y = shifts.y.get(number).copied().unwrap_or(0);
    let low = (LOW..0).contains(&shift_y);
    if step_high_leap(
        mover,
        low && battle_gfx_is_near(mover_place(mover), mover.goal, CLOSE),
    ) {
        let place = place_on_way(mover);
        put_at(mover, place);
        if let Some(shift) = shifts.y.get_mut(number) {
            // The original wrote the double height over the single one here.
            let wave = (mover.height >> HEIGHT_BITS) as u8;
            *shift = wave.wrapping_neg().wrapping_sub(wave) as i8;
        }
    }
}

/// `BattleGfxEffectLeapTo`: an effect sprite leaps high and comes down on its
/// goal.
pub fn battle_gfx_effect_leap_to(ways: &mut WaysState, number: usize) {
    const CLOSE: i32 = 24;
    let Some(mover) = ways.sprite_mover_mut(number) else {
        return;
    };
    if step_high_leap(
        mover,
        battle_gfx_is_near(mover_place(mover), mover.goal, CLOSE),
    ) {
        put_sprite(mover);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::{Facing, MOVER_FIGURES};

    fn moving_mover() -> Mover {
        Mover {
            x: 10,
            y: 20,
            from: Point { x: 10, y: 20 },
            goal: Point { x: 30, y: 20 },
            step_x: 256,
            step_y: 0,
            line_steps: 2,
            moving: true,
            facing: Facing::Right,
            ..Mover::default()
        }
    }

    #[test]
    fn straight_lines_advance_and_end() {
        let mut ways = WaysState::default();
        ways.movers[0] = moving_mover();
        battle_gfx_figure_line(&mut ways, 0);
        let mover = ways.figure_mover(0).expect("mover");
        assert_eq!((mover.x, mover.y, mover.line_steps), (11, 20, 1));
        assert!(!mover.over);
        battle_gfx_figure_line(&mut ways, 0);
        let mover = ways.figure_mover(0).expect("mover");
        assert_eq!((mover.x, mover.line_steps, mover.over), (12, 0, true));
        let mut mover = moving_mover();
        mover.moved_x = 0;
        ways.movers[MOVER_FIGURES] = mover;
        battle_gfx_effect_line(&mut ways, 0);
        assert_eq!(ways.sprite_mover(0).map(|mover| mover.x), Some(11));
    }

    #[test]
    fn leap_line_updates_height_and_figure_shift() {
        let mut ways = WaysState::default();
        let mut shifts = FigureShifts::default();
        let mut mover = moving_mover();
        mover.leap_steps = 2;
        mover.speed = 2;
        mover.rise = 0x10000;
        mover.gravity = 0x4000;
        mover.first_rise = 0xFFFF;
        mover.leap_height = 1;
        mover.step_x = 256;
        ways.movers[1] = mover;
        battle_gfx_figure_leap_line(&mut ways, &mut shifts, 1);
        let mover = ways.figure_mover(1).expect("mover");
        assert_eq!(mover.x, 11);
        assert!(!mover.over);
        assert!(shifts.y[1] < 0);
        battle_gfx_figure_leap_line(&mut ways, &mut shifts, 1);
        assert_eq!(shifts.y[1], 0);
        assert!(ways.figure_mover(1).is_some_and(|mover| mover.over));
    }

    #[test]
    fn high_leaps_stop_at_the_goal_or_top() {
        let mut ways = WaysState::default();
        let mut shifts = FigureShifts::default();
        ways.movers[2] = Mover {
            x: 10,
            y: 20,
            from: Point { x: 10, y: 20 },
            goal: Point { x: 10, y: 20 },
            step_x: 0,
            step_y: 0,
            rise: 0x1000,
            gravity: 0x2000,
            first_rise: 0xFFFF,
            leap_height: 1,
            leap_part: LeapPart::Rises,
            speed: 4,
            moving: true,
            ..Mover::default()
        };
        battle_gfx_figure_leap_to(&mut ways, &mut shifts, 2);
        let mover = ways.figure_mover(2).expect("mover");
        assert!(mover.over);
        let mut ways = WaysState::default();
        ways.movers[MOVER_FIGURES + 1] = Mover {
            x: 10,
            y: 10,
            from: Point { x: 10, y: 10 },
            goal: Point { x: 20, y: 10 },
            step_x: 256,
            leap_downwards: true,
            ..Mover::default()
        };
        battle_gfx_effect_leap_to(&mut ways, 1);
        assert_eq!(ways.sprite_mover(1).map(|mover| mover.x), Some(11));
    }

    #[test]
    fn original_high_leaps_ignore_single_height_and_never_stop_past_goal() {
        let mut ways = WaysState::default();
        let mut shifts = FigureShifts::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            from: Point { x: 10, y: 20 },
            goal: Point { x: 10, y: 20 },
            step_x: 0,
            step_y: 0,
            speed: 1,
            rise: 0x20000,
            gravity: 0x100,
            first_rise: 0xFFFF,
            leap_height: 1,
            leap_part: LeapPart::Rises,
            moving: true,
            ..Mover::default()
        };
        battle_gfx_figure_leap_to(&mut ways, &mut shifts, 0);
        // The double height (-14) is written over the single one (-7).
        assert_eq!(shifts.y[0], -14);
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 4,
            y: 0,
            from: Point { x: 0, y: 0 },
            goal: Point { x: 1, y: 0 },
            step_x: 512,
            moved_x: 1024,
            falling: true,
            leap_part: LeapPart::Falls,
            moving: true,
            ..Mover::default()
        };
        battle_gfx_figure_leap_to(&mut ways, &mut shifts, 0);
        // Past the goal but not on it: the original did not mark him arrived.
        assert!(!ways.figure_mover(0).is_some_and(|mover| mover.over));
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 250,
            y: 20,
            from: Point { x: 250, y: 20 },
            step_x: 7 * 256,
            step_y: 0,
            line_steps: 1,
            moving: true,
            ..Mover::default()
        };
        battle_gfx_figure_line(&mut ways, 0);
        // A place of more than 255 dots goes round.
        assert_eq!(ways.figure_mover(0).map(|mover| mover.x), Some(1));
    }
}

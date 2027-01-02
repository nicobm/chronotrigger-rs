//! `script_straight_ways.c`: the commands of animation scripts that send a
//! figure or an effect sprite to a place in a straight line, and what all
//! commands that last have in common.

use crate::btlgfx::figures::FIGHTERS;
use crate::btlgfx::numbers::{
    battle_gfx_angle_between, battle_gfx_facing_of,
};
use crate::btlgfx::script_context::ScriptContext;
use crate::btlgfx::script_points::{script_place_in_picture, script_place_on_screen};
use crate::btlgfx::scripts::PART_TARGETS;
use crate::btlgfx::way_measures::battle_gfx_way_steps;
use crate::btlgfx::ways::{
    MotionKind, MOVER_FIGURES, Point, WayMeasure, WaysState, mover_place,
};

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// `ways_begin`: whether none of the movers is on its way and all have to
/// set out.
#[must_use]
pub fn ways_begin(ways: &WaysState, list: &[u8; FIGHTERS], count: usize) -> bool {
    for &number in list.iter().take(count) {
        if ways
            .movers
            .get(usize::from(number))
            .is_some_and(|mover| mover.moving)
        {
            return false;
        }
    }
    count != 0
}

/// `ways_are_over`: whether all have come to their end; takes the mark
/// `moving` off them when the last has.
#[must_use]
pub fn ways_are_over(ways: &mut WaysState, list: &[u8; FIGHTERS], count: usize) -> bool {
    for &number in list.iter().take(count) {
        if ways
            .movers
            .get(usize::from(number))
            .is_some_and(|mover| mover.moving && !mover.over)
        {
            return false;
        }
    }
    for &number in list.iter().take(count) {
        if let Some(mover) = ways.movers.get_mut(usize::from(number)) {
            mover.moving = false;
        }
    }
    true
}

/// `way_at_speed`: makes a way's steps so many dots long, and says how many
/// of them it has.
pub fn way_at_speed(way: &mut WayMeasure, speed: u32, times: u32) -> u8 {
    const STEPS_MOST: u32 = 255;
    if speed == 0 {
        way.step_x = 0;
        way.step_y = 0;
        return STEPS_MOST as u8;
    }
    let steps = u32::from(way.longer) / speed * times;
    if steps > STEPS_MOST {
        let scale = i64::from(way.longer) * i64::from(times);
        way.step_x = (i64::from(way.step_x) * scale / i64::from(STEPS_MOST)) as i16;
        way.step_y = (i64::from(way.step_y) * scale / i64::from(STEPS_MOST)) as i16;
        return STEPS_MOST as u8;
    }
    way.step_x = (i64::from(way.step_x) * i64::from(speed)) as i16;
    way.step_y = (i64::from(way.step_y) * i64::from(speed)) as i16;
    steps as u8
}

fn longer_step(step: i16, across: i32, across_on_screen: i32) -> i16 {
    if across_on_screen == 0 {
        step
    } else {
        (i64::from(step) * i64::from(across) / i64::from(across_on_screen)) as i16
    }
}

/// `start_line`: sends a mover to a goal in a straight line and turns it that
/// way.
pub fn start_line(context: &mut ScriptContext<'_>, number: usize, goal: Point) {
    let Some(mover) = context.ways.movers.get(number).copied() else {
        return;
    };
    let from = mover_place(&mover);
    let first = script_place_on_screen(from, context.bounds);
    let last = script_place_on_screen(goal, context.bounds);
    let mut way = battle_gfx_way_steps(first, last);
    // Measuring a way left its length in the dash wait in the original.
    context.ways.dash_wait = (context.ways.dash_wait & 0xFF00) | u16::from(way.longer as u8);
    let angle = battle_gfx_angle_between(first, last, context.data.quarter_directions);
    let mut mover = mover;
    mover.line_steps = way_at_speed(&mut way, u32::from(mover.speed), 1);
    way.step_x = longer_step(
        way.step_x,
        i32::from(goal.x) - i32::from(from.x),
        i32::from(last.x) - i32::from(first.x),
    );
    mover.facing =
        battle_gfx_facing_of(angle, context.data.facing_of_angle).unwrap_or_default();
    if number >= MOVER_FIGURES {
        mover.heading = angle;
        mover.walk_heading = angle;
        mover.walked = 0;
    }
    mover.from = from;
    mover.goal = goal;
    mover.step_x = way.step_x;
    mover.step_y = way.step_y;
    mover.moved_x = 0;
    mover.moved_y = 0;
    mover.step_countdown = 1;
    mover.motion = MotionKind::Line;
    mover.over = false;
    mover.moving = true;
    if let Some(slot) = context.ways.movers.get_mut(number) {
        *slot = mover;
    }
}

/// `BattleGfxStartFighterLine`: sends a figure to a place in a straight line,
/// and turns it that way.
pub fn battle_gfx_start_fighter_line(
    context: &mut ScriptContext<'_>,
    figure: usize,
    goal: Point,
) {
    start_line(context, figure, goal);
}

fn battle_gfx_script_go(
    context: &mut ScriptContext<'_>,
    part: usize,
    goal: Point,
    length: u8,
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if part == PART_TARGETS || ways_begin(context.ways, &list, count) {
        for &number in list.iter().take(count) {
            start_line(context, usize::from(number), goal);
        }
        return if part == PART_TARGETS { length } else { 0 };
    }
    if ways_are_over(context.ways, &list, count) {
        length
    } else {
        0
    }
}

/// `BattleGfxScriptGoTo`: sends a figure in a straight line to the place
/// given by the two operands.
pub fn battle_gfx_script_go_to(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let goal = script_place_in_picture(
        i32::from(operand(command, 1)),
        i32::from(operand(command, 2)),
        context.bounds,
    );
    battle_gfx_script_go(context, part, goal, 3)
}

/// `BattleGfxScriptGoToMark`: sends a figure to the marked place.
pub fn battle_gfx_script_go_to_mark(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let goal = Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    };
    battle_gfx_script_go(context, part, goal, 1)
}

/// `BattleGfxScriptGoToPoint`: sends a figure to a point named by its number.
pub fn battle_gfx_script_go_to_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let goal = context.script_goal(part, operand(command, 1));
    battle_gfx_script_go(context, part, goal, 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::screen::BattleBounds;
    use crate::btlgfx::scripts::{ActionShow, ScriptState, PART_ACTOR};
    use crate::btlgfx::ways::{Facing, Mover, WaysData};
    use crate::data::tables::field::QUARTER_STEPS;

    fn context<'a>(
        script: &'a mut ScriptState,
        ways: &'a mut WaysState,
        figures: &'a mut FigureMotionState,
        pictures: &'a [FigurePicture; FIGHTERS],
        data: &'a WaysData<'a>,
    ) -> ScriptContext<'a> {
        ScriptContext {
            script,
            ways,
            figures,
            pictures,
            bounds: BattleBounds {
                first_column: -32,
                last_column: 287,
                ..BattleBounds::default()
            },
            data,
            action_scripts: &[],
        }
    }

    #[test]
    fn way_at_speed_and_begin_over_states() {
        let mut way = WayMeasure {
            step_x: 256,
            step_y: 0,
            longer: 40,
            longer_down: false,
        };
        assert_eq!(way_at_speed(&mut way, 4, 1), 10);
        assert_eq!((way.step_x, way.step_y), (1024, 0));
        let mut way = WayMeasure {
            step_x: 256,
            step_y: 0,
            longer: 1000,
            longer_down: false,
        };
        assert_eq!(way_at_speed(&mut way, 1, 4), 255);
        assert_eq!(way.step_x, (256 * 4000 / 255) as i16);
        let mut way = WayMeasure {
            step_x: 256,
            step_y: 0,
            longer: 10,
            longer_down: false,
        };
        assert_eq!(way_at_speed(&mut way, 0, 1), 255);
        assert_eq!((way.step_x, way.step_y), (0, 0));

        let mut ways = WaysState::default();
        let list = [0u8; FIGHTERS];
        assert!(!ways_begin(&ways, &list, 0));
        assert!(ways_are_over(&mut ways, &list, 0));
        ways.movers[0] = Mover {
            moving: true,
            over: false,
            ..Mover::default()
        };
        assert!(!ways_begin(&ways, &list, 1));
        assert!(!ways_are_over(&mut ways, &list, 1));
        ways.movers[0].over = true;
        assert!(ways_are_over(&mut ways, &list, 1));
        assert!(!ways.movers[0].moving);
    }

    #[test]
    fn straight_go_commands_place_and_finish_movers() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                helpers: [1, 2],
                targets: [3, 4, crate::btlgfx::figures::FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 100,
            y: 80,
            speed: 8,
            ..Mover::default()
        };
        let mut figures = FigureMotionState::default();
        let pictures = [FigurePicture::default(); FIGHTERS];
        let fine = vec![0u8; 1024];
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        for (row, line) in quarter.iter_mut().enumerate() {
            for (column, slot) in line.iter_mut().enumerate() {
                *slot = if row == 0 && column == 0 {
                    0
                } else if row == 0 {
                    192
                } else {
                    128
                };
            }
        }
        let facing = vec![3u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut context = context(&mut script, &mut ways, &mut figures, &pictures, &data);
        assert_eq!(
            battle_gfx_script_go_to(&mut context, PART_ACTOR, &[0, 2, 40]),
            0
        );
        let mover = context.ways.movers[0];
        assert!(mover.moving);
        assert_eq!(mover.goal, Point { x: -30, y: 40 });
        assert_eq!(mover.motion, MotionKind::Line);
        assert_eq!(mover.facing, Facing::Right);
        assert_eq!(mover.from, Point { x: 100, y: 80 });
        assert_eq!(mover.line_steps, 12);
        assert_eq!(mover.step_countdown, 1);
        assert_eq!(context.ways.movers[0].facing, Facing::Right);
        assert_eq!(
            battle_gfx_script_go_to(&mut context, PART_ACTOR, &[0, 2, 40]),
            0
        );
        context.ways.movers[0].over = true;
        assert_eq!(
            battle_gfx_script_go_to(&mut context, PART_ACTOR, &[0, 2, 40]),
            3
        );
        assert!(!context.ways.movers[0].moving);
        assert_eq!(
            battle_gfx_script_go_to(&mut context, PART_TARGETS, &[0, 100, 50]),
            3
        );
        assert!(context.ways.movers[4].moving);
        assert_eq!(
            context.ways.movers[4].goal,
            Point { x: 100, y: 50 }
        );
    }
}

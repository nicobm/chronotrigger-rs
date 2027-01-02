//! `script_arcs.c`: the commands of animation scripts that let a figure or
//! an effect sprite leap to a place in an arc.

use crate::btlgfx::figures::FIGHTERS;
use crate::btlgfx::numbers::{battle_gfx_angle_between, battle_gfx_facing_of};
use crate::btlgfx::script_context::ScriptContext;
use crate::btlgfx::script_straight_ways::{way_at_speed, ways_are_over, ways_begin};
use crate::btlgfx::way_measures::{battle_gfx_way_quarter, battle_gfx_way_steps};
use crate::btlgfx::ways::{
    MOVER_FIGURES, Mover, MotionKind, Point, WaysData, WaysState, mover_place,
};

const COMMAND_FOUR_LEAPS_POINT: u8 = 0x9C;
const COMMAND_FOUR_LEAPS_MARK: u8 = 0x9D;

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn is_four_leaps(context: &ScriptContext<'_>, part: usize) -> bool {
    let place = context
        .script
        .script
        .parts
        .get(part)
        .map_or(0, |own| own.place);
    let command = context
        .action_scripts
        .get(usize::try_from(place).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or(0);
    command == COMMAND_FOUR_LEAPS_POINT || command == COMMAND_FOUR_LEAPS_MARK
}

fn start_rise(mover: &mut Mover, height: u8, steps: u32) {
    const FLAT: u8 = 2;
    const USUAL_RISE: u16 = 0xFFFF;
    const FLAT_RISE: u16 = 0x7FFF;
    const AT_ONCE: u16 = 0xFFFF;
    mover.leap_height = u16::from(height);
    mover.first_rise = if height == FLAT {
        FLAT_RISE
    } else {
        USUAL_RISE
    };
    mover.rise = i32::from(mover.first_rise);
    mover.gravity = u32::from(mover.first_rise)
        .checked_div(steps / 2)
        .map_or(AT_ONCE, |value| value as u16);
    mover.height = 0;
    mover.falling = false;
}

fn start_leap(
    ways: &mut WaysState,
    number: usize,
    goal: Point,
    height: u8,
    downwards: bool,
    four_leaps: bool,
    data: &WaysData<'_>,
) {
    let Some(mover) = ways.movers.get(number).copied() else {
        return;
    };
    let from = mover_place(&mover);
    let end = if four_leaps {
        battle_gfx_way_quarter(from, goal)
    } else {
        goal
    };
    let mut way = battle_gfx_way_steps(from, end);
    // Measuring a way left its length in the dash wait in the original.
    ways.dash_wait = (ways.dash_wait & 0xFF00) | u16::from(way.longer as u8);
    let angle = battle_gfx_angle_between(from, end, data.quarter_directions);
    let mut mover = mover;
    start_rise(&mut mover, height, u32::from(way.longer));
    mover.leap_steps = way_at_speed(&mut way, u32::from(mover.speed), if four_leaps { 4 } else { 1 });
    mover.leap_downwards = downwards;
    mover.facing = battle_gfx_facing_of(angle, data.facing_of_angle).unwrap_or_default();
    if number >= MOVER_FIGURES {
        mover.walk_heading = angle;
    }
    mover.from = from;
    mover.goal = goal;
    mover.step_x = way.step_x;
    mover.step_y = way.step_y;
    mover.moved_x = 0;
    mover.moved_y = 0;
    mover.step_countdown = 1;
    mover.motion = MotionKind::Arc;
    mover.over = false;
    mover.moving = true;
    if let Some(slot) = ways.movers.get_mut(number) {
        *slot = mover;
    }
}

/// `BattleGfxScriptLeap`: the common part of the commands that let a mover
/// leap to a place in an arc.
pub fn battle_gfx_script_leap(
    context: &mut ScriptContext<'_>,
    part: usize,
    goal: Point,
    height: u8,
    downwards: bool,
    length: u8,
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if part == crate::btlgfx::scripts::PART_TARGETS {
        // The original did nothing for all targets together and went on by
        // the length kept from an earlier moving command of the part.
        return context
            .script
            .script
            .parts
            .get(part)
            .map_or(0, |own| own.move_length);
    }
    if ways_begin(context.ways, &list, count) {
        if let Some(own) = context.script.script.parts.get_mut(part) {
            own.move_length = length;
        }
        let four_leaps = is_four_leaps(context, part);
        for &number in list.iter().take(count) {
            start_leap(
                context.ways,
                usize::from(number),
                goal,
                height,
                downwards,
                four_leaps,
                context.data,
            );
        }
        return 0;
    }
    if ways_are_over(context.ways, &list, count) {
        length
    } else {
        0
    }
}

/// `BattleGfxScriptLeapToPoint`: reads the operands of the leaps to a
/// numbered point: how high, and which point.
pub fn battle_gfx_script_leap_to_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
    downwards: bool,
) -> u8 {
    let goal = context.script_goal(part, operand(command, 2));
    battle_gfx_script_leap(
        context,
        part,
        goal,
        operand(command, 1),
        downwards,
        3,
    )
}

/// `BattleGfxScriptLeapPoint`: leaps in an arc to a numbered point.
pub fn battle_gfx_script_leap_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    battle_gfx_script_leap_to_point(context, part, command, false)
}

/// The leap command used by dip and high-leap commands.
pub use battle_gfx_script_leap_to_point as battle_gfx_script_leap_to_point_command;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::screen::BattleBounds;
    use crate::btlgfx::scripts::{ActionShow, ActionScript, PART_ACTOR, ScriptPart, ScriptState};
    use crate::data::tables::field::QUARTER_STEPS;

    #[test]
    fn leaps_start_with_rise_and_finish() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                helpers: [1, 2],
                targets: [3, 4, crate::btlgfx::figures::FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        script.script = ActionScript {
            parts: [ScriptPart {
                place: 0,
                ..ScriptPart::default()
            }; crate::btlgfx::scripts::SCRIPT_PARTS],
            ..ActionScript::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            speed: 4,
            ..Mover::default()
        };
        ways.movers[1] = Mover {
            x: 10,
            y: 20,
            speed: 4,
            ..Mover::default()
        };
        ways.movers[3] = Mover {
            x: 60,
            y: 20,
            speed: 4,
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
        let mut context = ScriptContext {
            script: &mut script,
            ways: &mut ways,
            figures: &mut figures,
            pictures: &pictures,
            bounds: BattleBounds::default(),
            data: &data,
            action_scripts: &[0x00],
        };
        assert_eq!(
            battle_gfx_script_leap_to_point(&mut context, PART_ACTOR, &[0, 10, 0], false),
            0
        );
        let mover = context.ways.movers[0];
        assert!(mover.moving);
        assert_eq!(mover.motion, MotionKind::Arc);
        assert_eq!(mover.leap_height, 10);
        assert_eq!(mover.first_rise, 0xFFFF);
        assert_eq!(mover.rise, 0xFFFF);
        assert_eq!(mover.gravity, 0xFFFF);
        assert_eq!(mover.height, 0);
        assert!(!mover.falling);
        assert_eq!(mover.goal, Point { x: 10, y: 20 });
        assert_eq!(mover.leap_steps, 0);
        assert_eq!(
            battle_gfx_script_leap_to_point(&mut context, PART_ACTOR, &[0, 10, 0], false),
            0
        );
        context.ways.movers[0].over = true;
        assert_eq!(
            battle_gfx_script_leap_to_point(&mut context, PART_ACTOR, &[0, 10, 0], false),
            3
        );
        assert!(!context.ways.movers[0].moving);
        context.action_scripts = &[0x9C];
        assert_eq!(
            battle_gfx_script_leap_point(&mut context, PART_ACTOR, &[0x9C, 2, 3]),
            0
        );
        let mover = context.ways.movers[0];
        assert_eq!(mover.first_rise, 0x7FFF);
        assert_eq!(mover.gravity, (0x7FFF / 6) as u16);
        assert_eq!(mover.leap_steps, 12);
        assert_eq!(mover.goal, Point { x: 60, y: 20 });
    }
}

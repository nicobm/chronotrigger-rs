//! `script_leaps.c`: the commands of animation scripts for leaps to the
//! marked point, for the high leap over a fighter and the dash to its peak,
//! for the waits that let the two meet there, and for marking a point on a
//! way.

use crate::btlgfx::figures::FIGHTERS;
use crate::btlgfx::numbers::{
    battle_gfx_angle_between, battle_gfx_facing_of,
};
use crate::btlgfx::script_arcs::{
    battle_gfx_script_leap, battle_gfx_script_leap_to_point,
};
use crate::btlgfx::script_context::ScriptContext;
use crate::btlgfx::script_straight_ways::start_line;
use crate::btlgfx::scripts::PART_TARGETS;
use crate::btlgfx::way_measures::{battle_gfx_way_peak, battle_gfx_way_steps};
use crate::btlgfx::ways::{
    LeapPart, MOVER_FIGURES, MotionKind, Point, WaysData, WaysState, mover_place,
};

const MARK_LEAP_HEIGHT: u8 = 1;
const MARK_LEAP_LENGTH: u8 = 2;

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn marked_point(context: &ScriptContext<'_>) -> Point {
    Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    }
}

/// `BattleGfxScriptLeapMemory`: leaps in an arc to the marked point.
pub fn battle_gfx_script_leap_memory(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let goal = marked_point(context);
    battle_gfx_script_leap(context, part, goal, MARK_LEAP_HEIGHT, false, MARK_LEAP_LENGTH)
}

/// `BattleGfxScriptDipPoint`: goes to a numbered point in an arc that bends
/// downwards.
pub fn battle_gfx_script_dip_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    battle_gfx_script_leap_to_point(context, part, command, true)
}

/// `BattleGfxScriptDipMemory`: goes to the marked point in an arc that bends
/// downwards.
pub fn battle_gfx_script_dip_memory(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let goal = marked_point(context);
    battle_gfx_script_leap(context, part, goal, MARK_LEAP_HEIGHT, true, MARK_LEAP_LENGTH)
}

fn start_high_leap(
    ways: &mut WaysState,
    number: usize,
    goal: Point,
    data: &WaysData<'_>,
) {
    const RISE: i32 = 0x7FFF;
    const GRAVITY: u16 = (RISE / 128) as u16;
    let Some(original) = ways.movers.get(number).copied() else {
        return;
    };
    let from = mover_place(&original);
    let way = battle_gfx_way_peak(ways, from, goal);
    let mut mover = original;
    if number >= MOVER_FIGURES {
        mover.walk_heading = battle_gfx_angle_between(from, goal, data.quarter_directions);
        mover.facing = battle_gfx_facing_of(mover.walk_heading, data.facing_of_angle)
            .unwrap_or_default();
    }
    mover.from = from;
    mover.goal = goal;
    mover.step_x = (i32::from(way.step_x) * i32::from(mover.speed)) as i16;
    mover.step_y = (i32::from(way.step_y) * i32::from(mover.speed)) as i16;
    mover.moved_x = 0;
    mover.moved_y = 0;
    mover.leap_height = 0;
    mover.leap_downwards = false;
    mover.rise = RISE;
    mover.first_rise = RISE as u16;
    mover.gravity = GRAVITY;
    mover.height = 0;
    mover.falling = false;
    mover.leap_part = LeapPart::Rises;
    mover.step_countdown = 1;
    mover.motion = MotionKind::HighLeap;
    mover.over = false;
    if let Some(slot) = ways.movers.get_mut(number) {
        *slot = mover;
    }
}

/// `BattleGfxScriptHighLeap`: makes a high leap to a numbered point ready.
pub fn battle_gfx_script_high_leap(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    let goal = context.script_goal(part, operand(command, 1));
    if part == PART_TARGETS {
        // All targets together were not moved in the original.
        return 2;
    }
    for &number in list.iter().take(count) {
        start_high_leap(context.ways, usize::from(number), goal, context.data);
    }
    2
}

/// `BattleGfxLeapTiming`: sets the two waits so that the leap and the dash
/// meet. The original divided the length left in the dash wait by the
/// dash's speed.
fn battle_gfx_leap_timing(ways: &mut WaysState, speed: u8) {
    let length = u16::from((ways.dash_wait & 0xFF) as u8);
    let dash = if speed == 0 {
        u16::MAX
    } else {
        length / u16::from(speed)
    };
    ways.dash_wait = dash;
    let leap = ways.leap_wait;
    if leap >= dash {
        ways.dash_wait = leap - dash;
        ways.leap_wait = 0;
    } else {
        ways.leap_wait = dash - leap;
        ways.dash_wait = 0;
    }
}

/// `BattleGfxScriptDashToPeak`: makes a straight way ready to the point in
/// the air above half of the last high leap, timed so that both arrive
/// together.
pub fn battle_gfx_script_dash_to_peak(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    if part == PART_TARGETS {
        return 1;
    }
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    let peak = context.ways.leap_peak;
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        start_line(context, figure, peak);
        if let Some(mover) = context.ways.movers.get_mut(figure) {
            mover.moving = false;
        }
    }
    if let Some(&first) = list.first().filter(|_| count != 0) {
        let speed = if part >= crate::btlgfx::scripts::PART_SPRITES {
            let sprite = usize::from(first).saturating_sub(MOVER_FIGURES);
            let doubled = sprite.saturating_mul(2);
            // The original read the speed with the sprite's number doubled;
            // from the fifth sprite on that ran past the table, which this
            // port does not follow.
            let index = if doubled < crate::btlgfx::ways::MOVER_SPRITES {
                MOVER_FIGURES + doubled
            } else {
                usize::from(first)
            };
            context.ways.movers.get(index).map_or(0, |mover| mover.speed)
        } else {
            context
                .ways
                .movers
                .get(usize::from(first))
                .map_or(0, |mover| mover.speed)
        };
        battle_gfx_leap_timing(context.ways, speed);
    }
    1
}

fn move_all(ways: &mut WaysState, list: &[u8; FIGHTERS], count: usize) -> bool {
    let mut over = true;
    for &number in list.iter().take(count) {
        if let Some(mover) = ways.movers.get_mut(usize::from(number)) {
            mover.moving = !mover.over;
            over = over && mover.over;
        }
    }
    over
}

/// `BattleGfxScriptMoveUntilDone`: lets a mover go the way that was made
/// ready and stays until the motion says that it is over.
pub fn battle_gfx_script_move_until_done(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    if part == PART_TARGETS {
        // For all targets together the original went on at once.
        return 1;
    }
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if !move_all(context.ways, &list, count) {
        return 0;
    }
    for &number in list.iter().take(count) {
        if let Some(mover) = context.ways.movers.get_mut(usize::from(number)) {
            mover.over = false;
        }
    }
    1
}

/// `BattleGfxScriptLeapWait`: the leaper waits for the right moment and then
/// leaps.
pub fn battle_gfx_script_leap_wait(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    if context.ways.leap_wait != 0 {
        context.ways.leap_wait -= 1;
        return 0;
    }
    battle_gfx_script_move_until_done(context, part, command)
}

/// `BattleGfxScriptDashWait`: the one who dashes waits for the right moment
/// and then goes.
pub fn battle_gfx_script_dash_wait(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if context.ways.dash_wait != 0 {
        context.ways.dash_wait -= 1;
        return 0;
    }
    if part == PART_TARGETS {
        return 1;
    }
    if move_all(context.ways, &list, count) {
        1
    } else {
        0
    }
}

fn battle_gfx_point_on_way(
    from: Point,
    to: Point,
    mut distance: u32,
    ways: &mut WaysState,
) -> Point {
    let way = battle_gfx_way_steps(from, to);
    ways.dash_wait = (ways.dash_wait & 0xFF00) | u16::from(way.longer as u8);
    if distance >= u32::from(way.longer) {
        return Point { x: 0, y: 0 };
    }
    if distance == 0 {
        distance = 256;
    }
    Point {
        x: (i32::from(from.x)
            + ((i32::from(way.step_x) * distance as i32) >> 8)) as i16,
        y: (i32::from(from.y)
            + ((i32::from(way.step_y) * distance as i32) >> 8)) as i16,
    }
}

/// `BattleGfxScriptRememberWayPoint`: marks the point that lies so many dots
/// from the mover on the way to a numbered point.
pub fn battle_gfx_script_remember_way_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    if part != PART_TARGETS && context.script.script_movers(part, &mut list) != 0 {
        let from = context
            .ways
            .movers
            .get(usize::from(list[0]))
            .map_or(Point::default(), mover_place);
        let goal = context.script_goal(part, operand(command, 2));
        let mark = battle_gfx_point_on_way(
            from,
            goal,
            u32::from(operand(command, 1)),
            context.ways,
        );
        context.script.script.mark_x = mark.x;
        context.script.script.mark_y = mark.y;
    }
    3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::screen::BattleBounds;
    use crate::btlgfx::scripts::{ActionShow, PART_ACTOR, ScriptState};
    use crate::btlgfx::ways::{Mover, WaysData};
    use crate::data::tables::field::QUARTER_STEPS;

    #[test]
    fn high_leap_dash_timing_waits_and_way_point() {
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
            x: 10,
            y: 20,
            speed: 4,
            ..Mover::default()
        };
        ways.movers[3] = Mover {
            x: 90,
            y: 20,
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
            action_scripts: &[],
        };
        assert_eq!(
            battle_gfx_script_high_leap(&mut context, PART_ACTOR, &[0, 3]),
            2
        );
        let mover = context.ways.movers[0];
        assert_eq!(mover.motion, MotionKind::HighLeap);
        assert_eq!(mover.first_rise, 0x7FFF);
        assert_eq!(mover.rise, 0x7FFF);
        assert_eq!(mover.gravity, 255);
        assert_eq!(mover.step_x, 320 * 4);
        assert_eq!(mover.leap_part, LeapPart::Rises);
        assert_eq!(context.ways.leap_peak, Point { x: 50, y: 0 });
        assert_eq!(context.ways.leap_wait, 36);
        assert!(!mover.moving);
        assert_eq!(
            battle_gfx_script_dash_to_peak(&mut context, PART_ACTOR, &[0]),
            1
        );
        let dash = context.ways.movers[0];
        assert!(!dash.moving);
        assert_eq!(dash.line_steps, 10);
        assert_eq!(dash.goal, Point { x: 50, y: 0 });
        assert_eq!(context.ways.dash_wait, 26);
        assert_eq!(context.ways.leap_wait, 0);
        assert_eq!(
            battle_gfx_script_leap_wait(&mut context, PART_ACTOR, &[0]),
            0
        );
        assert!(context.ways.movers[0].moving);
        context.ways.movers[0].over = true;
        assert_eq!(
            battle_gfx_script_leap_wait(&mut context, PART_ACTOR, &[0]),
            1
        );
        assert!(!context.ways.movers[0].over);
        assert_eq!(
            battle_gfx_script_remember_way_point(&mut context, PART_ACTOR, &[0, 20, 3]),
            3
        );
        assert_eq!(
            (context.script.script.mark_x, context.script.script.mark_y),
            (30, 20)
        );
        assert_eq!(
            battle_gfx_script_dash_wait(&mut context, PART_ACTOR, &[0]),
            0
        );
        // Remembering a point measures a way and leaves its length in the
        // dash wait in the original, replacing the remaining 26 frames.
        assert_eq!(context.ways.dash_wait, 79);
    }
}

//! `script_curved_ways.c`: the commands of animation scripts that send a
//! figure or an effect sprite to a place in a curve.

use crate::btlgfx::figures::FIGHTERS;
use crate::btlgfx::numbers::battle_gfx_angle_between;
use crate::btlgfx::script_context::ScriptContext;
use crate::btlgfx::script_straight_ways::{ways_are_over, ways_begin};
use crate::btlgfx::ways::{
    HALF_TURN, Mover, MotionKind, Point, QUARTER_TURN, WaysData, mover_place,
};

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// `BattleGfxShorterTurn`: whether the angle has to get smaller to come from
/// one direction to another the shorter way round.
fn battle_gfx_shorter_turn(from: u8, to: u8) -> bool {
    let quarters = (i32::from(to / QUARTER_TURN) - i32::from(from / QUARTER_TURN)) & 3;
    match quarters {
        0 => from >= to,
        1 => false,
        2 => from.wrapping_add(HALF_TURN) < to,
        _ => true,
    }
}

fn start_curve(mover: &mut Mover, angle: u8, goal: Point, data: &WaysData<'_>) {
    const OWN_HEADING: u8 = 0xFF;
    mover.homing.angle = if angle == OWN_HEADING {
        mover.heading
    } else {
        angle
    };
    mover.homing.shrinks = battle_gfx_shorter_turn(
        mover.homing.angle,
        battle_gfx_angle_between(mover_place(mover), goal, data.quarter_directions),
    );
    mover.homing.straight = false;
    mover.goal = goal;
    mover.walked = 0;
    mover.step_countdown = 1;
    mover.motion = MotionKind::Curve;
    mover.over = false;
    mover.moving = true;
}

fn battle_gfx_script_curve(
    context: &mut ScriptContext<'_>,
    part: usize,
    angle: u8,
    goal: Point,
    length: u8,
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if part == crate::btlgfx::scripts::PART_TARGETS {
        // The original started targets until it met one already moving, then
        // cleared the arrived ones from there on. A target that had arrived
        // was therefore started again on the next call while others flew.
        let mut angle = angle;
        let mut index = 0;
        while index < count {
            let number = usize::from(list[index]);
            let moving = context
                .ways
                .movers
                .get(number)
                .is_some_and(|mover| mover.moving);
            if moving {
                break;
            }
            let heading = if angle == 0xFF {
                context
                    .ways
                    .movers
                    .get(number)
                    .map_or(0, |mover| mover.heading)
            } else {
                angle
            };
            angle = heading;
            if let Some(mover) = context.ways.movers.get_mut(number) {
                start_curve(mover, heading, goal, context.data);
            }
            index += 1;
        }
        if index >= count {
            return 0;
        }
        let mut walking = 0u8;
        while index < count {
            let number = usize::from(list[index]);
            if let Some(mover) = context.ways.movers.get_mut(number) {
                if mover.over {
                    mover.moving = false;
                } else {
                    walking = walking.wrapping_add(1);
                }
            }
            index += 1;
        }
        return if walking == 0 { length } else { 0 };
    }
    if ways_begin(context.ways, &list, count) {
        for &number in list.iter().take(count) {
            if let Some(mover) = context.ways.movers.get_mut(usize::from(number)) {
                start_curve(mover, angle, goal, context.data);
            }
        }
        return 0;
    }
    if ways_are_over(context.ways, &list, count) {
        length
    } else {
        0
    }
}

/// `BattleGfxScriptCurveTo`: in a curve to the place that its operands give,
/// behind the angle to set out in.
pub fn battle_gfx_script_curve_to(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    battle_gfx_script_curve(
        context,
        part,
        operand(command, 1),
        Point {
            x: i16::from(operand(command, 2)),
            y: i16::from(operand(command, 3)),
        },
        4,
    )
}

/// `BattleGfxScriptCurveToMark`: in a curve to the marked point.
pub fn battle_gfx_script_curve_to_mark(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let goal = Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    };
    battle_gfx_script_curve(context, part, operand(command, 1), goal, 2)
}

/// `BattleGfxScriptCurveToPoint`: in a curve to a point named by its number.
pub fn battle_gfx_script_curve_to_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let goal = context.script_goal(part, operand(command, 2));
    battle_gfx_script_curve(context, part, operand(command, 1), goal, 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture, FIGHTERS};
    use crate::btlgfx::screen::BattleBounds;
    use crate::btlgfx::scripts::{ActionShow, PART_ACTOR, ScriptState};
    use crate::btlgfx::ways::{Mover, WaysState};
    use crate::data::tables::field::QUARTER_STEPS;

    #[test]
    fn shorter_turn_and_curves_start_and_end() {
        assert!(!battle_gfx_shorter_turn(10, 20));
        assert!(battle_gfx_shorter_turn(20, 10));
        assert!(!battle_gfx_shorter_turn(60, 80));
        assert!(!battle_gfx_shorter_turn(250, 10));
        assert!(battle_gfx_shorter_turn(10, 250));
        assert!(battle_gfx_shorter_turn(130, 64));

        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            heading: 50,
            ..Mover::default()
        };
        let mut figures = FigureMotionState::default();
        let pictures = [FigurePicture::default(); FIGHTERS];
        let fine = vec![0u8; 1024];
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        for line in quarter.iter_mut() {
            for slot in line.iter_mut() {
                *slot = 0;
            }
        }
        let facing = vec![0u8; 256];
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
            battle_gfx_script_curve_to(&mut context, PART_ACTOR, &[0, 0xFF, 30, 40]),
            0
        );
        let mover = context.ways.movers[0];
        assert!(mover.moving);
        assert_eq!(mover.motion, MotionKind::Curve);
        assert_eq!(mover.homing.angle, 50);
        assert_eq!(mover.goal, Point { x: 30, y: 40 });
        assert!(!mover.homing.straight);
        assert_eq!(
            battle_gfx_script_curve_to(&mut context, PART_ACTOR, &[0, 0xFF, 30, 40]),
            0
        );
        context.ways.movers[0].over = true;
        assert_eq!(
            battle_gfx_script_curve_to(&mut context, PART_ACTOR, &[0, 0xFF, 30, 40]),
            4
        );
        assert!(!context.ways.movers[0].moving);
    }
}

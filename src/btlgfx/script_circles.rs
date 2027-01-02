//! `script_circles.c`: the commands of animation scripts that send a figure
//! or an effect sprite round a point, on a circle or an ellipse.

use crate::btlgfx::figures::FIGHTERS;
use crate::btlgfx::script_context::ScriptContext;
use crate::btlgfx::script_straight_ways::{ways_are_over, ways_begin};
use crate::btlgfx::ways::{
    MOVER_FIGURES, MotionKind, Point, QUARTER_TURN, WaysState,
};

const OTHER_WAY: u8 = 0x80;
const OWN_HEADING: u8 = 0xFF;

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// The three operands that say how to go round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Round {
    radius: u8,
    angle: u8,
    quarters: u8,
}

fn read_round(command: &[u8], first: usize) -> Round {
    Round {
        radius: operand(command, first),
        angle: operand(command, first + 1),
        quarters: operand(command, first + 2),
    }
}

fn start_round(
    ways: &mut WaysState,
    number: usize,
    middle: Point,
    round: Round,
    motion: MotionKind,
) {
    const STEPS_MOST: u16 = 0xFFFF;
    let Some(mover) = ways.movers.get_mut(number) else {
        return;
    };
    let angle = if round.angle == OWN_HEADING {
        mover.heading
    } else {
        round.angle
    };
    if number < MOVER_FIGURES {
        mover.x = middle.x;
        mover.y = middle.y;
    }
    mover.circle.middle = middle;
    let speed = i32::from(mover.speed);
    let turn = if round.radius & OTHER_WAY != 0 {
        -speed
    } else {
        speed
    };
    mover.circle.turn = turn as i8;
    mover.circle.angle = angle.wrapping_sub(mover.circle.turn as u8);
    mover.circle.radius = round.radius & !OTHER_WAY;
    mover.circle.steps = if mover.speed != 0 {
        (i32::from(round.quarters) * i32::from(QUARTER_TURN) / i32::from(mover.speed)) as u16
    } else {
        STEPS_MOST
    };
    mover.step_countdown = 1;
    mover.motion = motion;
    mover.over = false;
    mover.moving = true;
}

fn battle_gfx_script_go_round(
    context: &mut ScriptContext<'_>,
    part: usize,
    middle: Point,
    round: Round,
    motion: MotionKind,
    length: u8,
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if part == crate::btlgfx::scripts::PART_TARGETS {
        // The original counted the targets that were done instead of those
        // that were not, so the command in practice went on in its second
        // frame while the targets were still going round.
        let mut under_way = false;
        let mut index = 0;
        while index < count {
            let number = usize::from(list[index]);
            if context
                .ways
                .movers
                .get(number)
                .is_some_and(|mover| mover.moving)
            {
                under_way = true;
                break;
            }
            start_round(context.ways, number, middle, round, motion);
            index += 1;
        }
        if !under_way {
            return 0;
        }
        let mut done = 0u8;
        for &number in list.iter().take(count) {
            if let Some(mover) = context.ways.movers.get_mut(usize::from(number))
                && mover.over
            {
                mover.moving = false;
                done = done.wrapping_add(1);
            }
        }
        return if done == 0 { length } else { 0 };
    }
    if ways_begin(context.ways, &list, count) {
        for &number in list.iter().take(count) {
            start_round(context.ways, usize::from(number), middle, round, motion);
        }
        return 0;
    }
    if ways_are_over(context.ways, &list, count) {
        length
    } else {
        0
    }
}

/// `BattleGfxScriptCirclePoint`: goes round a numbered point on a circle.
pub fn battle_gfx_script_circle_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let middle = context.script_goal(part, operand(command, 1));
    let round = read_round(command, 2);
    battle_gfx_script_go_round(context, part, middle, round, MotionKind::Circle, 5)
}

/// `BattleGfxScriptCircleMemory`: goes round the marked point on a circle.
pub fn battle_gfx_script_circle_memory(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let middle = Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    };
    let round = read_round(command, 1);
    battle_gfx_script_go_round(context, part, middle, round, MotionKind::Circle, 4)
}

/// `BattleGfxScriptEllipsePoint`: goes round a numbered point on an ellipse.
pub fn battle_gfx_script_ellipse_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let middle = context.script_goal(part, operand(command, 1));
    let round = read_round(command, 2);
    battle_gfx_script_go_round(context, part, middle, round, MotionKind::Ellipse, 5)
}

/// `BattleGfxScriptEllipseMemory`: goes round the marked point on an ellipse.
pub fn battle_gfx_script_ellipse_memory(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let middle = Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    };
    let round = read_round(command, 1);
    battle_gfx_script_go_round(context, part, middle, round, MotionKind::Ellipse, 4)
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
    fn circles_and_ellipses_round_the_marked_point() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        script.script.mark_x = 50;
        script.script.mark_y = 60;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            speed: 8,
            heading: 0,
            ..Mover::default()
        };
        let mut figures = FigureMotionState::default();
        let pictures = [FigurePicture::default(); FIGHTERS];
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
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
            battle_gfx_script_circle_memory(&mut context, PART_ACTOR, &[0, 0x8A, 64, 2]),
            0
        );
        let mover = context.ways.movers[0];
        assert!(mover.moving);
        assert_eq!(mover.motion, MotionKind::Circle);
        assert_eq!((mover.x, mover.y), (50, 60));
        assert_eq!(mover.circle.middle, Point { x: 50, y: 60 });
        assert_eq!(mover.circle.turn, -8);
        assert_eq!(mover.circle.radius, 10);
        assert_eq!(mover.circle.angle, 72);
        assert_eq!(mover.circle.steps, 16);
        context.ways.movers[0].over = true;
        assert_eq!(
            battle_gfx_script_ellipse_memory(&mut context, PART_ACTOR, &[0, 5, 0xFF, 1]),
            4
        );
        assert_eq!(
            battle_gfx_script_ellipse_memory(&mut context, PART_ACTOR, &[0, 5, 0xFF, 1]),
            0
        );
        let mover = context.ways.movers[0];
        assert_eq!(mover.motion, MotionKind::Ellipse);
        assert_eq!(mover.circle.turn, 8);
        assert_eq!(mover.circle.angle, 0u8.wrapping_sub(8));
        assert_eq!(mover.circle.radius, 5);
        assert_eq!(mover.circle.steps, 8);
    }
}

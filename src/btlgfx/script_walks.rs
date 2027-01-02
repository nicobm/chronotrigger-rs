//! `script_walks.c`: the commands of animation scripts that make a figure or
//! an effect sprite walk on in the direction it is heading.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureMotionState, FigurePicture,
};
use crate::btlgfx::fighter_boxes::{
    BoxesState, SQUARE_HOLE, SQUARE_WALL, battle_gfx_find_box, battle_gfx_touches_anybody,
    square_of,
};
use crate::btlgfx::numbers::{battle_gfx_facing_of, battle_gfx_sine_times};
use crate::btlgfx::script_straight_ways::{ways_are_over, ways_begin};
use crate::btlgfx::scripts::{PART_TARGETS, ScriptState};
use crate::btlgfx::ways::{
    Mover, MotionKind, Point, QUARTER_TURN, WaysData, WaysState, mover_place, MOVER_FIGURES,
};

const NO_END: u8 = 0xFF;
const AHEAD: i32 = 16;
const FIELD_DOTS: i32 = 256;

/// The state that the walk commands read and change.
pub struct WalkContext<'a> {
    pub script: &'a ScriptState,
    pub ways: &'a mut WaysState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub figures: &'a FigureMotionState,
    pub boxes: &'a mut BoxesState,
    pub setup: u8,
    pub data: &'a WaysData<'a>,
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn start_walk(mover: &mut Mover, steps: u8, data: &WaysData<'_>) {
    mover.walk_heading = mover.heading;
    mover.facing =
        battle_gfx_facing_of(mover.heading, data.facing_of_angle).unwrap_or_default();
    mover.from = mover_place(mover);
    mover.walked = 0;
    mover.steps_left = steps;
    mover.step_countdown = 1;
    mover.motion = MotionKind::Walk;
    mover.over = false;
    mover.moving = true;
}

fn set_out(
    ways: &mut WaysState,
    list: &[u8; FIGHTERS],
    count: usize,
    steps: u8,
    data: &WaysData<'_>,
) -> bool {
    if !ways_begin(ways, list, count) {
        return false;
    }
    for &number in list.iter().take(count) {
        if let Some(mover) = ways.movers.get_mut(usize::from(number)) {
            start_walk(mover, steps, data);
        }
    }
    true
}

fn is_way_closed(context: &WalkContext<'_>, number: usize) -> bool {
    let Some(mover) = context.ways.movers.get(number) else {
        return false;
    };
    let place = Point {
        x: (i32::from(mover.x)
            + i32::from(battle_gfx_sine_times(
                mover.walk_heading.wrapping_add(QUARTER_TURN),
                AHEAD,
                context.data.fine_sine_table,
            ))) as i16,
        y: (i32::from(mover.y)
            + i32::from(battle_gfx_sine_times(
                mover.walk_heading,
                AHEAD,
                context.data.fine_sine_table,
            ))) as i16,
    };
    let x = i32::from(place.x);
    let y = i32::from(place.y);
    if !(0..FIELD_DOTS).contains(&x) || !(0..FIELD_DOTS).contains(&y) {
        return number < MOVER_FIGURES;
    }
    let square = usize::from(square_of(place));
    context
        .boxes
        .ground_map
        .get(square)
        .is_some_and(|closed| closed & (SQUARE_WALL | SQUARE_HOLE) != 0)
}

fn battle_gfx_fighter_meets(context: &mut WalkContext<'_>, figure: usize) -> bool {
    let place = context
        .ways
        .figure_mover(figure)
        .map_or(Point::default(), mover_place);
    if let Some(slot) = context.boxes.box_places.get_mut(figure) {
        *slot = place;
    }
    battle_gfx_find_box(context.pictures, context.boxes, figure, context.setup);
    battle_gfx_touches_anybody(context.figures, context.boxes, figure) != FIGHTER_NONE
}

/// `BattleGfxScriptWalkOn`: walks on until the ground in front is closed or
/// the picture ends.
pub fn battle_gfx_script_walk_on(
    context: &mut WalkContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    if part == PART_TARGETS {
        // The original's second loop went on where the first stopped, at the
        // end of the list, so no target was counted as walking and the
        // command went on at once with the targets never marked as moving.
        let mut index = 0;
        while index < count {
            let figure = usize::from(list[index]);
            if context
                .ways
                .movers
                .get(figure)
                .is_some_and(|mover| mover.moving)
            {
                break;
            }
            if let Some(mover) = context.ways.movers.get_mut(figure) {
                start_walk(mover, NO_END, context.data);
                mover.moving = false;
            }
            index += 1;
        }
        let mut walking = 0u8;
        while index < count {
            let figure = usize::from(list[index]);
            let closed = is_way_closed(context, figure);
            let over = context
                .ways
                .movers
                .get(figure)
                .is_some_and(|mover| mover.over);
            if let Some(mover) = context.ways.movers.get_mut(figure) {
                if over || closed {
                    mover.moving = false;
                } else {
                    mover.moving = true;
                    walking = walking.wrapping_add(1);
                }
            }
            index += 1;
        }
        return if walking != 0 { 0 } else { 1 };
    }
    set_out(context.ways, &list, count, NO_END, context.data);
    let mut walking = false;
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        let closed = is_way_closed(context, figure);
        let moving = context
            .ways
            .movers
            .get(figure)
            .is_some_and(|mover| mover.moving && !mover.over && !closed);
        if let Some(mover) = context.ways.movers.get_mut(figure) {
            mover.moving = moving;
        }
        walking = walking || moving;
    }
    if walking { 0 } else { 1 }
}

/// `BattleGfxScriptWalkSteps`: walks the number of steps in the operand.
pub fn battle_gfx_script_walk_steps(
    context: &mut WalkContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    let steps = operand(command, 1);
    if part == PART_TARGETS {
        let mut index = 0;
        let mut under_way = false;
        while index < count {
            let figure = usize::from(list[index]);
            if context
                .ways
                .movers
                .get(figure)
                .is_some_and(|mover| mover.moving)
            {
                under_way = true;
                break;
            }
            if let Some(mover) = context.ways.movers.get_mut(figure) {
                start_walk(mover, steps, context.data);
                mover.moving = true;
            }
            index += 1;
        }
        let mut walking = true;
        if under_way {
            let mut not_over = 0u8;
            for &number in list.iter().take(count) {
                if let Some(mover) = context.ways.movers.get_mut(usize::from(number)) {
                    if mover.over {
                        mover.moving = false;
                    } else {
                        not_over = not_over.wrapping_add(1);
                    }
                }
            }
            walking = not_over != 0;
        }
        return if walking { 0 } else { 2 };
    }
    if set_out(
        context.ways,
        &list,
        count,
        steps,
        context.data,
    ) {
        return 0;
    }
    if ways_are_over(context.ways, &list, count) {
        2
    } else {
        0
    }
}

fn walks_free(context: &mut WalkContext<'_>, number: usize) -> bool {
    let Some(mover) = context.ways.movers.get(number).copied() else {
        return false;
    };
    if mover.over || is_way_closed(context, number) {
        return false;
    }
    if number < MOVER_FIGURES && battle_gfx_fighter_meets(context, number) {
        return false;
    }
    let Some(slot) = context.ways.movers.get_mut(number) else {
        return false;
    };
    slot.steps_left = slot.steps_left.wrapping_sub(1);
    slot.steps_left != 0
}

/// `BattleGfxScriptWalkStepsFree`: walks the number of steps in the operand,
/// stopping when the ground in front is closed or a figure would run into
/// somebody.
pub fn battle_gfx_script_walk_steps_free(
    context: &mut WalkContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    let steps = operand(command, 1);
    if part == PART_TARGETS {
        // The original's free walk of the targets started them all, then
        // lost its place in the list and never waited for them.
        let mut index = 0;
        while index < count {
            let figure = usize::from(list[index]);
            if context
                .ways
                .movers
                .get(figure)
                .is_some_and(|mover| mover.moving)
            {
                break;
            }
            if let Some(mover) = context.ways.movers.get_mut(figure) {
                start_walk(mover, steps, context.data);
                mover.moving = true;
            }
            index += 1;
        }
        loop {
            let listed = list.get(index).copied().unwrap_or(FIGHTER_NONE);
            if listed >= 0x80 {
                // WalkFreeDone: the count is always 0, so it goes on.
                return 2;
            }
            let figure = usize::from(listed);
            let over = context
                .ways
                .movers
                .get(figure)
                .is_some_and(|mover| mover.over);
            let closed = is_way_closed(context, figure);
            if !over && !closed {
                let touches = figure < MOVER_FIGURES
                    && battle_gfx_fighter_meets(context, figure);
                if !touches {
                    let left = context
                        .ways
                        .movers
                        .get(figure)
                        .map_or(0, |mover| mover.steps_left.wrapping_sub(1));
                    if let Some(mover) = context.ways.movers.get_mut(figure) {
                        mover.steps_left = left;
                    }
                    if left != 0 {
                        // The list place is overwritten with the answer (no
                        // one met, 0), and the done path goes on at once.
                        return 2;
                    }
                    if let Some(mover) = context.ways.movers.get_mut(figure) {
                        mover.moving = false;
                    }
                    index = 1;
                    continue;
                }
                // A meeting overwrote the list place with $80/$81, running
                // past the list in the original; stop safely here.
                if let Some(mover) = context.ways.movers.get_mut(figure) {
                    mover.moving = false;
                }
                return 2;
            }
            if let Some(mover) = context.ways.movers.get_mut(figure) {
                mover.moving = false;
            }
            index += 1;
        }
    }
    set_out(
        context.ways,
        &list,
        count,
        steps,
        context.data,
    );
    let mut walking = false;
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        let was_moving = context
            .ways
            .movers
            .get(figure)
            .is_some_and(|mover| mover.moving);
        let moving = was_moving && walks_free(context, figure);
        if let Some(mover) = context.ways.movers.get_mut(figure) {
            mover.moving = moving;
        }
        walking = walking || moving;
    }
    if walking { 0 } else { 2 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::scripts::{ActionShow, PART_ACTOR, ScriptState};
    use crate::data::tables::field::QUARTER_STEPS;

    fn fixture<'a>(
        script: &'a ScriptState,
        ways: &'a mut WaysState,
        pictures: &'a [FigurePicture; FIGHTERS],
        figures: &'a FigureMotionState,
        boxes: &'a mut BoxesState,
        data: &'a WaysData<'a>,
    ) -> WalkContext<'a> {
        WalkContext {
            script,
            ways,
            pictures,
            figures,
            boxes,
            setup: 0,
            data,
        }
    }

    #[test]
    fn walking_commands_start_count_and_stop() {
        let script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 100,
            y: 100,
            heading: 0,
            ..Mover::default()
        };
        let pictures = [FigurePicture::default(); FIGHTERS];
        let figures = FigureMotionState::default();
        let mut boxes = BoxesState::default();
        let mut fine = vec![0u8; 1024];
        for (index, slot) in fine.iter_mut().enumerate() {
            let angle = index / 4;
            *slot = if angle == 64 { 255 } else { 0 };
        }
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![3u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut context = fixture(
            &script,
            &mut ways,
            &pictures,
            &figures,
            &mut boxes,
            &data,
        );
        assert_eq!(
            battle_gfx_script_walk_steps(&mut context, PART_ACTOR, &[0, 3]),
            0
        );
        let mover = context.ways.movers[0];
        assert!(mover.moving);
        assert_eq!(mover.motion, MotionKind::Walk);
        assert_eq!(mover.walk_heading, 0);
        assert_eq!(mover.facing, crate::btlgfx::ways::Facing::Right);
        assert_eq!(mover.steps_left, 3);
        assert_eq!(mover.step_countdown, 1);
        assert_eq!(
            battle_gfx_script_walk_steps(&mut context, PART_ACTOR, &[0, 3]),
            0
        );
        context.ways.movers[0].over = true;
        assert_eq!(
            battle_gfx_script_walk_steps(&mut context, PART_ACTOR, &[0, 3]),
            2
        );
        assert!(!context.ways.movers[0].moving);

        context.ways.movers[0].over = false;
        context.ways.movers[0].moving = false;
        assert_eq!(
            battle_gfx_script_walk_steps_free(&mut context, PART_ACTOR, &[0, 2]),
            0
        );
        assert_eq!(context.ways.movers[0].steps_left, 1);
        assert_eq!(
            battle_gfx_script_walk_steps_free(&mut context, PART_ACTOR, &[0, 2]),
            2
        );
        assert_eq!(context.ways.movers[0].steps_left, 0);
        assert!(!context.ways.movers[0].moving);

        context.ways.movers[0].moving = false;
        assert_eq!(
            battle_gfx_script_walk_steps_free(&mut context, PART_ACTOR, &[0, 2]),
            0
        );
        context.boxes.ground_map[usize::from(square_of(Point { x: 116, y: 100 }))] = SQUARE_WALL;
        assert_eq!(
            battle_gfx_script_walk_steps_free(&mut context, PART_ACTOR, &[0, 2]),
            2
        );
        assert_eq!(
            battle_gfx_script_walk_steps_free(&mut context, PART_ACTOR, &[0, 2]),
            2
        );
        assert!(!context.ways.movers[0].moving);
        context.boxes.ground_map = [0; 256];
        context.ways.movers[0].x = 254;
        context.ways.movers[0].over = false;
        context.ways.movers[0].moving = false;
        assert_eq!(
            battle_gfx_script_walk_on(&mut context, PART_ACTOR, &[0]),
            1
        );
        assert!(!context.ways.movers[0].moving);
        context.ways.movers[0].x = 100;
        assert_eq!(
            battle_gfx_script_walk_on(&mut context, PART_ACTOR, &[0]),
            0
        );
        assert!(context.ways.movers[0].moving);
        assert_eq!(context.ways.movers[0].steps_left, 0xFF);
    }
}

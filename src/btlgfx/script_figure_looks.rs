//! `script_figure_looks.c`: the animation scripts' commands that change how
//! fighters look while they stand or move: trails, the shift up or down,
//! shaking, and before or behind which layers they are drawn.

use crate::btlgfx::figures::{
    FIGHTERS, FigureMotionState, FigurePicture, FigureShake, TRAIL_COPIES,
};
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{MotionKind, Point, WaysState};

/// The state that the figure-look commands read and change.
pub struct FigureLooksContext<'a> {
    pub script: &'a ScriptState,
    pub ways: &'a mut WaysState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub figures: &'a mut FigureMotionState,
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// `BattleGfxScriptAfterImages`: leaves a trail of four copies behind each
/// figure of the part.
pub fn battle_gfx_script_after_images(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    let delay = operand(command, 1);
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        let place = context
            .ways
            .figure_mover(figure)
            .map_or(Point::default(), |mover| Point {
                x: mover.x,
                y: mover.y,
            });
        if let Some(picture) = context.pictures.get_mut(figure) {
            picture.trail.on = true;
            picture.trail.delay = delay;
            picture.trail.countdown = 1;
            picture.trail.places = [place; TRAIL_COPIES];
        }
    }
    3
}

/// `BattleGfxScriptAfterImagesEnd`: ends the trail.
pub fn battle_gfx_script_after_images_end(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    for &number in list.iter().take(count) {
        if let Some(picture) = context.pictures.get_mut(usize::from(number)) {
            picture.trail.on = false;
        }
    }
    1
}

fn shift_to(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    goal: i8,
    step: i8,
    length: u8,
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    if count == 0 {
        return length;
    }
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        let Some(shift) = context.figures.shifts.y.get_mut(figure) else {
            continue;
        };
        if *shift == goal {
            return length;
        }
        *shift = shift.wrapping_add(step);
    }
    0
}

/// `BattleGfxScriptShiftDown`: draws a figure further up or down each frame
/// until it is so many dots from its place.
pub fn battle_gfx_script_shift_down(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    shift_to(
        context,
        part,
        operand(command, 1) as i8,
        operand(command, 2) as i8,
        3,
    )
}

/// `BattleGfxScriptShiftBack`: moves the shift back to nothing.
pub fn battle_gfx_script_shift_back(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    shift_to(context, part, 0, operand(command, 1) as i8, 2)
}

/// `BattleGfxScriptFigureMarkAdd`: passes a frame.
pub fn battle_gfx_script_figure_mark_add(
    _context: &mut FigureLooksContext<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    1
}

/// `BattleGfxScriptFigureMarkClear`: passes a frame.
pub fn battle_gfx_script_figure_mark_clear(
    _context: &mut FigureLooksContext<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    1
}

/// `BattleGfxScriptShake`: makes a figure, or all targets, shake to and fro
/// along the way they head.
pub fn battle_gfx_script_shake(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        if let Some(shake) = context.figures.shakes.get_mut(figure) {
            *shake = FigureShake {
                width: operand(command, 1),
                delay: operand(command, 2),
                frames: operand(command, 3).wrapping_add(1),
                countdown: 1,
                other_side: true,
            };
        }
        if let Some(mover) = context.ways.movers.get_mut(figure) {
            mover.step_delay = 1;
            mover.step_countdown = 1;
            mover.motion = MotionKind::Shake;
            mover.moving = true;
        }
    }
    4
}

/// `BattleGfxScriptSetPriority`: sets before which layers a figure, all
/// targets, or a sprite are drawn.
pub fn battle_gfx_script_set_priority(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let priority = (operand(command, 1) >> 4) & 3;
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    for &number in list.iter().take(count) {
        if let Some(picture) = context.pictures.get_mut(usize::from(number)) {
            picture.priority = priority;
        }
    }
    if ScriptState::part_is_sprite(part)
        && let Some(sprite) = context
            .figures
            .effect_sprites
            .get_mut(ScriptState::part_sprite(part))
    {
        sprite.priority = priority;
    }
    2
}

/// `BattleGfxScriptResetPriority`: sets the priority back to what it was
/// when the battle began.
pub fn battle_gfx_script_reset_priority(
    context: &mut FigureLooksContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    for &number in list.iter().take(count) {
        if let Some(picture) = context.pictures.get_mut(usize::from(number)) {
            picture.priority = picture.usual_priority;
        }
    }
    if ScriptState::part_is_sprite(part)
        && let Some(sprite) = context
            .figures
            .effect_sprites
            .get_mut(ScriptState::part_sprite(part))
    {
        sprite.priority = sprite.usual_priority;
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{ActionShow, PART_ACTOR, PART_TARGETS};
    use crate::btlgfx::ways::Mover;

    fn fixture() -> (ScriptState, WaysState, [FigurePicture; FIGHTERS], FigureMotionState) {
        let script = ScriptState {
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
            x: 80,
            y: 90,
            ..Mover::default()
        };
        (script, ways, [FigurePicture::default(); FIGHTERS], FigureMotionState::default())
    }

    #[test]
    fn trails_shifts_shakes_and_priorities_work() {
        let (script, mut ways, mut pictures, mut figures) = fixture();
        let mut context = FigureLooksContext {
            script: &script,
            ways: &mut ways,
            pictures: &mut pictures,
            figures: &mut figures,
        };
        assert_eq!(
            battle_gfx_script_after_images(&mut context, PART_ACTOR, &[0, 5, 9]),
            3
        );
        assert!(context.pictures[0].trail.on);
        assert_eq!(context.pictures[0].trail.delay, 5);
        assert_eq!(context.pictures[0].trail.countdown, 1);
        assert_eq!(context.pictures[0].trail.places[3], Point { x: 80, y: 90 });
        assert_eq!(
            battle_gfx_script_after_images_end(&mut context, PART_ACTOR, &[0]),
            1
        );
        assert!(!context.pictures[0].trail.on);
        context.figures.shifts.y[0] = 0;
        assert_eq!(
            battle_gfx_script_shift_down(&mut context, PART_ACTOR, &[0, 4, 2]),
            0
        );
        assert_eq!(context.figures.shifts.y[0], 2);
        assert_eq!(
            battle_gfx_script_shift_down(&mut context, PART_ACTOR, &[0, 4, 2]),
            0
        );
        assert_eq!(context.figures.shifts.y[0], 4);
        assert_eq!(
            battle_gfx_script_shift_down(&mut context, PART_ACTOR, &[0, 4, 2]),
            3
        );
        assert_eq!(context.figures.shifts.y[0], 4);
        assert_eq!(
            battle_gfx_script_shift_back(&mut context, PART_ACTOR, &[0, 0xFE]),
            0
        );
        assert_eq!(context.figures.shifts.y[0], 2);
        assert_eq!(
            battle_gfx_script_shift_back(&mut context, PART_ACTOR, &[0, 0xFE]),
            0
        );
        assert_eq!(context.figures.shifts.y[0], 0);
        assert_eq!(
            battle_gfx_script_shift_back(&mut context, PART_ACTOR, &[0, 0xFE]),
            2
        );
        assert_eq!(context.figures.shifts.y[0], 0);
        assert_eq!(
            battle_gfx_script_shake(&mut context, PART_ACTOR, &[0, 4, 2, 3]),
            4
        );
        let shake = context.figures.shakes[0];
        assert_eq!(shake.width, 4);
        assert_eq!(shake.delay, 2);
        assert_eq!(shake.frames, 4);
        assert_eq!(shake.countdown, 1);
        assert!(shake.other_side);
        assert_eq!(context.ways.movers[0].motion, MotionKind::Shake);
        assert!(context.ways.movers[0].moving);
        context.pictures[0].usual_priority = 2;
        context.pictures[0].priority = 3;
        assert_eq!(
            battle_gfx_script_set_priority(&mut context, PART_ACTOR, &[0, 0x10]),
            2
        );
        assert_eq!(context.pictures[0].priority, 1);
        assert_eq!(
            battle_gfx_script_reset_priority(&mut context, PART_ACTOR, &[0]),
            1
        );
        assert_eq!(context.pictures[0].priority, 2);
        context.figures.effect_sprites[1].usual_priority = 3;
        assert_eq!(
            battle_gfx_script_set_priority(&mut context, PART_TARGETS, &[0, 0x20]),
            2
        );
        assert_eq!(context.pictures[4].priority, 2);
        assert_eq!(
            battle_gfx_script_figure_mark_add(&mut context, 0, &[0]),
            1
        );
        assert_eq!(
            battle_gfx_script_figure_mark_clear(&mut context, 0, &[0]),
            1
        );
    }
}

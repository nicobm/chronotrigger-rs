//! `script_animations.c`: the animation scripts' commands that start a
//! figure's or a sprite's own animation, wait for it, show a single picture,
//! and set how fast somebody moves.

use crate::btlgfx::figures::{
    FIGHTERS, FigureMotionState, FigurePicture, Playing,
};
use crate::btlgfx::scripts::{PART_TARGETS, ScriptState};
use crate::btlgfx::ways::{FACING_NONE, WaysState};
use crate::data::tables::battle_gfx::{ActionFrameSet, SpeedStep};

/// The state that the animation commands read and change.
pub struct AnimationContext<'a> {
    pub script: &'a mut ScriptState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub figures: &'a mut FigureMotionState,
    pub ways: &'a mut WaysState,
    pub frame_sets: &'a [ActionFrameSet],
    pub speed_steps: &'a [SpeedStep],
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// `BattleGfxScriptStartAnimation`: starts an animation, by its number, for
/// whoever this part of the script is for.
fn start_animation(
    context: &mut AnimationContext<'_>,
    part: usize,
    number: u8,
    playing: Playing,
) {
    if ScriptState::part_is_sprite(part) {
        let frames_index = usize::from(context.script.action_look.frames);
        let index = usize::from(number);
        let (first, steps_a_facing) = if let Some(set) = context.frame_sets.get(frames_index) {
            (
                set.first.get(index).copied().unwrap_or(0),
                set.steps_a_facing.get(index).copied().unwrap_or(0),
            )
        } else {
            (0, 0)
        };
        let sprite_number = ScriptState::part_sprite(part);
        if let Some(sprite) = context.figures.effect_sprites.get_mut(sprite_number) {
            sprite.play.frames = first;
            sprite.play.steps_a_facing = steps_a_facing;
            sprite.play.playing = playing;
            sprite.play.frames_left = 0;
            sprite.play.step = 0xFF;
            sprite.play.facing_before = FACING_NONE;
        }
        return;
    }
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    for &figure in list.iter().take(count) {
        if let Some(picture) = context.pictures.get_mut(usize::from(figure)) {
            picture.play.pose = number;
            picture.play.playing = playing;
            picture.play.frames = 0;
            picture.play.step = 0xFF;
            picture.play.facing = FACING_NONE;
        }
    }
}

fn any_plays(pictures: &[FigurePicture; FIGHTERS], list: &[u8; FIGHTERS], count: usize) -> bool {
    list.iter().take(count).any(|&figure| {
        pictures
            .get(usize::from(figure))
            .is_some_and(|picture| picture.play.playing != Playing::Not)
    })
}

/// `BattleGfxScriptPlay`: starts an animation that goes on over and over.
pub fn battle_gfx_script_play(
    context: &mut AnimationContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    start_animation(context, part, operand(command, 1), Playing::On);
    context.script.script.run_on = true;
    2
}

fn play_sprite_once(context: &mut AnimationContext<'_>, part: usize, number: u8) -> u8 {
    let sprite_number = ScriptState::part_sprite(part);
    let Some(sprite) = context.figures.effect_sprites.get(sprite_number).copied() else {
        return 2;
    };
    if !sprite.play.once_begun {
        if let Some(slot) = context.figures.effect_sprites.get_mut(sprite_number) {
            slot.play.once_begun = true;
        }
        start_animation(context, part, number, Playing::Once);
        if let Some(slot) = context.figures.effect_sprites.get_mut(sprite_number) {
            slot.shown = true;
        }
        return 0;
    }
    if sprite.play.playing != Playing::Not {
        return 0;
    }
    if let Some(slot) = context.figures.effect_sprites.get_mut(sprite_number) {
        slot.play.once_begun = false;
        slot.shown = false;
    }
    2
}

/// `BattleGfxScriptPlayOnce`: plays an animation once and goes on when it is
/// over.
pub fn battle_gfx_script_play_once(
    context: &mut AnimationContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    if ScriptState::part_is_sprite(part) {
        return play_sprite_once(context, part, operand(command, 1));
    }
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    if count == 0 {
        return 2;
    }
    let first = usize::from(list[0]);
    let started = context
        .pictures
        .get(first)
        .is_some_and(|picture| picture.play.once_begun);
    if !started {
        if let Some(picture) = context.pictures.get_mut(first) {
            picture.play.once_begun = true;
        }
        start_animation(context, part, operand(command, 1), Playing::Once);
        return 0;
    }
    if any_plays(context.pictures, &list, count) {
        return 0;
    }
    if part != PART_TARGETS
        && let Some(picture) = context.pictures.get_mut(first)
    {
        picture.play.once_begun = false;
    }
    2
}

fn show_first_of_sprite(context: &mut AnimationContext<'_>, part: usize, number: u8) -> u8 {
    let sprite_number = ScriptState::part_sprite(part);
    let Some(sprite) = context.figures.effect_sprites.get(sprite_number).copied() else {
        return 2;
    };
    if !sprite.play.only_step {
        if let Some(slot) = context.figures.effect_sprites.get_mut(sprite_number) {
            slot.play.only_step = true;
        }
        start_animation(context, part, number, Playing::Once);
        return 0;
    }
    if sprite.play.playing != Playing::Not {
        return 0;
    }
    if let Some(slot) = context.figures.effect_sprites.get_mut(sprite_number) {
        slot.play.only_step = false;
    }
    2
}

/// `BattleGfxScriptShowFirst`: shows the first picture of an animation and
/// stays with it.
pub fn battle_gfx_script_show_first(
    context: &mut AnimationContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    if ScriptState::part_is_sprite(part) {
        return show_first_of_sprite(context, part, operand(command, 1));
    }
    let mut list = [0u8; FIGHTERS];
    if context.script.script_figures(part, &mut list) == 0 {
        return 2;
    }
    let first = usize::from(list[0]);
    let only_step = context.pictures.get(first).map_or(0, |picture| picture.play.only_step);
    if only_step == 0 {
        if let Some(picture) = context.pictures.get_mut(first) {
            picture.play.only_step = 1;
        }
        start_animation(context, part, operand(command, 1), Playing::Once);
        return 0;
    }
    if context
        .pictures
        .get(first)
        .is_some_and(|picture| picture.play.playing != Playing::Not)
    {
        return 0;
    }
    if let Some(picture) = context.pictures.get_mut(first) {
        picture.play.only_step = 0;
    }
    2
}

/// `BattleGfxScriptShowStep`: shows one step of an animation and stays with
/// it.
pub fn battle_gfx_script_show_step(
    context: &mut AnimationContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    if ScriptState::part_is_sprite(part) {
        let sprite_number = ScriptState::part_sprite(part);
        let only_step = context
            .figures
            .effect_sprites
            .get(sprite_number)
            .is_some_and(|sprite| sprite.play.only_step);
        if !only_step {
            if let Some(sprite) = context.figures.effect_sprites.get_mut(sprite_number) {
                sprite.play.only_step = operand(command, 2) != 0;
            }
            return battle_gfx_script_play(context, part, command);
        }
        let playing = context
            .figures
            .effect_sprites
            .get(sprite_number)
            .is_some_and(|sprite| sprite.play.playing != Playing::Not);
        if playing {
            return 0;
        }
        if let Some(sprite) = context.figures.effect_sprites.get_mut(sprite_number) {
            sprite.play.only_step = false;
        }
        return 3;
    }
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    if count == 0 {
        return 3;
    }
    let first = usize::from(list[0]);
    let only_step = context.pictures.get(first).map_or(0, |picture| picture.play.only_step);
    if only_step == 0 {
        if let Some(picture) = context.pictures.get_mut(first) {
            picture.play.only_step = operand(command, 2);
        }
        start_animation(context, part, operand(command, 1), Playing::Once);
        return 0;
    }
    if any_plays(context.pictures, &list, count) {
        return 0;
    }
    if part != PART_TARGETS
        && let Some(picture) = context.pictures.get_mut(first)
    {
        picture.play.only_step = 0;
    }
    3
}

/// `BattleGfxScriptOwnSpeed`: a figure, or all targets, move at their own
/// speed again.
pub fn battle_gfx_script_own_speed(
    context: &mut AnimationContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        let speed = context.figures.usual_speed[figure];
        let delay = context.figures.usual_delay[figure];
        if let Some(mover) = context.ways.movers.get_mut(figure) {
            mover.speed = speed;
            mover.step_delay = delay;
        }
    }
    1
}

/// `BattleGfxScriptSpeed`: one of the eight speeds, slow to fast.
pub fn battle_gfx_script_speed(
    context: &mut AnimationContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_SPEED: u8 = 0x08;
    let index = usize::from(operand(command, 0).wrapping_sub(FIRST_SPEED));
    let Some(speed) = context.speed_steps.get(index).copied() else {
        return 1;
    };
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    for &number in list.iter().take(count) {
        if let Some(mover) = context.ways.movers.get_mut(usize::from(number)) {
            mover.speed = speed.dots;
            mover.step_delay = speed.delay;
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{ActionLook, ActionShow, PART_ACTOR, PART_SPRITES};
    use crate::btlgfx::ways::Mover;

    fn frame_set() -> ActionFrameSet {
        let mut set = ActionFrameSet::default();
        set.first[1] = 12;
        set.steps_a_facing[1] = 5;
        set
    }

    #[test]
    fn play_once_show_and_speeds_update_figures_and_sprites() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                helpers: [1, 2],
                targets: [3, 4, crate::btlgfx::figures::FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ..ActionShow::default()
            },
            action_look: ActionLook {
                frames: 0,
                ..ActionLook::default()
            },
            ..ScriptState::default()
        };
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        let mut figures = FigureMotionState::default();
        figures.usual_speed[0] = 5;
        figures.usual_delay[0] = 2;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            speed: 1,
            step_delay: 9,
            ..Mover::default()
        };
        let sets = vec![frame_set()];
        let speeds = vec![
            SpeedStep { dots: 1, delay: 1 },
            SpeedStep { dots: 2, delay: 2 },
            SpeedStep { dots: 3, delay: 3 },
            SpeedStep { dots: 4, delay: 4 },
            SpeedStep { dots: 5, delay: 5 },
            SpeedStep { dots: 6, delay: 6 },
            SpeedStep { dots: 7, delay: 7 },
            SpeedStep { dots: 8, delay: 8 },
        ];
        let mut context = AnimationContext {
            script: &mut script,
            pictures: &mut pictures,
            figures: &mut figures,
            ways: &mut ways,
            frame_sets: &sets,
            speed_steps: &speeds,
        };
        assert_eq!(
            battle_gfx_script_play(&mut context, PART_ACTOR, &[0, 3]),
            2
        );
        assert!(context.script.script.run_on);
        let play = context.pictures[0].play;
        assert_eq!(play.playing, Playing::On);
        assert_eq!(play.pose, 3);
        assert_eq!(play.step, 0xFF);
        assert_eq!(play.frames, 0);
        assert_eq!(play.facing, FACING_NONE);

        context.script.script.run_on = false;
        assert_eq!(
            battle_gfx_script_play_once(&mut context, PART_ACTOR, &[0, 2]),
            0
        );
        assert!(context.pictures[0].play.once_begun);
        assert_eq!(context.pictures[0].play.playing, Playing::Once);
        assert_eq!(
            battle_gfx_script_play_once(&mut context, PART_ACTOR, &[0, 2]),
            0
        );
        context.pictures[0].play.playing = Playing::Not;
        assert_eq!(
            battle_gfx_script_play_once(&mut context, PART_ACTOR, &[0, 2]),
            2
        );
        assert!(!context.pictures[0].play.once_begun);

        assert_eq!(
            battle_gfx_script_show_first(&mut context, PART_ACTOR, &[0, 1]),
            0
        );
        assert_eq!(context.pictures[0].play.only_step, 1);
        assert_eq!(context.pictures[0].play.playing, Playing::Once);
        assert_eq!(
            battle_gfx_script_show_first(&mut context, PART_ACTOR, &[0, 1]),
            0
        );
        context.pictures[0].play.playing = Playing::Not;
        assert_eq!(
            battle_gfx_script_show_first(&mut context, PART_ACTOR, &[0, 1]),
            2
        );
        assert_eq!(context.pictures[0].play.only_step, 0);

        assert_eq!(
            battle_gfx_script_show_step(&mut context, PART_ACTOR, &[0, 1, 2]),
            0
        );
        assert_eq!(context.pictures[0].play.only_step, 2);
        assert_eq!(
            battle_gfx_script_show_step(&mut context, PART_ACTOR, &[0, 1, 2]),
            0
        );
        context.pictures[0].play.playing = Playing::Not;
        assert_eq!(
            battle_gfx_script_show_step(&mut context, PART_ACTOR, &[0, 1, 2]),
            3
        );
        assert_eq!(context.pictures[0].play.only_step, 0);

        context.ways.movers[0].speed = 1;
        context.ways.movers[0].step_delay = 9;
        assert_eq!(
            battle_gfx_script_own_speed(&mut context, PART_ACTOR, &[0]),
            1
        );
        assert_eq!((context.ways.movers[0].speed, context.ways.movers[0].step_delay), (5, 2));
        assert_eq!(
            battle_gfx_script_speed(&mut context, PART_ACTOR, &[0x0A]),
            1
        );
        assert_eq!((context.ways.movers[0].speed, context.ways.movers[0].step_delay), (3, 3));

        assert_eq!(
            battle_gfx_script_play_once(&mut context, PART_SPRITES + 1, &[0, 1]),
            0
        );
        let sprite = context.figures.effect_sprites[1];
        assert!(sprite.shown);
        assert_eq!(sprite.play.frames, 12);
        assert_eq!(sprite.play.steps_a_facing, 5);
        assert_eq!(sprite.play.playing, Playing::Once);
        assert_eq!(sprite.play.step, 0xFF);
        assert_eq!(sprite.play.facing_before, FACING_NONE);
        assert_eq!(
            battle_gfx_script_play_once(&mut context, PART_SPRITES + 1, &[0, 1]),
            0
        );
        context.figures.effect_sprites[1].play.playing = Playing::Not;
        assert_eq!(
            battle_gfx_script_play_once(&mut context, PART_SPRITES + 1, &[0, 1]),
            2
        );
        assert!(!context.figures.effect_sprites[1].shown);
        assert!(!context.figures.effect_sprites[1].play.once_begun);
        assert_eq!(
            battle_gfx_script_show_step(&mut context, PART_SPRITES + 2, &[0, 1, 1]),
            2
        );
        assert!(context.figures.effect_sprites[2].play.only_step);
        assert_eq!(context.figures.effect_sprites[2].play.playing, Playing::On);
        assert_eq!(
            battle_gfx_script_show_step(&mut context, PART_SPRITES + 2, &[0, 1, 1]),
            0
        );
        context.figures.effect_sprites[2].play.playing = Playing::Not;
        assert_eq!(
            battle_gfx_script_show_step(&mut context, PART_SPRITES + 2, &[0, 1, 1]),
            3
        );
        assert!(!context.figures.effect_sprites[2].play.only_step);
    }
}

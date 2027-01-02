//! `effect_colours_and_parts.c`: an action's moving colours and its effect
//! sprites: each frame they go on to the next entry of their lists.

use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::art::PALETTE_ACTION;
use crate::btlgfx::figures::{EffectSprite, Playing};
use crate::btlgfx::scripts::{ActionLook, COLOUR_LOOPS, ColourLoop};
use crate::btlgfx::ways::{MOVER_SPRITES, WaysState};
use crate::data::tables::battle_gfx::{ActionColour, ActionFrame, LAYOUTS_IN_SET};

const LINE_COLOURS: usize = 16;
const LARGE_SET: usize = 7;
const SMALL_SET: usize = 3;

fn write_action_colours(set: &[u16], first: usize, shown_colours: &mut [u16; 256]) {
    // The original wrote all the colours of the set from the chosen quarter
    // on, without stopping at the end of the action's line: seven colours
    // begun in the last quarter run on into the first line of the enemies.
    for (offset, &colour) in set.iter().enumerate() {
        let at = first + offset;
        if let Some(slot) = shown_colours.get_mut(
            SPRITE_COLOURS + usize::from(PALETTE_ACTION) * LINE_COLOURS + at,
        ) {
            *slot = colour;
        }
    }
}

/// `BattleGfxShowActionColour`: writes a step of the action's list of
/// colours into the action's sprite palette line.
pub fn battle_gfx_show_action_colour(
    action_look: &ActionLook,
    action_colours: &[ActionColour],
    effect_large_colours: &[[u16; LARGE_SET]],
    effect_small_colours: &[[u16; SMALL_SET]],
    step: u8,
    shown_colours: &mut [u16; 256],
) {
    let index = usize::from(action_look.colour_list) + usize::from(step);
    let Some(colour) = action_colours.get(index) else {
        return;
    };
    let first = usize::from(colour.quarter) + 1;
    if colour.large {
        if let Some(set) = effect_large_colours.get(usize::from(colour.set)) {
            write_action_colours(&set[..], first, shown_colours);
        }
    } else if let Some(set) = effect_small_colours.get(usize::from(colour.set)) {
        write_action_colours(&set[..], first, shown_colours);
    }
}

/// `BattleGfxStepColourLoops`: runs the up to four colour loops of an
/// action, going on to the next step when its time is over.
#[allow(clippy::too_many_arguments)]
pub fn battle_gfx_step_colour_loops(
    colour_loops: &mut [ColourLoop; COLOUR_LOOPS],
    action_look: &ActionLook,
    action_colours: &[ActionColour],
    effect_large_colours: &[[u16; LARGE_SET]],
    effect_small_colours: &[[u16; SMALL_SET]],
    shown_colours: &mut [u16; 256],
) {
    for loop_state in colour_loops.iter_mut() {
        if !loop_state.on {
            continue;
        }
        loop_state.countdown = loop_state.countdown.wrapping_sub(1);
        if loop_state.countdown != 0 {
            continue;
        }
        loop_state.countdown = loop_state.period;
        loop_state.step = loop_state.step.wrapping_add(1);
        let mut step = loop_state.first.wrapping_add(loop_state.step);
        if step > loop_state.last {
            loop_state.step = 0;
            step = loop_state.first;
        }
        battle_gfx_show_action_colour(
            action_look,
            action_colours,
            effect_large_colours,
            effect_small_colours,
            step,
            shown_colours,
        );
    }
}

fn battle_gfx_next_part_picture(
    number: usize,
    sprites: &mut [EffectSprite; MOVER_SPRITES],
    ways: &WaysState,
    action_frames: &[ActionFrame],
) {
    let Some(sprite) = sprites.get_mut(number) else {
        return;
    };
    let Some(mover) = ways.sprite_mover(number) else {
        return;
    };
    sprite.play.step = sprite.play.step.wrapping_add(1);
    if sprite.play.step == 0 && sprite.play.only_step {
        sprite.play.playing = Playing::Not;
    }
    let index = sprite
        .play
        .frames
        .wrapping_add(u32::from(mover.facing as u8) * u32::from(sprite.play.steps_a_facing))
        .wrapping_add(u32::from(sprite.play.step));
    let Some(frame) = action_frames.get(index as usize).copied() else {
        return;
    };
    sprite.play.frames_left = frame.frames;
    sprite.shift_x = i16::from(frame.x);
    sprite.shift_y = i16::from(frame.y);
    sprite.picture = frame.picture.wrapping_add(if frame.single {
        LAYOUTS_IN_SET as u8
    } else {
        0
    });
    if frame.mark != 0 {
        if sprite.play.playing == Playing::On {
            sprite.play.step = 0xFF;
        } else {
            sprite.play.playing = Playing::Not;
        }
    }
}

/// `BattleGfxStepParts`: counts the time of the eight effect sprites'
/// pictures down and gives those whose time is over their next.
pub fn battle_gfx_step_parts(
    sprites: &mut [EffectSprite; MOVER_SPRITES],
    ways: &WaysState,
    action_frames: &[ActionFrame],
) {
    for number in 0..MOVER_SPRITES {
        if let Some(sprite) = sprites.get_mut(number) {
            if sprite.play.playing != Playing::Not && sprite.play.frames_left != 0 {
                sprite.play.frames_left -= 1;
            }
            if sprite.play.playing != Playing::Not && sprite.play.frames_left == 0 {
                battle_gfx_next_part_picture(number, sprites, ways, action_frames);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::{Facing, Mover};

    fn tables() -> (Vec<ActionColour>, Vec<[u16; 7]>, Vec<[u16; 3]>) {
        let colours = vec![
            ActionColour {
                set: 1,
                quarter: 0,
                large: true,
                unused: 0,
            },
            ActionColour {
                set: 2,
                quarter: 4,
                large: false,
                unused: 0,
            },
        ];
        let mut large = vec![[0u16; 7]; 4];
        for (index, slot) in large[1].iter_mut().enumerate() {
            *slot = 100 + index as u16;
        }
        let mut small = vec![[0u16; 3]; 4];
        for (index, slot) in small[2].iter_mut().enumerate() {
            *slot = 200 + index as u16;
        }
        (colours, large, small)
    }

    #[test]
    fn action_colours_fill_sprite_lines_and_step_loops() {
        let (colours, large, small) = tables();
        let look = ActionLook {
            colour_list: 0,
            ..ActionLook::default()
        };
        let mut shown = [0u16; 256];
        battle_gfx_show_action_colour(&look, &colours, &large, &small, 0, &mut shown);
        assert_eq!(shown[SPRITE_COLOURS + 1], 100);
        assert_eq!(shown[SPRITE_COLOURS + 7], 106);
        assert_eq!(shown[SPRITE_COLOURS + 8], 0);
        // Seven colours starting in the last quarter (first colour 13) spill
        // into the first line of the enemies in the original.
        let last_quarter = ActionColour {
            set: 1,
            quarter: 12,
            large: true,
            unused: 0,
        };
        let last_colours = [last_quarter];
        let last_look = ActionLook {
            colour_list: 0,
            ..ActionLook::default()
        };
        let mut spilled = [0u16; 256];
        battle_gfx_show_action_colour(&last_look, &last_colours, &large, &small, 0, &mut spilled);
        assert_eq!(spilled[SPRITE_COLOURS + 13], 100);
        assert_eq!(spilled[SPRITE_COLOURS + 15], 102);
        assert_eq!(spilled[SPRITE_COLOURS + 16], 103);
        assert_eq!(spilled[SPRITE_COLOURS + 19], 106);
        battle_gfx_show_action_colour(&look, &colours, &large, &small, 1, &mut shown);
        assert_eq!(shown[SPRITE_COLOURS + 5], 200);
        assert_eq!(shown[SPRITE_COLOURS + 7], 202);
        let mut loops = [ColourLoop::default(); COLOUR_LOOPS];
        loops[0] = ColourLoop {
            on: true,
            step: 0xFF,
            countdown: 2,
            period: 1,
            first: 0,
            last: 1,
        };
        shown = [0u16; 256];
        battle_gfx_step_colour_loops(&mut loops, &look, &colours, &large, &small, &mut shown);
        assert_eq!(loops[0].countdown, 1);
        assert_eq!(shown[SPRITE_COLOURS + 1], 0);
        battle_gfx_step_colour_loops(&mut loops, &look, &colours, &large, &small, &mut shown);
        assert_eq!(loops[0].step, 0);
        assert_eq!(shown[SPRITE_COLOURS + 1], 100);
        battle_gfx_step_colour_loops(&mut loops, &look, &colours, &large, &small, &mut shown);
        assert_eq!(loops[0].step, 1);
        assert_eq!(shown[SPRITE_COLOURS + 5], 200);
        battle_gfx_step_colour_loops(&mut loops, &look, &colours, &large, &small, &mut shown);
        assert_eq!(loops[0].step, 0);
        assert_eq!(loops[0].countdown, 1);
        loops[0].on = false;
        battle_gfx_step_colour_loops(&mut loops, &look, &colours, &large, &small, &mut shown);
        assert_eq!(loops[0].countdown, 1);
    }

    #[test]
    fn effect_frames_advance_and_stop_or_repeat_at_marks() {
        let frames = vec![
            ActionFrame {
                picture: 3,
                x: -2,
                y: 4,
                frames: 2,
                single: false,
                mark: 0,
            },
            ActionFrame {
                picture: 1,
                x: 5,
                y: -6,
                frames: 1,
                single: true,
                mark: 1,
            },
        ];
        let mut ways = WaysState::default();
        ways.movers[crate::btlgfx::ways::MOVER_FIGURES] = Mover {
            facing: Facing::Down,
            ..Mover::default()
        };
        let mut sprites = [EffectSprite::default(); MOVER_SPRITES];
        sprites[0].play.playing = Playing::On;
        sprites[0].play.step = 0xFF;
        sprites[0].play.frames_left = 1;
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.step, 0);
        assert_eq!(sprites[0].play.frames_left, 2);
        assert_eq!((sprites[0].picture, sprites[0].shift_x, sprites[0].shift_y), (3, -2, 4));
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.frames_left, 1);
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.step, 0xFF);
        assert_eq!(sprites[0].picture, 1 + LAYOUTS_IN_SET as u8);
        assert_eq!(sprites[0].play.playing, Playing::On);
        assert_eq!(sprites[0].play.frames_left, 1);
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.step, 0);
        assert_eq!(sprites[0].play.frames_left, 2);
        sprites[0].play.playing = Playing::Once;
        sprites[0].play.step = 0;
        sprites[0].play.frames_left = 0;
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.step, 1);
        assert_eq!(sprites[0].play.playing, Playing::Not);
        sprites[0].play.playing = Playing::On;
        sprites[0].play.only_step = true;
        sprites[0].play.step = 0;
        sprites[0].play.frames_left = 1;
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.step, 0xFF);
        battle_gfx_step_parts(&mut sprites, &ways, &frames);
        assert_eq!(sprites[0].play.step, 0);
        assert_eq!(sprites[0].play.playing, Playing::Not);
    }
}

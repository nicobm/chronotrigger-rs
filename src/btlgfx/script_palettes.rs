//! `script_palettes.c`: the animation scripts' commands that change colours:
//! those of the action's own sprites, and those of fighters who take on an
//! effect's colours, flicker in them, or have them run over their bodies.

use crate::btlgfx::art::PALETTE_ROUND;
use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::effect_colours_and_parts::battle_gfx_show_action_colour;
use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureMotionState, FigurePicture,
};
use crate::btlgfx::scripts::{ColourLoop, PART_TARGETS, ScriptState};
use crate::data::tables::battle_gfx::ActionColour;

const ROW_COLOURS: usize = 16;
const WHITE: u16 = 0x7FFF;

/// The state that the palette commands read and change.
pub struct PaletteContext<'a> {
    pub script: &'a mut ScriptState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub figures: &'a mut FigureMotionState,
    pub shown_colours: &'a mut [u16; 256],
    pub screen_colours: &'a [u16; 256],
    pub action_colours: &'a [ActionColour],
    pub effect_small_colours: &'a [[u16; 3]],
    pub effect_large_colours: &'a [[u16; 7]],
    pub fighter_effect_colours: &'a [[u16; 12]],
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn is_enemy(fighter: u8) -> bool {
    fighter >= crate::btlgfx::figures::FIRST_ENEMY as u8 && fighter < FIGHTERS as u8
}

/// `BattleGfxScriptColours`: puts new colours into the action's sprite line.
pub fn battle_gfx_script_colours(
    context: &mut PaletteContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    let look = context.script.action_look;
    battle_gfx_show_action_colour(
        &look,
        context.action_colours,
        context.effect_large_colours,
        context.effect_small_colours,
        operand(command, 1),
        context.shown_colours,
    );
    context.script.script.run_on = true;
    2
}

/// `BattleGfxScriptStartColourLoop`: starts one of the four colour loops.
pub fn battle_gfx_script_start_colour_loop(
    context: &mut PaletteContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_START: u8 = 0x61;
    let index = usize::from(operand(command, 0).wrapping_sub(FIRST_START));
    if let Some(loop_state) = context.script.colour_loops.get_mut(index) {
        *loop_state = ColourLoop {
            on: true,
            step: 0xFF,
            countdown: 1,
            period: operand(command, 1),
            first: operand(command, 2),
            last: operand(command, 3),
        };
    }
    context.script.script.run_on = true;
    4
}

/// `BattleGfxScriptStopColourLoop`: stops one of the loops.
pub fn battle_gfx_script_stop_colour_loop(
    context: &mut PaletteContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_STOP: u8 = 0x65;
    let index = usize::from(operand(command, 0).wrapping_sub(FIRST_STOP));
    if let Some(loop_state) = context.script.colour_loops.get_mut(index) {
        loop_state.on = false;
    }
    context.script.script.run_on = true;
    1
}

fn coloured_figures(script: &ScriptState, part: usize, list: &mut [u8; FIGHTERS]) -> usize {
    script.script_figures(part.min(PART_TARGETS), list)
}

fn colour_special_enemy(
    shown_colours: &mut [u16; 256],
    special_first_colour: u8,
    set: &[u16; 12],
) {
    for (n, at) in (usize::from(special_first_colour)..SPRITE_COLOURS).enumerate() {
        if let Some(slot) = shown_colours.get_mut(at) {
            *slot = set[n % set.len()];
        }
    }
}

fn take_effect_colours(context: &mut PaletteContext<'_>, part: usize, set: u8) {
    const FIRST: usize = SPRITE_COLOURS + PALETTE_ROUND as usize * ROW_COLOURS + 1;
    let mut list = [0u8; FIGHTERS];
    let count = coloured_figures(context.script, part, &mut list);
    let mut special = false;
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        if let Some(picture) = context.pictures.get_mut(figure) {
            picture.palette = PALETTE_ROUND;
            special |= context.figures.special_enemy.kind != 0
                && picture.part_of_special_enemy;
        }
    }
    let colours = context
        .fighter_effect_colours
        .get(usize::from(set))
        .copied()
        .unwrap_or([0; 12]);
    for n in 0..ROW_COLOURS - 1 {
        if let Some(slot) = context.shown_colours.get_mut(FIRST + n) {
            *slot = colours.get(n).copied().unwrap_or(WHITE);
        }
    }
    if special {
        colour_special_enemy(
            context.shown_colours,
            context.figures.special_enemy.first_colour,
            &colours,
        );
    }
}

fn give_colours_back(context: &mut PaletteContext<'_>, part: usize) {
    let mut list = [0u8; FIGHTERS];
    let count = coloured_figures(context.script, part, &mut list);
    for &number in list.iter().take(count) {
        if let Some(picture) = context.pictures.get_mut(usize::from(number)) {
            picture.palette = picture.usual_palette;
        }
    }
    if part < PART_TARGETS
        && count != 0
        && is_enemy(list[0])
        && context.figures.special_enemy.kind != 0
    {
        let first = usize::from(context.figures.special_enemy.first_colour);
        for at in first..SPRITE_COLOURS {
            if let (Some(shown), Some(&screen)) =
                (context.shown_colours.get_mut(at), context.screen_colours.get(at))
            {
                *shown = screen;
            }
        }
    }
}

/// `BattleGfxScriptColourFighters`: draws a fighter, or all targets, in a
/// set of colours of the effect.
pub fn battle_gfx_script_colour_fighters(
    context: &mut PaletteContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    take_effect_colours(context, part, operand(command, 1));
    context.script.script.run_on = true;
    2
}

/// `BattleGfxScriptOwnColours`: draws a fighter, or all targets, in their own
/// colours again.
pub fn battle_gfx_script_own_colours(
    context: &mut PaletteContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    give_colours_back(context, part);
    1
}

/// `BattleGfxScriptStartColourRound`: lets the effect's colours go round.
pub fn battle_gfx_script_start_colour_round(
    context: &mut PaletteContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    context.figures.colour_round.on = true;
    context.figures.colour_round.period = operand(command, 1);
    context.figures.colour_round.countdown = 1;
    if context.figures.special_enemy.kind != 0 {
        for n in 0..FIGHTERS {
            let target = context
                .script
                .action_show
                .targets
                .get(n)
                .copied()
                .unwrap_or(FIGHTER_NONE);
            if target == FIGHTER_NONE {
                break;
            }
            if let Some(picture) = context.pictures.get(usize::from(target))
                && picture.part_of_special_enemy
                && picture.palette == PALETTE_ROUND
            {
                context.figures.colour_round.background_too = true;
            }
        }
    }
    2
}

/// `BattleGfxScriptFlicker`: lets a fighter, or all targets, change to and
/// fro between their own colours and a set of the effect's.
pub fn battle_gfx_script_flicker(
    context: &mut PaletteContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    const LENGTH: u8 = 3;
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    if context.script.script.variables[0] == 0 {
        give_colours_back(context, part);
        return LENGTH;
    }
    if ScriptState::part_is_sprite(part) {
        return LENGTH;
    }
    let mut toggled = None;
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        let Some(picture) = context.pictures.get_mut(figure) else {
            continue;
        };
        if picture.flicker_countdown != 0 {
            picture.flicker_countdown -= 1;
            continue;
        }
        picture.flicker_countdown = operand(command, 2);
        picture.flicker_other = !picture.flicker_other;
        toggled = Some(picture.flicker_other);
        break;
    }
    match toggled {
        Some(true) => {
            take_effect_colours(context, part, operand(command, 1));
            context.script.script.run_on = true;
        }
        Some(false) => give_colours_back(context, part),
        None => {}
    }
    0
}

/// `BattleGfxScriptStopColourRound`: stops the going round of the effect's
/// colours.
pub fn battle_gfx_script_stop_colour_round(
    context: &mut PaletteContext<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    context.figures.colour_round.on = false;
    context.figures.colour_round.background_too = false;
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{
        ActionLook, ActionShow, PART_ACTOR, PART_FIRST_TARGET, PART_HELPER_1, PART_TARGETS,
    };
    use crate::data::tables::battle_gfx::ActionColour;

    #[test]
    fn action_colours_loops_fighter_colours_and_flicker_work() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                helpers: [1, 2],
                targets: [3, 4, FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ..ActionShow::default()
            },
            action_look: ActionLook {
                colour_list: 0,
                ..ActionLook::default()
            },
            ..ScriptState::default()
        };
        script.script.variables[0] = 1;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        for picture in pictures.iter_mut() {
            picture.usual_palette = 2;
        }
        pictures[3].part_of_special_enemy = true;
        let mut figures = FigureMotionState::default();
        figures.special_enemy.kind = 1;
        figures.special_enemy.first_colour = 100;
        let mut shown = [0u16; 256];
        for (index, slot) in shown.iter_mut().enumerate() {
            *slot = index as u16;
        }
        let screen = shown;
        let colours = vec![ActionColour {
            set: 0,
            quarter: 0,
            large: true,
            unused: 0,
        }];
        let large = vec![[0u16; 7]; 1];
        let small = vec![[0u16; 3]; 1];
        let fighter_colours = vec![[10u16, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]; 2];
        let mut context = PaletteContext {
            script: &mut script,
            pictures: &mut pictures,
            figures: &mut figures,
            shown_colours: &mut shown,
            screen_colours: &screen,
            action_colours: &colours,
            effect_small_colours: &small,
            effect_large_colours: &large,
            fighter_effect_colours: &fighter_colours,
        };
        assert_eq!(
            battle_gfx_script_colours(&mut context, PART_ACTOR, &[0, 0]),
            2
        );
        assert!(context.script.script.run_on);
        assert_eq!(
            battle_gfx_script_start_colour_loop(&mut context, 0, &[0x62, 4, 1, 3]),
            4
        );
        let loop_state = context.script.colour_loops[1];
        assert!(loop_state.on);
        assert_eq!(loop_state.step, 0xFF);
        assert_eq!(loop_state.countdown, 1);
        assert_eq!((loop_state.period, loop_state.first, loop_state.last), (4, 1, 3));
        assert_eq!(
            battle_gfx_script_stop_colour_loop(&mut context, 0, &[0x66]),
            1
        );
        assert!(!context.script.colour_loops[1].on);
        assert_eq!(
            battle_gfx_script_colour_fighters(&mut context, PART_FIRST_TARGET, &[0, 1]),
            2
        );
        assert_eq!(context.pictures[3].palette, PALETTE_ROUND);
        assert_eq!(context.shown_colours[128 + 4 * 16 + 1], 10);
        assert_eq!(context.shown_colours[128 + 4 * 16 + 12], 21);
        assert_eq!(context.shown_colours[128 + 4 * 16 + 13], WHITE);
        assert_eq!(context.shown_colours[100], 10);
        assert_eq!(context.shown_colours[111], 21);
        assert_eq!(context.shown_colours[112], 10);
        assert_eq!(
            battle_gfx_script_start_colour_round(&mut context, 0, &[0, 5]),
            2
        );
        assert!(context.figures.colour_round.on);
        assert_eq!(context.figures.colour_round.period, 5);
        assert_eq!(context.figures.colour_round.countdown, 1);
        assert!(context.figures.colour_round.background_too);
        assert_eq!(
            battle_gfx_script_stop_colour_round(&mut context, 0, &[0]),
            1
        );
        assert!(!context.figures.colour_round.on);
        assert!(!context.figures.colour_round.background_too);
        assert_eq!(
            battle_gfx_script_own_colours(&mut context, PART_FIRST_TARGET, &[0]),
            1
        );
        assert_eq!(context.pictures[3].palette, 2);
        assert_eq!(context.shown_colours[100], 100);
        assert_eq!(
            battle_gfx_script_flicker(&mut context, PART_ACTOR, &[0, 1, 2]),
            0
        );
        assert!(context.pictures[0].flicker_other);
        assert_eq!(context.pictures[0].flicker_countdown, 2);
        assert_eq!(context.pictures[0].palette, PALETTE_ROUND);
        assert!(context.script.script.run_on);
        assert_eq!(
            battle_gfx_script_flicker(&mut context, PART_ACTOR, &[0, 1, 2]),
            0
        );
        assert_eq!(context.pictures[0].flicker_countdown, 1);
        assert_eq!(
            battle_gfx_script_flicker(&mut context, PART_ACTOR, &[0, 1, 2]),
            0
        );
        assert_eq!(context.pictures[0].flicker_countdown, 0);
        assert_eq!(
            battle_gfx_script_flicker(&mut context, PART_ACTOR, &[0, 1, 2]),
            0
        );
        assert!(!context.pictures[0].flicker_other);
        assert_eq!(context.pictures[0].palette, 2);
        context.script.script.variables[0] = 0;
        assert_eq!(
            battle_gfx_script_flicker(&mut context, PART_TARGETS, &[0, 1, 2]),
            3
        );
        assert_eq!(
            battle_gfx_script_flicker(&mut context, PART_HELPER_1, &[0, 1, 2]),
            3
        );
    }
}

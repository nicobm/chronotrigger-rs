//! `script_marks.c`: the animation scripts' commands that show and hide
//! figures and sprites, say what is drawn in front of what, and stop the
//! colours of the scenery.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureFront, FigureHiding, FigureMotionState, ORDER_BEHIND,
    ORDER_BEFORE,
};
use crate::btlgfx::screen::BattleScreen;
use crate::btlgfx::scripts::{
    PART_TARGETS, ScriptState,
};

fn set_front(state: &ScriptState, figures: &mut FigureMotionState, part: usize, front: FigureFront) {
    let mut list = [0u8; FIGHTERS];
    let count = state.script_figures(part, &mut list);
    for &figure in list.iter().take(count) {
        if let Some(slot) = figures.front.get_mut(usize::from(figure))
            && *slot != FigureFront::Free
        {
            *slot = front;
        }
    }
}

/// `BattleGfxScriptInFront`: draws a figure, or all targets, in front of
/// everybody else.
pub fn battle_gfx_script_in_front(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    set_front(state, figures, part, FigureFront::First);
    1
}

/// `BattleGfxScriptInRow`: draws figures by their place again.
pub fn battle_gfx_script_in_row(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    set_front(state, figures, part, FigureFront::Usual);
    1
}

fn set_hiding(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    hiding: FigureHiding,
) {
    let mut list = [0u8; FIGHTERS];
    let count = state.script_figures(part, &mut list);
    for &figure in list.iter().take(count) {
        if let Some(slot) = figures.hiding.get_mut(usize::from(figure))
            && (part != PART_TARGETS || *slot != FigureHiding::KeptBack)
        {
            *slot = hiding;
        }
    }
}

/// `BattleGfxScriptHide`: makes a figure, or all targets, vanish.
pub fn battle_gfx_script_hide(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    set_hiding(state, figures, part, FigureHiding::Hidden);
    1
}

/// `BattleGfxScriptUnhide`: shows a figure, or all targets, again.
pub fn battle_gfx_script_unhide(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    set_hiding(state, figures, part, FigureHiding::Seen);
    1
}

/// `BattleGfxScriptClearShift`: draws figures exactly at their places again.
pub fn battle_gfx_script_clear_shift(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = state.script_figures(part, &mut list);
    for &figure in list.iter().take(count) {
        let figure = usize::from(figure);
        if let Some(slot) = figures.shifts.x.get_mut(figure) {
            *slot = 0;
        }
        if let Some(slot) = figures.shifts.y.get_mut(figure) {
            *slot = 0;
        }
    }
    1
}

/// `BattleGfxScriptAppear`: brings a fighter, or all targets, into the
/// battle.
pub fn battle_gfx_script_appear(
    state: &mut ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = state.script_figures(part, &mut list);
    for &figure in list.iter().take(count) {
        let figure = usize::from(figure);
        if let Some(slot) = figures.present.get_mut(figure) {
            *slot = true;
        }
        if let Some(slot) = figures.is_out.get_mut(figure) {
            *slot = false;
        }
    }
    state.script.run_on = true;
    1
}

/// `BattleGfxScriptComeBack`: puts a single fighter back into the picture.
pub fn battle_gfx_script_come_back(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    let figure = if part < PART_TARGETS {
        state.script_actor(part)
    } else {
        FIGHTER_NONE
    };
    if figure != FIGHTER_NONE
        && let Some(slot) = figures.hiding.get_mut(usize::from(figure))
        && *slot == FigureHiding::KeptBack
    {
        *slot = FigureHiding::Seen;
    }
    1
}

/// `BattleGfxScriptGoAway`: takes a single fighter out of the picture.
pub fn battle_gfx_script_go_away(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    let figure = if part < PART_TARGETS {
        state.script_actor(part)
    } else {
        FIGHTER_NONE
    };
    if figure != FIGHTER_NONE
        && let Some(slot) = figures.hiding.get_mut(usize::from(figure))
    {
        *slot = FigureHiding::KeptBack;
    }
    1
}

/// `BattleGfxScriptStopSceneryColours`: stops the scenery's moving colours.
pub fn battle_gfx_script_stop_scenery_colours(
    screen: &mut BattleScreen,
    _part: usize,
    _command: &[u8],
) -> u8 {
    screen.holds_place_colours = true;
    1
}

/// `BattleGfxScriptStartSceneryColours`: lets the scenery's colours go on.
pub fn battle_gfx_script_start_scenery_colours(
    screen: &mut BattleScreen,
    _part: usize,
    _command: &[u8],
) -> u8 {
    screen.holds_place_colours = false;
    1
}

fn show_all_sprites(figures: &mut FigureMotionState, shown: bool) -> u8 {
    for sprite in figures.effect_sprites.iter_mut() {
        sprite.shown = shown;
    }
    1
}

/// `BattleGfxScriptShowAllSprites`: shows all eight sprites of the effect.
pub fn battle_gfx_script_show_all_sprites(
    figures: &mut FigureMotionState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    show_all_sprites(figures, true)
}

/// `BattleGfxScriptHideAllSprites`: hides all eight sprites of the effect.
pub fn battle_gfx_script_hide_all_sprites(
    figures: &mut FigureMotionState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    show_all_sprites(figures, false)
}

/// `BattleGfxScriptShowSprite`: shows the sprite a part is for.
pub fn battle_gfx_script_show_sprite(
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    if ScriptState::part_is_sprite(part)
        && let Some(sprite) = figures
            .effect_sprites
            .get_mut(ScriptState::part_sprite(part))
    {
        sprite.shown = true;
    }
    1
}

/// `BattleGfxScriptHideSprite`: hides the sprite a part is for.
pub fn battle_gfx_script_hide_sprite(
    figures: &mut FigureMotionState,
    part: usize,
    _command: &[u8],
) -> u8 {
    if ScriptState::part_is_sprite(part)
        && let Some(sprite) = figures
            .effect_sprites
            .get_mut(ScriptState::part_sprite(part))
    {
        sprite.shown = false;
    }
    1
}

fn order_sprite(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    command: &[u8],
    order: u8,
) -> u8 {
    let figure = state.script_actor(usize::from(command.get(1).copied().unwrap_or(0)));
    if ScriptState::part_is_sprite(part)
        && figure != FIGHTER_NONE
        && let Some(sprite) = figures
            .effect_sprites
            .get_mut(ScriptState::part_sprite(part))
        && let Some(slot) = sprite.order.get_mut(usize::from(figure))
    {
        sprite.order_figure = figure;
        *slot = order;
    }
    2
}

/// `BattleGfxScriptSpriteBefore`: draws the sprite in front of a figure.
pub fn battle_gfx_script_sprite_before(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    command: &[u8],
) -> u8 {
    order_sprite(state, figures, part, command, ORDER_BEFORE)
}

/// `BattleGfxScriptSpriteBehind`: draws the sprite behind a figure.
pub fn battle_gfx_script_sprite_behind(
    state: &ScriptState,
    figures: &mut FigureMotionState,
    part: usize,
    command: &[u8],
) -> u8 {
    order_sprite(state, figures, part, command, ORDER_BEHIND)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{PART_ACTOR, PART_FIRST_TARGET, PART_HELPER_1, PART_SPRITES};

    fn fixture() -> (ScriptState, FigureMotionState) {
        let mut state = ScriptState::default();
        state.action_show.actor = 0;
        state.action_show.helpers = [1, FIGHTER_NONE];
        state.action_show.targets = [3, 4, 5, FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0];
        let figures = FigureMotionState::default();
        (state, figures)
    }

    #[test]
    fn fronts_hiding_and_shifts_follow_the_parts() {
        let (mut state, mut figures) = fixture();
        figures.front[0] = FigureFront::Free;
        battle_gfx_script_in_front(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!(figures.front[0], FigureFront::Free);
        battle_gfx_script_in_front(&state, &mut figures, PART_HELPER_1, &[0]);
        assert_eq!(figures.front[1], FigureFront::First);
        battle_gfx_script_in_row(&state, &mut figures, PART_HELPER_1, &[0]);
        assert_eq!(figures.front[1], FigureFront::Usual);
        battle_gfx_script_hide(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::Hidden);
        battle_gfx_script_unhide(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::Seen);
        figures.hiding[4] = FigureHiding::KeptBack;
        battle_gfx_script_hide(&state, &mut figures, PART_TARGETS, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::Seen);
        assert_eq!(figures.hiding[4], FigureHiding::KeptBack);
        assert_eq!(figures.hiding[5], FigureHiding::Hidden);
        battle_gfx_script_hide(&state, &mut figures, PART_TARGETS, &[0]);
        assert_eq!(figures.hiding[5], FigureHiding::Hidden);
        figures.shifts.x[0] = 4;
        figures.shifts.y[0] = -3;
        battle_gfx_script_clear_shift(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!((figures.shifts.x[0], figures.shifts.y[0]), (0, 0));
        figures.present[0] = false;
        figures.is_out[0] = true;
        battle_gfx_script_appear(&mut state, &mut figures, PART_ACTOR, &[0]);
        assert!(figures.present[0]);
        assert!(!figures.is_out[0]);
        assert!(state.script.run_on);
    }

    #[test]
    fn keeping_back_and_sprites_changes_marks() {
        let (state, mut figures) = fixture();
        battle_gfx_script_go_away(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::KeptBack);
        battle_gfx_script_come_back(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::Seen);
        figures.hiding[0] = FigureHiding::Hidden;
        battle_gfx_script_come_back(&state, &mut figures, PART_ACTOR, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::Hidden);
        battle_gfx_script_go_away(&state, &mut figures, PART_TARGETS, &[0]);
        assert_eq!(figures.hiding[0], FigureHiding::Hidden);
        assert_eq!(figures.hiding[4], FigureHiding::Seen);
        let mut screen = BattleScreen::default();
        battle_gfx_script_stop_scenery_colours(&mut screen, 0, &[0]);
        assert!(screen.holds_place_colours);
        battle_gfx_script_start_scenery_colours(&mut screen, 0, &[0]);
        assert!(!screen.holds_place_colours);
        battle_gfx_script_show_all_sprites(&mut figures, 0, &[0]);
        assert!(figures.effect_sprites.iter().all(|sprite| sprite.shown));
        battle_gfx_script_hide_sprite(&mut figures, PART_SPRITES + 2, &[0]);
        assert!(!figures.effect_sprites[2].shown);
        battle_gfx_script_show_sprite(&mut figures, PART_SPRITES + 2, &[0]);
        assert!(figures.effect_sprites[2].shown);
        battle_gfx_script_hide_all_sprites(&mut figures, 0, &[0]);
        assert!(figures.effect_sprites.iter().all(|sprite| !sprite.shown));
        battle_gfx_script_sprite_before(&state, &mut figures, PART_SPRITES + 1, &[0, PART_FIRST_TARGET as u8]);
        assert_eq!(figures.effect_sprites[1].order_figure, 3);
        assert_eq!(figures.effect_sprites[1].order[3], ORDER_BEFORE);
        battle_gfx_script_sprite_behind(&state, &mut figures, PART_SPRITES + 1, &[0, PART_HELPER_1 as u8]);
        assert_eq!(figures.effect_sprites[1].order[1], ORDER_BEHIND);
    }
}

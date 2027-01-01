//! `action_actors.c`: the start of an action in battle: clears what the
//! last one left, marks the squares that are taken, and notes who acts on
//! whom.

use crate::btlgfx::fighter_boxes::{
    BoxesState, SETUP_PARTY_SQUARES_FREE, SQUARE_WALL, square_of,
};
use crate::btlgfx::figures::{
    EFFECT_SPRITES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, FigureMotionState, FigurePicture,
    LEADER_NONE, Playing,
};
use crate::btlgfx::screen::EffectState;
use crate::btlgfx::scripts::{
    ACTION_POINTS, ActionScript, COLOUR_LOOPS, PART_ACTOR, PART_HELPER_2, ScriptState,
};
use crate::btlgfx::ways::{MOVERS, Point, WaysState, mover_place};

pub const ACTION_NOTHING: u8 = 0;
pub const ACTION_ATTACK: u8 = 1;
pub const ACTION_TECHNIQUE: u8 = 2;
pub const ACTION_ITEM: u8 = 3;

/// The battle's requested action (`BattleAction` in `battle/fighters.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleAction {
    pub actor: u8,
    pub kind: u8,
    pub number: u8,
    pub second_look: bool,
    pub critical: bool,
    pub partners: [u8; 2],
    pub main_target: u8,
    pub other_targets: [bool; FIGHTERS],
}

impl Default for BattleAction {
    fn default() -> Self {
        Self {
            actor: 0,
            kind: ACTION_NOTHING,
            number: 0,
            second_look: false,
            critical: false,
            partners: [FIGHTER_NONE; 2],
            main_target: FIGHTER_NONE,
            other_targets: [false; FIGHTERS],
        }
    }
}

/// The state that action setup reads and changes.
pub struct ActionActorsContext<'a> {
    pub script: &'a mut ScriptState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub figures: &'a mut FigureMotionState,
    pub ways: &'a mut WaysState,
    pub effect: &'a mut EffectState,
    pub boxes: &'a mut BoxesState,
}

fn is_enemy(fighter: u8) -> bool {
    fighter >= FIRST_ENEMY as u8 && fighter < FIGHTERS as u8
}

fn clear_figure(picture: &mut FigurePicture, shifts: &mut crate::btlgfx::ways::FigureShifts, figure: usize) {
    picture.play.playing = Playing::Not;
    picture.play.frames = 0;
    picture.play.step = 0;
    picture.play.only_step = 0;
    picture.play.once_begun = false;
    picture.path_on = false;
    picture.path_begun = 0;
    picture.flicker_countdown = 0;
    picture.flicker_other = false;
    picture.trail.on = false;
    picture.number.on = false;
    picture.number_bounces_low = false;
    if let Some(slot) = shifts.x.get_mut(figure) {
        *slot = 0;
    }
    if let Some(slot) = shifts.y.get_mut(figure) {
        *slot = 0;
    }
}

/// `BattleGfxClearAction`: clears what belongs to one action before the
/// next one starts.
pub fn battle_gfx_clear_action(context: &mut ActionActorsContext<'_>) {
    context.script.script = ActionScript::default();
    context.effect.running = false;
    for figure in 0..FIGHTERS {
        if let Some(picture) = context.pictures.get_mut(figure) {
            clear_figure(picture, &mut context.figures.shifts, figure);
        }
    }
    for sprite in 0..EFFECT_SPRITES {
        if let Some(own) = context.figures.effect_sprites.get_mut(sprite) {
            own.play.playing = Playing::Not;
            own.play.frames_left = 0;
            own.play.step = 0;
            own.play.once_begun = false;
            own.play.only_step = false;
            own.shown = false;
            own.shift_x = 0;
            own.shift_y = 0;
            own.leader = LEADER_NONE;
            own.order = [0; FIGHTERS];
        }
        if let Some(mover) = context.ways.sprite_mover_mut(sprite) {
            mover.x = 0;
            mover.y = 0;
        }
    }
    for mover in context.ways.movers.iter_mut().take(MOVERS) {
        mover.moving = false;
        mover.over = false;
        mover.walk_heading = 0;
        mover.from = Point::default();
        mover.goal = Point::default();
    }
    for loop_state in context.script.colour_loops.iter_mut().take(COLOUR_LOOPS) {
        loop_state.on = false;
        loop_state.step = 0;
    }
    context.script.action_show.actor = FIGHTER_NONE;
    context.script.action_show.helpers = [FIGHTER_NONE; 2];
    context.script.action_show.targets = [FIGHTER_NONE; FIGHTERS + 1];
    context.script.action_show.points = [Point::default(); ACTION_POINTS];
    context.script.action_show.point_ties = [0; ACTION_POINTS];
    context.script.action_show.numbers_shown = false;
    context.script.action_show.numbers_bounce = false;
    context.script.action_show.frames = 0;
    context.script.action_show.ended = false;
    context.ways.leap_wait = 0;
}

/// `BattleGfxMarkTakenSquares`: makes a fresh map of the field's squares,
/// with those marked that fighters stand on.
pub fn battle_gfx_mark_taken_squares(context: &mut ActionActorsContext<'_>, setup: u8) {
    let first = if setup & SETUP_PARTY_SQUARES_FREE != 0 {
        FIRST_ENEMY
    } else {
        0
    };
    context.boxes.taken_squares = context.boxes.ground_map;
    for figure in first..FIGHTERS {
        if context.figures.present.get(figure).copied().unwrap_or(false)
            && let Some(mover) = context.ways.figure_mover(figure)
        {
            let place = mover_place(mover);
            let square = usize::from(square_of(place));
            if let Some(slot) = context.boxes.taken_squares.get_mut(square) {
                *slot = SQUARE_WALL;
            }
        }
    }
}

/// `BattleGfxSetActors`: notes who acts and who is aimed at, and where the
/// first three of them stand.
pub fn battle_gfx_set_actors(
    context: &mut ActionActorsContext<'_>,
    battle_action: &BattleAction,
) {
    const OTHER_MEMBERS: [[u8; 2]; 3] = [[1, 2], [2, 0], [0, 1]];
    let actor = battle_action.actor;
    context.script.action_show.actor = actor;
    for n in 0..2 {
        let mut helper = battle_action.partners.get(n).copied().unwrap_or(FIGHTER_NONE);
        if helper == FIGHTER_NONE && !is_enemy(actor) {
            helper = OTHER_MEMBERS
                .get(usize::from(actor))
                .and_then(|line| line.get(n))
                .copied()
                .unwrap_or(FIGHTER_NONE);
        }
        if let Some(slot) = context.script.action_show.helpers.get_mut(n) {
            *slot = helper;
        }
    }
    context.script.action_show.targets = [FIGHTER_NONE; FIGHTERS + 1];
    let mut count = 0;
    if let Some(slot) = context.script.action_show.targets.get_mut(count) {
        *slot = if battle_action.main_target == FIGHTER_NONE {
            0
        } else {
            battle_action.main_target
        };
        count += 1;
    }
    for fighter in 0..FIGHTERS {
        if count >= FIGHTERS {
            break;
        }
        if battle_action.other_targets.get(fighter).copied().unwrap_or(false) {
            if let Some(slot) = context.script.action_show.targets.get_mut(count) {
                *slot = fighter as u8;
            }
            count += 1;
        }
    }
    for n in PART_ACTOR..=PART_HELPER_2 {
        let figure = context.script.script_actor(n);
        if figure == FIGHTER_NONE {
            break;
        }
        if let Some(mover) = context.ways.figure_mover(usize::from(figure))
            && let Some(place) = context.script.action_show.start_places.get_mut(n)
        {
            *place = mover_place(mover);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigurePlay;
    use crate::btlgfx::ways::Mover;

    fn fixture() -> (
        ScriptState,
        [FigurePicture; FIGHTERS],
        FigureMotionState,
        WaysState,
        EffectState,
        BoxesState,
    ) {
        (
            ScriptState::default(),
            [FigurePicture::default(); FIGHTERS],
            FigureMotionState::default(),
            WaysState::default(),
            EffectState::default(),
            BoxesState::default(),
        )
    }

    #[test]
    fn clear_action_resets_action_state_but_keeps_look_and_headings() {
        let (mut script, mut pictures, mut figures, mut ways, mut effect, mut boxes) = fixture();
        script.script.variables[3] = 7;
        script.action_look.colour_list = 9;
        script.action_show.actor = 4;
        script.action_show.ended = true;
        script.action_show.numbers_shown = true;
        script.colour_loops[0].on = true;
        script.colour_loops[0].step = 5;
        effect.running = true;
        pictures[0].play = FigurePlay {
            playing: Playing::On,
            frames: 4,
            step: 2,
            once_begun: true,
            only_step: 3,
            ..FigurePlay::default()
        };
        pictures[0].path_on = true;
        pictures[0].flicker_countdown = 4;
        pictures[0].trail.on = true;
        pictures[0].number.on = true;
        pictures[0].number_bounces_low = true;
        figures.shifts.x[0] = 5;
        figures.shifts.y[0] = -5;
        figures.effect_sprites[0].shown = true;
        figures.effect_sprites[0].leader = 2;
        figures.effect_sprites[0].order[1] = 1;
        figures.effect_sprites[0].play.frames_left = 3;
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            moving: true,
            over: true,
            walk_heading: 50,
            from: Point { x: 1, y: 2 },
            goal: Point { x: 3, y: 4 },
            heading: 99,
            ..Mover::default()
        };
        ways.movers[crate::btlgfx::ways::MOVER_FIGURES] = Mover {
            x: 40,
            y: 50,
            ..Mover::default()
        };
        ways.leap_wait = 12;
        let mut context = ActionActorsContext {
            script: &mut script,
            pictures: &mut pictures,
            figures: &mut figures,
            ways: &mut ways,
            effect: &mut effect,
            boxes: &mut boxes,
        };
        battle_gfx_clear_action(&mut context);
        assert_eq!(context.script.script.variables[3], 0);
        assert_eq!(context.script.action_look.colour_list, 9);
        assert!(!context.effect.running);
        assert_eq!(context.script.action_show.actor, FIGHTER_NONE);
        assert_eq!(context.script.action_show.helpers, [FIGHTER_NONE; 2]);
        assert!(context.script.action_show.targets.iter().all(|&t| t == FIGHTER_NONE));
        assert_eq!(context.script.action_show.points, [Point::default(); ACTION_POINTS]);
        assert!(!context.script.action_show.ended);
        assert!(!context.script.action_show.numbers_shown);
        assert_eq!(context.script.action_show.frames, 0);
        assert!(!context.script.colour_loops[0].on);
        assert_eq!(context.script.colour_loops[0].step, 0);
        assert_eq!(context.pictures[0].play.playing, Playing::Not);
        assert_eq!(context.pictures[0].play.frames, 0);
        assert_eq!(context.pictures[0].play.step, 0);
        assert_eq!(context.pictures[0].play.only_step, 0);
        assert!(!context.pictures[0].play.once_begun);
        assert!(!context.pictures[0].path_on);
        assert!(!context.pictures[0].trail.on);
        assert!(!context.pictures[0].number.on);
        assert!(!context.pictures[0].number_bounces_low);
        assert_eq!((context.figures.shifts.x[0], context.figures.shifts.y[0]), (0, 0));
        assert!(!context.figures.effect_sprites[0].shown);
        assert_eq!(context.figures.effect_sprites[0].leader, LEADER_NONE);
        assert_eq!(context.figures.effect_sprites[0].order, [0; FIGHTERS]);
        assert_eq!(context.figures.effect_sprites[0].play.frames_left, 0);
        assert_eq!((context.ways.movers[crate::btlgfx::ways::MOVER_FIGURES].x, context.ways.movers[crate::btlgfx::ways::MOVER_FIGURES].y), (0, 0));
        assert!(!context.ways.movers[0].moving);
        assert!(!context.ways.movers[0].over);
        assert_eq!(context.ways.movers[0].walk_heading, 0);
        assert_eq!(context.ways.movers[0].from, Point::default());
        assert_eq!(context.ways.movers[0].goal, Point::default());
        assert_eq!(context.ways.movers[0].heading, 99);
        assert_eq!(context.ways.leap_wait, 0);
    }

    #[test]
    fn taken_squares_and_actors_are_marked_and_chosen() {
        let (mut script, mut pictures, mut figures, mut ways, mut effect, mut boxes) = fixture();
        figures.present[0] = true;
        figures.present[3] = true;
        ways.movers[0] = Mover {
            x: 5,
            y: 5,
            ..Mover::default()
        };
        ways.movers[3] = Mover {
            x: 40,
            y: 40,
            ..Mover::default()
        };
        boxes.ground_map[2] = 0x80;
        let action = BattleAction {
            actor: 0,
            partners: [FIGHTER_NONE, 2],
            main_target: FIGHTER_NONE,
            other_targets: [false, true, false, false, true, false, false, false, false, false, false],
            ..BattleAction::default()
        };
        let mut context = ActionActorsContext {
            script: &mut script,
            pictures: &mut pictures,
            figures: &mut figures,
            ways: &mut ways,
            effect: &mut effect,
            boxes: &mut boxes,
        };
        battle_gfx_mark_taken_squares(&mut context, 0);
        assert_eq!(context.boxes.taken_squares[2], 0x80);
        assert_eq!(context.boxes.taken_squares[usize::from(square_of(Point { x: 5, y: 5 }))], SQUARE_WALL);
        assert_eq!(context.boxes.taken_squares[usize::from(square_of(Point { x: 40, y: 40 }))], SQUARE_WALL);
        battle_gfx_mark_taken_squares(&mut context, SETUP_PARTY_SQUARES_FREE);
        assert_eq!(context.boxes.taken_squares[usize::from(square_of(Point { x: 5, y: 5 }))], 0);
        assert_eq!(context.boxes.taken_squares[usize::from(square_of(Point { x: 40, y: 40 }))], SQUARE_WALL);
        battle_gfx_set_actors(&mut context, &action);
        assert_eq!(context.script.action_show.actor, 0);
        assert_eq!(context.script.action_show.helpers, [1, 2]);
        assert_eq!(&context.script.action_show.targets[..4], &[0, 1, 4, FIGHTER_NONE]);
        assert_eq!(context.script.action_show.start_places[0], Point { x: 5, y: 5 });
        assert_eq!(context.script.action_show.start_places[1], Point { x: 0, y: 0 });
    }
}

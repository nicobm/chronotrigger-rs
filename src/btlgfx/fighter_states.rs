//! `fighter_states.c`: how a fighter's state shows: the pose it puts him
//! in, and the mark at his side or the colours that go with it.

use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::battle_state::{
    MARK_NEAR_DEATH, ROW_AILMENTS, ROW_FALLEN, STATE_ASLEEP, STATE_FALLEN, FightersState,
};
use crate::btlgfx::figures::{FIGHTER_NONE, FIGHTERS, FIRST_ENEMY, FigureMotionState, MEMBERS};
use crate::btlgfx::numbers::{battle_gfx_angle_between, battle_gfx_facing_of};
use crate::btlgfx::ways::{Point, WaysData, mover_place};
use crate::data::tables::battle_gfx::{STATE_LOOK_ROWS, StateLook};
use crate::data::tables::field::FIGURE_COLOURS;
use crate::runtime::battle::BattleGfxState;
use std::ops::{Deref, DerefMut};

const STEP_ANEW: u8 = 0xFF;
const STATE_LOOKS: usize = 15;
const STATE_LOOK_NONE: u8 = 0xFF;
const STATE_LOOK_WEAK: u8 = 0x80;
const POSE_IDLE: u8 = 0;
const POSE_WAITS: u8 = 3;
const POSE_WEAK: u8 = 0x12;
const POSE_OWN: u8 = 0xFF;
const SHOWS_NOTHING: u8 = 0x80;
const FIRST_GEAR_ROW: usize = 8;

/// What showing fighters' states asks of the rest of the battle.
pub trait FighterStatesHost {
    fn nearest_enemy(
        &mut self,
        gfx: &mut BattleGfxState,
        fighters: &FightersState,
        member: usize,
    ) -> u8;
}

/// The state and tables that showing fighter states needs.
pub struct FighterStatesContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub fighters: &'a FightersState,
    pub data: &'a WaysData<'a>,
    pub state_looks: &'a [StateLook],
    pub state_figure_colours: &'a [u16],
    pub state_mark_frames: &'a [u8],
    pub screen_colours: &'a [u16],
    pub shown_colours: &'a mut [u16],
    pub no_escape: bool,
    pub host: &'a mut dyn FighterStatesHost,
}

impl Deref for FighterStatesContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for FighterStatesContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

fn has_fallen(context: &FighterStatesContext<'_>, fighter: usize) -> bool {
    context
        .fighters
        .fighters
        .get(fighter)
        .is_some_and(|fighter| fighter.states[ROW_FALLEN] & STATE_FALLEN != 0)
}

/// `BattleGfxFaceEnemy`: turns a member of the party towards the nearest
/// enemy, and tells whether he looks another way now.
pub fn battle_gfx_face_enemy(context: &mut FighterStatesContext<'_>, member: u8) -> bool {
    let member_usize = usize::from(member);
    if member != context.figures.turning_member {
        if !context.figures.turning_asked {
            context.figures.turning_member = member;
            context.figures.turning_asked = true;
        }
        return false;
    }
    context.figures.turning_asked = false;
    if has_fallen(context, member_usize)
        || context
            .fighters
            .fighters
            .get(member_usize)
            .is_some_and(|fighter| {
                fighter.states[ROW_AILMENTS] & STATE_ASLEEP != 0
            })
    {
        return false;
    }
    let nearest = context.host.nearest_enemy(context.gfx, context.fighters, member_usize);
    if nearest == FIGHTER_NONE {
        return false;
    }
    if let Some(own) = context.figures.member_figures.get_mut(member_usize) {
        own.nearest_enemy = nearest;
    }
    let Some(mover) = context.ways.figure_mover(member_usize) else {
        return false;
    };
    let from_place = mover_place(mover);
    let facing_now = mover.facing;
    let Some(enemy) = context.ways.figure_mover(usize::from(nearest)) else {
        return false;
    };
    let to_place = mover_place(enemy);
    let angle = battle_gfx_angle_between(
        Point {
            x: from_place.x,
            y: from_place.y,
        },
        Point {
            x: to_place.x,
            y: to_place.y,
        },
        context.data.quarter_directions,
    );
    let Some(facing) = battle_gfx_facing_of(angle, context.data.facing_of_angle) else {
        return false;
    };
    if facing == facing_now {
        return false;
    }
    if let Some(mover) = context.ways.figure_mover_mut(member_usize) {
        mover.facing = facing;
    }
    true
}

/// The byte of a fighter's states that a row of state_looks goes by.
fn states_looked_at(context: &FighterStatesContext<'_>, fighter: usize, row: usize) -> u8 {
    let Some(own) = context.fighters.fighters.get(fighter) else {
        return 0;
    };
    if row >= FIRST_GEAR_ROW {
        own.gear_states
            .get(row - FIRST_GEAR_ROW)
            .copied()
            .unwrap_or(0)
    } else {
        own.states.get(row).copied().unwrap_or(0)
    }
}

fn begin_pose_anew(figures: &mut FigureMotionState, fighter: usize) {
    if fighter < MEMBERS
        && let Some(own) = figures.member_figures.get_mut(fighter)
    {
        own.pose_step = STEP_ANEW;
    }
}

/// This action brings him down: he falls before the rules say so.
fn falls_now(figures: &FigureMotionState, fighter: usize) -> bool {
    fighter < MEMBERS
        && figures
            .member_figures
            .get(fighter)
            .is_some_and(|own| own.falls)
}

/// Whether somebody shows that he is weak, in a pose of his own.
fn shows_weakness(context: &FighterStatesContext<'_>, fighter: usize) -> bool {
    context
        .fighters
        .fighters
        .get(fighter)
        .is_some_and(|own| own.marks & MARK_NEAR_DEATH != 0)
        && !(fighter < MEMBERS
            && context
                .fighters
                .member_sits_out
                .get(fighter)
                .copied()
                .unwrap_or(false))
}

/// `BattleGfxFindPose`: finds the pose and the way of showing that a
/// fighter's state asks for.
pub fn battle_gfx_find_pose(context: &mut FighterStatesContext<'_>, fighter: usize) -> u8 {
    let falls = falls_now(&context.gfx.figures, fighter);
    if let Some(slot) = context.figures.look_wanted.get_mut(fighter) {
        *slot = STATE_LOOK_NONE;
    }
    if falls || has_fallen(context, fighter) {
        if let Some(slot) = context.figures.is_out.get_mut(fighter) {
            *slot = true;
        }
        begin_pose_anew(&mut context.gfx.figures, fighter);
    }
    for (n, way) in context.state_looks.iter().take(STATE_LOOK_ROWS).enumerate() {
        let row = usize::from(way.row);
        if (states_looked_at(context, fighter, row) & way.bits) == 0
            && !(n == 0 && falls)
        {
            continue;
        }
        if way.pose == POSE_OWN && context.no_escape {
            continue;
        }
        if (way.look & SHOWS_NOTHING) == 0 {
            if let Some(slot) = context.figures.look_wanted.get_mut(fighter) {
                *slot = way.look;
            }
            let shown = context
                .figures
                .look_shown
                .get(fighter)
                .copied()
                .unwrap_or(STATE_LOOK_NONE);
            if way.look != shown {
                begin_pose_anew(&mut context.gfx.figures, fighter);
            }
        }
        return if way.pose == POSE_OWN {
            POSE_WAITS
        } else {
            way.pose
        };
    }
    if shows_weakness(context, fighter) {
        if let Some(slot) = context.figures.look_wanted.get_mut(fighter) {
            *slot = STATE_LOOK_WEAK;
        }
        begin_pose_anew(&mut context.gfx.figures, fighter);
        return POSE_WEAK;
    }
    if fighter < MEMBERS
        && context
            .fighters
            .member_sits_out
            .get(fighter)
            .copied()
            .unwrap_or(false)
    {
        POSE_IDLE
    } else {
        POSE_WAITS
    }
}

fn colours_start(context: &FighterStatesContext<'_>, fighter: usize) -> Option<usize> {
    let palette = usize::from(context.pictures.get(fighter)?.palette);
    Some(SPRITE_COLOURS + palette * 16)
}

/// `BattleGfxStateShowsNot`: a fighter shows no state.
pub fn battle_gfx_state_shows_not(context: &mut FighterStatesContext<'_>, fighter: usize) {
    if let Some(mark) = context.figures.mark.get_mut(fighter) {
        mark.on = false;
    }
    if let Some(slot) = context.figures.glows.get_mut(fighter) {
        *slot = false;
    }
    if let Some(slot) = context.figures.state_colours.get_mut(fighter) {
        *slot = false;
    }
    if fighter < MEMBERS
        && let Some(start) = colours_start(context, fighter)
    {
        for at in 0..=FIGURE_COLOURS {
            if let (Some(&source), Some(dest)) = (
                context.screen_colours.get(start + at),
                context.shown_colours.get_mut(start + at),
            ) {
                *dest = source;
            }
        }
    }
}

/// Two of a member's colours are others: the third and the fourth of his
/// figure's.
fn take_state_colours(context: &mut FighterStatesContext<'_>, fighter: usize) {
    if let Some(slot) = context.figures.state_colours.get_mut(fighter) {
        *slot = true;
    }
    if fighter < MEMBERS
        && let Some(start) = colours_start(context, fighter)
    {
        if let Some(value) = context.state_figure_colours.first().copied()
            && let Some(slot) = context.shown_colours.get_mut(start + 3)
        {
            *slot = value;
        }
        if let Some(value) = context.state_figure_colours.get(1).copied()
            && let Some(slot) = context.shown_colours.get_mut(start + 4)
        {
            *slot = value;
        }
    }
}

/// A mark begins with its first picture in the next frame.
fn begin_mark(context: &mut FighterStatesContext<'_>, fighter: usize, kind: u8) {
    if let Some(slot) = context.figures.glow_step.get_mut(fighter) {
        *slot = 0;
    }
    let delay = usize::from(kind)
        .checked_sub(1)
        .and_then(|index| context.state_mark_frames.get(index))
        .copied()
        .unwrap_or(0);
    if let Some(mark) = context.figures.mark.get_mut(fighter) {
        mark.on = true;
        mark.kind = kind;
        mark.picture = STEP_ANEW;
        mark.countdown = 1;
        mark.delay = delay;
    }
}

/// `BattleGfxShowState`: begins the way of showing that a fighter's state
/// asks for, if it is a new one.
pub fn battle_gfx_show_state(context: &mut FighterStatesContext<'_>, fighter: usize) {
    const WAY_GLOWS: u8 = 0xFF;
    const WAY_COLOURS: u8 = 2;
    const WAY_KEEPS_COLOURS: u8 = 1;
    const WAYS: [u8; STATE_LOOKS] = [
        0, 1, 1, 2, 3, 4, WAY_GLOWS, WAY_GLOWS, 5, 6, 1, WAY_GLOWS, WAY_GLOWS,
        WAY_GLOWS, 7,
    ];
    if !context.figures.present.get(fighter).copied().unwrap_or(false) {
        return;
    }
    let wanted = context
        .figures
        .look_wanted
        .get(fighter)
        .copied()
        .unwrap_or(STATE_LOOK_NONE);
    let shown = context
        .figures
        .look_shown
        .get(fighter)
        .copied()
        .unwrap_or(STATE_LOOK_NONE);
    if wanted == shown {
        return;
    }
    if let Some(slot) = context.figures.look_shown.get_mut(fighter) {
        *slot = wanted;
    }
    if let Some(mark) = context.figures.mark.get_mut(fighter) {
        mark.on = false;
    }
    if let Some(slot) = context.figures.glows.get_mut(fighter) {
        *slot = false;
    }
    if let Some(slot) = context.figures.glow_step.get_mut(fighter) {
        *slot = 0;
    }
    // The original cleared a fighter's out mark whenever his way of showing
    // changed, even when he was fallen, so that he could be aimed at again
    // for a moment after an action.
    if let Some(slot) = context.figures.is_out.get_mut(fighter) {
        *slot = false;
    }
    let way = if usize::from(wanted) < STATE_LOOKS {
        WAYS[usize::from(wanted)]
    } else {
        0
    };
    if way != WAY_KEEPS_COLOURS {
        battle_gfx_state_shows_not(context, fighter);
    }
    if way == WAY_GLOWS {
        if let Some(slot) = context.figures.glows.get_mut(fighter) {
            *slot = true;
        }
    } else if way != 0 {
        begin_mark(context, fighter, way);
        if way == WAY_COLOURS {
            take_state_colours(context, fighter);
        }
    }
}

/// `BattleGfxCheckStates`: looks after how the fighters' states show,
/// outside the party's own animation.
pub fn battle_gfx_check_states(context: &mut FighterStatesContext<'_>) {
    let turn = context
        .figures
        .state_turn
        .min((FIGHTERS - 1) as u8);
    let turn_usize = usize::from(turn);
    if context
        .figures
        .present
        .get(turn_usize)
        .copied()
        .unwrap_or(false)
    {
        let _ = battle_gfx_find_pose(context, turn_usize);
    }
    context.figures.state_turn = turn.wrapping_add(1);
    if usize::from(context.figures.state_turn) == FIGHTERS {
        context.figures.states_round_done = true;
        context.figures.state_turn = FIRST_ENEMY as u8;
    }
    for n in 0..FIGHTERS {
        battle_gfx_show_state(context, n);
    }
}

/// `BattleGfxStateShowsNot` with only the figure state and no palette
/// buffers, for callers that hold no colours.
pub fn state_shows_not_figure(figures: &mut FigureMotionState, fighter: usize) {
    if let Some(mark) = figures.mark.get_mut(fighter) {
        mark.on = false;
    }
    if let Some(slot) = figures.glows.get_mut(fighter) {
        *slot = false;
    }
    if let Some(slot) = figures.state_colours.get_mut(fighter) {
        *slot = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::MemberFigure;
    use crate::btlgfx::ways::Mover;
    use crate::data::tables::field::QUARTER_STEPS;

    #[derive(Default)]
    struct Host {
        nearest: u8,
    }

    impl FighterStatesHost for Host {
        fn nearest_enemy(&mut self, _gfx: &mut BattleGfxState, _fighters: &FightersState, _member: usize) -> u8 {
            self.nearest
        }
    }

    #[test]
    fn poses_marks_colours_and_facing_follow_state() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.figures.present[0] = true;
        gfx.figures.present[3] = true;
        gfx.figures.member_figures[0] = MemberFigure::default();
        let mut fighters = FightersState::default();
        fighters.fighters[0].hp = 10;
        fighters.fighters[0].marks = MARK_NEAR_DEATH;
        gfx.ways.movers[0] = Mover {
            x: 20,
            y: 20,
            facing: crate::btlgfx::ways::Facing::Down,
            ..Mover::default()
        };
        gfx.ways.movers[3] = Mover {
            x: 80,
            y: 20,
            ..Mover::default()
        };
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let looks = vec![StateLook::default(); STATE_LOOK_ROWS];
        let colours = vec![0u16; SPRITE_COLOURS + 16 * 16];
        let mut shown = vec![0u16; SPRITE_COLOURS + 16 * 16];
        let state_colours = vec![10u16, 11];
        let mark_frames = vec![2u8; 7];
        let mut host = Host { nearest: 3 };
        let mut context = FighterStatesContext {
            gfx: &mut gfx,
            fighters: &fighters,
            data: &data,
            state_looks: &looks,
            state_figure_colours: &state_colours,
            state_mark_frames: &mark_frames,
            screen_colours: &colours,
            shown_colours: &mut shown,
            no_escape: false,
            host: &mut host,
        };
        assert_eq!(battle_gfx_find_pose(&mut context, 0), POSE_WEAK);
        assert_eq!(context.figures.look_wanted[0], STATE_LOOK_WEAK);
        context.figures.look_wanted[0] = 6;
        battle_gfx_show_state(&mut context, 0);
        assert!(context.figures.glows[0]);
        assert_eq!(context.figures.look_shown[0], 6);
        battle_gfx_state_shows_not(&mut context, 0);
        assert!(!context.figures.glows[0]);
        assert!(battle_gfx_face_enemy(&mut context, 0));
        assert_eq!(context.figures.member_figures[0].nearest_enemy, 3);
        context.figures.state_turn = 10;
        battle_gfx_check_states(&mut context);
        assert!(context.figures.states_round_done);
        assert_eq!(usize::from(context.figures.state_turn), FIRST_ENEMY);
        state_shows_not_figure(&mut context.gfx.figures, 0);
    }
}

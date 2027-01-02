//! `fighter_animation.c`: the fighters' animation between actions: whose
//! turn it is, how far each one's animation has run, and which picture it
//! needs now.

use crate::btlgfx::figures::{ENEMIES, FIRST_ENEMY, MEMBERS};
use crate::btlgfx::fighter_states::{
    FighterStatesContext, FighterStatesHost, battle_gfx_face_enemy,
    battle_gfx_find_pose, battle_gfx_show_state,
};
use crate::btlgfx::ways::WaysData;
use crate::data::tables::battle_gfx::{EnemyMove, StateLook};
use crate::data::tables::field::{ANIMATION_STEPS, FigureAnimations};
use crate::runtime::battle::BattleGfxState;
use std::ops::{Deref, DerefMut};

const PACE: u8 = 5;
const POSE_WAITS: u8 = 3;
const POSE_RUNS: u8 = 0x2B;
const STEP_ANEW: u8 = 0xFF;
const MOVES: usize = 26;
const FRAMES_STAND: u8 = 0;
const FRAMES_WALK: u8 = 1;

/// What animating fighters asks of the rest of the battle.
pub trait FighterAnimationHost: FighterStatesHost {
    fn build_picture(&mut self, gfx: &mut BattleGfxState, figure: usize, picture: u8);
}

/// The state and tables that animating fighters needs.
pub struct FighterAnimationContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub data: &'a WaysData<'a>,
    pub state_looks: &'a [StateLook],
    pub state_figure_colours: &'a [u16],
    pub state_mark_frames: &'a [u8],
    pub screen_colours: &'a [u16],
    pub shown_colours: &'a mut [u16],
    pub figure_animations: &'a [FigureAnimations],
    pub figure_animation_poses: &'a [u8],
    pub figure_animation_times: &'a [u8],
    pub enemy_moves: &'a [EnemyMove],
    pub escape_held_frames: u16,
    pub no_escape: bool,
    pub active_member: u8,
    pub host: &'a mut dyn FighterAnimationHost,
}

impl Deref for FighterAnimationContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for FighterAnimationContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

fn animation_at(context: &FighterAnimationContext<'_>, figure: usize) -> FigureAnimations {
    let index = usize::from(context.pictures[figure].look.animation);
    context
        .figure_animations
        .get(index)
        .copied()
        .unwrap_or_default()
}

fn pose_at(
    animation: &FigureAnimations,
    facing: u8,
    pose: u8,
    step: usize,
    poses: &[u8],
) -> u8 {
    let index = usize::from(animation.pose_first)
        + usize::from(facing) * usize::from(animation.steps)
        + usize::from(pose) * ANIMATION_STEPS
        + step;
    poses.get(index).copied().unwrap_or(0)
}

fn time_at(
    animation: &FigureAnimations,
    pose: u8,
    step: usize,
    times: &[u8],
) -> u8 {
    let index = usize::from(animation.time_first)
        + usize::from(pose) * ANIMATION_STEPS
        + step;
    times.get(index).copied().unwrap_or(0)
}

/// One member of the party.
fn animate_member(context: &mut FighterAnimationContext<'_>, member: usize) {
    if !context.figures.present[member]
        || context.figures.member_figures[member].frame_wait == 0
    {
        return;
    }
    let wait = context.figures.member_figures[member].frame_wait - 1;
    context.figures.member_figures[member].frame_wait = wait;
    if wait != 0 {
        return;
    }
    let mut pose = {
        let mut states = FighterStatesContext {
            gfx: &mut *context.gfx,
            fighters: &context.battle.fighters,
            data: context.data,
            state_looks: context.state_looks,
            state_figure_colours: context.state_figure_colours,
            state_mark_frames: context.state_mark_frames,
            screen_colours: context.screen_colours,
            shown_colours: &mut *context.shown_colours,
            no_escape: context.no_escape,
            host: &mut *context.host,
        };
        battle_gfx_find_pose(&mut states, member)
    };
    let turned = {
        let mut states = FighterStatesContext {
            gfx: &mut *context.gfx,
            fighters: &context.battle.fighters,
            data: context.data,
            state_looks: context.state_looks,
            state_figure_colours: context.state_figure_colours,
            state_mark_frames: context.state_mark_frames,
            screen_colours: context.screen_colours,
            shown_colours: &mut *context.shown_colours,
            no_escape: context.no_escape,
            host: &mut *context.host,
        };
        battle_gfx_face_enemy(&mut states, member as u8)
    };
    {
        let mut states = FighterStatesContext {
            gfx: &mut *context.gfx,
            fighters: &context.battle.fighters,
            data: context.data,
            state_looks: context.state_looks,
            state_figure_colours: context.state_figure_colours,
            state_mark_frames: context.state_mark_frames,
            screen_colours: context.screen_colours,
            shown_colours: &mut *context.shown_colours,
            no_escape: context.no_escape,
            host: &mut *context.host,
        };
        battle_gfx_show_state(&mut states, member);
    }
    if pose == POSE_WAITS && context.escape_held_frames != 0 {
        pose = POSE_RUNS;
        context.figures.member_figures[member].pose_step = STEP_ANEW;
    }
    let animation = animation_at(context, member);
    let facing = context
        .ways
        .figure_mover(member)
        .map_or(0, |mover| mover.facing as u8);
    let step = context.figures.member_figures[member].pose_step.wrapping_add(1);
    context.figures.member_figures[member].pose_step = if time_at(
        &animation,
        pose,
        usize::from(step),
        context.figure_animation_times,
    ) == 0
    {
        0
    } else {
        step
    };
    let time = time_at(
        &animation,
        pose,
        usize::from(context.figures.member_figures[member].pose_step),
        context.figure_animation_times,
    ) / PACE;
    context.figures.member_figures[member].frame_wait = if time == 0 { 1 } else { time };
    let before = context.figures.member_figures[member].pose_before;
    if pose == before
        && pose == POSE_WAITS
        && !turned
        && context.active_member != member as u8
    {
        return;
    }
    context.figures.member_figures[member].pose_before = pose;
    let picture = pose_at(
        &animation,
        facing,
        pose,
        usize::from(context.figures.member_figures[member].pose_step),
        context.figure_animation_poses,
    );
    context.host.build_picture(context.gfx, member, picture);
}

/// An enemy moves in another way or looks to another side: his pictures for
/// that, and their times.
fn take_enemy_pictures(context: &mut FighterAnimationContext<'_>, enemy: usize) {
    let figure = FIRST_ENEMY + enemy;
    let animation = animation_at(context, figure);
    let move_wanted = context
        .battle
        .fighters
        .fighter_wanted_moves
        .get(figure)
        .copied()
        .unwrap_or(0);
    let facing = context
        .ways
        .figure_mover(figure)
        .map_or(0, |mover| mover.facing as u8);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.wanted_move = move_wanted;
        own.facing_before = crate::btlgfx::ways::Facing::from_u8(facing).unwrap_or_default();
    }
    let move_index = usize::from(move_wanted);
    let frames = if move_index < MOVES {
        context
            .enemy_moves
            .get(move_index)
            .map_or(FRAMES_STAND, |movement| movement.frames)
    } else {
        FRAMES_STAND
    };
    let at = if frames == FRAMES_STAND {
        3 * ANIMATION_STEPS
    } else if frames == FRAMES_WALK {
        if let Some(slot) = context.battle.fighters.stands_watching.get_mut(figure) {
            *slot = false;
        }
        ANIMATION_STEPS
    } else {
        6 * ANIMATION_STEPS
    };
    let own_facing = context
        .figures
        .enemy_motion
        .get(enemy)
        .map_or(0, |own| own.facing_before as u8);
    for n in 0..ANIMATION_STEPS {
        let picture_index = usize::from(animation.pose_first)
            + usize::from(own_facing) * usize::from(animation.steps)
            + at
            + n;
        let time_index = usize::from(animation.time_first) + at + n;
        let picture = context
            .figure_animation_poses
            .get(picture_index)
            .copied()
            .unwrap_or(0);
        let time = context
            .figure_animation_times
            .get(time_index)
            .copied()
            .unwrap_or(0)
            / PACE;
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy)
            && n < own.frames.len()
        {
            own.frames[n] = picture;
            own.times[n] = time;
        }
    }
}

/// One enemy. A time of 0 ends his animation before its fourth picture.
fn animate_enemy(context: &mut FighterAnimationContext<'_>, enemy: usize) {
    let figure = FIRST_ENEMY + enemy;
    if !context.figures.present[figure] {
        return;
    }
    let wanted = context
        .battle
        .fighters
        .fighter_wanted_moves
        .get(figure)
        .copied()
        .unwrap_or(0);
    let facing = context
        .ways
        .figure_mover(figure)
        .map_or(crate::btlgfx::ways::Facing::Up, |mover| mover.facing);
    let own = context.figures.enemy_motion[enemy];
    if own.wanted_move != wanted || own.facing_before != facing {
        take_enemy_pictures(context, enemy);
    }
    let wait = context.figures.enemy_motion[enemy].frame_wait;
    if wait == 0 {
        return;
    }
    context.figures.enemy_motion[enemy].frame_wait = wait - 1;
    if wait - 1 != 0 {
        return;
    }
    let own = context.figures.enemy_motion[enemy];
    let mut frame = usize::from(own.frame);
    if own.times.get(frame).copied().unwrap_or(0) == 0 {
        frame = 0;
    }
    if let Some(picture) = own.frames.get(frame).copied() {
        context.host.build_picture(context.gfx, figure, picture);
    }
    frame = (frame + 1) % ANIMATION_STEPS;
    if own.times.get(frame).copied().unwrap_or(0) == 0 {
        frame = 0;
    }
    let delay = own.times.get(frame).copied().unwrap_or(0);
    if let Some(slot) = context.figures.enemy_motion.get_mut(enemy) {
        slot.frame = frame as u8;
        slot.frame_wait = delay;
    }
}

/// `BattleGfxAnimate`: moves the animation of one group of fighters on:
/// the party, or the enemies by three.
pub fn battle_gfx_animate(context: &mut FighterAnimationContext<'_>) {
    const GROUPS: u8 = 4;
    const GROUP: usize = 3;
    if context.figures.turn == 0 {
        for member in 0..MEMBERS {
            animate_member(context, member);
        }
    } else {
        let first = usize::from(context.figures.turn - 1) * GROUP;
        for enemy in first..(first + GROUP).min(ENEMIES) {
            animate_enemy(context, enemy);
        }
    }
    context.figures.turn = (context.figures.turn + 1) % GROUPS;
}

/// `BattleGfxAnimateEnemies`: the enemy groups alone.
pub fn battle_gfx_animate_enemies(context: &mut FighterAnimationContext<'_>) {
    if context.figures.turn != 0 {
        let first = usize::from(context.figures.turn - 1) * 3;
        for enemy in first..(first + 3).min(ENEMIES) {
            animate_enemy(context, enemy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::{Facing, Mover};
    use crate::data::tables::field::QUARTER_STEPS;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        built: Vec<(usize, u8)>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl FighterStatesHost for SharedHost {
        fn nearest_enemy(&mut self, _gfx: &mut BattleGfxState, _fighters: &crate::btlgfx::battle_state::FightersState, _member: usize) -> u8 {
            crate::btlgfx::figures::FIGHTER_NONE
        }
    }

    impl FighterAnimationHost for SharedHost {
        fn build_picture(&mut self, _gfx: &mut BattleGfxState, figure: usize, picture: u8) {
            self.0.borrow_mut().built.push((figure, picture));
        }
    }

    #[test]
    fn members_and_enemies_choose_their_next_picture() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let mut battle = crate::battle::state::BattleState::default();
        gfx.figures.present[0] = true;
        gfx.figures.present[FIRST_ENEMY] = true;
        gfx.figures.member_figures[0].frame_wait = 1;
        gfx.figures.enemy_motion[0].frame_wait = 1;
        gfx.pictures[0].look.animation = 0;
        gfx.pictures[FIRST_ENEMY].look.animation = 0;
        gfx.ways.movers[0] = Mover {
            x: 20,
            y: 20,
            facing: Facing::Up,
            ..Mover::default()
        };
        gfx.ways.movers[FIRST_ENEMY] = Mover {
            x: 100,
            y: 20,
            facing: Facing::Up,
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
        let looks = vec![StateLook::default(); 16];
        let state_colours = vec![0u16; 2];
        let mark_frames = vec![1u8; 7];
        let screen = vec![0u16; 400];
        let mut shown = vec![0u16; 400];
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 1,
            time_first: 0,
        }];
        let mut poses = vec![0u8; 32];
        poses[13] = 7;
        poses[13 + 4] = 9;
        poses[13 + 8] = 11;
        let times = vec![5u8; 64];
        let moves = vec![EnemyMove { frames: 0, routine: 0 }; 26];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = FighterAnimationContext {
            gfx: &mut gfx,
            battle: &mut battle,
            data: &data,
            state_looks: &looks,
            state_figure_colours: &state_colours,
            state_mark_frames: &mark_frames,
            screen_colours: &screen,
            shown_colours: &mut shown,
            figure_animations: &animations,
            figure_animation_poses: &poses,
            figure_animation_times: &times,
            enemy_moves: &moves,
            escape_held_frames: 0,
            no_escape: false,
            active_member: 0,
            host: &mut host,
        };
        battle_gfx_animate(&mut context);
        assert_eq!(context.figures.turn, 1);
        assert!(!shared.borrow().built.is_empty());
        context.figures.turn = 1;
        battle_gfx_animate_enemies(&mut context);
        assert!(shared.borrow().built.iter().any(|&(figure, _)| figure == FIRST_ENEMY));
    }
}

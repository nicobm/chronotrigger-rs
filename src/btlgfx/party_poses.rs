//! `party_poses.c`: the party's short poses at the start and at the end of a
//! battle, and everybody's first picture.

use crate::btlgfx::battle_state::{ROW_FALLEN, SETUP_NO_VICTORY_POSE, STATE_FALLEN};
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, MEMBERS};
use crate::btlgfx::numbers::{battle_gfx_angle_between, battle_gfx_facing_of};
use crate::btlgfx::ways::{Point, WaysData};
use crate::data::tables::field::{ANIMATION_STEPS, FigureAnimations};
use crate::runtime::battle::BattleGfxState;
use crate::system::game::Game;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use std::ops::{Deref, DerefMut};
use crate::system::game::BattleRequest;

const POSE_STEPS: usize = 2 * ANIMATION_STEPS;
const POSE_IDLE: u8 = 0x00;
const POSE_ESCAPE: u8 = 0x20;
const POSE_VICTORY: u8 = 0x28;
const POSE_READY: u8 = 0x30;
const POSE_FRAMES: u8 = 64;
const BEFORE_THE_FIRST: u8 = 0xFF;

/// What the party's poses ask of the rest of the battle.
pub trait PartyPosesHost {
    fn nearest_enemy(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        member: usize,
    ) -> u8;
    fn build_picture(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        figure: usize,
        picture: u8,
    );
    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        flow: &mut FlowChain,
    ) -> Flow;
    fn state_shows_not(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        member: usize,
    );
    fn may_not_choose(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        member: u8,
    );
    fn draw_menu(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        game: &Game,
    );
}

/// The state and tables that the party's poses read and change.
pub struct PartyPosesContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub game: &'a Game,
    pub data: &'a WaysData<'a>,
    pub request: &'a BattleRequest,
    pub figure_animations: &'a [FigureAnimations],
    pub figure_animation_poses: &'a [u8],
    pub figure_animation_times: &'a [u8],
    pub host: &'a mut dyn PartyPosesHost,
}

impl Deref for PartyPosesContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for PartyPosesContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `BattleGfxDrawAllFighters`: makes the picture of everybody on the field
/// that they start with, and has the members' animations begin one after
/// the other.
pub fn battle_gfx_draw_all_fighters(context: &mut PartyPosesContext<'_>) {
    for n in 0..FIGHTERS {
        if context.figures.present[n] {
            let picture = context.pictures[n].first_picture;
            context.host.build_picture(context.gfx, context.battle, n, picture);
        }
    }
    for (member, own) in context
        .figures
        .member_figures
        .iter_mut()
        .enumerate()
        .take(MEMBERS)
    {
        own.frame_wait = (member + 1) as u8;
    }
}

/// `PartyPose`: the pictures and their times for the three members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PartyPose {
    frames: u8,
    waits: [u8; MEMBERS],
    steps: [u8; MEMBERS],
    times: [[u8; POSE_STEPS]; MEMBERS],
    pictures: [[u8; POSE_STEPS]; MEMBERS],
}

impl Default for PartyPose {
    fn default() -> Self {
        Self {
            frames: 0,
            waits: [0; MEMBERS],
            steps: [0; MEMBERS],
            times: [[0; POSE_STEPS]; MEMBERS],
            pictures: [[0; POSE_STEPS]; MEMBERS],
        }
    }
}

/// The pictures and their times, by the way each member looks now.
fn take_pose(context: &PartyPosesContext<'_>, all: &mut PartyPose, member: usize, pose: u8) {
    let animation = context
        .figure_animations
        .get(usize::from(context.pictures[member].look.animation))
        .copied()
        .unwrap_or_default();
    let facing = context
        .ways
        .figure_mover(member)
        .map_or(0, |mover| mover.facing as usize);
    let first = usize::from(animation.pose_first)
        + facing * usize::from(animation.steps)
        + usize::from(pose);
    all.waits[member] = (member + 1) as u8;
    all.steps[member] = BEFORE_THE_FIRST;
    for n in 0..POSE_STEPS {
        if !context.figures.present[member] {
            break;
        }
        let time_index = usize::from(animation.time_first) + usize::from(pose) + n;
        all.times[member][n] = context
            .figure_animation_times
            .get(time_index)
            .copied()
            .unwrap_or(0)
            / 2;
        all.pictures[member][n] = context
            .figure_animation_poses
            .get(first + n)
            .copied()
            .unwrap_or(0);
    }
}

/// `BattleGfxPartyPoseStep`: whoever's picture has been shown long enough
/// gets the next one.
fn battle_gfx_party_pose_step(
    context: &mut PartyPosesContext<'_>,
    all: &mut PartyPose,
    fallen_too: bool,
) {
    for member in 0..MEMBERS {
        let fallen = context
            .battle
            .fighters
            .fighters
            .get(member)
            .is_some_and(|fighter| fighter.states[ROW_FALLEN] & STATE_FALLEN != 0);
        if !context.figures.present[member] || (!fallen_too && fallen) {
            continue;
        }
        let wait = all.waits[member].wrapping_sub(1);
        all.waits[member] = wait;
        if wait != 0 {
            continue;
        }
        let now = all.steps[member].wrapping_add(1);
        all.steps[member] = now;
        if usize::from(now) >= POSE_STEPS {
            continue;
        }
        all.waits[member] = all.times[member][usize::from(now)];
        if all.waits[member] != 0 {
            let picture = all.pictures[member][usize::from(now)];
            context.host.build_picture(context.gfx, context.battle, member, picture);
        }
    }
}

/// `BattleGfxPlayPartyPose`: plays a pose of the whole party for 64 frames.
fn battle_gfx_play_party_pose(
    context: &mut PartyPosesContext<'_>,
    flow: &mut FlowChain,
    pose: u8,
    all_make_it: bool,
) -> Flow {
    const BEGINS: u16 = 0;
    const FRAME: u16 = 1;
    const WORK: u16 = 2;
    let (mut at, mut keep) = flow.enter::<PartyPose>();
    let result = loop {
        match at {
            BEGINS => {
                for member in 0..MEMBERS {
                    let chosen = if context.battle.fighters.member_sits_out[member] && !all_make_it {
                        POSE_IDLE
                    } else {
                        pose
                    };
                    take_pose(context, &mut keep, member, chosen);
                }
                at = FRAME;
            }
            FRAME => {
                if keep.frames == POSE_FRAMES {
                    context.figures.turn = 0;
                    break flow_done();
                }
                keep.frames = keep.frames.wrapping_add(1);
                at = WORK;
                break flow_wait();
            }
            WORK => {
                if context.host.screen_work(context.gfx, context.battle, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if keep.frames % 2 == 0 {
                    battle_gfx_party_pose_step(context, &mut keep, all_make_it);
                }
                at = FRAME;
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxPartyFaceEnemies`: turns each member of the party towards the
/// enemy that is nearest.
fn battle_gfx_party_face_enemies(context: &mut PartyPosesContext<'_>) {
    for member in 0..MEMBERS {
        let Some(mover) = context.ways.figure_mover(member) else {
            continue;
        };
        let from = Point {
            x: mover.x,
            y: mover.y,
        };
        let enemy = context.host.nearest_enemy(context.gfx, context.battle, member);
        if !context.figures.present[member] || enemy == FIGHTER_NONE {
            continue;
        }
        let Some(other) = context.ways.figure_mover(usize::from(enemy)) else {
            continue;
        };
        let to = Point {
            x: other.x,
            y: other.y,
        };
        let angle = battle_gfx_angle_between(from, to, context.data.quarter_directions);
        if let Some(facing) = battle_gfx_facing_of(angle, context.data.facing_of_angle)
            && let Some(mover) = context.ways.figure_mover_mut(member)
        {
            mover.facing = facing;
        }
    }
}

/// `BattleGfxPartyReadyPose`: the party makes ready as a battle starts.
pub fn battle_gfx_party_ready_pose(
    context: &mut PartyPosesContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const TURN: u16 = 0;
    const POSE: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            TURN => {
                battle_gfx_party_face_enemies(context);
                at = POSE;
            }
            POSE => {
                if battle_gfx_play_party_pose(context, flow, POSE_READY, false) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxLost`: shows the party's pose when a battle ends without the
/// enemies being beaten, the fallen members' too.
pub fn battle_gfx_lost(context: &mut PartyPosesContext<'_>, flow: &mut FlowChain) -> Flow {
    const WORK: u16 = 0;
    const POSE: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = match at {
        WORK => {
            if context.host.screen_work(context.gfx, context.battle, flow) == Flow::Waits {
                Flow::Waits
            } else {
                context.figures.battle_over = true;
                at = POSE;
                flow_wait()
            }
        }
        POSE => {
            if battle_gfx_play_party_pose(context, flow, POSE_ESCAPE, true) == Flow::Waits {
                Flow::Waits
            } else {
                flow_done()
            }
        }
        _ => flow_done(),
    };
    flow.leave(at, keep, result)
}

/// The enemies stand still, and nobody shows a state any more.
fn end_fight(context: &mut PartyPosesContext<'_>) {
    context.figures.battle_over = true;
    for enemy in context.figures.enemy_motion.iter_mut().take(ENEMIES) {
        enemy.walks = false;
    }
    for member in 0..MEMBERS {
        context.host.state_shows_not(context.gfx, context.battle, member);
    }
}

#[derive(Clone, Copy, Default)]
struct WonKeep {
    closed: u8,
}

/// `BattleGfxWon`: shows the party's pose after the last enemy has fallen.
pub fn battle_gfx_won(context: &mut PartyPosesContext<'_>, flow: &mut FlowChain) -> Flow {
    const WORK: u16 = 0;
    const WINDOWS_CLOSE: u16 = 1;
    const POSE: u16 = 2;
    let (mut at, mut keep) = flow.enter::<WonKeep>();
    let result = loop {
        match at {
            WORK => {
                if context.host.screen_work(context.gfx, context.battle, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                end_fight(context);
                at = WINDOWS_CLOSE;
            }
            WINDOWS_CLOSE => {
                if keep.closed < MEMBERS as u8 {
                    context.host.may_not_choose(context.gfx, context.battle, keep.closed);
                    keep.closed += 1;
                    break flow_wait();
                }
                context.menus.battle_menu.active = FIGHTER_NONE;
                context.host.draw_menu(context.gfx, context.battle, context.game);
                if context.request.setup & SETUP_NO_VICTORY_POSE != 0 {
                    break flow_done();
                }
                at = POSE;
            }
            POSE => {
                if battle_gfx_play_party_pose(context, flow, POSE_VICTORY, false) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Keep the member pose bases visible to callers.
pub const POSE_READY_STEP: u8 = POSE_READY;
pub const POSE_VICTORY_STEP: u8 = POSE_VICTORY;
pub const POSE_ESCAPE_STEP: u8 = POSE_ESCAPE;
pub const POSE_IDLE_STEP: u8 = POSE_IDLE;
pub const NO_FIGHTER: u8 = FIGHTER_NONE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::{Mover, WaysData};
    use crate::data::tables::field::QUARTER_STEPS;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        built: Vec<(usize, u8)>,
        shown_not: Vec<usize>,
        closed: Vec<u8>,
        menus: usize,
        nearest: u8,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl PartyPosesHost for SharedHost {
        fn nearest_enemy(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _member: usize,
        ) -> u8 {
            self.0.borrow().nearest
        }
        fn build_picture(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            figure: usize,
            picture: u8,
        ) {
            self.0.borrow_mut().built.push((figure, picture));
        }
        fn screen_work(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _flow: &mut FlowChain,
        ) -> Flow {
            Flow::Done
        }
        fn state_shows_not(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            member: usize,
        ) {
            self.0.borrow_mut().shown_not.push(member);
        }
        fn may_not_choose(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            member: u8,
        ) {
            self.0.borrow_mut().closed.push(member);
        }
        fn draw_menu(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _game: &Game,
        ) {
            self.0.borrow_mut().menus += 1;
        }
    }

    #[test]
    fn ready_and_won_poses_animate_and_close_windows() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        for present in gfx.figures.present.iter_mut().take(MEMBERS) {
            *present = true;
        }
        gfx.figures.enemy_motion[0].walks = true;
        gfx.pictures[0].first_picture = 1;
        gfx.ways.movers[0] = Mover {
            x: 10,
            y: 10,
            ..Mover::default()
        };
        gfx.ways.movers[3] = Mover {
            x: 60,
            y: 10,
            ..Mover::default()
        };
        let mut battle = crate::battle::state::BattleState::default();
        let game = Game::default();
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let request = BattleRequest::default();
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 1,
            time_first: 0,
        }];
        let poses = vec![7u8; 128];
        let times = vec![4u8; 128];
        let shared = Rc::new(RefCell::new(Host {
            nearest: 3,
            ..Host::default()
        }));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = PartyPosesContext {
            gfx: &mut gfx,
            battle: &mut battle,
            game: &game,
            data: &data,
            request: &request,
            figure_animations: &animations,
            figure_animation_poses: &poses,
            figure_animation_times: &times,
            host: &mut host,
        };
        battle_gfx_draw_all_fighters(&mut context);
        assert_eq!(context.figures.member_figures[0].frame_wait, 1);
        let mut flow = FlowChain::new();
        let mut steps = 0;
        while battle_gfx_party_ready_pose(&mut context, &mut flow) == Flow::Waits && steps < 300 {
            steps += 1;
        }
        assert!(steps > 10);
        assert_eq!(context.figures.turn, 0);
        assert!(!shared.borrow().built.is_empty());
        let mut flow = FlowChain::new();
        let mut steps = 0;
        while battle_gfx_won(&mut context, &mut flow) == Flow::Waits && steps < 20 {
            steps += 1;
        }
        assert_eq!(shared.borrow().closed, vec![0, 1, 2]);
        assert_eq!(shared.borrow().shown_not.len(), 3);
        assert!(!context.figures.enemy_motion[0].walks);
        assert_eq!(context.menus.battle_menu.active, FIGHTER_NONE);
        assert_eq!(shared.borrow().menus, 1);
        assert_eq!(NO_FIGHTER, FIGHTER_NONE);
        let _ = (POSE_READY_STEP, POSE_VICTORY_STEP, POSE_ESCAPE_STEP, POSE_IDLE_STEP);
    }
}

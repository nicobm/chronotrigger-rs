//! `action_show.c`: an action as it is seen, from beginning to end: the loop
//! that runs its animation, and the pictures of the fighters in it.

use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::figures::{
    EFFECT_SPRITES, FIGHTERS, FIRST_ENEMY, FigureMotionState, FigurePicture, MEMBERS,
    Playing,
};
use crate::btlgfx::fighter_pictures::forget_picture;
use crate::btlgfx::script_numbers::{
    POINTS_HP_LOSS, SHOWN_PAGES, ShownPoints,
};
use crate::btlgfx::scripts::{
    ACTION_POINTS, PART_ACTOR, SCRIPT_PARTS, ScriptState,
};
use crate::btlgfx::ways::{Point, WaysState, mover_place};
use crate::data::tables::field::{ANIMATION_STEPS, FigureAnimations};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

/// What playing an action asks of the other display modules.
pub trait ActionShowHost {
    fn script_point(&mut self, number: usize, mover: usize) -> Point;
    fn build_picture(&mut self, figure: usize, picture: u8);
    fn clear_action(&mut self);
    fn set_actors(&mut self);
    fn start_action(&mut self, flow: &mut FlowChain) -> Flow;
    fn menu_and_effect_step(&mut self, flow: &mut FlowChain) -> Flow;
    fn step_action_parts(&mut self);
    fn check_states(&mut self, figures: &mut FigureMotionState);
    fn play_sound_end(&mut self);
}

/// The state and tables that showing an action needs.
pub struct ActionShowContext<'a> {
    pub script: &'a mut ScriptState,
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub ways: &'a WaysState,
    pub fighters: &'a FightersState,
    pub effect: &'a mut crate::btlgfx::screen::EffectState,
    pub shown_points: &'a [[ShownPoints; FIGHTERS]],
    pub figure_animations: &'a [FigureAnimations],
    pub figure_animation_poses: &'a [u8],
    pub figure_animation_times: &'a [u8],
    pub fallen_pictures: &'a [[u8; 4]],
    pub host: &'a mut dyn ActionShowHost,
}

/// `BattleGfxFollowPlaces`: keeps the points that the screen's effects go by
/// on the points they are tied to.
fn battle_gfx_follow_places(context: &mut ActionShowContext<'_>) {
    for n in 0..ACTION_POINTS {
        let tie = context.script.action_show.point_ties[n];
        if tie != 0 {
            let point = context
                .host
                .script_point(usize::from(tie - 1), usize::from(context.script.action_show.actor));
            context.script.action_show.points[n] = point;
        }
    }
}

/// The frames that the present step of a figure's animation stays; 0
/// behind its last.
fn step_time(context: &ActionShowContext<'_>, figure: usize) -> u8 {
    let animation = context
        .figure_animations
        .get(usize::from(context.pictures[figure].look.animation))
        .copied()
        .unwrap_or_default();
    let play = context.pictures[figure].play;
    let index = usize::from(animation.time_first)
        + usize::from(play.pose) * ANIMATION_STEPS
        + usize::from(play.step);
    context
        .figure_animation_times
        .get(index)
        .copied()
        .unwrap_or(0)
}

/// The next step of one figure's animation.
fn play_next_step(context: &mut ActionShowContext<'_>, number: usize) {
    let animation = context
        .figure_animations
        .get(usize::from(context.pictures[number].look.animation))
        .copied()
        .unwrap_or_default();
    let facing = context
        .ways
        .figure_mover(number)
        .map_or(0, |mover| mover.facing as u8);
    context.pictures[number].play.facing = facing;
    let play = &mut context.pictures[number].play;
    play.step = play.step.wrapping_add(1);
    if play.only_step != 0 {
        play.step = play.only_step - 1;
        play.playing = Playing::Not;
    }
    let mut time = step_time(context, number);
    if time == 0 && context.pictures[number].play.playing == Playing::On {
        context.pictures[number].play.step = 0;
        time = step_time(context, number);
    }
    if time == 0 {
        context.pictures[number].play.playing = Playing::Not;
        return;
    }
    context.pictures[number].play.frames = time;
    let play = context.pictures[number].play;
    let index = usize::from(animation.pose_first)
        + usize::from(play.facing) * usize::from(animation.steps)
        + usize::from(play.pose) * ANIMATION_STEPS
        + usize::from(play.step);
    let picture = context
        .figure_animation_poses
        .get(index)
        .copied()
        .unwrap_or(0);
    context.host.build_picture(number, picture);
}

/// `BattleGfxPlayFighters`: moves on the animations that an action's script
/// has started for the figures.
fn battle_gfx_play_fighters(context: &mut ActionShowContext<'_>) {
    for n in 0..FIGHTERS {
        if context.pictures[n].play.frames != 0 {
            context.pictures[n].play.frames -= 1;
        }
        if context.pictures[n].play.playing != Playing::Not
            && context.pictures[n].play.frames == 0
            && !context.figures.sprites_held
        {
            play_next_step(context, n);
        }
    }
}

/// All that an action's animation does in a frame, behind the menus' and
/// the screen's step.
fn step_action(context: &mut ActionShowContext<'_>) {
    battle_gfx_follow_places(context);
    context.host.step_action_parts();
}

/// The effect sprites are gone, and the enemies that the action has moved
/// about walk on from where they are now.
fn leave_the_stage(context: &mut ActionShowContext<'_>) {
    context.figures.colour_round.on = false;
    for sprite in context
        .figures
        .effect_sprites
        .iter_mut()
        .take(EFFECT_SPRITES)
    {
        let play = &mut sprite.play;
        play.playing = Playing::Not;
        play.frames_left = 0;
        play.step = 0;
        play.once_begun = false;
        play.only_step = false;
    }
    for part in PART_ACTOR..SCRIPT_PARTS {
        let figure = context.script.script_actor(part);
        if figure == crate::btlgfx::figures::FIGHTER_NONE {
            break;
        }
        if figure >= FIRST_ENEMY as u8
            && figure < FIGHTERS as u8
            && let Some(mover) = context.ways.figure_mover(usize::from(figure))
        {
            let place = mover_place(mover);
            context.figures.enemy_motion[usize::from(figure) - FIRST_ENEMY].walk_from = place;
        }
    }
}

/// Everybody stands as their state asks for.
fn show_all_states(context: &mut ActionShowContext<'_>) {
    let turn = context.figures.state_turn;
    context.figures.state_turn = 0;
    context.figures.states_round_done = false;
    let mut guard = 0;
    while !context.figures.states_round_done && guard < FIGHTERS + 2 {
        context.host.check_states(context.figures);
        guard += 1;
    }
    context.figures.state_turn = turn;
}

fn member_is_hit(context: &ActionShowContext<'_>) -> bool {
    for &target in &context.script.action_show.targets {
        if target == crate::btlgfx::figures::FIGHTER_NONE {
            break;
        }
        if target < MEMBERS as u8 {
            return true;
        }
    }
    false
}

/// `BattleGfxFindFallen`: finds which members this action brings down.
fn battle_gfx_find_fallen(context: &mut ActionShowContext<'_>) {
    let Some(page) = context.shown_points.first() else {
        return;
    };
    for member in 0..MEMBERS {
        let shown = page.get(member).copied().unwrap_or_default();
        let hp = context
            .fighters
            .fighters
            .get(member)
            .map_or(0, |fighter| fighter.hp);
        context.figures.member_figures[member].falls =
            shown.kind == POINTS_HP_LOSS && shown.points != 0 && hp != 0 && hp <= shown.points;
    }
}

/// Shows those who have just fallen lying, the way they were facing.
fn show_fallen(context: &mut ActionShowContext<'_>) {
    for member in 0..MEMBERS {
        if context.figures.member_figures[member].falls {
            context.figures.member_figures[member].falls = false;
            let character = usize::from(context.figures.member_figures[member].character);
            let facing = context
                .ways
                .figure_mover(member)
                .map_or(0, |mover| mover.facing as usize);
            let picture = context
                .fallen_pictures
                .get(character)
                .and_then(|pictures| pictures.get(facing))
                .copied()
                .unwrap_or(0);
            context.host.build_picture(member, picture);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct ActKeep {
    member_hit: bool,
}

/// `BattleGfxShowAction`, `BattleGfxForgetPicturesSent`: shows one action
/// of the battle from beginning to end.
pub fn battle_gfx_act(context: &mut ActionShowContext<'_>, flow: &mut FlowChain) -> Flow {
    const CLEAR: u16 = 0;
    const FORGET: u16 = 1;
    const MENUS_FIRST: u16 = 2;
    const START: u16 = 3;
    const FRAME: u16 = 4;
    const MENUS: u16 = 5;
    const EFFECT: u16 = 6;
    const CLEAN_UP: u16 = 7;
    const FALL: u16 = 8;
    const LIE: u16 = 9;
    const LEAVE: u16 = 10;
    let (mut at, mut keep) = flow.enter::<ActKeep>();
    let result = loop {
        match at {
            CLEAR => {
                context.figures.walks_held = true;
                context.host.clear_action();
                at = FORGET;
                break flow_wait();
            }
            FORGET => {
                for picture in context.pictures.iter_mut().take(FIGHTERS) {
                    forget_picture(picture);
                }
                at = MENUS_FIRST;
                break flow_wait();
            }
            MENUS_FIRST => {
                if context.host.menu_and_effect_step(flow) == Flow::Waits {
                    break Flow::Waits;
                }
                context.script.action_show.playing = true;
                context.host.set_actors();
                at = START;
            }
            START => {
                if context.host.start_action(flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = FRAME;
                break flow_wait();
            }
            FRAME => {
                battle_gfx_play_fighters(context);
                at = MENUS;
            }
            MENUS => {
                if context.host.menu_and_effect_step(flow) == Flow::Waits {
                    break Flow::Waits;
                }
                step_action(context);
                if !context.script.action_show.ended {
                    at = FRAME;
                    break flow_wait();
                }
                context.host.play_sound_end();
                at = EFFECT;
                break flow_wait();
            }
            EFFECT => {
                if context.host.menu_and_effect_step(flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if context.effect.running {
                    break flow_wait();
                }
                leave_the_stage(context);
                keep.member_hit = member_is_hit(context);
                at = CLEAN_UP;
                break flow_wait();
            }
            CLEAN_UP => {
                context.host.clear_action();
                show_all_states(context);
                if !keep.member_hit {
                    break flow_done();
                }
                battle_gfx_find_fallen(context);
                at = FALL;
                break flow_wait();
            }
            FALL => {
                show_fallen(context);
                at = LIE;
                break flow_wait();
            }
            LIE => {
                at = LEAVE;
                break flow_wait();
            }
            LEAVE => break flow_done(),
            _ => break flow_done(),
        }
    };
    if result == Flow::Done {
        context.script.action_show.playing = false;
    }
    flow.leave(at, keep, result)
}

/// Keep shown-page and action-point sizes visible to callers.
pub const RESULT_PAGES: usize = 4;
pub const SHOWN_PAGE_COUNT: usize = SHOWN_PAGES;
pub const POINT_COUNT: usize = ACTION_POINTS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::screen::EffectState;
    use crate::btlgfx::ways::{Facing, Mover, WaysState};
    use crate::data::tables::field::FigureAnimations;
    use crate::system::flow::{Flow, FlowChain};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        built: Vec<(usize, u8)>,
        clear: usize,
        actors: usize,
        starts: usize,
        menus: usize,
        parts: usize,
        checks: usize,
        sounds_end: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ActionShowHost for SharedHost {
        fn script_point(&mut self, _number: usize, _mover: usize) -> Point {
            Point { x: 7, y: 8 }
        }
        fn build_picture(&mut self, figure: usize, picture: u8) {
            self.0.borrow_mut().built.push((figure, picture));
        }
        fn clear_action(&mut self) {
            self.0.borrow_mut().clear += 1;
        }
        fn set_actors(&mut self) {
            self.0.borrow_mut().actors += 1;
        }
        fn start_action(&mut self, _flow: &mut FlowChain) -> Flow {
            self.0.borrow_mut().starts += 1;
            Flow::Done
        }
        fn menu_and_effect_step(&mut self, _flow: &mut FlowChain) -> Flow {
            self.0.borrow_mut().menus += 1;
            Flow::Done
        }
        fn step_action_parts(&mut self) {
            self.0.borrow_mut().parts += 1;
        }
        fn check_states(&mut self, figures: &mut FigureMotionState) {
            let mut host = self.0.borrow_mut();
            host.checks += 1;
            figures.state_turn = figures.state_turn.wrapping_add(1);
            if usize::from(figures.state_turn) == FIGHTERS {
                figures.states_round_done = true;
                figures.state_turn = FIRST_ENEMY as u8;
            }
        }
        fn play_sound_end(&mut self) {
            self.0.borrow_mut().sounds_end += 1;
        }
    }

    #[test]
    fn act_flow_runs_script_frames_shows_fallen_and_cleans_up() {
        let mut script = ScriptState::default();
        script.action_show.ended = true;
        script.action_show.actor = 0;
        script.action_show.targets[0] = 0;
        script.action_show.targets[1] = crate::btlgfx::figures::FIGHTER_NONE;
        script.action_show.point_ties[0] = 1;
        let mut figures = FigureMotionState::default();
        figures.present[0] = true;
        figures.member_figures[0].character = 0;
        figures.state_turn = 0;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].look.animation = 0;
        pictures[0].play.playing = Playing::On;
        pictures[0].play.pose = 0;
        pictures[0].play.step = 0;
        pictures[0].play.frames = 0;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            facing: Facing::Down,
            ..Mover::default()
        };
        let mut fighters = FightersState::default();
        fighters.fighters[0].hp = 5;
        let mut effect = EffectState::default();
        let mut page = [ShownPoints::default(); FIGHTERS];
        page[0] = ShownPoints {
            points: 10,
            kind: POINTS_HP_LOSS,
        };
        let mut pages = [[ShownPoints::default(); FIGHTERS]; SHOWN_PAGES];
        pages[0] = page;
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 1,
            time_first: 0,
        }];
        let poses = vec![6u8; 64];
        let times = vec![2u8; 64];
        let fallen = vec![[5u8; 4]; 8];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = ActionShowContext {
            script: &mut script,
            figures: &mut figures,
            pictures: &mut pictures,
            ways: &ways,
            fighters: &fighters,
            effect: &mut effect,
            shown_points: &pages,
            figure_animations: &animations,
            figure_animation_poses: &poses,
            figure_animation_times: &times,
            fallen_pictures: &fallen,
            host: &mut host,
        };
        let mut flow = FlowChain::new();
        let mut frames = 0;
        while battle_gfx_act(&mut context, &mut flow) == Flow::Waits && frames < 30 {
            frames += 1;
        }
        assert!(frames >= 5);
        assert!(!context.script.action_show.playing);
        assert_eq!(context.script.action_show.points[0], Point { x: 7, y: 8 });
        assert_eq!(shared.borrow().actors, 1);
        assert_eq!(shared.borrow().starts, 1);
        assert!(shared.borrow().menus >= 2);
        assert!(shared.borrow().parts >= 1);
        assert_eq!(shared.borrow().clear, 2);
        assert_eq!(shared.borrow().sounds_end, 1);
        assert_eq!(shared.borrow().checks, FIGHTERS);
        assert!(!context.figures.member_figures[0].falls);
        assert!(shared.borrow().built.iter().any(|&(figure, picture)| figure == 0 && picture == 5));
        let _ = (RESULT_PAGES, SHOWN_PAGE_COUNT, POINT_COUNT);
    }
}

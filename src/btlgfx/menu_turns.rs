//! `menu_turns.c`: the menu's turn, one frame in four, a round of the
//! battle's display, and the line of those who may choose a command.

use crate::btlgfx::battle_state::{MENU_OPEN, MENU_WAITS, SETUP_NO_ESCAPE};
use crate::btlgfx::command_window::is_member;
use crate::btlgfx::effect_waits::SoundHost;
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::btlgfx::menus::{
    HELP_NONE, LEVEL_COMMANDS, MenusState, WINDOW_DRAW_AGAIN,
};
use crate::runtime::battle::BattleGfxState;
use std::ops::{Deref, DerefMut};
use crate::data::tables::battle_gfx::WindowFrameCells;
use crate::sound::{SOUND_EFFECT_LOWER, SOUND_MIDDLE};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::Game;

/// What the menu's turn asks of the drawing/navigation and the screen.
pub trait MenuTurnHost {
    fn draw_menu(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState, game: &Game);
    fn menu_buttons(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState, game: &Game);
    fn menu_hands(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState, game: &Game);
    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        flow: &mut FlowChain,
    ) -> Flow;
    fn animate(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState);
    fn enemies_wander(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState);
    fn find_all_boxes(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState);
    fn tech_help(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        game: &Game,
        technique: u8,
    );
}

/// The state and tables that the menu's turn reads and changes.
pub struct MenuTurnsContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub game: &'a Game,
    pub window_frames: &'a [WindowFrameCells],
    pub setup: u8,
    pub sound: &'a mut dyn SoundHost,
    pub host: &'a mut dyn MenuTurnHost,
}

impl Deref for MenuTurnsContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for MenuTurnsContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

fn menu_sound(context: &mut MenuTurnsContext<'_>, sound: u8) {
    context
        .sound
        .request(SOUND_EFFECT_LOWER, sound, SOUND_MIDDLE, 0);
}

/// `BattleGfxHandSound`: plays the sound of the hand.
pub fn battle_gfx_hand_sound(context: &mut MenuTurnsContext<'_>) {
    const SOUND_HAND: u8 = 0;
    menu_sound(context, SOUND_HAND);
}

/// The place in line; how many are in it if the member is not.
fn place_in_line(menus: &MenusState, member: u8) -> usize {
    let length = usize::from(menus.battle_menu.line_length);
    let mut place = 0;
    while place < length && menus.battle_menu.line[place] != member {
        place += 1;
    }
    place
}

/// Those behind a place in line move up.
fn leave_line(menus: &mut MenusState, mut place: usize) {
    let length = usize::from(menus.battle_menu.line_length);
    while place + 1 < length {
        menus.battle_menu.line[place] = menus.battle_menu.line[place + 1];
        place += 1;
    }
    if menus.battle_menu.line_length > 0 {
        menus.battle_menu.line_length -= 1;
    }
    let length = usize::from(menus.battle_menu.line_length);
    if let Some(slot) = menus.battle_menu.line.get_mut(length) {
        *slot = FIGHTER_NONE;
    }
}

/// `BattleGfxQueueMember`: a member's gauge is full: he takes his place at
/// the end of the line of those who may choose.
pub fn battle_gfx_queue_member(
    gfx: &mut BattleGfxState,
    battle: &mut crate::battle::state::BattleState,
    sound: &mut dyn SoundHost,
    member: u8,
) {
    const SOUND_READY: u8 = 0x42;
    let member_usize = usize::from(member);
    if member_usize >= MEMBERS {
        return;
    }
    let length = usize::from(gfx.menus.battle_menu.line_length);
    if gfx.menus.battle_menu.window_open[member_usize]
        || place_in_line(&gfx.menus, member) != length
    {
        return;
    }
    if length >= MEMBERS {
        return;
    }
    battle.fighters.member_orders[member_usize].menu = MENU_OPEN;
    gfx.menus.battle_menu.line[length] = member;
    gfx.menus.battle_menu.line_length += 1;
    gfx.menus.battle_menu.line[length + 1] = FIGHTER_NONE;
    gfx.menus.battle_menu.command_hand[member_usize] =
        gfx.menus.battle_menu.command_kept[member_usize];
    sound.request(SOUND_EFFECT_LOWER, SOUND_READY, SOUND_MIDDLE, 0);
}

/// `BattleGfxQueueMember` through a menu-turn context.
pub fn battle_gfx_may_choose(context: &mut MenuTurnsContext<'_>, member: u8) {
    let MenuTurnsContext {
        gfx, battle, sound, ..
    } = context;
    battle_gfx_queue_member(gfx, battle, &mut **sound, member);
}

/// `BattleGfxOpenNextWindow`: opens the command window of the first in line.
fn open_next_window(menus: &mut MenusState) {
    if menus.battle_menu.line_length == 0 {
        return;
    }
    let member = menus.battle_menu.line[0];
    // The original's opening shift wrote the last place from the one before
    // it instead of the other way round, leaving the third member in the
    // line twice when three were queued.
    let line = menus.battle_menu.line;
    menus.battle_menu.line[0] = line[1];
    menus.battle_menu.line[1] = line[2];
    menus.battle_menu.line[3] = line[2];
    menus.battle_menu.line_length = menus.battle_menu.line_length.saturating_sub(1);
    let member_usize = usize::from(member);
    if member_usize >= MEMBERS {
        return;
    }
    menus.battle_menu.technique_hand[member_usize] =
        menus.battle_menu.technique_place_kept[member_usize];
    menus.battle_menu.window_open[member_usize] = true;
    menus.battle_menu.windows_open = menus.battle_menu.windows_open.saturating_add(1);
    menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
    if !is_member(menus.battle_menu.active) {
        menus.battle_menu.active = member;
    }
}

/// Whatever the active member was choosing is given up.
fn give_menu_up(gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState) {
    gfx.menus.battle_menu.put_aside = false;
    gfx.menus.battle_menu.panel_held = false;
    gfx.menus.battle_menu.quick_attack = false;
    gfx.menus.battle_menu.level = LEVEL_COMMANDS;
    // The original did not reset the item hand's drawn place here, so a
    // member who fell with the items open left the next one at the same
    // place without a hand or arrows drawn.
    gfx.menus.battle_targets.picking = false;
    gfx.menus.battle_targets.hand = 0;
    battle.fighters.battle_waits = false;
    gfx.menus.battle_menu.active = gfx.menus.first_open_window();
}

/// `BattleGfxRemoveMember`: a member can no longer choose.
pub fn battle_gfx_remove_member(
    gfx: &mut BattleGfxState,
    battle: &mut crate::battle::state::BattleState,
    window_frames: &[crate::data::tables::battle_gfx::WindowFrameCells],
    member: u8,
) {
    let member_usize = usize::from(member);
    if member_usize >= MEMBERS {
        return;
    }
    if !gfx.menus.battle_menu.window_open[member_usize] {
        let length = usize::from(gfx.menus.battle_menu.line_length);
        let place = place_in_line(&gfx.menus, member);
        if place != length {
            leave_line(&mut gfx.menus, place);
        }
        return;
    }
    gfx.menus.battle_menu.window_open[member_usize] = false;
    gfx.menus.battle_menu.windows_open =
        gfx.menus.battle_menu.windows_open.saturating_sub(1);
    gfx.menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
    if member == gfx.menus.battle_menu.active {
        give_menu_up(gfx, battle);
    }
    gfx.menus.clear_window_layer(window_frames);
}

/// `BattleGfxRemoveMember` through a menu-turn context.
pub fn battle_gfx_may_not_choose(context: &mut MenuTurnsContext<'_>, member: u8) {
    let MenuTurnsContext {
        gfx,
        battle,
        window_frames,
        ..
    } = context;
    battle_gfx_remove_member(gfx, battle, window_frames, member);
}

/// `BattleGfxMenuStep`: gives the menu its turn if it is time for it.
pub fn battle_gfx_menu_step(context: &mut MenuTurnsContext<'_>) {
    if !context.menus.battle_menu.turn_waits {
        return;
    }
    context.menus.battle_menu.turn_waits = false;
    open_next_window(&mut context.gfx.menus);
    context.host.draw_menu(context.gfx, context.battle, context.game);
    context.host.menu_buttons(context.gfx, context.battle, context.game);
    context.host.menu_hands(context.gfx, context.battle, context.game);
}

/// `BattleGfxMenuAndEffectStep`: the menu's turn while an action is played,
/// and the screen's work.
pub fn battle_gfx_menu_and_effect_step(
    context: &mut MenuTurnsContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const MENU: u16 = 0;
    const SCREEN: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            MENU => {
                battle_gfx_menu_step(context);
                at = SCREEN;
            }
            SCREEN => {
                if context.host.screen_work(context.gfx, context.battle, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Whoever tries to run where nobody can is told so, once in a battle.
fn answer_escape(context: &mut MenuTurnsContext<'_>) {
    const HELP_NO_ESCAPE: u8 = 0x75;
    if context.menus.escape_held_frames == 0
        || (context.setup & SETUP_NO_ESCAPE) == 0
    {
        return;
    }
    context.menus.escape_held_frames = 0;
    if !context.menus.escape_tried {
        context.menus.escape_tried = true;
        context.host.tech_help(context.gfx, context.battle, context.game, HELP_NONE);
        context.host.tech_help(context.gfx, context.battle, context.game, HELP_NO_ESCAPE);
    }
}

/// `BattleGfxFrame`: one round of the battle's display, two frames long.
pub fn battle_gfx_frame(context: &mut MenuTurnsContext<'_>, flow: &mut FlowChain) -> Flow {
    const BEGINS: u16 = 0;
    const FIRST_FRAME: u16 = 1;
    const SECOND_FRAME: u16 = 2;
    let (mut at, keep) = flow.enter::<()>();
    let result = match at {
        BEGINS => {
            if !context.battle.fighters.defeat_shown {
                context.figures.walks_held = false;
                answer_escape(context);
            }
            at = FIRST_FRAME;
            flow_wait()
        }
        FIRST_FRAME => {
            if context.host.screen_work(context.gfx, context.battle, flow) == Flow::Waits {
                Flow::Waits
            } else {
                context.host.animate(context.gfx, context.battle);
                context.host.enemies_wander(context.gfx, context.battle);
                context.host.find_all_boxes(context.gfx, context.battle);
                at = SECOND_FRAME;
                flow_wait()
            }
        }
        SECOND_FRAME => {
            if context.host.screen_work(context.gfx, context.battle, flow) == Flow::Waits {
                Flow::Waits
            } else {
                battle_gfx_menu_step(context);
                context.host.enemies_wander(context.gfx, context.battle);
                context.host.find_all_boxes(context.gfx, context.battle);
                flow_done()
            }
        }
        _ => flow_done(),
    };
    flow.leave(at, keep, result)
}

/// Keep `MENU_WAITS` visible for callers that inspect member order states.
pub const ORDER_WAITS: u8 = MENU_WAITS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::WINDOW_NONE;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        draws: usize,
        buttons: usize,
        hands: usize,
        screen_waits: usize,
        animates: usize,
        wanders: usize,
        boxes: usize,
        helps: Vec<u8>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl MenuTurnHost for SharedHost {
        fn draw_menu(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _game: &Game) {
            self.0.borrow_mut().draws += 1;
        }
        fn menu_buttons(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _game: &Game) {
            self.0.borrow_mut().buttons += 1;
        }
        fn menu_hands(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _game: &Game) {
            self.0.borrow_mut().hands += 1;
        }
        fn screen_work(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().screen_waits += 1;
            Flow::Done
        }
        fn animate(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState) {
            self.0.borrow_mut().animates += 1;
        }
        fn enemies_wander(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState) {
            self.0.borrow_mut().wanders += 1;
        }
        fn find_all_boxes(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState) {
            self.0.borrow_mut().boxes += 1;
        }
        fn tech_help(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _game: &Game,
            technique: u8,
        ) {
            self.0.borrow_mut().helps.push(technique);
        }
    }

    #[derive(Default)]
    struct Sound {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    struct SharedSound(Rc<RefCell<Sound>>);

    impl SoundHost for SharedSound {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.0
                .borrow_mut()
                .requests
                .push((command, value_1, value_2, value_3));
        }
    }

    #[test]
    fn queue_opens_and_closes_windows_and_runs_frames() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.menus.battle_menu.active = FIGHTER_NONE;
        gfx.menus.battle_menu.drawn = WINDOW_NONE;
        gfx.menus.escape_held_frames = 5;
        let mut battle = crate::battle::state::BattleState::default();
        let game = Game::default();
        let shared_sound = Rc::new(RefCell::new(Sound::default()));
        let mut sound = SharedSound(Rc::clone(&shared_sound));
        let shared_host = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared_host));
        let frames = vec![[[crate::video::picture::Cell::default(); 32]; 6]; 3];
        let mut context = MenuTurnsContext {
            gfx: &mut gfx,
            battle: &mut battle,
            game: &game,
            window_frames: &frames,
            setup: SETUP_NO_ESCAPE,
            sound: &mut sound,
            host: &mut host,
        };
        battle_gfx_may_choose(&mut context, 0);
        battle_gfx_may_choose(&mut context, 1);
        assert_eq!(context.menus.battle_menu.line_length, 2);
        assert_eq!(
            shared_sound.borrow().requests[0],
            (SOUND_EFFECT_LOWER, 0x42, SOUND_MIDDLE, 0)
        );
        context.menus.battle_menu.turn_waits = true;
        battle_gfx_menu_step(&mut context);
        assert_eq!(context.menus.battle_menu.windows_open, 1);
        assert_eq!(context.menus.battle_menu.active, 0);
        assert_eq!(shared_host.borrow().draws, 1);
        context.menus.battle_menu.item_hand_drawn = crate::btlgfx::menus::ListPlace {
            row: 1,
            top: 2,
        };
        battle_gfx_may_not_choose(&mut context, 0);
        assert_eq!(context.menus.battle_menu.windows_open, 0);
        assert_eq!(context.menus.battle_menu.active, FIGHTER_NONE);
        // The original did not reset the drawn item hand when its member left.
        assert_eq!(
            context.menus.battle_menu.item_hand_drawn,
            crate::btlgfx::menus::ListPlace { row: 1, top: 2 }
        );
        // Three in line: the original's shift left the third member twice.
        context.menus.battle_menu.line = [0, 1, 2, 0];
        context.menus.battle_menu.line_length = 3;
        context.menus.battle_menu.window_open = [false; 3];
        context.menus.battle_menu.windows_open = 0;
        context.menus.battle_menu.active = FIGHTER_NONE;
        context.menus.battle_menu.turn_waits = true;
        battle_gfx_menu_step(&mut context);
        assert_eq!(context.menus.battle_menu.line_length, 2);
        assert_eq!(context.menus.battle_menu.line[0], 1);
        assert_eq!(context.menus.battle_menu.line[1], 2);
        assert_eq!(context.menus.battle_menu.line[2], 2);
        assert_eq!(context.menus.battle_menu.line[3], 2);
        context.menus.battle_menu.window_open = [false; 3];
        context.menus.battle_menu.windows_open = 0;
        context.menus.battle_menu.active = FIGHTER_NONE;
        context.menus.battle_menu.line_length = 0;
        let mut flow_chain = FlowChain::new();
        assert_eq!(battle_gfx_frame(&mut context, &mut flow_chain), Flow::Waits);
        assert_eq!(battle_gfx_frame(&mut context, &mut flow_chain), Flow::Waits);
        assert_eq!(battle_gfx_frame(&mut context, &mut flow_chain), Flow::Done);
        assert_eq!(shared_host.borrow().animates, 1);
        assert_eq!(shared_host.borrow().wanders, 2);
        assert_eq!(shared_host.borrow().boxes, 2);
        assert!(!context.figures.walks_held);
        assert_eq!(ORDER_WAITS, MENU_WAITS);
    }
}

//! `menu_turns.c`: the menu's turn, one frame in four, a round of the
//! battle's display, and the line of those who may choose a command.

use crate::btlgfx::battle_state::{
    FightersState, MENU_OPEN, MENU_WAITS, SETUP_NO_ESCAPE,
};
use crate::btlgfx::command_window::is_member;
use crate::btlgfx::effect_waits::SoundHost;
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS, FigureMotionState};
use crate::btlgfx::menus::{
    HELP_NONE, LEVEL_COMMANDS, ListPlace, MenusState, WINDOW_DRAW_AGAIN, WINDOW_NONE,
};
use crate::btlgfx::screen::BattleScreen;
use crate::data::tables::battle_gfx::WindowFrameCells;
use crate::sound::{SOUND_EFFECT_LOWER, SOUND_MIDDLE};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

/// What the menu's turn asks of the drawing/navigation and the screen.
pub trait MenuTurnHost {
    fn draw_menu(&mut self);
    fn menu_buttons(&mut self);
    fn menu_hands(&mut self);
    fn screen_work(&mut self) -> Flow;
    fn animate(&mut self);
    fn enemies_wander(&mut self);
    fn find_all_boxes(&mut self);
    fn tech_help(&mut self, technique: u8);
}

/// The state and tables that the menu's turn reads and changes.
pub struct MenuTurnsContext<'a> {
    pub menus: &'a mut MenusState,
    pub figures: &'a mut FigureMotionState,
    pub fighters: &'a mut FightersState,
    pub screen: &'a mut BattleScreen,
    pub window_frames: &'a [WindowFrameCells],
    pub setup: u8,
    pub sound: &'a mut dyn SoundHost,
    pub host: &'a mut dyn MenuTurnHost,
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
pub fn battle_gfx_may_choose(context: &mut MenuTurnsContext<'_>, member: u8) {
    const SOUND_READY: u8 = 0x42;
    let member_usize = usize::from(member);
    if member_usize >= MEMBERS {
        return;
    }
    let length = usize::from(context.menus.battle_menu.line_length);
    if context.menus.battle_menu.window_open[member_usize]
        || place_in_line(context.menus, member) != length
    {
        return;
    }
    if length >= MEMBERS {
        return;
    }
    context.fighters.member_orders[member_usize].menu = MENU_OPEN;
    context.menus.battle_menu.line[length] = member;
    context.menus.battle_menu.line_length += 1;
    context.menus.battle_menu.line[length + 1] = FIGHTER_NONE;
    context.menus.battle_menu.command_hand[member_usize] =
        context.menus.battle_menu.command_kept[member_usize];
    menu_sound(context, SOUND_READY);
}

/// `BattleGfxOpenNextWindow`: opens the command window of the first in line.
fn open_next_window(menus: &mut MenusState) {
    if menus.battle_menu.line_length == 0 {
        return;
    }
    let member = menus.battle_menu.line[0];
    leave_line(menus, 0);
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
fn give_menu_up(context: &mut MenuTurnsContext<'_>) {
    context.menus.battle_menu.put_aside = false;
    context.menus.battle_menu.panel_held = false;
    context.menus.battle_menu.quick_attack = false;
    context.menus.battle_menu.level = LEVEL_COMMANDS;
    context.menus.battle_menu.item_hand_drawn = ListPlace {
        row: WINDOW_NONE,
        top: WINDOW_NONE,
    };
    context.menus.battle_targets.picking = false;
    context.menus.battle_targets.hand = 0;
    context.fighters.battle_waits = false;
    context.menus.battle_menu.active = context.menus.first_open_window();
}

/// `BattleGfxRemoveMember`: a member can no longer choose.
pub fn battle_gfx_may_not_choose(context: &mut MenuTurnsContext<'_>, member: u8) {
    let member_usize = usize::from(member);
    if member_usize >= MEMBERS {
        return;
    }
    if !context.menus.battle_menu.window_open[member_usize] {
        let length = usize::from(context.menus.battle_menu.line_length);
        let place = place_in_line(context.menus, member);
        if place != length {
            leave_line(context.menus, place);
        }
        return;
    }
    context.menus.battle_menu.window_open[member_usize] = false;
    context.menus.battle_menu.windows_open =
        context.menus.battle_menu.windows_open.saturating_sub(1);
    context.menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
    if member == context.menus.battle_menu.active {
        give_menu_up(context);
    }
    context.menus.clear_window_layer(context.window_frames);
}

/// `BattleGfxMenuStep`: gives the menu its turn if it is time for it.
pub fn battle_gfx_menu_step(context: &mut MenuTurnsContext<'_>) {
    if !context.menus.battle_menu.turn_waits {
        return;
    }
    context.menus.battle_menu.turn_waits = false;
    open_next_window(context.menus);
    context.host.draw_menu();
    context.host.menu_buttons();
    context.host.menu_hands();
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
                if context.host.screen_work() == Flow::Waits {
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
        context.host.tech_help(HELP_NONE);
        context.host.tech_help(HELP_NO_ESCAPE);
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
            if !context.fighters.defeat_shown {
                context.figures.walks_held = false;
                answer_escape(context);
            }
            at = FIRST_FRAME;
            flow_wait()
        }
        FIRST_FRAME => {
            if context.host.screen_work() == Flow::Waits {
                Flow::Waits
            } else {
                context.host.animate();
                context.host.enemies_wander();
                context.host.find_all_boxes();
                at = SECOND_FRAME;
                flow_wait()
            }
        }
        SECOND_FRAME => {
            if context.host.screen_work() == Flow::Waits {
                Flow::Waits
            } else {
                battle_gfx_menu_step(context);
                context.host.enemies_wander();
                context.host.find_all_boxes();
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
        fn draw_menu(&mut self) {
            self.0.borrow_mut().draws += 1;
        }
        fn menu_buttons(&mut self) {
            self.0.borrow_mut().buttons += 1;
        }
        fn menu_hands(&mut self) {
            self.0.borrow_mut().hands += 1;
        }
        fn screen_work(&mut self) -> Flow {
            self.0.borrow_mut().screen_waits += 1;
            Flow::Done
        }
        fn animate(&mut self) {
            self.0.borrow_mut().animates += 1;
        }
        fn enemies_wander(&mut self) {
            self.0.borrow_mut().wanders += 1;
        }
        fn find_all_boxes(&mut self) {
            self.0.borrow_mut().boxes += 1;
        }
        fn tech_help(&mut self, technique: u8) {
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
        let mut menus = MenusState::default();
        menus.battle_menu.active = FIGHTER_NONE;
        menus.battle_menu.drawn = WINDOW_NONE;
        menus.escape_held_frames = 5;
        let mut figures = FigureMotionState::default();
        let mut fighters = FightersState::default();
        let mut screen = BattleScreen::default();
        let shared_sound = Rc::new(RefCell::new(Sound::default()));
        let mut sound = SharedSound(Rc::clone(&shared_sound));
        let shared_host = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared_host));
        let frames = vec![[[crate::video::picture::Cell::default(); 32]; 6]; 3];
        let mut context = MenuTurnsContext {
            menus: &mut menus,
            figures: &mut figures,
            fighters: &mut fighters,
            screen: &mut screen,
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
        battle_gfx_may_not_choose(&mut context, 0);
        assert_eq!(context.menus.battle_menu.windows_open, 0);
        assert_eq!(context.menus.battle_menu.active, FIGHTER_NONE);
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

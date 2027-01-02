//! `tech_steps.c`: the steps of the technique screen: choosing a character,
//! one of their techniques, and whom to heal with it.

use crate::video::picture::VideoResources;
use crate::data::tables::items::{TechniqueGroup, TechniqueRecord};
use crate::data::tables::CHARACTERS;
use crate::data::tables::menus::TechniqueHeal;
use crate::data::tables::text::NAME_ROW;
use crate::menu::bag_items::menu_copy_chosen_member;
use crate::menu::healing::Healing;
use crate::menu::pad_cursor::menu_list_edge;
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::tech_known::{
    menu_tech_cost, menu_tech_explain, menu_tech_list_choose, menu_tech_list_write, TechHost,
};
use crate::menu::tech_lists::{
    first_tech_of, MenuTechState, TECH_DOUBLE, TECH_KINDS, TECH_LINES_PARTS, TECH_LINES_SCREEN,
    TECH_MEMBER_PLACES, TECH_SINGLE, TECH_TARGET_COLUMNS, TECH_TARGET_COLUMN,
    TECH_TARGET_PLACES, TECH_TRIPLE,
};
use crate::menu::tech_members::{
    menu_tech_draw_members, menu_tech_list_bar, menu_tech_place_figure,
    menu_tech_panels_rest, menu_tech_scroll_members, LIST_TECH_CHOOSE_LAYERS,
};
use crate::menu::tech_screen::{
    menu_tech_close, menu_tech_list_step, menu_tech_mark_kind, menu_tech_open,
};
use crate::menu::tech_target::{menu_tech_check_target, menu_tech_open_targets, menu_tech_show_user};
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_show, MenuFigure, MenuPart, MenuState, FIGURE_ALONE, FIGURES_CHARACTERS,
    LOOK_FIRST_PALETTE, MENU_CANCEL, MENU_CONFIRM, PRESSED_LEFT, PRESSED_RIGHT, SLOT_BAR,
    SLOT_SECOND_HAND, SLOT_TEXT, SHIFTS_THIRD,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, PARTY};
use crate::video::picture::Picture;

const HEALS_HP: u8 = 0x80;
const HEALS_MP: u8 = 0x40;
const FOR_ALL: u8 = 0x01;
const CASTING: u8 = 0x10;
const HELD_STEPS: [u8; CHARACTERS] = [3, 5, 4, 0, 3, 6, 4];

/// What the technique steps ask of the task loop, buttons and healing.
pub trait TechStepsHost: TechHost {
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_back_to_main(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture);
    fn menu_tasks_stop(&mut self, slots: u16);
    fn menu_task_hold(&mut self, slot: u8, held: bool);
    fn menu_task_pause_frames(&mut self, chain: &mut FlowChain, frames: u8) -> Flow;
    fn menu_start_all_hands(&mut self, state: &mut MenuState);
    fn menu_heal_and_show(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow;
}

const SLOT_BIT: fn(u8) -> u16 = |slot| 1u16 << slot;

/// `MenuTechsBegin`: step 0 of the technique screen: opens it.
pub fn menu_techs_begin(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn TechStepsHost,
) -> Flow {
    host.menu_cursor_sound(state);
    state.menu_step = state.menu_step.wrapping_add(1);
    menu_tech_open(state, text, game, picture, host);
    flow_done()
}

#[allow(clippy::too_many_arguments)]
fn menu_techs_move_member(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    names: &[[u8; NAME_ROW]],
    records: &[TechniqueRecord],
    groups: &[TechniqueGroup],
    host: &mut dyn TechStepsHost,
) -> Flow {
    const MOVE: u16 = 0;
    const GLIDE: u16 = 1;
    const MOVED: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    if at == MOVE {
        if state.cursor.pressed_directions & PRESSED_RIGHT != 0 {
            state.tech.tech_kind = (state.tech.tech_kind + 1) % TECH_KINDS as u8;
        } else if state.cursor.pressed_directions & PRESSED_LEFT != 0 {
            state.tech.tech_kind =
                (state.tech.tech_kind + TECH_KINDS as u8 - 1) % TECH_KINDS as u8;
        }
        let pad_now = state.pad_now;
        let mut repeat = state.repeat_afresh;
        let scrolls = menu_list_edge(state, pad_now, &mut repeat);
        state.repeat_afresh = false;
        at = if scrolls { GLIDE } else { MOVED };
    }
    if at == GLIDE && menu_tech_scroll_members(chain, state, text, game, host) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    state.tech.tech_member_cursor = state
        .cursor
        .menu_cursor
        .wrapping_sub(TECH_MEMBER_PLACES as u8);
    let mut tech = state.tech.clone();
    menu_tech_list_choose(game, state, text, &mut tech, groups, names, records);
    state.tech = tech;
    menu_tech_mark_kind(state, text);
    let tech = state.tech.clone();
    crate::menu::tech_known::menu_tech_name_kind(state, text, &tech, resources, host);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
    let flow = flow_done();
    chain.leave(at, keep, flow)
}

/// `MenuTechsChooseMember`: step 2: the player goes along the characters,
/// and between single, double and triple techniques.
#[allow(clippy::too_many_arguments)]
pub fn menu_techs_choose_member(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    names: &[[u8; NAME_ROW]],
    records: &[TechniqueRecord],
    groups: &[TechniqueGroup],
    host: &mut dyn TechStepsHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = if at == CHOOSING {
        state.member_before = text.place_and_member_before;
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            if state.tech.techs_listed == 0 {
                host.menu_sound_one(state);
                flow_done()
            } else {
                host.menu_cursor_sound(state);
                state.cursor.menu_cursor = state.tech.tech_first_cursor;
                state.menu_step = state.menu_step.wrapping_add(1);
                text.help_text_anew = true;
                menu_tech_show_user(state, text, game, picture, host);
                menu_tech_list_bar(state, text, game, records, groups, host);
                flow_done()
            }
        } else if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            host.menu_back_to_main(state, text, game, picture);
            flow_done()
        } else {
            at = MOVING;
            let flow = menu_techs_move_member(
                chain, state, text, &*game, resources, names, records, groups, host,
            );
            if flow == Flow::Waits {
                flow_wait()
            } else {
                if text.place_and_member_before != state.member_before {
                    state.member_before = text.place_and_member_before;
                    host.menu_cursor_sound(state);
                }
                flow_done()
            }
        }
    } else if at == MOVING {
        let flow = menu_techs_move_member(
            chain, state, text, &*game, resources, names, records, groups, host,
        );
        if flow == Flow::Waits {
            flow_wait()
        } else {
            if text.place_and_member_before != state.member_before {
                state.member_before = text.place_and_member_before;
                host.menu_cursor_sound(state);
            }
            flow_done()
        }
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

/// `MenuTechsDrawWindows`: step 1: sets up which layers are seen while a
/// character is chosen, and goes on into step 2 at once.
#[allow(clippy::too_many_arguments)]
pub fn menu_techs_draw_windows(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    names: &[[u8; NAME_ROW]],
    records: &[TechniqueRecord],
    groups: &[TechniqueGroup],
    host: &mut dyn TechStepsHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GOING_ON: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = if at == BEGIN {
        host.menu_commands_run(state, text, LIST_TECH_CHOOSE_LAYERS);
        state.menu_step = state.menu_step.wrapping_add(1);
        at = GOING_ON;
        menu_techs_choose_member(chain, state, text, game, picture, resources, names, records, groups, host)
    } else if at == GOING_ON {
        menu_techs_choose_member(chain, state, text, game, picture, resources, names, records, groups, host)
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

fn close_list(state: &mut MenuState, text: &mut MenuTextState, game: &Game, host: &mut dyn TechStepsHost) {
    host.menu_tasks_stop(SLOT_BIT(SLOT_TEXT));
    host.menu_cursor_sound(state);
    state.menu_step = state.menu_step.wrapping_sub(1);
    host.menu_characters_hide(state);
    if let Some(figure) = state.figures.get_mut(FIGURE_ALONE) {
        figure.hidden = true;
    }
    state.cursor.menu_cursor = state
        .tech
        .tech_member_cursor
        .wrapping_add(TECH_MEMBER_PLACES as u8);
    state.tech.tech_chosen = 0;
    menu_tech_draw_members(state, text, game, host);
    crate::menu::menu_show(state, MenuPart::Layer1Text, text.jp);
}

fn can_be_used(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    records: &[TechniqueRecord],
) -> bool {
    let chosen = usize::from(state.tech.tech_chosen);
    if text.member_is_waiting
        || !state
            .tech
            .tech_for_menu
            .get(chosen)
            .copied()
            .unwrap_or(false)
    {
        return false;
    }
    state.tech.tech_user_row = state.tech.tech_member_row();
    text.member_row = state.tech.tech_user_row;
    let _ = menu_copy_chosen_member(game, text);
    let tech = state.tech.clone();
    menu_tech_cost(text, &tech, records);
    text.member_copy.mp >= u16::from(text.text_cost)
}

#[allow(clippy::too_many_arguments)]
fn open_targets(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    technique_heals: &[TechniqueHeal],
    technique_records: &[TechniqueRecord],
    host: &mut dyn TechStepsHost,
) {
    let chosen = usize::from(state.tech.tech_chosen);
    let heal = technique_heals.get(chosen).copied().unwrap_or_default();
    let reach = technique_records.get(chosen).map_or(0, |record| record.reach);
    state.heal.healing = Healing {
        hp: heal.heals & HEALS_HP != 0,
        mp: heal.heals & HEALS_MP != 0,
        for_all: reach & FOR_ALL != 0,
        everything: false,
        always_the_same: false,
        strength: text.member_copy.with_gear.magic,
        times: heal.amount,
    };
    host.menu_task_hold(SLOT_BAR, true);
    state.menu_step = state.menu_step.wrapping_add(1);
    state.cursor.menu_cursor = TECH_TARGET_PLACES as u8;
    state.second_hand.second_hand_row = TECH_TARGET_PLACES as u8;
    state.heal.target_first_row = TECH_TARGET_PLACES as u8;
    state.heal.target_row = 0;
    if state.heal.healing.for_all {
        host.menu_start_all_hands(state);
    }
    menu_tech_open_targets(state, text, game, technique_records, host);
}

/// `MenuTechsChooseTech`: step 3: the player goes along the list of
/// techniques and uses one that heals, or goes back to the characters.
#[allow(clippy::too_many_arguments)]
pub fn menu_techs_choose_tech(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    names: &[[u8; NAME_ROW]],
    records: &[TechniqueRecord],
    groups: &[TechniqueGroup],
    heals: &[TechniqueHeal],
    host: &mut dyn TechStepsHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = if at == CHOOSING {
        state.lines_on = if text.jp && state.tech.tech_kind != TECH_SINGLE {
            TECH_LINES_PARTS
        } else {
            TECH_LINES_SCREEN
        };
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            state.cursor.menu_cursor = state.tech.tech_first_cursor;
            if can_be_used(state, text, game, records) {
                host.menu_cursor_sound(state);
                open_targets(state, text, game, heals, records, host);
            } else {
                host.menu_sound_one(state);
            }
            flow_done()
        } else if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            close_list(state, text, game, host);
            flow_done()
        } else {
            at = MOVING;
            let flow = menu_tech_list_step(
                chain, state, text, game, resources, names, records, groups, host,
            );
            if flow == Flow::Waits {
                flow_wait()
            } else {
                flow_done()
            }
        }
    } else if at == MOVING {
        let flow = menu_tech_list_step(
            chain, state, text, game, resources, names, records, groups, host,
        );
        if flow == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        }
    } else {
        flow_done()
    };
    let _ = (picture, CASTING, HELD_STEPS, TECH_DOUBLE, TECH_TRIPLE, first_tech_of, MenuTechState::default);
    chain.leave(at, keep, flow)
}

fn close_targets(state: &mut MenuState, text: &mut MenuTextState, game: &Game, host: &mut dyn TechStepsHost) {
    host.menu_cursor_sound(state);
    state.cursor.menu_cursor = state.tech.tech_first_cursor;
    state.menu_step = state.menu_step.wrapping_sub(1);
    host.menu_characters_hide(state);
    text.member_row = state.tech.tech_member_row();
    let _ = menu_copy_chosen_member(game, text);
    host.menu_task_hold(SLOT_BAR, false);
    host.menu_tasks_stop(SLOT_BIT(SLOT_SECOND_HAND));
    menu_shift_columns(
        state,
        SHIFTS_THIRD,
        false,
        TECH_TARGET_COLUMN as u8,
        TECH_TARGET_COLUMNS as u8,
        0,
        0,
    );
    crate::menu::menu_show(state, MenuPart::Layer1Text, text.jp);
}

fn user_casts(state: &mut MenuState, casts: bool) {
    let number = state
        .figures
        .get(FIGURE_ALONE)
        .map_or(0, |figure| figure.number);
    if let Some(figure) = state.figures.get_mut(FIGURE_ALONE) {
        figure.movement = if casts { CASTING } else { 0 };
        figure.once = casts;
        figure.step_after = if casts {
            HELD_STEPS
                .get(usize::from(number % CHARACTERS as u8))
                .copied()
                .unwrap_or(0)
        } else {
            0
        };
    }
}

/// `MenuTechsChooseTarget`: step 4: the player chooses whom the technique is
/// for, and it is used, or goes back to the list.
#[allow(clippy::too_many_arguments)]
pub fn menu_techs_choose_target(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    records: &[TechniqueRecord],
    host: &mut dyn TechStepsHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const CASTING_STEP: u16 = 1;
    const HEALING: u16 = 2;
    const CASTING_FRAMES: u8 = 10;
    let (mut at, keep) = chain.enter::<()>();
    let mut stop = false;
    if at == CHOOSING {
        host.menu_read_buttons(state);
        menu_tech_check_target(state, text, game, records, host);
        if state.cursor.menu_buttons & MENU_CONFIRM == 0 {
            if state.cursor.menu_buttons & MENU_CANCEL != 0 {
                close_targets(state, text, game, host);
            }
            stop = true;
        } else if !state.heal.target_can_use {
            host.menu_sound_one(state);
            stop = true;
        } else {
            user_casts(state, true);
            at = CASTING_STEP;
        }
    }
    let mut waits = false;
    if !stop && at == CASTING_STEP {
        if host.menu_task_pause_frames(chain, CASTING_FRAMES) == Flow::Waits {
            waits = true;
        } else {
            at = HEALING;
        }
    }
    if !stop && !waits && at == HEALING {
        if host.menu_heal_and_show(chain, state, text, game, picture) == Flow::Waits {
            waits = true;
        } else {
            user_casts(state, false);
            let row = usize::from(state.tech.tech_user_row);
            let character = usize::from(
                text.member_list.get(row).copied().unwrap_or(0) % CHARACTERS as u8,
            );
            if let Some(user) = game.characters.get_mut(character) {
                let cost = u16::from(text.text_cost);
                user.mp = user.mp.saturating_sub(cost);
            }
            menu_tech_open_targets(state, text, game, records, host);
        }
    }
    let flow = if waits { flow_wait() } else { flow_done() };
    let _ = (PARTY, LOOK_FIRST_PALETTE, menu_tech_place_figure, menu_tech_panels_rest, menu_tech_close, menu_tech_explain, menu_tech_list_write, FIGURES_CHARACTERS, MenuFigure::default);
    chain.leave(at, keep, flow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        buttons: u8,
    }
    impl TechHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_help_start(
            &mut self,
            _state: &mut MenuState,
            _text_state: &mut MenuTextState,
            _resources: &mut VideoResources,
            _number: u8,
            _column: u8,
            _row: u8,
            _rows: u8,
            _speed: u8,
        ) {
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_name_and_colour(&mut self, _text: &mut MenuTextState) {}
        fn menu_characters_hide(&mut self, _state: &mut MenuState) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, _slot: u8) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game) {}
        fn menu_mark_worn_accessories(&mut self, _state: &MenuState, _game: &mut Game) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool { false }
    }
    impl TechStepsHost for Host {
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = self.buttons;
        }
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_tasks_stop(&mut self, _slots: u16) {}
        fn menu_task_hold(&mut self, _slot: u8, _held: bool) {}
        fn menu_task_pause_frames(&mut self, _chain: &mut FlowChain, _frames: u8) -> Flow {
            flow_done()
        }
        fn menu_start_all_hands(&mut self, _state: &mut MenuState) {}
        fn menu_heal_and_show(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
        ) -> Flow {
            flow_done()
        }
    }

    #[test]
    fn tech_steps_begin_move_member_and_choose_target_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut game = Game::default();
        let mut text = MenuTextState {
            party_count: 1,
            members_shown_count: 1,
            member_list: [0; crate::system::game::MARCHERS + 1],
            members_count: 1,
            ..MenuTextState::default()
        };
        let names = vec![[0x41; NAME_ROW]; crate::data::tables::items::TECHNIQUES];
        let records = vec![TechniqueRecord::default(); crate::data::tables::items::TECHNIQUES];
        let groups = vec![TechniqueGroup::default(); 30];
        let _heals = vec![TechniqueHeal::default(); crate::data::tables::items::TECHNIQUES];
        let mut host = Host { buttons: 0 };
        assert_eq!(
            menu_techs_begin(&mut state, &mut text, &mut game, &mut picture, &mut host),
            Flow::Done
        );
        assert_eq!(state.menu_step, 1);
        let mut chain = FlowChain::new();
        state.tech.tech_member_cursor = 0;
        state.tech.tech_kind = 0;
        state.cursor.pressed_directions = PRESSED_RIGHT;
        state.tech.tech_known[0] = true;
        let flow = menu_techs_move_member(
            &mut chain,
            &mut state,
            &mut text,
            &game,
            &mut resources,
            &names,
            &records,
            &groups,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.tech.tech_kind, 1);

        host.buttons = MENU_CONFIRM;
        state.heal.target_can_use = true;
        state.tech.tech_user_row = 0;
        state.menu_step = 4;
        let mut chain2 = FlowChain::new();
        let flow = menu_techs_choose_target(
            &mut chain2,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &records,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert!(!state.heal.healing.hp);
    }
}

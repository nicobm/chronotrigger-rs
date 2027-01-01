//! `event_belongings.c`: event commands for items, money, hit points and
//! magic points, and the menu's screens that a script opens.

use crate::battle::item_and_money_services::{
    battle_add_item, battle_add_money, battle_can_pay, battle_has_item, battle_pay,
    battle_take_item,
};
use crate::field::{
    event_byte, event_go_on, event_if, event_low_byte, event_stop, event_variable,
    event_variable_mut, event_word, EventNext, FieldState,
};
use crate::menu::field_jobs::{
    FieldJobsHost, menu_count_item, menu_fill_hit_points, menu_fill_magic_points,
    menu_set_saved_mark,
};
use crate::menu::text_codes::MenuTextState;
use crate::system::game::Game;

/// `EventOpenMenu`: command $C8.
#[must_use]
pub fn event_open_menu(state: &mut FieldState, at: u16) -> EventNext {
    if state.field_requests.menu {
        return event_stop(at);
    }
    if state.field_requests.menu_done {
        state.field_requests.menu_done = false;
        return event_go_on(at.wrapping_add(2));
    }
    state.field_requests.menu_asked = event_byte(state, at.wrapping_add(1));
    state.field_requests.menu = true;
    event_stop(at)
}

/// `EventIfItem`: command $C9.
#[must_use]
pub fn event_if_item(state: &FieldState, game: &Game, at: u16) -> EventNext {
    event_if(
        state,
        battle_has_item(game, event_byte(state, at.wrapping_add(1))),
        at.wrapping_add(2),
    )
}

/// `EventAddItem`: command $CA.
#[must_use]
pub fn event_add_item(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let _ = battle_add_item(game, event_byte(state, at.wrapping_add(1)));
    event_go_on(at.wrapping_add(2))
}

/// `EventAddItemByVariable`: command $C7.
#[must_use]
pub fn event_add_item_by_variable(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let _ = battle_add_item(game, event_variable(state, at.wrapping_add(1)) as u8);
    event_go_on(at.wrapping_add(2))
}

/// `EventRemoveItem`: command $CB.
#[must_use]
pub fn event_remove_item(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let _ = battle_take_item(game, event_byte(state, at.wrapping_add(1)));
    event_go_on(at.wrapping_add(2))
}

/// `EventCountItem`: command $D7.
#[must_use]
pub fn event_count_item(state: &mut FieldState, game: &Game, at: u16) -> EventNext {
    let count = menu_count_item(game, event_byte(state, at.wrapping_add(1)));
    if let Some(variable) = event_variable_mut(state, at.wrapping_add(2)) {
        event_low_byte(variable, count);
    }
    event_go_on(at.wrapping_add(3))
}

/// `EventIfMoney`: command $CC.
#[must_use]
pub fn event_if_money(state: &FieldState, game: &Game, at: u16) -> EventNext {
    event_if(
        state,
        battle_can_pay(game, u32::from(event_word(state, at.wrapping_add(1)))),
        at.wrapping_add(3),
    )
}

/// `EventAddMoney`: command $CD.
#[must_use]
pub fn event_add_money(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let _ = battle_add_money(game, u32::from(event_word(state, at.wrapping_add(1))));
    event_go_on(at.wrapping_add(3))
}

/// `EventRemoveMoney`: command $CE.
#[must_use]
pub fn event_remove_money(state: &FieldState, game: &mut Game, at: u16) -> EventNext {
    let _ = battle_pay(game, u32::from(event_word(state, at.wrapping_add(1))));
    event_go_on(at.wrapping_add(3))
}

/// `EventRestoreAll`: command $F8.
pub fn event_restore_all(
    _state: &FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldJobsHost,
    at: u16,
) -> EventNext {
    menu_fill_hit_points(game, text, screen_colours, host);
    menu_fill_magic_points(game, text, screen_colours, host);
    event_stop(at.wrapping_add(1))
}

/// `EventRestoreHitPoints`: command $F9.
pub fn event_restore_hit_points(
    _state: &FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldJobsHost,
    at: u16,
) -> EventNext {
    menu_fill_hit_points(game, text, screen_colours, host);
    event_stop(at.wrapping_add(1))
}

/// `EventRestoreMagicPoints`: command $FA.
pub fn event_restore_magic_points(
    _state: &FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldJobsHost,
    at: u16,
) -> EventNext {
    menu_fill_magic_points(game, text, screen_colours, host);
    event_stop(at.wrapping_add(1))
}

/// `EventMarkSaveMemory`: command $FF $9F.
pub fn event_mark_save_memory(
    _state: &FieldState,
    text: &mut MenuTextState,
    host: &mut dyn FieldJobsHost,
    at: u16,
) -> EventNext {
    menu_set_saved_mark(text, host);
    event_stop(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;
    use crate::system::game::Game;

    struct Host {
        updates: usize,
        marks: usize,
    }
    impl FieldJobsHost for Host {
        fn menu_save_check(&mut self, _text: &mut MenuTextState, _place: u8) -> u8 {
            0
        }
        fn menu_update_party(
            &mut self,
            _game: &mut Game,
            _text: &mut MenuTextState,
            _screen_colours: &mut [u16; 256],
        ) {
            self.updates += 1;
        }
        fn saved_common_write(&mut self, _text: &MenuTextState) {
            self.marks += 1;
        }
    }

    #[test]
    fn belongings_commands_use_bag_money_health_and_menu() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let mut screen = [0u16; 256];
        let mut host = Host {
            updates: 0,
            marks: 0,
        };
        state.script_data[1] = 1;
        let _ = event_add_item(&state, &mut game, 0);
        assert!(battle_has_item(&game, 1));
        state.script_data[1] = 1;
        assert!(event_if_item(&state, &game, 0).more);
        state.script_data[1] = 0;
        state.event_variables[0] = 2;
        let _ = event_add_item_by_variable(&state, &mut game, 0);
        assert!(battle_has_item(&game, 2));
        state.script_data[1] = 1;
        state.script_data[2] = 0;
        let _ = event_count_item(&mut state, &game, 0);
        assert_eq!(state.event_variables[0], 1);
        state.script_data[1] = 0x10;
        state.script_data[2] = 0;
        state.script_data[3] = 0;
        let _ = event_add_money(&state, &mut game, 0);
        assert_eq!(game.money, 16);
        assert!(event_if_money(&state, &game, 0).more);
        let _ = event_remove_money(&state, &mut game, 0);
        assert_eq!(game.money, 0);
        state.script_data[1] = 1;
        let _ = event_remove_item(&state, &mut game, 0);
        assert!(!battle_has_item(&game, 1));
        game.characters[0].hp_most = 100;
        game.characters[0].hp = 10;
        game.characters[0].mp_most = 20;
        game.characters[0].mp = 1;
        let next = event_restore_all(&state, &mut game, &mut text, &mut screen, &mut host, 0);
        assert_eq!(next.at, 1);
        assert_eq!(game.characters[0].hp, 100);
        assert_eq!(game.characters[0].mp, 20);
        assert_eq!(host.updates, 2);
        let _ = event_restore_hit_points(&state, &mut game, &mut text, &mut screen, &mut host, 0);
        let _ = event_restore_magic_points(&state, &mut game, &mut text, &mut screen, &mut host, 0);
        assert_eq!(host.updates, 4);
        let _ = event_mark_save_memory(&state, &mut text, &mut host, 0);
        assert_eq!(host.marks, 1);
        state.field_requests.menu = true;
        let next = event_open_menu(&mut state, 0);
        assert!(!next.more);
        state.field_requests.menu = false;
        state.field_requests.menu_done = true;
        let next = event_open_menu(&mut state, 0);
        assert_eq!(next.at, 2);
        assert!(!state.field_requests.menu_done);
    }
}

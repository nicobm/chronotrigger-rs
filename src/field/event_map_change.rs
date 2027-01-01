//! `event_map_change.c`: event commands that take the party elsewhere or into
//! a battle.

use crate::field::event_movies::WAY_PLACE;
use crate::field::{
    event_byte, event_go_on, event_stop, event_variable, event_word, EventNext, FieldState,
};
use crate::system::game::{Arrival, BattleRequest, Game};

const FULL_BRIGHTNESS: u8 = 15;
const DESTINATION_BYTES: u16 = 5;

fn destination(state: &FieldState, at: u16) -> Arrival {
    const PLACE: u16 = 0x01FF;
    const FACING: u16 = 0x000F;
    const FACING_MARK: u16 = 0x0080;
    let where_ = event_word(state, at.wrapping_add(1));
    Arrival {
        place: where_ & PLACE,
        x: event_byte(state, at.wrapping_add(3)),
        y: event_byte(state, at.wrapping_add(4)),
        facing: (((where_ >> 9) & FACING) | ((where_ >> 8) & FACING_MARK)) as u8,
    }
}

/// `EventBattle`: command $D8.
#[must_use]
pub fn event_battle(
    state: &mut FieldState,
    request: &mut BattleRequest,
    at: u16,
) -> EventNext {
    if state.field_requests.battle {
        return event_stop(at);
    }
    if state.field_requests.battle_done {
        state.field_requests.battle_done = false;
        return event_stop(at.wrapping_add(3));
    }
    request.setup = event_byte(state, at.wrapping_add(1));
    request.options = event_byte(state, at.wrapping_add(2));
    state.field_requests.battle = true;
    state.field_party.player_control = false;
    event_stop(at)
}

fn ask_to_leave(state: &mut FieldState, at: u16, to: Arrival) -> EventNext {
    if !state.field_requests.leave {
        state.exit_taken = to;
        state.field_requests.leave = true;
        state.field_screen.brightness = FULL_BRIGHTNESS;
    }
    event_stop(at)
}

/// `EventGoToPlace`: command $E0.
#[must_use]
pub fn event_go_to_place(state: &mut FieldState, at: u16) -> EventNext {
    let to = destination(state, at);
    ask_to_leave(state, at, to)
}

/// `EventGoToPlaceByVariables`: command $E2.
#[must_use]
pub fn event_go_to_place_by_variables(state: &mut FieldState, at: u16) -> EventNext {
    let to = Arrival {
        place: event_variable(state, at.wrapping_add(1)),
        x: event_variable(state, at.wrapping_add(2)) as u8,
        y: event_variable(state, at.wrapping_add(3)) as u8,
        facing: event_variable(state, at.wrapping_add(4)) as u8,
    };
    ask_to_leave(state, at, to)
}

/// `EventSetPlaceAfter`: command $DC.
#[must_use]
pub fn event_set_place_after(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    game.entered = destination(state, at);
    event_go_on(at.wrapping_add(DESTINATION_BYTES))
}

/// `EventSetPlace`: command $DD.
#[must_use]
pub fn event_set_place(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    game.arrival = destination(state, at);
    event_go_on(at.wrapping_add(DESTINATION_BYTES))
}

/// `EventSetPlaceNoFade`: command $DE.
#[must_use]
pub fn event_set_place_no_fade(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    state.no_fade_in = true;
    event_set_place(state, game, at)
}

/// `EventGoToPlaceAtOnce`: command $E1.
#[must_use]
pub fn event_go_to_place_at_once(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    state.exit_taken = destination(state, at);
    game.left = game.arrival.clone();
    game.arrival = state.exit_taken.clone();
    state.field_leaves.leave(WAY_PLACE, 0);
    event_stop(at)
}

/// `EventGoToPlaceNoFade`: command $DF.
#[must_use]
pub fn event_go_to_place_no_fade(state: &mut FieldState, game: &mut Game, at: u16) -> EventNext {
    state.no_fade_in = true;
    event_go_to_place_at_once(state, game, at)
}

/// `EventAllowExits`: command $E3.
#[must_use]
pub fn event_allow_exits(state: &mut FieldState, at: u16) -> EventNext {
    state.field_party.player_control = event_byte(state, at.wrapping_add(1)) != 0;
    event_go_on(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;

    #[test]
    fn map_change_commands_destinations_battle_and_leave() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        state.script_data[1] = 0x34;
        state.script_data[2] = 0x12;
        state.script_data[3] = 5;
        state.script_data[4] = 6;
        state.script_data[11] = 1;
        state.script_data[12] = 2;
        let next = event_go_to_place(&mut state, 0);
        assert!(!next.more);
        assert!(state.field_requests.leave);
        assert_eq!(state.exit_taken.place, 0x0034);
        assert_eq!(state.exit_taken.x, 5);
        assert_eq!(state.exit_taken.y, 6);
        assert_eq!(state.exit_taken.facing, 9);
        assert_eq!(state.field_screen.brightness, 15);
        let next = event_set_place_after(&mut state, &mut game, 0);
        assert!(next.more);
        assert_eq!(next.at, 5);
        assert_eq!(game.entered.place, 0x0034);
        let _ = event_set_place_no_fade(&mut state, &mut game, 0);
        assert!(state.no_fade_in);
        assert_eq!(game.arrival.place, 0x0034);
        state.event_variables[0] = 7;
        state.event_variables[1] = 8;
        state.event_variables[2] = 9;
        state.event_variables[3] = 1;
        state.field_requests.leave = false;
        state.script_data[11] = 0;
        state.script_data[12] = 1;
        state.script_data[13] = 2;
        state.script_data[14] = 3;
        let next = event_go_to_place_by_variables(&mut state, 10);
        assert!(!next.more);
        assert_eq!(state.exit_taken.place, 7);
        assert_eq!(state.exit_taken.facing, 1);
        state.field_requests.leave = false;
        state.field_party.player_control = true;
        game.arrival = Arrival { place: 7, ..Arrival::default() };
        let next = event_go_to_place_at_once(&mut state, &mut game, 0);
        assert!(!next.more);
        assert_eq!(game.left.place, 7);
        assert_eq!(game.arrival.place, 0x0034);
        assert_eq!(state.field_leaves.way, WAY_PLACE);
        let _ = event_go_to_place_no_fade(&mut state, &mut game, 0);
        assert!(state.no_fade_in);
        state.script_data[21] = 2;
        state.script_data[22] = 3;
        let next = event_battle(&mut state, &mut request, 20);
        assert!(!next.more);
        assert!(state.field_requests.battle);
        assert_eq!(request.setup, 2);
        assert_eq!(request.options, 3);
        assert!(!state.field_party.player_control);
        state.field_requests.battle = false;
        state.field_requests.battle_done = true;
        let next = event_battle(&mut state, &mut request, 20);
        assert_eq!(next.at, 23);
        let next = event_allow_exits(&mut state, 20);
        assert_eq!(next.at, 22);
        assert!(state.field_party.player_control);
    }
}

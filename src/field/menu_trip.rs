//! `menu_trip.c`: the player's way out of the map for a while: the menu and
//! the exchange of party members, and what the field loads anew after it.

use crate::field::dialogue_window::{field_dialogue_again, field_move_choice};
use crate::field::event_movies::WAY_PLACE;
use crate::field::object_ahead::{object_column, object_row};
use crate::field::object_shown::object_sprites_clear;
use crate::field::{
    party_object, FieldMap, FieldObject, FieldState, CHOICE_NONE, DIALOGUE_BOTTOM, DIALOGUE_NONE,
    DIALOGUE_TOP, LAYER_3, NO_OBJECT, OWN_SCRIPT_GATHER, PARTY_IS_THERE, PARTY_ONE_GOES,
    PARTY_TWO_GO, SCRIPT_BYTES,
};
use crate::input::pads::{PadButtons, WORK_EXCHANGE, WORK_MENU};
use crate::menu::menu_open::MENU_GAME_BEGINS;
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::{
    member_there, story_byte, BattleRequest, CharacterNumber, Game, CHARACTERS, PARTY,
};
use crate::world::TouchChoice;

const EXCHANGE_FROM: u8 = 0x49;
const MENU_MAIN: u8 = 1;
const MENU_EXCHANGE: u8 = 5;

/// What the menu trip asks of the place loading, scripts and menu screens.
pub trait FieldMenuTripHost {
    fn field_find_record(&mut self, game: &Game);
    fn field_load_tile_graphics(&mut self, state: &mut FieldState);
    fn map_load_layer3_tiles(&mut self, state: &mut FieldState, field_map: &mut FieldMap);
    fn map_load_colours(&mut self, state: &mut FieldState);
    fn map_clear_layer_state(&mut self, state: &mut FieldState, field_map: &mut FieldMap);
    fn map_layers_load(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    );
    fn event_load_script(&mut self, state: &mut FieldState, game: &Game);
    fn event_run_place_script(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
    );
    fn object_pose_make(&mut self, state: &mut FieldState, object: u8);
    fn event_restart_object(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        object: u8,
        battle_request: &mut BattleRequest,
    );
    fn menu_open(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        code: u8,
        argument: u8,
        answer: &mut u8,
    ) -> Flow;
    fn field_show_again(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow;
    fn field_frame_ends(&mut self) -> Flow;
}

/// `FieldLeaveForMenu`: gets the field ready for a menu: the leader's tile
/// and facing are kept.
pub fn field_leave_for_menu(state: &FieldState, game: &mut Game) {
    if let Some(index) = party_object(state, 0)
        && let Some(leader) = state.field_objects.get(index)
    {
        game.arrival.x = object_column(leader);
        game.arrival.y = object_row(leader);
        game.arrival.facing = leader.facing;
    }
}

fn load_script(state: &mut FieldState, game: &Game, host: &mut dyn FieldMenuTripHost) {
    let start = OWN_SCRIPT_GATHER as usize;
    let tail = state
        .script_data
        .get(start..SCRIPT_BYTES)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    host.event_load_script(state, game);
    if let Some(dest) = state.script_data.get_mut(start..SCRIPT_BYTES)
        && dest.len() == tail.len()
    {
        dest.copy_from_slice(&tail);
    }
}

fn end_gathering(state: &mut FieldState) {
    if state.field_party.gathering != PARTY_TWO_GO
        && state.field_party.gathering != PARTY_ONE_GOES
    {
        return;
    }
    let leader_pos = party_object(state, 0)
        .and_then(|index| state.field_objects.get(index))
        .map(|leader| (leader.x, leader.y));
    if let Some((x, y)) = leader_pos {
        for member in 1..PARTY {
            if let Some(index) = party_object(state, member)
                && let Some(follower) = state.field_objects.get_mut(index)
            {
                follower.x = x;
                follower.y = y;
            }
        }
    }
    state.field_party.player_control = true;
    state.field_party.gathering = PARTY_IS_THERE;
}

/// `FieldComeBackFromMenu`: loads the place again after a menu.
pub fn field_come_back_from_menu(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    host: &mut dyn FieldMenuTripHost,
) {
    let waves = state.field_screen.waves[LAYER_3];
    host.field_find_record(game);
    host.field_load_tile_graphics(state);
    host.map_load_layer3_tiles(state, field_map);
    host.map_load_colours(state);
    host.map_clear_layer_state(state, field_map);
    host.map_layers_load(state, game, field_map);
    load_script(state, game, host);
    state.field_screen.waves[LAYER_3] = waves;
    host.event_run_place_script(state, game, battle_request);
    if state.field_party.large_object != NO_OBJECT {
        let object = state.field_party.large_object;
        host.object_pose_make(state, object);
    }
    if state.dialogue.step != DIALOGUE_NONE {
        field_dialogue_again(state);
    }
    end_gathering(state);
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct MemberPlace {
    there: bool,
    x: u16,
    y: u16,
    upper_priority: u8,
    lower_priority: u8,
}

fn place_of(state: &FieldState, member: usize) -> MemberPlace {
    let Some(object) = party_object(state, member)
        .and_then(|index| state.field_objects.get(index))
    else {
        return MemberPlace::default();
    };
    MemberPlace {
        there: true,
        x: object.x,
        y: object.y,
        upper_priority: object.upper_priority,
        lower_priority: object.lower_priority,
    }
}

/// `FieldTakeNewParty`: if the menu has changed who is in the party, starts
/// the characters' objects anew and puts the new members where the old ones
/// stood.
pub fn field_take_new_party(
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    host: &mut dyn FieldMenuTripHost,
) {
    let known = state.field_party.known;
    if game.march.get(0..known.len()) == Some(&known[..]) {
        return;
    }
    let places = [
        place_of(state, 0),
        place_of(state, 1),
        place_of(state, 2),
    ];
    let trail_places = state.field_party.trail_places;
    const ORDER: [u8; CHARACTERS] = [
        CharacterNumber::Crono as u8,
        CharacterNumber::Marle as u8,
        CharacterNumber::Lucca as u8,
        CharacterNumber::Frog as u8,
        CharacterNumber::Robo as u8,
        CharacterNumber::Ayla as u8,
        CharacterNumber::Magus as u8,
    ];
    for character in ORDER {
        let Some(object) = state
            .field_party
            .characters
            .get(usize::from(character))
            .copied()
        else {
            continue;
        };
        if object != NO_OBJECT {
            host.event_restart_object(state, game, object, battle_request);
        }
    }
    if let Some(march) = game.march.get(0..known.len()) {
        state.field_party.known.copy_from_slice(march);
    }
    for member in 0..PARTY {
        let place = if places.get(member).is_some_and(|place| place.there) {
            places[member]
        } else {
            places[0]
        };
        if !member_there(game, member)
            && let Some(slot) = state.field_party.members.get_mut(member)
        {
            *slot = NO_OBJECT;
        }
        if let Some(index) = party_object(state, member)
            && place.there
            && let Some(object) = state.field_objects.get_mut(index)
        {
            object.x = place.x;
            object.y = place.y;
            object.upper_priority = place.upper_priority;
            object.lower_priority = place.lower_priority;
        }
    }
    state.field_party.trail_places = trail_places;
}

fn visit(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    menu: u8,
    host: &mut dyn FieldMenuTripHost,
) -> Flow {
    const IN_MENU: u16 = 0;
    const SHOW: u16 = 1;
    #[derive(Clone, Copy, Default)]
    struct VisitKeep {
        answer: u8,
    }
    let (mut at, mut keep) = chain.enter::<VisitKeep>();
    let flow = loop {
        match at {
            IN_MENU => {
                if host.menu_open(chain, state, game, menu, 0, &mut keep.answer) == Flow::Waits {
                    at = IN_MENU;
                    break Flow::Waits;
                }
                if keep.answer == MENU_GAME_BEGINS {
                    state.field_leaves.leave(WAY_PLACE, 0);
                    at = IN_MENU;
                    break flow_done();
                }
                field_come_back_from_menu(
                    state,
                    game,
                    field_map,
                    battle_request,
                    host,
                );
                field_take_new_party(state, game, battle_request, host);
                object_sprites_clear(state);
                at = SHOW;
            }
            _ => {
                if host.field_show_again(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                ) == Flow::Waits
                {
                    at = SHOW;
                    break Flow::Waits;
                }
                at = SHOW;
                break flow_done();
            }
        }
    };
    chain.leave(at, keep, flow)
}

/// `FieldOpenExchange`: opens the screen where party members are exchanged,
/// then loads the place again and shows it with the party as it is now.
pub fn field_open_exchange(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    host: &mut dyn FieldMenuTripHost,
) -> Flow {
    visit(chain, state, game, field_map, battle_request, MENU_EXCHANGE, host)
}

fn darkens(state: &mut FieldState, play_time_stopped: &mut bool) -> bool {
    *play_time_stopped = true;
    if state.field_screen.brightness == 0 {
        return false;
    }
    state.field_screen.brightness -= 1;
    true
}

fn menus_open(state: &FieldState) -> bool {
    state.field_party.player_control
        && state.dialogue.choice == CHOICE_NONE
        && !state.menu_forbidden
}

/// `FieldCheckMenuButtons`, `FieldAskExchange`: looks at the buttons that
/// lead away from the map.
#[allow(clippy::too_many_arguments)]
pub fn field_check_menu_buttons(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    buttons: &PadButtons,
    touch: TouchChoice,
    play_time_stopped: &mut bool,
    host: &mut dyn FieldMenuTripHost,
) -> Flow {
    const LOOK: u16 = 0;
    const DARKEN_FOR_EXCHANGE: u16 = 1;
    const EXCHANGE: u16 = 2;
    const DARKEN_FOR_MENU: u16 = 3;
    const MENU: u16 = 4;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            LOOK => {
                if buttons.pressed & WORK_EXCHANGE != 0 {
                    if state.dialogue.is_open() {
                        state.dialogue.place = if state.dialogue.place == DIALOGUE_TOP {
                            DIALOGUE_BOTTOM
                        } else {
                            DIALOGUE_TOP
                        };
                    } else if game
                        .story
                        .get(story_byte::PROGRESS)
                        .copied()
                        .unwrap_or(0)
                        >= EXCHANGE_FROM
                        && menus_open(state)
                    {
                        at = DARKEN_FOR_EXCHANGE;
                        continue;
                    }
                }
                if buttons.pressed & WORK_MENU == 0 {
                    if state.dialogue.choice != CHOICE_NONE {
                        field_move_choice(state, buttons, touch);
                    }
                    at = LOOK;
                    break flow_done();
                }
                if !menus_open(state) {
                    at = LOOK;
                    break flow_done();
                }
                at = DARKEN_FOR_MENU;
            }
            DARKEN_FOR_EXCHANGE | DARKEN_FOR_MENU => {
                let current = at;
                if darkens(state, play_time_stopped) {
                    at = current;
                    break host.field_frame_ends();
                }
                field_leave_for_menu(state, game);
                at = if current == DARKEN_FOR_EXCHANGE {
                    EXCHANGE
                } else {
                    MENU
                };
            }
            EXCHANGE => {
                if field_open_exchange(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                    host,
                ) == Flow::Waits
                {
                    at = EXCHANGE;
                    break Flow::Waits;
                }
                at = EXCHANGE;
                break flow_done();
            }
            _ => {
                if visit(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                    MENU_MAIN,
                    host,
                ) == Flow::Waits
                {
                    at = MENU;
                    break Flow::Waits;
                }
                at = MENU;
                break flow_done();
            }
        }
    };
    chain.leave(at, keep, flow)
}

const _: () = {
    let _ = (FieldObject::default, FieldMap::default);
};


#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::field::{
        Arrival, FACE_DOWN, FieldObject, DIALOGUE_OPENS, DIALOGUE_WAITS,
    };
    use crate::system::game::NOBODY as MARCH_NOBODY;

    struct Host {
        calls: Vec<&'static str>,
        restart: Vec<u8>,
        pose_make: Vec<u8>,
        answer: u8,
        show_runs: usize,
    }

    impl FieldMenuTripHost for Host {
        fn field_find_record(&mut self, _game: &Game) {
            self.calls.push("find");
        }
        fn field_load_tile_graphics(&mut self, _state: &mut FieldState) {
            self.calls.push("tiles");
        }
        fn map_load_layer3_tiles(&mut self, _state: &mut FieldState, _field_map: &mut FieldMap) {
            self.calls.push("layer3");
        }
        fn map_load_colours(&mut self, _state: &mut FieldState) {
            self.calls.push("colours");
        }
        fn map_clear_layer_state(
            &mut self,
            state: &mut FieldState,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("clear");
            state.field_screen.waves.fill(false);
        }
        fn map_layers_load(
            &mut self,
            _state: &mut FieldState,
            _game: &Game,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("layers");
        }
        fn event_load_script(&mut self, state: &mut FieldState, _game: &Game) {
            self.calls.push("load_script");
            if let Some(slot) = state.script_data.get_mut(OWN_SCRIPT_GATHER as usize) {
                *slot = 0;
            }
        }
        fn event_run_place_script(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("run_script");
        }
        fn object_pose_make(&mut self, _state: &mut FieldState, object: u8) {
            self.calls.push("pose_make");
            self.pose_make.push(object);
        }
        fn event_restart_object(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            object: u8,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("restart");
            self.restart.push(object);
        }
        fn menu_open(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _code: u8,
            _argument: u8,
            answer: &mut u8,
        ) -> Flow {
            self.calls.push("menu");
            *answer = self.answer;
            Flow::Done
        }
        fn field_show_again(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) -> Flow {
            self.calls.push("show");
            self.show_runs += 1;
            if self.show_runs == 1 {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        fn field_frame_ends(&mut self) -> Flow {
            self.calls.push("ends");
            Flow::Waits
        }
    }

    fn make_host() -> Host {
        Host {
            calls: vec![],
            restart: vec![],
            pose_make: vec![],
            answer: 0,
            show_runs: 0,
        }
    }

    #[test]
    fn leave_for_menu_records_the_leaders_place() {
        let mut state = FieldState::default();
        state.field_party.members[0] = 0;
        state.field_objects[0] = FieldObject {
            x: 0x0312,
            y: 0x0423,
            facing: FACE_DOWN,
            ..FieldObject::default()
        };
        let mut game = Game::default();
        game.arrival = Arrival {
            place: 12,
            x: 0,
            y: 0,
            facing: 0,
        };
        field_leave_for_menu(&state, &mut game);
        assert_eq!(game.arrival.place, 12);
        assert_eq!(game.arrival.x, 3);
        assert_eq!(game.arrival.y, 4);
        assert_eq!(game.arrival.facing, FACE_DOWN);
    }

    #[test]
    fn come_back_loads_place_keeps_waves_script_tail_and_ends_gathering() {
        let mut state = FieldState::default();
        state.field_screen.waves[LAYER_3] = true;
        state.script_data[OWN_SCRIPT_GATHER as usize] = 0xAA;
        state.script_data[OWN_SCRIPT_GATHER as usize + 1] = 0xBB;
        state.field_party.large_object = 3;
        state.dialogue.step = DIALOGUE_WAITS;
        state.field_party.gathering = PARTY_TWO_GO;
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_objects[0] = FieldObject {
            x: 0x1234,
            y: 0x2345,
            ..FieldObject::default()
        };
        let mut host = make_host();
        let mut game = Game::default();
        let mut battle_request = BattleRequest::default();
        field_come_back_from_menu(
            &mut state,
            &mut game,
            &mut FieldMap::default(),
            &mut battle_request,
            &mut host,
        );
        assert_eq!(
            host.calls,
            vec![
                "find",
                "tiles",
                "layer3",
                "colours",
                "clear",
                "layers",
                "load_script",
                "run_script",
                "pose_make",
            ]
        );
        assert_eq!(host.pose_make, vec![3]);
        assert!(state.field_screen.waves[LAYER_3]);
        assert_eq!(state.script_data[OWN_SCRIPT_GATHER as usize], 0xAA);
        assert_eq!(state.script_data[OWN_SCRIPT_GATHER as usize + 1], 0xBB);
        assert_eq!(state.dialogue.step, DIALOGUE_OPENS);
        let follower = &state.field_objects[1];
        assert_eq!(follower.x, 0x1234);
        assert_eq!(follower.y, 0x2345);
        assert_eq!(state.field_party.gathering, PARTY_IS_THERE);
        assert!(state.field_party.player_control);
    }

    #[test]
    fn take_new_party_restarts_characters_and_places_the_new_members() {
        let mut state = FieldState::default();
        state.field_party.known = [0, 1, 2];
        state.field_party.characters = [0, 1, 2, NO_OBJECT, NO_OBJECT, NO_OBJECT, NO_OBJECT];
        let mut game = Game::default();
        game.march[0] = CharacterNumber::Crono as u8;
        game.march[1] = CharacterNumber::Marle as u8;
        game.march[2] = CharacterNumber::Lucca as u8;
        let mut host = make_host();
        let mut battle_request = BattleRequest::default();
        field_take_new_party(&mut state, &mut game, &mut battle_request, &mut host);
        assert!(host.calls.is_empty());

        state.field_party.members = [0, 1, 2];
        state.field_party.trail_places = [7, 8, 9];
        state.field_objects[0] = FieldObject {
            x: 0x0100,
            y: 0x0200,
            upper_priority: 3,
            lower_priority: 4,
            ..FieldObject::default()
        };
        game.march[1] = MARCH_NOBODY | 1;
        game.march[2] = MARCH_NOBODY | 2;
        field_take_new_party(&mut state, &mut game, &mut battle_request, &mut host);
        assert_eq!(host.restart, vec![0, 1, 2]);
        assert_eq!(state.field_party.known, [0, game.march[1], game.march[2]]);
        assert_eq!(state.field_party.members, [0, NO_OBJECT, NO_OBJECT]);
        assert_eq!(state.field_party.trail_places, [7, 8, 9]);
        assert_eq!(state.field_objects[0].x, 0x0100);
        assert_eq!(state.field_objects[0].y, 0x0200);
        assert_eq!(state.field_objects[0].upper_priority, 3);
    }

    #[test]
    fn exchange_visit_waits_for_the_menu_and_show_again() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        game.march[0..3].copy_from_slice(&[0, 1, 2]);
        state.field_party.known = [0, 1, 2];
        let mut host = make_host();
        let mut chain = FlowChain::new();
        let mut field_map = FieldMap::default();
        let mut battle_request = BattleRequest::default();
        let flow = chain.run(|chain| {
            field_open_exchange(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert!(host.calls.contains(&"menu"));
        assert!(host.calls.contains(&"show"));
        let flow = chain.run(|chain| {
            field_open_exchange(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.show_runs, 2);

        let mut state = FieldState::default();
        let mut host = make_host();
        host.answer = MENU_GAME_BEGINS;
        let mut chain = FlowChain::new();
        let mut field_map = FieldMap::default();
        let flow = chain.run(|chain| {
            field_open_exchange(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.field_leaves.way, WAY_PLACE);
        assert!(!host.calls.contains(&"show"));
    }

    #[test]
    fn menu_buttons_darken_and_open_exchange_or_menu() {
        let mut state = FieldState::default();
        state.field_party.player_control = true;
        state.field_screen.brightness = 1;
        state.field_party.members[0] = 0;
        state.field_objects[0] = FieldObject {
            x: 0x0312,
            y: 0x0423,
            facing: FACE_DOWN,
            ..FieldObject::default()
        };
        let mut game = Game::default();
        game.story[story_byte::PROGRESS] = EXCHANGE_FROM;
        let mut host = make_host();
        let buttons = PadButtons {
            pressed: WORK_EXCHANGE,
            ..PadButtons::default()
        };
        let mut stopped = false;
        let mut chain = FlowChain::new();
        let mut field_map = FieldMap::default();
        let mut battle_request = BattleRequest::default();
        let flow = chain.run(|chain| {
            field_check_menu_buttons(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &buttons,
                TouchChoice::default(),
                &mut stopped,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(state.field_screen.brightness, 0);
        assert!(stopped);
        assert_eq!(game.arrival.x, 0);
        assert!(host.calls.contains(&"ends"));
        let flow = chain.run(|chain| {
            field_check_menu_buttons(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &buttons,
                TouchChoice::default(),
                &mut stopped,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(game.arrival.x, 3);
        assert_eq!(game.arrival.y, 4);
        assert_eq!(game.arrival.facing, FACE_DOWN);
        assert!(host.calls.contains(&"menu"));
        let flow = chain.run(|chain| {
            field_check_menu_buttons(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &buttons,
                TouchChoice::default(),
                &mut stopped,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);

        let mut state = FieldState::default();
        state.dialogue.place = DIALOGUE_TOP;
        let mut host = make_host();
        let mut stopped = false;
        let mut chain = FlowChain::new();
        let mut field_map = FieldMap::default();
        let flow = chain.run(|chain| {
            field_check_menu_buttons(
                chain,
                &mut state,
                &mut game,
                &mut field_map,
                &mut battle_request,
                &buttons,
                TouchChoice::default(),
                &mut stopped,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.dialogue.place, DIALOGUE_BOTTOM);
        assert!(!stopped);
    }
}

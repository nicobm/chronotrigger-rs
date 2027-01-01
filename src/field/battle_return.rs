//! `battle_return.c`: back from a battle to the map: the ways a lost or
//! broken off battle ends, the fighters' places on the map, and the
//! followers coming together again.

use crate::field::event_movies::{WAY_PLACE, WAY_POWER_ON};
use crate::field::event_run::event_start_gathering;
use crate::field::object_rows::{object_row_enter, object_row_leave};
use crate::field::sprite_palettes::object_release_palette;
use crate::field::{
    object_to_tile, party_object, FieldMap, FieldState, ANIMATE_STILL, NO_OBJECT,
    PARTY_IS_THERE, PARTY_ONE_GOES, PARTY_STAYS, PARTY_TWO_GO, STEP_DOT, TILE_DOTS,
};
use crate::input::pads::{BUTTONS_DIRECTIONS, PadButtons};
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::{
    BATTLE_ENEMIES, BATTLE_MAY_BE_LOST, BATTLE_PARTY_STAYS_APART, BattleRequest, BattleResult,
    Game, story_byte,
};

/// What returning from a battle asks of the field's frame, scripts and
/// picture.
pub trait BattleReturnHost {
    fn object_pose_restore(&mut self, state: &mut FieldState, object_index: usize);
    fn sprite_list_build(&mut self, state: &mut FieldState, field_map: &FieldMap);
    fn field_take_screen(&mut self, state: &mut FieldState, field_map: &FieldMap);
    fn map_layers_load(&mut self, state: &mut FieldState, field_map: &mut FieldMap, game: &Game);
    fn field_make_window_frame(&mut self, state: &mut FieldState);
    fn window_load_frame_tiles(&mut self, state: &mut FieldState, game: &Game);
    fn event_load_script(&mut self, state: &mut FieldState, game: &Game);
    fn event_run_place_script(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    );
    fn map_treasures_plane(&mut self, state: &mut FieldState, field_map: &mut FieldMap, game: &Game);
    fn field_make_letter_map(&mut self, state: &mut FieldState);
    fn window_load_pointer_tiles(&mut self, state: &mut FieldState);
    fn map_walk_and_scroll(&mut self, state: &mut FieldState, game: &Game, field_map: &mut FieldMap);
    fn field_move_colours(&mut self, state: &mut FieldState);
    fn field_stand_still_frame(&mut self, state: &mut FieldState, game: &Game, field_map: &mut FieldMap) -> Flow;
    fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow;
}

fn darkens(
    state: &mut FieldState,
    game: &Game,
    field_map: &mut FieldMap,
    host: &mut dyn BattleReturnHost,
) -> bool {
    if state.field_screen.brightness == 0 {
        return false;
    }
    state.field_screen.brightness -= 1;
    host.map_walk_and_scroll(state, game, field_map);
    host.field_move_colours(state);
    true
}

fn stand_at(
    state: &mut FieldState,
    field_map: &FieldMap,
    object_index: usize,
    place: &crate::system::game::BattlePlace,
    host: &mut dyn BattleReturnHost,
) {
    let column = place
        .column
        .wrapping_add(field_map.view_left() >> 1);
    let row = place.row.wrapping_add(field_map.view_top() >> 1);
    let in_x = place.dot_x.wrapping_mul(STEP_DOT as u8);
    let in_y = place.dot_y.wrapping_mul(STEP_DOT as u8);
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object_to_tile(object, column, row, in_x, in_y);
        object.pose = place.pose;
        object.screen_x = (i16::from(place.column) * TILE_DOTS as i16)
            .wrapping_add(i16::from(place.dot_x));
        object.screen_y = (i16::from(place.row) * TILE_DOTS as i16)
            .wrapping_add(i16::from(place.dot_y));
        object.seen_y = object.screen_y;
        object.pose_ticks = 0;
    }
    object_row_enter(state, object_index);
    host.object_pose_restore(state, object_index);
}

fn place_enemy(
    state: &mut FieldState,
    field_map: &FieldMap,
    object_index: usize,
    enemy: &crate::system::game::BattleEnemyPlace,
    place_ends: bool,
    host: &mut dyn BattleReturnHost,
) {
    if if place_ends { enemy.seen } else { enemy.remains } {
        stand_at(state, field_map, object_index, &enemy.place, host);
        return;
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.script_off = true;
    }
    let hidden = state
        .field_objects
        .get(object_index)
        .is_some_and(|object| object.drawing_state < 0);
    if hidden {
        object_release_palette(state, object_index);
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.drawing_state = 0;
    }
}

/// `FieldPlaceFighters`: puts everybody who took part in a battle on the map
/// where the battle left them.
pub fn field_place_fighters(
    state: &mut FieldState,
    game: &Game,
    battle_request: &BattleRequest,
    field_map: &FieldMap,
    place_ends: bool,
    host: &mut dyn BattleReturnHost,
) {
    for n in 0..BATTLE_ENEMIES {
        let object_number = state
            .battle_objects
            .get(n)
            .copied()
            .unwrap_or(NO_OBJECT);
        if object_number == NO_OBJECT {
            continue;
        }
        let index = usize::from(object_number);
        if index >= state.field_objects.len() {
            continue;
        }
        object_row_leave(state, index);
        let enemy = battle_request
            .enemies
            .get(n)
            .copied()
            .unwrap_or_default();
        place_enemy(
            state,
            field_map,
            index,
            &enemy,
            place_ends,
            host,
        );
    }
    let lost = game
        .story
        .get(story_byte::BATTLE_RESULT)
        .copied()
        .unwrap_or(0)
        == BattleResult::Lost as u8;
    for (member, &place) in battle_request.party.iter().enumerate() {
        let Some(index) = party_object(state, member) else {
            continue;
        };
        object_row_leave(state, index);
        stand_at(state, field_map, index, &place, host);
        if lost
            && let Some(object) = state.field_objects.get_mut(index)
        {
            object.animation_kind = ANIMATE_STILL;
            object.fixed_pose = object.pose;
        }
    }
    host.sprite_list_build(state, field_map);
}

/// `FieldGatherParty`: lets the followers come back to the leader after a
/// battle.
pub fn field_gather_party(state: &mut FieldState, battle_request: &BattleRequest) {
    if battle_request.options & BATTLE_PARTY_STAYS_APART != 0 {
        state.field_party.gathering = PARTY_IS_THERE;
        return;
    }
    if party_object(state, 1).is_none() {
        state.field_party.player_control = true;
        state.field_party.gathering = PARTY_IS_THERE;
        return;
    }
    let first = state
        .field_party
        .members
        .get(1)
        .copied()
        .unwrap_or(NO_OBJECT);
    event_start_gathering(state, first);
    state.field_party.gathering = PARTY_ONE_GOES;
    if party_object(state, 2).is_some() {
        let second = state
            .field_party
            .members
            .get(2)
            .copied()
            .unwrap_or(NO_OBJECT);
        event_start_gathering(state, second);
        state.field_party.gathering = PARTY_TWO_GO;
    }
    let trail = state
        .field_party
        .trail_places
        .first()
        .copied()
        .unwrap_or(0);
    if let Some(slot) = state.field_party.trail_places.get_mut(1) {
        *slot = trail;
    }
    if let Some(slot) = state.field_party.trail_places.get_mut(2) {
        *slot = trail;
    }
}

/// `FieldReturnFromBattle`: goes on with the field after a battle.
#[allow(clippy::too_many_arguments)]
pub fn field_return_from_battle(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    field_map: &mut FieldMap,
    buttons: &PadButtons,
    host: &mut dyn BattleReturnHost,
) -> Flow {
    const BACK: u16 = 0;
    const MAP: u16 = 1;
    const TREASURES: u16 = 2;
    const GATHER: u16 = 3;
    const OVER: u16 = 4;
    const GAME_ENDS: u16 = 5;
    const PLACE_ANEW: u16 = 6;
    #[derive(Clone, Copy, Default)]
    struct ReturnKeep;
    let (mut at, keep) = chain.enter::<ReturnKeep>();
    let result = game
        .story
        .get(story_byte::BATTLE_RESULT)
        .copied()
        .unwrap_or(0);
    let ends = result != BattleResult::Won as u8
        && battle_request.options & BATTLE_MAY_BE_LOST == 0;
    let flow = loop {
        match at {
            BACK => {
                field_place_fighters(
                    state,
                    game,
                    &*battle_request,
                    field_map,
                    ends,
                    host,
                );
                host.field_take_screen(state, field_map);
                if ends {
                    at = if result == BattleResult::Lost as u8 {
                        OVER
                    } else {
                        PLACE_ANEW
                    };
                } else {
                    host.map_layers_load(state, field_map, game);
                    at = MAP;
                    break host.field_stand_still_frame(state, game, field_map);
                }
            }
            MAP => {
                host.field_make_window_frame(state);
                host.window_load_frame_tiles(state, game);
                host.event_load_script(state, game);
                host.event_run_place_script(state, game, field_map, battle_request);
                host.map_treasures_plane(state, field_map, game);
                at = TREASURES;
                break host.field_stand_still_frame(state, game, field_map);
            }
            TREASURES => {
                host.field_make_letter_map(state);
                host.window_load_pointer_tiles(state);
                field_gather_party(state, &*battle_request);
                at = GATHER;
                break host.field_stand_still_frame(state, game, field_map);
            }
            OVER => {
                if (buttons.pressed | state.pad_pressed) & !BUTTONS_DIRECTIONS == 0 {
                    at = OVER;
                    break host.field_stand_still_frame(state, game, field_map);
                }
                at = GAME_ENDS;
            }
            GAME_ENDS => {
                if darkens(state, game, field_map, host) {
                    at = GAME_ENDS;
                    break host.field_frame_ends(state);
                }
                state.field_leaves.leave(WAY_POWER_ON, 0);
                at = GAME_ENDS;
                break flow_done();
            }
            PLACE_ANEW => {
                if darkens(state, game, field_map, host) {
                    at = PLACE_ANEW;
                    break host.field_frame_ends(state);
                }
                game.arrival = game.entered.clone();
                state.field_leaves.leave(WAY_PLACE, 0);
                at = PLACE_ANEW;
                break flow_done();
            }
            _ => {
                at = GATHER;
                break flow_done();
            }
        }
    };
    chain.leave(at, keep, flow)
}

const _: () = {
    let _ = PARTY_STAYS;
};


#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::field::{
        FieldObject, NO_OBJECT, NO_PALETTE_NUMBER, PARTY_IS_THERE, PARTY_ONE_GOES, PARTY_TWO_GO,
    };
    use crate::input::pads::BUTTON_A;
    use crate::system::game::{Arrival, BattleEnemyPlace, BattlePlace};

    struct Host {
        calls: Vec<&'static str>,
    }

    impl BattleReturnHost for Host {
        fn object_pose_restore(&mut self, _state: &mut FieldState, _object_index: usize) {
            self.calls.push("pose");
        }
        fn sprite_list_build(&mut self, _state: &mut FieldState, _field_map: &FieldMap) {
            self.calls.push("sprites");
        }
        fn field_take_screen(&mut self, _state: &mut FieldState, _field_map: &FieldMap) {
            self.calls.push("screen");
        }
        fn map_layers_load(
            &mut self,
            _state: &mut FieldState,
            _field_map: &mut FieldMap,
            _game: &Game,
        ) {
            self.calls.push("layers");
        }
        fn field_make_window_frame(&mut self, _state: &mut FieldState) {
            self.calls.push("window");
        }
        fn window_load_frame_tiles(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("frame_tiles");
        }
        fn event_load_script(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("script");
        }
        fn event_run_place_script(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("place_script");
        }
        fn map_treasures_plane(
            &mut self,
            _state: &mut FieldState,
            _field_map: &mut FieldMap,
            _game: &Game,
        ) {
            self.calls.push("treasures");
        }
        fn field_make_letter_map(&mut self, _state: &mut FieldState) {
            self.calls.push("letter_map");
        }
        fn window_load_pointer_tiles(&mut self, _state: &mut FieldState) {
            self.calls.push("pointer_tiles");
        }
        fn map_walk_and_scroll(
            &mut self,
            _state: &mut FieldState,
            _game: &Game,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("walk");
        }
        fn field_move_colours(&mut self, _state: &mut FieldState) {
            self.calls.push("colours");
        }
        fn field_stand_still_frame(
            &mut self,
            _state: &mut FieldState,
            _game: &Game,
            _field_map: &mut FieldMap,
        ) -> Flow {
            self.calls.push("still");
            Flow::Waits
        }
        fn field_frame_ends(&mut self, _state: &mut FieldState) -> Flow {
            self.calls.push("ends");
            Flow::Waits
        }
    }

    #[test]
    fn gather_party_starts_followers_and_keeps_trails() {
        let mut state = FieldState::default();
        state.object_count = 3;
        state.field_party.members = [0, 1, 2];
        state.field_party.trail_places = [7, 0, 0];
        for object in state.field_objects.iter_mut().take(3) {
            object.level = 1;
        }
        let request = BattleRequest::default();
        field_gather_party(&mut state, &request);
        assert_eq!(state.field_party.gathering, PARTY_TWO_GO);
        assert_eq!(state.field_party.trail_places, [7, 7, 7]);
        assert_eq!(state.field_objects[1].script_at, crate::field::OWN_SCRIPT_GATHER);
        assert_eq!(state.field_objects[2].script_at, crate::field::OWN_SCRIPT_GATHER);

        let mut state = FieldState::default();
        state.object_count = 2;
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_objects[1].level = 1;
        field_gather_party(&mut state, &request);
        assert_eq!(state.field_party.gathering, PARTY_ONE_GOES);

        let stay = BattleRequest {
            options: BATTLE_PARTY_STAYS_APART,
            ..BattleRequest::default()
        };
        state.field_party.gathering = PARTY_STAYS;
        field_gather_party(&mut state, &stay);
        assert_eq!(state.field_party.gathering, PARTY_IS_THERE);

        let mut empty = FieldState::default();
        empty.field_party.player_control = false;
        field_gather_party(&mut empty, &request);
        assert!(empty.field_party.player_control);
        assert_eq!(empty.field_party.gathering, PARTY_IS_THERE);
    }

    #[test]
    fn place_fighters_puts_enemies_and_party_on_the_map() {
        let mut state = FieldState::default();
        state.object_count = 3;
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        state.battle_objects[0] = 1;
        state.battle_objects[1] = 2;
        state.field_objects[0] = FieldObject::default();
        state.field_objects[1] = FieldObject {
            drawing_state: 1,
            ..FieldObject::default()
        };
        state.field_objects[2] = FieldObject {
            drawing_state: -1,
            palette_number: 2,
            ..FieldObject::default()
        };
        let mut map = FieldMap::default();
        map.layers[0].x = 0x20;
        map.layers[0].y = 0x18;
        let game = Game::default();
        let mut request = BattleRequest::default();
        request.party[0] = BattlePlace {
            column: 3,
            row: 4,
            dot_x: 2,
            dot_y: 5,
            pose: 7,
        };
        request.enemies[0] = BattleEnemyPlace {
            place: BattlePlace {
                column: 5,
                row: 6,
                dot_x: 1,
                dot_y: 3,
                pose: 4,
            },
            there: true,
            seen: true,
            ..BattleEnemyPlace::default()
        };
        let mut host = Host { calls: vec![] };
        field_place_fighters(&mut state, &game, &request, &map, true, &mut host);
        let leader = &state.field_objects[0];
        assert_eq!(leader.x, 0x0520);
        assert_eq!(leader.y, 0x0550);
        assert_eq!(leader.screen_x, 50);
        assert_eq!(leader.screen_y, 69);
        assert_eq!(leader.pose, 7);
        let enemy = &state.field_objects[1];
        assert_eq!(enemy.x, 0x0710);
        assert_eq!(enemy.y, 0x0730);
        assert_eq!(enemy.screen_x, 81);
        assert_eq!(enemy.screen_y, 99);
        assert_eq!(enemy.pose, 4);
        let gone = &state.field_objects[2];
        assert!(gone.script_off);
        assert_eq!(gone.drawing_state, 0);
        assert_eq!(gone.palette_number, NO_PALETTE_NUMBER);
        assert_eq!(host.calls.iter().filter(|call| **call == "pose").count(), 2);
        assert!(host.calls.contains(&"sprites"));
    }

    #[test]
    fn won_battle_returns_to_map_window_treasures_and_gather() {
        let mut state = FieldState::default();
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        let mut game = Game::default();
        game.story[story_byte::BATTLE_RESULT] = BattleResult::Won as u8;
        let mut request = BattleRequest::default();
        let mut map = FieldMap::default();
        let buttons = PadButtons::default();
        let mut host = Host { calls: vec![] };
        let mut chain = FlowChain::new();
        for frame in 0..3 {
            let flow = chain.run(|chain| {
                field_return_from_battle(
                    chain,
                    &mut state,
                    &mut game,
                    &mut request,
                    &mut map,
                    &buttons,
                    &mut host,
                )
            });
            assert_eq!(flow, Flow::Waits, "frame {frame}");
        }
        let flow = chain.run(|chain| {
            field_return_from_battle(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut map,
                &buttons,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(
            host.calls,
            vec![
                "pose",
                "sprites",
                "screen",
                "layers",
                "still",
                "window",
                "frame_tiles",
                "script",
                "place_script",
                "treasures",
                "still",
                "letter_map",
                "pointer_tiles",
                "still",
            ]
        );
        assert_eq!(state.field_party.gathering, PARTY_IS_THERE);
        assert!(state.field_party.player_control);
    }

    #[test]
    fn lost_battle_waits_for_a_button_darkens_and_restarts() {
        let mut state = FieldState::default();
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        state.field_screen.brightness = 1;
        let mut game = Game::default();
        game.story[story_byte::BATTLE_RESULT] = BattleResult::Lost as u8;
        let mut request = BattleRequest::default();
        let mut map = FieldMap::default();
        let buttons = PadButtons::default();
        let mut host = Host { calls: vec![] };
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_return_from_battle(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut map,
                &buttons,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(state.field_screen.brightness, 1);
        let pressed = PadButtons {
            pressed: BUTTON_A,
            ..PadButtons::default()
        };
        let flow = chain.run(|chain| {
            field_return_from_battle(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut map,
                &pressed,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(state.field_screen.brightness, 0);
        assert!(host.calls.contains(&"walk"));
        assert!(host.calls.contains(&"colours"));
        assert!(host.calls.contains(&"ends"));
        let flow = chain.run(|chain| {
            field_return_from_battle(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut map,
                &pressed,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.field_leaves.way, WAY_POWER_ON);
    }

    #[test]
    fn broken_off_battle_returns_to_the_enter_of_the_place() {
        let mut state = FieldState::default();
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        let mut game = Game::default();
        game.story[story_byte::BATTLE_RESULT] = BattleResult::BrokenOff as u8;
        game.entered = Arrival {
            place: 42,
            x: 3,
            y: 4,
            facing: 2,
        };
        let mut request = BattleRequest::default();
        let mut map = FieldMap::default();
        let buttons = PadButtons::default();
        let mut host = Host { calls: vec![] };
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_return_from_battle(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut map,
                &buttons,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(game.arrival, game.entered);
        assert_eq!(state.field_leaves.way, WAY_PLACE);
    }
}

//! `place_requests.c`: what the scripts and the player ask of the field,
//! done between two frames: leaving the place, menus, doors and chests,
//! moved pieces of the map, and battles.

use crate::field::event_movies::WAY_NONE;
use crate::field::field_sound::{field_play_chest_sound, field_play_door_sound, FieldMusicHost};
use crate::field::map_block_copy::{map_copy_block, map_draw_copy};
use crate::field::map_tile_changes::{map_open_chest, map_open_door, map_reopen_door};
use crate::field::object_ahead::{object_column, object_row};
use crate::field::screen_fades::{field_fade_brightness, field_fade_colour};
use crate::field::{
    party_object, FieldMap, FieldState, MapHost, LAYER_1,
};
use crate::menu::menu_open::MENU_GAME_BEGINS;
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::{BattleRequest, Game};

const WITH_ARGUMENT: u8 = 0x80;
const SHOP: u8 = 2;
const MENU_START: u8 = 0;
const MENU_SHOP: u8 = 2;
const MENU_NAMING: u8 = 3;
const MENU_SAVE: u8 = 6;

fn leave_place(state: &mut FieldState, game: &mut Game) {
    if state.field_screen.brightness != 0 {
        state.field_screen.brightness -= 1;
        return;
    }
    game.left = game.arrival.clone();
    if let Some(index) = party_object(state, 0)
        && let Some(leader) = state.field_objects.get(index)
    {
        game.left.x = object_column(leader);
        game.left.y = object_row(leader);
        game.left.facing = leader.facing ^ 1;
    }
    game.arrival = state.exit_taken.clone();
    state.field_leaves.leave(crate::field::event_movies::WAY_PLACE, 0);
}

fn open_door(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    host: &mut dyn FieldRequestsAllHost,
) {
    let asked = state.field_doors.asked;
    let before = field_map
        .tiles
        .get(LAYER_1)
        .and_then(|tiles| tiles.get(usize::from(asked.row)))
        .and_then(|line| line.get(usize::from(asked.column)))
        .copied()
        .unwrap_or(0);
    state.field_requests.door = false;
    map_open_door(state, field_map, host, asked);
    let after = field_map
        .tiles
        .get(LAYER_1)
        .and_then(|tiles| tiles.get(usize::from(asked.row)))
        .and_then(|line| line.get(usize::from(asked.column)))
        .copied()
        .unwrap_or(0);
    if after != before {
        field_play_door_sound(state, host);
    }
}

fn open_chest(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    host: &mut dyn FieldRequestsAllHost,
) {
    state.field_requests.chest = false;
    field_play_chest_sound(state, host);
    let chest = state.field_doors.chest;
    map_open_chest(field_map, host, chest);
}

/// What the place requests ask of the rest of the field and menu code.
pub trait FieldRequestsHost {
    fn field_stand_still_frame(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) -> Flow;
    fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow;
    fn field_leave_for_menu(&mut self, state: &mut FieldState, game: &mut Game);
    fn field_open_exchange(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow;
    fn menu_open(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        code: u8,
        argument: u8,
        answer: &mut u8,
    ) -> Flow;
    fn field_come_back_from_menu(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    );
    fn field_show_again(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow;
    fn map_align_view_to_tile(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    );
    fn field_run_objects(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    );
    fn field_prepare_battle(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &FieldMap,
    ) -> bool;
    fn battle_run(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow;
    fn field_return_from_battle(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow;
}

/// The map, music and request callbacks together: one host object avoids
/// holding three aliasing mutable references to the same runtime state.
pub trait FieldRequestsAllHost:
    FieldRequestsHost + MapHost + FieldMusicHost
{
}

impl<T> FieldRequestsAllHost for T where T: FieldRequestsHost + MapHost + FieldMusicHost {}

fn scroll_alone(
    host: &mut dyn FieldRequestsHost,
    state: &mut FieldState,
    game: &Game,
    field_map: &mut FieldMap,
) -> Flow {
    let control = state.field_party.player_control;
    state.field_party.player_control = false;
    let flow = host.field_stand_still_frame(state, game, field_map);
    state.field_party.player_control = control;
    flow
}

/// Which menu the script's number asks for; 0, the exchange, is not among
/// them.
fn menu_of(asked: u8, argument: &mut u8) -> u8 {
    *argument = 0;
    if asked & WITH_ARGUMENT != 0 {
        *argument = asked & 0x3F;
        if asked >> 6 == SHOP {
            MENU_SHOP
        } else {
            MENU_NAMING
        }
    } else if asked & 1 != 0 {
        MENU_START
    } else {
        MENU_SAVE
    }
}

fn open_menu(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    field_map: &mut FieldMap,
    host: &mut dyn FieldRequestsHost,
) -> Flow {
    const DARKEN: u16 = 0;
    const EXCHANGE: u16 = 1;
    const IN_MENU: u16 = 2;
    const SHOW: u16 = 3;
    #[derive(Clone, Copy, Default)]
    struct MenuKeep {
        answer: u8,
    }
    let (mut at, mut keep) = chain.enter::<MenuKeep>();
    let mut argument = 0u8;
    let menu = menu_of(state.field_requests.menu_asked, &mut argument);
    let flow = loop {
        match at {
            DARKEN => {
                if state.field_screen.brightness != 0 {
                    state.field_screen.brightness -= 1;
                    at = DARKEN;
                    break scroll_alone(host, state, game, field_map);
                }
                host.field_leave_for_menu(state, game);
                at = if state.field_requests.menu_asked == 0 {
                    EXCHANGE
                } else {
                    IN_MENU
                };
            }
            EXCHANGE => {
                if host.field_open_exchange(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                ) == Flow::Waits
                {
                    at = EXCHANGE;
                    break Flow::Waits;
                }
                state.field_requests.menu = false;
                state.field_requests.menu_done = true;
                at = EXCHANGE;
                break flow_done();
            }
            IN_MENU => {
                if host.menu_open(chain, state, game, menu, argument, &mut keep.answer) == Flow::Waits {
                    at = IN_MENU;
                    break Flow::Waits;
                }
                if keep.answer == MENU_GAME_BEGINS {
                    state
                        .field_leaves
                        .leave(crate::field::event_movies::WAY_PLACE, 0);
                    at = IN_MENU;
                    break flow_done();
                }
                host.field_come_back_from_menu(
                    state,
                    game,
                    field_map,
                    battle_request,
                );
                crate::field::object_shown::object_sprites_clear(state);
                state.field_requests.menu = false;
                state.field_requests.menu_done = true;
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

fn change_map(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    field_map: &mut FieldMap,
    host: &mut dyn FieldRequestsAllHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const ALIGN: u16 = 1;
    const CHANGED: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    if at == BEGIN {
        state.field_view_align = 1;
        at = ALIGN;
    }
    let flow = if at == ALIGN {
        host.map_align_view_to_tile(state, game, field_map);
        host.field_run_objects(state, game, field_map, battle_request);
        if state.field_leaves.way != WAY_NONE {
            state.field_view_align = 0;
            flow_done()
        } else if state.field_view_align == 0 {
            state.field_requests.map_copy = false;
            let copy = state.map_copy;
            map_copy_block(field_map, &copy);
            map_draw_copy(
                &copy,
                state.field_requests.layers_to_redraw,
                &*field_map,
                &state.field_screen,
                host,
            );
            state.field_requests.layers_to_redraw = 0;
            at = CHANGED;
            host.field_frame_ends(state)
        } else {
            host.field_frame_ends(state)
        }
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

#[allow(clippy::too_many_arguments)]
fn fight(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    field_map: &mut FieldMap,
    host: &mut dyn FieldRequestsAllHost,
) -> Flow {
    const PREPARE: u16 = 0;
    const BATTLE: u16 = 1;
    const BACK: u16 = 2;
    const STANDS: u16 = 3;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            PREPARE => {
                if host.field_prepare_battle(state, game, battle_request, field_map) {
                    at = BATTLE;
                } else {
                    state.field_requests.battle = false;
                    state.field_requests.battle_done = true;
                    at = STANDS;
                    break host.field_stand_still_frame(state, game, field_map);
                }
            }
            BATTLE => {
                if host.battle_run(state, game, battle_request, field_map) == Flow::Waits {
                    at = BATTLE;
                    break Flow::Waits;
                }
                state.field_requests.battle = false;
                state.field_requests.battle_done = true;
                at = BACK;
            }
            BACK => {
                if host.field_return_from_battle(
                    state,
                    game,
                    battle_request,
                    field_map,
                ) == Flow::Waits
                {
                    at = BACK;
                    break Flow::Waits;
                }
                if state.field_leaves.way != WAY_NONE {
                    at = BACK;
                    break flow_done();
                }
                field_reopen_doors(state, field_map, host);
                at = STANDS;
                break host.field_stand_still_frame(state, game, field_map);
            }
            _ => {
                at = STANDS;
                break flow_done();
            }
        }
    };
    chain.leave(at, keep, flow)
}

/// `FieldDoRequests`: goes on with fades and does what scripts and the
/// player have asked for.
#[allow(clippy::too_many_arguments)]
pub fn field_do_requests(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    field_map: &mut FieldMap,
    host: &mut dyn FieldRequestsAllHost,
) -> Flow {
    const LOOK: u16 = 0;
    const MENU: u16 = 1;
    const MAP_COPY: u16 = 2;
    const BATTLE: u16 = 3;
    let (mut at, keep) = chain.enter::<()>();
    if at == LOOK {
        if state.brightness_fade.goes_on {
            field_fade_brightness(
                &mut state.field_screen,
                &mut state.brightness_fade,
            );
        }
        if state.tint_fade.goes_on {
            field_fade_colour(&mut state.field_screen, &mut state.tint_fade);
        }
        if state.field_requests.leave {
            leave_place(state, game);
            return chain.leave(at, keep, flow_done());
        }
        if state.field_requests.menu {
            at = MENU;
        } else {
            if state.field_requests.door {
                open_door(state, field_map, host);
            }
            if state.field_requests.chest {
                open_chest(state, field_map, host);
            }
            if !state.field_requests.map_copy && !state.field_requests.battle {
                return chain.leave(at, keep, flow_done());
            }
            at = if state.field_requests.map_copy {
                MAP_COPY
            } else {
                BATTLE
            };
        }
    }
    let flow = match at {
        MENU => open_menu(chain, state, game, battle_request, field_map, host),
        MAP_COPY => change_map(chain, state, game, battle_request, field_map, host),
        _ => fight(
            chain,
            state,
            game,
            battle_request,
            field_map,
            host,
        ),
    };
    let result = if flow == Flow::Waits {
        Flow::Waits
    } else {
        Flow::Done
    };
    chain.leave(at, keep, result)
}

/// `FieldForgetDoors`: empties the list of doors opened in this place.
pub fn field_forget_doors(state: &mut FieldState) {
    state.field_doors.opened_count = 0;
}

/// `FieldReopenDoors`: opens all noted doors again on a map that was just
/// loaded, without a sound.
pub fn field_reopen_doors(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    _map_host: &mut dyn MapHost,
) {
    let count = usize::from(state.field_doors.opened_count);
    for n in 0..count {
        if let Some(door) = state.field_doors.opened.get(n).copied() {
            map_reopen_door(field_map, door);
        }
    }
}



#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::field::event_movies::{WAY_NONE, WAY_PLACE};
    use crate::field::{
        FACE_DOWN, FieldMap, FieldObject, FieldState, MapCopy, MapHost, MapLayer, TileSpot,
        OBJECT_LEADER,
    };
    use crate::sound::{SOUND_EFFECT_LOWER, SoundEffectSet};
    use crate::system::game::Arrival;

    struct MapRec {
        draws: Vec<(usize, i32, i32)>,
        waits: usize,
    }

    impl MapHost for MapRec {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {
            self.waits += 1;
        }
        fn map_draw_tiles(
            &mut self,
            _field_map: &crate::field::FieldMap,
            layer: usize,
            column: i32,
            row: i32,
            _columns: i32,
            _rows: i32,
        ) {
            self.draws.push((layer, column, row));
        }
        fn map_tiles_wait(
            &mut self,
            _layer: usize,
            _column: i32,
            _row: i32,
            _columns: i32,
            _rows: i32,
        ) {
        }
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {}
    }

    struct MusicRec {
        requests: Vec<(u8, u8, u8, u8)>,
        sets: Vec<SoundEffectSet>,
    }

    impl FieldMusicHost for MusicRec {
        fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
        fn sound_want_effect_set(&mut self, set: SoundEffectSet) {
            self.sets.push(set);
        }
    }

    struct AllHost<'a> {
        map: &'a mut MapRec,
        music: &'a mut MusicRec,
        req: &'a mut ReqHost,
    }

    impl MapHost for AllHost<'_> {
        fn field_screen_show(
            &mut self,
            field_map: &crate::field::FieldMap,
            field_screen: &crate::field::FieldScreen,
            shown: &[u16; 256],
        ) {
            self.map.field_screen_show(field_map, field_screen, shown);
        }
        fn map_draw_waiting(
            &mut self,
            field_map: &crate::field::FieldMap,
            field_screen: &crate::field::FieldScreen,
        ) {
            self.map.map_draw_waiting(field_map, field_screen);
        }
        fn map_draw_tiles(
            &mut self,
            field_map: &crate::field::FieldMap,
            layer: usize,
            column: i32,
            row: i32,
            columns: i32,
            rows: i32,
        ) {
            self.map
                .map_draw_tiles(field_map, layer, column, row, columns, rows);
        }
        fn map_tiles_wait(
            &mut self,
            layer: usize,
            column: i32,
            row: i32,
            columns: i32,
            rows: i32,
        ) {
            self.map.map_tiles_wait(layer, column, row, columns, rows);
        }
        fn map_sides_follow(&mut self, field_map: &crate::field::FieldMap, copy: &MapCopy) {
            self.map.map_sides_follow(field_map, copy);
        }
    }

    impl FieldMusicHost for AllHost<'_> {
        fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.music.sound_request(command, value_1, value_2, value_3);
        }
        fn sound_want_effect_set(&mut self, set: SoundEffectSet) {
            self.music.sound_want_effect_set(set);
        }
    }

    impl FieldRequestsHost for AllHost<'_> {
        fn field_stand_still_frame(
            &mut self,
            state: &mut FieldState,
            game: &Game,
            field_map: &mut FieldMap,
        ) -> Flow {
            self.req.field_stand_still_frame(state, game, field_map)
        }
        fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow {
            self.req.field_frame_ends(state)
        }
        fn field_leave_for_menu(&mut self, state: &mut FieldState, game: &mut Game) {
            self.req.field_leave_for_menu(state, game);
        }
        fn field_open_exchange(
            &mut self,
            chain: &mut FlowChain,
            state: &mut FieldState,
            game: &mut Game,
            field_map: &mut FieldMap,
            battle_request: &mut BattleRequest,
        ) -> Flow {
            self.req
                .field_open_exchange(chain, state, game, field_map, battle_request)
        }
        fn menu_open(
            &mut self,
            chain: &mut FlowChain,
            state: &mut FieldState,
            game: &mut Game,
            code: u8,
            argument: u8,
            answer: &mut u8,
        ) -> Flow {
            self.req
                .menu_open(chain, state, game, code, argument, answer)
        }
        fn field_come_back_from_menu(
            &mut self,
            state: &mut FieldState,
            game: &mut Game,
            field_map: &mut FieldMap,
            battle_request: &mut BattleRequest,
        ) {
            self.req
                .field_come_back_from_menu(state, game, field_map, battle_request);
        }
        fn field_show_again(
            &mut self,
            chain: &mut FlowChain,
            state: &mut FieldState,
            game: &mut Game,
            field_map: &mut FieldMap,
            battle_request: &mut BattleRequest,
        ) -> Flow {
            self.req
                .field_show_again(chain, state, game, field_map, battle_request)
        }
        fn map_align_view_to_tile(
            &mut self,
            state: &mut FieldState,
            game: &Game,
            field_map: &mut FieldMap,
        ) {
            self.req.map_align_view_to_tile(state, game, field_map);
        }
        fn field_run_objects(
            &mut self,
            state: &mut FieldState,
            game: &mut Game,
            field_map: &mut FieldMap,
            battle_request: &mut BattleRequest,
        ) {
            self.req
                .field_run_objects(state, game, field_map, battle_request);
        }
        fn field_prepare_battle(
            &mut self,
            state: &mut FieldState,
            game: &mut Game,
            battle_request: &mut BattleRequest,
            field_map: &FieldMap,
        ) -> bool {
            self.req
                .field_prepare_battle(state, game, battle_request, field_map)
        }
        fn battle_run(
            &mut self,
            state: &mut FieldState,
            game: &mut Game,
            battle_request: &mut BattleRequest,
            field_map: &mut FieldMap,
        ) -> Flow {
            self.req.battle_run(state, game, battle_request, field_map)
        }
        fn field_return_from_battle(
            &mut self,
            state: &mut FieldState,
            game: &mut Game,
            battle_request: &mut BattleRequest,
            field_map: &mut FieldMap,
        ) -> Flow {
            self.req
                .field_return_from_battle(state, game, battle_request, field_map)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_requests(
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        request: &mut BattleRequest,
        field_map: &mut FieldMap,
        map_host: &mut MapRec,
        music_host: &mut MusicRec,
        host: &mut ReqHost,
    ) -> Flow {
        let mut all = AllHost {
            map: map_host,
            music: music_host,
            req: host,
        };
        field_do_requests(chain, state, game, request, field_map, &mut all)
    }

    struct ReqHost {
        calls: Vec<&'static str>,
        prepare: bool,
        battle_runs: usize,
        return_runs: usize,
        show_runs: usize,
    }

    impl FieldRequestsHost for ReqHost {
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
        fn field_leave_for_menu(&mut self, _state: &mut FieldState, _game: &mut Game) {
            self.calls.push("leave_menu");
        }
        fn field_open_exchange(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) -> Flow {
            self.calls.push("exchange");
            Flow::Done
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
            *answer = 0;
            Flow::Done
        }
        fn field_come_back_from_menu(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("come_back");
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
        fn map_align_view_to_tile(
            &mut self,
            state: &mut FieldState,
            _game: &Game,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("align");
            state.field_view_align = 0;
        }
        fn field_run_objects(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("objects");
        }
        fn field_prepare_battle(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _battle_request: &mut BattleRequest,
            _field_map: &FieldMap,
        ) -> bool {
            self.calls.push("prepare");
            self.prepare
        }
        fn battle_run(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _battle_request: &mut BattleRequest,
            _field_map: &mut FieldMap,
        ) -> Flow {
            self.calls.push("battle");
            self.battle_runs += 1;
            if self.battle_runs == 1 {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        fn field_return_from_battle(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _battle_request: &mut BattleRequest,
            _field_map: &mut FieldMap,
        ) -> Flow {
            self.calls.push("return");
            self.return_runs += 1;
            if self.return_runs == 1 {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
    }

    fn map() -> FieldMap {
        FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        }
    }

    fn make_host(prepare: bool) -> ReqHost {
        ReqHost {
            calls: vec![],
            prepare,
            battle_runs: 0,
            return_runs: 0,
            show_runs: 0,
        }
    }

    #[test]
    fn menu_of_decodes_arguments_and_menu_kind() {
        let mut argument = 0;
        assert_eq!(menu_of(0, &mut argument), MENU_SAVE);
        assert_eq!(argument, 0);
        assert_eq!(menu_of(1, &mut argument), MENU_START);
        assert_eq!(menu_of(0x82, &mut argument), MENU_SHOP);
        assert_eq!(argument, 2);
        assert_eq!(menu_of(0xC5, &mut argument), MENU_NAMING);
        assert_eq!(argument, 5);
    }

    #[test]
    fn leave_fades_then_records_left_and_arrival() {
        let mut state = FieldState::default();
        state.field_party.members[0] = 0;
        state.field_objects[0] = FieldObject {
            object_type: OBJECT_LEADER,
            x: 0x0412,
            y: 0x0523,
            facing: FACE_DOWN,
            ..FieldObject::default()
        };
        state.field_screen.brightness = 1;
        state.exit_taken = Arrival {
            place: 9,
            x: 1,
            y: 2,
            facing: 3,
        };
        let mut game = Game::default();
        game.arrival = Arrival {
            place: 7,
            x: 0,
            y: 0,
            facing: 0,
        };
        state.field_requests.leave = true;
        let mut field_map = map();
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        let mut music_host = MusicRec {
            requests: vec![],
            sets: vec![],
        };
        let mut host = make_host(false);
        let mut request = BattleRequest::default();
        let mut chain = FlowChain::new();
        let flow = run_requests(
            &mut chain,
            &mut state,
            &mut game,
            &mut request,
            &mut field_map,
            &mut map_host,
            &mut music_host,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.field_screen.brightness, 0);
        assert_eq!(game.arrival.place, 7);
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        let mut music_host = MusicRec {
            requests: vec![],
            sets: vec![],
        };
        let mut host = make_host(false);
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(game.left.place, 7);
        assert_eq!(game.left.x, 4);
        assert_eq!(game.left.y, 5);
        assert_eq!(game.left.facing, FACE_DOWN ^ 1);
        assert_eq!(game.arrival.place, 9);
        assert_eq!(state.field_leaves.way, WAY_PLACE);
    }

    #[test]
    fn door_and_chest_open_tiles_and_play_their_sounds() {
        let mut state = FieldState::default();
        state.field_party.members[0] = 0;
        state.field_objects[0] = FieldObject {
            screen_x: 0x40,
            ..FieldObject::default()
        };
        state.field_doors.door_sound = 0x53;
        state.field_doors.chest_sound = 0x65;
        state.field_doors.asked = TileSpot {
            column: 5,
            row: 5,
        };
        state.field_doors.chest = TileSpot {
            column: 7,
            row: 7,
        };
        state.field_requests.door = true;
        let mut field_map = map();
        field_map.tiles[0][5][5] = 0x1EC;
        field_map.tiles[0][7][7] = 0x1FE;
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        let mut music_host = MusicRec {
            requests: vec![],
            sets: vec![],
        };
        let mut host = make_host(false);
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert!(!state.field_requests.door);
        assert_eq!(field_map.tiles[0][5][5], 0x1ED);
        assert_eq!(field_map.tiles[0][5][6], 0x1EF);
        assert_eq!(field_map.tiles[0][4][5], 0x1E9);
        assert_eq!(field_map.tiles[0][4][6], 0x1EB);
        assert_eq!(map_host.draws.len(), 4);
        assert_eq!(
            music_host.requests,
            vec![(SOUND_EFFECT_LOWER, 0x53, 0x40, 0)]
        );
        state.field_requests.chest = true;
        map_host.draws.clear();
        music_host.requests.clear();
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert!(!state.field_requests.chest);
        assert_eq!(field_map.tiles[0][7][7], 0x1FF);
        assert_eq!(
            music_host.requests,
            vec![(SOUND_EFFECT_LOWER, 0x65, 0x40, 0)]
        );
    }

    #[test]
    fn map_copy_aligns_view_then_copies_and_redraws_layers() {
        let mut state = FieldState::default();
        state.field_requests.map_copy = true;
        state.field_requests.layers_to_redraw = 1;
        state.map_copy = MapCopy {
            first_column: 1,
            first_row: 1,
            last_column: 1,
            last_row: 1,
            to_column: 3,
            to_row: 3,
            parts: crate::field::COPY_LAYER_1 | crate::field::COPY_SHAPES,
        };
        let mut field_map = map();
        field_map.tiles[0][1][1] = 0x123;
        field_map.ground[1][1].shape = 4;
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        let mut music_host = MusicRec {
            requests: vec![],
            sets: vec![],
        };
        let mut host = make_host(false);
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert!(host.calls.contains(&"align"));
        assert!(host.calls.contains(&"objects"));
        assert_eq!(field_map.tiles[0][3][3], 0x123);
        assert_eq!(field_map.ground[3][3].shape, 4);
        assert!(!state.field_requests.map_copy);
        assert_eq!(state.field_requests.layers_to_redraw, 0);
        assert_eq!(map_host.draws, vec![(0, 3, 3)]);
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
    }

    #[test]
    fn menu_runs_then_shows_the_place_again() {
        let mut state = FieldState::default();
        state.field_requests.menu = true;
        state.field_requests.menu_asked = 1;
        let mut field_map = map();
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        let mut music_host = MusicRec {
            requests: vec![],
            sets: vec![],
        };
        let mut host = ReqHost {
            calls: vec![],
            prepare: false,
            battle_runs: 0,
            return_runs: 0,
            show_runs: 0,
        };
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert!(!state.field_requests.menu);
        assert!(state.field_requests.menu_done);
        assert_eq!(host.calls, vec!["leave_menu", "menu", "come_back", "show"]);
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.calls.last(), Some(&"show"));
    }

    #[test]
    fn battle_without_enemies_is_skipped_and_runs_full_fight_flow() {
        let mut state = FieldState::default();
        state.field_requests.battle = true;
        let mut field_map = map();
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        let mut music_host = MusicRec {
            requests: vec![],
            sets: vec![],
        };
        let mut host = make_host(false);
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert!(!state.field_requests.battle);
        assert!(state.field_requests.battle_done);
        assert_eq!(host.calls, vec!["prepare", "still"]);
        let flow = chain.run(|chain| {
            run_requests(
                chain,
                &mut state,
                &mut game,
                &mut request,
                &mut field_map,
                &mut map_host,
                &mut music_host,
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);

        let mut state = FieldState::default();
        state.field_requests.battle = true;
        let mut host = make_host(true);
        let mut chain = FlowChain::new();
        for expected in [Flow::Waits, Flow::Waits, Flow::Waits, Flow::Done] {
            let flow = chain.run(|chain| {
                run_requests(
                    chain,
                    &mut state,
                    &mut game,
                    &mut request,
                    &mut field_map,
                    &mut map_host,
                    &mut music_host,
                    &mut host,
                )
            });
            assert_eq!(flow, expected);
        }
        assert!(host.calls.contains(&"battle"));
        assert!(host.calls.contains(&"return"));
        assert!(host.calls.contains(&"still"));
    }

    #[test]
    fn forget_and_reopen_doors_work() {
        let mut state = FieldState::default();
        state.field_doors.opened_count = 2;
        state.field_doors.opened[0] = TileSpot {
            column: 5,
            row: 5,
        };
        state.field_doors.opened[1] = TileSpot {
            column: 8,
            row: 8,
        };
        let mut field_map = map();
        field_map.tiles[0][5][5] = 0x1E6;
        field_map.tiles[0][8][8] = 0x1E6;
        let mut map_host = MapRec {
            draws: vec![],
            waits: 0,
        };
        field_reopen_doors(&mut state, &mut field_map, &mut map_host);
        assert_eq!(field_map.tiles[0][5][5], 0x1E7);
        assert_eq!(field_map.tiles[0][4][5], 0x1E7);
        // Reopening a door that is already open leaves its tile as it was.
        assert_eq!(field_map.tiles[0][8][8], 0x1E7);
        assert_eq!(field_map.tiles[0][7][8], 0x1E7);
        assert!(map_host.draws.is_empty());
        field_forget_doors(&mut state);
        assert_eq!(state.field_doors.opened_count, 0);
        let _ = WAY_NONE;
    }
}

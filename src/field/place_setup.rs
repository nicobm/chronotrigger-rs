//! `place_setup.c`: setting up a place: the field's state at the start, what
//! the place's record says to load, the first picture of its map, and the
//! fade in.

use crate::data::tables::field::{PlaceRecord, PLACES};
use crate::field::event_movies::{WAY_MOVIE, WAY_NONE};
use crate::field::event_special_scenes::EFFECT_NONE;
use crate::field::field_video::FieldVideo;
use crate::field::{
    Credits, FieldEffect, FieldLeaves, FieldMap, FieldRequests, FieldState, NO_DIALOGUE_LIST,
    NO_HAND, NO_OBJECT, Tint, WalkStep, CHOICE_NONE, DIALOGUE_BY_GAME, DIALOGUE_NONE,
};
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::{BattleRequest, Game};
use crate::video::lines::ColourRegion;

const DOOR_SOUND: u8 = 0x53;
const CHEST_SOUND: u8 = 0x65;
const BATTLE_SONG: u8 = 0x45;
const FULL_BRIGHTNESS: u8 = 15;

/// `FieldFindRecord`: finds the record of the place that game.arrival names.
pub fn field_find_record<'a>(
    place_records: &'a [PlaceRecord],
    game: &Game,
) -> Option<&'a PlaceRecord> {
    let index = usize::from(game.arrival.place % PLACES as u16);
    place_records.get(index)
}

/// What loading and showing a place asks of the rest of the field.
pub trait FieldPlaceSetupHost {
    fn field_find_record(&mut self, state: &mut FieldState, game: &Game);
    fn field_start_music(&mut self, state: &FieldState, game: &mut Game);
    fn field_load_tile_graphics(&mut self, state: &mut FieldState, game: &Game);
    fn map_load_layer3_tiles(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    );
    fn map_load_colours(&mut self, state: &mut FieldState, game: &Game);
    fn map_clear_layer_state(&mut self, state: &mut FieldState, field_map: &mut FieldMap);
    fn map_layers_load(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    );
    fn event_load_script(&mut self, state: &mut FieldState, game: &Game);
    fn field_load_tile_animations(&mut self, state: &mut FieldState, game: &Game);
    fn field_load_palette_animations(&mut self, state: &mut FieldState, game: &Game);
    fn map_treasures_plane(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    );
    fn map_place_picture(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    );
    fn map_draw_all(&mut self, state: &mut FieldState, field_map: &FieldMap);
    fn field_reopen_doors(&mut self, state: &mut FieldState, field_map: &mut FieldMap);
    fn object_palettes_free(&mut self, state: &mut FieldState);
    fn object_lists_clear(&mut self, state: &mut FieldState);
    fn object_states_clear(&mut self, state: &mut FieldState);
    fn objects_show_at_start(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &FieldMap,
    );
    fn window_load_frame_tiles(&mut self, state: &mut FieldState, game: &Game);
    fn map_load_window_colours(&mut self, state: &mut FieldState, game: &Game);
    fn field_make_window_frame(&mut self, state: &mut FieldState);
    fn window_clear_letters(&mut self, state: &mut FieldState);
    fn field_make_letter_map(&mut self, state: &mut FieldState);
    fn field_load_small_sprites(&mut self, state: &mut FieldState);
    fn window_load_pointer_tiles(&mut self, state: &mut FieldState);
    fn field_take_screen(&mut self, state: &mut FieldState, field_map: &FieldMap);
    fn map_walk_and_scroll(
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
    fn field_move_colours(&mut self, state: &mut FieldState);
    fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow;
    fn set_play_time_stopped(&mut self, stopped: bool);
}

/// `FieldLoadPlace`: loads everything a place needs.
pub fn field_load_place(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    host: &mut dyn FieldPlaceSetupHost,
) {
    host.field_find_record(state, game);
    host.field_start_music(state, game);
    host.field_load_tile_graphics(state, game);
    host.map_load_layer3_tiles(state, field_map, game);
    host.map_load_colours(state, game);
    host.map_clear_layer_state(state, field_map);
    host.map_layers_load(state, field_map, game);
    host.event_load_script(state, game);
    host.field_load_tile_animations(state, game);
    host.field_load_palette_animations(state, game);
}

fn reset_party(state: &mut FieldState, game: &Game) {
    state.field_party.members.fill(NO_OBJECT);
    state.field_party.characters.fill(NO_OBJECT);
    let known_len = state.field_party.known.len();
    if let Some(march) = game.march.get(0..known_len) {
        state.field_party.known.copy_from_slice(march);
    } else {
        state.field_party.known.fill(0);
    }
    state.field_party.talk = NO_OBJECT;
    state.field_party.large_object = NO_OBJECT;
    state.field_party.placed = 0;
    state.field_party.gather_command = false;
    state.field_party.push_under_way = false;
    state.field_party.player_control = true;
    state.field_party.still_frames = 0;
    state.field_party.long_still = false;
}

fn reset_screen(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    video: &mut FieldVideo,
    screen_colours: &mut [u16; 256],
) {
    state.field_screen.brightness = 0;
    state.field_screen.tint = Tint::default();
    state.field_screen.unmixed = ColourRegion::Never;
    state.field_screen.shake_x = 0;
    state.field_screen.shake_y = 0;
    field_map.shakes = false;
    field_map.scrolls = true;
    field_map.layer_3_given_up = false;
    state.field_view_align = 0;
    state.field_effect = FieldEffect {
        number: EFFECT_NONE,
        ..FieldEffect::default()
    };
    state.credits = Credits::default();
    if let Some(first) = screen_colours.first_mut() {
        *first = 0;
    }
    video.sprite_count = 0;
}

fn reset_dialogue(state: &mut FieldState) {
    state.dialogue.step = DIALOGUE_NONE;
    state.dialogue.place = 0;
    state.dialogue.place_wanted = DIALOGUE_BY_GAME;
    state.dialogue.open_lines = 0;
    state.dialogue.list = NO_DIALOGUE_LIST;
    state.dialogue.own_text = false;
    state.dialogue.speaker = 0;
    state.dialogue.wait = 0;
    state.dialogue.choice = CHOICE_NONE;
    state.dialogue.hand_line = NO_HAND;
}

/// `FieldResetState`: puts the field's own state back to its starting values
/// before a place is loaded.
#[allow(clippy::too_many_arguments)]
pub fn field_reset_state(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    video: &mut FieldVideo,
    screen_colours: &mut [u16; 256],
    walk_step: &mut WalkStep,
    battle_request: &mut BattleRequest,
) {
    game.entered = game.arrival.clone();
    state.field_leaves = FieldLeaves::default();
    state.field_requests = FieldRequests::default();
    state.menu_forbidden = false;
    state.pause_forbidden = false;
    state.brightness_fade.goes_on = false;
    state.tint_fade.goes_on = false;
    state.map_copy.parts = 0;
    state.script_action_pressed = 0;
    state.script_pad_pressed = 0;
    walk_step.leader_height = 1;
    state.field_doors.door_sound = DOOR_SOUND;
    state.field_doors.chest_sound = CHEST_SOUND;
    state.battle_song = BATTLE_SONG;
    battle_request.setup = 0;
    state.palette_numbers_stay = false;
    state.field_random_index = game.time.frames;
    reset_party(state, game);
    reset_screen(state, field_map, video, screen_colours);
    reset_dialogue(state);
}

fn draw_map(
    state: &mut FieldState,
    game: &Game,
    field_map: &mut FieldMap,
    host: &mut dyn FieldPlaceSetupHost,
) {
    host.map_treasures_plane(state, field_map, game);
    state.field_screen.main = field_map.main;
    state.field_screen.sub = field_map.sub;
    host.map_place_picture(state, field_map, game);
    host.map_draw_all(state, field_map);
}

fn build_picture(
    state: &mut FieldState,
    game: &Game,
    field_map: &mut FieldMap,
    host: &mut dyn FieldPlaceSetupHost,
) {
    host.field_reopen_doors(state, field_map);
    draw_map(state, game, field_map, host);
    host.object_palettes_free(state);
    host.object_lists_clear(state);
    host.object_states_clear(state);
    host.objects_show_at_start(state, game, field_map);
    host.window_load_frame_tiles(state, game);
    host.map_load_window_colours(state, game);
    host.field_make_window_frame(state);
    host.window_clear_letters(state);
    host.field_make_letter_map(state);
    host.field_load_small_sprites(state);
    host.window_load_pointer_tiles(state);
    host.field_take_screen(state, field_map);
}

fn brighten(
    state: &mut FieldState,
    game: &Game,
    field_map: &mut FieldMap,
    host: &mut dyn FieldPlaceSetupHost,
) {
    let control = state.field_party.player_control;
    state.field_screen.brightness = state.field_screen.brightness.wrapping_add(1);
    state.field_party.player_control = false;
    host.map_walk_and_scroll(state, game, field_map);
    state.field_party.player_control = control;
}

fn show(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    objects_move: bool,
    host: &mut dyn FieldPlaceSetupHost,
) -> Flow {
    const BUILD: u16 = 0;
    const BRIGHTEN: u16 = 1;
    const THERE: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        BUILD => {
            build_picture(state, &*game, field_map, host);
            at = if state.no_fade_in { THERE } else { BRIGHTEN };
            host.field_frame_ends(state)
        }
        BRIGHTEN => {
            brighten(state, &*game, field_map, host);
            if objects_move {
                host.field_run_objects(state, game, &mut *field_map, battle_request);
            } else {
                host.field_move_colours(state);
            }
            if state.field_leaves.way != WAY_NONE
                && state.field_leaves.way != WAY_MOVIE
            {
                state.no_fade_in = false;
                host.set_play_time_stopped(false);
                at = BRIGHTEN;
                flow_done()
            } else {
                if state.field_screen.brightness >= FULL_BRIGHTNESS {
                    at = THERE;
                }
                host.field_frame_ends(state)
            }
        }
        _ => {
            state.no_fade_in = false;
            host.set_play_time_stopped(false);
            at = THERE;
            flow_done()
        }
    };
    chain.leave(at, keep, flow)
}

/// `FieldShowAgain`: shows the map again after a menu: it fades in while the
/// objects stand still.
pub fn field_show_again(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    host: &mut dyn FieldPlaceSetupHost,
) -> Flow {
    show(chain, state, game, field_map, battle_request, false, host)
}

/// `FieldShowPlace`: shows a place that was just entered: it fades in while
/// the objects already act.
pub fn field_show_place(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    host: &mut dyn FieldPlaceSetupHost,
) -> Flow {
    show(chain, state, game, field_map, battle_request, true, host)
}


#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::field::{
        FieldMap, FieldObject, FieldState, ScreenFade, WalkStep, DIALOGUE_TOP, NO_DIALOGUE_LIST,
    };
    use crate::system::game::Arrival;
    use crate::video::picture::VideoResources;

    struct Host {
        calls: Vec<&'static str>,
        stopped: Vec<bool>,
    }

    impl FieldPlaceSetupHost for Host {
        fn field_find_record(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("find");
        }
        fn field_start_music(&mut self, _state: &FieldState, _game: &mut Game) {
            self.calls.push("music");
        }
        fn field_load_tile_graphics(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("tiles");
        }
        fn map_load_layer3_tiles(
            &mut self,
            _state: &mut FieldState,
            _field_map: &mut FieldMap,
            _game: &Game,
        ) {
            self.calls.push("layer3");
        }
        fn map_load_colours(&mut self, _state: &mut FieldState, _game: &Game) {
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
            _field_map: &mut FieldMap,
            _game: &Game,
        ) {
            self.calls.push("layers");
        }
        fn event_load_script(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("script");
        }
        fn field_load_tile_animations(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("tile_anim");
        }
        fn field_load_palette_animations(
            &mut self,
            _state: &mut FieldState,
            _game: &Game,
        ) {
            self.calls.push("palette_anim");
        }
        fn map_treasures_plane(
            &mut self,
            _state: &mut FieldState,
            _field_map: &mut FieldMap,
            _game: &Game,
        ) {
            self.calls.push("treasures");
        }
        fn map_place_picture(
            &mut self,
            _state: &mut FieldState,
            _field_map: &mut FieldMap,
            _game: &Game,
        ) {
            self.calls.push("place_picture");
        }
        fn map_draw_all(&mut self, _state: &mut FieldState, _field_map: &FieldMap) {
            self.calls.push("draw_all");
        }
        fn field_reopen_doors(&mut self, _state: &mut FieldState, _field_map: &mut FieldMap) {
            self.calls.push("reopen");
        }
        fn object_palettes_free(&mut self, _state: &mut FieldState) {
            self.calls.push("palettes_free");
        }
        fn object_lists_clear(&mut self, _state: &mut FieldState) {
            self.calls.push("lists_clear");
        }
        fn object_states_clear(&mut self, _state: &mut FieldState) {
            self.calls.push("states_clear");
        }
        fn objects_show_at_start(
            &mut self,
            _state: &mut FieldState,
            _game: &Game,
            _field_map: &FieldMap,
        ) {
            self.calls.push("objects_start");
        }
        fn window_load_frame_tiles(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("frame_tiles");
        }
        fn map_load_window_colours(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("window_colours");
        }
        fn field_make_window_frame(&mut self, _state: &mut FieldState) {
            self.calls.push("window_frame");
        }
        fn window_clear_letters(&mut self, _state: &mut FieldState) {
            self.calls.push("clear_letters");
        }
        fn field_make_letter_map(&mut self, _state: &mut FieldState) {
            self.calls.push("letter_map");
        }
        fn field_load_small_sprites(&mut self, _state: &mut FieldState) {
            self.calls.push("small_sprites");
        }
        fn window_load_pointer_tiles(&mut self, _state: &mut FieldState) {
            self.calls.push("pointer_tiles");
        }
        fn field_take_screen(&mut self, _state: &mut FieldState, _field_map: &FieldMap) {
            self.calls.push("take_screen");
        }
        fn map_walk_and_scroll(
            &mut self,
            _state: &mut FieldState,
            _game: &Game,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("walk");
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
        fn field_move_colours(&mut self, _state: &mut FieldState) {
            self.calls.push("colours_move");
        }
        fn field_frame_ends(&mut self, _state: &mut FieldState) -> Flow {
            self.calls.push("ends");
            Flow::Waits
        }
        fn set_play_time_stopped(&mut self, stopped: bool) {
            self.stopped.push(stopped);
        }
    }

    fn make_host() -> Host {
        Host {
            calls: vec![],
            stopped: vec![],
        }
    }

    #[test]
    fn find_record_uses_arrival_modulo_places() {
        let mut places = vec![PlaceRecord::default(); 4];
        places[2].song = 9;
        let mut game = Game::default();
        game.arrival.place = PLACES as u16 + 2;
        assert_eq!(field_find_record(&places, &game).map(|place| place.song), Some(9));
    }

    #[test]
    fn reset_state_restores_the_field_starting_values() {
        let mut state = FieldState::default();
        state.field_party.members = [3, 4, 5];
        state.field_party.characters = [1; 7];
        state.field_party.talk = 9;
        state.field_party.large_object = 8;
        state.field_party.placed = 2;
        state.field_party.gather_command = true;
        state.field_party.push_under_way = true;
        state.field_party.player_control = false;
        state.field_party.still_frames = 7;
        state.field_party.long_still = true;
        state.field_leaves.leave(4, 5);
        state.field_requests.leave = true;
        state.menu_forbidden = true;
        state.pause_forbidden = true;
        state.brightness_fade = ScreenFade {
            goes_on: true,
            goal: 15,
            frames: 2,
            left: 3,
        };
        state.tint_fade.goes_on = true;
        state.map_copy.parts = 0x3F;
        state.script_action_pressed = 0x80;
        state.script_pad_pressed = 0x10;
        state.field_doors.door_sound = 0;
        state.field_doors.chest_sound = 0;
        state.battle_song = 0;
        state.palette_numbers_stay = true;
        state.field_random_index = 0;
        state.field_screen.brightness = 7;
        state.field_screen.tint = Tint {
            parts: 3,
            strength: 4,
        };
        state.field_screen.unmixed = ColourRegion::Outside;
        state.field_screen.shake_x = 3;
        state.field_screen.shake_y = 4;
        state.field_view_align = 2;
        state.field_effect.number = 6;
        state.credits.text = 2;
        state.dialogue.step = DIALOGUE_TOP;
        state.dialogue.place = 2;
        state.dialogue.place_wanted = 2;
        state.dialogue.open_lines = 9;
        state.dialogue.list = 1;
        state.dialogue.own_text = true;
        state.dialogue.speaker = 1;
        state.dialogue.wait = 4;
        state.dialogue.choice = 3;
        state.dialogue.hand_line = 1;
        let mut game = Game::default();
        game.arrival = Arrival {
            place: 7,
            x: 1,
            y: 2,
            facing: 3,
        };
        game.entered = Arrival::default();
        game.time.frames = 44;
        game.march[0..3].copy_from_slice(&[2, 3, 4]);
        let mut field_map = FieldMap {
            shakes: true,
            scrolls: false,
            layer_3_given_up: true,
            ..FieldMap::default()
        };
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        video.sprite_count = 9;
        let mut screen_colours = [5u16; 256];
        let mut walk_step = WalkStep {
            leader_height: 9,
            ..WalkStep::default()
        };
        let mut battle_request = BattleRequest {
            setup: 5,
            ..BattleRequest::default()
        };
        field_reset_state(
            &mut state,
            &mut game,
            &mut field_map,
            &mut video,
            &mut screen_colours,
            &mut walk_step,
            &mut battle_request,
        );
        assert_eq!(game.entered, game.arrival);
        assert_eq!(state.field_leaves, FieldLeaves::default());
        assert_eq!(state.field_requests, FieldRequests::default());
        assert!(!state.menu_forbidden);
        assert!(!state.pause_forbidden);
        assert!(!state.brightness_fade.goes_on);
        assert!(!state.tint_fade.goes_on);
        assert_eq!(state.map_copy.parts, 0);
        assert_eq!(state.script_action_pressed, 0);
        assert_eq!(state.script_pad_pressed, 0);
        assert_eq!(walk_step.leader_height, 1);
        assert_eq!(state.field_doors.door_sound, DOOR_SOUND);
        assert_eq!(state.field_doors.chest_sound, CHEST_SOUND);
        assert_eq!(state.battle_song, BATTLE_SONG);
        assert_eq!(battle_request.setup, 0);
        assert!(!state.palette_numbers_stay);
        assert_eq!(state.field_random_index, 44);
        assert_eq!(state.field_party.members, [NO_OBJECT; 3]);
        assert_eq!(state.field_party.characters, [NO_OBJECT; 7]);
        assert_eq!(state.field_party.known, [2, 3, 4]);
        assert_eq!(state.field_party.talk, NO_OBJECT);
        assert_eq!(state.field_party.large_object, NO_OBJECT);
        assert_eq!(state.field_party.placed, 0);
        assert!(!state.field_party.gather_command);
        assert!(!state.field_party.push_under_way);
        assert!(state.field_party.player_control);
        assert_eq!(state.field_party.still_frames, 0);
        assert!(!state.field_party.long_still);
        assert_eq!(state.field_screen.brightness, 0);
        assert_eq!(state.field_screen.tint, Tint::default());
        assert_eq!(state.field_screen.unmixed, ColourRegion::Never);
        assert_eq!(state.field_screen.shake_x, 0);
        assert_eq!(state.field_screen.shake_y, 0);
        assert!(!field_map.shakes);
        assert!(field_map.scrolls);
        assert!(!field_map.layer_3_given_up);
        assert_eq!(state.field_view_align, 0);
        assert_eq!(state.field_effect.number, EFFECT_NONE);
        assert_eq!(state.credits, Credits::default());
        assert_eq!(screen_colours[0], 0);
        assert_eq!(video.sprite_count, 0);
        assert_eq!(state.dialogue.step, DIALOGUE_NONE);
        assert_eq!(state.dialogue.place, 0);
        assert_eq!(state.dialogue.place_wanted, DIALOGUE_BY_GAME);
        assert_eq!(state.dialogue.open_lines, 0);
        assert_eq!(state.dialogue.list, NO_DIALOGUE_LIST);
        assert!(!state.dialogue.own_text);
        assert_eq!(state.dialogue.speaker, 0);
        assert_eq!(state.dialogue.wait, 0);
        assert_eq!(state.dialogue.choice, CHOICE_NONE);
        assert_eq!(state.dialogue.hand_line, NO_HAND);
        let _ = FieldObject::default();
    }

    #[test]
    fn load_place_calls_every_loader_in_order() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut map = FieldMap::default();
        let mut host = make_host();
        field_load_place(&mut state, &mut game, &mut map, &mut host);
        assert_eq!(
            host.calls,
            vec![
                "find",
                "music",
                "tiles",
                "layer3",
                "colours",
                "clear",
                "layers",
                "script",
                "tile_anim",
                "palette_anim",
            ]
        );
    }

    #[test]
    fn show_again_builds_fades_without_moving_objects_and_stops() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut map = FieldMap {
            main: 5,
            sub: 2,
            ..FieldMap::default()
        };
        let mut host = make_host();
        let mut battle_request = BattleRequest::default();
        let mut chain = FlowChain::new();
        let mut frames = 0;
        loop {
            let flow = chain.run(|chain| {
                field_show_again(
                    chain,
                    &mut state,
                    &mut game,
                    &mut map,
                    &mut battle_request,
                    &mut host,
                )
            });
            frames += 1;
            if flow == Flow::Done {
                break;
            }
            assert!(frames < 40);
        }
        assert_eq!(frames, 17);
        assert_eq!(state.field_screen.brightness, FULL_BRIGHTNESS);
        assert_eq!(state.field_screen.main, 5);
        assert_eq!(state.field_screen.sub, 2);
        assert_eq!(
            host.calls.iter().filter(|call| **call == "colours_move").count(),
            15
        );
        assert!(!host.calls.contains(&"objects"));
        assert_eq!(host.stopped, vec![false]);
        assert!(!state.no_fade_in);
        let build = [
            "reopen",
            "treasures",
            "place_picture",
            "draw_all",
            "palettes_free",
            "lists_clear",
            "states_clear",
            "objects_start",
            "frame_tiles",
            "window_colours",
            "window_frame",
            "clear_letters",
            "letter_map",
            "small_sprites",
            "pointer_tiles",
            "take_screen",
        ];
        assert_eq!(&host.calls[..build.len()], build);
    }

    #[test]
    fn show_place_moves_objects_and_leaving_early_ends_fade() {
        let mut state = FieldState::default();
        state.field_screen.brightness = 14;
        let mut game = Game::default();
        let mut map = FieldMap::default();
        let mut host = make_host();
        let mut battle_request = BattleRequest::default();
        let mut chain = FlowChain::new();
        assert_eq!(
            chain.run(|chain| field_show_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut battle_request,
                &mut host
            )),
            Flow::Waits
        );
        assert_eq!(
            chain.run(|chain| field_show_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut battle_request,
                &mut host
            )),
            Flow::Waits
        );
        assert_eq!(state.field_screen.brightness, FULL_BRIGHTNESS);
        assert_eq!(
            host.calls.iter().filter(|call| **call == "objects").count(),
            1
        );
        assert!(!host.calls.contains(&"colours_move"));
        assert_eq!(
            chain.run(|chain| field_show_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut battle_request,
                &mut host
            )),
            Flow::Done
        );
        assert_eq!(host.stopped, vec![false]);

        let mut state = FieldState::default();
        state.field_leaves.leave(crate::field::event_movies::WAY_PLACE, 0);
        let mut host = make_host();
        let mut chain = FlowChain::new();
        assert_eq!(
            chain.run(|chain| field_show_again(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut battle_request,
                &mut host
            )),
            Flow::Waits
        );
        assert_eq!(
            chain.run(|chain| field_show_again(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut battle_request,
                &mut host
            )),
            Flow::Done
        );
        assert_eq!(state.field_screen.brightness, 1);
        assert_eq!(host.stopped, vec![false]);
    }
}

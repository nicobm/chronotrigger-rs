//! `main_loop.c`: the field's main loop, its per-frame ends, and the game's
//! outer place / world loop.

use crate::data::tables::field::FieldFiguresTables;
use crate::field::FieldColoursTables;
use crate::field::event_movies::{
    FieldLeaves, WAY_MOVIE, WAY_NONE, WAY_POWER_ON, WAY_SCENE, WAY_SCENE_AT_ONCE,
};
use crate::field::event_run::{event_queue_objects, event_run_queue, FieldEventRunHost};
use crate::field::field_video::FieldVideo;
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::object_poses_run::object_poses_run;
use crate::field::object_shown::{
    ObjectShowTables, object_sprites_clear, objects_move_and_show,
};
use crate::field::palette_animation::field_move_colours;
use crate::field::place_requests::field_forget_doors;
use crate::field::screen_lines::field_waves_step;
use crate::field::sprite_list::sprite_list_build;
use crate::field::{FieldMap, FieldState};
use crate::input::pads::{Buttons, PadButtons};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::{BattleRequest, Game, FIRST_WORLD, WORLDS_END};
use crate::video::picture::VideoResources;
use crate::world::TouchChoice;

/// What the field main loop asks of the systems around it.
pub trait FieldMainLoopHost {
    fn field_reset_state(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    );
    fn field_take_screen(&mut self, state: &mut FieldState, field_map: &FieldMap);
    fn field_load_place(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
    );
    fn event_movies_forget(&mut self);
    fn event_start_place(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    );
    fn field_show_place(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow;
    #[allow(clippy::too_many_arguments)]
    fn field_check_menu_buttons(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
        buttons: &PadButtons,
        touch: TouchChoice,
    ) -> Flow;
    fn field_do_requests(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow;
    fn map_walk_and_scroll(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
    );
    fn field_move_colours(&mut self, state: &mut FieldState);
    fn field_check_talk_button(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &FieldMap,
        pressed: Buttons,
    );
    fn field_run_text_window(&mut self, state: &mut FieldState, game: &Game);
    fn field_step_effect(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow;
    fn field_run_letter_lines(&mut self, state: &mut FieldState, field_map: &FieldMap);
    fn field_run_objects(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    );
    #[allow(clippy::too_many_arguments)]
    fn event_leave_for_scene(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &BattleRequest,
        number: u8,
        at_once: bool,
    ) -> Flow;
    fn movie_play(&mut self, chain: &mut FlowChain, number: u8) -> Flow;
    fn system_restart(&mut self);
    fn start_game(&mut self, game: &mut Game);
    fn quick_save_return(&mut self, game: &mut Game);
    fn world_run(&mut self, chain: &mut FlowChain, game: &mut Game) -> Flow;
}

/// `FieldRunObjects`: one frame of the objects, moving colours, poses and
/// sprites.
#[allow(clippy::too_many_arguments)]
pub fn field_run_objects(
    state: &mut FieldState,
    field_map: &FieldMap,
    video: &mut FieldVideo,
    object_tables: &ObjectShowTables<'_>,
    resources: &mut VideoResources,
    sprite_tables: &MapDrawTables<'_>,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    colour_tables: &FieldColoursTables<'_>,
    figures: &FieldFiguresTables<'_>,
    event_host: &mut dyn FieldEventRunHost,
) {
    if state.field_leaves.way == WAY_NONE {
        event_queue_objects(state);
        event_run_queue(state, event_host);
    }
    field_run_objects_after_events(
        state,
        field_map,
        video,
        object_tables,
        resources,
        sprite_tables,
        screen_colours,
        shown_colours,
        colour_tables,
        figures,
    );
}

/// The part of [`field_run_objects`] after the scripts' turns: moving
/// colours, object movement, poses, sprites and waves.
#[allow(clippy::too_many_arguments)]
pub fn field_run_objects_after_events(
    state: &mut FieldState,
    field_map: &FieldMap,
    video: &mut FieldVideo,
    object_tables: &ObjectShowTables<'_>,
    resources: &mut VideoResources,
    sprite_tables: &MapDrawTables<'_>,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    colour_tables: &FieldColoursTables<'_>,
    figures: &FieldFiguresTables<'_>,
) {
    field_move_colours(state, screen_colours, shown_colours, colour_tables);
    let screen = state.field_screen;
    let field_sprite_tiles = video.sprite_tiles;
    objects_move_and_show(
        state,
        field_map,
        screen,
        video,
        object_tables,
        screen_colours,
        shown_colours,
    );
    object_poses_run(state, resources, field_sprite_tiles, figures);
    let screen = state.field_screen;
    sprite_list_build(state, video, field_map, &screen, sprite_tables);
    field_waves_step(&mut state.field_screen);
}

/// `FieldFrameEnds`: ends the main loop's frame, keeping the leader's still
/// frame count.
pub fn field_frame_ends(state: &mut FieldState) -> Flow {
    state.field_party.still_frames = state
        .field_party
        .still_frames
        .wrapping_add(1)
        & 0x3FF;
    flow_wait()
}

/// `FieldStandStillFrame`: one frame in which the map may scroll but no
/// object moves.
pub fn field_stand_still_frame(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    host: &mut dyn FieldMainLoopHost,
) -> Flow {
    host.map_walk_and_scroll(state, game, field_map);
    host.field_move_colours(state);
    field_waves_step(&mut state.field_screen);
    field_frame_ends(state)
}

fn set_up(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    host: &mut dyn FieldMainLoopHost,
) {
    host.field_reset_state(state, game, field_map, battle_request);
    host.field_take_screen(state, field_map);
    host.field_load_place(state, game, field_map);
    object_sprites_clear(state);
    host.event_movies_forget();
    host.event_start_place(state, game, field_map, battle_request);
    field_forget_doors(state);
}

/// `FieldRunPlace`: enters a place and runs it until the party leaves it.
#[allow(clippy::too_many_arguments)]
pub fn field_run_place(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    buttons: &PadButtons,
    touch: TouchChoice,
    host: &mut dyn FieldMainLoopHost,
) -> Flow {
    const ENTER: u16 = 0;
    const SHOW: u16 = 1;
    const TURN: u16 = 2;
    const MENUS: u16 = 3;
    const REQUESTS: u16 = 4;
    const EFFECT: u16 = 5;
    const LEAVE: u16 = 6;
    const MOVIE_PLAYS: u16 = 7;
    const SCENE_RUNS: u16 = 8;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            ENTER => {
                set_up(state, game, field_map, battle_request, host);
                at = SHOW;
            }
            SHOW => {
                let show_place = state.field_leaves.way == WAY_NONE
                    || state.field_leaves.way == WAY_MOVIE;
                if show_place
                    && host.field_show_place(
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
                at = if state.field_leaves.way != WAY_NONE {
                    LEAVE
                } else {
                    TURN
                };
            }
            TURN => {
                state.script_pad_pressed |= state.pad_pressed;
                state.script_action_pressed |= buttons.pressed;
                at = MENUS;
            }
            MENUS => {
                if host.field_check_menu_buttons(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                    buttons,
                    touch,
                ) == Flow::Waits
                {
                    at = MENUS;
                    break Flow::Waits;
                }
                if state.field_leaves.way != WAY_NONE {
                    at = LEAVE;
                } else {
                    at = REQUESTS;
                }
            }
            REQUESTS => {
                if host.field_do_requests(
                    chain,
                    state,
                    game,
                    battle_request,
                    field_map,
                ) == Flow::Waits
                {
                    at = REQUESTS;
                    break Flow::Waits;
                }
                if state.field_leaves.way != WAY_NONE {
                    at = LEAVE;
                    continue;
                }
                host.map_walk_and_scroll(state, game, field_map);
                host.field_check_talk_button(
                    state,
                    game,
                    field_map,
                    buttons.pressed,
                );
                host.field_run_text_window(state, game);
                at = EFFECT;
            }
            EFFECT => {
                if host.field_step_effect(chain, state, game, battle_request, field_map) == Flow::Waits {
                    at = EFFECT;
                    break Flow::Waits;
                }
                host.field_run_letter_lines(state, field_map);
                host.field_run_objects(state, game, field_map, battle_request);
                if state.field_leaves.way != WAY_NONE {
                    at = LEAVE;
                    continue;
                }
                at = TURN;
                break field_frame_ends(state);
            }
            LEAVE => match state.field_leaves.way {
                WAY_MOVIE => {
                    at = MOVIE_PLAYS;
                }
                WAY_SCENE | WAY_SCENE_AT_ONCE => {
                    at = SCENE_RUNS;
                }
                WAY_POWER_ON => {
                    host.system_restart();
                    at = LEAVE;
                    break flow_wait();
                }
                _ => {
                    state.field_screen.brightness = 0;
                    at = LEAVE;
                    break flow_done();
                }
            },
            MOVIE_PLAYS => {
                if host.movie_play(chain, state.field_leaves.number) == Flow::Waits {
                    at = MOVIE_PLAYS;
                    break Flow::Waits;
                }
                state.field_leaves = FieldLeaves::default();
                at = TURN;
                break field_frame_ends(state);
            }
            _ => {
                let at_once = state.field_leaves.way == WAY_SCENE_AT_ONCE;
                let number = state.field_leaves.number;
                if host.event_leave_for_scene(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                    number,
                    at_once,
                ) == Flow::Waits
                {
                    at = SCENE_RUNS;
                    break Flow::Waits;
                }
                at = SCENE_RUNS;
                break flow_done();
            }
        }
    };
    chain.leave(at, keep, flow)
}

/// `FieldStartGame`: the start of the game proper.
pub fn field_start_game(game: &mut Game, host: &mut dyn FieldMainLoopHost) {
    host.start_game(game);
}

/// `GameMain`: the game's main program: starts the game and goes from place
/// to place.
#[allow(clippy::too_many_arguments)]
pub fn game_main(
    chain: &mut FlowChain,
    state: &mut FieldState,
    game: &mut Game,
    field_map: &mut FieldMap,
    battle_request: &mut BattleRequest,
    buttons: &PadButtons,
    touch: TouchChoice,
    host: &mut dyn FieldMainLoopHost,
) -> Flow {
    const START: u16 = 0;
    const NEXT: u16 = 1;
    const IN_PLACE: u16 = 2;
    const ON_WORLD: u16 = 3;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            START => {
                field_start_game(game, host);
                host.quick_save_return(game);
                at = NEXT;
            }
            NEXT => {
                if game.arrival.place >= WORLDS_END {
                    host.system_restart();
                    at = NEXT;
                    break flow_wait();
                }
                at = if game.arrival.place >= FIRST_WORLD {
                    ON_WORLD
                } else {
                    IN_PLACE
                };
            }
            IN_PLACE => {
                if field_run_place(
                    chain,
                    state,
                    game,
                    field_map,
                    battle_request,
                    buttons,
                    touch,
                    host,
                ) == Flow::Waits
                {
                    at = IN_PLACE;
                    break Flow::Waits;
                }
                at = NEXT;
            }
            _ => {
                if host.world_run(chain, game) == Flow::Waits {
                    at = ON_WORLD;
                    break Flow::Waits;
                }
                at = NEXT;
            }
        }
    };
    chain.leave(at, keep, flow)
}


#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::field::event_movies::WAY_PLACE;
    use crate::field::{FieldState, LAYER_2};
    use crate::input::pads::{BUTTON_A, BUTTON_DOWN};

    struct Host {
        calls: Vec<&'static str>,
        show: Flow,
        menus: Flow,
        requests: Flow,
        effects: Flow,
        leave_scene: Flow,
        movie: Flow,
        world: Flow,
        scene_calls: Vec<(u8, bool)>,
        movies_played: Vec<u8>,
        reset_place: Option<u16>,
        world_ends: bool,
    }

    impl Host {
        fn new() -> Self {
            Self {
                calls: vec![],
                show: Flow::Done,
                menus: Flow::Done,
                requests: Flow::Done,
                effects: Flow::Done,
                leave_scene: Flow::Done,
                movie: Flow::Done,
                world: Flow::Done,
                scene_calls: vec![],
                movies_played: vec![],
                reset_place: None,
                world_ends: false,
            }
        }
    }

    impl FieldMainLoopHost for Host {
        fn field_reset_state(
            &mut self,
            _state: &mut FieldState,
            game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("reset");
            if let Some(place) = self.reset_place {
                game.arrival.place = place;
            }
        }
        fn field_take_screen(&mut self, _state: &mut FieldState, _field_map: &FieldMap) {
            self.calls.push("screen");
        }
        fn field_load_place(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("load");
        }
        fn event_movies_forget(&mut self) {
            self.calls.push("movies_forget");
        }
        fn event_start_place(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) {
            self.calls.push("start_place");
        }
        fn field_show_place(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
        ) -> Flow {
            self.calls.push("show");
            self.show
        }
        fn field_check_menu_buttons(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &mut BattleRequest,
            _buttons: &PadButtons,
            _touch: TouchChoice,
        ) -> Flow {
            self.calls.push("menus");
            self.menus
        }
        fn field_do_requests(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _battle_request: &mut BattleRequest,
            _field_map: &mut FieldMap,
        ) -> Flow {
            self.calls.push("requests");
            self.requests
        }
        fn map_walk_and_scroll(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
        ) {
            self.calls.push("walk");
        }
        fn field_move_colours(&mut self, _state: &mut FieldState) {
            self.calls.push("colours");
        }
        fn field_check_talk_button(
            &mut self,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &FieldMap,
            _pressed: Buttons,
        ) {
            self.calls.push("talk");
        }
        fn field_run_text_window(&mut self, _state: &mut FieldState, _game: &Game) {
            self.calls.push("text");
        }
        fn field_step_effect(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _battle_request: &mut BattleRequest,
            _field_map: &mut FieldMap,
        ) -> Flow {
            self.calls.push("effect");
            self.effects
        }
        fn field_run_letter_lines(&mut self, _state: &mut FieldState, _field_map: &FieldMap) {
            self.calls.push("letter");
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
        fn event_leave_for_scene(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut FieldState,
            _game: &mut Game,
            _field_map: &mut FieldMap,
            _battle_request: &BattleRequest,
            number: u8,
            at_once: bool,
        ) -> Flow {
            self.calls.push("scene");
            self.scene_calls.push((number, at_once));
            self.leave_scene
        }
        fn movie_play(&mut self, _chain: &mut FlowChain, number: u8) -> Flow {
            self.calls.push("movie");
            self.movies_played.push(number);
            self.movie
        }
        fn system_restart(&mut self) {
            self.calls.push("restart");
        }
        fn start_game(&mut self, _game: &mut Game) {
            self.calls.push("start_game");
        }
        fn quick_save_return(&mut self, _game: &mut Game) {
            self.calls.push("quick_save");
        }
        fn world_run(&mut self, _chain: &mut FlowChain, game: &mut Game) -> Flow {
            self.calls.push("world");
            if self.world == Flow::Done && self.world_ends {
                game.arrival.place = WORLDS_END;
            }
            self.world
        }
    }

    #[test]
    fn frame_ends_counts_still_frames_and_stand_still_steps_waves() {
        let mut state = FieldState::default();
        state.field_party.still_frames = 0x3FF;
        assert_eq!(field_frame_ends(&mut state), Flow::Waits);
        assert_eq!(state.field_party.still_frames, 0);
        state.field_screen.waves[LAYER_2] = true;
        state.field_screen.wave_line = 5;
        let mut map = FieldMap::default();
        let mut host = Host::new();
        let mut game = Game::default();
        let flow = field_stand_still_frame(&mut state, &mut game, &mut map, &mut host);
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.calls, vec!["walk", "colours"]);
        assert_eq!(state.field_screen.wave_line, 6);
        assert_eq!(state.field_party.still_frames, 1);
    }

    #[test]
    fn run_place_waits_for_show_then_runs_one_frame() {
        let mut state = FieldState::default();
        state.pad_pressed = BUTTON_DOWN;
        let mut game = Game::default();
        let mut map = FieldMap::default();
        let mut request = BattleRequest::default();
        let buttons = PadButtons {
            pressed: BUTTON_A,
            ..PadButtons::default()
        };
        let mut host = Host::new();
        host.show = Flow::Waits;
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(
            host.calls,
            vec!["reset", "screen", "load", "movies_forget", "start_place", "show"]
        );
        assert_eq!(state.field_party.still_frames, 0);
        host.show = Flow::Done;
        host.calls.clear();
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(
            host.calls,
            vec![
                "show",
                "menus",
                "requests",
                "walk",
                "talk",
                "text",
                "effect",
                "letter",
                "objects",
            ]
        );
        assert_eq!(state.script_pad_pressed, BUTTON_DOWN);
        assert_eq!(state.script_action_pressed, BUTTON_A);
        assert_eq!(state.field_party.still_frames, 1);
    }

    #[test]
    fn run_place_leaves_for_movie_scene_power_and_place() {
        let mut game = Game::default();
        let mut map = FieldMap::default();
        let mut request = BattleRequest::default();
        let buttons = PadButtons::default();

        let mut state = FieldState::default();
        state.field_leaves.leave(WAY_MOVIE, 2);
        let mut host = Host::new();
        host.movie = Flow::Waits;
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.movies_played, vec![2]);
        host.movie = Flow::Done;
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(state.field_leaves.way, WAY_NONE);

        let mut state = FieldState::default();
        state.field_leaves.leave(WAY_SCENE, 0x85);
        let mut host = Host::new();
        host.leave_scene = Flow::Waits;
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.scene_calls, vec![(0x85, false)]);
        host.leave_scene = Flow::Done;
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);

        let mut state = FieldState::default();
        state.field_leaves.leave(WAY_POWER_ON, 0);
        let mut host = Host::new();
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert!(host.calls.contains(&"restart"));

        let mut state = FieldState::default();
        state.field_leaves.leave(WAY_PLACE, 0);
        state.field_screen.brightness = 9;
        let mut host = Host::new();
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            field_run_place(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.field_screen.brightness, 0);
    }

    #[test]
    fn game_main_starts_runs_world_and_restarts_at_the_end() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        game.arrival.place = 0;
        let mut map = FieldMap::default();
        let mut request = BattleRequest::default();
        let buttons = PadButtons::default();
        let mut host = Host::new();
        host.reset_place = Some(FIRST_WORLD);
        host.world = Flow::Waits;
        state.field_leaves.leave(WAY_PLACE, 0);
        let mut chain = FlowChain::new();
        let flow = chain.run(|chain| {
            game_main(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(
            host.calls,
            vec![
                "start_game",
                "quick_save",
                "reset",
                "screen",
                "load",
                "movies_forget",
                "start_place",
                "world",
            ]
        );
        assert_eq!(game.arrival.place, FIRST_WORLD);
        host.world = Flow::Done;
        host.world_ends = true;
        host.calls.clear();
        let flow = chain.run(|chain| {
            game_main(
                chain,
                &mut state,
                &mut game,
                &mut map,
                &mut request,
                &buttons,
                TouchChoice::default(),
                &mut host,
            )
        });
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.calls, vec!["world", "restart"]);
    }
}

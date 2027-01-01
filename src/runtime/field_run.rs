//! Running field event scripts over the runtime.
//!
//! [`FieldEventRunner`] owns the disjoint borrows needed to turn one script
//! command into a [`FieldCommandContext`] and to check place movies. The
//! runtime splits its own fields into this runner and the field state, so no
//! mutable state is aliased while a command runs.

use crate::data::tables::field::MOVING_TILES;
use crate::field::event_dispatch::{FieldCommandContext, run_event_command};
use crate::field::event_movies::{event_movie_before, FieldMoviesState};
use crate::field::event_run::FieldEventRunHost;
use crate::field::event_start::FieldStartHost;
use crate::field::field_video::FieldVideo;
use crate::field::tile_animation::MovingTileState;
use crate::field::{
    EventNext, FieldMap, FieldState, WalkStep,
};
use crate::input::pads::{PadButtons, PadsState};
use crate::menu::text_codes::MenuTextState;
use crate::menu::MenuState;
use crate::runtime::field_host::FieldHost;
use crate::runtime::{GameRuntime, RuntimeTables};
use crate::state::{AppState, GameState, RunState, SceneResult};
use crate::system::game::{BattleRequest, Game, NAME_LETTERS, NAMES, SceneRequest};
use crate::system::types::LanguageState;
use crate::system::window_wipe::WipeState;
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

/// The host and game borrows one field script execution needs.
pub struct FieldEventRunner<'a> {
    pub tables: &'a RuntimeTables,
    pub host: FieldHost<'a>,
    pub field_movies: &'a mut FieldMoviesState,
    pub game: &'a mut Game,
    pub field_map: &'a mut FieldMap,
    pub battle_request: &'a mut BattleRequest,
    pub scene_request: &'a mut SceneRequest,
    pub scene_result: &'a mut SceneResult,
    pub wipe: &'a mut WipeState,
    pub walk_step: &'a mut WalkStep,
    pub moving_tiles: &'a mut [MovingTileState; MOVING_TILES],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub song_volume: &'a mut u8,
    pub language: &'a LanguageState,
    pub first_names: &'a [[u8; NAME_LETTERS]; NAMES],
    pub menu_text: &'a mut MenuTextState,
    pub pads: &'a PadsState,
    pub buttons: &'a PadButtons,
}

impl FieldEventRunHost for FieldEventRunner<'_> {
    fn run_command(&mut self, state: &mut FieldState, at: u16) -> EventNext {
        let Self {
            tables,
            host,
            game,
            field_map,
            battle_request,
            scene_request,
            scene_result,
            wipe,
            walk_step,
            moving_tiles,
            screen_colours,
            shown_colours,
            song_volume,
            language,
            first_names,
            menu_text,
            pads,
            buttons,
            ..
        } = self;
        let mut ctx = FieldCommandContext {
            state,
            game,
            field_map,
            battle_request,
            scene_request,
            scene_result,
            wipe,
            walk_step,
            moving_tiles,
            screen_colours,
            shown_colours,
            song_volume,
            language,
            first_names,
            menu_text,
            tables: &tables.game_tables,
            figures: &tables.figures,
            places: &tables.places,
            screen_tables: &tables.screen,
            moving_tables: &tables.moving,
            pads,
            buttons,
            host: &mut *host,
        };
        run_event_command(&mut ctx, at)
    }

    fn event_movie_before(&mut self, state: &mut FieldState, at: u16) -> bool {
        event_movie_before(
            self.field_movies,
            &mut state.field_leaves,
            self.game.arrival.place,
            at,
            &state.brightness_fade,
        )
    }
}

impl FieldStartHost for FieldEventRunner<'_> {
    fn event_restart_object(&mut self, state: &mut FieldState, object: u8) {
        crate::field::event_run::event_restart_object(state, object, self);
    }

    fn event_run_place_script(&mut self, state: &mut FieldState) {
        crate::field::event_run::event_run_place_script(state, self);
    }

    fn party_trail_start(&mut self, state: &mut FieldState, game: &Game) {
        let field_map = &*self.field_map;
        let slopes = &self.tables.game_tables.ground_slopes;
        crate::field::party_follow::party_trail_start(
            state,
            game,
            field_map,
            slopes,
            self.walk_step,
        );
    }

    fn object_states_clear(&mut self, state: &mut FieldState) {
        crate::field::object_shown::object_states_clear(state);
    }
}

struct StateParts<'a> {
    game: &'a mut Game,
    battle_request: &'a mut BattleRequest,
    scene_request: &'a mut SceneRequest,
    scene_result: &'a mut SceneResult,
    screen_colours: &'a mut [u16; 256],
    shown_colours: &'a mut [u16; 256],
    language: &'a LanguageState,
    picture: &'a mut Picture,
    resources: &'a mut VideoResources,
    wipe: &'a mut WipeState,
    run: &'a RunState,
}

impl<'a> StateParts<'a> {
    fn from_state(state: &'a mut AppState) -> Self {
        let AppState { game, run, .. } = state;
        let GameState {
            game,
            battle_request,
            scene_request,
            scene_result,
            screen_colours,
            shown_colours,
            language,
            picture,
            resources,
            wipe,
            ..
        } = game;
        Self {
            game,
            battle_request,
            scene_request,
            scene_result,
            screen_colours,
            shown_colours,
            language,
            picture,
            resources,
            wipe,
            run,
        }
    }
}

struct FieldBorrow<'a> {
    state: &'a mut FieldState,
    runner: FieldEventRunner<'a>,
}

fn borrow_runtime(runtime: &mut GameRuntime) -> FieldBorrow<'_> {
    let GameRuntime {
        state,
        tables,
        field_state,
        field_map,
        field_place,
        field_place_index,
        first_names,
        field_video,
        field_movies,
        menu,
        menu_text,
        tile_animation,
        walk_step,
        song_volume,
        ..
    } = runtime;
    let place = *field_place;
    let place_index = *field_place_index;
    let parts = StateParts::from_state(state);
    let host = FieldHost {
        tables,
        resources: parts.resources,
        picture: parts.picture,
        view: &parts.run.view,
        field_video,
        place,
        place_index,
        menu,
    };
    let runner = FieldEventRunner {
        tables,
        host,
        field_movies,
        game: parts.game,
        field_map,
        battle_request: parts.battle_request,
        scene_request: parts.scene_request,
        scene_result: parts.scene_result,
        wipe: parts.wipe,
        walk_step,
        moving_tiles: &mut tile_animation.moving_tiles,
        screen_colours: parts.screen_colours,
        shown_colours: parts.shown_colours,
        song_volume,
        language: parts.language,
        first_names,
        menu_text,
        pads: &parts.run.pads,
        buttons: &parts.run.pads.buttons,
    };
    FieldBorrow {
        state: field_state,
        runner,
    }
}

/// Runs one command at `at` against the runtime.
pub fn execute_command(runtime: &mut GameRuntime, at: u16) -> EventNext {
    let FieldBorrow { state, mut runner } = borrow_runtime(runtime);
    runner.run_command(state, at)
}

impl GameRuntime {
    /// `EventRunPlaceScript`: runs object 0's place script from its second
    /// function to the first end command.
    pub fn run_field_place_script(&mut self) {
        let FieldBorrow { state, mut runner } = borrow_runtime(self);
        crate::field::event_run::event_run_place_script(state, &mut runner);
    }

    /// `EventRestartObject`: runs an object's start-up function and resets
    /// the rest of its script state.
    pub fn restart_field_object(&mut self, object: u8) {
        let FieldBorrow { state, mut runner } = borrow_runtime(self);
        crate::field::event_run::event_restart_object(state, object, &mut runner);
    }

    /// `EventQueueObjects` + `EventRunQueue`: gives every due object its turn.
    pub fn run_field_object_queue(&mut self) {
        let FieldBorrow { state, mut runner } = borrow_runtime(self);
        crate::field::event_run::event_queue_objects(state);
        crate::field::event_run::event_run_queue(state, &mut runner);
    }

    /// `EventLoadScript`: copies the place script for `game.arrival` into
    /// the field's script bytes.
    pub fn load_field_script(&mut self) {
        let place = self.field_place;
        crate::field::event_start::event_load_script(
            &mut self.field_state,
            &self.state.game.game,
            &place,
            &self.tables.scripts,
        );
    }

    /// `EventStartPlace`: reads the place script, starts every object's
    /// start-up function and runs the place script.
    pub fn start_field_place(&mut self) {
        let place = self.field_place;
        let game_snapshot = self.state.game.game.clone();
        let FieldBorrow { state, mut runner } = borrow_runtime(self);
        let tables = runner.tables;
        crate::field::event_start::event_start_place(
            state,
            &game_snapshot,
            &place,
            &tables.scripts,
            &mut runner,
        );
    }

    /// `EventBeginFunction`: starts one of an object's functions at a level.
    pub fn begin_field_function(&mut self, object: u8, level: u8, at: u16) {
        crate::field::event_run::event_begin_function(&mut self.field_state, object, level, at);
    }

    /// `EventTalkToObject`: starts the talk function of an object.
    pub fn talk_to_field_object(&mut self, object: u8) {
        crate::field::event_run::event_talk_to_object(&mut self.field_state, object);
    }

    /// `EventStartGathering`: makes a follower use the gather own-script.
    pub fn gather_field_object(&mut self, object: u8) {
        crate::field::event_run::event_start_gathering(&mut self.field_state, object);
    }
}

const _: () = {
    let _ = (MenuState::new, View::default, FieldVideo::new);
};

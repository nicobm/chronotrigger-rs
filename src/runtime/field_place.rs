//! Loading and showing a place over the runtime state.
//!
//! [`PlaceSetupHost`] implements the callbacks of `place_setup.c` from the
//! runtime's shared tables, video resources, palettes, menu and animation
//! state. The field state, game record and map are borrowed separately by
//! the caller, so the host never aliases them.

use crate::data::tables::field::{PlaceChest, PlaceRecord, PLACES};
use crate::field::FieldColoursTables;
use crate::field::event_movies::WAY_NONE;
use crate::field::field_interrupts::{FieldInterruptsHost, FieldInterruptsState};
use crate::field::field_video::{field_cut_show, field_sprites_show, FieldVideo};
use crate::field::main_loop::field_run_objects_after_events;
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::object_shown::ObjectShowTables;
use crate::field::place_setup::{FieldPlaceSetupHost, field_find_record};
use crate::field::screen_lines::field_lines_show;
use crate::field::screen_shapes::field_effect_show;
use crate::field::tile_animation::TileAnimationState;
use crate::field::{FieldMap, FieldState, MapCopy, MapHost, WalkStep};
use crate::input::pads::{MenuPadState, PadButtons, PadsState};
use crate::menu::text_codes::MenuTextState;
use crate::menu::MenuState;
use crate::runtime::field_host::FieldHost;
use crate::runtime::field_run::FieldEventRunner;
use crate::runtime::{GameRuntime, RuntimeTables};
use crate::state::{AppState, GameState, RunState, SceneResult};
use crate::system::flow::Flow;
use crate::system::frame::{FrameWorkId, SystemState};
use crate::system::game::{BattleRequest, Game, NAME_LETTERS, NAMES, SceneRequest};
use crate::system::types::LanguageState;
use crate::system::window_wipe::WipeState;
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

/// The shared state and callbacks of `FieldLoadPlace`, `FieldShowPlace` and
/// the per-frame field work.
pub struct PlaceSetupHost<'a> {
    pub tables: &'a RuntimeTables,
    pub resources: &'a mut VideoResources,
    pub picture: &'a mut Picture,
    pub view: &'a View,
    pub field_video: &'a mut FieldVideo,
    pub field_interrupts: &'a mut FieldInterruptsState,
    pub walk_step: &'a mut WalkStep,
    pub tile_animation: &'a mut TileAnimationState,
    pub field_movies: &'a mut crate::field::event_movies::FieldMoviesState,
    pub menu: &'a mut MenuState,
    pub menu_text: &'a mut MenuTextState,
    pub scene_request: &'a mut SceneRequest,
    pub scene_result: &'a mut SceneResult,
    pub wipe: &'a mut WipeState,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub song_volume: &'a mut u8,
    pub language: &'a LanguageState,
    pub first_names: &'a [[u8; NAME_LETTERS]; NAMES],
    pub pads: &'a PadsState,
    pub menu_pad: &'a mut MenuPadState,
    pub system: &'a mut SystemState,
    pub play_time_stopped: &'a mut bool,
    pub place: &'a mut PlaceRecord,
    pub place_index: &'a mut usize,
}

fn colours_of(tables: &RuntimeTables) -> FieldColoursTables<'_> {
    FieldColoursTables {
        figure_colours: &tables.figures.figure_colours,
        place_colours: &tables.places.place_colours,
        window_design_colours: &tables.screen.window_design_colours,
        moving_colours: &tables.moving.place_moving_colours,
        moving_colour_pictures: &tables.moving.moving_colour_pictures,
        moving_colour_lists: &tables.moving.moving_colour_lists,
    }
}

fn map_tables_of<'a>(
    tables: &'a RuntimeTables,
    place: &'a PlaceRecord,
    place_index: usize,
) -> MapDrawTables<'a> {
    MapDrawTables {
        places: &tables.places,
        sides: &tables.sides,
        place,
        place_index,
    }
}

impl crate::field::field_sound::FieldMusicHost for PlaceSetupHost<'_> {
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        crate::sound::sound_request(command, value_1, value_2, value_3);
    }

    fn sound_want_effect_set(&mut self, set: crate::sound::SoundEffectSet) {
        crate::sound::sound_want_effect_set(set);
    }
}

impl PlaceSetupHost<'_> {
    fn update_record(&mut self, game: &Game) {
        let index = usize::from(game.arrival.place % PLACES as u16);
        let record = field_find_record(&self.tables.places.place_records, game)
            .copied()
            .unwrap_or_default();
        *self.place = record;
        *self.place_index = index;
    }
}

impl FieldInterruptsHost for PlaceSetupHost<'_> {
    fn menu_read_pad(&mut self, game: &Game, buttons: &mut PadButtons) {
        self.menu_pad
            .read_joypad(self.pads, &game.settings.buttons, buttons);
    }

    fn field_move_tiles(&mut self) {
        let place = *self.place;
        crate::field::tile_animation::field_move_tiles(
            self.tile_animation,
            self.resources,
            self.field_video.ground_tiles,
            &place,
            &self.tables.moving,
        );
    }

    fn field_choice_show(&mut self, dialogue: &crate::field::Dialogue) {
        crate::field::choice_pointer::field_choice_show(
            dialogue,
            self.field_video,
            self.resources,
        );
    }

    fn show(&mut self, state: &FieldState, field_map: &FieldMap) {
        PlaceSetupHost::show(self, state, field_map);
    }

    fn field_picture_start(&mut self) {
        crate::field::field_video::field_picture_start(self.field_video, self.picture);
    }

    fn system_frame_work_field(&mut self) {
        let _ = self.system.set_frame_work(Some(FrameWorkId::Field));
    }

    fn field_find_record(&mut self, game: &Game) {
        self.update_record(game);
    }

    fn window_load_frame_tiles(&mut self, game: &Game) {
        crate::field::tile_graphics_load::window_load_frame_tiles(
            self.field_video,
            self.resources,
            game,
            &self.tables.screen,
        );
    }

    fn window_load_pointer_tiles(&mut self) {
        crate::field::tile_graphics_load::window_load_pointer_tiles(
            self.field_video,
            self.resources,
            &self.tables.screen,
        );
    }

    fn event_load_script(&mut self, state: &mut FieldState, game: &Game) {
        let place = *self.place;
        crate::field::event_start::event_load_script(
            state,
            game,
            &place,
            &self.tables.scripts,
        );
    }
}

impl MapHost for PlaceSetupHost<'_> {
    fn field_screen_show(
        &mut self,
        field_map: &FieldMap,
        field_screen: &crate::field::FieldScreen,
        shown_colours: &[u16; 256],
    ) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        crate::field::field_video::field_screen_show(
            self.field_video,
            self.resources,
            self.picture,
            self.view,
            field_map,
            field_screen,
            &tables,
            shown_colours,
        );
    }

    fn map_draw_waiting(
        &mut self,
        field_map: &FieldMap,
        field_screen: &crate::field::FieldScreen,
    ) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        crate::field::map_tiles_draw::map_draw_waiting(
            self.field_video,
            self.resources,
            field_map,
            field_screen,
            &tables,
        );
    }

    fn map_draw_tiles(
        &mut self,
        field_map: &FieldMap,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    ) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        crate::field::map_tiles_draw::map_draw_tiles(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            layer,
            column,
            row,
            columns,
            rows,
        );
    }

    fn map_tiles_wait(
        &mut self,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    ) {
        crate::field::map_tiles_draw::map_tiles_wait(
            &mut self.field_video.waiting,
            layer,
            column,
            row,
            columns,
            rows,
        );
    }

    fn map_sides_follow(&mut self, field_map: &FieldMap, copy: &MapCopy) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        crate::field::map_sides::map_sides_follow(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            copy,
        );
    }
}

impl PlaceSetupHost<'_> {
    fn show(&mut self, state: &FieldState, field_map: &FieldMap) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        crate::field::field_video::field_screen_show(
            self.field_video,
            self.resources,
            self.picture,
            self.view,
            field_map,
            &state.field_screen,
            &tables,
            self.shown_colours,
        );
        field_lines_show(
            false,
            &state.dialogue,
            &state.field_screen,
            &state.field_effect,
            field_map,
            self.field_video,
            self.picture,
            self.view,
        );
        field_effect_show(
            state,
            self.field_video,
            self.picture,
            self.view,
            self.wipe,
        );
        field_sprites_show(
            self.field_video,
            &state.field_screen,
            self.picture,
            &state.object_palettes,
        );
        field_cut_show(self.field_video, self.picture, self.view);
    }
}

impl FieldPlaceSetupHost for PlaceSetupHost<'_> {
    fn field_find_record(&mut self, _state: &mut FieldState, game: &Game) {
        self.update_record(game);
    }

    fn field_start_music(&mut self, state: &FieldState, game: &mut Game) {
        let place = *self.place;
        crate::field::field_sound::field_start_music(state, game, &place, self);
    }

    fn field_load_tile_graphics(&mut self, _state: &mut FieldState, _game: &Game) {
        let place = *self.place;
        crate::field::tile_graphics_load::field_load_tile_graphics(
            self.field_video,
            self.resources,
            &self.tables.places,
            &place,
        );
    }

    fn map_load_layer3_tiles(
        &mut self,
        _state: &mut FieldState,
        field_map: &mut FieldMap,
        _game: &Game,
    ) {
        let place = *self.place;
        crate::field::tile_graphics_load::map_load_layer3_tiles(
            self.field_video,
            self.resources,
            field_map,
            &self.tables.places,
            &place,
        );
    }

    fn map_load_colours(&mut self, _state: &mut FieldState, _game: &Game) {
        let place = *self.place;
        let colours = colours_of(self.tables);
        crate::field::sprite_palettes::map_load_colours(
            self.screen_colours,
            &place,
            &colours,
        );
    }

    fn map_clear_layer_state(&mut self, state: &mut FieldState, field_map: &mut FieldMap) {
        crate::field::map_layer_setup::map_clear_layer_state(
            field_map,
            &mut state.field_screen,
            self.walk_step,
        );
    }

    fn map_layers_load(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    ) {
        let place = *self.place;
        crate::field::map_layers_load::map_layers_load(
            field_map,
            &mut state.field_screen,
            game,
            &place,
            &self.tables.places,
        );
    }

    fn event_load_script(&mut self, state: &mut FieldState, game: &Game) {
        let place = *self.place;
        crate::field::event_start::event_load_script(
            state,
            game,
            &place,
            &self.tables.scripts,
        );
    }

    fn field_load_tile_animations(&mut self, _state: &mut FieldState, _game: &Game) {
        let place = *self.place;
        crate::field::tile_animation::field_load_tile_animations(
            self.tile_animation,
            &place,
            &self.tables.moving,
        );
    }

    fn field_load_palette_animations(&mut self, state: &mut FieldState, _game: &Game) {
        let place = *self.place;
        let colours = colours_of(self.tables);
        crate::field::palette_animation::field_load_palette_animations(
            state,
            &place,
            &colours,
        );
    }

    fn map_treasures_plane(
        &mut self,
        _state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    ) {
        let chests: Vec<PlaceChest> = self
            .tables
            .places
            .chests_of(*self.place_index)
            .unwrap_or_default();
        crate::field::map_layers_load::map_treasures_plane(field_map, game, &chests);
    }

    fn map_place_picture(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    ) {
        crate::field::map_layer_setup::map_place_picture(
            field_map,
            &mut state.field_screen,
            game,
        );
    }

    fn map_draw_all(&mut self, _state: &mut FieldState, field_map: &FieldMap) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        crate::field::map_tiles_draw::map_draw_all(
            self.field_video,
            self.resources,
            field_map,
            &tables,
        );
    }

    fn field_reopen_doors(&mut self, state: &mut FieldState, field_map: &mut FieldMap) {
        crate::field::place_requests::field_reopen_doors(state, field_map, self);
    }

    fn object_palettes_free(&mut self, state: &mut FieldState) {
        crate::field::sprite_palettes::object_palettes_free(state);
    }

    fn object_lists_clear(&mut self, state: &mut FieldState) {
        crate::field::object_rows::object_lists_clear(state);
    }

    fn object_states_clear(&mut self, state: &mut FieldState) {
        crate::field::object_shown::object_states_clear(state);
    }

    fn objects_show_at_start(
        &mut self,
        state: &mut FieldState,
        _game: &Game,
        field_map: &FieldMap,
    ) {
        let place = *self.place;
        let tables = map_tables_of(self.tables, &place, *self.place_index);
        let colours = colours_of(self.tables);
        let object_tables = ObjectShowTables {
            map: &tables,
            figures: &self.tables.figures,
            colours: &colours,
        };
        let screen = state.field_screen;
        crate::field::object_shown::objects_show_at_start(
            state,
            field_map,
            screen,
            self.field_video,
            self.resources,
            &object_tables,
            self.picture,
            self.view,
            self.screen_colours,
            self.shown_colours,
        );
    }

    fn window_load_frame_tiles(&mut self, _state: &mut FieldState, game: &Game) {
        crate::field::tile_graphics_load::window_load_frame_tiles(
            self.field_video,
            self.resources,
            game,
            &self.tables.screen,
        );
    }

    fn map_load_window_colours(&mut self, state: &mut FieldState, game: &Game) {
        let colours = colours_of(self.tables);
        crate::field::sprite_palettes::map_load_window_colours(
            state,
            self.screen_colours,
            self.shown_colours,
            game.settings.window_design,
            &colours,
        );
    }

    fn field_make_window_frame(&mut self, _state: &mut FieldState) {
        crate::field::window_tile_map::field_make_window_frame(
            self.field_video,
            self.resources,
        );
    }

    fn window_clear_letters(&mut self, _state: &mut FieldState) {
        crate::field::tile_graphics_load::window_clear_letters(
            self.field_video,
            self.resources,
        );
    }

    fn field_make_letter_map(&mut self, _state: &mut FieldState) {
        crate::field::window_tile_map::field_make_letter_map(
            self.field_video,
            self.resources,
        );
    }

    fn field_load_small_sprites(&mut self, _state: &mut FieldState) {
        crate::field::tile_graphics_load::field_load_small_sprites(
            self.field_video,
            self.resources,
            &self.tables.screen,
        );
    }

    fn window_load_pointer_tiles(&mut self, _state: &mut FieldState) {
        crate::field::tile_graphics_load::window_load_pointer_tiles(
            self.field_video,
            self.resources,
            &self.tables.screen,
        );
    }

    fn field_take_screen(&mut self, state: &mut FieldState, field_map: &FieldMap) {
        let mut intr = std::mem::take(&mut *self.field_interrupts);
        crate::field::field_interrupts::field_take_screen(&mut intr, state, field_map, self);
        *self.field_interrupts = intr;
    }

    fn map_walk_and_scroll(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) {
        let slopes = &self.tables.game_tables.ground_slopes;
        let exits = self
            .tables
            .places
            .exits_of(*self.place_index)
            .unwrap_or_default();
        let held = self.pads.pad_held(0);
        let frame = game.time.frames;
        let mut walk = *self.walk_step;
        // The map host only reads the shared video/picture state; walking
        // state is copied out so the host can be borrowed mutably.
        crate::field::map_scroll_frame::map_walk_and_scroll(
            state,
            field_map,
            slopes,
            &exits,
            &mut walk,
            held,
            frame,
            self,
        );
        *self.walk_step = walk;
    }

    fn field_run_objects(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) {
        let place = *self.place;
        let place_index = *self.place_index;
        if state.field_leaves.way == WAY_NONE {
            let host = FieldHost {
                tables: self.tables,
                resources: &mut *self.resources,
                picture: &mut *self.picture,
                view: self.view,
                field_video: &mut *self.field_video,
                place,
                place_index,
                menu: &mut *self.menu,
            };
            let mut runner = FieldEventRunner {
                tables: self.tables,
                host,
                field_movies: &mut *self.field_movies,
                game: &mut *game,
                field_map: &mut *field_map,
                battle_request: &mut *battle_request,
                scene_request: &mut *self.scene_request,
                scene_result: &mut *self.scene_result,
                wipe: &mut *self.wipe,
                walk_step: &mut *self.walk_step,
                moving_tiles: &mut self.tile_animation.moving_tiles,
                screen_colours: &mut *self.screen_colours,
                shown_colours: &mut *self.shown_colours,
                song_volume: &mut *self.song_volume,
                language: self.language,
                first_names: self.first_names,
                menu_text: &mut *self.menu_text,
                pads: self.pads,
                buttons: &self.pads.buttons,
            };
            crate::field::event_run::event_queue_objects(state);
            crate::field::event_run::event_run_queue(state, &mut runner);
        }
        let place = *self.place;
        let maps = map_tables_of(self.tables, &place, *self.place_index);
        let colours = colours_of(self.tables);
        let object_tables = ObjectShowTables {
            map: &maps,
            figures: &self.tables.figures,
            colours: &colours,
        };
        field_run_objects_after_events(
            state,
            &*field_map,
            self.field_video,
            &object_tables,
            self.resources,
            &maps,
            self.screen_colours,
            self.shown_colours,
            &colours,
            &self.tables.figures,
        );
    }

    fn field_move_colours(&mut self, state: &mut FieldState) {
        let colours = colours_of(self.tables);
        crate::field::palette_animation::field_move_colours(
            state,
            self.screen_colours,
            self.shown_colours,
            &colours,
        );
    }

    fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow {
        crate::field::main_loop::field_frame_ends(state)
    }

    fn set_play_time_stopped(&mut self, stopped: bool) {
        *self.play_time_stopped = stopped;
    }
}

struct StateParts<'a> {
    game: &'a mut Game,
    battle_request: &'a mut BattleRequest,
    scene_request: &'a mut SceneRequest,
    scene_result: &'a mut SceneResult,
    screen_colours: &'a mut [u16; 256],
    shown_colours: &'a mut [u16; 256],
    play_time_stopped: &'a mut bool,
    language: &'a LanguageState,
    picture: &'a mut Picture,
    resources: &'a mut VideoResources,
    wipe: &'a mut WipeState,
    pads: &'a PadsState,
    menu_pad: &'a mut MenuPadState,
    system: &'a mut SystemState,
    view: &'a View,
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
            play_time_stopped,
            language,
            picture,
            resources,
            wipe,
            menu_pad,
            ..
        } = game;
        let RunState {
            pads,
            system,
            view,
            ..
        } = run;
        Self {
            game,
            battle_request,
            scene_request,
            scene_result,
            screen_colours,
            shown_colours,
            play_time_stopped,
            language,
            picture,
            resources,
            wipe,
            pads,
            menu_pad,
            system,
            view,
        }
    }
}

struct PlaceBorrow<'a> {
    host: PlaceSetupHost<'a>,
    state: &'a mut FieldState,
    game: &'a mut Game,
    field_map: &'a mut FieldMap,
    battle_request: &'a mut BattleRequest,
}

fn borrow_place(runtime: &mut GameRuntime) -> PlaceBorrow<'_> {
    let GameRuntime {
        state,
        tables,
        field_state,
        field_map,
        field_place,
        field_place_index,
        first_names,
        field_video,
        field_interrupts,
        field_movies,
        menu,
        menu_text,
        tile_animation,
        walk_step,
        song_volume,
        ..
    } = runtime;
    let parts = StateParts::from_state(state);
    let host = PlaceSetupHost {
        tables,
        resources: parts.resources,
        picture: parts.picture,
        view: parts.view,
        field_video,
        field_interrupts,
        walk_step,
        tile_animation,
        field_movies,
        menu,
        menu_text,
        scene_request: parts.scene_request,
        scene_result: parts.scene_result,
        wipe: parts.wipe,
        screen_colours: parts.screen_colours,
        shown_colours: parts.shown_colours,
        song_volume,
        language: parts.language,
        first_names,
        pads: parts.pads,
        menu_pad: parts.menu_pad,
        system: parts.system,
        play_time_stopped: parts.play_time_stopped,
        place: field_place,
        place_index: field_place_index,
    };
    PlaceBorrow {
        host,
        state: field_state,
        game: parts.game,
        field_map,
        battle_request: parts.battle_request,
    }
}

impl GameRuntime {
    /// `FieldLoadPlace`: loads the place `game.arrival` names.
    pub fn load_field_place(&mut self) {
        let PlaceBorrow {
            mut host,
            state,
            game,
            field_map,
            battle_request: _,
        } = borrow_place(self);
        crate::field::place_setup::field_load_place(state, game, field_map, &mut host);
    }

    /// `FieldShowPlace`: fades a newly entered place in while its objects
    /// already run.
    pub fn show_field_place(&mut self, chain: &mut crate::system::flow::FlowChain) -> Flow {
        let PlaceBorrow {
            mut host,
            state,
            game,
            field_map,
            battle_request,
        } = borrow_place(self);
        crate::field::place_setup::field_show_place(
            chain,
            state,
            game,
            field_map,
            battle_request,
            &mut host,
        )
    }

    /// `FieldFrameWork`: one frame of pad reading, playing clock, moving
    /// tiles and the field picture.
    pub fn field_frame_work(&mut self, buttons: &mut PadButtons) {
        let stopped = self.state.game.play_time_stopped;
        let PlaceBorrow {
            mut host,
            state,
            game,
            field_map,
            battle_request: _,
        } = borrow_place(self);
        let mut intr = std::mem::take(&mut *host.field_interrupts);
        crate::field::field_interrupts::field_frame_work(
            &mut intr,
            state,
            game,
            stopped,
            buttons,
            field_map,
            &mut host,
        );
        *host.field_interrupts = intr;
    }

    /// `FieldLanguageChanged`: reloads the language's field graphics and
    /// scripts and restarts an open dialogue window.
    pub fn field_language_changed(&mut self) {
        let PlaceBorrow {
            mut host,
            state,
            game,
            field_map: _,
            battle_request: _,
        } = borrow_place(self);
        crate::field::field_interrupts::field_language_changed(state, game, &mut host);
    }

    /// `FieldShowAgain`: shows the map again after a menu.
    pub fn show_field_again(&mut self, chain: &mut crate::system::flow::FlowChain) -> Flow {
        let PlaceBorrow {
            mut host,
            state,
            game,
            field_map,
            battle_request,
        } = borrow_place(self);
        crate::field::place_setup::field_show_again(
            chain,
            state,
            game,
            field_map,
            battle_request,
            &mut host,
        )
    }
}

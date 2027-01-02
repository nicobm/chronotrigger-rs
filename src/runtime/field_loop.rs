//! The field main loop and its host callbacks over the runtime state.

use crate::data::tables::field::PlaceRecord;
use crate::field::battle_return::{self, BattleReturnHost};
use crate::field::dialogue_window::DialogueWindowTables;
use crate::field::event_belongings::event_mark_save_memory;
use crate::field::event_movies::{event_movies_forget, FieldMoviesState};
use crate::field::event_run::event_talk_to_object;
use crate::field::event_special_scenes::{event_leave_for_scene, FieldLeaveSceneHost, FieldSaveMarkHost};
use crate::field::field_interrupts::{self, FieldInterruptsState};
use crate::field::field_sound::FieldMusicHost;
use crate::field::field_video::FieldVideo;
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::menu_trip::{self, FieldMenuTripHost};
use crate::field::object_poses::{object_pose_make, object_pose_restore};
use crate::field::place_requests::{self, FieldRequestsHost};
use crate::field::place_setup::{self, FieldPlaceSetupHost};
use crate::field::main_loop::FieldMainLoopHost;
use crate::runtime::field_place::PlaceSetupHost;
use crate::runtime::field_run::FieldEventRunner;
use crate::field::screen_shapes::{self, FieldEffectHost};
use crate::field::talk_and_chests::{self, FieldTalkHost};
use crate::field::tile_animation::TileAnimationState;
use crate::field::tunnel_picture::TunnelPicture;
use crate::field::tunnel_scene::{self, TunnelSceneHost, TunnelSceneState};
use crate::field::{
    FieldColoursTables, FieldMap, FieldScreen, FieldState, MapCopy, MapHost, TunnelKind, WalkStep,
};
use crate::input::pads::{MenuPadState, PadButtons, PadsState};
use crate::input::typing::TypingState;
use crate::menu::field_jobs::FieldJobsHost;
use crate::menu::task_loop::MenuTasksState;
use crate::menu::text_codes::MenuTextState;
use crate::menu::MenuState;
use crate::runtime::menu::MenuCallbacks;
use crate::runtime::scene::{run_scene_borrow, SceneBorrow};
use crate::runtime::RuntimeTables;
use crate::runtime::battle::{BattleGfxState, BattleRuntimeHost};
use crate::battle::state::BattleState;
use crate::btlgfx::battle_open_close::{OpenCloseContext, battle_run as battle_open_close_run};
use crate::scene::video::SceneVideo;
use crate::scene::SceneState;
use crate::state::SceneResult;
use crate::system::flow::{Flow, FlowChain};
use crate::system::frame::{FrameWorkId, SystemState};
use crate::system::game::{BattleRequest, Game, PlayTime, SceneRequest};
use crate::system::types::LanguageState;
use crate::system::window_wipe::{window_wipe_step, RandomState, WipeState};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;
use crate::world::main_loop::{world_run, WorldRunHost};
use crate::world::context::WorldCtx;
use crate::world::tables::WorldTables;
use crate::world::text::TextState;
use crate::world::types::WorldState;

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

/// The map-drawing callbacks over the runtime's field borrows.
struct MapOnlyHost<'a> {
    tables: &'a RuntimeTables,
    resources: &'a mut VideoResources,
    picture: &'a mut Picture,
    view: &'a View,
    field_video: &'a mut FieldVideo,
    place: PlaceRecord,
    place_index: usize,
}

impl MapHost for MapOnlyHost<'_> {
    fn field_screen_show(
        &mut self,
        field_map: &FieldMap,
        field_screen: &FieldScreen,
        shown_colours: &[u16; 256],
    ) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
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

    fn map_draw_waiting(&mut self, field_map: &FieldMap, field_screen: &FieldScreen) {
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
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
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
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
        let tables = map_tables_of(self.tables, &self.place, self.place_index);
        crate::field::map_sides::map_sides_follow(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            copy,
        );
    }
}

/// Callback-only state of the field loop. The map and field state are passed
/// explicitly to each callback.
pub struct FieldLoopHost<'a> {
    pub tables: &'a RuntimeTables,
    pub first_names: &'a [[u8; crate::system::game::NAME_LETTERS]; crate::system::game::NAMES],
    pub field_place: &'a mut PlaceRecord,
    pub field_place_index: &'a mut usize,
    pub field_video: &'a mut FieldVideo,
    pub tunnel_picture: &'a mut TunnelPicture,
    pub tunnel_state: &'a mut TunnelSceneState,
    pub field_interrupts: &'a mut FieldInterruptsState,
    pub field_movies: &'a mut FieldMoviesState,
    pub walk_step: &'a mut WalkStep,
    pub tile_animation: &'a mut TileAnimationState,
    pub menu: &'a mut MenuState,
    pub menu_tasks: &'a mut MenuTasksState,
    pub menu_text: &'a mut MenuTextState,
    pub scene: &'a mut SceneState,
    pub scene_video: &'a SceneVideo,
    pub picture: &'a mut Picture,
    pub resources: &'a mut VideoResources,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub scene_request: &'a mut SceneRequest,
    pub scene_result: &'a mut SceneResult,
    pub random: &'a mut RandomState,
    pub wipe: &'a mut WipeState,
    pub play_time_stopped: &'a mut bool,
    pub language: &'a mut LanguageState,
    pub pads: &'a PadsState,
    pub controls: &'a crate::input::Controls,
    pub typing: &'a mut TypingState,
    pub menu_pad: &'a mut MenuPadState,
    pub system: &'a mut SystemState,
    pub view: &'a View,
    pub song_volume: &'a mut u8,
    pub time: PlayTime,
    pub world: &'a mut WorldState,
    pub world_text: &'a mut TextState,
    pub battle: &'a mut BattleState,
    pub battle_gfx: &'a mut BattleGfxState,
}

impl FieldLoopHost<'_> {
    fn place_host(&mut self) -> PlaceSetupHost<'_> {
        let FieldLoopHost {
            tables,
            first_names,
            field_place,
            field_place_index,
            field_video,
            field_interrupts,
            field_movies,
            walk_step,
            tile_animation,
            menu,
            menu_text,
            picture,
            resources,
            screen_colours,
            shown_colours,
            scene_request,
            scene_result,
            wipe,
            play_time_stopped,
            language,
            pads,
            menu_pad,
            system,
            view,
            song_volume,
            ..
        } = self;
        PlaceSetupHost {
            tables,
            resources,
            picture,
            view,
            field_video,
            field_interrupts,
            walk_step,
            tile_animation,
            field_movies,
            menu,
            menu_text,
            scene_request,
            scene_result,
            wipe,
            screen_colours,
            shown_colours,
            song_volume,
            language,
            first_names,
            pads,
            menu_pad,
            system,
            play_time_stopped,
            place: field_place,
            place_index: field_place_index,
        }
    }

    fn with_runner<R>(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
        f: impl FnOnce(&mut FieldState, &mut FieldEventRunner<'_>) -> R,
    ) -> R {
        let place = *self.field_place;
        let place_index = *self.field_place_index;
        let tables = self.tables;
        let FieldLoopHost {
            field_video,
            field_movies,
            menu,
            menu_text,
            walk_step,
            tile_animation,
            screen_colours,
            shown_colours,
            scene_request,
            scene_result,
            wipe,
            song_volume,
            language,
            first_names,
            pads,
            resources,
            picture,
            view,
            ..
        } = self;
        let host = crate::runtime::field_host::FieldHost {
            tables,
            resources,
            picture,
            view,
            field_video,
            place,
            place_index,
            menu,
        };
        let mut runner = FieldEventRunner {
            tables,
            host,
            field_movies,
            game,
            field_map,
            battle_request,
            scene_request,
            scene_result,
            wipe,
            walk_step,
            moving_tiles: &mut tile_animation.moving_tiles,
            screen_colours,
            shown_colours,
            song_volume,
            language,
            first_names,
            menu_text,
            pads,
            buttons: &pads.buttons,
        };
        f(state, &mut runner)
    }

    fn move_colours(&mut self, state: &mut FieldState) {
        let tables = self.tables;
        let colours = colours_of(tables);
        crate::field::palette_animation::field_move_colours(
            state,
            self.screen_colours,
            self.shown_colours,
            &colours,
        );
    }

    fn map_walk_with(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) {
        let tables = self.tables;
        let place_index = *self.field_place_index;
        let place = *self.field_place;
        let slopes = &tables.game_tables.ground_slopes;
        let exits = tables.places.exits_of(place_index).unwrap_or_default();
        let held = self.pads.pad_held(0);
        let frame = game.time.frames;
        let mut walk = *self.walk_step;
        let mut map_host = MapOnlyHost {
            tables,
            resources: self.resources,
            picture: self.picture,
            view: self.view,
            field_video: self.field_video,
            place,
            place_index,
        };
        crate::field::map_scroll_frame::map_walk_and_scroll(
            state,
            field_map,
            slopes,
            &exits,
            &mut walk,
            held,
            frame,
            &mut map_host,
        );
        *self.walk_step = walk;
    }

    fn open_menu(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        code: u8,
        argument: u8,
        answer: &mut u8,
    ) -> Flow {
        let _ = state;
        let FieldLoopHost {
            tables,
            first_names,
            menu,
            menu_tasks,
            menu_text,
            picture,
            resources,
            screen_colours,
            language,
            pads,
            controls,
            typing,
            menu_pad,
            system,
            view,
            song_volume,
            ..
        } = self;
        let mut callbacks = MenuCallbacks {
            tables,
            first_names,
            pads,
            controls,
            menu_pad,
            system,
            tasks: menu_tasks,
            screen_colours,
            view: **view,
            song_volume,
            callers_work: None,
        };
        callbacks.open(
            chain,
            menu,
            menu_text,
            typing,
            game,
            language,
            picture,
            resources,
            code,
            argument,
            answer,
        )
    }

    fn run_scene(
        &mut self,
        chain: &mut FlowChain,
        game: &mut Game,
        battle_request: &BattleRequest,
    ) -> Flow {
        let FieldLoopHost {
            tables,
            scene,
            scene_video,
            picture,
            resources,
            screen_colours,
            shown_colours,
            view,
            wipe,
            random,
            scene_request,
            scene_result,
            pads,
            system,
            language,
            time,
            ..
        } = self;
        let without_sound = scene_request.without_sound;
        let time = time.clone();
        let language = **language;
        run_scene_borrow(
            chain,
            SceneBorrow {
                scene,
                scene_video,
                picture,
                resources,
                screen: screen_colours,
                shown: shown_colours,
                view,
                game,
                battle_request,
                tables: &tables.game_tables,
                wipe,
                random,
                scene_request,
                scene_result,
                pads,
                system,
                language: &language,
                time,
                without_sound,
            },
        )
    }
}

impl FieldJobsHost for FieldLoopHost<'_> {
    fn menu_save_check(&mut self, text: &mut MenuTextState, place: u8) -> u8 {
        let mut store = crate::menu::save_files::PlatformSaveStore;
        crate::menu::save_files::menu_save_check(
            &mut self.menu.save_files,
            text,
            &mut store,
            place,
        ) as u8
    }

    fn saved_common_write(&mut self, text: &MenuTextState) {
        let mut store = crate::menu::save_files::PlatformSaveStore;
        crate::menu::save_files::saved_common_write(&mut self.menu.save_files, text, &mut store);
    }

    fn menu_update_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        screen_colours: &mut [u16; 256],
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        crate::menu::menu_open::menu_update_party(
            game,
            text,
            &mut self.menu.tech,
            &gt.technique_groups,
            &gt.weapon_colours,
            screen_colours,
        );
    }
}

impl FieldSaveMarkHost for FieldLoopHost<'_> {
    fn event_mark_save_memory(
        &mut self,
        state: &mut FieldState,
        text: &mut MenuTextState,
        at: u16,
    ) -> crate::field::EventNext {
        event_mark_save_memory(state, text, self, at)
    }
}

struct TunnelHost<'a> {
    system: &'a mut SystemState,
}

impl TunnelSceneHost for TunnelHost<'_> {
    fn system_frame_work_tunnel(&mut self, on: bool) {
        let _ = self
            .system
            .set_frame_work(on.then_some(FrameWorkId::Tunnel));
    }
}

impl FieldLeaveSceneHost for FieldLoopHost<'_> {
    fn darken(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
    ) -> bool {
        self.map_walk_with(state, game, field_map);
        self.move_colours(state);
        true
    }

    fn field_frame_ends(&mut self) -> Flow {
        Flow::Waits
    }

    fn field_tunnel(&mut self, chain: &mut FlowChain, kind: TunnelKind) -> Flow {
        let tables = self.tables;
        let sine = &tables.game_tables.sine_table;
        let mut host = TunnelHost {
            system: self.system,
        };
        tunnel_scene::field_tunnel(
            chain,
            self.tunnel_state,
            kind,
            self.tunnel_picture,
            self.resources,
            self.picture,
            sine,
            &mut host,
        )
    }

    fn scene_run(
        &mut self,
        chain: &mut FlowChain,
        game: &mut Game,
        _scene_request: &mut SceneRequest,
        battle_request: &BattleRequest,
    ) -> Flow {
        self.run_scene(chain, game, battle_request)
    }
}

impl FieldMenuTripHost for FieldLoopHost<'_> {
    fn field_find_record(&mut self, game: &Game) {
        let index = usize::from(game.arrival.place % crate::data::tables::field::PLACES as u16);
        let record = place_setup::field_find_record(&self.tables.places.place_records, game)
            .copied()
            .unwrap_or_default();
        *self.field_place = record;
        *self.field_place_index = index;
    }

    fn field_load_tile_graphics(&mut self, _state: &mut FieldState) {
        let place = *self.field_place;
        crate::field::tile_graphics_load::field_load_tile_graphics(
            self.field_video,
            self.resources,
            &self.tables.places,
            &place,
        );
    }

    fn map_load_layer3_tiles(&mut self, _state: &mut FieldState, field_map: &mut FieldMap) {
        let place = *self.field_place;
        let tables = self.tables;
        crate::field::tile_graphics_load::map_load_layer3_tiles(
            self.field_video,
            self.resources,
            field_map,
            &tables.places,
            &place,
        );
    }

    fn map_load_colours(&mut self, _state: &mut FieldState) {
        let place = *self.field_place;
        let tables = self.tables;
        let colours = colours_of(tables);
        crate::field::sprite_palettes::map_load_colours(self.screen_colours, &place, &colours);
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
        game: &Game,
        field_map: &mut FieldMap,
    ) {
        let place = *self.field_place;
        let tables = self.tables;
        crate::field::map_layers_load::map_layers_load(
            field_map,
            &mut state.field_screen,
            game,
            &place,
            &tables.places,
        );
    }

    fn event_load_script(&mut self, state: &mut FieldState, game: &Game) {
        let place = *self.field_place;
        crate::field::event_start::event_load_script(
            state,
            game,
            &place,
            &self.tables.scripts,
        );
    }

    fn event_run_place_script(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
    ) {
        self.with_runner(
            state,
            game,
            &mut FieldMap::default(),
            battle_request,
            |state, runner| {
                crate::field::event_run::event_run_place_script(state, runner);
            },
        );
    }

    fn object_pose_make(&mut self, state: &mut FieldState, object: u8) {
        let tables = self.tables;
        object_pose_make(
            state,
            self.resources,
            self.field_video.sprite_tiles,
            &tables.figures,
            usize::from(object),
        );
    }

    fn event_restart_object(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        object: u8,
        battle_request: &mut BattleRequest,
    ) {
        self.with_runner(
            state,
            game,
            &mut FieldMap::default(),
            battle_request,
            |state, runner| {
                crate::field::event_run::event_restart_object(state, object, runner);
            },
        );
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
        self.open_menu(chain, state, game, code, argument, answer)
    }

    fn field_show_again(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow {
        let mut host = self.place_host();
        place_setup::field_show_again(
            chain,
            state,
            game,
            field_map,
            battle_request,
            &mut host,
        )
    }

    fn field_frame_ends(&mut self) -> Flow {
        Flow::Waits
    }
}

impl MapHost for FieldLoopHost<'_> {
    fn field_screen_show(
        &mut self,
        field_map: &FieldMap,
        field_screen: &FieldScreen,
        shown_colours: &[u16; 256],
    ) {
        let place = *self.field_place;
        let tables = map_tables_of(self.tables, &place, *self.field_place_index);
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

    fn map_draw_waiting(&mut self, field_map: &FieldMap, field_screen: &FieldScreen) {
        let place = *self.field_place;
        let tables = map_tables_of(self.tables, &place, *self.field_place_index);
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
        let place = *self.field_place;
        let tables = map_tables_of(self.tables, &place, *self.field_place_index);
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
        let place = *self.field_place;
        let tables = map_tables_of(self.tables, &place, *self.field_place_index);
        crate::field::map_sides::map_sides_follow(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            copy,
        );
    }
}

impl FieldMusicHost for FieldLoopHost<'_> {
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        crate::sound::sound_request(command, value_1, value_2, value_3);
    }

    fn sound_want_effect_set(&mut self, set: crate::sound::SoundEffectSet) {
        crate::sound::sound_want_effect_set(set);
    }
}

impl FieldRequestsHost for FieldLoopHost<'_> {
    fn field_stand_still_frame(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) -> Flow {
        self.map_walk_with(state, game, field_map);
        self.move_colours(state);
        crate::field::screen_lines::field_waves_step(&mut state.field_screen);
        crate::field::main_loop::field_frame_ends(state)
    }

    fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow {
        crate::field::main_loop::field_frame_ends(state)
    }

    fn field_leave_for_menu(&mut self, state: &mut FieldState, game: &mut Game) {
        menu_trip::field_leave_for_menu(state, game);
    }

    fn field_open_exchange(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow {
        menu_trip::field_open_exchange(chain, state, game, field_map, battle_request, self)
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
        self.open_menu(chain, state, game, code, argument, answer)
    }

    fn field_come_back_from_menu(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) {
        menu_trip::field_come_back_from_menu(state, game, field_map, battle_request, self);
    }

    fn field_show_again(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow {
        let mut host = self.place_host();
        place_setup::field_show_again(
            chain,
            state,
            game,
            field_map,
            battle_request,
            &mut host,
        )
    }

    fn map_align_view_to_tile(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) {
        let tables = self.tables;
        let place = *self.field_place;
        let place_index = *self.field_place_index;
        let mut walk = *self.walk_step;
        let frame = game.time.frames;
        let mut map_host = MapOnlyHost {
            tables,
            resources: self.resources,
            picture: self.picture,
            view: self.view,
            field_video: self.field_video,
            place,
            place_index,
        };
        crate::field::map_scroll_frame::map_align_view_to_tile(
            state,
            field_map,
            &mut walk,
            frame,
            &mut map_host,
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
        let mut host = self.place_host();
        <PlaceSetupHost as FieldPlaceSetupHost>::field_run_objects(
            &mut host,
            state,
            game,
            field_map,
            battle_request,
        );
    }

    fn field_prepare_battle(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &FieldMap,
    ) -> bool {
        let tables = self.tables;
        let colours = colours_of(tables);
        crate::field::battle_handover::field_prepare_battle(
            state,
            game,
            battle_request,
            field_map,
            self.screen_colours,
            self.shown_colours,
            &colours,
        )
    }

    fn battle_run(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow {
        let FieldLoopHost {
            tables,
            field_place,
            field_place_index,
            field_video,
            tile_animation,
            picture,
            resources,
            screen_colours,
            shown_colours,
            play_time_stopped,
            language,
            pads,
            system,
            view,
            random,
            battle,
            battle_gfx,
            ..
        } = self;
        let field = crate::runtime::battle::field_scroll_of(
            field_map,
            &state.field_screen,
            field_video,
        );
        let scene_colour_sets = &tables.game_tables.scene_colour_sets;
        let art = battle_gfx.art;
        let buttons = pads.buttons;
        let mut flow = std::mem::take(&mut battle_gfx.flows.open_close);
        let result = {
            let mut host = BattleRuntimeHost {
                tables,
                art,
                picture,
                resources,
                screen_colours,
                shown_colours,
                field_state: state,
                field_map,
                field_video,
                field_place: **field_place,
                field_place_index: **field_place_index,
                view,
                play_time_stopped,
                buttons,
                system,
                language,
                random,
                tile_animation,
                menu_steps: 0,
            };
            let mut context = OpenCloseContext {
                gfx: battle_gfx,
                battle,
                game,
                request: battle_request,
                field: &field,
                scene_colour_sets,
                host: &mut host,
            };
            battle_open_close_run(&mut context, &mut flow)
        };
        battle_gfx.flows.open_close = flow;
        result
    }

    fn field_return_from_battle(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow {
        let buttons = self.pads.buttons;
        let mut flow = std::mem::take(&mut self.battle_gfx.flows.field_return);
        let result = battle_return::field_return_from_battle(
            &mut flow,
            state,
            game,
            battle_request,
            field_map,
            &buttons,
            self,
        );
        self.battle_gfx.flows.field_return = flow;
        result
    }
}

impl BattleReturnHost for FieldLoopHost<'_> {
    fn object_pose_restore(&mut self, state: &mut FieldState, object_index: usize) {
        let tables = self.tables;
        object_pose_restore(
            state,
            self.resources,
            self.field_video.sprite_tiles,
            &tables.figures,
            object_index,
        );
    }

    fn sprite_list_build(&mut self, state: &mut FieldState, field_map: &FieldMap) {
        let place = *self.field_place;
        let tables = map_tables_of(self.tables, &place, *self.field_place_index);
        let screen = state.field_screen;
        crate::field::sprite_list::sprite_list_build(
            state,
            self.field_video,
            field_map,
            &screen,
            &tables,
        );
    }

    fn field_take_screen(&mut self, state: &mut FieldState, field_map: &FieldMap) {
        let mut intr = std::mem::take(self.field_interrupts);
        let mut host = self.place_host();
        field_interrupts::field_take_screen(&mut intr, state, field_map, &mut host);
        *self.field_interrupts = intr;
    }

    fn map_layers_load(
        &mut self,
        state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    ) {
        let place = *self.field_place;
        let tables = self.tables;
        crate::field::map_layers_load::map_layers_load(
            field_map,
            &mut state.field_screen,
            game,
            &place,
            &tables.places,
        );
    }

    fn field_make_window_frame(&mut self, _state: &mut FieldState) {
        crate::field::window_tile_map::field_make_window_frame(
            self.field_video,
            self.resources,
        );
    }

    fn window_load_frame_tiles(&mut self, _state: &mut FieldState, game: &Game) {
        let tables = self.tables;
        crate::field::tile_graphics_load::window_load_frame_tiles(
            self.field_video,
            self.resources,
            game,
            &tables.screen,
        );
    }

    fn event_load_script(&mut self, state: &mut FieldState, game: &Game) {
        let place = *self.field_place;
        crate::field::event_start::event_load_script(
            state,
            game,
            &place,
            &self.tables.scripts,
        );
    }

    fn event_run_place_script(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) {
        self.with_runner(
            state,
            game,
            field_map,
            battle_request,
            |state, runner| {
                crate::field::event_run::event_run_place_script(state, runner);
            },
        );
    }

    fn map_treasures_plane(
        &mut self,
        _state: &mut FieldState,
        field_map: &mut FieldMap,
        game: &Game,
    ) {
        let chests = self
            .tables
            .places
            .chests_of(*self.field_place_index)
            .unwrap_or_default();
        crate::field::map_layers_load::map_treasures_plane(field_map, game, &chests);
    }

    fn field_make_letter_map(&mut self, _state: &mut FieldState) {
        crate::field::window_tile_map::field_make_letter_map(
            self.field_video,
            self.resources,
        );
    }

    fn window_load_pointer_tiles(&mut self, _state: &mut FieldState) {
        let tables = self.tables;
        crate::field::tile_graphics_load::window_load_pointer_tiles(
            self.field_video,
            self.resources,
            &tables.screen,
        );
    }

    fn map_walk_and_scroll(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) {
        self.map_walk_with(state, game, field_map);
    }

    fn field_move_colours(&mut self, state: &mut FieldState) {
        self.move_colours(state);
    }

    fn field_stand_still_frame(
        &mut self,
        state: &mut FieldState,
        game: &Game,
        field_map: &mut FieldMap,
    ) -> Flow {
        self.map_walk_with(state, game, field_map);
        self.move_colours(state);
        crate::field::screen_lines::field_waves_step(&mut state.field_screen);
        crate::field::main_loop::field_frame_ends(state)
    }

    fn field_frame_ends(&mut self, state: &mut FieldState) -> Flow {
        crate::field::main_loop::field_frame_ends(state)
    }
}

struct TalkRunner;

impl FieldTalkHost for TalkRunner {
    fn field_dialogue_start(
        &mut self,
        state: &mut FieldState,
        text: u8,
        own_text: bool,
        place: u8,
    ) {
        crate::field::dialogue_window::field_dialogue_start(state, text, own_text, place);
    }

    fn event_talk_to_object(&mut self, state: &mut FieldState, object: u8) {
        event_talk_to_object(state, object);
    }
}

struct EffectHost<'a> {
    tables: &'a RuntimeTables,
    screen_colours: &'a mut [u16; 256],
    shown_colours: &'a mut [u16; 256],
    random: &'a mut RandomState,
    time: PlayTime,
    wipe: &'a mut WipeState,
}

impl FieldEffectHost for EffectHost<'_> {
    fn field_frame_ends(&mut self) -> Flow {
        Flow::Waits
    }

    fn window_wipe_step(&mut self) -> bool {
        window_wipe_step(self.wipe, self.random, &self.time)
    }

    fn field_prepare_battle(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &FieldMap,
    ) -> bool {
        let colours = colours_of(self.tables);
        crate::field::battle_handover::field_prepare_battle(
            state,
            game,
            battle_request,
            field_map,
            self.screen_colours,
            self.shown_colours,
            &colours,
        )
    }
}

/// `FieldStartGame`: clears the game record up to the story, keeping the
/// story and the fields the native engine added after it.
fn reset_game_for_start(game: &mut Game) {
    let story = game.story;
    let names_japanese = game.names_japanese;
    let other_names = game.other_names;
    *game = Game::default();
    game.story = story;
    game.names_japanese = names_japanese;
    game.other_names = other_names;
}

/// `MenuLookForSavedGames`'s reading of the saved games and the last place
/// used, before its game-memory part.
fn check_saved_games(
    state: &mut crate::menu::save_files::MenuSaveFilesState,
    text: &mut MenuTextState,
    store: &mut dyn crate::menu::save_files::SaveFileStore,
) -> bool {
    let mut any = false;
    for place in 0..crate::system::game::SAVED_PLACES {
        any = crate::menu::save_files::menu_save_check(state, text, store, place as u8)
            == crate::menu::save_files::SavedState::Good
            || any;
    }
    text.last_saved_place = text.saved_last_place;
    any
}

impl FieldMainLoopHost for FieldLoopHost<'_> {
    fn field_reset_state(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) {
        place_setup::field_reset_state(
            state,
            game,
            field_map,
            self.field_video,
            self.screen_colours,
            self.walk_step,
            battle_request,
        );
        self.time = game.time.clone();
    }

    fn field_take_screen(&mut self, state: &mut FieldState, field_map: &FieldMap) {
        let mut intr = std::mem::take(self.field_interrupts);
        let mut host = self.place_host();
        field_interrupts::field_take_screen(&mut intr, state, field_map, &mut host);
        *self.field_interrupts = intr;
    }

    fn field_load_place(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
    ) {
        let mut host = self.place_host();
        place_setup::field_load_place(state, game, field_map, &mut host);
    }

    fn event_movies_forget(&mut self) {
        event_movies_forget(self.field_movies);
    }

    fn event_start_place(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) {
        let place = *self.field_place;
        let tables = self.tables;
        let game_snapshot = game.clone();
        self.with_runner(
            state,
            game,
            field_map,
            battle_request,
            |state, runner| {
                crate::field::event_start::event_start_place(
                    state,
                    &game_snapshot,
                    &place,
                    &tables.scripts,
                    runner,
                );
            },
        );
    }

    fn field_show_place(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) -> Flow {
        let mut host = self.place_host();
        place_setup::field_show_place(
            chain,
            state,
            game,
            field_map,
            battle_request,
            &mut host,
        )
    }

    fn field_check_menu_buttons(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
        buttons: &PadButtons,
        touch: crate::world::TouchChoice,
    ) -> Flow {
        self.time = game.time.clone();
        let mut stopped = *self.play_time_stopped;
        let flow = menu_trip::field_check_menu_buttons(
            chain,
            state,
            game,
            field_map,
            battle_request,
            buttons,
            touch,
            &mut stopped,
            self,
        );
        *self.play_time_stopped = stopped;
        flow
    }

    fn field_do_requests(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow {
        self.time = game.time.clone();
        let flow = place_requests::field_do_requests(
            chain,
            state,
            game,
            battle_request,
            field_map,
            self,
        );
        self.time = game.time.clone();
        flow
    }

    fn map_walk_and_scroll(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
    ) {
        self.map_walk_with(state, game, field_map);
    }

    fn field_move_colours(&mut self, state: &mut FieldState) {
        self.move_colours(state);
    }

    fn field_check_talk_button(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &FieldMap,
        pressed: crate::input::pads::Buttons,
    ) {
        let chests = self
            .tables
            .places
            .chests_of(*self.field_place_index)
            .unwrap_or_default();
        let mut host = TalkRunner;
        talk_and_chests::field_check_talk_button(
            state,
            game,
            field_map,
            &chests,
            pressed,
            &mut host,
        );
    }

    fn field_run_text_window(&mut self, state: &mut FieldState, game: &Game) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let text_data = crate::world::tables::TextData::from_game(gt);
        let window_tables = DialogueWindowTables {
            dialogue_texts: &gt.dialogue_texts,
            chest_texts: &gt.chest_texts,
            touch_texts: &gt.touch_texts,
            text_data: &text_data,
            language: *self.language,
            touch_shows: false,
        };
        crate::field::dialogue_window::field_run_text_window(
            state,
            game,
            self.field_video,
            self.resources,
            &window_tables,
            crate::world::TouchChoice::default(),
        );
        self.time = game.time.clone();
    }

    fn field_step_effect(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        battle_request: &mut BattleRequest,
        field_map: &mut FieldMap,
    ) -> Flow {
        let tables = self.tables;
        let time = self.time.clone();
        let FieldLoopHost {
            screen_colours,
            shown_colours,
            random,
            wipe,
            field_video,
            ..
        } = self;
        let mut host = EffectHost {
            tables,
            screen_colours,
            shown_colours,
            random,
            time,
            wipe,
        };
        screen_shapes::field_step_effect(
            chain,
            state,
            game,
            battle_request,
            field_map,
            field_video,
            &mut host,
        )
    }

    fn field_run_letter_lines(&mut self, state: &mut FieldState, field_map: &FieldMap) {
        let tables = self.tables;
        let credits = &tables.screen.credits_texts;
        crate::field::credits_lines::field_run_letter_lines(
            state,
            field_map,
            self.field_video,
            self.resources,
            credits,
        );
    }

    fn field_run_objects(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &mut BattleRequest,
    ) {
        let mut host = self.place_host();
        <PlaceSetupHost as FieldPlaceSetupHost>::field_run_objects(
            &mut host,
            state,
            game,
            field_map,
            battle_request,
        );
    }

    fn event_leave_for_scene(
        &mut self,
        chain: &mut FlowChain,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
        battle_request: &BattleRequest,
        number: u8,
        at_once: bool,
    ) -> Flow {
        // The scene request is part of the host and also passed separately;
        // split it out so the borrow checker sees distinct references.
        let FieldLoopHost {
            tables,
            field_place,
            field_place_index,
            field_video,
            tunnel_picture,
            tunnel_state,
            walk_step,
            menu,
            scene,
            scene_video,
            picture,
            resources,
            screen_colours,
            shown_colours,
            scene_request,
            scene_result,
            random,
            wipe,
            language,
            pads,
            system,
            view,
            ..
        } = self;
        let mut host = LeaveSceneHost {
            tables,
            field_place,
            field_place_index,
            field_video,
            tunnel_picture,
            tunnel_state,
            walk_step,
            menu,
            scene,
            scene_video,
            picture,
            resources,
            screen_colours,
            shown_colours,
            scene_result,
            random,
            wipe,
            language,
            pads,
            system,
            view,
            battle_request,
        };
        event_leave_for_scene(
            chain,
            state,
            game,
            field_map,
            scene_request,
            battle_request,
            &mut host,
            number,
            at_once,
        )
    }

    fn movie_play(&mut self, _chain: &mut FlowChain, _number: u8) -> Flow {
        // The SNES original has no PlayStation FMV placements.
        Flow::Done
    }

    fn system_restart(&mut self) {
        self.system.restart_game();
    }

    fn start_game(&mut self, game: &mut Game) {
        reset_game_for_start(game);
        *self.play_time_stopped = false;
        crate::sound::sound_start();
        let tables = self.tables;
        let gt = &tables.game_tables;
        let start_characters: Vec<crate::system::game::Character> = gt
            .start_characters
            .iter()
            .map(crate::battle::party_records::game_character_of)
            .collect();
        let mut store = crate::menu::save_files::PlatformSaveStore;
        let any = check_saved_games(&mut self.menu.save_files, self.menu_text, &mut store);
        if any {
            crate::menu::memory_setup::menu_clear_event_memory(game);
        } else {
            let mut language = *self.language;
            crate::menu::memory_setup::menu_new_game_memory(
                game,
                &mut language,
                self.first_names,
                &start_characters,
                &gt.menu_first_techniques,
            );
            *self.language = language;
        }
        game.story[crate::system::game::story_byte::GAME] = if any { 2 } else { 0 };
    }

    fn quick_save_return(&mut self, _game: &mut Game) {
        // Quick save is an enhanced extra, not part of the SNES original.
    }

    fn world_run(&mut self, chain: &mut FlowChain, game: &mut Game) -> Flow {
        let FieldLoopHost {
            tables,
            first_names,
            picture,
            resources,
            world,
            world_text,
            random,
            wipe,
            system,
            view,
            language,
            pads,
            controls,
            typing,
            menu,
            menu_tasks,
            menu_text,
            menu_pad,
            screen_colours,
            song_volume,
            ..
        } = self;
        let world_tables = WorldTables::from_game(&tables.game_tables);
        let buttons = pads.buttons;
        let mut ctx = WorldCtx::new(
            game,
            picture,
            resources,
            world,
            world_text,
            random,
            wipe,
            system,
            view,
            **language,
            buttons,
            &world_tables,
        );
        let mut host = WorldMenuHost {
            tables,
            first_names,
            menu,
            menu_tasks,
            menu_text,
            menu_pad,
            screen_colours,
            pads,
            controls,
            typing,
            language,
            song_volume,
        };
        world_run(chain, &mut ctx, &mut host)
    }
}

/// The scene-leave host is a disjoint view of the field loop fields so the
/// scene request can be passed separately to `event_leave_for_scene`.
struct LeaveSceneHost<'a> {
    tables: &'a RuntimeTables,
    field_place: &'a mut PlaceRecord,
    field_place_index: &'a mut usize,
    field_video: &'a mut FieldVideo,
    tunnel_picture: &'a mut TunnelPicture,
    tunnel_state: &'a mut TunnelSceneState,
    walk_step: &'a mut WalkStep,
    menu: &'a mut MenuState,
    scene: &'a mut SceneState,
    scene_video: &'a SceneVideo,
    picture: &'a mut Picture,
    resources: &'a mut VideoResources,
    screen_colours: &'a mut [u16; 256],
    shown_colours: &'a mut [u16; 256],
    scene_result: &'a mut SceneResult,
    random: &'a mut RandomState,
    wipe: &'a mut WipeState,
    language: &'a mut LanguageState,
    pads: &'a PadsState,
    system: &'a mut SystemState,
    view: &'a View,
    battle_request: &'a BattleRequest,
}

impl FieldSaveMarkHost for LeaveSceneHost<'_> {
    fn event_mark_save_memory(
        &mut self,
        state: &mut FieldState,
        text: &mut MenuTextState,
        at: u16,
    ) -> crate::field::EventNext {
        let mut adapter = LeaveJobs {
            tables: self.tables,
            menu: self.menu,
        };
        event_mark_save_memory(state, text, &mut adapter, at)
    }
}

struct LeaveJobs<'a> {
    tables: &'a RuntimeTables,
    menu: &'a mut MenuState,
}

impl FieldJobsHost for LeaveJobs<'_> {
    fn menu_save_check(&mut self, text: &mut MenuTextState, place: u8) -> u8 {
        let mut store = crate::menu::save_files::PlatformSaveStore;
        crate::menu::save_files::menu_save_check(
            &mut self.menu.save_files,
            text,
            &mut store,
            place,
        ) as u8
    }

    fn saved_common_write(&mut self, text: &MenuTextState) {
        let mut store = crate::menu::save_files::PlatformSaveStore;
        crate::menu::save_files::saved_common_write(&mut self.menu.save_files, text, &mut store);
    }

    fn menu_update_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        screen_colours: &mut [u16; 256],
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        crate::menu::menu_open::menu_update_party(
            game,
            text,
            &mut self.menu.tech,
            &gt.technique_groups,
            &gt.weapon_colours,
            screen_colours,
        );
    }
}

struct LeaveTunnelHost<'a> {
    system: &'a mut SystemState,
}

impl TunnelSceneHost for LeaveTunnelHost<'_> {
    fn system_frame_work_tunnel(&mut self, on: bool) {
        let _ = self
            .system
            .set_frame_work(on.then_some(FrameWorkId::Tunnel));
    }
}

impl FieldLeaveSceneHost for LeaveSceneHost<'_> {
    fn darken(
        &mut self,
        state: &mut FieldState,
        game: &mut Game,
        field_map: &mut FieldMap,
    ) -> bool {
        let tables = self.tables;
        let place = *self.field_place;
        let place_index = *self.field_place_index;
        let exits = tables.places.exits_of(place_index).unwrap_or_default();
        let slopes = &tables.game_tables.ground_slopes;
        let held = self.pads.pad_held(0);
        let frame = game.time.frames;
        let mut walk = *self.walk_step;
        let mut map_host = MapOnlyHost {
            tables,
            resources: self.resources,
            picture: self.picture,
            view: self.view,
            field_video: self.field_video,
            place,
            place_index,
        };
        crate::field::map_scroll_frame::map_walk_and_scroll(
            state,
            field_map,
            slopes,
            &exits,
            &mut walk,
            held,
            frame,
            &mut map_host,
        );
        *self.walk_step = walk;
        let colours = colours_of(tables);
        crate::field::palette_animation::field_move_colours(
            state,
            self.screen_colours,
            self.shown_colours,
            &colours,
        );
        true
    }

    fn field_frame_ends(&mut self) -> Flow {
        Flow::Waits
    }

    fn field_tunnel(&mut self, chain: &mut FlowChain, kind: TunnelKind) -> Flow {
        let tables = self.tables;
        let sine = &tables.game_tables.sine_table;
        let mut host = LeaveTunnelHost {
            system: self.system,
        };
        tunnel_scene::field_tunnel(
            chain,
            self.tunnel_state,
            kind,
            self.tunnel_picture,
            self.resources,
            self.picture,
            sine,
            &mut host,
        )
    }

    fn scene_run(
        &mut self,
        chain: &mut FlowChain,
        game: &mut Game,
        scene_request: &mut SceneRequest,
        _battle_request: &BattleRequest,
    ) -> Flow {
        let tables = self.tables;
        let language = *self.language;
        let time = game.time.clone();
        let without_sound = scene_request.without_sound;
        run_scene_borrow(
            chain,
            SceneBorrow {
                scene: self.scene,
                scene_video: self.scene_video,
                picture: self.picture,
                resources: self.resources,
                screen: self.screen_colours,
                shown: self.shown_colours,
                view: self.view,
                game,
                battle_request: self.battle_request,
                tables: &tables.game_tables,
                wipe: self.wipe,
                random: self.random,
                scene_request,
                scene_result: self.scene_result,
                pads: self.pads,
                system: self.system,
                language: &language,
                time,
                without_sound,
            },
        )
    }
}

struct WorldMenuHost<'a> {
    tables: &'a RuntimeTables,
    first_names: &'a [[u8; crate::system::game::NAME_LETTERS]; crate::system::game::NAMES],
    menu: &'a mut MenuState,
    menu_tasks: &'a mut MenuTasksState,
    menu_text: &'a mut MenuTextState,
    menu_pad: &'a mut MenuPadState,
    screen_colours: &'a mut [u16; 256],
    pads: &'a PadsState,
    controls: &'a crate::input::Controls,
    typing: &'a mut TypingState,
    language: &'a mut LanguageState,
    song_volume: &'a mut u8,
}

impl WorldRunHost for WorldMenuHost<'_> {
    fn world_menu_open(
        &mut self,
        ctx: &mut WorldCtx<'_, '_>,
        chain: &mut FlowChain,
        menu: u8,
        answer: &mut u8,
    ) -> Flow {
        let WorldMenuHost {
            tables,
            first_names,
            menu: menu_state,
            menu_tasks,
            menu_text,
            menu_pad,
            screen_colours,
            pads,
            controls,
            typing,
            language,
            song_volume,
        } = self;
        let mut callbacks = MenuCallbacks {
            tables,
            first_names,
            pads,
            controls,
            menu_pad,
            system: ctx.system,
            tasks: menu_tasks,
            screen_colours,
            view: *ctx.view,
            song_volume,
            callers_work: None,
        };
        let flow = callbacks.open(
            chain,
            menu_state,
            menu_text,
            typing,
            ctx.game,
            language,
            ctx.picture,
            ctx.resources,
            menu,
            0,
            answer,
        );
        ctx.language = **language;
        flow
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::save_files::{
        MenuSaveFilesState, SaveFileStore, SavedState, saved_common_write,
    };

    #[derive(Default)]
    struct MemoryStore {
        files: std::collections::HashMap<String, Vec<u8>>,
    }

    impl SaveFileStore for MemoryStore {
        fn read(&mut self, name: &str, buffer: &mut [u8]) -> i32 {
            let Some(bytes) = self.files.get(name) else {
                return -1;
            };
            let count = bytes.len().min(buffer.len());
            buffer[..count].copy_from_slice(&bytes[..count]);
            count as i32
        }

        fn write(&mut self, name: &str, data: &[u8]) -> bool {
            self.files.insert(name.to_owned(), data.to_vec());
            true
        }

        fn delete(&mut self, name: &str) {
            self.files.remove(name);
        }
    }

    #[test]
    fn start_game_keeps_story_and_restores_last_saved_place() {
        let mut game = Game::default();
        game.story[3] = 9;
        game.names_japanese = true;
        game.other_names[0][0] = 0x42;
        game.money = 1234;
        reset_game_for_start(&mut game);
        assert_eq!(game.story[3], 9);
        assert!(game.names_japanese);
        assert_eq!(game.other_names[0][0], 0x42);
        assert_eq!(game.money, 0);

        let mut store = MemoryStore::default();
        let mut saved_state = MenuSaveFilesState::default();
        let text = MenuTextState {
            saved_new_game_plus: true,
            saved_rounds: 2,
            saved_last_place: 2,
            ..MenuTextState::default()
        };
        saved_common_write(&mut saved_state, &text, &mut store);

        let mut state = MenuSaveFilesState::default();
        let mut loaded = MenuTextState::default();
        let any = check_saved_games(&mut state, &mut loaded, &mut store);
        assert!(!any);
        assert_eq!(loaded.saved_last_place, 2);
        assert_eq!(loaded.last_saved_place, 2);
        assert!(loaded.saved_new_game_plus);
        assert_eq!(loaded.saved_rounds, 2);
        assert_eq!(state.states, [SavedState::Never; 3]);
    }
}

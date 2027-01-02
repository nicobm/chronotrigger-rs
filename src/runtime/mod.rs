//! Composition of the game's subsystems into one owned runtime.
//!
//! The port keeps each subsystem's state and host boundary separate and
//! testable. This module is the meeting point for the real application: it
//! owns the typed tables the field and menu views borrow, the field/menu/
//! scene/video state that the reference keeps in global variables, and the
//! movie presentation state. The host implementations are added here as the
//! platform loop is wired.

use std::sync::Arc;

use crate::runtime::audio::RuntimeAudio;

pub mod app;
pub mod audio;
pub mod battle;
pub mod field_host;
pub mod field_loop;
pub mod field_run;
pub mod field_place;
#[cfg(test)]
mod live;
pub mod menu;
pub mod scene;
use std::time::Instant;

use crate::battle::state::BattleState;
use crate::runtime::battle::BattleGfxState;
use crate::data::tables::field::{
    FieldFiguresTables, FieldMovingTables, FieldPlacesTables, FieldScreenTables,
    FieldScriptsTables, FieldSidesTables,
};
use crate::data::tables::game::GameTables;
use crate::data::{Data, DataError};
use crate::field::event_movies::FieldMoviesState;
use crate::field::field_interrupts::FieldInterruptsState;
use crate::field::field_video::FieldVideo;
use crate::field::tile_animation::TileAnimationState;
use crate::field::tunnel_picture::TunnelPicture;
use crate::field::tunnel_scene::TunnelSceneState;
use crate::data::tables::field::PlaceRecord;
use crate::field::{EventNext, FieldMap, FieldState, WalkStep};
use crate::menu::text_codes::MenuTextState;
use crate::menu::task_loop::MenuTasksState;
use crate::menu::MenuState;
use crate::movie::draw::MovieDrawer;
use crate::movie::net::MovieNet;
use crate::movie::play::{movie_off, MovieHost};
use crate::movie::quality::{MovieQualityHost, MovieQualityState};
use crate::movie::sound::MovieSound;
use crate::movie::stream::MovieStream;
use crate::movie::{Movie, MovieParts, MovieShown};
use crate::pause::PauseState;
use crate::scene::video::SceneVideo;
use crate::scene::SceneState;
use crate::sound::{SOUND_PAUSE, SOUND_STOP_ALL, sound_request, sound_send_direct};
use crate::state::AppState;
use crate::system::frame::FrameWorkId;
use crate::system::quick_save::QuickSaveState;
use crate::system::types::Language;
use crate::video::picture::VideoResources;

const STORY_TITLE_SCENES: usize = 0x062;

/// The immutable typed tables of one language, including the per-subsystem
/// views that the field/map helpers expect.
pub struct RuntimeTables {
    pub game_tables: Arc<GameTables<'static>>,
    pub figures: FieldFiguresTables<'static>,
    pub places: FieldPlacesTables<'static>,
    pub screen: FieldScreenTables<'static>,
    pub moving: FieldMovingTables<'static>,
    pub scripts: FieldScriptsTables<'static>,
    pub sides: FieldSidesTables<'static>,
}

impl RuntimeTables {
    /// Wraps already loaded tables, cloning the typed views once so every
    /// subsystem can borrow its own view while the shared `GameTables` stays
    /// in `AppState`.
    #[must_use]
    pub fn from_tables(tables: GameTables<'static>) -> Self {
        let game_tables = Arc::new(tables);
        let figures = FieldFiguresTables {
            figure_tiles: game_tables.figure_tiles.clone(),
            figure_poses: game_tables.figure_poses.clone(),
            figure_animations: game_tables.figure_animations.clone(),
            figure_animation_poses: game_tables.figure_animation_poses.clone(),
            figure_animation_times: game_tables.figure_animation_times.clone(),
            figure_colours: game_tables.figure_colours.clone(),
            character_looks: game_tables.character_looks.clone(),
            person_looks: game_tables.person_looks.clone(),
            enemy_looks: game_tables.enemy_looks.clone(),
            enemy_bodies: game_tables.enemy_bodies.clone(),
        };
        let places = FieldPlacesTables {
            place_records: game_tables.place_records.clone(),
            place_layouts: game_tables.place_layouts.clone(),
            layout_tiles: game_tables.layout_tiles.clone(),
            layout_ground: game_tables.layout_ground.clone(),
            ground_kinds: game_tables.ground_kinds.clone(),
            place_tile_sets: game_tables.place_tile_sets.clone(),
            place_over_sets: game_tables.place_over_sets.clone(),
            ground_sheet_sets: game_tables.ground_sheet_sets.clone(),
            ground_sheets: game_tables.ground_sheets.clone(),
            over_sheets: game_tables.over_sheets.clone(),
            place_colours: game_tables.place_colours.clone(),
            place_exits: game_tables.place_exits.clone(),
            place_chests: game_tables.place_chests.clone(),
        };
        let screen = FieldScreenTables {
            window_frame_tiles: game_tables.window_frame_tiles.clone(),
            window_design_colours: game_tables.window_design_colours.clone(),
            window_pointer_tiles: game_tables.window_pointer_tiles.clone(),
            small_sprite_tiles: game_tables.small_sprite_tiles.clone(),
            credits_tiles: game_tables.credits_tiles.clone(),
            credits_texts: game_tables.credits_texts.clone(),
            tunnel_window_sizes: game_tables.tunnel_window_sizes.clone(),
            tunnel_flicker_levels: game_tables.tunnel_flicker_levels.clone(),
            tunnel_ground_reds: game_tables.tunnel_ground_reds.clone(),
            tunnel_ground_blues: game_tables.tunnel_ground_blues.clone(),
            tunnel_star_blues: game_tables.tunnel_star_blues.clone(),
            tunnel_tint_shades: game_tables.tunnel_tint_shades.clone(),
        };
        let moving = FieldMovingTables {
            moving_tile_sheets: game_tables.moving_tile_sheets.clone(),
            place_moving_tiles: game_tables.place_moving_tiles.clone(),
            place_moving_colours: game_tables.place_moving_colours.clone(),
            moving_colour_pictures: game_tables.moving_colour_pictures.clone(),
            moving_colour_lists: game_tables.moving_colour_lists.clone(),
        };
        let scripts = FieldScriptsTables {
            place_scripts: game_tables.place_scripts.clone(),
            own_scripts: game_tables.own_scripts.clone(),
            dialogue_texts: game_tables.dialogue_texts.clone(),
            chest_texts: game_tables.chest_texts.clone(),
        };
        let sides = FieldSidesTables {
            side_set_of_place: game_tables.side_set_of_place.clone(),
            side_sets: game_tables.side_sets.clone(),
            side_looks: game_tables.side_looks.clone(),
            side_art: game_tables.side_art.clone(),
            side_over_art: game_tables.side_over_art.clone(),
            side_tiles: game_tables.side_tiles.clone(),
            place_rooms: game_tables.place_rooms.clone(),
        };
        Self {
            game_tables,
            figures,
            places,
            screen,
            moving,
            scripts,
            sides,
        }
    }

    /// Loads the tables for `language` from the installed `game.dat` data.
    pub fn load(data: &'static Data, language: Language) -> Result<Self, DataError> {
        let tables = GameTables::load(data, language)?;
        Ok(Self::from_tables(tables))
    }
}

/// The game's mutable runtime state and subsystem composition.
pub struct GameRuntime {
    pub state: AppState,
    pub tables: RuntimeTables,
    pub field_state: FieldState,
    pub field_map: FieldMap,
    pub field_place: PlaceRecord,
    pub field_place_index: usize,
    pub first_names: [[u8; crate::system::game::NAME_LETTERS]; crate::system::game::NAMES],
    pub field_video: FieldVideo,
    pub tunnel_picture: TunnelPicture,
    pub tunnel_state: TunnelSceneState,
    pub field_interrupts: FieldInterruptsState,
    pub field_movies: FieldMoviesState,
    pub walk_step: WalkStep,
    pub tile_animation: TileAnimationState,
    pub scene: SceneState,
    pub scene_video: SceneVideo,
    pub menu: MenuState,
    pub menu_tasks: MenuTasksState,
    pub menu_text: MenuTextState,
    pub battle: BattleState,
    pub battle_gfx: BattleGfxState,
    pub pause: PauseState,
    pub movie_shown: MovieShown,
    pub movie_stream: MovieStream,
    pub movie_sound: MovieSound,
    pub movie_drawer: MovieDrawer,
    pub movie_net: MovieNet,
    pub movie_quality: MovieQualityState,
    pub quick_save: QuickSaveState,
    pub audio: RuntimeAudio,
    pub song_volume: u8,
    pub quality_clock: Instant,
}

impl GameRuntime {
    /// Builds the runtime with fresh subsystem state and its video resources.
    /// No game data is read here; callers load `game.dat` and pass its tables.
    #[must_use]
    pub fn new(tables: RuntimeTables) -> Self {
        let mut state = AppState::new();
        state.tables = Some(tables.game_tables.clone());
        let mut first_names = [[0u8; crate::system::game::NAME_LETTERS]; crate::system::game::NAMES];
        for (slot, name) in first_names
            .iter_mut()
            .zip(tables.game_tables.first_names.iter())
        {
            *slot = *name;
        }
        let mut resources = VideoResources::new();
        let field_video = FieldVideo::new(&mut resources);
        let tunnel_picture = TunnelPicture::new(&mut resources);
        let scene_video = SceneVideo::new(&mut resources);
        let menu = MenuState::new(&mut resources);
        let battle_gfx = BattleGfxState::new(&mut resources);
        state.game.resources = resources;
        Self {
            state,
            tables,
            field_state: FieldState::default(),
            field_map: FieldMap::default(),
            field_place: PlaceRecord::default(),
            field_place_index: 0,
            first_names,
            field_video,
            tunnel_picture,
            tunnel_state: TunnelSceneState::default(),
            field_interrupts: FieldInterruptsState::default(),
            field_movies: FieldMoviesState::default(),
            walk_step: WalkStep::default(),
            tile_animation: TileAnimationState::default(),
            scene: SceneState::default(),
            scene_video,
            menu,
            menu_tasks: MenuTasksState::default(),
            menu_text: MenuTextState::default(),
            battle: BattleState::default(),
            battle_gfx,
            pause: PauseState::new(),
            movie_shown: MovieShown::default(),
            movie_stream: MovieStream::new(),
            movie_sound: MovieSound::new(),
            movie_drawer: MovieDrawer::new(),
            movie_net: MovieNet::new(),
            movie_quality: MovieQualityState::default(),
            quick_save: QuickSaveState::default(),
            audio: RuntimeAudio::new(),
            song_volume: 0,
            quality_clock: Instant::now(),
        }
    }

    /// `settings_start`: loads `settings.sav` into the settings and bindings.
    pub fn settings_start(&mut self) {
        let crate::state::RunState {
            settings, controls, ..
        } = &mut self.state.run;
        settings.start(&mut controls.bindings);
    }

    /// `settings_update`: keeps a fullscreen switch made by the system keys.
    pub fn settings_update(&mut self) {
        let crate::state::RunState {
            settings, controls, ..
        } = &mut self.state.run;
        settings.update(&controls.bindings);
    }

    /// `controls_read`: reads typing, keyboard and connected gamepads.
    pub fn controls_read(&mut self, input: &crate::platform::input::Input) {
        let japanese = self.state.game.language.japanese;
        let view = self.state.run.view;
        let env = crate::input::touch::TouchEnv::new(
            crate::platform::display_info(),
            view,
            &self.state.game.picture,
            japanese,
        );
        self.state.run.touch.set_environment(env);
        let crate::state::RunState {
            controls,
            typing,
            touch,
            ..
        } = &mut self.state.run;
        controls.read(input, typing, touch, japanese);
    }

    /// `pads_read`: updates the work buttons and menu pad state.
    pub fn pads_read(&mut self) {
        let crate::state::RunState {
            controls,
            touch,
            typing,
            pads,
            ..
        } = &mut self.state.run;
        pads.read(controls, touch, typing);
    }

    /// `view_follow_window`: updates the visible margins from the window size.
    /// In the SNES-original 4:3 presentation the logical picture stays 256x224
    /// (no widescreen margins) and the platform pillarboxes it.
    pub fn view_follow_window(&mut self) -> bool {
        let mut window = crate::platform::display_info();
        if crate::platform::window::preserve_4_3()
            && window.width > 0
            && window.height > 0
        {
            let wide_for_4_3 = window.height.saturating_mul(4) / 3;
            if window.width > wide_for_4_3 {
                window.width = wide_for_4_3.max(1);
            } else {
                let tall_for_4_3 = window.width.saturating_mul(3) / 4;
                if window.height > tall_for_4_3 {
                    window.height = tall_for_4_3.max(1);
                }
            }
        }
        self.state.run.view.follow_window(window)
    }

    /// `typing_read` is called by `controls_read`; `Input` remains available
    /// for a surface that needs to inspect raw keys.
    pub fn start_audio(&mut self) -> bool {
        self.audio.start()
    }

    /// `sound_tick`: the music-code step, used when no audio thread runs.
    pub fn sound_tick(&mut self) {
        self.audio.tick();
    }

    /// `mix_fine` from `sound.h`: adds the driver into `lr`.
    pub fn sound_mix(&mut self, lr: &mut [f32], _fine_frames: u32) {
        self.audio.mix_fine(lr);
    }

    /// Installs the sound table set loaded from the game data once.
    pub fn install_sound_tables(&mut self, data: &'static crate::data::Data) -> Result<bool, crate::data::DataError> {
        let tables = crate::data::SoundTables::load(data)?;
        Ok(crate::sound::install_tables(tables))
    }

    /// `movie_shows`: whether a movie currently owns the picture.
    #[must_use]
    pub fn movie_shows(&self) -> bool {
        self.movie_shown.shows()
    }

    /// `movie_off` through this runtime's host state.
    pub fn movie_off(&mut self) {
        let mut shown = self.movie_shown;
        movie_off(&mut shown, self);
        self.movie_shown = shown;
    }

    /// Runs one field event command over the runtime's state and shared
    /// callbacks.
    pub fn execute_field_command(&mut self, at: u16) -> EventNext {
        crate::runtime::field_run::execute_command(self, at)
    }
}

impl MovieHost for GameRuntime {
    fn pad_held(&self) -> crate::input::pads::Buttons {
        self.state.run.controls.held()
    }

    fn japanese(&self) -> bool {
        self.state.game.language.japanese
    }

    fn story_title_scenes(&self) -> u8 {
        self.state
            .game
            .game
            .story
            .get(STORY_TITLE_SCENES)
            .copied()
            .unwrap_or(0)
    }

    fn picture_brightness(&self) -> u8 {
        self.state.game.picture.brightness
    }

    fn set_picture_brightness(&mut self, value: u8) {
        self.state.game.picture.brightness = value;
    }

    fn picture_off(&self) -> bool {
        self.state.game.picture.off
    }

    fn sound_stop_all(&mut self) {
        sound_request(SOUND_STOP_ALL, 0, 0, 0);
    }

    fn sound_pause(&mut self, on: bool) {
        sound_send_direct(SOUND_PAUSE, u8::from(on), 0, 0);
    }

    fn movie_is_there(&self, movie: Movie) -> bool {
        MovieStream::is_there(movie)
    }

    fn take_frame_work(&mut self) -> Option<FrameWorkId> {
        self.state.run.system.set_frame_work(None)
    }

    fn restore_frame_work(&mut self, work: Option<FrameWorkId>) {
        let _ = self.state.run.system.set_frame_work(work);
    }
}

impl MovieQualityHost for GameRuntime {
    fn movie_is_there(&self, movie: Movie) -> bool {
        MovieStream::is_there(movie)
    }

    fn stream_to(&mut self, movie: Movie, at: u32) {
        self.movie_stream.to(movie, at, &mut self.movie_sound);
    }

    fn stream_close(&mut self) {
        self.movie_stream.close(&mut self.movie_sound);
    }

    fn stream_frame_size(&mut self, number: u32) -> Option<usize> {
        self.movie_stream.frame(number).map(<[u8]>::len)
    }

    fn window_frame(&mut self, movie: Movie, number: u32) -> Option<MovieParts> {
        if let Some(parts) = self.movie_net.window_frame(movie, number) {
            return Some(parts.clone());
        }
        let data = self.movie_stream.frame(number)?.to_vec();
        if data.len() < 8 {
            return None;
        }
        let mut pixels = vec![0u32; crate::movie::MOVIE_WIDTH * crate::movie::MOVIE_HEIGHT];
        crate::movie::movie_frame_unpack(&data, &mut pixels);
        let mut parts = MovieParts::new();
        crate::movie::movie_smooth(
            &pixels[crate::movie::PICTURE_TOP * crate::movie::MOVIE_WIDTH..],
            crate::movie::movie_frame_coarse(&data),
            &mut parts,
        );
        Some(parts)
    }

    fn net_select(&mut self, width: u32) -> bool {
        self.movie_net.select(width)
    }

    fn net_begin(&mut self, parts: &MovieParts, movie: Movie, number: u32) {
        self.movie_net.begin(parts, movie, number);
    }

    fn net_end(&mut self) -> bool {
        self.movie_net.end().is_some()
    }

    fn is_done(&self) -> bool {
        self.movie_net.is_done()
    }

    fn seconds(&self) -> f64 {
        self.quality_clock.elapsed().as_secs_f64()
    }

    fn save_read(&mut self, name: &str, data: &mut [u8]) -> i32 {
        crate::platform::saves::save_read(name, data)
    }

    fn save_write(&mut self, name: &str, data: &[u8]) -> i32 {
        crate::platform::saves::save_write(name, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MENU_PAGES;

    fn runtime() -> GameRuntime {
        let tables = RuntimeTables::from_tables(GameTables::default());
        GameRuntime::new(tables)
    }

    #[test]
    fn runtime_owns_the_subsystem_state_and_video_ids() {
        let rt = runtime();
        assert!(rt.state.tables.is_some());
        assert!(rt.state.game.resources.tile_map(rt.field_video.maps[0]).is_some());
        assert!(rt.state.game.resources.tile_map(rt.menu.maps[0]).is_some());
        assert!(rt.state.game.resources.tile_map(rt.scene_video.maps[0]).is_some());
        assert!(rt.state.game.resources.tile_set(rt.field_video.ground_tiles).is_some());
        assert_eq!(rt.menu.cells.len(), MENU_PAGES * crate::menu::PAGE_CELLS);
        assert!(!rt.pause.is_open());
        assert!(!rt.movie_shows());
        assert_eq!(rt.tables.game_tables.place_records.len(), 0);
        assert_eq!(rt.tables.sides.side_set_of_place.len(), 0);
    }

    #[test]
    fn runtime_executes_field_commands_with_real_hosts() {
        let mut rt = runtime();
        rt.state.run.controls.bindings = crate::input::controls::Bindings::default();
        rt.field_state.script_data[0] = 0x4F; // EventSetByte
        rt.field_state.script_data[1] = 0x34;
        rt.field_state.script_data[2] = 7;
        let next = rt.execute_field_command(0);
        assert_eq!(next.at, 3);
        assert_eq!(rt.field_state.event_variables[7] as u8, 0x34);

        rt.field_state.script_data[10] = 0x50; // EventSetWord
        rt.field_state.script_data[11] = 0x78;
        rt.field_state.script_data[12] = 0x56;
        rt.field_state.script_data[13] = 8;
        assert_eq!(rt.execute_field_command(10).at, 14);
        assert_eq!(rt.field_state.event_variables[8], 0x5678);

        // A normal field command (face right) reaches the runtime object.
        rt.field_state.current_object = 0;
        rt.field_state.script_data[20] = 0x1D;
        assert_eq!(rt.execute_field_command(20).at, 21);
        assert_eq!(rt.field_state.field_objects[0].facing, 3);

        // EventPlayMusic changes the game song and sends the sound request.
        rt.field_state.script_data[30] = 0xEA;
        rt.field_state.script_data[31] = 5;
        assert_eq!(rt.execute_field_command(30).at, 32);
        assert_eq!(rt.state.game.game.song, 5);
    }

    #[test]
    fn runtime_reads_input_updates_pads_view_and_mixes_audio() {
        let mut rt = runtime();
        let mut input = crate::platform::input::Input::default();
        let key = rt.state.run.controls.bindings.keys[crate::input::controls::Action::Confirm.index()];
        if let Some(word) = input.keys.get_mut(usize::from(key >> 5)) {
            *word |= 1u32 << (key & 31);
        }
        rt.controls_read(&input);
        assert_ne!(
            rt.state.run.controls.held() & (1u16 << crate::input::controls::ACTION_CONFIRM),
            0
        );
        rt.settings_update();
        rt.pads_read();
        assert_ne!(rt.state.run.pads.pad_buttons(0), 0);
        let _ = rt.view_follow_window();
        rt.sound_tick();
        let mut lr = [0.0f32; 64];
        rt.sound_mix(&mut lr, 32);
        assert!(lr.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn runtime_runs_field_frame_work_and_language_reload() {
        let mut rt = runtime();
        rt.load_field_place();
        let mut buttons = crate::input::pads::PadButtons::default();
        rt.field_frame_work(&mut buttons);
        assert_eq!(rt.state.game.game.time.frames, 1);
        assert!(rt.field_interrupts.tiles_rest);
        rt.field_frame_work(&mut buttons);
        assert_eq!(rt.state.game.game.time.frames, 2);
        assert!(!rt.field_interrupts.tiles_rest);
        rt.field_language_changed();
        assert_eq!(rt.field_state.script_place, 0);
    }

    #[test]
    fn runtime_loads_and_shows_a_default_place() {
        let mut rt = runtime();
        rt.load_field_place();
        assert_eq!(rt.field_place_index, 0);
        assert_eq!(rt.field_state.script_place, 0);
        let mut chain = crate::system::flow::FlowChain::new();
        let mut flow = crate::system::flow::Flow::Waits;
        for _ in 0..20 {
            flow = rt.show_field_place(&mut chain);
            if flow == crate::system::flow::Flow::Done {
                break;
            }
        }
        assert_eq!(flow, crate::system::flow::Flow::Done);
        assert_eq!(
            rt.state.run.system.frame_work_now(),
            Some(crate::system::frame::FrameWorkId::Field)
        );
        assert_eq!(rt.field_state.field_screen.brightness, 15);
        // Showing again after a menu runs the still-map path as well.
        let mut chain = crate::system::flow::FlowChain::new();
        let mut flow = crate::system::flow::Flow::Waits;
        for _ in 0..20 {
            flow = rt.show_field_again(&mut chain);
            if flow == crate::system::flow::Flow::Done {
                break;
            }
        }
        assert_eq!(flow, crate::system::flow::Flow::Done);
    }

    #[test]
    fn runtime_starts_a_place_script_through_its_objects() {
        use crate::data::format::BlockSet;
        let mut tables = RuntimeTables::from_tables(GameTables::default());
        let mut script = vec![0u8; 0x120];
        script[0] = 1; // one object
        script[1] = 0x00;
        script[2] = 0x01; // object 0 function 0 -> 0x0100
        script[3] = 0x08;
        script[4] = 0x01; // object 0 function 1 (place script) -> 0x0108
        script[0x101..0x105].copy_from_slice(&[0x4F, 0x01, 3, 0]);
        script[0x109..0x10D].copy_from_slice(&[0x4F, 0x02, 2, 0]);
        tables.scripts.place_scripts =
            BlockSet::from_parts(vec![0, script.len() as u32], Box::leak(script.into_boxed_slice()));
        let mut rt = GameRuntime::new(tables);
        rt.start_field_place();
        assert_eq!(rt.field_state.object_count, 1);
        assert_eq!(rt.field_state.event_variables[3] as u8, 1);
        assert_eq!(rt.field_state.event_variables[2] as u8, 2);
    }

    #[test]
    fn runtime_runs_field_place_and_object_scripts() {
        let mut rt = runtime();
        // Object 0: function 0 at 0x100, function 1 (place script) at 0x110.
        rt.field_state.script_data[0] = 0x00;
        rt.field_state.script_data[1] = 0x01;
        rt.field_state.script_data[2] = 0x10;
        rt.field_state.script_data[3] = 0x01;
        // Function 0: set byte 0x01 into variable 3, then end.
        rt.field_state.script_data[0x100] = 0x4F;
        rt.field_state.script_data[0x101] = 0x01;
        rt.field_state.script_data[0x102] = 3;
        rt.field_state.script_data[0x103] = 0;
        // Main object turn: face right, then end.
        rt.field_state.script_data[0x104] = 0x1D;
        rt.field_state.script_data[0x105] = 0;
        // Function 1: set byte 0x05 into variable 2, then end.
        rt.field_state.script_data[0x110] = 0x4F;
        rt.field_state.script_data[0x111] = 0x05;
        rt.field_state.script_data[0x112] = 2;
        rt.field_state.script_data[0x113] = 0;
        rt.restart_field_object(0);
        assert_eq!(rt.field_state.event_variables[3] as u8, 1);
        rt.run_field_place_script();
        assert_eq!(rt.field_state.event_variables[2] as u8, 5);
        rt.field_state.object_count = 1;
        rt.run_field_object_queue();
        assert_eq!(rt.field_state.field_objects[0].facing, 3);
        assert_eq!(rt.field_state.field_objects[0].script_at, 0x105);
    }

    #[test]
    fn movie_host_and_quality_host_follow_runtime_state() {
        let mut rt = runtime();
        rt.state.game.language.japanese = false;
        rt.state.game.game.story[STORY_TITLE_SCENES] = 7;
        rt.state.game.picture.brightness = 9;
        rt.state.game.picture.off = false;
        assert!(!rt.japanese());
        assert_eq!(rt.story_title_scenes(), 7);
        assert_eq!(rt.picture_brightness(), 9);
        rt.set_picture_brightness(4);
        assert_eq!(rt.picture_brightness(), 4);
        assert!(!rt.picture_off());
        rt.state.game.picture.off = true;
        assert!(rt.picture_off());

        rt.state.run.system.set_frame_work(Some(FrameWorkId::Field));
        assert_eq!(rt.take_frame_work(), Some(FrameWorkId::Field));
        assert_eq!(rt.state.run.system.frame_work_now(), None);
        rt.restore_frame_work(Some(FrameWorkId::World));
        assert_eq!(rt.state.run.system.frame_work_now(), Some(FrameWorkId::World));

        assert!(!MovieQualityHost::movie_is_there(&rt, Movie::Opening));
        rt.movie_off();
        assert!(!rt.movie_shows());
        assert!(rt.net_select(0));
        assert!(!rt.net_select(96));
        assert!(rt.net_select(0));
        assert!(rt.is_done());
        assert!(rt.stream_frame_size(1).is_none());
        assert!(rt.window_frame(Movie::Opening, 1).is_none());
        assert!(rt.seconds() >= 0.0);
        let mut byte = [0u8; 1];
        assert_eq!(rt.save_read("chronotrigger-runtime-missing.sav", &mut byte), -1);

    }
}

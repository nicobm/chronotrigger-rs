//! The concrete game loop for the SNES-original runtime.
//!
//! [`OriginalApp`] implements the platform's [`App`] trait over one
//! [`GameRuntime`]. It initializes the data, settings, language, sound and
//! picture in the reference order, advances the field main flow, runs the
//! frame work owned by the active subsystem, and presents the logical
//! 256x224 (or taller 4:3) picture through the platform framebuffer.

use std::path::Path;

use crate::data::{self, DataError};
use crate::platform::input::Input;
use crate::platform::window::{Framebuffer, ORIGINAL_WINDOW, WindowConfig};
use crate::runtime::field_loop::FieldLoopHost;
use crate::runtime::{GameRuntime, RuntimeTables};
use crate::state::{AppState, GameState, RunState};
use crate::system::flow::{Flow, FlowChain};
use crate::system::frame::FrameWorkId;
use crate::system::language::set_language;
use crate::system::types::Language;
use crate::world::context::WorldCtx;
use crate::world::tables::WorldTables;

/// The owned game runtime plus the platform hooks.
pub struct OriginalApp {
    pub runtime: GameRuntime,
}

impl OriginalApp {
    /// Loads `game.dat` from `assets_dir`, the default asset locations or the
    /// installed `game.dat`, and prepares the SNES-original 4:3 runtime.
    pub fn load(assets_dir: Option<&Path>) -> Result<Self, String> {
        Self::load_with_config(assets_dir, ORIGINAL_WINDOW)
    }

    /// Loads the runtime with an explicit initial window presentation. The
    /// default launch uses the fullscreen enhanced widescreen window;
    /// `--original` uses [`ORIGINAL_WINDOW`].
    pub fn load_with_config(
        assets_dir: Option<&Path>,
        config: WindowConfig,
    ) -> Result<Self, String> {
        let data = match assets_dir {
            Some(dir) => data::load_data_from(dir),
            None => data::load_data_default(),
        }
        .map_err(|error| format!("game.dat: {error}"))?;
        Self::from_data(data, config)
    }

    /// Builds the runtime from already installed game data.
    pub fn from_data(data: &'static data::Data, config: WindowConfig) -> Result<Self, String> {
        crate::platform::window::configure_display(config);

        let mut settings = crate::system::settings::SettingsState::default();
        let mut bindings = crate::input::controls::Bindings::default();
        settings.start(&mut bindings);
        // Both presentations open fullscreen on every launch; a saved
        // windowed preference must not make startup open windowed. The
        // selected launch state wins and the user can still toggle it live.
        settings.force_full_screen(config.full_screen);
        let _ = crate::platform::take_full_screen_request();
        crate::platform::set_full_screen_state(config.full_screen);
        let wanted_language = crate::system::language::language_wanted(&settings);
        let language = if data.has(wanted_language) {
            wanted_language
        } else {
            Language::English
        };
        let tables = RuntimeTables::load(data, language)
            .map_err(|error| format!("game tables: {error}"))?;
        let mut runtime = GameRuntime::new(tables);
        runtime.state.run.settings = settings;
        runtime.state.run.controls.bindings = bindings;
        runtime
            .state
            .run
            .typing
            .set_keyboard_typing(config.keyboard_typing);
        set_language(&mut runtime.state.game.language, language);
        crate::sound::sound_state::sound_state_start();
        if let Err(error) = runtime.install_sound_tables(data) {
            return Err(format!("sound tables: {error}"));
        }
        let _ = runtime.start_audio();
        runtime.state.game.picture.reset();
        runtime.state.run.view.follow_window(crate::platform::display_info());
        Ok(Self { runtime })
    }

    fn run_frame_work(&mut self) {
        let Some(work) = self.runtime.state.run.system.frame_work_now() else {
            return;
        };
        match work {
            FrameWorkId::Field => {
                let mut buttons = self.runtime.state.run.pads.buttons;
                self.runtime.field_frame_work(&mut buttons);
                self.runtime.state.run.pads.buttons = buttons;
            }
            FrameWorkId::Menu => {
                let pads = self.runtime.state.run.pads.clone();
                let stopped = self.runtime.state.game.play_time_stopped;
                let layout = self.runtime.state.game.game.settings.buttons;
                if self.runtime.menu.repeat_afresh {
                    self.runtime.state.game.menu_pad.repeat_afresh = true;
                    self.runtime.menu.repeat_afresh = false;
                }
                let GameState {
                    game,
                    menu_pad,
                    ..
                } = &mut self.runtime.state.game;
                let menu = &mut self.runtime.menu;
                menu_pad.frame_work(
                    &pads,
                    &layout,
                    &mut self.runtime.state.run.pads.buttons,
                    game,
                    stopped,
                    &mut menu.sound.effect_pause,
                );
                menu.pad_now = menu_pad.pad_now;
                menu.pad_new = menu_pad.pad_new;
                menu.button_repeat_wait = menu_pad.button_repeat_wait;
            }
            FrameWorkId::Scene => {
                self.runtime.run_scene_frame_work();
            }
            FrameWorkId::Tunnel => {
                let view = &self.runtime.state.run.view;
                let tables = &self.runtime.tables.game_tables;
                crate::field::tunnel_scene::tunnel_scene_frame_work(
                    &self.runtime.tunnel_state,
                    &self.runtime.tunnel_picture,
                    &mut self.runtime.state.game.picture,
                    view,
                    &self.runtime.tables.screen,
                    &tables.sine_table,
                );
            }
            FrameWorkId::World => {
                let state = &mut self.runtime.state;
                let AppState { game, run, .. } = state;
                let GameState {
                    game: game_data,
                    picture,
                    resources,
                    world,
                    text,
                    random,
                    wipe,
                    menu_pad,
                    language,
                    play_time_stopped,
                    ..
                } = game;
                let RunState {
                    pads,
                    system,
                    view,
                    ..
                } = run;
                let tables = &self.runtime.tables.game_tables;
                let world_tables = WorldTables::from_game(tables);
                let mut buttons = pads.buttons;
                let stopped = *play_time_stopped;
                let layout = game_data.settings.buttons;
                let mut ctx = WorldCtx::new(
                    game_data,
                    picture,
                    resources,
                    world,
                    text,
                    random,
                    wipe,
                    system,
                    view,
                    *language,
                    buttons,
                    &world_tables,
                );
                crate::world::main_loop::world_frame_work(
                    &mut ctx,
                    menu_pad,
                    pads,
                    &layout,
                    &mut buttons,
                    stopped,
                );
                pads.buttons = buttons;
            }
            FrameWorkId::BattleGfx => {
                let GameState { game, menu_pad, .. } = &mut self.runtime.state.game;
                let layout = game.settings.buttons;
                let RunState { pads, .. } = &mut self.runtime.state.run;
                let mut buttons = pads.buttons;
                menu_pad.read_joypad(pads, &layout, &mut buttons);
                pads.buttons = buttons;
                self.runtime.battle_frame_work();
            }
        }
    }

    fn run_flow(&mut self) -> Flow {
        let GameRuntime {
            state,
            tables,
            field_state,
            field_map,
            field_place,
            field_place_index,
            first_names,
            field_video,
            tunnel_picture,
            tunnel_state,
            field_interrupts,
            field_movies,
            walk_step,
            tile_animation,
            scene,
            scene_video,
            menu,
            menu_tasks,
            menu_text,
            song_volume,
            battle,
            battle_gfx,
            ..
        } = &mut self.runtime;
        let AppState { game, run, .. } = state;
        let GameState {
            game: game_data,
            battle_request,
            scene_request,
            scene_result,
            screen_colours,
            shown_colours,
            play_time_stopped,
            language,
            picture,
            resources,
            flow_main,
            random,
            wipe,
            menu_pad,
            world,
            text,
            ..
        } = game;

        let RunState {
            pads,
            controls,
            system,
            view,
            typing,
            ..
        } = run;
        let buttons = pads.buttons;
        let touch = crate::world::TouchChoice::default();
        let time = game_data.time.clone();
        let mut host = FieldLoopHost {
            tables,
            first_names,
            field_place,
            field_place_index,
            field_video,
            tunnel_picture,
            tunnel_state,
            field_interrupts,
            field_movies,
            walk_step,
            tile_animation,
            menu,
            menu_tasks,
            menu_text,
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
            play_time_stopped,
            language,
            pads,
            controls,
            typing,
            menu_pad,
            system,
            view,
            song_volume,
            time,
            world,
            world_text: text,
            battle,
            battle_gfx,
        };
        flow_main.run(|chain| {
            crate::field::main_loop::game_main(
                chain,
                field_state,
                game_data,
                field_map,
                battle_request,
                &buttons,
                touch,
                &mut host,
            )
        })
    }

    /// One 60 Hz update of the original game.
    pub fn update_frame(&mut self, input: &Input) {
        let _ = self.runtime.view_follow_window();
        self.runtime.controls_read(input);
        self.runtime.settings_update();
        self.runtime.pads_read();
        if self.runtime.state.run.system.take_restart() {
            self.runtime.state.run.system.clear_frame_work();
            self.runtime.state.game.flow_main.restart();
            self.runtime.movie_off();
            self.runtime.scene.title_shows = false;
            self.runtime.state.game.picture.reset();
        }
        crate::system::window_wipe::system_random_frame(&mut self.runtime.state.game.random);
        if self.runtime.state.run.system.frame_work_now().is_some() {
            self.run_frame_work();
        }
        let _ = self.run_flow();
        if !self.runtime.audio.started() {
            self.runtime.sound_tick();
        }
    }

    /// Renders the current logical picture into the platform framebuffer.
    pub fn draw_frame(&mut self, framebuffer: &mut Framebuffer) {
        let view = self.runtime.state.run.view;
        crate::video::draw::draw_picture(
            &self.runtime.state.game.picture,
            &self.runtime.state.game.resources,
            &view,
            framebuffer,
        );
    }
}

impl crate::platform::window::App for OriginalApp {
    fn update(&mut self, input: Input) {
        self.update_frame(&input);
    }

    fn draw(&mut self, framebuffer: &mut Framebuffer) {
        self.draw_frame(framebuffer);
    }
}

/// Builds the original runtime once data is installed, returning a descriptive
/// error for missing/invalid assets.
pub fn load_original(assets_dir: Option<&Path>) -> Result<OriginalApp, String> {
    OriginalApp::load(assets_dir)
}

const _: () = {
    let _ = std::mem::size_of::<DataError>();
    let _ = std::mem::size_of::<FlowChain>();
    let _ = std::mem::size_of::<WorldTables<'static>>();
};

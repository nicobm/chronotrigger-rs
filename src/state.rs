//! The owned game state (`native/ct/src/system/state.h` and `game.c`).
//!
//! Where the C native game keeps every translation unit's globals together so
//! the engine can snapshot them, the Rust port keeps the mutable state in one
//! owned, cloneable [`AppState`]. A run-ahead step is then a clone/restore of
//! this value instead of raw memory copying. State of the run (window view,
//! settings, input devices) is kept apart from state of the played game.

use std::sync::Arc;

use crate::data::tables::GameTables;
use crate::data::{Data, DataError};
use crate::input::pads::{MenuPadState, PadsState};
use crate::input::touch::TouchState;
use crate::input::typing::TypingState;
use crate::input::Controls;
use crate::system::flow::FlowChain;
use crate::system::game::{BattleRequest, Game, SceneRequest};
use crate::system::settings::SettingsState;
use crate::system::frame::SystemState;
use crate::system::types::LanguageState;
use crate::system::window_wipe::{RandomState, WipeState};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;
use crate::world::text::TextState;
use crate::world::types::WorldState;

/// State of the played game: saved in three slots, quick-saved, and
/// snapshotted for run-ahead.
#[derive(Clone, Debug)]
pub struct GameState {
    pub game: Game,
    pub battle_request: BattleRequest,
    pub scene_request: SceneRequest,
    pub scene_result: SceneResult,
    pub screen_colours: [u16; 256],
    pub shown_colours: [u16; 256],
    pub play_time_stopped: bool,
    pub last_saved_place: u8,
    pub language: LanguageState,
    pub picture: Picture,
    pub resources: VideoResources,
    pub flow_main: FlowChain,
    pub random: RandomState,
    pub wipe: WipeState,
    pub menu_pad: MenuPadState,
    pub world: WorldState,
    pub text: TextState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneResult {
    pub race: u8,
    pub marks: u8,
    pub points: u16,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            game: Game::default(),
            battle_request: BattleRequest::default(),
            scene_request: SceneRequest::default(),
            scene_result: SceneResult::default(),
            screen_colours: [0; 256],
            shown_colours: [0; 256],
            play_time_stopped: false,
            last_saved_place: 0,
            language: LanguageState::default(),
            picture: Picture::new(),
            resources: VideoResources::new(),
            flow_main: FlowChain::new(),
            random: RandomState::default(),
            wipe: WipeState::default(),
            menu_pad: MenuPadState::new(),
            world: WorldState::default(),
            text: TextState::default(),
        }
    }
}

/// State of this run of the program, not of the played game: devices,
/// settings and the window's view. A step ahead is put back with this too,
/// but a quick save leaves it alone.
#[derive(Clone, Debug, Default)]
pub struct RunState {
    pub settings: SettingsState,
    pub controls: Controls,
    pub typing: TypingState,
    pub touch: TouchState,
    pub pads: PadsState,
    pub system: SystemState,
    pub view: View,
    pub own_language_frame: bool,
}

/// Everything the game loop mutates on the game thread.
#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub game: GameState,
    pub run: RunState,
    /// Immutable typed data tables for the selected language, shared by
    /// snapshots through `Arc` and replaced when the language changes.
    pub tables: Option<Arc<GameTables<'static>>>,
}

impl AppState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the typed tables for the currently selected language from the
    /// process-wide data.
    pub fn load_tables(&mut self, data: &'static Data) -> Result<(), DataError> {
        let language = data.language();
        self.tables = Some(Arc::new(GameTables::load(data, language)?));
        Ok(())
    }

    /// Replaces the tables after a language change or state restore.
    pub fn reload_tables(&mut self, data: &'static Data) -> Result<(), DataError> {
        self.load_tables(data)
    }

    #[must_use]
    pub fn tables(&self) -> Option<&GameTables<'static>> {
        self.tables.as_deref()
    }

    /// Takes a run-ahead snapshot. The sound driver lives on the audio thread
    /// and is not part of this snapshot.
    #[must_use]
    pub fn snapshot(&self) -> Self {
        self.clone()
    }

    /// Puts back a run-ahead snapshot.
    pub fn restore(&mut self, snapshot: Self) {
        *self = snapshot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_restore_game_and_run_state() {
        let mut app = AppState::new();
        app.game.screen_colours[3] = 0x7FFF;
        app.game.world.world_map.mark = 7;
        app.game.text.world_name.letters_in_line = 3;
        app.run.view.margin = 12;
        let snapshot = app.snapshot();
        app.game.screen_colours[3] = 0;
        app.game.world.world_map.mark = 0;
        app.game.text.world_name.letters_in_line = 0;
        app.run.view.margin = 0;
        app.restore(snapshot.clone());
        assert_eq!(app.game.screen_colours[3], 0x7FFF);
        assert_eq!(app.game.world.world_map.mark, 7);
        assert_eq!(app.game.text.world_name.letters_in_line, 3);
        assert_eq!(app.run.view.margin, 12);
        assert_eq!(snapshot.run.view.margin, 12);
    }
}

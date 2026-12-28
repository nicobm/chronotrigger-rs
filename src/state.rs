//! The owned game state (`native/ct/src/system/state.h` and `game.c`).
//!
//! Where the C native game keeps every translation unit's globals together so
//! the engine can snapshot them, the Rust port keeps the mutable state in one
//! owned, cloneable [`AppState`]. A run-ahead step is then a clone/restore of
//! this value instead of raw memory copying. State of the run (window view,
//! settings, input devices) is kept apart from state of the played game.

use crate::input::pads::PadsState;
use crate::input::touch::TouchState;
use crate::input::typing::TypingState;
use crate::input::Controls;
use crate::system::flow::FlowChain;
use crate::system::game::{BattleRequest, Game, SceneRequest};
use crate::system::settings::SettingsState;
use crate::system::system::SystemState;
use crate::system::types::LanguageState;
use crate::system::window_wipe::{RandomState, WipeState};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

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
        }
    }
}

/// State of this run of the program, not of the played game: devices,
/// settings and the window's view. A step ahead is put back with this too,
/// but a quick save leaves it alone.
#[derive(Clone, Debug)]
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

impl Default for RunState {
    fn default() -> Self {
        Self {
            settings: SettingsState::default(),
            controls: Controls::default(),
            typing: TypingState::default(),
            touch: TouchState::default(),
            pads: PadsState::default(),
            system: SystemState::default(),
            view: View::default(),
            own_language_frame: false,
        }
    }
}

/// Everything the game loop mutates on the game thread.
#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub game: GameState,
    pub run: RunState,
}

impl AppState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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
        app.run.view.margin = 12;
        let snapshot = app.snapshot();
        app.game.screen_colours[3] = 0;
        app.run.view.margin = 0;
        app.restore(snapshot.clone());
        assert_eq!(app.game.screen_colours[3], 0x7FFF);
        assert_eq!(app.run.view.margin, 12);
        assert_eq!(snapshot.run.view.margin, 12);
    }
}

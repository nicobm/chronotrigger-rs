//! Borrowed view of everything a world-map frame touches.
//!
//! In the C native game the world files reach globals in `game`, `picture`,
//! `pads`, the sound tables and the world's own state. Rust bundles those
//! disjoint borrows in [`WorldCtx`], built from `AppState` or from a test
//! fixture; no raw pointers or interior mutability are needed.

use crate::input::pads::PadButtons;
use crate::system::frame::SystemState;
use crate::system::game::Game;
use crate::system::types::LanguageState;
use crate::system::window_wipe::{RandomState, WipeState};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;
use crate::world::tables::WorldTables;
use crate::world::text::TextState;
use crate::world::types::WorldState;

/// `TouchChoice` (`input/touch.h`): on the desktop target the phone touch
/// overlay is not present, so this stands for "no finger on a target".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchChoice {
    pub number: u8,
    pub on: i8,
    pub taken: i8,
}

pub const NO_TARGET: i8 = -1;

impl Default for TouchChoice {
    fn default() -> Self {
        Self {
            number: 0,
            on: NO_TARGET,
            taken: NO_TARGET,
        }
    }
}

/// All mutable game and run state the world code reads and writes.
pub struct WorldCtx<'a, 't> {
    pub game: &'a mut Game,
    pub picture: &'a mut Picture,
    pub resources: &'a mut VideoResources,
    pub world: &'a mut WorldState,
    pub text: &'a mut TextState,
    pub random: &'a mut RandomState,
    pub wipe: &'a mut WipeState,
    pub system: &'a mut SystemState,
    pub view: &'a View,
    pub language: LanguageState,
    pub buttons: PadButtons,
    pub tables: &'a WorldTables<'t>,
    pub touch_choice: TouchChoice,
    pub touch_shows: bool,
}

impl<'a, 't> WorldCtx<'a, 't> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        game: &'a mut Game,
        picture: &'a mut Picture,
        resources: &'a mut VideoResources,
        world: &'a mut WorldState,
        text: &'a mut TextState,
        random: &'a mut RandomState,
        wipe: &'a mut WipeState,
        system: &'a mut SystemState,
        view: &'a View,
        language: LanguageState,
        buttons: PadButtons,
        tables: &'a WorldTables<'t>,
    ) -> Self {
        world.init_resources(resources);
        Self {
            game,
            picture,
            resources,
            world,
            text,
            random,
            wipe,
            system,
            view,
            language,
            buttons,
            tables,
            touch_choice: TouchChoice::default(),
            touch_shows: false,
        }
    }

    #[must_use]
    pub fn japanese(&self) -> bool {
        self.language.japanese
    }

    #[must_use]
    pub fn ver<T>(&self, english: T, japanese: T) -> T {
        self.language.ver(english, japanese)
    }

    #[must_use]
    pub fn world_is(&self, place: u16) -> bool {
        self.world.is_world(place)
    }

    #[must_use]
    pub fn bones_held(&self) -> u16 {
        self.buttons.held
    }

    #[must_use]
    pub fn pressed(&self) -> u16 {
        self.buttons.pressed
    }
}

//! Small owned fixture for world module tests.

use crate::input::pads::PadButtons;
use crate::system::frame::SystemState;
use crate::system::game::Game;
use crate::system::types::LanguageState;
use crate::system::window_wipe::{RandomState, WipeState};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;
use crate::world::context::WorldCtx;
use crate::world::tables::WorldTables;
use crate::world::text::TextState;
use crate::world::types::WorldState;

pub struct Fixture {
    pub game: Game,
    pub picture: Picture,
    pub resources: VideoResources,
    pub world: WorldState,
    pub text: TextState,
    pub random: RandomState,
    pub wipe: WipeState,
    pub system: SystemState,
    pub view: View,
    pub language: LanguageState,
    pub buttons: PadButtons,
}

impl Fixture {
    pub fn new() -> Self {
        Self {
            game: Game::default(),
            picture: Picture::new(),
            resources: VideoResources::new(),
            world: WorldState::default(),
            text: TextState::default(),
            random: RandomState::default(),
            wipe: WipeState::default(),
            system: SystemState::default(),
            view: View::default(),
            language: LanguageState::default(),
            buttons: PadButtons::default(),
        }
    }

    pub fn ctx<'a, 't>(&'a mut self, tables: &'a WorldTables<'t>) -> WorldCtx<'a, 't> {
        let mut ctx = WorldCtx::new(
            &mut self.game,
            &mut self.picture,
            &mut self.resources,
            &mut self.world,
            &mut self.text,
            &mut self.random,
            &mut self.wipe,
            &mut self.system,
            &self.view,
            self.language,
            self.buttons,
            tables,
        );
        ctx.touch_choice = Default::default();
        ctx
    }
}

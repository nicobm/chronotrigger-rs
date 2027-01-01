//! Scene execution over the runtime's owned state.
//!
//! The scene modules keep the SNES record's global layout behind
//! [`SceneRoutinesContext`]. This module builds that context from disjoint
//! borrows of [`GameRuntime`], implements the outer host callbacks, and runs
//! `scene_run` in the main flow chain.

use std::cell::RefCell;
use std::rc::Rc;

use crate::data::tables::enums::SceneRoutine;
use crate::input::pads::Buttons;
use crate::movie::Movie;
use crate::runtime::GameRuntime;
use crate::scene::routines::{SceneRunHost, SceneRoutinesContext};
use crate::scene::video::{FieldCut, SceneVideo};
use crate::scene::warp::WarpField;
use crate::scene::whirl_scene::WhirlField;
use crate::scene::{SceneHost, SceneState};
use crate::state::SceneResult;
use crate::system::flow::{Flow, FlowChain};
use crate::system::frame::FrameWorkId;
use crate::system::game::{BattleRequest, Game, PlayTime, SceneRequest};
use crate::system::window_wipe::{RandomState, WipeState};
use crate::system::types::LanguageState;
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

/// The outer scene host: sound/scene frame callbacks that live outside the
/// scene context's data borrows.
pub(crate) struct SceneOuterHost<'a> {
    pads: &'a crate::input::pads::PadsState,
    system: &'a mut crate::system::frame::SystemState,
    wipe: Rc<RefCell<WipeState>>,
    pending_routines: Vec<SceneRoutine>,
}

impl SceneHost for SceneOuterHost<'_> {
    fn run_routine(&mut self, _scene: &mut SceneState, routine: SceneRoutine) {
        self.pending_routines.push(routine);
    }

    fn wipe_start(&mut self, covers: bool) {
        let way = if covers {
            crate::system::window_wipe::WipeWay::Covers
        } else {
            crate::system::window_wipe::WipeWay::Uncovers
        };
        crate::system::window_wipe::window_wipe_start(&mut self.wipe.borrow_mut(), way);
    }

    fn sound_song_mark(&self) -> u16 {
        u16::from(crate::sound::sound_song_mark())
    }

    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        crate::sound::sound_request(command, value_1, value_2, value_3);
    }

    fn sound_send_direct(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        crate::sound::sound_send_direct(command, value_1, value_2, value_3);
    }

    fn system_restart(&mut self) {
        self.system.restart_game();
    }
}

impl SceneRunHost for SceneOuterHost<'_> {
    fn pad_held(&self) -> Buttons {
        self.pads.pad_held(0)
    }

    fn movie_play(&mut self, _movie: Movie) -> Flow {
        // The SNES original has no PlayStation FMV intros or endings.
        Flow::Done
    }

    fn language_may_change(&self) -> bool {
        // The original SNES title does not switch language at runtime.
        false
    }

    fn language_change(&mut self) {}

    fn frame_work_scene(&mut self) {
        self.system.set_frame_work(Some(FrameWorkId::Scene));
    }

    fn frame_work_clear(&mut self) {
        self.system.set_frame_work(None);
    }

    fn take_pending_routine(&mut self) -> Option<SceneRoutine> {
        self.pending_routines.pop()
    }
}

/// Disjoint scene borrows gathered by the runtime and the field loop.
pub(crate) struct SceneBorrow<'a, 't> {
    pub scene: &'a mut SceneState,
    pub scene_video: &'a SceneVideo,
    pub picture: &'a mut Picture,
    pub resources: &'a mut VideoResources,
    pub screen: &'a mut [u16; 256],
    pub shown: &'a mut [u16; 256],
    pub view: &'a View,
    pub game: &'a mut Game,
    pub battle_request: &'a BattleRequest,
    pub tables: &'a crate::data::tables::game::GameTables<'t>,
    pub wipe: &'a mut WipeState,
    pub random: &'a mut RandomState,
    pub scene_request: &'a mut SceneRequest,
    pub scene_result: &'a mut SceneResult,
    pub pads: &'a crate::input::pads::PadsState,
    pub system: &'a mut crate::system::frame::SystemState,
    pub language: &'a LanguageState,
    pub time: PlayTime,
    pub without_sound: bool,
}

pub(crate) fn run_scene_borrow(chain: &mut FlowChain, b: SceneBorrow<'_, '_>) -> Flow {
    let shared_wipe = Rc::new(RefCell::new(b.wipe.clone()));
    let video = *b.scene_video;
    let warp_field = WarpField {
        ground_tiles: video.tiles,
        maps: video.maps,
    };
    let whirl_field = WhirlField {
        ground_tiles: video.tiles,
        over_tiles: video.over_tiles,
        maps: video.maps,
        scroll_x: 0,
        scroll_y: 0,
        cut: FieldCut::default(),
    };
    let mut outer = SceneOuterHost {
        pads: b.pads,
        system: b.system,
        wipe: Rc::clone(&shared_wipe),
        pending_routines: Vec::new(),
    };
    let flow = {
        let mut ctx = SceneRoutinesContext {
            picture: b.picture,
            video: &video,
            resources: b.resources,
            screen: b.screen,
            shown: b.shown,
            view: b.view,
            game: b.game,
            battle_request: b.battle_request,
            tables: b.tables,
            wipe: Rc::clone(&shared_wipe),
            random: b.random,
            scene_request: b.scene_request,
            result: *b.scene_result,
            outer: &mut outer,
            time: b.time,
            warp_field,
            warp_field_has_sides: false,
            whirl_field,
            japanese: b.language.japanese,
            without_sound: b.without_sound,
        };
        let flow = crate::scene::scene_main::scene_run(chain, b.scene, &mut ctx);
        *b.scene_result = ctx.result;
        flow
    };
    *b.wipe = shared_wipe.borrow().clone();
    flow
}

pub(crate) fn run_scene_frame_work_borrow(b: SceneBorrow<'_, '_>) {
    let shared_wipe = Rc::new(RefCell::new(b.wipe.clone()));
    let video = *b.scene_video;
    let warp_field = WarpField {
        ground_tiles: video.tiles,
        maps: video.maps,
    };
    let whirl_field = WhirlField {
        ground_tiles: video.tiles,
        over_tiles: video.over_tiles,
        maps: video.maps,
        scroll_x: 0,
        scroll_y: 0,
        cut: FieldCut::default(),
    };
    let mut outer = SceneOuterHost {
        pads: b.pads,
        system: b.system,
        wipe: Rc::clone(&shared_wipe),
        pending_routines: Vec::new(),
    };
    let mut ctx = SceneRoutinesContext {
        picture: b.picture,
        video: &video,
        resources: b.resources,
        screen: b.screen,
        shown: b.shown,
        view: b.view,
        game: b.game,
        battle_request: b.battle_request,
        tables: b.tables,
        wipe: Rc::clone(&shared_wipe),
        random: b.random,
        scene_request: b.scene_request,
        result: *b.scene_result,
        outer: &mut outer,
        time: b.time,
        warp_field,
        warp_field_has_sides: false,
        whirl_field,
        japanese: b.language.japanese,
        without_sound: b.without_sound,
    };
    crate::scene::scene_main::scene_frame_work(b.scene, &mut ctx);
    *b.scene_result = ctx.result;
    *b.wipe = shared_wipe.borrow().clone();
}

impl GameRuntime {
    /// Runs the scene named by `state.game.scene_request` in `chain`.
    pub fn run_scene_flow(&mut self, chain: &mut FlowChain) -> Flow {
        let GameRuntime {
            state,
            tables,
            scene,
            scene_video,
            ..
        } = self;
        let crate::state::AppState { game, run, .. } = state;
        let crate::state::GameState {
            game,
            battle_request,
            scene_request,
            scene_result,
            picture,
            resources,
            screen_colours,
            shown_colours,
            random,
            wipe,
            language,
            ..
        } = game;
        let crate::state::RunState {
            pads,
            system,
            view,
            ..
        } = run;
        let time = game.time.clone();
        let without_sound = scene_request.without_sound;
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
                language,
                time,
                without_sound,
            },
        )
    }

    /// One frame of the active scene.
    pub fn run_scene_frame_work(&mut self) {
        let GameRuntime {
            state,
            tables,
            scene,
            scene_video,
            ..
        } = self;
        let crate::state::AppState { game, run, .. } = state;
        let crate::state::GameState {
            game,
            battle_request,
            scene_request,
            scene_result,
            picture,
            resources,
            screen_colours,
            shown_colours,
            random,
            wipe,
            language,
            ..
        } = game;
        let crate::state::RunState {
            pads,
            system,
            view,
            ..
        } = run;
        let time = game.time.clone();
        let without_sound = scene_request.without_sound;
        run_scene_frame_work_borrow(SceneBorrow {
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
            language,
            time,
            without_sound,
        });
    }
}

/// Builds the scene context values needed by scene frame work. Kept here so
/// the runtime and tests use the same scene video IDs.
#[must_use]
pub fn scene_video_of(resources: &mut VideoResources) -> SceneVideo {
    SceneVideo::new(resources)
}

const _: () = {
    let _ = (Picture::new, VideoResources::new, Game::default, BattleRequest::default, SceneRequest::default, PlayTime::default, RandomState::default, LanguageState::default, View::default);
};

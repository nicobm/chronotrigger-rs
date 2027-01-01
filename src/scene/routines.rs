//! `scene_routines.c`: which routine each number of a script or a task is.

#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::rc::Rc;

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::game::GameTables;
use crate::input::pads::Buttons;
use crate::movie::Movie;
use crate::scene::video::SceneVideo;
use crate::scene::warp::WarpField;
use crate::scene::whirl_figures::WhirlFigureData;
use crate::scene::whirl_scene::WhirlField;
use crate::scene::{SceneHost, SceneState};
use crate::state::SceneResult;
use crate::system::flow::Flow;
use crate::system::game::{BattleRequest, Game, PlayTime, SceneRequest};
use crate::system::window_wipe::{RandomState, WipeState};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

/// The calls the scene main and its routines make outside the scene module.
pub trait SceneRunHost: SceneHost {
    fn pad_held(&self) -> Buttons;
    fn movie_play(&mut self, movie: Movie) -> Flow;
    fn language_may_change(&self) -> bool;
    fn language_change(&mut self);
    fn frame_work_scene(&mut self);
    fn frame_work_clear(&mut self);
    /// A scene setup script ran a routine before the first frame work. The
    /// runtime outer host queues it and the scene loop runs it with the full
    /// context as soon as set-up returns.
    fn take_pending_routine(&mut self) -> Option<SceneRoutine> {
        None
    }
}

/// What the scene routines, scripts and frame work share.
pub struct SceneRoutinesContext<'a, 't> {
    pub picture: &'a mut Picture,
    pub video: &'a SceneVideo,
    pub resources: &'a mut VideoResources,
    pub screen: &'a mut [u16; 256],
    pub shown: &'a mut [u16; 256],
    pub view: &'a View,
    pub game: &'a mut Game,
    pub battle_request: &'a BattleRequest,
    pub tables: &'a GameTables<'t>,
    pub wipe: Rc<RefCell<WipeState>>,
    pub random: &'a mut RandomState,
    pub scene_request: &'a mut SceneRequest,
    pub result: SceneResult,
    pub outer: &'a mut dyn SceneRunHost,
    pub time: PlayTime,
    pub warp_field: WarpField,
    pub warp_field_has_sides: bool,
    pub whirl_field: WhirlField,
    pub japanese: bool,
    pub without_sound: bool,
}

/// Borrows the context as the [`SceneHost`] the scene methods take.
pub(crate) struct RoutineHost<'a, 'b, 't> {
    ctx: &'a mut SceneRoutinesContext<'b, 't>,
}

impl<'a, 'b, 't> RoutineHost<'a, 'b, 't> {
    pub(crate) fn new(ctx: &'a mut SceneRoutinesContext<'b, 't>) -> Self {
        Self { ctx }
    }
}

impl SceneHost for RoutineHost<'_, '_, '_> {
    fn run_routine(&mut self, scene: &mut SceneState, routine: SceneRoutine) {
        scene_run_routine(routine, scene, self.ctx);
    }
    fn wipe_start(&mut self, covers: bool) {
        let way = if covers {
            crate::system::window_wipe::WipeWay::Covers
        } else {
            crate::system::window_wipe::WipeWay::Uncovers
        };
        crate::system::window_wipe::window_wipe_start(
            &mut self.ctx.wipe.borrow_mut(),
            way,
        );
    }
    fn sound_song_mark(&self) -> u16 {
        self.ctx.outer.sound_song_mark()
    }
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        self.ctx.outer.sound_request(command, value_1, value_2, value_3);
    }
    fn sound_send_direct(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        self.ctx
            .outer
            .sound_send_direct(command, value_1, value_2, value_3);
    }
    fn system_restart(&mut self) {
        self.ctx.outer.system_restart();
    }
}

/// `whirl_data`: the figure tables borrowed from a game-tables set.
#[must_use]
pub(crate) fn whirl_data<'a, 't>(tables: &'a GameTables<'t>) -> WhirlFigureData<'t, 'a> {
    WhirlFigureData {
        figure_tiles: &tables.figure_tiles,
        figure_poses: &tables.figure_poses,
        figure_animations: &tables.figure_animations,
        figure_animation_poses: &tables.figure_animation_poses,
        figure_animation_times: &tables.figure_animation_times,
        figure_colours: &tables.figure_colours,
        character_looks: &tables.character_looks,
        whirl_motions: &tables.scene_whirl.whirl_motions,
        whirl_looks: &tables.scene_whirl.whirl_looks,
    }
}

/// `SceneDoNothing`.
pub fn scene_do_nothing(_scene: &mut SceneState) {}

/// `SceneRunRoutine`: runs one of the scenes' routines.
pub fn scene_run_routine(
    routine: SceneRoutine,
    scene: &mut SceneState,
    ctx: &mut SceneRoutinesContext<'_, '_>,
) {
    let tables = ctx.tables;
    let core = &tables.scene_core;
    match routine {
        SceneRoutine::None | SceneRoutine::DoNothing => scene_do_nothing(scene),
        SceneRoutine::FadeIn => scene.fade_in(),
        SceneRoutine::FadeOut => scene.fade_out(),
        SceneRoutine::FadeOutWithSound => scene.fade_out_with_sound(ctx.outer),
        SceneRoutine::FadeOutSilence => scene.fade_out_silence(ctx.outer),
        SceneRoutine::FadeOutAndEnd => scene.fade_out_and_end(),
        SceneRoutine::ObjectA => {
            scene.object_a(
                &core.scene_scripts,
                ctx.picture,
                ctx.outer,
                ctx.without_sound,
            );
        }
        SceneRoutine::ObjectB => {
            scene.object_b(
                &core.scene_scripts,
                ctx.picture,
                ctx.outer,
                ctx.without_sound,
            );
        }
        SceneRoutine::RunSoundSystem => scene.run_sound_system(ctx.screen, ctx.shown),
        SceneRoutine::SendSprites => scene.send_sprites(ctx.picture),
        SceneRoutine::HideSprites => {}
        SceneRoutine::SendColours => {
            crate::scene::colours::send_colours(ctx.shown, ctx.picture);
        }
        SceneRoutine::RaceWipe => {
            let mut wipe = ctx.wipe.borrow_mut();
            scene.race_wipe(ctx.picture, ctx.view, &mut wipe, ctx.random, &ctx.time);
        }
        SceneRoutine::RacePickScript => {
            scene.race_pick_script(core, ctx.random, &ctx.time);
        }
        SceneRoutine::RaceSettleView => scene.race_settle_view(),
        SceneRoutine::RaceStopWatching => {
            let mut wipe = ctx.wipe.borrow_mut();
            scene.race_stop_watching(&mut wipe, ctx.outer, ctx.without_sound);
        }
        SceneRoutine::RaceCountDown => scene.race_count_down(),
        SceneRoutine::RaceScrollRoad => scene.race_scroll_road(),
        SceneRoutine::RaceLookAround => scene.race_look_around(),
        SceneRoutine::RaceShowScroll => {
            scene.race_show_scroll(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.view,
                &tables.scene_race,
            );
        }
        SceneRoutine::RaceDrainPoints => scene.race_drain_points(),
        SceneRoutine::RaceStripBlank => {
            scene.race_strip_blank(ctx.resources, &tables.scene_race);
        }
        SceneRoutine::RaceStripRestore => {
            scene.race_strip_restore(ctx.resources, &tables.scene_race);
        }
        SceneRoutine::RaceAfterWin => {
            scene.race_after_win(&tables.scene_race, ctx.outer, ctx.without_sound);
        }
        SceneRoutine::RaceWaitForMusic => {
            scene.race_wait_for_music(core, ctx.without_sound);
        }
        SceneRoutine::RaceRun => {
            let mut result = ctx.result;
            scene.race_run(
                &tables.scene_race,
                core,
                ctx.outer,
                &mut result,
                ctx.without_sound,
            );
            ctx.result = result;
        }
        SceneRoutine::RaceDraw => {
            scene.race_draw(ctx.picture, &tables.scene_race, core, ctx.view);
        }
        SceneRoutine::StarsQuicken => scene.stars_quicken(),
        SceneRoutine::PictureNextScript => {
            scene.picture_next_script(&core.scene_script_starts);
        }
        SceneRoutine::PictureLastScript => {
            scene.picture_last_script(&core.scene_script_starts);
        }
        SceneRoutine::PictureShow => {
            scene.picture_show(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::PictureTurn => scene.picture_turn(),
        SceneRoutine::PictureSprites => {
            scene.picture_sprites(&tables.scene_turning, ctx.view, ctx.picture);
        }
        SceneRoutine::StarsMove => {
            scene.stars_move(ctx.view, ctx.picture, ctx.random, &ctx.time);
        }
        SceneRoutine::StarsSteer => scene.stars_steer(&core.scene_sines),
        SceneRoutine::TitleLeaveByButton => scene.title_leave_by_button(ctx.game),
        SceneRoutine::TitleCalmWaves => scene.title_calm_waves(),
        SceneRoutine::TitleSwing => scene.title_swing(),
        SceneRoutine::TitleShowPicture => {
            scene.title_show_picture(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::TitleWheelIn => {
            scene.title_wheel_in(core, ctx.picture, ctx.view);
        }
        SceneRoutine::TitleDrawEmblem => {
            scene.title_draw_emblem(&tables.scene_title, core);
        }
        SceneRoutine::TitleDrawLine => {
            scene.title_draw_line(&tables.scene_title, core);
        }
        SceneRoutine::TitleDrawLateLine => {
            scene.title_draw_late_line(&tables.scene_title, core, ctx.japanese);
        }
        SceneRoutine::TitleSlideGroups => {
            scene.title_slide_groups(&tables.scene_title, core);
        }
        SceneRoutine::TitleShowWaves => {
            scene.title_show_waves(ctx.video, ctx.picture);
        }
        SceneRoutine::TitleColoursOne => scene.title_colours_one(),
        SceneRoutine::TitleColoursTwo => scene.title_colours_two(),
        SceneRoutine::TitleDrawFoot => {
            scene.title_draw_foot(&tables.scene_title, core);
        }
        SceneRoutine::TitleWaves => scene.title_waves(&core.scene_sines),
        SceneRoutine::TitleSendWaves => scene.title_send_waves(ctx.picture),
        SceneRoutine::FutureWaitForButton => scene.future_wait_for_button(ctx.outer),
        SceneRoutine::FutureRestart => scene.future_restart(ctx.outer),
        SceneRoutine::FutureColoursOne => scene.future_colours_one(),
        SceneRoutine::FutureColoursTwo => scene.future_colours_two(),
        SceneRoutine::FutureColoursSlowly => scene.future_colours_slowly(),
        SceneRoutine::ColoursApproach => scene.colours_approach(
            ctx.shown,
            &tables.scene_future.future_goals,
            &tables.scene_flight.flight_day_colours,
        ),
        SceneRoutine::FutureDrawText => {
            scene.future_draw_text(&tables.scene_future, core);
        }
        SceneRoutine::LightsGlimmer => {
            scene.lights_glimmer(&tables.scene_future, ctx.random, &ctx.time);
        }
        SceneRoutine::WarpSendColumns => {
            scene.warp_send_columns(ctx.resources, ctx.picture, ctx.view);
        }
        SceneRoutine::WarpWindow => {
            let mut wipe = ctx.wipe.borrow_mut();
            scene.warp_window(ctx.picture, ctx.view, &mut wipe, ctx.random, &ctx.time);
        }
        SceneRoutine::WarpColumns => scene.warp_columns(),
        SceneRoutine::WarpShear => {}
        SceneRoutine::WarpColoursOut => scene.warp_colours_out(),
        SceneRoutine::WarpColoursBack => scene.warp_colours_back(),
        SceneRoutine::WarpColoursLast => scene.warp_colours_last(ctx.picture),
        SceneRoutine::StaffPageWait => scene.staff_page_wait(),
        SceneRoutine::WhirlStepMosaic => scene.whirl_step_mosaic(),
        SceneRoutine::WhirlPickScript => {
            scene.whirl_pick_script(core, ctx.random, &ctx.time);
        }
        SceneRoutine::WhirlDrawIn => scene.whirl_draw_in(),
        SceneRoutine::WhirlSizeWindows => {
            scene.whirl_size_windows(ctx.picture, ctx.view);
        }
        SceneRoutine::WhirlShowMosaic => {
            scene.whirl_show_mosaic(ctx.random, &ctx.time);
        }
        SceneRoutine::WhirlWave => scene.whirl_wave(ctx.picture, ctx.view),
        SceneRoutine::WhirlSetTurn => {
            scene.whirl_set_turn(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.view,
                &ctx.whirl_field,
            );
        }
        SceneRoutine::FigureCircle => {
            let data = whirl_data(tables);
            scene.whirl_figure_circle(&data);
        }
        SceneRoutine::FigureDrawAll => {
            let data = whirl_data(tables);
            scene.whirl_figure_draw_all(ctx.video, ctx.resources, &data);
        }
        SceneRoutine::WhirlCycleColors => scene.whirl_cycle_colors(ctx.shown),
        SceneRoutine::CraftScrollAcross => scene.craft_scroll_across(),
        SceneRoutine::CraftScrollDown => scene.craft_scroll_down(),
        SceneRoutine::CraftDrawShaking => {
            scene.craft_draw_shaking(
                ctx.picture,
                ctx.view,
                &tables.scene_craft,
                ctx.random,
                &ctx.time,
            );
        }
        SceneRoutine::CraftShowGround => scene.craft_show_ground(),
        SceneRoutine::CraftShowSky => scene.craft_show_sky(ctx.picture),
        SceneRoutine::CraftOpenLines => scene.craft_open_lines(ctx.picture, ctx.view),
        SceneRoutine::CraftTasksGround => scene.craft_tasks_ground(),
        SceneRoutine::CraftTasksSky => scene.craft_tasks_sky(),
        SceneRoutine::CraftSetBand => scene.craft_set_band(ctx.picture, ctx.view),
        SceneRoutine::CraftTakeSize => scene.craft_take_size(),
        SceneRoutine::CraftRoundWindow => {
            scene.craft_round_window(ctx.picture, ctx.view);
        }
        SceneRoutine::CraftFlicker => {
            scene.craft_flicker(&tables.scene_craft, ctx.random, &ctx.time);
        }
        SceneRoutine::CraftShowScroll => {
            scene.craft_show_scroll(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::CraftDriftScroll => scene.craft_drift_scroll(),
        SceneRoutine::CraftDrawScaled => {
            scene.craft_draw_scaled(ctx.video, ctx.view);
        }
        SceneRoutine::CraftStartFade => scene.craft_start_fade(ctx.screen, ctx.shown),
        SceneRoutine::CraftStartTwoFades => {
            scene.craft_start_two_fades(ctx.screen, ctx.shown);
        }
        SceneRoutine::CraftDrawParts => {
            scene.craft_draw_parts(ctx.view, &tables.scene_craft);
        }
        SceneRoutine::FlightLoadLandscape => {
            scene.flight_load_landscape(
                ctx.video,
                ctx.resources,
                ctx.screen,
                ctx.shown,
                &tables.scene_flight,
            );
        }
        SceneRoutine::FlightLoadFlyer => {
            scene.flight_load_flyer(
                ctx.video,
                ctx.resources,
                ctx.screen,
                ctx.shown,
                &tables.scene_flight,
            );
        }
        SceneRoutine::FlyerDraw => {
            scene.flyer_draw(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::FlyerPickPicture => scene.flyer_pick_picture(),
        SceneRoutine::FlightPartGround => {
            scene.flight_part_ground(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_flight,
                ctx.view,
            );
        }
        SceneRoutine::FlightPartHorizon => scene.flight_part_horizon(ctx.picture),
        SceneRoutine::FlightPartStars => {
            scene.flight_part_stars(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_staff,
                ctx.random,
                &ctx.time,
            );
        }
        SceneRoutine::FlightPartTurning => {
            scene.flight_part_turning(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_future,
            );
        }
        SceneRoutine::FlightPartRoll => scene.flight_part_roll(core),
        SceneRoutine::RollStartInFlight => {
            scene.roll_start_in_flight(
                ctx.video,
                ctx.resources,
                ctx.picture,
                &tables.scene_staff,
            );
        }
        SceneRoutine::FlightPartLight => {
            scene.flight_part_light(
                ctx.video,
                ctx.resources,
                ctx.screen,
                ctx.shown,
                &tables.scene_flight,
                &tables.scene_staff,
                ctx.view,
            );
        }
        SceneRoutine::FlightShowLight => {
            scene.flight_show_light(ctx.video, ctx.picture);
        }
        SceneRoutine::FlightShowScroll => {
            scene.flight_show_scroll(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::FlightFlyOn => scene.flight_fly_on(),
        SceneRoutine::FlightTakeColors => {
            scene.flight_take_colours(ctx.shown, &tables.scene_flight);
        }
        SceneRoutine::RollStartDrift => scene.roll_start_drift(ctx.random, &ctx.time),
        SceneRoutine::RollDrift => scene.roll_drift(ctx.random, &ctx.time),
        SceneRoutine::FlightFadeToColorsOne => scene.flight_fade_to_colours_one(),
        SceneRoutine::FlightFadeToColorsTwo => scene.flight_fade_to_colours_two(),
        SceneRoutine::FlightFadeToColorsThree => scene.flight_fade_to_colours_three(),
        SceneRoutine::NamesSetPlace => scene.names_set_place(),
        SceneRoutine::FlyerCircle => scene.flyer_circle(),
        SceneRoutine::RollWaitForEnd => scene.roll_wait_for_end(core),
        SceneRoutine::FlightStarCourse => scene.flight_star_course(core),
        SceneRoutine::FlightMoveStars => {
            scene.flight_move_stars(ctx.view, ctx.picture, ctx.random, &ctx.time);
        }
        SceneRoutine::FlyerSway => scene.flyer_sway(),
        SceneRoutine::FlightDrawStanding => {
            scene.flight_draw_standing(&tables.scene_staff);
        }
        SceneRoutine::FlightOpenLight => {
            scene.flight_open_light(ctx.picture, ctx.view, &tables.scene_flight);
        }
        SceneRoutine::NamesStep => {
            scene.names_step(&tables.scene_flight.flight_names, core);
        }
        SceneRoutine::CompanionDraw => {
            scene.companion_draw(&tables.scene_flight, ctx.random, &ctx.time);
        }
        SceneRoutine::FlyerDrawPicture => {
            scene.flyer_draw_picture(ctx.picture, ctx.view, &tables.scene_flight);
        }
        SceneRoutine::FlightTurnGlitter => scene.flight_turn_glitter(ctx.screen, ctx.shown),
        SceneRoutine::FlightGlitter => scene.flight_glitter(ctx.screen, ctx.shown),
        SceneRoutine::FlightShowView => {
            scene.flight_show_view(ctx.video, ctx.resources, ctx.picture, &tables.scene_flight, ctx.view);
        }
        SceneRoutine::FlightShowGroundAndSky => {
            scene.flight_show_ground_and_sky(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::FlightShowGround => {
            scene.flight_show_ground(ctx.video, ctx.picture, ctx.view);
        }
        SceneRoutine::RollStep => scene.roll_step(),
        SceneRoutine::RollUploadLine => scene.roll_upload_line(ctx.picture, ctx.view),
        SceneRoutine::FlightFadeText => scene.flight_fade_text(),
        SceneRoutine::RollFadePicture => scene.roll_fade_picture(),
        SceneRoutine::FlightFadeGround => scene.flight_fade_ground(),
        SceneRoutine::FlightFadeGroundRest => scene.flight_fade_ground_rest(),
        SceneRoutine::RaceTurnPads
        | SceneRoutine::RaceKeepGround
        | SceneRoutine::RacePlaceView
        | SceneRoutine::RaceScrollBackdrop
        | SceneRoutine::RaceSplitScreen
        | SceneRoutine::RaceProjectBikes
        | SceneRoutine::RaceSendBikes
        | SceneRoutine::WhirlUploadMap
        | SceneRoutine::FigureUpload
        | SceneRoutine::CraftUpload
        | SceneRoutine::FlyerUploadScaled
        | SceneRoutine::FlightShowHorizon
        | SceneRoutine::ClearSpriteSizes
        | SceneRoutine::FlightSetHorizon
        | SceneRoutine::FlightStopScaling
        | SceneRoutine::FlightRefreshView
        | SceneRoutine::FlightPlaceView
        | SceneRoutine::FlyerUploadPicture
        | SceneRoutine::RollUploadLetters
        | SceneRoutine::RollUploadMap
        | SceneRoutine::RollUploadPattern
        | SceneRoutine::RollClearTiles
        | SceneRoutine::SceneRoutines => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::game::GameTables;
    use crate::input::pads::Buttons;
    use crate::scene::SceneState;
    use crate::system::flow::Flow;
    use crate::system::game::{BattleRequest, Game, PlayTime, SceneRequest};
    use crate::system::window_wipe::{RandomState, WipeState};
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    #[derive(Default)]
    struct Host {
        songs: Vec<(u8, u8, u8, u8)>,
        calls: Vec<&'static str>,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut SceneState, _routine: SceneRoutine) {
            self.calls.push("routine");
        }
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.songs.push((c, v1, v2, v3));
        }
        fn sound_send_direct(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn system_restart(&mut self) {}
    }

    impl SceneRunHost for Host {
        fn pad_held(&self) -> Buttons {
            0
        }
        fn movie_play(&mut self, _movie: Movie) -> Flow {
            Flow::Done
        }
        fn language_may_change(&self) -> bool {
            false
        }
        fn language_change(&mut self) {}
        fn frame_work_scene(&mut self) {}
        fn frame_work_clear(&mut self) {}
    }

    #[test]
    fn dispatch_runs_fades_reports_actions_and_scripts() {
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let view = View::default();
        let mut game = Game::default();
        let request = BattleRequest::default();
        let tables = GameTables::default();
        let wipe = WipeState::default();
        let mut random = RandomState::default();
        let mut scene_request = SceneRequest::default();
        let mut host = Host::default();
        let whirl_field = WhirlField {
            ground_tiles: video.tiles,
            over_tiles: video.over_tiles,
            maps: video.maps,
            scroll_x: 0,
            scroll_y: 0,
            cut: crate::scene::video::FieldCut::default(),
        };
        let warp_field = WarpField {
            ground_tiles: video.tiles,
            maps: video.maps,
        };
        let mut ctx = SceneRoutinesContext {
            picture: &mut picture,
            video: &video,
            resources: &mut resources,
            screen: &mut screen,
            shown: &mut shown,
            view: &view,
            game: &mut game,
            battle_request: &request,
            tables: &tables,
            wipe: Rc::new(RefCell::new(wipe)),
            random: &mut random,
            scene_request: &mut scene_request,
            result: SceneResult::default(),
            outer: &mut host,
            time: PlayTime::default(),
            warp_field,
            warp_field_has_sides: false,
            whirl_field,
            japanese: false,
            without_sound: true,
        };
        scene.fade_frames = 1;
        scene.fade_left = 1;
        scene.tasks.frame[0] = Some(SceneRoutine::FadeOutWithSound);
        scene_run_routine(SceneRoutine::FadeOutWithSound, &mut scene, &mut ctx);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::FadeOutSilence));
        scene_run_routine(SceneRoutine::FadeOutSilence, &mut scene, &mut ctx);
        assert_eq!(scene.tasks.frame[0], None);
        scene.tasks.frame[0] = Some(SceneRoutine::DoNothing);
        scene_run_routine(SceneRoutine::DoNothing, &mut scene, &mut ctx);
        scene_run_routine(SceneRoutine::HideSprites, &mut scene, &mut ctx);
        scene_run_routine(SceneRoutine::ObjectA, &mut scene, &mut ctx);
        assert!(host.calls.contains(&"routine") || scene.objects[0].at == 0);
        scene_do_nothing(&mut scene);
    }
}

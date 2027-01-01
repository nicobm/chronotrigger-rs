//! `scene_main.c`: a scene from its first frame to its last.

#![allow(clippy::too_many_arguments)]

use crate::input::pads::{
    BUTTON_L, BUTTON_R, BUTTON_SELECT, BUTTON_START, Buttons,
};
use crate::movie::Movie;
use crate::scene::routines::{SceneRoutinesContext, RoutineHost, whirl_data};
use crate::scene::whirl_figures::WhirlFigureData;
use crate::scene::{
    FlightState, SCENE_FLIGHT, SCENE_FLIGHT_SECOND, SCENE_KEEPS_MUSIC, SCENE_KEEPS_PICTURE,
    SCENE_MASK, SCENE_TITLE, SCENE_WARP, SceneState,
};
use crate::sound::{
    SOUND_EFFECT, SOUND_EFFECT_PITCH, SOUND_FULL, SOUND_MIDDLE, SOUND_SONG,
    SOUND_SONG_VOLUME, SOUND_STOP_EFFECTS, SOUND_TEMPO_AND_PITCH,
};
use crate::state::SceneResult;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::window_wipe::WipeWay;
use crate::video::picture::GROUND_REPEATS;

const RESTART_BUTTONS: Buttons = BUTTON_L | BUTTON_R | BUTTON_START | BUTTON_SELECT;

fn start_music(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>, music: u8) {
    scene.music = music;
    scene.music_started = music;
    ctx.outer.sound_request(SOUND_SONG, music, 0xFF, 0xFF);
}

fn change_music(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    if !ctx.without_sound
        && scene.number & SCENE_KEEPS_MUSIC == 0
        && scene.music != scene.music_started
    {
        let music = scene.music;
        start_music(scene, ctx, music);
    }
}

fn stop_sound(scene: &SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    if scene.number & SCENE_KEEPS_MUSIC != 0 {
        return;
    }
    ctx.outer.sound_send_direct(SOUND_TEMPO_AND_PITCH, 0, 0, 0);
    ctx.outer.sound_send_direct(SOUND_EFFECT_PITCH, 0, 0, 0);
    ctx.outer.sound_send_direct(SOUND_STOP_EFFECTS, 0, 0, 0);
    ctx.outer.sound_send_direct(SOUND_STOP_EFFECTS, 1, 0, 0);
    ctx.outer
        .sound_send_direct(SOUND_SONG_VOLUME, 0, SOUND_FULL, 0);
}

fn clear_all(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    scene.fade_frames = 4;
    scene.fade_left = 4;
    scene.can_pause = false;
    scene.paused = false;
    scene.pause_button_held = false;
    scene.no_restart = false;
    scene.light = 0;
    scene.wipe_out = WipeWay::Rests;
    scene.frame = 0;
    scene.objects = [crate::scene::SceneObject::default(); crate::scene::SCENE_OBJECTS];
    scene.no_tasks();
    scene.sprites_clear();
    if scene.number & SCENE_KEEPS_PICTURE != 0 {
        return;
    }
    if scene.number & SCENE_KEEPS_MUSIC == 0 {
        scene.music = 0;
        stop_sound(scene, ctx);
    }
    ctx.picture.reset();
    ctx.video.clear(ctx.resources);
    scene.no_colour_fades();
    if scene.number & SCENE_MASK != u16::from(SCENE_WARP) {
        ctx.screen.fill(0);
        ctx.shown.fill(0);
    }
    ctx.picture.sprite_small = 8;
    ctx.picture.sprite_large = 16;
}

fn set_up(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    let tables = ctx.tables;
    let core = &tables.scene_core;
    match scene.number & 0x0F {
        0 | 9 => {
            scene.race_setup(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_race,
                core,
                ctx.view,
                &mut ctx.wipe.borrow_mut(),
                ctx.outer,
                ctx.without_sound,
            );
        }
        1 => {
            scene.staff_page_setup(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.shown,
                &tables.scene_staff,
            );
        }
        2 => {
            scene.title_setup(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_title,
                core,
                ctx.outer,
                ctx.without_sound,
            );
        }
        3 => {
            scene.warp_setup(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                ctx.warp_field,
                ctx.warp_field_has_sides,
                core,
                ctx.view,
                ctx.outer,
                ctx.without_sound,
            );
        }
        4 => {
            let scripts = core.scene_scripts.clone();
            let starts = core.scene_script_starts.clone();
            let time = ctx.time.clone();
            scene.turning_setup(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.shown,
                &tables.scene_turning,
                &scripts,
                &starts,
                ctx.random,
                &time,
                ctx.outer,
                ctx.without_sound,
            );
        }
        5 => {
            let data: WhirlFigureData<'_, '_> = whirl_data(tables);
            scene.whirl_start(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.shown,
                &ctx.whirl_field,
                core,
                ctx.view,
                ctx.outer,
                &data,
                ctx.game,
                ctx.battle_request,
                ctx.without_sound,
            );
        }
        6 => {
            scene.craft_start(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_craft,
                core,
                ctx.outer,
                ctx.without_sound,
            );
        }
        7 | 8 => {
            let scripts = core.scene_scripts.clone();
            let starts = core.scene_script_starts.clone();
            let time = ctx.time.clone();
            scene.future_setup(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_future,
                &scripts,
                &starts,
                ctx.random,
                &time,
                ctx.outer,
                ctx.without_sound,
            );
        }
        10 | 11 | 14 | 15 => {
            let time = ctx.time.clone();
            scene.flight_start(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_flight,
                &tables.scene_future,
                core,
                ctx.random,
                &time,
                ctx.outer,
                ctx.without_sound,
            );
        }
        12 => {
            let time = ctx.time.clone();
            scene.roll_start_slow(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_staff,
                core,
                ctx.view,
                ctx.random,
                &time,
                ctx.outer,
                ctx.without_sound,
            );
        }
        13 => {
            let time = ctx.time.clone();
            scene.roll_start_fast(
                ctx.video,
                ctx.resources,
                ctx.picture,
                ctx.screen,
                ctx.shown,
                &tables.scene_staff,
                core,
                ctx.view,
                ctx.random,
                &time,
                ctx.outer,
                ctx.without_sound,
            );
        }
        _ => {}
    }
}

fn show_light(light: u8, ctx: &mut SceneRoutinesContext<'_, '_>) {
    ctx.picture.brightness = light;
    ctx.picture.off = light == 0;
}

fn read_pads(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    scene.buttons = ctx.outer.pad_held();
    if scene.buttons == RESTART_BUTTONS && !scene.no_restart {
        ctx.outer.system_restart();
        return;
    }
    if !scene.can_pause {
        return;
    }
    let start = scene.buttons & BUTTON_START != 0;
    if start && !scene.pause_button_held {
        scene.paused = !scene.paused;
        if scene.paused {
            ctx.outer.sound_send_direct(SOUND_STOP_EFFECTS, 0, 0, 0);
        } else {
            ctx.outer
                .sound_send_direct(SOUND_EFFECT, 0x44, SOUND_MIDDLE, 0);
        }
    }
    scene.pause_button_held = start;
}

/// `SceneFrameWork`: the work of one frame of a scene.
pub fn scene_frame_work(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    if !scene.paused {
        let mut host = RoutineHost::new(ctx);
        scene.run_blank_tasks(&mut host);
    }
    show_light(scene.light, ctx);
    scene.frame = scene.frame.wrapping_add(1);
    read_pads(scene, ctx);
    if scene.paused {
        let half = scene.light >> 1;
        show_light(half, ctx);
    } else {
        let mut host = RoutineHost::new(ctx);
        scene.run_frame_tasks(&mut host);
    }
    change_music(scene, ctx);
}

fn begin(scene: &mut SceneState, ctx: &mut SceneRoutinesContext<'_, '_>) {
    ctx.result = SceneResult::default();
    scene.flight = FlightState::default();
    clear_all(scene, ctx);
    set_up(scene, ctx);
    while let Some(routine) = ctx.outer.take_pending_routine() {
        crate::scene::routines::scene_run_routine(routine, scene, ctx);
    }
    crate::scene::colours::send_colours(ctx.shown, ctx.picture);
    scene_frame_work(scene, ctx);
    scene.over = false;
    scene.paused = false;
}

/// `SceneRun`: runs the scene that `scene_request` names from its first frame
/// to its last.
pub fn scene_run(
    chain: &mut FlowChain,
    scene: &mut SceneState,
    ctx: &mut SceneRoutinesContext<'_, '_>,
) -> Flow {
    const START: u16 = 0;
    const RUNS: u16 = 1;
    const MOVIE: u16 = 2;
    const MOVIE_AFTER: u16 = 3;
    const STANDS: u16 = 4;
    let (mut at, keep) = chain.enter::<()>();
    let flow = 'flow: loop {
        match at {
            START => {
                scene.number = ctx.scene_request.number;
                scene.title_shows = scene.number & SCENE_MASK == u16::from(SCENE_TITLE);
                begin(scene, ctx);
                ctx.outer.frame_work_scene();
                at = RUNS;
                break 'flow flow_wait();
            }
            MOVIE => {
                if ctx.outer.movie_play(Movie::Ending) == Flow::Waits {
                    break 'flow flow_wait();
                }
                at = MOVIE_AFTER;
            }
            MOVIE_AFTER => {
                if ctx.outer.movie_play(Movie::EndingLast) == Flow::Waits {
                    break 'flow flow_wait();
                }
                at = STANDS;
            }
            RUNS | STANDS => {
                if scene.title_shows && ctx.outer.language_may_change() {
                    ctx.outer.language_change();
                    begin(scene, ctx);
                }
                if !scene.over {
                    if at == RUNS
                        && (scene.flight.scene == SCENE_FLIGHT
                            || scene.flight.scene == SCENE_FLIGHT_SECOND)
                        && scene.flight_is_over(&ctx.tables.scene_core)
                    {
                        at = MOVIE;
                    }
                    break 'flow flow_wait();
                }
                ctx.outer.frame_work_clear();
                scene.title_shows = false;
                show_light(0, ctx);
                ctx.picture.lines_off_all();
                stop_sound(scene, ctx);
                ctx.scene_request.number = scene.number;
                ctx.scene_request.music = scene.music;
                break 'flow flow_done();
            }
            _ => break 'flow flow_done(),
        }
    };
    chain.leave(at, keep, flow)
}

const _: () = {
    let _ = GROUND_REPEATS;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::game::GameTables;
    use crate::input::pads::Buttons;
    use crate::movie::Movie;
    use crate::scene::routines::{SceneRoutinesContext, SceneRunHost};
    use crate::scene::video::SceneVideo;
    use crate::scene::SceneHost;
    use std::cell::RefCell;
    use std::rc::Rc;
    use crate::system::flow::{Flow, FlowChain};
    use crate::system::game::{BattleRequest, Game, PlayTime, SceneRequest};
    use crate::system::window_wipe::{RandomState, WipeState};
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    #[derive(Default)]
    struct Host {
        pads: Buttons,
        songs: Vec<(u8, u8, u8, u8)>,
        frame_work: usize,
        cleared: usize,
        movies: Vec<Movie>,
        language_changes: usize,
        restarts: usize,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut SceneState, _routine: crate::data::tables::enums::SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.songs.push((c, v1, v2, v3));
        }
        fn sound_send_direct(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn system_restart(&mut self) {
            self.restarts += 1;
        }
    }

    impl SceneRunHost for Host {
        fn pad_held(&self) -> Buttons {
            self.pads
        }
        fn movie_play(&mut self, movie: Movie) -> Flow {
            self.movies.push(movie);
            Flow::Done
        }
        fn language_may_change(&self) -> bool {
            false
        }
        fn language_change(&mut self) {
            self.language_changes += 1;
        }
        fn frame_work_scene(&mut self) {
            self.frame_work += 1;
        }
        fn frame_work_clear(&mut self) {
            self.cleared += 1;
        }
    }

    #[test]
    fn scene_run_clears_frames_and_finishes_when_over() {
        let mut scene = SceneState::default();
        let mut host = Host::default();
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
        let mut scene_request = SceneRequest {
            number: u16::from(crate::scene::SCENE_STAFF_PAGES),
            ..SceneRequest::default()
        };
        let whirl_field = crate::scene::whirl_scene::WhirlField {
            ground_tiles: video.tiles,
            over_tiles: video.over_tiles,
            maps: video.maps,
            scroll_x: 0,
            scroll_y: 0,
            cut: crate::scene::video::FieldCut::default(),
        };
        let warp_field = crate::scene::warp::WarpField {
            ground_tiles: video.tiles,
            maps: video.maps,
        };
        {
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
            let mut chain = FlowChain::new();
            assert_eq!(scene_run(&mut chain, &mut scene, &mut ctx), Flow::Waits);
            assert_eq!(scene.frame, 1);
            assert!(!scene.over);
            assert_eq!(scene.fade_frames, 1);
            scene.over = true;
            assert_eq!(scene_run(&mut chain, &mut scene, &mut ctx), Flow::Done);
            assert!(!scene.title_shows);
            assert_eq!(ctx.scene_request.number, scene.number);
        }
        assert_eq!(host.frame_work, 1);
        assert_eq!(host.cleared, 1);
        assert_eq!(picture.brightness, 0);
        assert!(picture.off);
        let _ = (crate::data::tables::enums::SceneRoutine::DoNothing, RESTART_BUTTONS);
    }
}

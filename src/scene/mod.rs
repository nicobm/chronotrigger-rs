//! `native/ct/src/scene`: the scenes that are programs of their own.
//!
//! This module holds the scene state (`scene_state.h`/`scene_own.h`), the
//! arithmetic, task lists, script interpreter and colour runs. Scene set-ups
//! and individual scene routines are ported in their own modules.

pub mod colours;
pub mod craft_flight;
pub mod fades;
pub mod flight_flyer;
pub mod flight_lamps;
pub mod flight_light;
pub mod flight_names;
pub mod flight_parts;
pub mod flight_start;
pub mod flight_view;
pub mod future;
pub mod ground;
pub mod numbers;
pub mod own;
pub mod race;
pub mod race_course;
pub mod race_load;
pub mod race_sprites;
pub mod race_view;
pub mod routines;
pub mod scene_main;
pub mod script;
pub mod sprites;
pub mod staff_pages;
pub mod staff_roll;
pub mod stars;
pub mod tasks;
pub mod title;
#[cfg(feature = "touch")]
pub mod touch;
pub mod turning;
pub mod video;
pub mod warp;
pub mod whirl_figures;
pub mod whirl_scene;

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{ScenePart, SceneScript};
use crate::input::pads::Buttons;
use crate::system::window_wipe::WipeWay;
use crate::video::picture::Sprite;

/// The scenes by number, as event scripts ask for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SceneKind {
    #[default]
    Race = 0,
    StaffPages = 1,
    Title = 2,
    Warp = 3,
    TurningPicture = 4,
    Whirl = 5,
    Craft = 6,
    Future = 7,
    FutureOther = 8,
    RaceOther = 9,
    Flight = 10,
    FlightReady = 11,
    RollSlow = 12,
    RollFast = 13,
    FlightSecond = 14,
    FlightThird = 15,
}

pub const SCENE_KINDS: usize = 16;
pub const SCENE_RACE: u8 = 0;
pub const SCENE_STAFF_PAGES: u8 = 1;
pub const SCENE_TITLE: u8 = 2;
pub const SCENE_WARP: u8 = 3;
pub const SCENE_TURNING_PICTURE: u8 = 4;
pub const SCENE_WHIRL: u8 = 5;
pub const SCENE_CRAFT: u8 = 6;
pub const SCENE_FUTURE: u8 = 7;
pub const SCENE_FUTURE_OTHER: u8 = 8;
pub const SCENE_RACE_OTHER: u8 = 9;
pub const SCENE_FLIGHT: u8 = 10;
pub const SCENE_FLIGHT_READY: u8 = 11;
pub const SCENE_ROLL_SLOW: u8 = 12;
pub const SCENE_ROLL_FAST: u8 = 13;
pub const SCENE_FLIGHT_SECOND: u8 = 14;
pub const SCENE_FLIGHT_THIRD: u8 = 15;

impl SceneKind {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Race),
            1 => Some(Self::StaffPages),
            2 => Some(Self::Title),
            3 => Some(Self::Warp),
            4 => Some(Self::TurningPicture),
            5 => Some(Self::Whirl),
            6 => Some(Self::Craft),
            7 => Some(Self::Future),
            8 => Some(Self::FutureOther),
            9 => Some(Self::RaceOther),
            10 => Some(Self::Flight),
            11 => Some(Self::FlightReady),
            12 => Some(Self::RollSlow),
            13 => Some(Self::RollFast),
            14 => Some(Self::FlightSecond),
            15 => Some(Self::FlightThird),
            _ => None,
        }
    }
}

pub const SCENE_MASK: u16 = 0x1F;
pub const SCENE_KEEPS_MUSIC: u16 = 0x20;
pub const SCENE_SHORT: u16 = 0x40;
pub const SCENE_KEEPS_PICTURE: u16 = 0x80;

pub const VIEW_OBJECT: usize = 0;
pub const MOVING_OBJECT: usize = 1;
pub const SCENE_OBJECTS: usize = 2;
pub const SCENE_WORDS: usize = 16;
pub const SCRIPT_COUNTERS: usize = 7;

/// The sixteen numbers of an object (`SceneWords`); named views are read
/// from the same slots by the scene that uses them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneWords {
    pub words: [i16; SCENE_WORDS],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneObject {
    pub of: SceneWords,
    pub at: u16,
    pub back: u16,
    pub turns: [u16; SCRIPT_COUNTERS],
}

/// `TitleState` (`scene_own.h`).
#[derive(Clone, Debug, PartialEq)]
pub struct TitleState {
    pub closes: bool,
    pub left: bool,
    pub late_line_frames: i16,
    pub swing: u16,
    pub swing_width: u16,
    pub angle: f32,
    pub word_shows: bool,
    pub arc: i16,
    pub emblem_x: i16,
    pub emblem_y: i16,
    pub group_x: [i16; TITLE_LETTERS],
    pub group_goal: [i16; TITLE_LETTERS],
    pub waves: [i16; TITLE_WAVE_COLUMNS],
}

impl Default for TitleState {
    fn default() -> Self {
        Self {
            closes: false,
            left: false,
            late_line_frames: 0,
            swing: 0,
            swing_width: 0,
            angle: 0.0,
            word_shows: false,
            arc: 0,
            emblem_x: 0,
            emblem_y: 0,
            group_x: [0; TITLE_LETTERS],
            group_goal: [0; TITLE_LETTERS],
            waves: [0; TITLE_WAVE_COLUMNS],
        }
    }
}

pub const TITLE_LETTERS: usize = 5;
pub const TITLE_WAVE_COLUMNS: usize = 512;

/// `WhirlState` (`scene_own.h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhirlState {
    pub mosaic: u8,
    pub jumped: u8,
    pub step_frames: u8,
    pub frames_left: u8,
    pub moves: bool,
    pub frames: u16,
    pub wave_angle: f32,
    pub turned: f32,
}

pub const MOSAIC_JUMPS: u8 = 0xFF;

/// `CraftState` (`scene_own.h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CraftState {
    pub outside: bool,
    pub row: i16,
    pub opening: u16,
    pub sway: u16,
    pub sparks_change: bool,
    pub sparks: [ScenePart; 6],
    pub motion: u8,
    pub motion_frames: u8,
    pub side_shows: bool,
    pub beam_first: i16,
    pub beam_end: i16,
}

/// `FlightPlane` (`scene_own.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum FlightPlane {
    #[default]
    Night = 0,
    Day = 1,
    Moon = 2,
    Planet = 3,
}

/// `FlightBox`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlightBox {
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    pub high: f32,
}

pub const FLIGHT_FOG: u8 = 0x40;
pub const FLIGHT_BOX: u8 = 0x20;
pub const FLIGHT_LETTERS_TILE: u16 = 0x100;
pub const FLIGHT_READY_TILE: u16 = 0x280;
pub const FLIGHT_LAST_WORDS_TILE: u16 = 0x600;
pub const FLIGHT_FLYER_TILE: u16 = 0x700;

/// `FlightState` (`scene_own.h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlightState {
    pub scene: u8,
    pub plane: FlightPlane,
    pub lines: u8,
    pub large: bool,
    pub names_at: u16,
    pub names_to_come: u16,
    pub names_frames_left: u16,
    pub names_pause: u16,
    pub names_time: u16,
    pub names_show: bool,
    pub names_place_column: u8,
    pub names_place_line: u8,
    pub names_column: u8,
    pub names_line: u8,
    pub sway: u8,
    pub sway_x: f32,
    pub sway_y: f32,
    pub x_part: f32,
    pub y_part: f32,
    pub turn: u8,
    pub flyer_shows: bool,
    pub ready: u8,
    pub ready_frames: u8,
    pub ready_step: u8,
    pub box_shows: bool,
    pub box_: FlightBox,
    pub fireworks_end: bool,
    pub light_opens: bool,
}

/// `ColourFadeKind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ColourFadeKind {
    #[default]
    None = 0,
    Light = 1,
    Dark = 2,
}

/// `ColourFadeParts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ColourFadeParts {
    #[default]
    All = 0,
    RedGreen = 1,
}

/// `ColourFade`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourFade {
    pub kind: ColourFadeKind,
    pub first: u8,
    pub count: u8,
    pub step: u8,
    pub clock: u8,
    pub frames: u8,
    pub parts: ColourFadeParts,
    pub level: u8,
    pub end: u8,
}

pub const COLOUR_FADES: usize = 3;
pub const SHADES: u8 = 32;

/// `ColourGoal`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ColourGoal {
    #[default]
    FutureDark = 0,
    FutureBurnt = 1,
    Land = 2,
}

/// The tasks of a frame and of a vertical blank (`scene_tasks.c`).
pub const FRAME_TASKS: usize = 16;
pub const BLANK_TASKS: usize = 8;

#[derive(Clone, Debug)]
pub struct SceneTasks {
    pub frame: [Option<SceneRoutine>; FRAME_TASKS],
    pub blank: [Option<SceneRoutine>; BLANK_TASKS],
    pub running: usize,
    pub blank_runs: bool,
}

impl Default for SceneTasks {
    fn default() -> Self {
        Self {
            frame: [None; FRAME_TASKS],
            blank: [None; BLANK_TASKS],
            running: 0,
            blank_runs: false,
        }
    }
}

/// The scene sprite list drawn each frame (`scene_sprites.c`).
#[derive(Clone, Debug, Default)]
pub struct SceneSprites {
    pub lists: [Vec<Sprite>; 2],
    pub drawn_count: usize,
    pub drawn: u8,
}

pub const SCENE_SPRITES: usize = 4096;

/// `SceneEye`: the point of a plane that it turns about, and its centre and
/// scroll.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneEye {
    pub centre_x: f32,
    pub centre_y: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
}

/// `SceneGround`: a plane seen in depth.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneGround {
    pub first: i16,
    pub end: i16,
    pub angle: f32,
    pub length: f32,
    pub nearness: f32,
    pub step: f32,
}

pub const SCENE_NEARNESS_LEAST: f32 = 0.25;

/// Everything a scene's routines share (`scene_state.h` and the scene globals
/// of `scene_main.c`).
#[derive(Clone, Debug)]
pub struct SceneState {
    pub objects: [SceneObject; SCENE_OBJECTS],
    pub number: u16,
    pub over: bool,
    pub light: u8,
    pub fade_frames: u8,
    pub fade_left: u8,
    pub wipe_out: WipeWay,
    pub frame: u16,
    pub buttons: Buttons,
    pub can_pause: bool,
    pub paused: bool,
    pub no_restart: bool,
    pub music: u8,
    pub music_started: u8,
    pub title_shows: bool,
    pub pause_button_held: bool,
    pub tasks: SceneTasks,
    pub sprites: SceneSprites,
    pub stars: stars::SceneStars,
    pub race: race::RaceState,
    pub race_video: Option<race_load::RaceVideo>,
    pub race_watched_count: u16,
    pub warp: warp::WarpState,
    pub future_lights: future::FutureLights,
    pub staff_next_page: u8,
    pub roll: staff_roll::RollState,
    pub colour_fades: [ColourFade; COLOUR_FADES],
    pub change_goal: u8,
    pub change_steps_left: u8,
    pub change_mask: u8,
    pub title: TitleState,
    pub whirl: WhirlState,
    pub whirl_figures: whirl_figures::WhirlFigures,
    pub whirl_video: whirl_scene::WhirlVideo,
    pub craft: CraftState,
    pub craft_side_view: crate::video::picture::Figure,
    pub flight: FlightState,
    pub flight_flyer: flight_flyer::FlightFlyerState,
    pub flight_lamps: flight_lamps::FlightLamps,
    pub flight_light: flight_light::FlightLightState,
    pub flight_video: flight_view::FlightVideoState,
    pub future_is_dark: bool,
}

impl Default for SceneState {
    fn default() -> Self {
        Self {
            objects: [SceneObject::default(); SCENE_OBJECTS],
            number: 0,
            over: false,
            light: 0,
            fade_frames: 0,
            fade_left: 0,
            wipe_out: WipeWay::Rests,
            frame: 0,
            buttons: 0,
            can_pause: false,
            paused: false,
            no_restart: false,
            music: 0,
            music_started: 0,
            title_shows: false,
            pause_button_held: false,
            tasks: SceneTasks::default(),
            sprites: SceneSprites::default(),
            stars: stars::SceneStars::default(),
            race: race::RaceState::default(),
            race_video: None,
            race_watched_count: 0,
            warp: warp::WarpState::default(),
            future_lights: future::FutureLights::default(),
            staff_next_page: 0,
            roll: staff_roll::RollState::default(),
            colour_fades: [ColourFade::default(); COLOUR_FADES],
            change_goal: 0,
            change_steps_left: 0,
            change_mask: 0,
            title: TitleState::default(),
            whirl: WhirlState::default(),
            whirl_figures: whirl_figures::WhirlFigures::default(),
            whirl_video: whirl_scene::WhirlVideo::default(),
            craft: CraftState::default(),
            craft_side_view: crate::video::picture::Figure::default(),
            flight: FlightState::default(),
            flight_flyer: flight_flyer::FlightFlyerState::default(),
            flight_lamps: flight_lamps::FlightLamps::default(),
            flight_light: flight_light::FlightLightState::default(),
            flight_video: flight_view::FlightVideoState::default(),
            future_is_dark: false,
        }
    }
}

/// The calls scene routines make outside the scene module.
pub trait SceneHost {
    fn run_routine(&mut self, scene: &mut SceneState, routine: SceneRoutine);
    fn wipe_start(&mut self, covers: bool);
    fn sound_song_mark(&self) -> u16;
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8);
    fn sound_send_direct(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8);
    fn system_restart(&mut self);
}

impl SceneState {
    /// `SceneScriptStart`: the object's script goes on at that place from the
    /// next time it is run.
    pub fn script_start(&mut self, object: usize, script: SceneScript, starts: &[u16]) {
        self.script_start_index(object, script.index(), starts);
    }

    /// `SceneScriptStart` by the script table index (the four whirl
    /// movements have no separate enum names).
    pub fn script_start_index(&mut self, object: usize, index: usize, starts: &[u16]) {
        if let Some(slot) = self.objects.get_mut(object)
            && let Some(&at) = starts.get(index)
        {
            slot.at = at;
        }
    }

    /// `SceneStartMusic`: starts a piece of music when a scene is set up.
    pub fn start_music(&mut self, music: u8, host: &mut dyn SceneHost) {
        self.music = music;
        self.music_started = music;
        host.sound_request(crate::sound::SOUND_SONG, music, 0xFF, 0xFF);
    }
}

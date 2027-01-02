//! World state types and constants (`world.h`, `world_map.h`, `world_objects.h`,
//! `world_people.h`, `world_craft.h`, `world_effects.h`) and the owned state
//! that replaces the C native game's globals.

use crate::data::tables::enums::{WorldEngineScript, WorldObjectKind, WorldRoutine, WorldValue};
use crate::data::tables::world::{
    WorldEvent, WorldExit, WorldMark, WorldRecord, WORLD_MOST_EVENTS, WORLD_MOST_EXITS,
    WORLD_MOST_MARKS,
};
pub use crate::data::tables::world::{PLACE_NAMES, WORLD_BIG_COLUMNS, WORLD_BIG_ROWS};
use crate::system::game::{Spot, FIRST_WORLD, PARTY};
use crate::video::lines::{Cell, LineValues, LINES_FIRST};
use crate::video::picture::{RoundForm, TileMapId, TileSetId, VideoResources};
use crate::video::picture::Picture;

pub const WORLD_WIDTH: i32 = 0x600;
pub const WORLD_HEIGHT: i32 = 0x400;
pub const WORLD_DOT: i32 = 0x10000;
pub const FINE_TURN: i32 = 1024;

pub const WORLD_COLUMNS: usize = 192;
pub const WORLD_ROWS: usize = 128;
pub const WORLD_BIG_TILES: usize = 256;
pub const PARTY_TILES: u32 = 256;
pub const PARTY_MEMBER_TILES: usize = 32;
pub const PARTY_EXTRA_TILES: u32 = 352;
pub const NAME_TILES: u16 = 480;
pub const NAME_COLUMNS: u8 = 12;
pub const NAME_ROW_APART: u16 = 16;

pub const NOTHING_FOUND: i16 = -1;
pub const TRAIL_PLACES: usize = 16;
pub const REGIONS_WITH_SONG: usize = 11;
pub const WORLD_OVER_CLOUDS: u16 = 0x1F5;
pub const STORY_WORLD_FLAGS: usize = 0x1F0;
pub const STORY_WORLD_CLOSED: usize = 0x1F4;
pub const STORY_WORLD_SONG: usize = 0x1F5;

pub const WORLD_OBJECTS: usize = 1024;
pub const WORLD_KEPT_OBJECTS: usize = 4;
pub const WORLD_NUMBERS: usize = 17;

pub const GROUND_REPEATS: u8 = 0;
pub const GROUND_ENDS: u8 = 1;

pub const SHOW_1: u8 = 1;
pub const SHOW_2: u8 = 2;
pub const SHOW_3: u8 = 4;
pub const SHOW_SPRITES: u8 = 16;
pub const SHOW_BACKDROP: u8 = 32;

pub const LAYER_1: usize = 0;
pub const LAYER_2: usize = 1;
pub const LAYER_3: usize = 2;
pub const LAYER_SPRITES: usize = 4;
pub const LAYER_BACKDROP: usize = 5;
pub const LAYERS: usize = 4;

// Epoch status bits and travel constants (`world_craft.h`, `world_people.h`).
pub const EPOCH_VISIT_ASKED: u8 = 0x04;
pub const EPOCH_PLACE_BELOW: u8 = 0x08;
pub const EPOCH_IN_TIME: u8 = 0x10;
pub const EPOCH_CAN_FLY: u8 = 0x20;
pub const EPOCH_UNDER_WAY: u8 = 0x40;
pub const EPOCH_THERE: u8 = 0x80;
pub const NO_TIME_CHOSEN: u16 = 0;
pub const STAY_IN_THIS_TIME: u16 = 0xFFFF;
pub const PICTURE_EPOCH_ON_GROUND_PLAIN: u8 = 0x2D;

pub const SIGN_LOOK: u8 = 1;
pub const SIGN_ON_MARK: u8 = 2;
pub const ABOARD: u8 = 3;
pub const DACTYLS_COME_DOWN: u8 = 0x20;
pub const DACTYLS_UNDER_WAY: u8 = 0x40;
pub const DACTYLS_THERE: u8 = 0x80;

pub const NUMBER_WHICH: usize = 2;
pub const NUMBER_STEPS: usize = 4;

pub const DACTYL_RISE_FRAMES: u16 = 48;
pub const DACTYL_SINK_FRAMES: u16 = 49;
pub const DACTYL_HEIGHT: u16 = 24;
pub const PICTURE_DACTYL_ON_GROUND: u8 = 0x24;

pub const DEPTH_ON_GROUND: u8 = 2;
pub const DEPTH_IN_AIR: u8 = 3;

pub const GROUND_NO_WALKING: u8 = 3;
pub const GROUND_MARKED: u8 = 4;
pub const GROUND_NO_LANDING: u8 = 7;

pub const COLOUR_LINES: usize = 16;
pub const LINE_COLOURS: usize = 16;
pub const FADE_STEPS: u8 = 32;

pub const LINE_CHANNELS: usize = 4;
pub const LINE_CHANNEL_1: usize = 0;
pub const LINE_CHANNEL_2: usize = 1;
pub const LINE_CHANNEL_LAYER_1: usize = 2;
pub const LINE_CHANNEL_LAYER_3: usize = 3;

pub const DIAL_GROUND_SIDE: usize = 32;
pub const DIAL_GROUND_TILES: usize = 32;
pub const ERAS: usize = 7;
pub const ERA_MAP_TURN_STEPS: usize = 32;
pub const DIAL_MIDDLE_X: f32 = 0x84 as f32;
pub const DIAL_MIDDLE_Y: f32 = 0x70 as f32;

pub const WORLD_PART_TILES: usize = 128;
pub const WORLD_SPRITE_PARTS: usize = 4;
pub const WORLD_TILE_PARTS: usize = 7;
pub const NO_BLOCK: u8 = 0x80;
pub const BLOCK_CHARACTERS: usize = 0;
pub const BLOCK_MOVING_SPRITES: usize = 1;
pub const BLOCK_LATE_SPRITES: usize = 3;
pub const COLOURS_OF_CHARACTERS: usize = 0;
pub const COLOURS_LATE: usize = 3;
pub const COLOURS_SHARED: usize = 18;
pub const FIXED_COLOUR_LINES: usize = 3;
pub const LONG_LAYER_3_COLUMNS: usize = 256;
pub const LAYER_3_ROWS: usize = 32;
pub const LAYER_3_COLUMNS: usize = 64;
pub const WIDE_CLOUDS_COLUMNS: usize = 96;
pub const WIDE_CLOUDS_ROWS: usize = 128;
pub const EXIT_STARTS_SCRIPT: u16 = 0x1FF;
pub const WORLD_PICTURES: usize = 166;
pub const PICTURE_ERA_PARTY: usize = WORLD_PICTURES;
pub const PICTURE_ERA_CRAFT: usize = PICTURE_ERA_PARTY + 1;
pub const PICTURE_PLACE_NAME: usize = PICTURE_ERA_PARTY + 2;
pub const PICTURE_SCRIPTS: usize = WORLD_PICTURES + 3;

pub const LIST_EXITS: u8 = 0;

// AskedKind (`world_map.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum AskedKind {
    #[default]
    Nothing = 0,
    Tiles = 1,
    Layer3 = 2,
    Sprites = 3,
    BlockPattern = 4,
}

impl AskedKind {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Nothing),
            1 => Some(Self::Tiles),
            2 => Some(Self::Layer3),
            3 => Some(Self::Sprites),
            4 => Some(Self::BlockPattern),
            _ => None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// `WorldMainState` (`world_map.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldMainState {
    #[default]
    Begins = 0,
    Walks = 1,
    Leaves = 2,
    Enters = 3,
    Rests = 4,
    OpensMenu = 5,
    OpensEraMap = 6,
    Scene = 7,
    OpensDial = 8,
    OpensExchange = 9,
}

impl WorldMainState {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Begins),
            1 => Some(Self::Walks),
            2 => Some(Self::Leaves),
            3 => Some(Self::Enters),
            4 => Some(Self::Rests),
            5 => Some(Self::OpensMenu),
            6 => Some(Self::OpensEraMap),
            7 => Some(Self::Scene),
            8 => Some(Self::OpensDial),
            9 => Some(Self::OpensExchange),
            _ => None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Whose screen it is (`world_map.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldShown {
    #[default]
    World = 0,
    Dial = 1,
    EraMap = 2,
}

/// `WorldWay` (`world_objects.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldWay {
    #[default]
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
}

impl WorldWay {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Up),
            1 => Some(Self::Down),
            2 => Some(Self::Left),
            3 => Some(Self::Right),
            _ => None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// `WorldTravelBy` (`world_people.h`), stored in `Game.travel.by`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldTravelBy {
    #[default]
    Foot = 0,
    Nothing = 1,
    Epoch = 2,
    Dactyls = 3,
    GettingOn = 4,
    GettingOff = 5,
}

impl WorldTravelBy {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Foot),
            1 => Some(Self::Nothing),
            2 => Some(Self::Epoch),
            3 => Some(Self::Dactyls),
            4 => Some(Self::GettingOn),
            5 => Some(Self::GettingOff),
            _ => None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// `WorldGuidance` (`world_people.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldGuidance {
    #[default]
    LedByPad = 0,
    LedByScript = 1,
}

impl WorldGuidance {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::LedByPad),
            1 => Some(Self::LedByScript),
            _ => None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// `EpochState` (`world_craft.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum EpochState {
    #[default]
    Begins = 0,
    Stands = 1,
    TakesOff = 2,
    Hovers = 3,
    Flies = 4,
    Lands = 5,
    GoesInTime = 6,
    Comes = 7,
    WaitsExit = 8,
}

impl EpochState {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Begins),
            1 => Some(Self::Stands),
            2 => Some(Self::TakesOff),
            3 => Some(Self::Hovers),
            4 => Some(Self::Flies),
            5 => Some(Self::Lands),
            6 => Some(Self::GoesInTime),
            7 => Some(Self::Comes),
            8 => Some(Self::WaitsExit),
            _ => None,
        }
    }
}

/// `WorldLinesKind` (`world_effects.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldLinesKind {
    #[default]
    None = 0,
    Window1 = 1,
    Window2 = 2,
    Wipe = 3,
    LightList = 4,
    GroundLight = 5,
    Noise1 = 6,
    Noise2 = 7,
    Sway = 8,
    Heave1 = 9,
    Heave2 = 10,
    Wave3 = 11,
    Interlace3 = 12,
}

impl WorldLinesKind {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Window1,
            2 => Self::Window2,
            3 => Self::Wipe,
            4 => Self::LightList,
            5 => Self::GroundLight,
            6 => Self::Noise1,
            7 => Self::Noise2,
            8 => Self::Sway,
            9 => Self::Heave1,
            10 => Self::Heave2,
            11 => Self::Wave3,
            12 => Self::Interlace3,
            _ => Self::None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// One pending world sound order (`world/music.c WorldOrderSound`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldSoundOrder {
    pub command: u8,
    pub song: u8,
    pub volume: u8,
    pub balance: u8,
    pub rank: u8,
}

/// `WorldScriptGoes` (`world_scripts.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptGoes {
    GoesOn,
    Waits,
    Jumped,
    Over,
}

/// `WorldPlaneLayers` (`world_map.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorldPlaneLayers {
    #[default]
    Layer1Over2,
    Layer2Alone,
}

/// The dial's needle state (`world_craft.h`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldDial {
    pub era: u8,
    pub goes_to: u8,
    pub angle: i16,
    pub goal: i16,
    pub speed: i8,
    pub touched: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldTiltedGround {
    pub on: bool,
    pub angle: i16,
    pub size: i16,
    pub tilt: u8,
    pub near: f32,
    pub far: f32,
    pub x: f32,
    pub y: f32,
    pub ahead_x: f32,
    pub ahead_y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldFade {
    pub on: bool,
    pub frames_a_step: u8,
    pub frames: u8,
    pub step: u8,
    pub from: [u16; LINE_COLOURS],
    pub to: [u16; LINE_COLOURS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldLineChannel {
    pub kind: u8,
    pub shown: bool,
    pub round: crate::video::picture::WindowRound,
    pub phase: i16,
    pub strength: i16,
}

impl Default for WorldLineChannel {
    fn default() -> Self {
        Self {
            kind: 0,
            shown: false,
            round: crate::video::picture::WindowRound {
                form: RoundForm::Circle,
                x: 0,
                y: 0,
                radius: 0,
                length: 0,
            },
            phase: 0,
            strength: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldLayer {
    pub x: u16,
    pub y: u16,
}

/// `WorldMap` (`world_map.h`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldMap {
    pub number: u8,
    pub main_state: WorldMainState,
    pub layers: [WorldLayer; 2],
    pub map: [[[u8; WORLD_BIG_COLUMNS]; WORLD_BIG_ROWS]; 2],
    pub colours: [u16; 256],

    pub exits: [WorldExit; WORLD_MOST_EXITS],
    pub events: [WorldEvent; WORLD_MOST_EVENTS],
    pub marks: [WorldMark; WORLD_MOST_MARKS],
    pub exit_found: i16,
    pub event_found: i16,
    pub mark_found: i16,
    pub mark_value: u8,
    pub place_name: u8,
    pub place_name_again: bool,

    pub walker_scripts: [u16; PARTY],
    pub other_script: u16,
    pub event_over: bool,
    pub trail: [Spot; TRAIL_PLACES],
    pub trail_at: u8,
    pub frames_idle: [u8; PARTY],
    pub moved_x: i16,
    pub moved_y: i16,
    pub epoch_is_up: bool,
    pub dactyl_is_up: bool,

    pub mark: u8,
    pub frames_still: u8,
    pub answer: u8,
    pub region_songs: [u8; REGIONS_WITH_SONG],
    pub party_kept: [u8; PARTY],
    pub chance_place: u8,

    pub asked_kind: u8,
    pub asked: u8,
    pub asked_colours: u8,
}

impl Default for WorldMap {
    fn default() -> Self {
        Self {
            number: 0,
            main_state: WorldMainState::Begins,
            layers: [WorldLayer::default(); 2],
            map: [[[0u8; WORLD_BIG_COLUMNS]; WORLD_BIG_ROWS]; 2],
            colours: [0; 256],
            exits: std::array::from_fn(|_| WorldExit::default()),
            events: std::array::from_fn(|_| WorldEvent::default()),
            marks: std::array::from_fn(|_| WorldMark::default()),
            exit_found: NOTHING_FOUND,
            event_found: NOTHING_FOUND,
            mark_found: NOTHING_FOUND,
            mark_value: 0,
            place_name: 0,
            place_name_again: false,
            walker_scripts: [0xFFFF; PARTY],
            other_script: 0xFFFF,
            event_over: false,
            trail: [Spot::default(); TRAIL_PLACES],
            trail_at: 0,
            frames_idle: [0; PARTY],
            moved_x: 0,
            moved_y: 0,
            epoch_is_up: false,
            dactyl_is_up: false,
            mark: 0,
            frames_still: 0,
            answer: 0,
            region_songs: [0; REGIONS_WITH_SONG],
            party_kept: [0; PARTY],
            chance_place: 0,
            asked_kind: 0,
            asked: 0,
            asked_colours: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldGround {
    pub above_left: u8,
    pub above_right: u8,
    pub left: u8,
    pub right: u8,
}

impl WorldGround {
    #[must_use]
    pub const fn any(self) -> u8 {
        self.above_left | self.above_right | self.left | self.right
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldWalk {
    pub way: u8,
    pub old_way: u8,
    pub moves: bool,
    pub across_first: bool,
    pub legs: u8,
    pub target_x: i16,
    pub target_y: i16,
}

/// `WorldObject` (`world_objects.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldObject {
    pub kind: u8,
    pub state: u8,
    pub frames: u16,

    pub step: u16,
    pub back: u16,
    pub wait: u8,
    pub command_state: u8,
    pub goal: i16,
    pub numbers: [u8; WORLD_NUMBERS],

    pub picture_step: u16,
    pub picture_left: u8,
    pub stopped: bool,
    pub on_map: bool,
    pub in_front: bool,
    pub unsorted: bool,
    pub large: bool,
    pub palette: u8,
    pub depth: u8,
    pub tile: u16,

    pub x: i32,
    pub y: i32,
    pub x_speed: i32,
    pub y_speed: i32,
    pub walk: WorldWalk,
}

impl Default for WorldObject {
    fn default() -> Self {
        Self {
            kind: 0,
            state: 0,
            frames: 0,
            step: 0,
            back: 0,
            wait: 0,
            command_state: 0,
            goal: 0,
            numbers: [0; WORLD_NUMBERS],
            picture_step: 0,
            picture_left: 0,
            stopped: false,
            on_map: false,
            in_front: false,
            unsorted: false,
            large: false,
            palette: 0,
            depth: 0,
            tile: 0,
            x: 0,
            y: 0,
            x_speed: 0,
            y_speed: 0,
            walk: WorldWalk::default(),
        }
    }
}

/// `WorldBox` (`world_objects.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldBox {
    pub left: u16,
    pub right: u16,
    pub up: u16,
    pub down: u16,
}

pub const WORLD_CRAFT_BOX: WorldBox = WorldBox {
    left: 8,
    right: 8,
    up: 8,
    down: 8,
};

/// `WorldExactPlace` (`world_people.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldExactPlace {
    pub x: i32,
    pub y: i32,
}

/// A picture that an object asked to be shown this frame (`sprites.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShownPicture {
    pub order: u8,
    pub height: i32,
    pub x: i16,
    pub y: i16,
    pub x_part: u8,
    pub y_part: u8,
    pub on_map: bool,
    pub large: bool,
    pub palette: u8,
    pub depth: u8,
    pub tile: u16,
    pub picture: u16,
    pub parts: u16,
}

/// What `map_keep.c` keeps of the picture while another screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptScreen {
    pub colours: [u16; 256],
    pub mode: u8,
    pub main: u8,
    pub sub: u8,
    pub mosaic: [u8; LAYERS],
    pub layer_3_x: i16,
    pub layer_3_y: i16,
    pub window: [crate::video::picture::Window; 2],
    pub window_use: [u8; 6],
    pub window_main: u8,
    pub window_sub: u8,
    pub math_subtract: bool,
    pub math_half: bool,
    pub math_with_sub: bool,
    pub math_layers: u8,
    pub math_black: i32,
    pub math_off: i32,
    pub fixed_colour: u16,
}

impl Default for KeptScreen {
    fn default() -> Self {
        Self {
            colours: [0; 256],
            mode: 0,
            main: 0,
            sub: 0,
            mosaic: [0; LAYERS],
            layer_3_x: 0,
            layer_3_y: 0,
            window: [
                crate::video::picture::Window { left: 1, right: 0 },
                crate::video::picture::Window { left: 1, right: 0 },
            ],
            window_use: [0; 6],
            window_main: 0,
            window_sub: 0,
            math_subtract: false,
            math_half: false,
            math_with_sub: false,
            math_layers: 0,
            math_black: 0,
            math_off: 0,
            fixed_colour: 0,
        }
    }
}

/// All mutable world state: the C native game's `world/*.c` globals.
#[derive(Clone, Debug)]
pub struct WorldState {
    pub world_shown: WorldShown,
    pub world_map: WorldMap,
    pub world_objects: [WorldObject; WORLD_OBJECTS],
    /// Index into `world_objects` of the object whose turn it is.
    pub world_running: Option<usize>,

    pub world_line_channels: [WorldLineChannel; LINE_CHANNELS],
    pub world_fades: [WorldFade; COLOUR_LINES],
    pub world_dial: WorldDial,
    pub world_tilted_ground: WorldTiltedGround,
    pub world_epoch_part: Spot,
    pub world_wings_exact: [WorldExactPlace; PARTY - 1],

    pub fields_on: u16,
    pub waves: [[i32; 128 + 224]; 2],
    pub screen_fades: u8,
    pub world_event_flags: [u8; 16],
    pub ground_light: [u8; 224],
    pub sound_order: Option<WorldSoundOrder>,

    pub kept_objects: [WorldObject; WORLD_OBJECTS],
    pub kept_screen: KeptScreen,
    pub kept_lines: [WorldLineChannel; LINE_CHANNELS],
    pub kept_fades: [WorldFade; COLOUR_LINES],
    pub kept_ground: WorldTiltedGround,
    pub kept_mark: u8,

    pub shown: Vec<ShownPicture>,
    pub shown_count: usize,
    pub sprites_used: usize,

    // VideoResources arena IDs (`map_load.c`, `map_draw.c`, `epoch_dial_graphics.c`, `era_map.c`).
    pub world_ground_tiles: TileSetId,
    pub world_layer_3_tiles: TileSetId,
    pub world_sprite_tiles: TileSetId,
    pub world_layer_maps: [TileMapId; 2],
    pub world_layer_3_map: TileMapId,
    pub world_long_layer_3_map: TileMapId,
    pub world_layer_3_is_long: bool,
    pub world_wide_clouds_set: TileSetId,
    pub world_wide_clouds_map: TileMapId,
    pub world_plane_tiles: TileSetId,
    pub world_plane_map: TileMapId,
    pub world_dial_sprite_tiles: TileSetId,
    pub world_dial_ground_tiles: TileSetId,
    pub world_dial_ground_map: TileMapId,
    pub world_era_sprite_tiles: TileSetId,
    resources_ready: bool,
}

impl Default for WorldState {
    fn default() -> Self {
        Self {
            world_shown: WorldShown::World,
            world_map: WorldMap::default(),
            world_objects: std::array::from_fn(|_| WorldObject::default()),
            world_running: None,
            world_line_channels: [WorldLineChannel::default(); LINE_CHANNELS],
            world_fades: [WorldFade::default(); COLOUR_LINES],
            world_dial: WorldDial::default(),
            world_tilted_ground: WorldTiltedGround::default(),
            world_epoch_part: Spot::default(),
            world_wings_exact: [WorldExactPlace::default(); PARTY - 1],
            fields_on: 0,
            waves: [[0; 128 + 224]; 2],
            screen_fades: 0,
            world_event_flags: [0; 16],
            ground_light: [0; 224],
            sound_order: None,
            kept_objects: std::array::from_fn(|_| WorldObject::default()),
            kept_screen: KeptScreen::default(),
            kept_lines: [WorldLineChannel::default(); LINE_CHANNELS],
            kept_fades: [WorldFade::default(); COLOUR_LINES],
            kept_ground: WorldTiltedGround::default(),
            kept_mark: 0,
            shown: vec![ShownPicture::default(); 2 * WORLD_OBJECTS],
            shown_count: 0,
            sprites_used: 0,
            world_ground_tiles: TileSetId::default(),
            world_layer_3_tiles: TileSetId::default(),
            world_sprite_tiles: TileSetId::default(),
            world_layer_maps: [TileMapId::default(); 2],
            world_layer_3_map: TileMapId::default(),
            world_long_layer_3_map: TileMapId::default(),
            world_layer_3_is_long: false,
            world_wide_clouds_set: TileSetId::default(),
            world_wide_clouds_map: TileMapId::default(),
            world_plane_tiles: TileSetId::default(),
            world_plane_map: TileMapId::default(),
            world_dial_sprite_tiles: TileSetId::default(),
            world_dial_ground_tiles: TileSetId::default(),
            world_dial_ground_map: TileMapId::default(),
            world_era_sprite_tiles: TileSetId::default(),
            resources_ready: false,
        }
    }
}

impl WorldState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates the world tile sets and maps in the `VideoResources` arena,
    /// once. Safe to call before every use: the second call does nothing.
    pub fn init_resources(&mut self, resources: &mut VideoResources) {
        if self.resources_ready {
            return;
        }
        self.world_ground_tiles = resources.add_tile_set(16, 1024);
        self.world_layer_3_tiles = resources.add_tile_set(4, 256);
        self.world_sprite_tiles = resources.add_tile_set(16, 512);
        self.world_layer_maps = [
            resources.add_tile_map(WORLD_COLUMNS as u16, WORLD_ROWS as u16),
            resources.add_tile_map(WORLD_COLUMNS as u16, WORLD_ROWS as u16),
        ];
        self.world_layer_3_map = resources.add_tile_map(64, 32);
        self.world_long_layer_3_map = resources.add_tile_map(256, 32);
        self.world_wide_clouds_set = resources.add_tile_set(16, 12288);
        self.world_wide_clouds_map = resources.add_tile_map(96, 128);
        self.world_plane_tiles = resources.add_tile_set(256, 4096);
        self.world_plane_map = resources.add_tile_map(WORLD_COLUMNS as u16, WORLD_ROWS as u16);
        self.world_dial_sprite_tiles = resources.add_tile_set(16, 512);
        self.world_dial_ground_tiles = resources.add_tile_set(256, 256);
        self.world_dial_ground_map = resources.add_tile_map(32, 32);
        self.world_era_sprite_tiles = resources.add_tile_set(16, 512);
        self.resources_ready = true;
    }

    #[must_use]
    pub fn resources_ready(&self) -> bool {
        self.resources_ready
    }

    #[must_use]
    pub fn running_object(&self) -> WorldObject {
        self.world_running
            .and_then(|index| self.world_objects.get(index).copied())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn object(&self, index: usize) -> Option<&WorldObject> {
        self.world_objects.get(index)
    }

    #[must_use]
    pub fn object_mut(&mut self, index: usize) -> Option<&mut WorldObject> {
        self.world_objects.get_mut(index)
    }

    /// `WorldFillFreeSlot`: takes the next free place behind `from`, copying
    /// place, picture, look and numbers from the object that is running.
    pub fn fill_place(&mut self, from: usize, kind: WorldObjectKind) -> Option<usize> {
        let running = self.running_object();
        let index = self
            .world_objects
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, object)| object.kind == WorldObjectKind::None as u8)
            .map(|(index, _)| index)?;
        let mut object = running;
        object.kind = kind as u8;
        object.state = 0;
        object.frames = 0;
        self.world_objects[index] = object;
        Some(index)
    }

    pub fn clear_objects(&mut self) {
        self.world_objects = std::array::from_fn(|_| WorldObject::default());
        self.world_running = None;
    }

    /// `world_event_flags`: the world's copy of the sixteen story bytes,
    /// copied from the story when the map opens and written back when the
    /// party leaves it.
    #[must_use]
    pub fn event_flags(world: &WorldState) -> &[u8] {
        &world.world_event_flags
    }

    pub fn event_flags_mut(world: &mut WorldState) -> &mut [u8] {
        &mut world.world_event_flags
    }

    #[must_use]
    pub fn record<'a>(&self, tables: &'a crate::world::tables::WorldTables<'_>) -> Option<&'a WorldRecord> {
        tables.world_records.get(usize::from(self.world_map.number))
    }

    #[must_use]
    pub fn is_world(&self, place: u16) -> bool {
        u16::from(self.world_map.number) == place.wrapping_sub(FIRST_WORLD)
    }
}

// Conversion helpers for script opcodes that are stored as bytes.
#[must_use]
pub const fn object_kind_from_u8(value: u8) -> Option<WorldObjectKind> {
    match value {
        0 => Some(WorldObjectKind::None),
        1 => Some(WorldObjectKind::Script),
        2 => Some(WorldObjectKind::Music),
        3 => Some(WorldObjectKind::Travel),
        4 => Some(WorldObjectKind::PlaceWatch),
        5 => Some(WorldObjectKind::PlaceName),
        6 => Some(WorldObjectKind::Leader),
        7 => Some(WorldObjectKind::Follower),
        8 => Some(WorldObjectKind::Epoch),
        9 => Some(WorldObjectKind::EpochShadow),
        10 => Some(WorldObjectKind::AirPlaceWatch),
        11 => Some(WorldObjectKind::Dactyl),
        12 => Some(WorldObjectKind::DactylShadow),
        13 => Some(WorldObjectKind::WingDactyl),
        14 => Some(WorldObjectKind::WingShadow),
        15 => Some(WorldObjectKind::Layer3Drift),
        16 => Some(WorldObjectKind::Layer3WaveDrift),
        17 => Some(WorldObjectKind::Layer3Wave),
        18 => Some(WorldObjectKind::Layer3Slide),
        19 => Some(WorldObjectKind::Layer3Interlace),
        20 => Some(WorldObjectKind::Layer3SlideFast),
        21 => Some(WorldObjectKind::Layer1Creep),
        22 => Some(WorldObjectKind::FadeOut),
        23 => Some(WorldObjectKind::FadeIn),
        24 => Some(WorldObjectKind::IntoBlocks),
        25 => Some(WorldObjectKind::FromBlocks),
        26 => Some(WorldObjectKind::EraTurn),
        27 => Some(WorldObjectKind::EraParty),
        28 => Some(WorldObjectKind::EraCraft),
        29 => Some(WorldObjectKind::EraName),
        30 => Some(WorldObjectKind::Needle),
        31 => Some(WorldObjectKind::Ripple),
        32 => Some(WorldObjectKind::Sign),
        _ => None,
    }
}

#[must_use]
pub const fn routine_from_u8(value: u8) -> Option<WorldRoutine> {
    match value {
        0 => Some(WorldRoutine::AskTiles),
        1 => Some(WorldRoutine::AskLayer3),
        2 => Some(WorldRoutine::AskSprites),
        3 => Some(WorldRoutine::AskColours),
        4 => Some(WorldRoutine::MakeBlockPattern),
        5 => Some(WorldRoutine::KeepParty),
        6 => Some(WorldRoutine::FlagA),
        7 => Some(WorldRoutine::FlagB),
        8 => Some(WorldRoutine::AskFlag),
        9 => Some(WorldRoutine::ByteA),
        10 => Some(WorldRoutine::ByteB),
        11 => Some(WorldRoutine::StoryByte),
        12 => Some(WorldRoutine::AskStoryNumber),
        13 => Some(WorldRoutine::ClearShared),
        14 => Some(WorldRoutine::SongPlaying),
        15 => Some(WorldRoutine::KeepSongInBattle),
        16 => Some(WorldRoutine::ChangeSongInBattle),
        17 => Some(WorldRoutine::NoteLeftPlace),
        18 => Some(WorldRoutine::RegionSong),
        19 => Some(WorldRoutine::DrawWorldSmall),
        20 => Some(WorldRoutine::EraBackdrop),
        21 => Some(WorldRoutine::EraTileMap),
        22 => Some(WorldRoutine::PlaceBelow),
        23 => Some(WorldRoutine::PlaceBelowAtSpot),
        24 => Some(WorldRoutine::PickSpeed),
        25 => Some(WorldRoutine::IsOnScreen),
        26 => Some(WorldRoutine::SpeedUpDown),
        27 => Some(WorldRoutine::NudgeRight),
        28 => Some(WorldRoutine::PlaceInFirstSquare),
        29 => Some(WorldRoutine::PlaceInSecondSquare),
        30 => Some(WorldRoutine::PlaceInView),
        31 => Some(WorldRoutine::SpeedUpBySlot),
        32 => Some(WorldRoutine::PlaceOnRim),
        33 => Some(WorldRoutine::DriftFaster),
        34 => Some(WorldRoutine::StartWindow1),
        35 => Some(WorldRoutine::StartWindow2),
        36 => Some(WorldRoutine::Circle),
        37 => Some(WorldRoutine::SecondCircle),
        38 => Some(WorldRoutine::FlatCircle1),
        39 => Some(WorldRoutine::FlatCircle2),
        40 => Some(WorldRoutine::LongCircle1),
        41 => Some(WorldRoutine::LongCircle2),
        42 => Some(WorldRoutine::NoiseStart),
        43 => Some(WorldRoutine::NoiseMove),
        44 => Some(WorldRoutine::NoiseShow),
        45 => Some(WorldRoutine::NoiseRest),
        46 => Some(WorldRoutine::SwayStart),
        47 => Some(WorldRoutine::SwayMove),
        48 => Some(WorldRoutine::HeaveStart),
        49 => Some(WorldRoutine::HeaveMove),
        50 => Some(WorldRoutine::LightStart),
        51 => Some(WorldRoutine::LightMove),
        52 => Some(WorldRoutine::GroundLightStart),
        53 => Some(WorldRoutine::GroundLightMove),
        54 => Some(WorldRoutine::WipeStart),
        55 => Some(WorldRoutine::WipeStep),
        56 => Some(WorldRoutine::Layer1HeaveStart),
        57 => Some(WorldRoutine::Layer1HeaveMove),
        58 => Some(WorldRoutine::GroundStart),
        59 => Some(WorldRoutine::GroundDraw),
        60 => Some(WorldRoutine::GroundTurn),
        61 => Some(WorldRoutine::EpochShowWay),
        62 => Some(WorldRoutine::EpochLeapAhead),
        _ => None,
    }
}

#[must_use]
pub const fn engine_script_from_u8(value: u8) -> Option<WorldEngineScript> {
    match value {
        0 => Some(WorldEngineScript::FadeOut),
        1 => Some(WorldEngineScript::FadeIn),
        2 => Some(WorldEngineScript::BlocksOut),
        3 => Some(WorldEngineScript::BlocksIn),
        4 => Some(WorldEngineScript::EpochFirstFound),
        5 => Some(WorldEngineScript::EpochToItsPlace),
        6 => Some(WorldEngineScript::EpochLeaves),
        7 => Some(WorldEngineScript::EpochArrives),
        8 => Some(WorldEngineScript::EpochVisit),
        9 => Some(WorldEngineScript::EraIn),
        10 => Some(WorldEngineScript::EraOut),
        11 => Some(WorldEngineScript::EraMarks),
        12 => Some(WorldEngineScript::DialLeave),
        13 => Some(WorldEngineScript::DialHand),
        14 => Some(WorldEngineScript::DialColours),
        15 => Some(WorldEngineScript::DialIn),
        _ => None,
    }
}

#[must_use]
pub const fn world_value_from_u8(value: u8) -> Option<WorldValue> {
    match value {
        0 => Some(WorldValue::Number),
        17 => Some(WorldValue::X),
        18 => Some(WorldValue::Y),
        19 => Some(WorldValue::Tile),
        20 => Some(WorldValue::InFront),
        21 => Some(WorldValue::Unsorted),
        22 => Some(WorldValue::Large),
        23 => Some(WorldValue::OnMap),
        24 => Some(WorldValue::Stopped),
        25 => Some(WorldValue::Way),
        26 => Some(WorldValue::TravelBy),
        27 => Some(WorldValue::TravelByBefore),
        28 => Some(WorldValue::Craft),
        29 => Some(WorldValue::ChosenTime),
        30 => Some(WorldValue::EpochStatus),
        31 => Some(WorldValue::EpochX),
        32 => Some(WorldValue::EpochY),
        33 => Some(WorldValue::WorldOfEpoch),
        34 => Some(WorldValue::DactylStatus),
        35 => Some(WorldValue::AirPlaceX),
        36 => Some(WorldValue::AirPlaceY),
        37 => Some(WorldValue::Place),
        38 => Some(WorldValue::PlaceX),
        39 => Some(WorldValue::PlaceY),
        40 => Some(WorldValue::PartyWay),
        41 => Some(WorldValue::PartyMember),
        42 => Some(WorldValue::PartyMember),
        43 => Some(WorldValue::PartyMember),
        44 => Some(WorldValue::PartyMemberEnd),
        45 => Some(WorldValue::MainState),
        46 => Some(WorldValue::EventOver),
        47 => Some(WorldValue::PlaceName),
        48 => Some(WorldValue::Still),
        49 => Some(WorldValue::Mark),
        50 => Some(WorldValue::Chance),
        51 => Some(WorldValue::Buttons),
        52 => Some(WorldValue::OtherButtons),
        53 => Some(WorldValue::MovedX),
        54 => Some(WorldValue::MovedY),
        55 => Some(WorldValue::Layer1Column),
        56 => Some(WorldValue::Layer2Column),
        57 => Some(WorldValue::Layer1Row),
        58 => Some(WorldValue::Layer2Row),
        59 => Some(WorldValue::StoryPoint),
        60 => Some(WorldValue::RegionSong),
        61..=70 => Some(WorldValue::RegionSong),
        71 => Some(WorldValue::RegionSongEnd),
        72..=86 => Some(WorldValue::EventFlagsEnd),
        87 => Some(WorldValue::EventFlagsEnd),
        88..=90 => Some(WorldValue::ColourEnd),
        91 => Some(WorldValue::ColourEnd),
        92 => Some(WorldValue::Main),
        93 => Some(WorldValue::Sub),
        94 => Some(WorldValue::WindowAll),
        95 => Some(WorldValue::WindowUse1),
        96 => Some(WorldValue::WindowUse2),
        97 => Some(WorldValue::WindowUse3),
        98 => Some(WorldValue::WindowUseSprites),
        99 => Some(WorldValue::WindowUseColour),
        100 => Some(WorldValue::WindowJoinColour),
        101 => Some(WorldValue::WindowMain),
        102 => Some(WorldValue::WindowSub),
        103 => Some(WorldValue::MathsOff),
        104 => Some(WorldValue::MathsWithSub),
        105 => Some(WorldValue::MathsSubtract),
        106 => Some(WorldValue::MathsHalf),
        107 => Some(WorldValue::MathsLayers),
        108 => Some(WorldValue::FixedRed),
        109 => Some(WorldValue::FixedGreen),
        110 => Some(WorldValue::FixedBlue),
        111 => Some(WorldValue::Lines1),
        112 => Some(WorldValue::Lines2),
        113 => Some(WorldValue::GroundTilt),
        114 => Some(WorldValue::GroundSize),
        115 => Some(WorldValue::GroundX),
        116 => Some(WorldValue::GroundY),
        _ => None,
    }
}

/// Push a value into a `LineValues` table with bounds checks.
pub fn line_set(lines: &mut LineValues<'_>, line: i32, value: i32) {
    lines.set(line, value);
}

pub fn ground_index(row: i32) -> usize {
    (row - LINES_FIRST) as usize
}

pub fn line_index(row: i32) -> usize {
    (row - LINES_FIRST) as usize
}

pub fn cell_dummy() -> Cell {
    Cell::default()
}

/// Borrow the world's picture as C does through its global (`picture`).
pub fn picture_layer_tiles(
    picture: &Picture,
    layer: usize,
    set: TileSetId,
) -> Option<TileSetId> {
    let _ = (picture, layer, set);
    Some(set)
}

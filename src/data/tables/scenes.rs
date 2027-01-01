//! Scene tables: `scene_core`, `scene_title`, `scene_turning`, `scene_future`,
//! `scene_whirl`, `scene_craft`, `scene_flight`, `scene_staff` and `scene_race`.

use super::super::format::{Data, DataError};
use super::{Cell, Tile, byte_rows, read_bool, record, rows};
pub use super::enums::SceneRoutine;

// ---- scene_core_tables.h ----

pub const TURN: usize = 1024;
pub const HALF_TURN: usize = TURN / 2;
pub const QUARTER_TURN: usize = TURN / 4;
pub const LETTER_FIRST: u8 = b'A';
pub const LETTERS_OF_SPRITES: usize = 32;
pub const SCENE_DIGITS: usize = 5;
pub const SCENE_SCRIPTS: usize = 38;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SceneCommandKind {
    #[default]
    Set = 0,
    Add = 1,
    SetFrom = 2,
    AddFrom = 3,
    Loop = 4,
    LoopFrames = 5,
    Run = 6,
    FrameTask = 7,
    NoFrameTask = 8,
    BlankTask = 9,
    NoBlankTask = 10,
    Put = 11,
    OtherWord = 12,
    OtherScript = 13,
    Screen = 14,
    Call = 15,
    Return = 16,
    WaitMark = 17,
    Sound = 18,
    FrameEnds = 19,
    GoOnNextFrame = 20,
    GoOn = 21,
    SceneEnds = 22,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SceneNumber {
    #[default]
    FlyerRests = 0,
    LightsStay = 1,
    MosaicFrames = 2,
    Work = 3,
    WhirlMoves = 4,
    Mosaic = 5,
    FlyerTiles = 6,
    NamesPlace = 7,
    Sway = 8,
    Leaving = 9,
    LateLineFrames = 10,
    LargeFlyer = 11,
    NamesPause = 12,
    NamesTime = 13,
    NamesFramesLeft = 14,
    NamesToCome = 15,
    CompanionsLeave = 16,
    ReadyPicture = 17,
    Wipe = 18,
    Scene = 19,
    Music = 20,
    Lines = 21,
    Light = 22,
    FadeFrames = 23,
    CanPause = 24,
    NoRestart = 25,
    ColoursFirst = 26,
    ColoursSpeed = 27,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SceneScreen {
    #[default]
    PlaneGoesOn = 0,
    SpriteWindows = 1,
    WindowLeft = 2,
    WindowRight = 3,
    Shown = 4,
    Sub = 5,
    Cut = 6,
    Maths = 7,
    TwoPriorities = 8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SceneScript {
    #[default]
    Title = 0,
    TitleStands = 1,
    Turning = 2,
    TurningStars = 3,
    TurningNext = 4,
    TurningLast = 5,
    Future = 6,
    FutureOther = 7,
    WhirlPattern = 8,
    WhirlWindows = 9,
    WhirlMoves = 10,
    Warp = 14,
    WarpGround = 15,
    WarpShort = 16,
    WarpGroundShort = 17,
    CraftView = 18,
    Craft = 19,
    RaceView = 20,
    RaceStart = 21,
    RaceOpeningOne = 22,
    RaceOpeningTwo = 23,
    RaceWatchedOne = 24,
    RaceWatchedTwo = 25,
    RaceWatchedRoad = 26,
    RaceWon = 27,
    RaceLost = 28,
    FlightReady = 29,
    FlightReadyFlyer = 30,
    FlightCircle = 31,
    FlightCircleFlyer = 32,
    Flight = 33,
    FlightFlyer = 34,
    FlightLast = 35,
    Roll = 36,
    RollOver = 37,
}

pub const SCENE_ROUTINES: usize = 160;

impl SceneCommandKind {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Set),
            1 => Some(Self::Add),
            2 => Some(Self::SetFrom),
            3 => Some(Self::AddFrom),
            4 => Some(Self::Loop),
            5 => Some(Self::LoopFrames),
            6 => Some(Self::Run),
            7 => Some(Self::FrameTask),
            8 => Some(Self::NoFrameTask),
            9 => Some(Self::BlankTask),
            10 => Some(Self::NoBlankTask),
            11 => Some(Self::Put),
            12 => Some(Self::OtherWord),
            13 => Some(Self::OtherScript),
            14 => Some(Self::Screen),
            15 => Some(Self::Call),
            16 => Some(Self::Return),
            17 => Some(Self::WaitMark),
            18 => Some(Self::Sound),
            19 => Some(Self::FrameEnds),
            20 => Some(Self::GoOnNextFrame),
            21 => Some(Self::GoOn),
            22 => Some(Self::SceneEnds),
            _ => None,
        }
    }
}

impl SceneNumber {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::FlyerRests),
            1 => Some(Self::LightsStay),
            2 => Some(Self::MosaicFrames),
            3 => Some(Self::Work),
            4 => Some(Self::WhirlMoves),
            5 => Some(Self::Mosaic),
            6 => Some(Self::FlyerTiles),
            7 => Some(Self::NamesPlace),
            8 => Some(Self::Sway),
            9 => Some(Self::Leaving),
            10 => Some(Self::LateLineFrames),
            11 => Some(Self::LargeFlyer),
            12 => Some(Self::NamesPause),
            13 => Some(Self::NamesTime),
            14 => Some(Self::NamesFramesLeft),
            15 => Some(Self::NamesToCome),
            16 => Some(Self::CompanionsLeave),
            17 => Some(Self::ReadyPicture),
            18 => Some(Self::Wipe),
            19 => Some(Self::Scene),
            20 => Some(Self::Music),
            21 => Some(Self::Lines),
            22 => Some(Self::Light),
            23 => Some(Self::FadeFrames),
            24 => Some(Self::CanPause),
            25 => Some(Self::NoRestart),
            26 => Some(Self::ColoursFirst),
            27 => Some(Self::ColoursSpeed),
            _ => None,
        }
    }
}

impl SceneScreen {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::PlaneGoesOn),
            1 => Some(Self::SpriteWindows),
            2 => Some(Self::WindowLeft),
            3 => Some(Self::WindowRight),
            4 => Some(Self::Shown),
            5 => Some(Self::Sub),
            6 => Some(Self::Cut),
            7 => Some(Self::Maths),
            8 => Some(Self::TwoPriorities),
            _ => None,
        }
    }
}

impl SceneScript {
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneCommand {
    pub does: u8,
    pub word: u8,
    pub value: i16,
    pub to: u16,
}

record!(SceneCommand, 6, r => {
    let does = r.u8()?;
    let word = r.u8()?;
    let value = r.i16()?;
    let to = r.u16()?;
    SceneCommand { does, word, value, to }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScenePart {
    pub x: i16,
    pub y: i16,
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub hflip: bool,
    pub vflip: bool,
    pub large: bool,
    pub rest: u8,
}

record!(ScenePart, 12, r => {
    let x = r.i16()?;
    let y = r.i16()?;
    let tile = r.u16()?;
    let palette = r.u8()?;
    let priority = r.u8()?;
    let hflip = read_bool(r)?;
    let vflip = read_bool(r)?;
    let large = read_bool(r)?;
    let rest = r.u8()?;
    ScenePart { x, y, tile, palette, priority, hflip, vflip, large, rest }
});

#[derive(Clone, Debug, Default)]
pub struct SceneCoreTables {
    pub scene_scripts: Vec<SceneCommand>,
    pub scene_script_starts: Vec<u16>,
    pub scene_sines: Vec<u8>,
    pub scene_letter_widths: Vec<u8>,
    pub scene_letter_tiles: Vec<u8>,
    pub scene_digits: Vec<ScenePart>,
}

impl SceneCoreTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            scene_scripts: data.records::<SceneCommand>("scene_scripts", 0)?,
            scene_script_starts: data
                .records::<u16>("scene_script_starts", SCENE_SCRIPTS as u32)?,
            scene_sines: data.records::<u8>("scene_sines", TURN as u32)?,
            scene_letter_widths: data
                .records::<u8>("scene_letter_widths", LETTERS_OF_SPRITES as u32)?,
            scene_letter_tiles: data
                .records::<u8>("scene_letter_tiles", LETTERS_OF_SPRITES as u32)?,
            scene_digits: data.records::<ScenePart>("scene_digits", SCENE_DIGITS as u32)?,
        })
    }

    #[must_use]
    pub fn scene_part_list<'b>(&self, all: &'b [ScenePart], starts: &[u16], list: usize) -> Option<&'b [ScenePart]> {
        let first = usize::from(*starts.get(list)?);
        let end = usize::from(*starts.get(list + 1)?);
        all.get(first..end)
    }
}

// ---- scene_title_tables.h ----

pub const TITLE_PICTURE_TILES: usize = 192;
pub const TITLE_PLANE_TILES: usize = 160;
pub const TITLE_PENDULUM_CELLS: usize = 32;
pub const TITLE_WORD_COLUMNS: usize = 32;
pub const TITLE_WORD_ROWS: usize = 4;
pub const TITLE_COLOURS: usize = 240;
pub const TITLE_GROUPS: usize = 5;

pub const TITLE_UPPER_HALF: usize = 0;
pub const TITLE_LOWER_HALF: usize = 1;
pub const TITLE_LINE: usize = 2;
pub const TITLE_FOOT: usize = 3;
pub const TITLE_FOOT_REST: usize = 4;
pub const TITLE_LATE_LINE: usize = 5;
pub const TITLE_GROUP: usize = 6;
pub const TITLE_PART_LISTS: usize = TITLE_GROUP + TITLE_GROUPS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TitleParts {
    #[default]
    UpperHalf = 0,
    LowerHalf = 1,
    Line = 2,
    Foot = 3,
    FootRest = 4,
    LateLine = 5,
    Group = 6,
    PartLists = 11,
}

#[derive(Clone, Debug, Default)]
pub struct SceneTitleTables {
    pub title_sprite_tiles: Vec<Tile>,
    pub title_sprite_tile_count: u32,
    pub title_picture_tiles: Vec<Tile>,
    pub title_pendulum: Vec<Cell>,
    pub title_word: Vec<Cell>,
    pub title_colours: Vec<u16>,
    pub title_parts: Vec<ScenePart>,
    pub title_parts_starts: Vec<u16>,
    pub title_group_speeds: Vec<u16>,
}

impl SceneTitleTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let title_sprite_tiles = data.records::<Tile>("title_sprite_tiles", 0)?;
        let title_sprite_tile_count =
            u32::try_from(title_sprite_tiles.len()).unwrap_or(u32::MAX);
        Ok(Self {
            title_sprite_tiles,
            title_sprite_tile_count,
            title_picture_tiles: data
                .records::<Tile>("title_picture_tiles", TITLE_PICTURE_TILES as u32)?,
            title_pendulum: data.records::<Cell>(
                "title_pendulum",
                (TITLE_PENDULUM_CELLS * TITLE_PENDULUM_CELLS) as u32,
            )?,
            title_word: data.records::<Cell>(
                "title_word",
                (TITLE_WORD_COLUMNS * TITLE_WORD_ROWS) as u32,
            )?,
            title_colours: data.records::<u16>("title_colours", TITLE_COLOURS as u32)?,
            title_parts: data.records::<ScenePart>("title_parts", 0)?,
            title_parts_starts: data
                .records::<u16>("title_parts_starts", (TITLE_PART_LISTS + 1) as u32)?,
            title_group_speeds: data
                .records::<u16>("title_group_speeds", TITLE_GROUPS as u32)?,
        })
    }
}

// ---- scene_turning_tables.h ----

pub const TURNING_COLUMNS: usize = 64;
pub const TURNING_ROWS: usize = 7;
pub const TURNING_COLOURS: usize = 16;
pub const TURNING_SPRITE_COLOURS: usize = 32;
pub const TURNING_EDGE_PARTS: usize = 27;

#[derive(Clone, Debug, Default)]
pub struct SceneTurningTables {
    pub turning_tiles: Vec<Tile>,
    pub turning_tile_count: u32,
    pub turning_map: Vec<Cell>,
    pub turning_colours: Vec<u16>,
    pub turning_sprite_colours: Vec<u16>,
    pub turning_sprite_tiles: Vec<Tile>,
    pub turning_sprite_tile_count: u32,
    pub turning_edge: Vec<ScenePart>,
    pub turning_edge_beyond: Vec<ScenePart>,
    pub turning_edge_beyond_count: u32,
}

impl SceneTurningTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let turning_tiles = data.records::<Tile>("turning_tiles", 0)?;
        let turning_tile_count = u32::try_from(turning_tiles.len()).unwrap_or(u32::MAX);
        let turning_sprite_tiles = data.records::<Tile>("turning_sprite_tiles", 0)?;
        let turning_sprite_tile_count =
            u32::try_from(turning_sprite_tiles.len()).unwrap_or(u32::MAX);
        let turning_edge_beyond = data.records::<ScenePart>("turning_edge_beyond", 0)?;
        let turning_edge_beyond_count =
            u32::try_from(turning_edge_beyond.len()).unwrap_or(u32::MAX);
        Ok(Self {
            turning_tiles,
            turning_tile_count,
            turning_map: data.records::<Cell>(
                "turning_map",
                (TURNING_COLUMNS * TURNING_ROWS) as u32,
            )?,
            turning_colours: data
                .records::<u16>("turning_colours", TURNING_COLOURS as u32)?,
            turning_sprite_colours: data
                .records::<u16>("turning_sprite_colours", TURNING_SPRITE_COLOURS as u32)?,
            turning_sprite_tiles,
            turning_sprite_tile_count,
            turning_edge: data
                .records::<ScenePart>("turning_edge", TURNING_EDGE_PARTS as u32)?,
            turning_edge_beyond,
            turning_edge_beyond_count,
        })
    }
}

// ---- scene_future_tables.h ----

pub const LETTER_PICTURES: usize = 128;
pub const FUTURE_MAP_CELLS: usize = 32;
pub const FUTURE_COLOURS: usize = 224;
pub const FUTURE_GOAL_COLOURS: usize = 240;
pub const FUTURE_GOALS: usize = 2;
pub const FUTURE_LETTER_COLOURS: usize = 16;

#[derive(Clone, Debug, Default)]
pub struct SceneFutureTables {
    pub scene_letter_pictures: Vec<Tile>,
    pub future_light_tiles: Vec<Tile>,
    pub future_light_tile_count: u32,
    pub future_tiles: Vec<Tile>,
    pub future_tile_count: u32,
    pub future_map: Vec<Cell>,
    pub future_colours: Vec<u16>,
    pub future_goals: Vec<[u16; FUTURE_GOAL_COLOURS]>,
    pub future_letter_colours: Vec<u16>,
    pub future_light: Vec<ScenePart>,
    pub future_text: Vec<u8>,
}

impl SceneFutureTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let future_light_tiles = data.records::<Tile>("future_light_tiles", 0)?;
        let future_light_tile_count =
            u32::try_from(future_light_tiles.len()).unwrap_or(u32::MAX);
        let future_tiles = data.records::<Tile>("future_tiles", 0)?;
        let future_tile_count = u32::try_from(future_tiles.len()).unwrap_or(u32::MAX);
        let goal_values = data.records::<u16>(
            "future_goals",
            (FUTURE_GOALS * FUTURE_GOAL_COLOURS) as u32,
        )?;
        Ok(Self {
            scene_letter_pictures: data
                .records::<Tile>("scene_letter_pictures", LETTER_PICTURES as u32)?,
            future_light_tiles,
            future_light_tile_count,
            future_tiles,
            future_tile_count,
            future_map: data.records::<Cell>(
                "future_map",
                (FUTURE_MAP_CELLS * FUTURE_MAP_CELLS) as u32,
            )?,
            future_colours: data.records::<u16>("future_colours", FUTURE_COLOURS as u32)?,
            future_goals: rows::<u16, FUTURE_GOAL_COLOURS>(goal_values, "future_goals")?,
            future_letter_colours: data
                .records::<u16>("future_letter_colours", FUTURE_LETTER_COLOURS as u32)?,
            future_light: data.records::<ScenePart>("future_light", 1)?,
            future_text: data.section_bytes("future_text", 1, 0)?.0.to_vec(),
        })
    }
}

// ---- scene_whirl_tables.h ----

pub const WHIRL_CHARACTERS: usize = 7;
pub const WHIRL_QUARTERS: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct SceneWhirlTables {
    pub whirl_motions: Vec<u8>,
    pub whirl_looks: Vec<u8>,
}

impl SceneWhirlTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            whirl_motions: data
                .records::<u8>("whirl_motions", WHIRL_CHARACTERS as u32)?,
            whirl_looks: data.records::<u8>("whirl_looks", WHIRL_QUARTERS as u32)?,
        })
    }
}

// ---- scene_craft_tables.h ----

pub const CRAFT_ROCK_FIRST: usize = 128;
pub const CRAFT_ROCK_TILES: usize = 128;
pub const CRAFT_ROCK_CELLS: usize = 128;
pub const CRAFT_COLOURS: usize = 0xD0;
pub const CRAFT_CABIN_FIRST: usize = 0x40;
pub const CRAFT_CABIN_COLUMNS: usize = 32;
pub const CRAFT_CABIN_ROWS: usize = 7;
pub const CRAFT_SIDE_WIDE: usize = 8;
pub const CRAFT_SIDE_HIGH: usize = 2;
pub const CRAFT_TURNS_FIRST: usize = 0x100;
pub const CRAFT_GLOWS: usize = 4;
pub const CRAFT_SPARKS: usize = 8;
pub const CRAFT_MOTION_STEP: usize = 2;
pub const CRAFT_PART_SPARKS: usize = 0;
pub const CRAFT_PART_ABOVE: usize = 1;
pub const CRAFT_PART_BELOW: usize = 2;
pub const CRAFT_PARTS: usize = 3;

#[derive(Clone, Debug, Default)]
pub struct SceneCraftTables {
    pub craft_rock_tiles: Vec<Tile>,
    pub craft_rock_map: Vec<u8>,
    pub craft_colours: Vec<u16>,
    pub craft_cabin_tiles: Vec<Tile>,
    pub craft_cabin_tile_count: u32,
    pub craft_cabin_map: Vec<Cell>,
    pub craft_side_tiles: Vec<Tile>,
    pub craft_turn_tiles: Vec<Tile>,
    pub craft_turn_tile_count: u32,
    pub craft_glows: Vec<ScenePart>,
    pub craft_sparks: Vec<ScenePart>,
    pub craft_parts: Vec<ScenePart>,
    pub craft_parts_starts: Vec<u16>,
    pub craft_motion: Vec<u8>,
    pub craft_motion_steps: u32,
    pub craft_turns: Vec<ScenePart>,
    pub craft_turns_starts: Vec<u16>,
}

impl SceneCraftTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let craft_cabin_tiles = data.records::<Tile>("craft_cabin_tiles", 0)?;
        let craft_cabin_tile_count =
            u32::try_from(craft_cabin_tiles.len()).unwrap_or(u32::MAX);
        let craft_turn_tiles = data.records::<Tile>("craft_turn_tiles", 0)?;
        let craft_turn_tile_count =
            u32::try_from(craft_turn_tiles.len()).unwrap_or(u32::MAX);
        let craft_motion = data.section_bytes("craft_motion", 1, 0)?.0.to_vec();
        let craft_motion_steps =
            u32::try_from(craft_motion.len() / CRAFT_MOTION_STEP).unwrap_or(u32::MAX);
        Ok(Self {
            craft_rock_tiles: data
                .records::<Tile>("craft_rock_tiles", CRAFT_ROCK_TILES as u32)?,
            craft_rock_map: data
                .records::<u8>(
                    "craft_rock_map",
                    (CRAFT_ROCK_CELLS * CRAFT_ROCK_CELLS) as u32,
                )?,
            craft_colours: data.records::<u16>("craft_colours", CRAFT_COLOURS as u32)?,
            craft_cabin_tiles,
            craft_cabin_tile_count,
            craft_cabin_map: data.records::<Cell>(
                "craft_cabin_map",
                (CRAFT_CABIN_COLUMNS * CRAFT_CABIN_ROWS) as u32,
            )?,
            craft_side_tiles: data.records::<Tile>(
                "craft_side_tiles",
                (CRAFT_SIDE_WIDE * CRAFT_SIDE_HIGH) as u32,
            )?,
            craft_turn_tiles,
            craft_turn_tile_count,
            craft_glows: data.records::<ScenePart>("craft_glows", CRAFT_GLOWS as u32)?,
            craft_sparks: data
                .records::<ScenePart>("craft_sparks", CRAFT_SPARKS as u32)?,
            craft_parts: data.records::<ScenePart>("craft_parts", 0)?,
            craft_parts_starts: data
                .records::<u16>("craft_parts_starts", (CRAFT_PARTS + 1) as u32)?,
            craft_motion,
            craft_motion_steps,
            craft_turns: data.records::<ScenePart>("craft_turns", 0)?,
            craft_turns_starts: data.records::<u16>("craft_turns_starts", 0)?,
        })
    }
}

// ---- scene_flight_tables.h ----

pub const FLIGHT_LAND_TILES: usize = 256;
pub const FLIGHT_NIGHT_CELLS: usize = 64;
pub const FLIGHT_NIGHT_ROWS: usize = 128;
pub const FLIGHT_DAY_CELLS: usize = 256;
pub const FLIGHT_NIGHT_COLOURS: usize = 128;
pub const FLIGHT_DAY_COLOURS: usize = 128;
pub const FLIGHT_DAY_LIGHTS: usize = 3;
pub const FLIGHT_SPRITE_COLOURS: usize = 32;
pub const FLIGHT_MORE_COLOURS: usize = 48;
pub const FIREWORK_TILES: usize = 256;
pub const FIREWORK_CHOICE: usize = 4;
pub const FIREWORK_LAST: usize = 5;
pub const READY_PICTURES: usize = 4;
pub const READY_FIRST_TILE: usize = 0x180;
pub const FLYER_TILES: usize = 224;
pub const FLYER_LARGE_SIDE: usize = 4;
pub const FLYER_WIDE: usize = 4;
pub const FLYER_HIGH: usize = 2;
pub const FLYER_TURNS_FIRST: usize = 64;
pub const FLYER_TURNS: usize = 32;
pub const FLYER_COLOURS: usize = 16;
pub const MOON_CELLS: usize = 64;
pub const CLOUD_COLUMNS: usize = 32;
pub const CLOUD_ROWS: usize = 4;
pub const CLOUD_FAR_ROWS: usize = 6;
pub const CLOUD_COLOURS: usize = 48;
pub const CLOUD_WIDE_COLUMNS: usize = 128;
pub const STAR_DUST_CELLS: usize = 4;
pub const FALLING_STAR_PARTS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadySize {
    pub wide: u16,
    pub high: u16,
}

record!(ReadySize, 4, r => {
    let wide = r.u16()?;
    let high = r.u16()?;
    ReadySize { wide, high }
});

#[derive(Clone, Debug, Default)]
pub struct SceneFlightTables {
    pub flight_land_tiles: Vec<Tile>,
    pub flight_night_map: Vec<u8>,
    pub flight_day_map: Vec<u8>,
    pub flight_night_colours: Vec<u16>,
    pub flight_day_colours: Vec<[u16; FLIGHT_DAY_COLOURS]>,
    pub flight_sprite_colours: Vec<u16>,
    pub flight_more_colours: Vec<u16>,
    pub firework_tiles: Vec<Tile>,
    pub firework_steps: Vec<[u8; 2]>,
    pub firework_motions: Vec<u16>,
    pub firework_parts: Vec<ScenePart>,
    pub firework_parts_starts: Vec<u16>,
    pub ready_tiles: Vec<Tile>,
    pub ready_tile_starts: Vec<u16>,
    pub ready_sizes: Vec<ReadySize>,
    pub ready_parts: Vec<ScenePart>,
    pub ready_parts_starts: Vec<u16>,
    pub flyer_tiles: Vec<Tile>,
    pub flyer_colours: Vec<u16>,
    pub moon_tiles: Vec<Tile>,
    pub moon_tile_count: u32,
    pub moon_map: Vec<u8>,
    pub cloud_tiles: Vec<Tile>,
    pub cloud_tile_count: u32,
    pub cloud_map: Vec<Cell>,
    pub cloud_far_map: Vec<Cell>,
    pub cloud_colours: Vec<u16>,
    pub cloud_wide_tiles: Vec<Tile>,
    pub cloud_wide_tile_count: u32,
    pub cloud_wide_far_tiles: Vec<Tile>,
    pub cloud_wide_far_tile_count: u32,
    pub cloud_wide_map: Vec<Cell>,
    pub cloud_wide_far_map: Vec<Cell>,
    pub star_dust_tiles: Vec<Tile>,
    pub star_dust_colours: Vec<u16>,
    pub falling_star_colours: Vec<u16>,
    pub falling_star: Vec<ScenePart>,
    pub flight_names: Vec<u8>,
    pub flight_names_size: u32,
}

impl SceneFlightTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let moon_tiles = data.records::<Tile>("moon_tiles", 0)?;
        let moon_tile_count = u32::try_from(moon_tiles.len()).unwrap_or(u32::MAX);
        let cloud_tiles = data.records::<Tile>("cloud_tiles", 0)?;
        let cloud_tile_count = u32::try_from(cloud_tiles.len()).unwrap_or(u32::MAX);
        let cloud_wide_tiles = data.records::<Tile>("cloud_wide_map_tiles", 0)?;
        let cloud_wide_tile_count =
            u32::try_from(cloud_wide_tiles.len()).unwrap_or(u32::MAX);
        let cloud_wide_far_tiles = data.records::<Tile>("cloud_wide_far_map_tiles", 0)?;
        let cloud_wide_far_tile_count =
            u32::try_from(cloud_wide_far_tiles.len()).unwrap_or(u32::MAX);
        let day_colours = data.records::<u16>(
            "flight_day_colours",
            (FLIGHT_DAY_LIGHTS * FLIGHT_DAY_COLOURS) as u32,
        )?;
        let steps = data.section_bytes("firework_steps", 1, 0)?.0.to_vec();
        let firework_steps = byte_rows::<2>(steps, "firework_steps")?;
        let size_values = data.records::<u16>("ready_sizes", (2 * READY_PICTURES) as u32)?;
        let size_pairs = rows::<u16, 2>(size_values, "ready_sizes")?;
        let ready_sizes = size_pairs
            .into_iter()
            .map(|[wide, high]| ReadySize { wide, high })
            .collect();
        let flight_names = data.section_bytes("flight_names", 1, 0)?.0.to_vec();
        let flight_names_size = u32::try_from(flight_names.len()).unwrap_or(u32::MAX);
        Ok(Self {
            flight_land_tiles: data
                .records::<Tile>("flight_land_tiles", FLIGHT_LAND_TILES as u32)?,
            flight_night_map: data.records::<u8>(
                "flight_night_map",
                (FLIGHT_NIGHT_CELLS * FLIGHT_NIGHT_ROWS) as u32,
            )?,
            flight_day_map: data.records::<u8>(
                "flight_day_map",
                (FLIGHT_DAY_CELLS * FLIGHT_DAY_CELLS) as u32,
            )?,
            flight_night_colours: data
                .records::<u16>("flight_night_colours", FLIGHT_NIGHT_COLOURS as u32)?,
            flight_day_colours: rows::<u16, FLIGHT_DAY_COLOURS>(day_colours, "flight_day_colours")?,
            flight_sprite_colours: data
                .records::<u16>("flight_sprite_colours", FLIGHT_SPRITE_COLOURS as u32)?,
            flight_more_colours: data
                .records::<u16>("flight_more_colours", FLIGHT_MORE_COLOURS as u32)?,
            firework_tiles: data
                .records::<Tile>("firework_tiles", FIREWORK_TILES as u32)?,
            firework_steps,
            firework_motions: data
                .records::<u16>("firework_motions", (FIREWORK_LAST + 2) as u32)?,
            firework_parts: data.records::<ScenePart>("firework_parts", 0)?,
            firework_parts_starts: data.records::<u16>("firework_parts_starts", 0)?,
            ready_tiles: data.records::<Tile>("ready_tiles", 0)?,
            ready_tile_starts: data
                .records::<u16>("ready_tile_starts", (READY_PICTURES + 1) as u32)?,
            ready_sizes,
            ready_parts: data.records::<ScenePart>("ready_parts", 0)?,
            ready_parts_starts: data
                .records::<u16>("ready_parts_starts", (READY_PICTURES + 1) as u32)?,
            flyer_tiles: data.records::<Tile>("flyer_tiles", FLYER_TILES as u32)?,
            flyer_colours: data.records::<u16>("flyer_colours", FLYER_COLOURS as u32)?,
            moon_tiles,
            moon_tile_count,
            moon_map: data
                .records::<u8>("moon_map", (MOON_CELLS * MOON_CELLS) as u32)?,
            cloud_tiles,
            cloud_tile_count,
            cloud_map: data
                .records::<Cell>("cloud_map", (CLOUD_COLUMNS * CLOUD_ROWS) as u32)?,
            cloud_far_map: data
                .records::<Cell>("cloud_far_map", (CLOUD_COLUMNS * CLOUD_FAR_ROWS) as u32)?,
            cloud_colours: data.records::<u16>("cloud_colours", CLOUD_COLOURS as u32)?,
            cloud_wide_tiles,
            cloud_wide_tile_count,
            cloud_wide_far_tiles,
            cloud_wide_far_tile_count,
            cloud_wide_map: data.records::<Cell>(
                "cloud_wide_map",
                (CLOUD_WIDE_COLUMNS * CLOUD_ROWS) as u32,
            )?,
            cloud_wide_far_map: data.records::<Cell>(
                "cloud_wide_far_map",
                (CLOUD_WIDE_COLUMNS * CLOUD_FAR_ROWS) as u32,
            )?,
            star_dust_tiles: data.records::<Tile>(
                "star_dust_tiles",
                (STAR_DUST_CELLS * STAR_DUST_CELLS) as u32,
            )?,
            star_dust_colours: data.records::<u16>("star_dust_colours", 16)?,
            falling_star_colours: data.records::<u16>("falling_star_colours", 16)?,
            falling_star: data
                .records::<ScenePart>("falling_star", FALLING_STAR_PARTS as u32)?,
            flight_names,
            flight_names_size,
        })
    }
}

// ---- scene_staff_tables.h ----

pub const ROLL_LETTERS: usize = 32;
pub const ROLL_COLUMNS: usize = 32;
pub const PAGE_LETTERS: usize = 48;
pub const STAFF_PAGES: usize = 5;
pub const STAR_TILES: usize = 16;
pub const LAST_WORDS_TILES: usize = 80;
pub const LAST_WORDS_FIRST_TILE: usize = 0x100;
pub const LAST_WORDS_COLUMNS: usize = 32;
pub const LAST_WORDS_ROWS: usize = 8;
pub const LAST_WORDS_PARTS: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageLetter {
    pub x: u8,
    pub y: u8,
    pub tile: u8,
    pub rest: u8,
}

record!(PageLetter, 4, r => {
    let x = r.u8()?;
    let y = r.u8()?;
    let tile = r.u8()?;
    let rest = r.u8()?;
    PageLetter { x, y, tile, rest }
});

#[derive(Clone, Debug, Default)]
pub struct RollText {
    pub lines: Vec<[u8; ROLL_COLUMNS]>,
    pub count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct SceneStaffTables {
    pub roll_letters: Vec<Tile>,
    pub page_letters: Vec<Tile>,
    pub roll_short: RollText,
    pub roll_long: RollText,
    pub page_names: Vec<PageLetter>,
    pub page_names_starts: Vec<u16>,
    pub page_duties: Vec<PageLetter>,
    pub page_duties_starts: Vec<u16>,
    pub star_tiles: Vec<Tile>,
    pub star_colours: Vec<u16>,
    pub last_words_tiles: Vec<Tile>,
    pub last_words_map: Vec<Cell>,
    pub last_words_colours: Vec<u16>,
    pub last_words_parts: Vec<ScenePart>,
}

fn load_roll(data: &Data, name: &str) -> Result<RollText, DataError> {
    let bytes = data.section_bytes(name, 1, 0)?.0.to_vec();
    let lines = byte_rows::<ROLL_COLUMNS>(bytes, name)?;
    let count = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    Ok(RollText { lines, count })
}

impl SceneStaffTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            roll_letters: data.records::<Tile>("roll_letters", ROLL_LETTERS as u32)?,
            page_letters: data.records::<Tile>("page_letters", PAGE_LETTERS as u32)?,
            roll_short: load_roll(data, "roll_short")?,
            roll_long: load_roll(data, "roll_long")?,
            page_names: data.records::<PageLetter>("page_names", 0)?,
            page_names_starts: data
                .records::<u16>("page_names_starts", (STAFF_PAGES + 1) as u32)?,
            page_duties: data.records::<PageLetter>("page_duties", 0)?,
            page_duties_starts: data
                .records::<u16>("page_duties_starts", (STAFF_PAGES + 1) as u32)?,
            star_tiles: data.records::<Tile>("star_tiles", STAR_TILES as u32)?,
            star_colours: data.records::<u16>("star_colours", 16)?,
            last_words_tiles: data
                .records::<Tile>("last_words_tiles", LAST_WORDS_TILES as u32)?,
            last_words_map: data.records::<Cell>(
                "last_words_map",
                (LAST_WORDS_COLUMNS * LAST_WORDS_ROWS) as u32,
            )?,
            last_words_colours: data.records::<u16>("last_words_colours", 16)?,
            last_words_parts: data
                .records::<ScenePart>("last_words_parts", LAST_WORDS_PARTS as u32)?,
        })
    }
}

// ---- scene_race_tables.h ----

pub const RACE_COLOURS: usize = 256;
pub const RACE_LAND_CELLS: usize = 512;
pub const RACE_LAND_TILES: usize = 128;
pub const RACE_START_TILE: usize = 0;
pub const RACE_HORIZON_CELLS: usize = 256;
pub const RACE_CITY_BLOCKS: usize = 16;
pub const RACE_CITY_WIDE: usize = 16;
pub const RACE_CITY_HIGH: usize = 2;
pub const RACE_MOUNTAIN_ROWS: usize = 3;
pub const RACE_SKY_ROWS: usize = 12;
pub const RACE_BIKE_SIDE: usize = 4;
pub const RACE_WAYS: usize = 8;
pub const RACE_PHASES: usize = 2;
pub const RACE_STEERS: usize = 3;
pub const RACE_EQUAL_DIGITS: usize = 11;
pub const RACE_PART_GOAL: usize = 0;
pub const RACE_PART_START: usize = 2;
pub const RACE_PART_TITLE: usize = 4;
pub const RACE_PART_GAUGE: usize = 5;
pub const RACE_LARGE_PARTS: usize = 6;
pub const RACE_SMALL_PARTS: usize = 3;
pub const RACE_BOOST_READY: usize = 0;
pub const RACE_BOOST_WAITS: usize = 1;
pub const RACE_BOOST_LOOKS: usize = 2;
pub const RACE_MARK_PLAYER: usize = 0;
pub const RACE_MARK_RIVAL: usize = 1;
pub const RACE_MARKS: usize = 2;

#[derive(Clone, Debug, Default)]
pub struct SceneRaceTables {
    pub race_colours: Vec<u16>,
    pub race_land_tiles: Vec<Tile>,
    pub race_land: Vec<u8>,
    pub race_city_tiles: Vec<Tile>,
    pub race_mountain_tiles: Vec<Tile>,
    pub race_sky_tiles: Vec<Tile>,
    pub race_bike_tiles: Vec<Tile>,
    pub race_sprite_tiles: Vec<Tile>,
    pub race_mountain_tile_count: u32,
    pub race_sky_tile_count: u32,
    pub race_bike_tile_count: u32,
    pub race_sprite_tile_count: u32,
    pub race_mountains: Vec<Cell>,
    pub race_sky: Vec<Cell>,
    pub race_wide_land_tiles: Vec<Tile>,
    pub race_wide_land_tile_count: u32,
    pub race_wide_land: Vec<u16>,
    pub race_wide_city_tiles: Vec<Tile>,
    pub race_wide_mountain_tiles: Vec<Tile>,
    pub race_wide_sky_tiles: Vec<Tile>,
    pub race_wide_mountain_tile_count: u32,
    pub race_wide_sky_tile_count: u32,
    pub race_wide_mountains: Vec<Cell>,
    pub race_wide_sky: Vec<Cell>,
    pub race_player_pictures: Vec<u8>,
    pub race_rival_pictures: Vec<u8>,
    pub race_large_parts: Vec<ScenePart>,
    pub race_small_parts: Vec<ScenePart>,
    pub race_boosts: Vec<ScenePart>,
    pub race_markers: Vec<ScenePart>,
    pub race_steer_buttons: Vec<u16>,
    pub race_equal_digits: Vec<u16>,
}

impl SceneRaceTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let race_mountain_tiles = data.records::<Tile>("race_mountain_tiles", 0)?;
        let race_sky_tiles = data.records::<Tile>("race_sky_tiles", 0)?;
        let race_bike_tiles = data.records::<Tile>("race_bike_tiles", 0)?;
        let race_sprite_tiles = data.records::<Tile>("race_sprite_tiles", 0)?;
        let race_wide_land_tiles = data.records::<Tile>("race_wide_land_tiles", 0)?;
        let race_wide_mountain_tiles = data.records::<Tile>("race_wide_mountains_tiles", 0)?;
        let race_wide_sky_tiles = data.records::<Tile>("race_wide_sky_tiles", 0)?;
        Ok(Self {
            race_colours: data.records::<u16>("race_colours", RACE_COLOURS as u32)?,
            race_land_tiles: data
                .records::<Tile>("race_land_tiles", RACE_LAND_TILES as u32)?,
            race_land: data.records::<u8>(
                "race_land",
                (RACE_LAND_CELLS * RACE_LAND_CELLS) as u32,
            )?,
            race_city_tiles: data.records::<Tile>(
                "race_city_tiles",
                (RACE_CITY_BLOCKS * RACE_CITY_WIDE * RACE_CITY_HIGH) as u32,
            )?,
            race_mountain_tile_count: u32::try_from(race_mountain_tiles.len()).unwrap_or(u32::MAX),
            race_mountain_tiles,
            race_sky_tile_count: u32::try_from(race_sky_tiles.len()).unwrap_or(u32::MAX),
            race_sky_tiles,
            race_bike_tile_count: u32::try_from(race_bike_tiles.len()).unwrap_or(u32::MAX),
            race_bike_tiles,
            race_sprite_tile_count: u32::try_from(race_sprite_tiles.len()).unwrap_or(u32::MAX),
            race_sprite_tiles,
            race_mountains: data.records::<Cell>(
                "race_mountains",
                (RACE_HORIZON_CELLS * RACE_MOUNTAIN_ROWS) as u32,
            )?,
            race_sky: data.records::<Cell>(
                "race_sky",
                (RACE_HORIZON_CELLS * RACE_SKY_ROWS) as u32,
            )?,
            race_wide_land_tile_count: u32::try_from(race_wide_land_tiles.len())
                .unwrap_or(u32::MAX),
            race_wide_land_tiles,
            race_wide_land: data.records::<u16>(
                "race_wide_land",
                (RACE_LAND_CELLS * RACE_LAND_CELLS) as u32,
            )?,
            race_wide_city_tiles: data.records::<Tile>(
                "race_wide_city_tiles",
                (RACE_CITY_BLOCKS * RACE_CITY_WIDE * RACE_CITY_HIGH) as u32,
            )?,
            race_wide_mountain_tile_count: u32::try_from(race_wide_mountain_tiles.len())
                .unwrap_or(u32::MAX),
            race_wide_mountain_tiles,
            race_wide_sky_tile_count: u32::try_from(race_wide_sky_tiles.len())
                .unwrap_or(u32::MAX),
            race_wide_sky_tiles,
            race_wide_mountains: data.records::<Cell>(
                "race_wide_mountains",
                (RACE_HORIZON_CELLS * RACE_MOUNTAIN_ROWS) as u32,
            )?,
            race_wide_sky: data.records::<Cell>(
                "race_wide_sky",
                (RACE_HORIZON_CELLS * RACE_SKY_ROWS) as u32,
            )?,
            race_player_pictures: data.records::<u8>(
                "race_player_pictures",
                (RACE_STEERS * RACE_PHASES * RACE_WAYS) as u32,
            )?,
            race_rival_pictures: data.records::<u8>(
                "race_rival_pictures",
                (RACE_PHASES * RACE_WAYS) as u32,
            )?,
            race_large_parts: data
                .records::<ScenePart>("race_large_parts", RACE_LARGE_PARTS as u32)?,
            race_small_parts: data
                .records::<ScenePart>("race_small_parts", RACE_SMALL_PARTS as u32)?,
            race_boosts: data
                .records::<ScenePart>("race_boosts", RACE_BOOST_LOOKS as u32)?,
            race_markers: data.records::<ScenePart>("race_markers", RACE_MARKS as u32)?,
            race_steer_buttons: data
                .records::<u16>("race_steer_buttons", (2 * RACE_WAYS) as u32)?,
            race_equal_digits: data
                .records::<u16>("race_equal_digits", RACE_EQUAL_DIGITS as u32)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::cursor::DataRecord;

    #[test]
    fn scene_record_sizes_match_convert_formats() {
        assert_eq!(SceneCommand::SIZE, 6);
        assert_eq!(ScenePart::SIZE, 12);
        assert_eq!(ReadySize::SIZE, 4);
        assert_eq!(PageLetter::SIZE, 4);
    }
}

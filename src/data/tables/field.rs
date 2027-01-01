//! Field tables: `field_figures`, `field_moving`, `field_numbers`,
//! `field_places`, `field_screen`, `field_scripts` and `field_sides`.

use super::super::cursor::DataRecord;
use super::super::format::{BlockSet, Data, DataError};
use super::{Cell, Tile, block_records, read_bool, record};

// ---- field_figures_tables.h ----

pub const POSE_TILE: u16 = 0x7FF;
pub const POSE_TILE_FLIPPED: u16 = 0x4000;
pub const ANIMATION_STEPS: usize = 4;
pub const ANIMATION_POSE_END: u8 = 0xFF;
pub const CHARACTER_LOOKS: usize = 7;
pub const PERSON_LOOKS: usize = 256;
pub const ENEMY_LOOKS: usize = 256;
pub const FIGURES: usize = 248;
pub const FIGURE_ANIMATIONS: usize = 192;
pub const FIGURE_COLOUR_ROWS: usize = 253;
pub const FIGURE_COLOURS: usize = 12;
pub const LOOK_SPRITES_MOST: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum LookSize {
    #[default]
    Small = 0,
    Middle = 1,
    Large = 2,
    Huge = 3,
}

impl LookSize {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value & 3 {
            0 => Self::Small,
            1 => Self::Middle,
            2 => Self::Large,
            _ => Self::Huge,
        }
    }
}

#[must_use]
pub const fn look_sprites(size: u8) -> usize {
    if size == LookSize::Huge as u8 {
        24
    } else {
        4 * (size as usize + 1)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureLook {
    pub figure: u8,
    pub colours: u8,
    pub poses: u16,
    pub animation: u8,
    pub size: u8,
    pub marks: u8,
}

record!(FigureLook, 8, r => {
    let figure = r.u8()?;
    let colours = r.u8()?;
    let poses = r.u16()?;
    let animation = r.u8()?;
    let size = r.u8()?;
    let marks = r.u8()?;
    r.skip(1)?;
    FigureLook { figure, colours, poses, animation, size, marks }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PoseSprite {
    pub dx: i8,
    pub dy: i8,
    pub tiles: [u16; 4],
}

record!(PoseSprite, 10, r => {
    let dx = r.i8()?;
    let dy = r.i8()?;
    let tiles = <[u16; 4] as DataRecord>::read(r)?;
    PoseSprite { dx, dy, tiles }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureAnimations {
    pub pose_first: u16,
    pub steps: u16,
    pub time_first: u16,
}

record!(FigureAnimations, 6, r => {
    let pose_first = r.u16()?;
    let steps = r.u16()?;
    let time_first = r.u16()?;
    FigureAnimations { pose_first, steps, time_first }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyBody {
    pub x: i8,
    pub y: i8,
    pub half_width: u8,
    pub box_height: u8,
    pub speed: u8,
    pub delay: u8,
}

record!(EnemyBody, 6, r => {
    let x = r.i8()?;
    let y = r.i8()?;
    let half_width = r.u8()?;
    let box_height = r.u8()?;
    let speed = r.u8()?;
    let delay = r.u8()?;
    EnemyBody { x, y, half_width, box_height, speed, delay }
});

#[derive(Clone, Debug)]
pub struct FieldFiguresTables<'a> {
    pub figure_tiles: BlockSet<'a>,
    pub figure_poses: BlockSet<'a>,
    pub figure_animations: Vec<FigureAnimations>,
    pub figure_animation_poses: Vec<u8>,
    pub figure_animation_times: Vec<u8>,
    pub figure_colours: Vec<[u16; FIGURE_COLOURS]>,
    pub character_looks: Vec<FigureLook>,
    pub person_looks: Vec<FigureLook>,
    pub enemy_looks: Vec<FigureLook>,
    pub enemy_bodies: Vec<EnemyBody>,
}

impl<'a> FieldFiguresTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            figure_tiles: data.blocks("figure_tiles", FIGURES as u32)?,
            figure_poses: data.blocks("figure_poses", 0)?,
            figure_animations: data
                .records::<FigureAnimations>("figure_animations", FIGURE_ANIMATIONS as u32)?,
            figure_animation_poses: data
                .records::<u8>("figure_animation_poses", 0)?,
            figure_animation_times: data
                .records::<u8>("figure_animation_times", 0)?,
            figure_colours: data.records::<[u16; FIGURE_COLOURS]>(
                "figure_colours",
                FIGURE_COLOUR_ROWS as u32,
            )?,
            character_looks: data
                .records::<FigureLook>("character_looks", CHARACTER_LOOKS as u32)?,
            person_looks: data.records::<FigureLook>("person_looks", PERSON_LOOKS as u32)?,
            enemy_looks: data.records::<FigureLook>("enemy_looks", ENEMY_LOOKS as u32)?,
            enemy_bodies: data.records::<EnemyBody>("enemy_bodies", ENEMY_LOOKS as u32)?,
        })
    }

    /// The `pose`th pose of a look's pose set (`figure_pose`), parsed safely
    /// from the `figure_poses` block.
    #[must_use]
    pub fn figure_pose(&self, look: &FigureLook, pose: usize) -> Option<Vec<PoseSprite>> {
        let block = self.figure_poses.get(usize::from(look.poses))?;
        let first = pose.checked_mul(look_sprites(look.size))?;
        let byte_start = first.checked_mul(PoseSprite::SIZE)?;
        let byte_end = byte_start.checked_add(look_sprites(look.size) * PoseSprite::SIZE)?;
        let slice = block.get(byte_start..byte_end)?;
        super::super::cursor::parse_records(slice).ok()
    }
}

// ---- field_moving_tables.h ----

pub const MOVING_TILES: usize = 12;
pub const MOVING_TILE_STEPS: usize = 8;
pub const MOVING_TILE_GROUP: usize = 4;
pub const NO_MOVING_TILE: u16 = 0xFFFF;
pub const PLACE_COLOUR_MOVES: usize = 6;
pub const PLACE_COLOUR_MOVE_SETS: usize = 89;

/// What a run of colours does (`ColourMove`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ColourMove {
    #[default]
    Rest = 0,
    InOrder = 1,
    TurnLeft = 2,
    TurnRight = 3,
    Lighten = 4,
    Darken = 5,
    LightWave = 6,
    DarkWave = 7,
    ByList = 8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MovingTile {
    pub tile: u16,
    pub speeds: [u16; MOVING_TILE_STEPS],
    pub pictures: [u16; MOVING_TILE_STEPS],
}

record!(MovingTile, 34, r => {
    let tile = r.u16()?;
    let speeds = <[u16; MOVING_TILE_STEPS] as DataRecord>::read(r)?;
    let pictures = <[u16; MOVING_TILE_STEPS] as DataRecord>::read(r)?;
    MovingTile { tile, speeds, pictures }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceColourMove {
    pub kind: u8,
    pub steps: u8,
    pub first: u8,
    pub count: u8,
    pub frames: u8,
    pub end: u8,
    pub pictures: u16,
    pub list: u16,
}

record!(PlaceColourMove, 10, r => {
    let kind = r.u8()?;
    let steps = r.u8()?;
    let first = r.u8()?;
    let count = r.u8()?;
    let frames = r.u8()?;
    let end = r.u8()?;
    let pictures = r.u16()?;
    let list = r.u16()?;
    PlaceColourMove { kind, steps, first, count, frames, end, pictures, list }
});

#[derive(Clone, Debug)]
pub struct FieldMovingTables<'a> {
    pub moving_tile_sheets: BlockSet<'a>,
    pub place_moving_tiles: Vec<[MovingTile; MOVING_TILES]>,
    pub place_moving_colours: Vec<[PlaceColourMove; PLACE_COLOUR_MOVES]>,
    pub moving_colour_pictures: Vec<u16>,
    pub moving_colour_lists: Vec<u8>,
}

impl<'a> FieldMovingTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        let tile_element = MOVING_TILES * MovingTile::SIZE;
        let colour_element = PLACE_COLOUR_MOVES * PlaceColourMove::SIZE;
        Ok(Self {
            moving_tile_sheets: data.blocks("moving_tile_sheets", 0)?,
            place_moving_tiles: super::load_sequence::<[MovingTile; MOVING_TILES]>(
                data,
                "place_moving_tiles",
                tile_element,
                0,
            )?,
            place_moving_colours: super::load_sequence::<[PlaceColourMove; PLACE_COLOUR_MOVES]>(
                data,
                "place_moving_colours",
                colour_element,
                0,
            )?,
            moving_colour_pictures: data.records::<u16>("moving_colour_pictures", 0)?,
            moving_colour_lists: data.records::<u8>("moving_colour_lists", 0)?,
        })
    }
}

// ---- field_numbers_tables.h ----

pub const GROUND_SLOPES: usize = 22;
pub const QUARTER_STEPS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroundSlope {
    pub shift: u8,
    pub from_right: bool,
    pub beginning: u8,
    pub second_beyond: bool,
}

record!(GroundSlope, 4, r => {
    let shift = r.u8()?;
    let from_right = read_bool(r)?;
    let beginning = r.u8()?;
    let second_beyond = read_bool(r)?;
    GroundSlope { shift, from_right, beginning, second_beyond }
});

#[derive(Clone, Debug)]
pub struct FieldNumbersTables {
    pub ground_slopes: Vec<GroundSlope>,
    pub quarter_directions: Vec<[u8; QUARTER_STEPS]>,
    pub facing_of_angle: Vec<u8>,
    pub sine_table: Vec<i8>,
    pub fine_sine_table: Vec<u8>,
    pub random_numbers: Vec<u8>,
    pub small_wave_offsets: Vec<i16>,
}

impl FieldNumbersTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            ground_slopes: data.records::<GroundSlope>("ground_slopes", GROUND_SLOPES as u32)?,
            quarter_directions: data.records::<[u8; QUARTER_STEPS]>(
                "quarter_directions",
                QUARTER_STEPS as u32,
            )?,
            facing_of_angle: data.records::<u8>("facing_of_angle", 256)?,
            sine_table: data.records::<i8>("sine_table", 256)?,
            fine_sine_table: data.records::<u8>("fine_sine_table", 1024)?,
            random_numbers: data.records::<u8>("random_numbers", 256)?,
            small_wave_offsets: data.records::<i16>("small_wave_offsets", 64)?,
        })
    }
}

// ---- field_places_tables.h ----

pub const PLACES: usize = 512;
pub const PLACE_HAS_NONE: u8 = 0xFF;
pub const HEIGHT_CLOSED: u8 = 0;
pub const HEIGHT_ANY: u8 = 3;
pub const PLACE_LAYOUTS: usize = 201;
pub const PLACE_TILE_SETS: usize = 64;
pub const PLACE_OVER_SETS: usize = 32;
pub const PLACE_SHEETS: usize = 224;
pub const SHEETS_A_SET: usize = 8;
pub const SET_TILES: usize = 512;
pub const OVER_SET_TILES: usize = 256;
pub const PLACE_PALETTES: usize = 7;
pub const PLACE_PALETTE_COLOURS: usize = 15;

/// The shape of a tile's two grounds (`GroundShape`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GroundShape {
    #[default]
    First = 0,
    Second = 1,
    Slope = 2,
    LeftHalf = 24,
    UpperHalf = 25,
    LowerLeft = 26,
    LowerRight = 27,
    UpperRight = 28,
    UpperLeft = 29,
    Ladder = 30,
}

/// `PushWay`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PushWay {
    #[default]
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
}

/// `ChestHolds`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ChestHolds {
    #[default]
    Item = 0,
    Money = 1,
    Nothing = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScrollLimits {
    pub left: u8,
    pub right: u8,
    pub top: u8,
    pub bottom: u8,
}

record!(ScrollLimits, 4, r => {
    let left = r.u8()?;
    let right = r.u8()?;
    let top = r.u8()?;
    let bottom = r.u8()?;
    ScrollLimits { left, right, top, bottom }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceRecord {
    pub song: u8,
    pub tile_set: u8,
    pub over_set: u8,
    pub colours: u8,
    pub layout: u16,
    pub script: u16,
    pub limits: ScrollLimits,
    pub no_limits: bool,
}

record!(PlaceRecord, 14, r => {
    let song = r.u8()?;
    let tile_set = r.u8()?;
    let over_set = r.u8()?;
    let colours = r.u8()?;
    let layout = r.u16()?;
    let script = r.u16()?;
    let limits = ScrollLimits::read(r)?;
    let no_limits = read_bool(r)?;
    r.skip(1)?;
    PlaceRecord { song, tile_set, over_set, colours, layout, script, limits, no_limits }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroundLevel {
    pub height: u8,
    pub apart: bool,
}

record!(GroundLevel, 2, r => {
    let height = r.u8()?;
    let apart = read_bool(r)?;
    GroundLevel { height, apart }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapGround {
    pub shape: u8,
    pub push_way: u8,
    pub push_step: u8,
    pub door: bool,
    pub upper_in_front: bool,
    pub square_closed: bool,
    pub levels: [GroundLevel; 2],
    pub lower_in_front: bool,
    pub closed_to_objects: bool,
}

record!(MapGround, 12, r => {
    let shape = r.u8()?;
    let push_way = r.u8()?;
    let push_step = r.u8()?;
    let door = read_bool(r)?;
    let upper_in_front = read_bool(r)?;
    let square_closed = read_bool(r)?;
    let levels = <[GroundLevel; 2] as DataRecord>::read(r)?;
    let lower_in_front = read_bool(r)?;
    let closed_to_objects = read_bool(r)?;
    MapGround {
        shape,
        push_way,
        push_step,
        door,
        upper_in_front,
        square_closed,
        levels,
        lower_in_front,
        closed_to_objects,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceLayout {
    pub tiles: [u32; 3],
    pub ground: u32,
    pub sizes: [[u8; 2]; 3],
    pub has_layer_3: bool,
    pub own_2: bool,
    pub own_3: bool,
    pub half_speed_2: bool,
    pub drift_2_x: i8,
    pub drift_2_y: i8,
    pub drift_3_x: i8,
    pub drift_3_y: i8,
    pub main: u8,
    pub sub: u8,
    pub mixing: u8,
}

record!(PlaceLayout, 36, r => {
    let tiles = <[u32; 3] as DataRecord>::read(r)?;
    let ground = r.u32()?;
    let sizes = <[[u8; 2]; 3] as DataRecord>::read(r)?;
    let has_layer_3 = read_bool(r)?;
    let own_2 = read_bool(r)?;
    let own_3 = read_bool(r)?;
    let half_speed_2 = read_bool(r)?;
    let drift_2_x = r.i8()?;
    let drift_2_y = r.i8()?;
    let drift_3_x = r.i8()?;
    let drift_3_y = r.i8()?;
    let main = r.u8()?;
    let sub = r.u8()?;
    let mixing = r.u8()?;
    r.skip(3)?;
    PlaceLayout {
        tiles,
        ground,
        sizes,
        has_layer_3,
        own_2,
        own_3,
        half_speed_2,
        drift_2_x,
        drift_2_y,
        drift_3_x,
        drift_3_y,
        main,
        sub,
        mixing,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceExit {
    pub column: u8,
    pub row: u8,
    pub length: u8,
    pub down: bool,
    pub place: u16,
    pub to_column: u8,
    pub to_row: u8,
    pub facing: u8,
    pub end: u8,
}

record!(PlaceExit, 10, r => {
    let column = r.u8()?;
    let row = r.u8()?;
    let length = r.u8()?;
    let down = read_bool(r)?;
    let place = r.u16()?;
    let to_column = r.u8()?;
    let to_row = r.u8()?;
    let facing = r.u8()?;
    let end = r.u8()?;
    PlaceExit { column, row, length, down, place, to_column, to_row, facing, end }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceChest {
    pub column: u8,
    pub row: u8,
    pub holds: u8,
    pub end: u8,
    pub what: u16,
    pub number: u16,
}

record!(PlaceChest, 8, r => {
    let column = r.u8()?;
    let row = r.u8()?;
    let holds = r.u8()?;
    let end = r.u8()?;
    let what = r.u16()?;
    let number = r.u16()?;
    PlaceChest { column, row, holds, end, what, number }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapTile {
    pub cells: [Cell; 4],
}

record!(MapTile, 24, r => {
    let cells = <[Cell; 4] as DataRecord>::read(r)?;
    MapTile { cells }
});

#[derive(Clone, Debug)]
pub struct FieldPlacesTables<'a> {
    pub place_records: Vec<PlaceRecord>,
    pub place_layouts: Vec<PlaceLayout>,
    pub layout_tiles: Vec<u16>,
    pub layout_ground: Vec<u16>,
    pub ground_kinds: Vec<MapGround>,
    pub place_tile_sets: BlockSet<'a>,
    pub place_over_sets: BlockSet<'a>,
    pub ground_sheet_sets: Vec<[u8; SHEETS_A_SET]>,
    pub ground_sheets: BlockSet<'a>,
    pub over_sheets: BlockSet<'a>,
    pub place_colours: Vec<[[u16; PLACE_PALETTE_COLOURS]; PLACE_PALETTES]>,
    pub place_exits: BlockSet<'a>,
    pub place_chests: BlockSet<'a>,
}

impl<'a> FieldPlacesTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            place_records: data.records::<PlaceRecord>("place_records", PLACES as u32)?,
            place_layouts: data
                .records::<PlaceLayout>("place_layouts", PLACE_LAYOUTS as u32)?,
            layout_tiles: data.records::<u16>("layout_tiles", 0)?,
            layout_ground: data.records::<u16>("layout_ground", 0)?,
            ground_kinds: data.records::<MapGround>("ground_kinds", 0)?,
            place_tile_sets: data.blocks("place_tile_sets", PLACE_TILE_SETS as u32)?,
            place_over_sets: data.blocks("place_over_sets", PLACE_OVER_SETS as u32)?,
            ground_sheet_sets: data
                .records::<[u8; SHEETS_A_SET]>("ground_sheet_sets", PLACE_TILE_SETS as u32)?,
            ground_sheets: data.blocks("ground_sheets", PLACE_SHEETS as u32)?,
            over_sheets: data.blocks("over_sheets", PLACE_SHEETS as u32)?,
            place_colours: data.records::<[[u16; PLACE_PALETTE_COLOURS]; PLACE_PALETTES]>(
                "place_colours",
                0,
            )?,
            place_exits: data.blocks("place_exits", PLACES as u32)?,
            place_chests: data.blocks("place_chests", PLACES as u32)?,
        })
    }

    #[must_use]
    pub fn map_tile_set(&self, set: usize) -> Option<Vec<MapTile>> {
        block_records(&self.place_tile_sets, set)
    }

    #[must_use]
    pub fn map_over_set(&self, set: usize) -> Option<Vec<MapTile>> {
        block_records(&self.place_over_sets, set)
    }

    #[must_use]
    pub fn exits_of(&self, place: usize) -> Option<Vec<PlaceExit>> {
        block_records(&self.place_exits, place)
    }

    #[must_use]
    pub fn chests_of(&self, place: usize) -> Option<Vec<PlaceChest>> {
        block_records(&self.place_chests, place)
    }

    #[must_use]
    pub fn tile_set_block(&self, set: usize) -> Option<&'a [u8]> {
        self.place_tile_sets.get(set)
    }

    #[must_use]
    pub fn over_set_block(&self, set: usize) -> Option<&'a [u8]> {
        self.place_over_sets.get(set)
    }

    #[must_use]
    pub fn map_tile_at(&self, set: usize, number: usize) -> Option<MapTile> {
        let bytes = self.place_tile_sets.get(set)?;
        let at = number.checked_mul(MapTile::SIZE)?;
        let slice = bytes.get(at..at + MapTile::SIZE)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }

    #[must_use]
    pub fn map_over_tile_at(&self, set: usize, number: usize) -> Option<MapTile> {
        let bytes = self.place_over_sets.get(set)?;
        let at = number.checked_mul(MapTile::SIZE)?;
        let slice = bytes.get(at..at + MapTile::SIZE)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }

    #[must_use]
    pub fn exit_block(&self, place: usize) -> Option<&'a [u8]> {
        self.place_exits.get(place)
    }

    #[must_use]
    pub fn chest_block(&self, place: usize) -> Option<&'a [u8]> {
        self.place_chests.get(place)
    }
}

// ---- field_screen_tables.h ----

pub const WINDOW_DESIGNS: usize = 8;
pub const FRAME_TILES: usize = 20;
pub const DESIGN_COLOURS: usize = 8;
pub const POINTER_TILES: usize = 4;
pub const SMALL_SPRITE_TILES: usize = 8;
pub const CREDITS_TILES: usize = 64;
pub const TUNNEL_WINDOW_STEPS: usize = 31;
pub const TUNNEL_FLICKERS: usize = 32;
pub const TUNNEL_GROUND_COLOURS: usize = 64;
pub const TUNNEL_STAR_BLUES: usize = 16;
pub const TUNNEL_TINTS: usize = 32;

#[derive(Clone, Debug)]
pub struct FieldScreenTables<'a> {
    pub window_frame_tiles: Vec<[Tile; FRAME_TILES]>,
    pub window_design_colours: Vec<[u16; DESIGN_COLOURS]>,
    pub window_pointer_tiles: Vec<Tile>,
    pub small_sprite_tiles: Vec<Tile>,
    pub credits_tiles: Vec<Tile>,
    pub credits_texts: BlockSet<'a>,
    pub tunnel_window_sizes: Vec<u8>,
    pub tunnel_flicker_levels: Vec<u8>,
    pub tunnel_ground_reds: Vec<u16>,
    pub tunnel_ground_blues: Vec<u16>,
    pub tunnel_star_blues: Vec<u16>,
    pub tunnel_tint_shades: Vec<u16>,
}

impl<'a> FieldScreenTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            window_frame_tiles: data.records::<[Tile; FRAME_TILES]>(
                "window_frame_tiles",
                WINDOW_DESIGNS as u32,
            )?,
            window_design_colours: data.records::<[u16; DESIGN_COLOURS]>(
                "window_design_colours",
                WINDOW_DESIGNS as u32,
            )?,
            window_pointer_tiles: data
                .records::<Tile>("window_pointer_tiles", POINTER_TILES as u32)?,
            small_sprite_tiles: data
                .records::<Tile>("small_sprite_tiles", SMALL_SPRITE_TILES as u32)?,
            credits_tiles: data.records::<Tile>("credits_tiles", CREDITS_TILES as u32)?,
            credits_texts: data.blocks("credits_texts", 0)?,
            tunnel_window_sizes: data
                .records::<u8>("tunnel_window_sizes", TUNNEL_WINDOW_STEPS as u32)?,
            tunnel_flicker_levels: data
                .records::<u8>("tunnel_flicker_levels", TUNNEL_FLICKERS as u32)?,
            tunnel_ground_reds: data
                .records::<u16>("tunnel_ground_reds", TUNNEL_GROUND_COLOURS as u32)?,
            tunnel_ground_blues: data
                .records::<u16>("tunnel_ground_blues", TUNNEL_GROUND_COLOURS as u32)?,
            tunnel_star_blues: data
                .records::<u16>("tunnel_star_blues", TUNNEL_STAR_BLUES as u32)?,
            tunnel_tint_shades: data
                .records::<u16>("tunnel_tint_shades", TUNNEL_TINTS as u32)?,
        })
    }
}

// ---- field_scripts_tables.h ----

pub const PLACE_SCRIPTS: usize = 513;
pub const DIALOGUE_LISTS: usize = 26;
pub const OWN_GATHER_BYTES: usize = 25;
pub const OWN_WALK_BYTES: usize = 24;
pub const OWN_SHORT_BYTES: usize = 6;
pub const OWN_WALK_AT: usize = OWN_GATHER_BYTES;
pub const OWN_SHORT_AT: usize = OWN_WALK_AT + OWN_WALK_BYTES;
pub const OWN_SCRIPT_BYTES: usize = OWN_SHORT_AT + OWN_SHORT_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EventMemory {
    SongMark = 0,
    Left = 1,
    Forbidden = 2,
    NoFadeIn = 3,
    BattleSong = 4,
    TextNumbers = 5,
    Travel = 6,
    Nothing = 7,
    SceneResult = 8,
    SongVolume = 9,
    MovingColours = 10,
    Layers = 11,
    Mixing = 12,
    ObjectType = 13,
    ObjectFacing = 14,
    ObjectAnimation = 15,
    ScrollLimits = 16,
    GroundPush = 17,
    Drift = 18,
    Waves = 19,
    SoundSet = 20,
    Colours = 21,
    Characters = 22,
    TechniquesCounted = 23,
    Techniques = 24,
    March = 25,
    FixedOrders = 26,
    Song = 27,
    SceneMarks = 28,
    Names = 29,
    Money = 30,
    Story = 31,
    TileSpeed = 32,
    MapSub = 33,
}

impl EventMemory {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::SongMark,
            1 => Self::Left,
            2 => Self::Forbidden,
            3 => Self::NoFadeIn,
            4 => Self::BattleSong,
            5 => Self::TextNumbers,
            6 => Self::Travel,
            7 => Self::Nothing,
            8 => Self::SceneResult,
            9 => Self::SongVolume,
            10 => Self::MovingColours,
            11 => Self::Layers,
            12 => Self::Mixing,
            13 => Self::ObjectType,
            14 => Self::ObjectFacing,
            15 => Self::ObjectAnimation,
            16 => Self::ScrollLimits,
            17 => Self::GroundPush,
            18 => Self::Drift,
            19 => Self::Waves,
            20 => Self::SoundSet,
            21 => Self::Colours,
            22 => Self::Characters,
            23 => Self::TechniquesCounted,
            24 => Self::Techniques,
            25 => Self::March,
            26 => Self::FixedOrders,
            27 => Self::Song,
            28 => Self::SceneMarks,
            29 => Self::Names,
            30 => Self::Money,
            31 => Self::Story,
            32 => Self::TileSpeed,
            33 => Self::MapSub,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct FieldScriptsTables<'a> {
    pub place_scripts: BlockSet<'a>,
    pub own_scripts: Vec<u8>,
    pub dialogue_texts: [BlockSet<'a>; DIALOGUE_LISTS],
    pub chest_texts: BlockSet<'a>,
}

impl<'a> FieldScriptsTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        let mut dialogue = Vec::with_capacity(DIALOGUE_LISTS);
        for number in 0..DIALOGUE_LISTS {
            let name = format!("dialogue_texts_{number:02}");
            dialogue.push(data.blocks(&name, 0)?);
        }
        let dialogue_texts: [BlockSet<'a>; DIALOGUE_LISTS] = dialogue
            .try_into()
            .map_err(|_| DataError::BadBlocks(String::from("dialogue_texts")))?;
        Ok(Self {
            place_scripts: data.blocks("place_scripts", PLACE_SCRIPTS as u32)?,
            own_scripts: data
                .records::<u8>("own_scripts", OWN_SCRIPT_BYTES as u32)?,
            dialogue_texts,
            chest_texts: data.blocks("chest_texts", 3)?,
        })
    }
}

// ---- field_sides_tables.h ----

pub const PLACE_HAS_NO_SIDES: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceSide {
    pub layer: u8,
    pub first: u8,
    pub last: u8,
    pub columns: u8,
    pub top: u8,
    pub rows: u8,
    pub goes: u16,
    pub tiles: u32,
}

record!(PlaceSide, 12, r => {
    let layer = r.u8()?;
    let first = r.u8()?;
    let last = r.u8()?;
    let columns = r.u8()?;
    let top = r.u8()?;
    let rows = r.u8()?;
    let goes = r.u16()?;
    let tiles = r.u32()?;
    PlaceSide { layer, first, last, columns, top, rows, goes, tiles }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceRoom {
    pub first: u8,
    pub last: u8,
    pub top: u8,
    pub rows: u8,
    pub room: u8,
    pub beside: u8,
    pub from_column: u8,
    pub from_row: u8,
    pub columns: u8,
    pub high: u8,
    pub end: u16,
}

record!(PlaceRoom, 12, r => {
    let first = r.u8()?;
    let last = r.u8()?;
    let top = r.u8()?;
    let rows = r.u8()?;
    let room = r.u8()?;
    let beside = r.u8()?;
    let from_column = r.u8()?;
    let from_row = r.u8()?;
    let columns = r.u8()?;
    let high = r.u8()?;
    let end = r.u16()?;
    PlaceRoom { first, last, top, rows, room, beside, from_column, from_row, columns, high, end }
});

#[derive(Clone, Debug)]
pub struct FieldSidesTables<'a> {
    pub side_set_of_place: Vec<u16>,
    pub side_sets: BlockSet<'a>,
    pub side_looks: BlockSet<'a>,
    pub side_art: BlockSet<'a>,
    pub side_over_art: BlockSet<'a>,
    pub side_tiles: Vec<u16>,
    pub place_rooms: BlockSet<'a>,
}

impl<'a> FieldSidesTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            side_set_of_place: data
                .records::<u16>("side_set_of_place", PLACES as u32)?,
            side_sets: data.blocks("side_sets", 0)?,
            side_looks: data.blocks("side_looks", 0)?,
            side_art: data.blocks("side_art", 0)?,
            side_over_art: data.blocks("side_over_art", 0)?,
            side_tiles: data.records::<u16>("side_tiles", 0)?,
            place_rooms: data.blocks("place_rooms", PLACES as u32)?,
        })
    }

    #[must_use]
    pub fn side_set_for_place(&self, place: usize) -> u16 {
        self.side_set_of_place
            .get(place)
            .copied()
            .unwrap_or(PLACE_HAS_NO_SIDES)
    }

    #[must_use]
    pub fn side_look_at(&self, set: usize, number: usize) -> Option<MapTile> {
        let bytes = self.side_looks.get(set)?;
        let at = number.checked_mul(MapTile::SIZE)?;
        let slice = bytes.get(at..at + MapTile::SIZE)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }

    #[must_use]
    pub fn side_art_block(&self, set: usize) -> Option<&'a [u8]> {
        self.side_art.get(set)
    }

    #[must_use]
    pub fn side_over_art_block(&self, set: usize) -> Option<&'a [u8]> {
        self.side_over_art.get(set)
    }

    #[must_use]
    pub fn side_set(&self, set: usize) -> Option<Vec<PlaceSide>> {
        block_records(&self.side_sets, set)
    }

    #[must_use]
    pub fn place_rooms_of(&self, place: usize) -> Option<Vec<PlaceRoom>> {
        block_records(&self.place_rooms, place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_record_sizes_match_convert_formats() {
        assert_eq!(FigureLook::SIZE, 8);
        assert_eq!(PoseSprite::SIZE, 10);
        assert_eq!(FigureAnimations::SIZE, 6);
        assert_eq!(EnemyBody::SIZE, 6);
        assert_eq!(MovingTile::SIZE, 34);
        assert_eq!(PlaceColourMove::SIZE, 10);
        assert_eq!(GroundSlope::SIZE, 4);
        assert_eq!(ScrollLimits::SIZE, 4);
        assert_eq!(PlaceRecord::SIZE, 14);
        assert_eq!(MapGround::SIZE, 12);
        assert_eq!(PlaceLayout::SIZE, 36);
        assert_eq!(PlaceExit::SIZE, 10);
        assert_eq!(PlaceChest::SIZE, 8);
        assert_eq!(MapTile::SIZE, 24);
        assert_eq!(PlaceSide::SIZE, 12);
        assert_eq!(PlaceRoom::SIZE, 12);
    }

    #[test]
    fn ground_level_size_matches_header() {
        assert_eq!(GroundLevel::SIZE, 2);
    }

    #[test]
    fn loads_field_numbers_from_fixture() {
        use crate::data::format::Data;
        use crate::data::tables::build_file;
        let slopes: Vec<u8> = (0..GROUND_SLOPES)
            .flat_map(|_| [1u8, 1, 2, 1])
            .collect();
        let file = build_file(&[
            ("ground_slopes", 0, 4, slopes),
            ("quarter_directions", 0, QUARTER_STEPS as u32, vec![0; QUARTER_STEPS * QUARTER_STEPS]),
            ("facing_of_angle", 0, 1, vec![1; 256]),
            ("sine_table", 0, 1, vec![0xFF; 256]),
            ("fine_sine_table", 0, 1, vec![2; 1024]),
            ("random_numbers", 0, 1, vec![0; 256]),
            ("small_wave_offsets", 0, 2, vec![0; 64 * 2]),
        ]);
        let data = Data::from_bytes(file).expect("fixture");
        let tables = FieldNumbersTables::load(&data).expect("field numbers");
        assert_eq!(tables.ground_slopes.len(), GROUND_SLOPES);
        assert!(tables.ground_slopes[0].from_right);
        assert_eq!(tables.quarter_directions.len(), QUARTER_STEPS);
        assert_eq!(tables.sine_table[0], -1);
        assert_eq!(tables.small_wave_offsets.len(), 64);
    }

    #[test]
    fn look_sprite_counts_match_header() {
        assert_eq!(look_sprites(0), 4);
        assert_eq!(look_sprites(1), 8);
        assert_eq!(look_sprites(2), 12);
        assert_eq!(look_sprites(3), 24);
    }
}

//! World tables: `world_script`, `world_dial`, `world_figures` and `world_map`.

use super::super::cursor::DataRecord;
use super::super::format::{BlockSet, Data, DataError};
use super::{Cell, read_bool, record, rows};
pub use super::enums::{WorldCommand, WorldEngineScript, WorldObjectKind, WorldRoutine, WorldValue};

// ---- world_script_tables.h ----

pub const WORLD_NUMBERS: usize = 17;
pub const WORLDS: usize = 8;
pub const NO_WORLD_STEP: u16 = 0xFFFF;
pub const WORLD_PICTURES: usize = 166;
pub const PICTURE_ERA_PARTY: usize = WORLD_PICTURES;
pub const PICTURE_ERA_CRAFT: usize = PICTURE_ERA_PARTY + 1;
pub const PICTURE_PLACE_NAME: usize = PICTURE_ERA_PARTY + 2;
pub const PICTURE_SCRIPTS: usize = WORLD_PICTURES + 3;
pub const WORLD_ENGINE_SCRIPTS: usize = 16;
pub const PICTURE_END: u8 = 0;
pub const PICTURE_SHOW: u8 = 1;
pub const PICTURE_NOTHING: u8 = 2;
pub const PICTURE_GO_TO: u8 = 3;
pub const PICTURE_ADD: u8 = 4;
pub const PICTURE_CLEAR: u8 = 5;
pub const PICTURE_PUT_TILES: u8 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldPictureCommand {
    #[default]
    End = 0,
    Show = 1,
    Nothing = 2,
    GoTo = 3,
    Add = 4,
    Clear = 5,
    PutTiles = 6,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldStep {
    pub command: u8,
    pub what: u8,
    pub to: u16,
    pub x: i32,
    pub y: i32,
}

record!(WorldStep, 12, r => {
    let command = r.u8()?;
    let what = r.u8()?;
    let to = r.u16()?;
    let x = r.i32()?;
    let y = r.i32()?;
    WorldStep { command, what, to, x, y }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldTileCopy {
    pub layer: u8,
    pub column: u8,
    pub row: u8,
    pub to_layer: u8,
    pub to_column: u8,
    pub to_row: u8,
    pub width: u8,
    pub height: u8,
}

record!(WorldTileCopy, 8, r => {
    let layer = r.u8()?;
    let column = r.u8()?;
    let row = r.u8()?;
    let to_layer = r.u8()?;
    let to_column = r.u8()?;
    let to_row = r.u8()?;
    let width = r.u8()?;
    let height = r.u8()?;
    WorldTileCopy { layer, column, row, to_layer, to_column, to_row, width, height }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldTilesTo {
    #[default]
    Sprites = 0,
    Layer3 = 1,
    CellsToLayer3 = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldColours {
    #[default]
    OfWorld = 0,
    Beside = 1,
    OfAll = 2,
    AskedFor = 3,
    Fixed = 4,
    OfDial = 5,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldPlaceList {
    #[default]
    Exits = 0,
    Events = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldPictureStep {
    pub command: u8,
    pub count: u8,
    pub to: u16,
    pub x: u16,
}

record!(WorldPictureStep, 6, r => {
    let command = r.u8()?;
    let count = r.u8()?;
    let to = r.u16()?;
    let x = r.u16()?;
    WorldPictureStep { command, count, to, x }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldPart {
    pub x: i8,
    pub y: i8,
    pub hflip: bool,
    pub vflip: bool,
    pub tile: u16,
}

record!(WorldPart, 6, r => {
    let x = r.i8()?;
    let y = r.i8()?;
    let hflip = read_bool(r)?;
    let vflip = read_bool(r)?;
    let tile = r.u16()?;
    WorldPart { x, y, hflip, vflip, tile }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldPicture {
    pub first: u16,
    pub count: u16,
}

record!(WorldPicture, 4, r => {
    let first = r.u16()?;
    let count = r.u16()?;
    WorldPicture { first, count }
});

#[derive(Clone, Debug)]
pub struct WorldScriptTables {
    pub world_steps: Vec<WorldStep>,
    pub world_first_steps: Vec<u16>,
    pub world_engine_scripts: Vec<u16>,
    pub world_event_scripts: Vec<[u16; 2]>,
    pub world_tile_copies: Vec<WorldTileCopy>,
    pub world_picture_scripts: Vec<u16>,
    pub world_picture_steps: Vec<WorldPictureStep>,
    pub world_pictures: Vec<WorldPicture>,
    pub world_parts: Vec<WorldPart>,
}

impl WorldScriptTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            world_steps: data.records::<WorldStep>("world_steps", 0)?,
            world_first_steps: data.records::<u16>("world_first_steps", WORLDS as u32)?,
            world_engine_scripts: data
                .records::<u16>("world_engine_scripts", WORLD_ENGINE_SCRIPTS as u32)?,
            world_event_scripts: data.records::<[u16; 2]>("world_event_scripts", WORLDS as u32)?,
            world_tile_copies: data.records::<WorldTileCopy>("world_tile_copies", 0)?,
            world_picture_scripts: data
                .records::<u16>("world_picture_scripts", PICTURE_SCRIPTS as u32)?,
            world_picture_steps: data.records::<WorldPictureStep>("world_picture_steps", 0)?,
            world_pictures: data.records::<WorldPicture>("world_pictures", 0)?,
            world_parts: data.records::<WorldPart>("world_parts", 0)?,
        })
    }
}

// ---- world_dial_tables.h ----

pub const ERAS: usize = 7;
pub const DIAL_GROUND_SIDE: usize = 32;
pub const DIAL_GROUND_TILES: usize = 32;
pub const DIAL_LISTED_TILES: usize = 64;
pub const NEEDLE_CORNERS: usize = 3;
pub const ERA_MAP_TURN_STEPS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialCorner {
    pub x: i8,
    pub y: i8,
}

record!(DialCorner, 2, r => {
    let x = r.i8()?;
    let y = r.i8()?;
    DialCorner { x, y }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialSign {
    pub x: u8,
    pub y: u8,
    pub lighting: u8,
    pub darkening: u8,
}

record!(DialSign, 4, r => {
    let x = r.u8()?;
    let y = r.u8()?;
    let lighting = r.u8()?;
    let darkening = r.u8()?;
    DialSign { x, y, lighting, darkening }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EraMapSize {
    pub across: i16,
    pub down: i16,
}

record!(EraMapSize, 4, r => {
    let across = r.i16()?;
    let down = r.i16()?;
    EraMapSize { across, down }
});

#[derive(Clone, Debug)]
pub struct WorldDialTables {
    pub dial_sprite_tiles: Vec<super::Tile>,
    pub dial_sprite_tile_count: u32,
    pub dial_colours: Vec<u16>,
    pub dial_ground: Vec<[u8; DIAL_GROUND_SIDE]>,
    pub dial_ground_tiles: Vec<super::Tile>,
    pub dial_places: Vec<[u16; ERAS]>,
    pub dial_angles: Vec<i16>,
    pub dial_needle: Vec<DialCorner>,
    pub dial_signs: Vec<DialSign>,
    pub era_map_sprite_tiles: Vec<super::Tile>,
    pub era_map_colours: Vec<u16>,
    pub era_map_sizes: Vec<EraMapSize>,
    pub era_map_name_places: Vec<u16>,
    pub era_map_names: Vec<u8>,
}

impl WorldDialTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let dial_sprite_tiles = data.records::<super::Tile>("dial_sprite_tiles", 0)?;
        let dial_sprite_tile_count =
            u32::try_from(dial_sprite_tiles.len()).unwrap_or(u32::MAX);
        let places = data.records::<u16>("dial_places", (2 * ERAS) as u32)?;
        Ok(Self {
            dial_sprite_tiles,
            dial_sprite_tile_count,
            dial_colours: data.records::<u16>("dial_colours", 256)?,
            dial_ground: data.records::<[u8; DIAL_GROUND_SIDE]>(
                "dial_ground",
                DIAL_GROUND_SIDE as u32,
            )?,
            dial_ground_tiles: data
                .records::<super::Tile>("dial_ground_tiles", DIAL_GROUND_TILES as u32)?,
            dial_places: rows::<u16, ERAS>(places, "dial_places")?,
            dial_angles: data.records::<i16>("dial_angles", ERAS as u32)?,
            dial_needle: data.records::<DialCorner>("dial_needle", NEEDLE_CORNERS as u32)?,
            dial_signs: data.records::<DialSign>("dial_signs", ERAS as u32)?,
            era_map_sprite_tiles: data.records::<super::Tile>("era_map_sprite_tiles", 2)?,
            era_map_colours: data.records::<u16>("era_map_colours", 16)?,
            era_map_sizes: data
                .records::<EraMapSize>("era_map_sizes", ERA_MAP_TURN_STEPS as u32)?,
            era_map_name_places: data.records::<u16>("era_map_name_places", WORLDS as u32)?,
            era_map_names: data.records::<u8>("era_map_names", WORLDS as u32)?,
        })
    }
}

// ---- world_figures_tables.h ----

pub const WAYS: usize = 4;
pub const DIRECTION_STEPS: usize = 32;
pub const WORLD_NOISE_LINES: usize = 224;
pub const CHANCE_SPEEDS: usize = 16;
pub const GROUND_TILTS: usize = 24;
pub const DOT_PATTERNS: usize = 4;
pub const NAME_LENGTHS: usize = 9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldPace {
    pub x: i16,
    pub y: i16,
}

record!(WorldPace, 4, r => {
    let x = r.i16()?;
    let y = r.i16()?;
    WorldPace { x, y }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldShadow {
    pub below: i16,
    pub picture: u16,
}

record!(WorldShadow, 4, r => {
    let below = r.i16()?;
    let picture = r.u16()?;
    WorldShadow { below, picture }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldSpeed {
    pub x: i32,
    pub y: i32,
}

record!(WorldSpeed, 8, r => {
    let x = r.i32()?;
    let y = r.i32()?;
    WorldSpeed { x, y }
});

#[derive(Clone, Debug)]
pub struct WorldFiguresTables {
    pub world_quarter_directions: Vec<[u8; DIRECTION_STEPS]>,
    pub world_facing_of_angle: Vec<u8>,
    pub world_sines: Vec<i8>,
    pub world_fine_sines: Vec<u8>,
    pub world_chance_numbers: Vec<u8>,
    pub world_noise: Vec<i16>,
    pub world_way_to_look: Vec<u8>,
    pub world_walking_pictures: Vec<[u8; 2]>,
    pub world_standing_pictures: Vec<u8>,
    pub world_epoch_speeds: Vec<WorldPace>,
    pub world_epoch_pictures: Vec<[u8; WAYS]>,
    pub world_dactyl_speeds: Vec<WorldPace>,
    pub world_dactyl_pictures: Vec<u8>,
    pub world_dactyl_shadows: Vec<WorldShadow>,
    pub world_wing_places: Vec<[WorldPace; 2]>,
    pub world_wing_pictures: Vec<[u8; WAYS]>,
    pub world_chance_speeds: Vec<WorldSpeed>,
    pub world_ground_tilts: Vec<u8>,
    pub world_dot_patterns: Vec<[u8; 8]>,
    pub world_name_sprites: Vec<u8>,
    pub world_name_offsets: Vec<i8>,
}

impl WorldFiguresTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let directions = data.records::<u8>(
            "world_quarter_directions",
            (DIRECTION_STEPS * DIRECTION_STEPS) as u32,
        )?;
        let wing_places = data.records::<WorldPace>("world_wing_places", (WAYS * 2) as u32)?;
        Ok(Self {
            world_quarter_directions: super::byte_rows::<DIRECTION_STEPS>(
                directions,
                "world_quarter_directions",
            )?,
            world_facing_of_angle: data.records::<u8>("world_facing_of_angle", 256)?,
            world_sines: data.records::<i8>("world_sines", 256)?,
            world_fine_sines: data.records::<u8>("world_fine_sines", 1024)?,
            world_chance_numbers: data.records::<u8>("world_chance_numbers", 256)?,
            world_noise: data.records::<i16>("world_noise", WORLD_NOISE_LINES as u32)?,
            world_way_to_look: data.records::<u8>("world_way_to_look", WAYS as u32)?,
            world_walking_pictures: data
                .records::<[u8; 2]>("world_walking_pictures", WAYS as u32)?,
            world_standing_pictures: data
                .records::<u8>("world_standing_pictures", WAYS as u32)?,
            world_epoch_speeds: data.records::<WorldPace>("world_epoch_speeds", WAYS as u32)?,
            world_epoch_pictures: data
                .records::<[u8; WAYS]>("world_epoch_pictures", 2)?,
            world_dactyl_speeds: data
                .records::<WorldPace>("world_dactyl_speeds", WAYS as u32)?,
            world_dactyl_pictures: data
                .records::<u8>("world_dactyl_pictures", WAYS as u32)?,
            world_dactyl_shadows: data.records::<WorldShadow>("world_dactyl_shadows", 2)?,
            world_wing_places: rows::<WorldPace, 2>(wing_places, "world_wing_places")?,
            world_wing_pictures: data.records::<[u8; WAYS]>("world_wing_pictures", 2)?,
            world_chance_speeds: data
                .records::<WorldSpeed>("world_chance_speeds", CHANCE_SPEEDS as u32)?,
            world_ground_tilts: data
                .records::<u8>("world_ground_tilts", GROUND_TILTS as u32)?,
            world_dot_patterns: data
                .records::<[u8; 8]>("world_dot_patterns", DOT_PATTERNS as u32)?,
            world_name_sprites: data.records::<u8>("world_name_sprites", NAME_LENGTHS as u32)?,
            world_name_offsets: data.records::<i8>("world_name_offsets", NAME_LENGTHS as u32)?,
        })
    }
}

// ---- world_map_tables.h ----

pub const WORLD_BIG_COLUMNS: usize = 96;
pub const WORLD_BIG_ROWS: usize = 64;
pub const BIG_TILES: usize = 256;
pub const WORLD_TILE_PARTS: usize = 7;
pub const WORLD_PART_TILES: usize = 128;
pub const WORLD_SPRITE_PARTS: usize = 4;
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
pub const WIDE_CLOUDS_COLUMNS: usize = 96;
pub const WIDE_CLOUDS_ROWS: usize = 128;
pub const WORLD_MOST_EXITS: usize = 80;
pub const WORLD_MOST_EVENTS: usize = 1;
pub const WORLD_MOST_MARKS: usize = 1;
pub const EXIT_STARTS_SCRIPT: u16 = 0x1FF;
pub const PLACE_NAMES: usize = 112;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldRecord {
    pub tiles: [u8; WORLD_TILE_PARTS],
    pub layer_3_tiles: u8,
    pub colours: u8,
    pub second_colours: u8,
    pub sprites: [u8; WORLD_SPRITE_PARTS],
    pub big_tiles: u8,
    pub maps: u8,
    pub ground_kinds: u8,
    pub regions: u8,
    pub layer_3_map: u8,
    pub exits: u8,
    pub events: u8,
    pub marks: u8,
    pub first_exit: u16,
    pub first_event: u16,
    pub first_mark: u16,
}

record!(WorldRecord, 28, r => {
    let tiles = <[u8; WORLD_TILE_PARTS] as DataRecord>::read(r)?;
    let layer_3_tiles = r.u8()?;
    let colours = r.u8()?;
    let second_colours = r.u8()?;
    let sprites = <[u8; WORLD_SPRITE_PARTS] as DataRecord>::read(r)?;
    let big_tiles = r.u8()?;
    let maps = r.u8()?;
    let ground_kinds = r.u8()?;
    let regions = r.u8()?;
    let layer_3_map = r.u8()?;
    let exits = r.u8()?;
    let events = r.u8()?;
    let marks = r.u8()?;
    let first_exit = r.u16()?;
    let first_event = r.u16()?;
    let first_mark = r.u16()?;
    WorldRecord {
        tiles,
        layer_3_tiles,
        colours,
        second_colours,
        sprites,
        big_tiles,
        maps,
        ground_kinds,
        regions,
        layer_3_map,
        exits,
        events,
        marks,
        first_exit,
        first_event,
        first_mark,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldExit {
    pub on: bool,
    pub x: u8,
    pub y: u8,
    pub name: u8,
    pub place: u16,
    pub facing: u8,
    pub to_x: u8,
    pub to_y: u8,
}

record!(WorldExit, 10, r => {
    let on = read_bool(r)?;
    let x = r.u8()?;
    let y = r.u8()?;
    let name = r.u8()?;
    let place = r.u16()?;
    let facing = r.u8()?;
    let to_x = r.u8()?;
    let to_y = r.u8()?;
    r.skip(1)?;
    WorldExit { on, x, y, name, place, facing, to_x, to_y }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldEvent {
    pub on: bool,
    pub x: u8,
    pub y: u8,
    pub script: u8,
}

record!(WorldEvent, 4, r => {
    let on = read_bool(r)?;
    let x = r.u8()?;
    let y = r.u8()?;
    let script = r.u8()?;
    WorldEvent { on, x, y, script }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldMark {
    pub on: bool,
    pub x: u8,
    pub y: u8,
    pub value: u8,
}

record!(WorldMark, 4, r => {
    let on = read_bool(r)?;
    let x = r.u8()?;
    let y = r.u8()?;
    let value = r.u8()?;
    WorldMark { on, x, y, value }
});

pub type WorldBigTiles = [[[Cell; 4]; BIG_TILES]; 2];
pub type WorldMaps = [[[u8; WORLD_BIG_COLUMNS]; WORLD_BIG_ROWS]; 2];
pub type WorldGroundKinds = [[u8; 4]; BIG_TILES];
pub type WorldRegions = [[u8; WORLD_BIG_COLUMNS]; WORLD_BIG_ROWS];

#[derive(Clone, Debug)]
pub struct WorldMapTables<'a> {
    pub world_tile_blocks: BlockSet<'a>,
    pub world_sprite_blocks: BlockSet<'a>,
    pub world_colour_blocks: BlockSet<'a>,
    pub world_fixed_colours: Vec<[u16; 16]>,
    pub world_big_tiles: Vec<WorldBigTiles>,
    pub world_maps: Vec<WorldMaps>,
    pub world_ground_kinds: Vec<WorldGroundKinds>,
    pub world_regions: Vec<WorldRegions>,
    pub world_layer_3_maps: BlockSet<'a>,
    pub world_long_layer_3_maps: BlockSet<'a>,
    pub world_wide_clouds_tiles: Vec<super::Tile>,
    pub world_wide_clouds_tile_count: u32,
    pub world_wide_clouds: Vec<Cell>,
    pub world_records: Vec<WorldRecord>,
    pub world_exits: Vec<WorldExit>,
    pub world_events: Vec<WorldEvent>,
    pub world_marks: Vec<WorldMark>,
    pub world_place_names: BlockSet<'a>,
}

impl<'a> WorldMapTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        let fixed_values = data.records::<u16>(
            "world_fixed_colours",
            (FIXED_COLOUR_LINES * 16) as u32,
        )?;
        let wide_clouds_tiles = data.records::<super::Tile>("world_wide_clouds_tiles", 0)?;
        let world_wide_clouds_tile_count =
            u32::try_from(wide_clouds_tiles.len()).unwrap_or(u32::MAX);
        Ok(Self {
            world_tile_blocks: data.blocks("world_tile_blocks", 0)?,
            world_sprite_blocks: data.blocks("world_sprite_blocks", 0)?,
            world_colour_blocks: data.blocks("world_colour_blocks", 0)?,
            world_fixed_colours: rows::<u16, 16>(fixed_values, "world_fixed_colours")?,
            world_big_tiles: data.records::<WorldBigTiles>("world_big_tiles", 0)?,
            world_maps: data.records::<WorldMaps>("world_maps", WORLDS as u32)?,
            world_ground_kinds: data.records::<WorldGroundKinds>("world_ground_kinds", 0)?,
            world_regions: data.records::<WorldRegions>("world_regions", 0)?,
            world_layer_3_maps: data.blocks("world_layer_3_maps", 0)?,
            world_long_layer_3_maps: data.blocks("world_long_layer_3_maps", 0)?,
            world_wide_clouds_tiles: wide_clouds_tiles,
            world_wide_clouds_tile_count,
            world_wide_clouds: data.records::<Cell>(
                "world_wide_clouds",
                (WIDE_CLOUDS_COLUMNS * WIDE_CLOUDS_ROWS) as u32,
            )?,
            world_records: data.records::<WorldRecord>("world_records", WORLDS as u32)?,
            world_exits: data.records::<WorldExit>("world_exits", 0)?,
            world_events: data.records::<WorldEvent>("world_events", 0)?,
            world_marks: data.records::<WorldMark>("world_marks", 0)?,
            world_place_names: data.blocks("world_place_names", PLACE_NAMES as u32)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_record_sizes_match_convert_formats() {
        assert_eq!(WorldStep::SIZE, 12);
        assert_eq!(WorldTileCopy::SIZE, 8);
        assert_eq!(WorldPictureStep::SIZE, 6);
        assert_eq!(WorldPart::SIZE, 6);
        assert_eq!(WorldPicture::SIZE, 4);
        assert_eq!(DialCorner::SIZE, 2);
        assert_eq!(DialSign::SIZE, 4);
        assert_eq!(EraMapSize::SIZE, 4);
        assert_eq!(WorldPace::SIZE, 4);
        assert_eq!(WorldShadow::SIZE, 4);
        assert_eq!(WorldSpeed::SIZE, 8);
        assert_eq!(WorldRecord::SIZE, 28);
        assert_eq!(WorldExit::SIZE, 10);
        assert_eq!(WorldEvent::SIZE, 4);
        assert_eq!(WorldMark::SIZE, 4);
        assert_eq!(<WorldBigTiles as DataRecord>::SIZE, 2 * 256 * 4 * 6);
        assert_eq!(<WorldMaps as DataRecord>::SIZE, 2 * 64 * 96);
        assert_eq!(<WorldGroundKinds as DataRecord>::SIZE, 256 * 4);
        assert_eq!(<WorldRegions as DataRecord>::SIZE, 64 * 96);
    }
}

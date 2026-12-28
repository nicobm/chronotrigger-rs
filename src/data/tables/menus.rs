//! Pause and menu tables: `pause`, `menu_lists`, `menu_pictures` and
//! `menu_screens`.

use super::super::cursor::DataRecord;
use super::super::format::{BlockSet, Data, DataError};
use super::{CHARACTERS, Glyph, Tile, read_bool, record};
pub use super::enums::{MenuList, MenuTextCodes};

// ---- pause_tables.h ----

pub const PAUSE_FIRST_LETTER: usize = 0x20;
pub const PAUSE_LETTERS: usize = 0x100 - PAUSE_FIRST_LETTER;
pub const PAUSE_LETTER_COLOURS: usize = 4;
pub const LATIN_GLYPHS: usize = 256;
pub const KANA_GLYPHS: usize = 768;
pub const PAUSE_WINDOW_DESIGNS: usize = 8;
pub const PAUSE_WINDOW_TILES: usize = 20;
pub const PAUSE_WINDOW_COLOURS: usize = 8;
pub const PAUSE_WINDOW_PATTERN: usize = 4;
pub const PAUSE_WINDOW_SHADES: usize = 16;
pub const PAUSE_HAND_TILES: usize = 4;
pub const PAUSE_HAND_COLOURS: usize = 4;
pub const PAUSE_FACES: usize = 7;
pub const PAUSE_FACE_TILES: usize = 4;
pub const PAUSE_FACE_COLOURS: usize = 16;
pub const PAUSE_CHAPTERS: usize = 26;
pub const PAUSE_ERAS: usize = 8;
pub const PAUSE_PLACES: usize = 512;
pub const PAUSE_STORY_NAME: usize = 24;
pub const PAUSE_NO_LETTER: u16 = 0xFFFF;
pub const PAUSE_COLOURS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PauseColour {
    #[default]
    White = 0,
    Dim = 1,
    Large = 2,
    Yellow = 3,
}

#[derive(Clone, Debug)]
pub struct PauseTables {
    pub pause_letters_latin: Vec<Tile>,
    pub pause_letters_kana: Option<Vec<Tile>>,
    pub pause_letter_colours: Vec<[u16; PAUSE_LETTER_COLOURS]>,
    pub pause_glyphs_latin: Vec<Glyph>,
    pub pause_glyphs_kana: Option<Vec<Glyph>>,
    pub pause_widths_latin: Vec<u8>,
    pub pause_window_tiles: Vec<[Tile; PAUSE_WINDOW_TILES]>,
    pub pause_window_colours: Vec<[u16; PAUSE_WINDOW_COLOURS]>,
    pub pause_window_pattern: Vec<u8>,
    pub pause_window_shades: Vec<i8>,
    pub pause_hand: Vec<Tile>,
    pub pause_hand_colours: Vec<u16>,
    pub pause_faces: Vec<[Tile; PAUSE_FACE_TILES]>,
    pub pause_face_colours: Vec<[u16; PAUSE_FACE_COLOURS]>,
    pub pause_chapters: Vec<[u16; PAUSE_STORY_NAME]>,
    pub pause_chapter_starts: Vec<u8>,
    pub pause_eras: Vec<[u16; PAUSE_STORY_NAME]>,
    pub pause_place_eras: Vec<u8>,
}

impl PauseTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        // A game.dat made from the US cartridge alone has no Japanese-only
        // sections (`pause_letters_kana`) and only the 256 Latin glyphs. Keep
        // the absence explicit; a full game.dat has both.
        let has_letters_kana = data
            .sections()
            .iter()
            .any(|section| section.name == "pause_letters_kana");
        let has_glyphs_kana = data.sections().iter().any(|section| {
            section.name == "text_glyphs"
                && usize::try_from(section.count).ok() == Some(KANA_GLYPHS)
        });
        let pause_letters_kana = if has_letters_kana {
            Some(data.records::<Tile>("pause_letters_kana", PAUSE_LETTERS as u32)?)
        } else {
            None
        };
        let pause_glyphs_kana = if has_glyphs_kana {
            Some(data.records_of::<Glyph>(true, "text_glyphs", KANA_GLYPHS as u32)?)
        } else {
            None
        };
        Ok(Self {
            pause_letters_latin: data.records::<Tile>(
                "pause_letters_latin",
                PAUSE_LETTERS as u32,
            )?,
            pause_letters_kana,
            pause_letter_colours: data.records::<[u16; PAUSE_LETTER_COLOURS]>(
                "pause_letter_colours",
                PAUSE_COLOURS as u32,
            )?,
            pause_glyphs_latin: data.records_of::<Glyph>(
                false,
                "text_glyphs",
                LATIN_GLYPHS as u32,
            )?,
            pause_glyphs_kana,
            pause_widths_latin: data.records_of::<u8>(
                false,
                "text_glyph_widths",
                LATIN_GLYPHS as u32,
            )?,
            pause_window_tiles: data.records::<[Tile; PAUSE_WINDOW_TILES]>(
                "pause_window_tiles",
                PAUSE_WINDOW_DESIGNS as u32,
            )?,
            pause_window_colours: data.records::<[u16; PAUSE_WINDOW_COLOURS]>(
                "pause_window_colours",
                PAUSE_WINDOW_DESIGNS as u32,
            )?,
            pause_window_pattern: data.records::<u8>(
                "pause_window_pattern",
                (PAUSE_WINDOW_PATTERN * PAUSE_WINDOW_PATTERN) as u32,
            )?,
            pause_window_shades: data
                .records::<i8>("pause_window_shades", PAUSE_WINDOW_SHADES as u32)?,
            pause_hand: data.records::<Tile>("pause_hand", PAUSE_HAND_TILES as u32)?,
            pause_hand_colours: data
                .records::<u16>("pause_hand_colours", PAUSE_HAND_COLOURS as u32)?,
            pause_faces: data.records::<[Tile; PAUSE_FACE_TILES]>(
                "pause_faces",
                PAUSE_FACES as u32,
            )?,
            pause_face_colours: data.records::<[u16; PAUSE_FACE_COLOURS]>(
                "pause_face_colours",
                PAUSE_FACES as u32,
            )?,
            pause_chapters: data.records::<[u16; PAUSE_STORY_NAME]>(
                "pause_chapters",
                PAUSE_CHAPTERS as u32,
            )?,
            pause_chapter_starts: data
                .records::<u8>("pause_chapter_starts", PAUSE_CHAPTERS as u32)?,
            pause_eras: data
                .records::<[u16; PAUSE_STORY_NAME]>("pause_eras", PAUSE_ERAS as u32)?,
            pause_place_eras: data.records::<u8>("pause_place_eras", PAUSE_PLACES as u32)?,
        })
    }
}

// ---- menu_lists_tables.h ----

pub const HELP_TECHNIQUE_KINDS: usize = 0x76;
pub const HELP_FIRST_SLOT: usize = 0x0E;
pub const CHAPTER_NAMES: usize = 26;
pub const CHAPTER_NO_DATA: usize = 26;
pub const PLACE_NAMES: usize = 4;
pub const NAME_COLUMNS_ENGLISH: usize = 10;
pub const NAME_COLUMNS_JAPANESE: usize = 12;
pub const NAME_LETTER_ROWS: usize = 8;
pub const SHOPS: usize = 24;
pub const LEVELS: usize = 100;
pub const PLACES_WITH_ERA: usize = 512;
pub const EXCHANGE_WAVES: usize = 64;
pub const NUMBER_HEIGHTS: usize = 84;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechniqueHeal {
    pub heals: u8,
    pub amount: u8,
}

record!(TechniqueHeal, 2, r => {
    let heals = r.u8()?;
    let amount = r.u8()?;
    TechniqueHeal { heals, amount }
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MenuNotice {
    Name = 0,
    FirstMode = 1,
    SecondMode = 2,
    WhichFile = 3,
    WhomToReplace = 4,
    CannotBeDone = 5,
}

pub const NOTICE_NAME_SECOND_LINE: u8 = 3;

#[derive(Clone, Debug)]
pub struct MenuListsTables<'a> {
    pub menu_item_help: BlockSet<'a>,
    pub menu_technique_help: BlockSet<'a>,
    pub menu_setting_help: BlockSet<'a>,
    pub menu_notices: BlockSet<'a>,
    pub menu_chapter_names: BlockSet<'a>,
    pub menu_era_names: BlockSet<'a>,
    pub menu_item_kinds: BlockSet<'a>,
    pub menu_place_names: BlockSet<'a>,
    pub menu_name_letters: Vec<u8>,
    pub menu_shop_wares: BlockSet<'a>,
    pub menu_technique_heals: Vec<TechniqueHeal>,
    pub menu_bare_hand_attack: Vec<u16>,
    pub menu_chapter_starts: Vec<u8>,
    pub menu_place_eras: Vec<u8>,
    pub menu_exchange_waves: Vec<i16>,
    pub menu_number_heights: Vec<u8>,
    pub menu_first_techniques: Vec<u8>,
}

impl<'a> MenuListsTables<'a> {
    pub fn load(data: &'a Data, japanese: bool) -> Result<Self, DataError> {
        let notices = if japanese { 4 } else { 7 };
        let chapters = CHAPTER_NAMES + usize::from(!japanese);
        let eras = if japanese { 9 } else { 8 };
        let name_letters = NAME_LETTER_ROWS
            * if japanese {
                2 * NAME_COLUMNS_JAPANESE
            } else {
                NAME_COLUMNS_ENGLISH
            };
        Ok(Self {
            menu_item_help: data.blocks("menu_item_help", ITEMS_COUNT)?,
            menu_technique_help: data.blocks("menu_technique_help", 130)?,
            menu_setting_help: data.blocks("menu_setting_help", 50)?,
            menu_notices: data.blocks("menu_notices", notices as u32)?,
            menu_chapter_names: data.blocks("menu_chapter_names", chapters as u32)?,
            menu_era_names: data.blocks("menu_era_names", eras as u32)?,
            menu_item_kinds: data.blocks("menu_item_kinds", ITEMS_COUNT)?,
            menu_place_names: data.blocks("menu_place_names", PLACE_NAMES as u32)?,
            menu_name_letters: data.records::<u8>("menu_name_letters", name_letters as u32)?,
            menu_shop_wares: data.blocks("menu_shop_wares", SHOPS as u32)?,
            menu_technique_heals: data
                .records::<TechniqueHeal>("menu_technique_heals", TECHNIQUES_COUNT)?,
            menu_bare_hand_attack: data
                .records::<u16>("menu_bare_hand_attack", LEVELS as u32)?,
            menu_chapter_starts: data
                .records::<u8>("menu_chapter_starts", CHAPTER_NAMES as u32)?,
            menu_place_eras: data
                .records::<u8>("menu_place_eras", PLACES_WITH_ERA as u32)?,
            menu_exchange_waves: data
                .records::<i16>("menu_exchange_waves", EXCHANGE_WAVES as u32)?,
            menu_number_heights: data
                .records::<u8>("menu_number_heights", NUMBER_HEIGHTS as u32)?,
            menu_first_techniques: data
                .records::<u8>("menu_first_techniques", CHARACTERS as u32)?,
        })
    }
}

const ITEMS_COUNT: u32 = 242;
const TECHNIQUES_COUNT: u32 = 117;

// ---- menu_pictures_tables.h ----

pub const LOADED_TILES: usize = 1024;
pub const LOADED_FRONT_TILES: usize = 256;
pub const LOADED_SPRITE_TILES: usize = 512;
pub const FACES: usize = 8;
pub const FACE_SIDE: usize = 6;
pub const FACE_TILES: usize = FACE_SIDE * FACE_SIDE;
pub const SHOP_NUMBER_TILES: usize = 136;
pub const SHOP_HUNDREDS: usize = 110;
pub const MODE_TILES: usize = 48;
pub const EXCHANGE_TILES: usize = 96;
pub const NO_DATA_TILES: usize = 7;
pub const MENU_WINDOW_DESIGNS: usize = 8;
pub const MENU_DESIGN_COLOURS: usize = 8;
pub const MENU_DESIGN_TILES: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ElementPicture {
    pub tile: u16,
    pub look: u8,
    pub unused: u8,
}

record!(ElementPicture, 4, r => {
    let tile = r.u16()?;
    let look = r.u8()?;
    let unused = r.u8()?;
    ElementPicture { tile, look, unused }
});

#[derive(Clone, Debug)]
pub struct MenuPicturesTables {
    pub menu_loaded_tiles: Vec<Tile>,
    pub menu_loaded_front_tiles: Vec<Tile>,
    pub menu_loaded_sprite_tiles: Vec<Tile>,
    pub menu_first_colours: Vec<u16>,
    pub menu_face_tiles: Vec<[Tile; FACE_TILES]>,
    pub menu_face_colours: Vec<[u16; 16]>,
    pub menu_shop_number_tiles: Vec<Tile>,
    pub menu_mode_tiles: Vec<Tile>,
    pub menu_exchange_tiles: Vec<Tile>,
    pub menu_no_data_tiles: Option<Vec<Tile>>,
    pub menu_window_colours: Vec<[u16; MENU_DESIGN_COLOURS]>,
    pub menu_hand_colours: Vec<u16>,
    pub menu_low_colours: Vec<u16>,
    pub menu_letter_colours: Vec<u16>,
    pub menu_second_letter_colours: Vec<u16>,
    pub menu_settings_colours: Vec<u16>,
    pub menu_dull_choice_colours: Vec<u16>,
    pub menu_choice_colours: Vec<[u16; 8]>,
    pub menu_choice_edge_colours: Vec<u16>,
    pub menu_small_picture_colours: Vec<[u16; 16]>,
    pub menu_technique_colours: Vec<u16>,
    pub menu_second_technique_colours: Vec<u16>,
    pub menu_files_colours: Vec<u16>,
    pub menu_mode_colours: Vec<u16>,
    pub menu_number_colours: Vec<u16>,
    pub menu_exchange_colours: Vec<u16>,
    pub menu_element_pictures: Vec<ElementPicture>,
    pub menu_element_colours: Vec<u16>,
}

impl MenuPicturesTables {
    pub fn load(data: &Data, japanese: bool) -> Result<Self, DataError> {
        let no_data = if japanese {
            Some(data.records::<Tile>("menu_no_data_tiles", NO_DATA_TILES as u32)?)
        } else {
            None
        };
        let element_pictures = if japanese { 4 } else { 5 };
        let element_colours = if japanese { 4 * 8 } else { 5 * 16 };
        Ok(Self {
            menu_loaded_tiles: data
                .records::<Tile>("menu_loaded_tiles", LOADED_TILES as u32)?,
            menu_loaded_front_tiles: data
                .records::<Tile>("menu_loaded_front_tiles", LOADED_FRONT_TILES as u32)?,
            menu_loaded_sprite_tiles: data
                .records::<Tile>("menu_loaded_sprite_tiles", LOADED_SPRITE_TILES as u32)?,
            menu_first_colours: data.records::<u16>("menu_first_colours", 256)?,
            menu_face_tiles: data
                .records::<[Tile; FACE_TILES]>("menu_face_tiles", FACES as u32)?,
            menu_face_colours: data.records::<[u16; 16]>("menu_face_colours", FACES as u32)?,
            menu_shop_number_tiles: data
                .records::<Tile>("menu_shop_number_tiles", SHOP_NUMBER_TILES as u32)?,
            menu_mode_tiles: data.records::<Tile>("menu_mode_tiles", MODE_TILES as u32)?,
            menu_exchange_tiles: data
                .records::<Tile>("menu_exchange_tiles", EXCHANGE_TILES as u32)?,
            menu_no_data_tiles: no_data,
            menu_window_colours: data.records::<[u16; MENU_DESIGN_COLOURS]>(
                "menu_window_colours",
                MENU_WINDOW_DESIGNS as u32,
            )?,
            menu_hand_colours: data.records::<u16>("menu_hand_colours", 16)?,
            menu_low_colours: data.records::<u16>("menu_low_colours", 4)?,
            menu_letter_colours: data.records::<u16>("menu_letter_colours", 4)?,
            menu_second_letter_colours: data
                .records::<u16>("menu_second_letter_colours", 4)?,
            menu_settings_colours: data.records::<u16>("menu_settings_colours", 24)?,
            menu_dull_choice_colours: data.records::<u16>("menu_dull_choice_colours", 8)?,
            menu_choice_colours: data
                .records::<[u16; 8]>("menu_choice_colours", 6)?,
            menu_choice_edge_colours: data.records::<u16>("menu_choice_edge_colours", 3)?,
            menu_small_picture_colours: data.records::<[u16; 16]>(
                "menu_small_picture_colours",
                CHARACTERS as u32,
            )?,
            menu_technique_colours: data.records::<u16>("menu_technique_colours", 8)?,
            menu_second_technique_colours: data
                .records::<u16>("menu_second_technique_colours", 8)?,
            menu_files_colours: data.records::<u16>("menu_files_colours", 16)?,
            menu_mode_colours: data.records::<u16>("menu_mode_colours", 16)?,
            menu_number_colours: data.records::<u16>("menu_number_colours", 4)?,
            menu_exchange_colours: data.records::<u16>("menu_exchange_colours", 8)?,
            menu_element_pictures: data
                .records::<ElementPicture>("menu_element_pictures", element_pictures)?,
            menu_element_colours: data
                .records::<u16>("menu_element_colours", element_colours)?,
        })
    }
}

// ---- menu_screens_tables.h ----

pub const MENU_LISTS: usize = 61;
pub const LIST_MAIN_CHOICES: usize = 0;
pub const LIST_MAIN_CHOSEN: usize = 1;
pub const LIST_ORDER_WHOM: usize = 18;
pub const LIST_ORDER_CANNOT: usize = 19;
pub const LIST_FILES_WHICH: usize = 41;
pub const LIST_SHOP_FACTS: usize = 53;
pub const LIST_NAME: usize = 58;
pub const LIST_NAME_ENTERED: usize = 59;
pub const LIST_MODE: usize = 60;
pub const LINE_RUNS: usize = 24;
pub const HAND_EDGE: u8 = 0x80;
pub const SHADED_PARTS: usize = 12;
pub const MENU_TEXTS: usize = 64;
pub const MATHS_HALF: u8 = 0x40;
pub const MATHS_DARKER: u8 = 0x80;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum MenuCommandKind {
    #[default]
    Fill = 0,
    Copy = 1,
    Window = 2,
    Frame = 3,
    Inside = 4,
    Swap = 5,
    Text = 6,
    Place = 7,
    Lines = 8,
    Kept = 9,
    KeptBefore = 10,
    KeptEdges = 11,
    Hands = 12,
    Mix = 13,
    Shading = 14,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum MenuLineKind {
    #[default]
    Off = 0,
    ScrollX1 = 1,
    ScrollY1 = 2,
    ScrollX2 = 3,
    ScrollY2 = 4,
    ScrollX3 = 5,
    ScrollY3 = 6,
    Scrolls1 = 7,
    Mode = 8,
    Layers = 9,
    Edges = 10,
    SecondRight = 11,
    Maths = 12,
    MathsLight = 13,
}

pub const COMMAND_FILL: u8 = 0;
pub const COMMAND_COPY: u8 = 1;
pub const COMMAND_WINDOW: u8 = 2;
pub const COMMAND_FRAME: u8 = 3;
pub const COMMAND_INSIDE: u8 = 4;
pub const COMMAND_SWAP: u8 = 5;
pub const COMMAND_TEXT: u8 = 6;
pub const COMMAND_PLACE: u8 = 7;
pub const COMMAND_LINES: u8 = 8;
pub const COMMAND_KEPT: u8 = 9;
pub const COMMAND_KEPT_BEFORE: u8 = 10;
pub const COMMAND_KEPT_EDGES: u8 = 11;
pub const COMMAND_HANDS: u8 = 12;
pub const COMMAND_MIX: u8 = 13;
pub const COMMAND_SHADING: u8 = 14;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuCommand {
    pub kind: u8,
    pub look: u8,
    pub design: u8,
    pub how: u8,
    pub column: u8,
    pub row: u8,
    pub width: u8,
    pub height: u8,
    pub from_column: u8,
    pub from_row: u8,
    pub tile: u16,
    pub number: u16,
}

record!(MenuCommand, 14, r => {
    let kind = r.u8()?;
    let look = r.u8()?;
    let design = r.u8()?;
    let how = r.u8()?;
    let column = r.u8()?;
    let row = r.u8()?;
    let width = r.u8()?;
    let height = r.u8()?;
    let from_column = r.u8()?;
    let from_row = r.u8()?;
    let tile = r.u16()?;
    let number = r.u16()?;
    MenuCommand {
        kind,
        look,
        design,
        how,
        column,
        row,
        width,
        height,
        from_column,
        from_row,
        tile,
        number,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineRun {
    pub lines: u8,
    pub each: bool,
    pub value: [i16; 4],
}

record!(LineRun, 10, r => {
    let lines = r.u8()?;
    let each = read_bool(r)?;
    let value = <[i16; 4] as DataRecord>::read(r)?;
    LineRun { lines, each, value }
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunList {
    pub count: u8,
    pub run: [LineRun; LINE_RUNS],
}

impl Default for RunList {
    fn default() -> Self {
        Self {
            count: 0,
            run: [LineRun::default(); LINE_RUNS],
        }
    }
}

impl DataRecord for RunList {
    const SIZE: usize = 1 + 1 + LINE_RUNS * LineRun::SIZE;

    fn read(reader: &mut super::super::cursor::Reader<'_>) -> Option<Self> {
        let count = reader.u8()?;
        reader.skip(1)?;
        let run = <[LineRun; LINE_RUNS] as DataRecord>::read(reader)?;
        Some(Self { count, run })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandPlace {
    pub x: u8,
    pub y: u8,
    pub up: u8,
    pub down: u8,
    pub left: u8,
    pub right: u8,
}

record!(HandPlace, 6, r => {
    let x = r.u8()?;
    let y = r.u8()?;
    let up = r.u8()?;
    let down = r.u8()?;
    let left = r.u8()?;
    let right = r.u8()?;
    HandPlace { x, y, up, down, left, right }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuMix {
    pub window_use: [u8; 6],
    pub window: [[u8; 2]; 2],
    pub main: u8,
    pub sub: u8,
    pub window_main: u8,
    pub window_sub: u8,
    pub math_off: u8,
    pub math_with_sub: bool,
    pub maths: u8,
    pub light: u8,
}

record!(MenuMix, 18, r => {
    let window_use = <[u8; 6] as DataRecord>::read(r)?;
    let window = <[[u8; 2]; 2] as DataRecord>::read(r)?;
    let main = r.u8()?;
    let sub = r.u8()?;
    let window_main = r.u8()?;
    let window_sub = r.u8()?;
    let math_off = r.u8()?;
    let math_with_sub = read_bool(r)?;
    let maths = r.u8()?;
    let light = r.u8()?;
    MenuMix {
        window_use,
        window,
        main,
        sub,
        window_main,
        window_sub,
        math_off,
        math_with_sub,
        maths,
        light,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShadedPart {
    pub window: bool,
    pub lines: u8,
}

record!(ShadedPart, 2, r => {
    let window = read_bool(r)?;
    let lines = r.u8()?;
    ShadedPart { window, lines }
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuShading {
    pub count: u8,
    pub part: [ShadedPart; SHADED_PARTS],
}

impl Default for MenuShading {
    fn default() -> Self {
        Self {
            count: 0,
            part: [ShadedPart::default(); SHADED_PARTS],
        }
    }
}

impl DataRecord for MenuShading {
    const SIZE: usize = 1 + SHADED_PARTS * ShadedPart::SIZE;

    fn read(reader: &mut super::super::cursor::Reader<'_>) -> Option<Self> {
        let count = reader.u8()?;
        let part = <[ShadedPart; SHADED_PARTS] as DataRecord>::read(reader)?;
        Some(Self { count, part })
    }
}

#[derive(Clone, Debug)]
pub struct MenuScreensTables<'a> {
    pub menu_commands: Vec<MenuCommand>,
    pub menu_list_starts: Vec<u16>,
    pub menu_run_lists: Vec<RunList>,
    pub menu_hand_places: Vec<HandPlace>,
    pub menu_mixes: Vec<MenuMix>,
    pub menu_shadings: Vec<MenuShading>,
    pub menu_texts: BlockSet<'a>,
}

impl<'a> MenuScreensTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        let menu_list_starts = data
            .records::<u16>("menu_list_starts", (MENU_LISTS + 1) as u32)?;
        let count = menu_list_starts
            .get(MENU_LISTS)
            .copied()
            .ok_or(DataError::WrongShape {
                name: String::from("menu_list_starts"),
                expected: MENU_LISTS + 1,
                found: menu_list_starts.len(),
                expected_count: 0,
                found_count: 0,
            })?;
        Ok(Self {
            menu_commands: data.records::<MenuCommand>("menu_commands", u32::from(count))?,
            menu_list_starts,
            menu_run_lists: data.records::<RunList>("menu_run_lists", 0)?,
            menu_hand_places: data.records::<HandPlace>("menu_hand_places", 0)?,
            menu_mixes: data.records::<MenuMix>("menu_mixes", 0)?,
            menu_shadings: data.records::<MenuShading>("menu_shadings", 0)?,
            menu_texts: data.blocks("menu_texts", MENU_TEXTS as u32)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_record_sizes_match_reference_asserts() {
        assert_eq!(TechniqueHeal::SIZE, 2);
        assert_eq!(ElementPicture::SIZE, 4);
        assert_eq!(MenuCommand::SIZE, 14);
        assert_eq!(LineRun::SIZE, 10);
        assert_eq!(RunList::SIZE, 242);
        assert_eq!(HandPlace::SIZE, 6);
        assert_eq!(MenuMix::SIZE, 18);
        assert_eq!(ShadedPart::SIZE, 2);
        assert_eq!(MenuShading::SIZE, 25);
    }
}

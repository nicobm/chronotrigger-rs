//! `native/ct/src/menu`: the game's menus. This module holds the shared
//! pages, the window commands, the line transfers, the lists that slide and
//! the sprite and colour helpers the menu modules build on.

use crate::data::tables::menus::{
    EXCHANGE_TILES, FACE_SIDE, FACE_TILES, FACES, HAND_EDGE, LINE_RUNS, MATHS_DARKER,
    MATHS_HALF, MENU_LISTS, MENU_TEXTS, MenuMix, MenuShading,
    RunList, SHADED_PARTS, LineRun, HandPlace,
};
use crate::video::lines::Cell;
use crate::video::picture::{
    Picture, TileMapId, TileSetId, VideoResources, LAYER_1, LAYER_2, LAYER_3,
    SCREEN_COLUMNS, SCREEN_LINES,
};

pub mod bag_items;
pub mod button_setting;
pub mod choose_file;
pub mod field_jobs;
pub mod figure_slots;
pub mod healing;
pub mod help_text;
pub mod item_list;
pub mod item_screen;
pub mod item_use;
pub mod list_slide;
pub mod main_screen;
pub mod member_values;
pub mod memory_setup;
pub mod menu_open;
pub mod name_entry;
pub mod mode_choice;
pub mod equip_choice;
pub mod equip_drawing;
pub mod equip_opening;
pub mod equip_screen;
pub mod exchange_screen;
pub mod order_drawing;
pub mod order_moves;
pub mod order_screen;
pub mod pad_cursor;
pub mod picture_fade;
pub mod picture_transfers;
pub mod pictures_made;
pub mod save_files;
pub mod save_screen;
pub mod save_slots;
pub mod screen_loading;
pub mod second_hand;
pub mod settings_choices;
pub mod settings_screen;
pub mod shop_count;
pub mod shop_lists;
pub mod shop_members;
pub mod shop_sums;
pub mod shop_steps;
pub mod sound_effects;
pub mod task_loop;
pub mod tech_known;
pub mod tech_lists;
pub mod tech_members;
pub mod tech_screen;
pub mod tech_steps;
pub mod tech_target;
pub mod text_codes;
pub mod text_numbers;
pub mod tile_blocks;
pub mod window_commands;
pub use picture_transfers::{menu_show, MenuPart};

pub const MENU_ROW: usize = 32;
pub const PAGE_ROWS: usize = 64;
pub const PAGE_CELLS: usize = MENU_ROW * PAGE_ROWS;
pub const MENU_PAGES: usize = 3;

pub const LOOK_PAGE: u8 = 0x03;
pub const LOOK_PALETTE: u8 = 0x1C;
pub const LOOK_FIRST_PALETTE: u8 = 0x04;
pub const LOOK_IN_FRONT: u8 = 0x20;
pub const LOOK_HFLIP: u8 = 0x40;
pub const LOOK_VFLIP: u8 = 0x80;

pub const TILES_LOADED: u16 = 0;
pub const TILES_DESIGNS: u16 = 0x300;
pub const TILES_WINDOW: u16 = 0x3DC;
pub const DESIGN_TILES: u16 = 20;
pub const WINDOW_DESIGNS: usize = 8;
pub const DESIGN_COLOURS: usize = 8;
pub const TILES_FACES: u16 = crate::data::tables::menus::LOADED_TILES as u16;
pub const TILES_SHOP_NUMBERS: u16 = TILES_FACES + (FACES * FACE_TILES) as u16;
pub const TILES_MODE: u16 = TILES_SHOP_NUMBERS + 136;
pub const TILES_QUESTION: u16 = TILES_MODE + 48;
pub const MENU_TILES: usize = TILES_QUESTION as usize + 128;
pub const FRONT_LOADED: u16 = 0;
pub const FRONT_HELP: u16 = crate::data::tables::menus::LOADED_FRONT_TILES as u16;
pub const FRONT_SETTING_CHOICE: u16 = FRONT_HELP + 128;
pub const FRONT_CHAPTERS: u16 = FRONT_SETTING_CHOICE + 64;
pub const FRONT_SLOT_NUMBERS: u16 = FRONT_CHAPTERS + 3 * 64;
pub const FRONT_ERA: u16 = FRONT_SLOT_NUMBERS + 3 * 64;
pub const FRONT_NOTICE: u16 = FRONT_ERA + 64;
pub const FRONT_EXCHANGE: u16 = FRONT_NOTICE + 128;
pub const MENU_FRONT_TILES: usize = FRONT_EXCHANGE as usize + EXCHANGE_TILES;
pub const LOADED_SPRITE_TILES: u16 = crate::data::tables::menus::LOADED_SPRITE_TILES as u16;
pub const MENU_FIGURES: usize = 9;
pub const SPRITES_FIGURES: u16 = 80;
pub const FIGURE_SPRITES: usize = 24;
pub const FIGURE_TILES: usize = 256;
pub const FIGURE_PALETTE: u8 = 8;
pub const FIGURE_SHOP: usize = 7;
pub const FIGURE_ALONE: usize = 8;
pub const FIGURES_CHARACTERS: u8 = 0;
pub const FIGURES_PERSONS: u8 = 1;
pub const NO_ROW: u8 = 0xFF;
pub const MENU_SPRITE_TILES: usize = LOADED_SPRITE_TILES as usize + MENU_FIGURES * FIGURE_TILES;

pub const SPRITE_TILE_HAND: u16 = 0x20;
pub const SPRITE_TILE_ARROW: u16 = 0x22;
pub const SPRITE_TILE_DIGITS: u16 = 0x174;
pub const SPRITE_HAND: u8 = 28;
pub const SPRITE_SECOND_HAND: u8 = 29;
pub const SPRITE_ARROWS: u8 = 30;
pub const SPRITES_NUMBERS: u8 = 32;
pub const SLOT_FADE: u8 = 0;
pub const SLOT_MAIN: u8 = 1;
pub const SLOT_TEXT: u8 = 2;
pub const SLOT_HAND: u8 = 3;
pub const SLOT_BAR: u8 = 4;
pub const SLOT_FIGURES: u8 = 5;
pub const SLOT_SECOND_HAND: u8 = 6;
pub const SLOT_NUMBERS: u8 = 7;
pub const TASK_NONE: u8 = 0;
pub const TASK_FADE_IN: u8 = 1;
pub const TASK_MAIN: u8 = 2;
pub const TASK_SPRITES: u8 = 3;
pub const TASK_HELP: u8 = 4;
pub const TASK_SETTING_TEXT: u8 = 5;
pub const TASK_SETTING_CHOICE: u8 = 6;
pub const TASK_EXCHANGE_SONG: u8 = 7;
pub const TASK_EXCHANGE_PATTERN: u8 = 8;
pub const TASK_SCROLL_BAR: u8 = 9;
pub const TASK_FIGURES: u8 = 10;
pub const TASK_BAG_HAND: u8 = 11;
pub const TASK_ORDER_HAND: u8 = 12;
pub const TASK_SHOP_HAND: u8 = 13;
pub const TASK_ALL_HANDS: u8 = 14;
pub const TASK_NUMBERS: u8 = 15;
pub const HELP_COLUMNS: usize = 32;
pub const HELP_TILES: usize = 2 * HELP_COLUMNS;
pub const BAG_ROWS_IN_SIGHT: u8 = 10;
pub const BAG_PLACES: usize = 256;
pub const ITEMS: usize = 242;
pub const FIRST_USED_ITEM: u8 = 0xBC;
pub const ITEM_FOR_MENU: u8 = 0x02;
pub const USE_SHELTER: u8 = 0x08;
pub const MOST_OF_ONE: u8 = 99;
pub const MOST_MONEY: u32 = 9_999_999;
pub const GOES_RIGHT: u8 = 0;
pub const GOES_LEFT: u8 = 1;
pub const GOES_DOWN: u8 = 2;
pub const GOES_UP: u8 = 3;
pub const GOES_NOWHERE: u8 = 0x80;

/// What starting a menu task asks of the task loop.
pub trait MenuTaskStartHost {
    fn menu_task_start(&mut self, slot: u8, task: u8);
}

pub const SPRITES_CHOICES: u8 = 0;
pub const SPRITES_CLEARED: u8 = 16;
pub const MENU_SPRITES: usize = 80 + MENU_FIGURES * 24;
pub const MENU_HANDS: usize = 32;

pub const LINES_SHADING: u8 = 0;
pub const MENU_LINES: usize = 7;
pub const LINE_VALUES: usize = 32;
pub const LINES_SCROLL_X_1: u8 = 1;
pub const LINES_SCROLL_X_2: u8 = 3;
pub const LINES_SCROLL_X_3: u8 = 5;
pub const LINES_SCROLL_Y_1: u8 = 2;
pub const LINES_SCROLL_Y_2: u8 = 4;
pub const LINES_SCROLL_Y_3: u8 = 6;
pub const LINES_SCROLLS_1: u8 = 7;
pub const LINES_MODE: u8 = 8;
pub const LINES_LAYERS: u8 = 9;
pub const LINES_EDGES: u8 = 10;
pub const LINES_SECOND_RIGHT: u8 = 11;
pub const LINES_MATHS: u8 = 12;
pub const LINES_MATHS_LIGHT: u8 = 13;

pub const SHIFT_ROWS: usize = 4;
pub const SHIFTS_SETTINGS: usize = 0;
pub const SHIFTS_FIRST: usize = 1;
pub const SHIFTS_SECOND: usize = 2;
pub const SHIFTS_THIRD: usize = 3;
pub const SCROLL_SHIFTS_SETTINGS: i32 = 0x180;
pub const SCROLL_SHIFTS_FIRST: i32 = 0x1D0;
pub const SCROLL_SHIFTS_SECOND: i32 = 0x1E0;
pub const SCROLL_SHIFTS_THIRD: i32 = 0x1F0;
pub const SCROLL_TOP: i16 = -1;

pub const PRESSED_EDGE: u8 = 0x80;
pub const PRESSED_UP: u8 = 0x08;
pub const PRESSED_DOWN: u8 = 0x04;
pub const PRESSED_LEFT: u8 = 0x02;
pub const PRESSED_RIGHT: u8 = 0x01;

pub const TEXT_ONE_ROW: u8 = 0x80;
pub const LETTER_BLANK: u8 = 0xFF;
pub const NO_LIMIT: u8 = 0;

pub const MENU_CONFIRM: u8 = 0x80;
pub const MENU_CANCEL: u8 = 0x40;
pub const MENU_PAGE_UP: u8 = 0x02;
pub const MENU_PAGE_DOWN: u8 = 0x01;

pub const NUMBER_BYTES: u8 = 0x03;
pub const NUMBER_ZERO_BLANK: u8 = 0x08;
pub const NUMBER_ZEROS: u8 = 0x80;
pub const NUMBER_DIGITS_BITS: u8 = 7;

pub const FIRST_LAYOUT: [u8; 8] = [0x80, 0x08, 0x40, 0x08, 0x02, 0x04, 0x10, 0x20];

pub const fn menu_at(layer: usize, column: usize, row: usize) -> u16 {
    (layer * PAGE_CELLS + row * MENU_ROW + column) as u16
}

pub const fn menu_cell(tile: u16, look: u8) -> Cell {
    Cell {
        tile,
        palette: (look & LOOK_PALETTE) >> 2,
        priority: if look & LOOK_IN_FRONT != 0 { 1 } else { 0 },
        hflip: if look & LOOK_HFLIP != 0 { 1 } else { 0 },
        vflip: if look & LOOK_VFLIP != 0 { 1 } else { 0 },
    }
}

pub const fn menu_letter_cell(letter: u8, look: u8) -> Cell {
    menu_cell((letter as u16) | (look as u16 & LOOK_PAGE as u16) << 8, look)
}

pub const fn number_digits(digits: u8) -> u8 {
    (digits - 1) << 4 | 3
}

/// `MenuLines`: what changes from line to line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuLines {
    pub kind: u8,
    pub runs: RunList,
}

/// One of the menus' little figures (`MenuFigure`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuFigure {
    pub there: bool,
    pub list: u8,
    pub number: u8,
    pub x: i16,
    pub y: i16,
    pub movement: u8,
    pub once: bool,
    pub step_after: u8,
    pub facing: u8,
    pub still: bool,
    pub hidden: bool,
    pub palette: u8,
    pub movement_shown: u8,
    pub step: u8,
    pub frames_left: u8,
    pub pose_shown: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShiftedColumn {
    pub layers: u8,
    pub scroll: i16,
}

/// The menu's shared memory: its pages, line tables, shading, and the
/// picture transfer state that every screen draws into.
#[derive(Clone, Debug)]
pub struct MenuState {
    pub cells: Vec<Cell>,
    pub tiles: TileSetId,
    pub front_tiles: TileSetId,
    pub sprite_tiles: TileSetId,
    pub maps: [TileMapId; MENU_PAGES],
    pub row_shown: [[i8; PAGE_ROWS]; MENU_PAGES],
    pub lines: [MenuLines; MENU_LINES],
    pub lines_on: u8,
    pub line_values: [i16; LINE_VALUES],
    pub slide_table: RunList,
    pub slide_table_before: RunList,
    pub edge_table: RunList,
    pub shading_plan: MenuShading,
    pub mix: MenuMix,
    pub base: u16,
    pub line_light: [i8; SCREEN_LINES],
    pub strip_begins: [bool; SCREEN_LINES],
    pub shifted: [[[ShiftedColumn; SCREEN_COLUMNS]; 2]; SHIFT_ROWS],
    pub list_slide: list_slide::ListSlide,
    pub slide_rows_kept: [LineRun; LINE_RUNS],
    pub pattern_frames: u32,
    pub hand_places: [HandPlace; MENU_HANDS],
    pub hand_place_count: u8,
    pub cursor: pad_cursor::CursorState,
    pub second_hand: second_hand::SecondHandState,
    pub sound: sound_effects::MenuSoundState,
    pub tech: tech_lists::MenuTechState,
    pub heal: healing::MenuHealState,
    pub figures: [MenuFigure; MENU_FIGURES],
    pub repeat_afresh: bool,
    pub pad_now: u16,
    pub button_repeat_wait: u8,
    pub help: help_text::HelpState,
    pub member_before: u8,
    pub equipment_place_before: u8,
    pub menu_screen: u8,
    pub menu_step: u8,
    pub shop: shop_lists::MenuShopState,
    pub shop_sums: shop_sums::ShopSumState,
    pub settings: settings_screen::MenuSettingsState,
    pub pad_new: u16,
    pub order: order_screen::MenuOrderState,
    pub exchange: exchange_screen::MenuExchangeState,
    pub main_choice: u8,
    pub member_cursor: u8,
    pub member_scroll: u8,
    pub member_last_scroll: u8,
    pub equip_choice: equip_choice::MenuEquipChoiceState,
    pub save_files: save_files::MenuSaveFilesState,
    pub save_place: u8,
    pub save_cursor: u8,
    pub save_places_used: [bool; 3],
    pub new_game_allowed: bool,
    pub finished_game_asked: bool,
    pub name: name_entry::MenuNameState,
    pub leave_button_held: bool,
    pub open: menu_open::MenuOpenState,
}

impl MenuState {
    pub fn new(resources: &mut VideoResources) -> Self {
        let tiles = resources.add_tile_set(16, MENU_TILES as u32);
        let front_tiles = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let sprite_tiles = resources.add_tile_set(16, MENU_SPRITE_TILES as u32);
        let maps = [
            resources.add_tile_map(MENU_ROW as u16, PAGE_ROWS as u16),
            resources.add_tile_map(MENU_ROW as u16, PAGE_ROWS as u16),
            resources.add_tile_map(MENU_ROW as u16, PAGE_ROWS as u16),
        ];
        Self {
            cells: vec![Cell::default(); MENU_PAGES * PAGE_CELLS],
            tiles,
            front_tiles,
            sprite_tiles,
            maps,
            row_shown: [[ROW_STAYS; PAGE_ROWS]; MENU_PAGES],
            lines: [MenuLines::default(); MENU_LINES],
            lines_on: 0,
            line_values: [0; LINE_VALUES],
            slide_table: RunList::default(),
            slide_table_before: RunList::default(),
            edge_table: RunList::default(),
            shading_plan: MenuShading::default(),
            mix: MenuMix::default(),
            base: 0,
            line_light: [0; SCREEN_LINES],
            strip_begins: [false; SCREEN_LINES],
            shifted: [[[ShiftedColumn::default(); SCREEN_COLUMNS]; 2]; SHIFT_ROWS],
            list_slide: list_slide::ListSlide::default(),
            slide_rows_kept: [LineRun::default(); LINE_RUNS],
            pattern_frames: 0,
            hand_places: [HandPlace::default(); MENU_HANDS],
            hand_place_count: 0,
            cursor: pad_cursor::CursorState::default(),
            second_hand: second_hand::SecondHandState::default(),
            sound: sound_effects::MenuSoundState::default(),
            tech: tech_lists::MenuTechState::default(),
            heal: healing::MenuHealState::default(),
            figures: [MenuFigure::default(); MENU_FIGURES],
            repeat_afresh: false,
            pad_now: 0,
            button_repeat_wait: 0,
            help: help_text::HelpState::default(),
            member_before: 0xFF,
            equipment_place_before: 0,
            menu_screen: 0,
            menu_step: 0,
            shop: shop_lists::MenuShopState::default(),
            shop_sums: shop_sums::ShopSumState::default(),
            settings: settings_screen::MenuSettingsState::default(),
            pad_new: 0,
            order: order_screen::MenuOrderState::default(),
            exchange: exchange_screen::MenuExchangeState::default(),
            main_choice: 0,
            member_cursor: 0,
            member_scroll: 0,
            member_last_scroll: 0,
            equip_choice: equip_choice::MenuEquipChoiceState::default(),
            save_files: save_files::MenuSaveFilesState::default(),
            save_place: 0,
            save_cursor: 0,
            save_places_used: [false; 3],
            new_game_allowed: false,
            finished_game_asked: false,
            name: name_entry::MenuNameState::default(),
            leave_button_held: false,
            open: menu_open::MenuOpenState::default(),
        }
    }

    pub fn cell(&self, at: u16) -> Cell {
        let len = self.cells.len();
        if len == 0 {
            return Cell::default();
        }
        self.cells[usize::from(at) % len]
    }

    pub fn cell_mut(&mut self, at: u16) -> Option<&mut Cell> {
        let len = self.cells.len();
        if len == 0 {
            return None;
        }
        self.cells.get_mut(usize::from(at) % len)
    }
}

pub const ROW_STAYS: i8 = -1;

/// Writes colours into a picture's palette (`MenuColours`).
pub fn menu_colours(picture: &mut Picture, first: usize, colours: &[u16]) {
    for (offset, value) in colours.iter().enumerate() {
        if let Some(slot) = picture.colours.get_mut(first + offset) {
            *slot = *value;
        }
    }
}

pub const fn half_as_bright(colour: u16) -> u16 {
    (colour >> 1) & 0x3DEF
}

/// Keeps the table constants used by the menu modules visible in one place.
pub const fn menu_list_count() -> usize {
    MENU_LISTS
}

pub const fn menu_text_count() -> usize {
    MENU_TEXTS
}

pub const fn shaded_part_count() -> usize {
    SHADED_PARTS
}

pub const fn maths_half() -> u8 {
    MATHS_HALF
}

pub const fn maths_darker() -> u8 {
    MATHS_DARKER
}

pub const fn hand_edge() -> u8 {
    HAND_EDGE
}

pub const fn face_side() -> usize {
    FACE_SIDE
}

pub const fn layer_one() -> usize {
    LAYER_1
}

pub const fn layer_two() -> usize {
    LAYER_2
}

pub const fn layer_three() -> usize {
    LAYER_3
}

pub const fn tile_set_ids(tiles: TileSetId, front: TileSetId) -> (TileSetId, TileSetId) {
    (tiles, front)
}

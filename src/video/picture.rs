//! `native/ct/src/video/picture.c`: the picture as the game sets it.
//!
//! Engine handles and raw pointers are replaced by safe arena IDs
//! ([`TileSetId`], [`TileMapId`]) and owned vectors. All tile sets and maps
//! live in [`VideoResources`], part of the game's owned state.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::video::lines::{
    ColourRegion, LineSet, LineValues, LINE_BLEND_LAYERS, LINE_BG3_PRIORITY, LINE_BLANK, LINE_BRIGHTNESS,
    LINE_CLIP, LINE_FIXED, LINE_HALF, LINE_MAIN, LINE_MASK_MAIN, LINE_MASK_SUB, LINE_MODE, LINE_MOSAIC,
    LINE_M7_A, LINE_M7_B, LINE_M7_C, LINE_M7_CENTRE_X, LINE_M7_CENTRE_Y, LINE_M7_D, LINE_M7_EXTBG,
    LINE_M7_FLIP_X, LINE_M7_FLIP_Y, LINE_M7_OUTSIDE, LINE_M7_SCROLL_X, LINE_M7_SCROLL_Y, LINE_PALETTE,
    LINE_PREVENT, LINE_SCROLL_X, LINE_SCROLL_Y, LINE_SPRITES_MAIN, LINE_SPRITES_SUB, LINE_SUB,
    LINE_SUBTRACT, LINE_TILE_SIZE, LINE_USE_FIXED, LINE_WIN1_LEFT, LINE_WIN1_RIGHT, LINE_WIN2_LEFT,
    LINE_WIN2_RIGHT, LINE_WIN_USE, MIDDLE_LEFT, MIDDLE_RIGHT, MARGIN_ROWS_MOST, LINES_FIRST, LINES_KEPT,
    LINES_LAST, SIDE_GROUND_CELLS, SPRITE_PALETTES, WINDOW_USE_COUNT,
};
use crate::video::view::View;

pub use crate::video::lines::{Cell, Tile};

pub const SCREEN_WIDTH: usize = 256;
pub const SCREEN_LINES: usize = 224;
pub const SCREEN_COLUMNS: usize = 32;
pub const MARGIN_ROWS: i32 = 2048;

pub const TILES_SENT: usize = 16;
pub const TILE_ROWS: usize = 4096;
pub const MAX_TILES_PER_SET: u32 = (TILE_ROWS * TILES_SENT) as u32;
pub const SETS_MOST: usize = 1024;
pub const MAPS_MOST: usize = 1024;

pub const SPRITES: usize = 1024;
pub const SPRITE_SETS_MORE: usize = 15;
pub const LAYERS: usize = 4;
pub const LAYER_1: usize = 0;
pub const LAYER_2: usize = 1;
pub const LAYER_3: usize = 2;
pub const LAYER_4: usize = 3;
pub const LAYER_SPRITES: usize = 4;
pub const LAYER_BACKDROP: usize = 5;

pub const SHOW_1: u8 = 1;
pub const SHOW_2: u8 = 2;
pub const SHOW_3: u8 = 4;
pub const SHOW_4: u8 = 8;
pub const SHOW_SPRITES: u8 = 16;
pub const SHOW_BACKDROP: u8 = 32;

pub const PICTURE_LEFT: i32 = -0x4000;
pub const PICTURE_RIGHT: i32 = 0x4000;

pub const WINDOW_HAS_COLUMNS: u8 = 0;
pub const WINDOW_HAS_EDGES: u8 = 1;
pub const WINDOW_HAS_ROWS: u8 = 2;

pub const GROUND_REPEATS: u8 = 0;
pub const GROUND_ENDS: u8 = 1;
pub const GROUND_TILE_0: u8 = 2;

pub const SHIFTS_MOST: usize = 4 * SCREEN_COLUMNS * SCREEN_LINES / 8;

/// Window-selection bits of `Picture::window_use` (`NSHVC_WIN1`..`NSHVC_WIN2_INVERT`).
pub const WINDOW_WIN1: u8 = 1;
pub const WINDOW_WIN1_INVERT: u8 = 2;
pub const WINDOW_WIN2: u8 = 4;
pub const WINDOW_WIN2_INVERT: u8 = 8;

static PICTURE_VERSION: AtomicU32 = AtomicU32::new(0);

pub fn picture_version() -> u32 {
    PICTURE_VERSION.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileSetId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileMapId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileSet {
    pub colours: u16,
    pub count: u32,
    pub tiles: Vec<Tile>,
    pub changed: [u64; TILE_ROWS / 64],
    pub version: u32,
}

impl TileSet {
    #[must_use]
    pub fn new(colours: u16, count: u32) -> Self {
        Self {
            colours,
            count,
            tiles: vec![Tile::default(); usize::try_from(count).unwrap_or(0)],
            changed: [0; TILE_ROWS / 64],
            version: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileMap {
    pub width: u16,
    pub height: u16,
    pub cells: Vec<Cell>,
    pub changed_from: u16,
    pub changed_to: u16,
    pub version: u32,
}

impl TileMap {
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        let len = usize::from(width) * usize::from(height);
        Self {
            width,
            height,
            cells: vec![Cell::default(); len],
            changed_from: 0,
            changed_to: 0,
            version: 0,
        }
    }
}

/// All tile sets and maps, owned by the game state instead of scattered
/// engine handles.
#[derive(Clone, Debug, Default)]
pub struct VideoResources {
    sets: Vec<TileSet>,
    maps: Vec<TileMap>,
}

impl VideoResources {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_tile_set(&mut self, colours: u16, count: u32) -> TileSetId {
        let id = TileSetId(self.sets.len() as u32);
        self.sets.push(TileSet::new(colours, count));
        id
    }

    pub fn add_tile_map(&mut self, width: u16, height: u16) -> TileMapId {
        let id = TileMapId(self.maps.len() as u32);
        self.maps.push(TileMap::new(width, height));
        id
    }

    #[must_use]
    pub fn tile_set(&self, id: TileSetId) -> Option<&TileSet> {
        self.sets.get(id.0 as usize)
    }

    pub fn tile_set_mut(&mut self, id: TileSetId) -> Option<&mut TileSet> {
        self.sets.get_mut(id.0 as usize)
    }

    #[must_use]
    pub fn tile_map(&self, id: TileMapId) -> Option<&TileMap> {
        self.maps.get(id.0 as usize)
    }

    pub fn tile_map_mut(&mut self, id: TileMapId) -> Option<&mut TileMap> {
        self.maps.get_mut(id.0 as usize)
    }

    pub fn tile_at(&mut self, set: TileSetId, tile: u32) -> Option<&mut Tile> {
        self.tile_set_mut(set)?.tiles.get_mut(tile as usize)
    }

    #[must_use]
    pub fn tile(&self, set: TileSetId, tile: u32) -> Option<Tile> {
        self.tile_set(set)?.tiles.get(tile as usize).copied()
    }

    pub fn tiles_changed(&mut self, set_id: TileSetId, first: u32, count: u32) {
        if count == 0 {
            return;
        }
        let version = picture_version();
        let Some(set) = self.tile_set_mut(set_id) else {
            return;
        };
        let last = first.saturating_add(count.saturating_sub(1));
        for row in (first / TILES_SENT as u32)..=(last / TILES_SENT as u32) {
            let row_usize = row as usize;
            if row_usize < TILE_ROWS
                && let Some(word) = set.changed.get_mut(row_usize / 64)
            {
                *word |= 1u64 << (row_usize % 64);
            }
        }
        set.version = version;
    }

    pub fn tiles_write(&mut self, set: TileSetId, first: u32, tiles: &[Tile]) {
        if let Some(target) = self.tile_set_mut(set) {
            let start = first as usize;
            for (offset, tile) in tiles.iter().enumerate() {
                if let Some(slot) = target.tiles.get_mut(start + offset) {
                    *slot = *tile;
                }
            }
        }
        self.tiles_changed(set, first, tiles.len() as u32);
    }

    pub fn tiles_clear(&mut self, set: TileSetId, first: u32, count: u32) {
        if let Some(target) = self.tile_set_mut(set) {
            let start = first as usize;
            for tile in target.tiles.iter_mut().skip(start).take(count as usize) {
                *tile = Tile::default();
            }
        }
        self.tiles_changed(set, first, count);
    }

    pub fn map_at(&mut self, map: TileMapId, x: u32, y: u32) -> Option<&mut Cell> {
        let map = self.tile_map_mut(map)?;
        let width = u32::from(map.width).max(1);
        let height = u32::from(map.height).max(1);
        let index = (y % height) * width + (x % width);
        map.cells.get_mut(index as usize)
    }

    #[must_use]
    pub fn map_cell(&self, map: TileMapId, x: u32, y: u32) -> Option<Cell> {
        let map = self.tile_map(map)?;
        let width = u32::from(map.width).max(1);
        let height = u32::from(map.height).max(1);
        let index = (y % height) * width + (x % width);
        map.cells.get(index as usize).copied()
    }

    pub fn map_changed(&mut self, map_id: TileMapId, y: u32, rows: u32) {
        if rows == 0 {
            return;
        }
        let version = picture_version();
        let Some(map) = self.tile_map_mut(map_id) else {
            return;
        };
        let height = u32::from(map.height);
        let mut from = y % height.max(1);
        let mut to = from.saturating_add(rows);
        map.version = version;
        if to > height {
            from = 0;
            to = height;
        }
        if map.changed_from == map.changed_to {
            map.changed_from = from as u16;
            map.changed_to = to as u16;
            return;
        }
        if from < u32::from(map.changed_from) {
            map.changed_from = from as u16;
        }
        if to > u32::from(map.changed_to) {
            map.changed_to = to as u16;
        }
    }

    pub fn map_put(&mut self, map: TileMapId, x: u32, y: u32, cell: Cell) {
        if let Some(slot) = self.map_at(map, x, y) {
            *slot = cell;
        }
        self.map_changed(map, y, 1);
    }

    pub fn map_fill(&mut self, map: TileMapId, x: u32, y: u32, width: u32, height: u32, cell: Cell) {
        for row in 0..height {
            for column in 0..width {
                if let Some(slot) = self.map_at(map, x + column, y + row) {
                    *slot = cell;
                }
            }
        }
        self.map_changed(map, y, height);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sprite {
    pub x: i16,
    pub y: i16,
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub hflip: bool,
    pub vflip: bool,
    pub large: bool,
    pub shown: bool,
    pub wide: u8,
    pub high: u8,
    pub set: u8,
    pub x_part: u8,
    pub y_part: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowEdge {
    pub left: f32,
    pub right: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowRow {
    pub upper: WindowEdge,
    pub lower: WindowEdge,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowRound {
    pub form: RoundForm,
    pub x: i16,
    pub y: i16,
    pub radius: u16,
    pub length: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RoundForm {
    #[default]
    Circle = 0,
    FlatBelow = 1,
    Flat = 2,
    Long = 3,
}

impl RoundForm {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::FlatBelow,
            2 => Self::Flat,
            3 => Self::Long,
            _ => Self::Circle,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowSpan {
    pub left: i16,
    pub right: i16,
}

impl WindowSpan {
    pub const NOTHING: Self = Self { left: 1, right: 0 };

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.left > self.right
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundEdge {
    pub x: f32,
    pub y: f32,
    pub across_x: f32,
    pub across_y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Figure {
    pub tiles: Option<TileSetId>,
    pub tile: u16,
    pub wide: u8,
    pub high: u8,
    pub first_colour: u8,
    pub layer: u8,
    pub corner: [[f32; 2]; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    pub on: bool,
    pub tiles: Option<TileSetId>,
    pub map: Option<TileMapId>,
    pub layer: u8,
    pub outside: u8,
    pub first: i16,
    pub end: i16,
    pub keeps_mode: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode7 {
    pub tiles: Option<TileSetId>,
    pub map: Option<TileMapId>,
    pub a: i16,
    pub b: i16,
    pub c: i16,
    pub d: i16,
    pub centre_x: i16,
    pub centre_y: i16,
    pub scroll_x: i16,
    pub scroll_y: i16,
    pub scroll_x_part: u8,
    pub scroll_y_part: u8,
    pub outside: u8,
    pub flip_x: bool,
    pub flip_y: bool,
    pub two_priorities: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureCut {
    pub left: i16,
    pub right: i16,
    pub top: i16,
    pub foot: i16,
}

/// How the columns beside the screen get their vertical scroll: the
/// reference's `side_scroll_y` callback, or a table read by column with the
/// end values held (the title's waves).
#[derive(Clone, Debug)]
pub enum SideScrollY {
    Function(fn(i32) -> i16),
    Columns(Vec<i16>),
}

impl SideScrollY {
    #[must_use]
    pub fn value(&self, column: i32) -> i16 {
        match self {
            Self::Function(f) => f(column),
            Self::Columns(columns) => {
                if columns.is_empty() {
                    return 0;
                }
                let at = if column < 0 {
                    0
                } else {
                    (column as usize).min(columns.len() - 1)
                };
                columns.get(at).copied().unwrap_or(0)
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub tiles: Option<TileSetId>,
    pub map: Option<TileMapId>,
    pub first_tile: u16,
    pub big_tiles: bool,
    pub scroll_x: i16,
    pub scroll_y: i16,
    pub scroll_x_part: u8,
    pub scroll_y_part: u8,
    pub mosaic: u8,
    pub by_column: bool,
    pub column_scroll_y: [i16; SCREEN_COLUMNS],
    pub side_scroll_y: Option<SideScrollY>,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            tiles: None,
            map: None,
            first_tile: 0,
            big_tiles: false,
            scroll_x: 0,
            scroll_y: 0,
            scroll_x_part: 0,
            scroll_y_part: 0,
            mosaic: 0,
            by_column: false,
            column_scroll_y: [0; SCREEN_COLUMNS],
            side_scroll_y: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub left: i32,
    pub right: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PictureShift {
    pub first_line: i16,
    pub end_line: i16,
    pub first_dot: i16,
    pub end_dot: i16,
    pub scroll: i16,
    pub layers: u8,
    pub across: bool,
}

#[derive(Clone, Debug)]
pub struct LineTable {
    pub values: Vec<i32>,
    pub beside: Vec<i32>,
    pub on: bool,
    pub beside_on: bool,
    pub tall_on: bool,
}

impl Default for LineTable {
    fn default() -> Self {
        Self {
            values: vec![0; LINES_KEPT],
            beside: vec![0; LINES_KEPT],
            on: false,
            beside_on: false,
            tall_on: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub brightness: u8,
    pub off: bool,
    pub cut_on: bool,
    pub cut: PictureCut,
    pub wide: bool,
    pub tall: bool,
    pub at_foot: bool,
    pub at_head: bool,
    pub head_rows: i16,
    pub lowered_first: i16,
    pub lowered_end: i16,
    pub lowered_by: i16,
    pub side_ground_on: bool,
    pub side_ground: [[Cell; SIDE_GROUND_CELLS]; SIDE_GROUND_CELLS],
    pub side_ground_line: i16,
    pub side_picture: Option<Vec<Cell>>,
    pub mode: u8,
    pub layer_3_front: bool,
    pub layer: [Layer; LAYERS],
    pub mode7: Mode7,
    pub ground: Ground,
    pub figures: Vec<Figure>,
    pub main: u8,
    pub sub: u8,
    pub colours: [u16; 256],
    pub more_colours: [u16; (SPRITE_PALETTES - 8) * 16],
    pub sprite_tiles: Option<TileSetId>,
    pub more_sprite_tiles: [Option<TileSetId>; SPRITE_SETS_MORE],
    pub sprite_small: u8,
    pub sprite_large: u8,
    pub sprites: [Sprite; SPRITES],
    pub side_sprites: Vec<Sprite>,
    pub window: [Window; 2],
    pub window_use: [u8; WINDOW_USE_COUNT],
    pub window_main: u8,
    pub window_sub: u8,
    pub math_subtract: bool,
    pub math_half: bool,
    pub math_with_sub: bool,
    pub math_layers: u8,
    pub math_black: ColourRegion,
    pub math_off: ColourRegion,
    pub fixed_colour: u16,
    pub window_has_edges: [u8; 2],
    pub lines: Vec<LineTable>,
    pub middle_left: i16,
    pub middle_right: i16,
    pub ground_edges: Vec<GroundEdge>,
    pub window_edges: [Vec<WindowEdge>; 2],
    pub window_rows: [Vec<WindowRow>; 2],
    pub shifts: Vec<PictureShift>,
}

impl Default for Picture {
    fn default() -> Self {
        Self::new()
    }
}

impl Picture {
    #[must_use]
    pub fn new() -> Self {
        Self {
            brightness: 0,
            off: true,
            cut_on: false,
            cut: PictureCut::default(),
            wide: false,
            tall: false,
            at_foot: false,
            at_head: false,
            head_rows: 0,
            lowered_first: 0,
            lowered_end: 0,
            lowered_by: 0,
            side_ground_on: false,
            side_ground: [[Cell::default(); SIDE_GROUND_CELLS]; SIDE_GROUND_CELLS],
            side_ground_line: 0,
            side_picture: None,
            mode: 1,
            layer_3_front: false,
            layer: std::array::from_fn(|_| Layer::default()),
            mode7: Mode7::default(),
            ground: Ground::default(),
            figures: Vec::new(),
            main: 0,
            sub: 0,
            colours: [0; 256],
            more_colours: [0; (SPRITE_PALETTES - 8) * 16],
            sprite_tiles: None,
            more_sprite_tiles: [None; SPRITE_SETS_MORE],
            sprite_small: 8,
            sprite_large: 16,
            sprites: [Sprite::default(); SPRITES],
            side_sprites: Vec::new(),
            window: [Window { left: 1, right: 0 }; 2],
            window_use: [0; WINDOW_USE_COUNT],
            window_main: 0,
            window_sub: 0,
            math_subtract: false,
            math_half: false,
            math_with_sub: false,
            math_layers: 0,
            math_black: ColourRegion::Never,
            math_off: ColourRegion::Never,
            fixed_colour: 0,
            window_has_edges: [WINDOW_HAS_COLUMNS; 2],
            lines: (0..crate::video::lines::LINE_FIELDS)
                .map(|_| LineTable::default())
                .collect(),
            middle_left: MIDDLE_LEFT as i16,
            middle_right: MIDDLE_RIGHT as i16,
            ground_edges: Vec::new(),
            window_edges: [Vec::new(), Vec::new()],
            window_rows: [Vec::new(), Vec::new()],
            shifts: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
        self.lines_off_all();
        self.shifts.clear();
    }

    #[must_use]
    pub fn first_column(&self, view: &View) -> i32 {
        if self.wide { -i32::from(view.margin) } else { 0 }
    }

    #[must_use]
    pub fn last_column(&self, view: &View) -> i32 {
        SCREEN_WIDTH as i32 - 1
            + if self.wide {
                i32::from(view.margin)
            } else {
                0
            }
    }

    #[must_use]
    pub fn rows_above(&self, view: &View) -> i32 {
        let all = 2 * i32::from(view.margin_rows);
        if self.at_head {
            i32::from(self.head_rows).min(all)
        } else if self.at_foot {
            all
        } else {
            i32::from(view.margin_rows)
        }
    }

    #[must_use]
    pub fn rows_below(&self, view: &View) -> i32 {
        2 * i32::from(view.margin_rows) - self.rows_above(view)
    }

    #[must_use]
    pub fn first_line(&self, view: &View) -> i32 {
        if self.tall { -self.rows_above(view) } else { 0 }
    }

    #[must_use]
    pub fn last_line(&self, view: &View) -> i32 {
        SCREEN_LINES as i32 - 1
            + if self.tall {
                self.rows_below(view)
            } else {
                0
            }
    }

    #[must_use]
    pub fn line_present_value(&self, field: u32) -> i32 {
        if field >= LINE_PALETTE {
            return i32::from(
                *self
                    .colours
                    .get(field as usize - LINE_PALETTE as usize)
                    .unwrap_or(&0),
            );
        }
        if (LINE_SCROLL_X..LINE_SCROLL_X + LAYERS as u32).contains(&field) {
            return i32::from(self.layer[(field - LINE_SCROLL_X) as usize].scroll_x);
        }
        if (LINE_SCROLL_Y..LINE_SCROLL_Y + LAYERS as u32).contains(&field) {
            return i32::from(self.layer[(field - LINE_SCROLL_Y) as usize].scroll_y);
        }
        if (LINE_MAIN..LINE_MAIN + LAYERS as u32).contains(&field) {
            return i32::from((self.main >> (field - LINE_MAIN)) & 1);
        }
        if (LINE_SUB..LINE_SUB + LAYERS as u32).contains(&field) {
            return i32::from((self.sub >> (field - LINE_SUB)) & 1);
        }
        if (LINE_MOSAIC..LINE_MOSAIC + LAYERS as u32).contains(&field) {
            return i32::from(self.layer[(field - LINE_MOSAIC) as usize].mosaic);
        }
        if (LINE_TILE_SIZE..LINE_TILE_SIZE + LAYERS as u32).contains(&field) {
            return if self.layer[(field - LINE_TILE_SIZE) as usize].big_tiles {
                16
            } else {
                8
            };
        }
        if (LINE_WIN_USE..LINE_WIN_USE + 6).contains(&field) {
            return i32::from(self.window_use[(field - LINE_WIN_USE) as usize]);
        }
        if (LINE_MASK_MAIN..LINE_MASK_MAIN + 5).contains(&field) {
            return i32::from((self.window_main >> (field - LINE_MASK_MAIN)) & 1);
        }
        if (LINE_MASK_SUB..LINE_MASK_SUB + 5).contains(&field) {
            return i32::from((self.window_sub >> (field - LINE_MASK_SUB)) & 1);
        }
        match field {
            LINE_WIN1_LEFT => self.window[0].left,
            LINE_WIN1_RIGHT => self.window[0].right,
            LINE_WIN2_LEFT => self.window[1].left,
            LINE_WIN2_RIGHT => self.window[1].right,
            LINE_FIXED => i32::from(self.fixed_colour),
            LINE_BRIGHTNESS => i32::from(self.brightness),
            LINE_MODE => i32::from(self.mode),
            LINE_M7_A => i32::from(self.mode7.a),
            LINE_M7_B => i32::from(self.mode7.b),
            LINE_M7_C => i32::from(self.mode7.c),
            LINE_M7_D => i32::from(self.mode7.d),
            LINE_M7_CENTRE_X => i32::from(self.mode7.centre_x),
            LINE_M7_CENTRE_Y => i32::from(self.mode7.centre_y),
            LINE_M7_SCROLL_X => i32::from(self.mode7.scroll_x),
            LINE_M7_SCROLL_Y => i32::from(self.mode7.scroll_y),
            LINE_M7_OUTSIDE => i32::from(self.mode7.outside),
            LINE_M7_FLIP_X => i32::from(self.mode7.flip_x),
            LINE_M7_FLIP_Y => i32::from(self.mode7.flip_y),
            LINE_M7_EXTBG => i32::from(self.mode7.two_priorities),
            LINE_BLANK => i32::from(self.off),
            LINE_BG3_PRIORITY => i32::from(self.layer_3_front),
            LINE_SUBTRACT => i32::from(self.math_subtract),
            LINE_HALF => i32::from(self.math_half),
            LINE_USE_FIXED => i32::from(!self.math_with_sub),
            LINE_BLEND_LAYERS => i32::from(self.math_layers),
            LINE_CLIP => self.math_black as i32,
            LINE_PREVENT => self.math_off as i32,
            LINE_SPRITES_MAIN => i32::from((self.main >> LAYER_SPRITES) & 1),
            LINE_SPRITES_SUB => i32::from((self.sub >> LAYER_SPRITES) & 1),
            _ => 0,
        }
    }

    /// `picture_lines`: the field's table, initialized with the picture's
    /// present value on first use. Index with screen line numbers (0..224)
    /// or tall rows (`LINES_FIRST..=LINES_LAST`).
    pub fn lines(&mut self, field: u32) -> LineValues<'_> {
        let present = self.line_present_value(field);
        let Some(table) = self.lines.get_mut(field as usize) else {
            return LineValues { values: &mut [] };
        };
        if !table.on {
            let start = MARGIN_ROWS_MOST as usize;
            for slot in table
                .values
                .get_mut(start..start + SCREEN_LINES)
                .unwrap_or(&mut [])
            {
                *slot = present;
            }
            table.on = true;
        }
        LineValues {
            values: &mut table.values,
        }
    }

    /// `picture_lines_tall`: the same table with rows above and below the
    /// screen continued from the first and last screen lines.
    pub fn lines_tall(&mut self, field: u32) -> LineValues<'_> {
        let _ = self.lines(field);
        let Some(table) = self.lines.get_mut(field as usize) else {
            return LineValues { values: &mut [] };
        };
        if !table.tall_on {
            let first = table.values[MARGIN_ROWS_MOST as usize];
            let last = table.values[MARGIN_ROWS_MOST as usize + SCREEN_LINES - 1];
            for line in LINES_FIRST..0 {
                let index = (line - LINES_FIRST) as usize;
                if let Some(slot) = table.values.get_mut(index) {
                    *slot = first;
                }
            }
            for line in SCREEN_LINES as i32..=LINES_LAST {
                let index = (line - LINES_FIRST) as usize;
                if let Some(slot) = table.values.get_mut(index) {
                    *slot = last;
                }
            }
            table.tall_on = true;
        }
        LineValues {
            values: &mut table.values,
        }
    }

    /// `picture_lines_beside`: side-column values for the picture's lines.
    pub fn lines_beside(&mut self, field: u32) -> LineValues<'_> {
        let _ = self.lines(field);
        let Some(table) = self.lines.get_mut(field as usize) else {
            return LineValues { values: &mut [] };
        };
        if !table.beside_on {
            let start = MARGIN_ROWS_MOST as usize;
            let middle: Vec<i32> = table
                .values
                .get(start..start + SCREEN_LINES)
                .unwrap_or(&[])
                .to_vec();
            for (offset, value) in middle.into_iter().enumerate() {
                if let Some(slot) = table.beside.get_mut(start + offset) {
                    *slot = value;
                }
            }
            table.beside_on = true;
        }
        LineValues {
            values: &mut table.beside,
        }
    }

    pub fn lines_off(&mut self, field: u32) {
        if let Some(table) = self.lines.get_mut(field as usize) {
            table.on = false;
            table.beside_on = false;
            table.tall_on = false;
        }
    }

    pub fn lines_off_all(&mut self) {
        self.middle_left = MIDDLE_LEFT as i16;
        self.middle_right = MIDDLE_RIGHT as i16;
        for table in &mut self.lines {
            table.on = false;
            table.beside_on = false;
            table.tall_on = false;
        }
    }

    pub fn middle(&mut self, left: i32, right: i32) {
        self.middle_left = left as i16;
        self.middle_right = right as i16;
    }

    pub fn line_set(&mut self, set: LineSet, line: i32, layers: u8) {
        for layer in 0..=LAYER_SPRITES {
            let field = set.field(layer);
            self.lines(field).set(line, i32::from((layers >> layer) & 1));
        }
    }

    pub fn line_set_tall(&mut self, set: LineSet, line: i32, layers: u8) {
        for layer in 0..=LAYER_SPRITES {
            let field = set.field(layer);
            self.lines_tall(field).set(line, i32::from((layers >> layer) & 1));
        }
    }

    pub fn line_set_beside(&mut self, set: LineSet, line: i32, layers: u8) {
        for layer in 0..=LAYER_SPRITES {
            let field = set.field(layer);
            self.lines_beside(field)
                .set(line, i32::from((layers >> layer) & 1));
        }
    }

    pub fn line_sets_off(&mut self, set: LineSet) {
        for layer in 0..=LAYER_SPRITES {
            self.lines_off(set.field(layer));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shift_lines(
        &mut self,
        first_line: i32,
        end_line: i32,
        layers: u8,
        first_dot: i32,
        end_dot: i32,
        across: bool,
        scroll: i16,
    ) {
        if self.shifts.len() >= SHIFTS_MOST {
            return;
        }
        let clamp = |value: i32, most: i32| -> i16 { value.clamp(0, most) as i16 };
        self.shifts.push(PictureShift {
            first_line: clamp(first_line, SCREEN_LINES as i32),
            end_line: clamp(end_line, SCREEN_LINES as i32),
            first_dot: clamp(first_dot, SCREEN_WIDTH as i32),
            end_dot: clamp(end_dot, SCREEN_WIDTH as i32),
            scroll,
            layers,
            across,
        });
    }

    pub fn shifts_off(&mut self) {
        self.shifts.clear();
    }

    pub fn window_edges(&mut self, window: usize) -> &mut [WindowEdge] {
        if let Some(slot) = self.window_edges.get_mut(window)
            && slot.is_empty()
        {
            *slot = vec![WindowEdge::default(); LINES_KEPT + 1];
        }
        if let Some(flag) = self.window_has_edges.get_mut(window) {
            *flag = WINDOW_HAS_EDGES;
        }
        self.window_edges
            .get_mut(window)
            .map_or(&mut [], Vec::as_mut_slice)
    }

    pub fn window_rows(&mut self, window: usize) -> &mut [WindowRow] {
        if let Some(slot) = self.window_rows.get_mut(window)
            && slot.is_empty()
        {
            *slot = vec![WindowRow::default(); LINES_KEPT];
        }
        if let Some(flag) = self.window_has_edges.get_mut(window) {
            *flag = WINDOW_HAS_ROWS;
        }
        self.window_rows
            .get_mut(window)
            .map_or(&mut [], Vec::as_mut_slice)
    }

    #[must_use]
    pub fn window_edge_at(&self, window: usize, edge: i32) -> WindowEdge {
        let index = (edge - LINES_FIRST) as usize;
        self.window_edges
            .get(window)
            .and_then(|edges| edges.get(index))
            .copied()
            .unwrap_or_default()
    }

    #[must_use]
    pub fn window_row(&self, window: usize, row: i32) -> WindowRow {
        let index = (row - LINES_FIRST) as usize;
        let row_value = if self.window_has_edges.get(window).copied() == Some(WINDOW_HAS_ROWS) {
            self.window_rows
                .get(window)
                .and_then(|rows| rows.get(index))
                .copied()
                .unwrap_or_default()
        } else {
            let edge = self.window_edge_at(window, row);
            WindowRow {
                upper: edge,
                lower: edge,
            }
        };
        pointed(row_value)
    }

    pub fn window_edges_off(&mut self, window: usize) {
        if let Some(flag) = self.window_has_edges.get_mut(window) {
            *flag = WINDOW_HAS_COLUMNS;
        }
    }

    pub fn ground(
        &mut self,
        tiles: TileSetId,
        map: TileMapId,
        first: i32,
        end: i32,
    ) -> &mut [GroundEdge] {
        self.ground.on = true;
        self.ground.tiles = Some(tiles);
        self.ground.map = Some(map);
        self.ground.first = first.clamp(LINES_FIRST, LINES_LAST + 1) as i16;
        self.ground.end = end.clamp(LINES_FIRST, LINES_LAST + 1) as i16;
        if self.ground_edges.is_empty() {
            self.ground_edges = vec![GroundEdge::default(); LINES_KEPT + 1];
        }
        &mut self.ground_edges
    }

    #[must_use]
    pub fn ground_edge(&self, row: i32) -> GroundEdge {
        let index = (row - LINES_FIRST) as usize;
        self.ground_edges.get(index).copied().unwrap_or_default()
    }

    pub fn ground_off(&mut self) {
        self.ground.on = false;
    }

    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn figure(
        tiles: TileSetId,
        tile: u32,
        wide: u32,
        high: u32,
        palette: u32,
        x: f32,
        y: f32,
        size: f32,
        turn: f32,
    ) -> Figure {
        let across = 4.0 * wide as f32 * size;
        let down = 4.0 * high as f32 * size;
        let along = turn.cos();
        let aside = turn.sin();
        let mut figure = Figure {
            tiles: Some(tiles),
            tile: tile as u16,
            wide: wide as u8,
            high: high as u8,
            first_colour: (128 + 16 * palette) as u8,
            layer: 0,
            corner: [[0.0; 2]; 4],
        };
        for (i, corner) in figure.corner.iter_mut().enumerate() {
            let right = if i & 1 != 0 { across } else { -across };
            let below = if i & 2 != 0 { down } else { -down };
            corner[0] = x + right * along - below * aside;
            corner[1] = y + right * aside + below * along;
        }
        figure
    }

    pub fn flip_figure(figure: &mut Figure, across: bool, down: bool) {
        let from = *figure;
        for (i, corner) in figure.corner.iter_mut().enumerate() {
            let src = i ^ usize::from(across) ^ (usize::from(down) << 1);
            *corner = from.corner[src];
        }
    }

    /// `picture_send`: changed flags and versions already track edits in
    /// [`VideoResources`]; the Rust renderer reads them directly.
    pub fn send(&mut self) {}

    /// `picture_came_back`: after restoring state, mark every resource
    /// changed so render caches refresh.
    pub fn came_back(&mut self, resources: &mut VideoResources) {
        for index in 0..resources.sets.len() {
            let id = TileSetId(index as u32);
            if let Some(set) = resources.tile_set_mut(id) {
                set.version = picture_version();
                set.changed = [u64::MAX; TILE_ROWS / 64];
            }
        }
        for index in 0..resources.maps.len() {
            let id = TileMapId(index as u32);
            if let Some(map) = resources.tile_map_mut(id) {
                map.version = picture_version();
                map.changed_from = 0;
                map.changed_to = map.height;
            }
        }
    }
}

fn pointed(mut row: WindowRow) -> WindowRow {
    let above = row.upper.left < row.upper.right;
    let below = row.lower.left < row.lower.right;
    if above && !below {
        let middle = (row.upper.left + row.upper.right) / 2.0;
        row.lower.left = middle;
        row.lower.right = middle;
    } else if below && !above {
        let middle = (row.lower.left + row.lower.right) / 2.0;
        row.upper.left = middle;
        row.upper.right = middle;
    }
    row
}

/// `picture_shapes` result: which window uses are drawn as shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShapesDrawn {
    pub light: bool,
    pub black: bool,
    pub cut: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_set_and_map_wrap_like_picture_c() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(4, 4);
        resources.tiles_write(set, 0, &[Tile::default(); 4]);
        assert!(resources.tile_at(set, 3).is_some());
        let map = resources.add_tile_map(4, 3);
        let cell = Cell {
            tile: 7,
            palette: 2,
            ..Cell::default()
        };
        resources.map_put(map, 5, 4, cell);
        assert_eq!(resources.map_cell(map, 1, 1), Some(cell));
    }

    #[test]
    fn picture_lines_initialise_from_present_values() {
        let mut picture = Picture::new();
        picture.brightness = 9;
        let lines = picture.lines(LINE_BRIGHTNESS);
        assert_eq!(lines[0], 9);
        assert_eq!(lines[223], 9);
        let tall = picture.lines_tall(LINE_BRIGHTNESS);
        assert_eq!(tall[LINES_FIRST], 9);
        assert_eq!(tall[LINES_LAST], 9);
    }

    #[test]
    fn picture_window_rows_pointed_at_tips() {
        let mut picture = Picture::new();
        picture.window_rows(0);
        let rows = picture.window_rows(0);
        let index = (0 - LINES_FIRST) as usize;
        rows[index] = WindowRow {
            upper: WindowEdge {
                left: 10.0,
                right: 20.0,
            },
            lower: WindowEdge {
                left: 15.0,
                right: 15.0,
            },
        };
        let row = picture.window_row(0, 0);
        assert_eq!(row.lower.left, 15.0);
    }

    #[test]
    fn figure_corners_rotation_matches_picture_c() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(16, 16);
        let figure = Picture::figure(set, 0, 1, 1, 0, 0.0, 0.0, 1.0, 0.0);
        assert_eq!(figure.corner, [[-4.0, -4.0], [4.0, -4.0], [-4.0, 4.0], [4.0, 4.0]]);
        let mut flipped = figure;
        Picture::flip_figure(&mut flipped, true, false);
        assert_eq!(flipped.corner[0], figure.corner[1]);
        assert_eq!(flipped.corner[1], figure.corner[0]);
    }
}

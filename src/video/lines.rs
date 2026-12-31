//! Per-line fields and constants from `native/ct/src/video/picture_lines.h`
//! and the engine's line-field numbers (`nshvc_line_field`).

use std::ops::{Index, IndexMut};

use crate::video::picture::{LAYERS, MARGIN_ROWS};

pub const MARGIN_ROWS_MOST: i32 = MARGIN_ROWS;
pub const LINES_FIRST: i32 = -MARGIN_ROWS_MOST;
pub const LINES_LAST: i32 = 223 + MARGIN_ROWS_MOST;
pub const LINES_KEPT: usize = (LINES_LAST - LINES_FIRST + 1) as usize;

pub const LINE_SCROLL_X: u32 = 0;
pub const LINE_SCROLL_Y: u32 = 4;
pub const LINE_MAIN: u32 = 8;
pub const LINE_SUB: u32 = 12;
pub const LINE_WIN1_LEFT: u32 = 16;
pub const LINE_WIN1_RIGHT: u32 = 17;
pub const LINE_WIN2_LEFT: u32 = 18;
pub const LINE_WIN2_RIGHT: u32 = 19;
pub const LINE_FIXED: u32 = 20;
pub const LINE_BRIGHTNESS: u32 = 21;
pub const LINE_MODE: u32 = 22;
pub const LINE_M7_A: u32 = 23;
pub const LINE_M7_B: u32 = 24;
pub const LINE_M7_C: u32 = 25;
pub const LINE_M7_D: u32 = 26;
pub const LINE_M7_CENTRE_X: u32 = 27;
pub const LINE_M7_CENTRE_Y: u32 = 28;
pub const LINE_M7_SCROLL_X: u32 = 29;
pub const LINE_M7_SCROLL_Y: u32 = 30;
pub const LINE_M7_OUTSIDE: u32 = 31;
pub const LINE_M7_FLIP_X: u32 = 32;
pub const LINE_M7_FLIP_Y: u32 = 33;
pub const LINE_M7_EXTBG: u32 = 34;
pub const LINE_BLANK: u32 = 35;
pub const LINE_BG3_PRIORITY: u32 = 36;
pub const LINE_HIRES: u32 = 37;
pub const LINE_SUBTRACT: u32 = 38;
pub const LINE_HALF: u32 = 39;
pub const LINE_USE_FIXED: u32 = 40;
pub const LINE_BLEND_LAYERS: u32 = 41;
pub const LINE_CLIP: u32 = 42;
pub const LINE_PREVENT: u32 = 43;
pub const LINE_MOSAIC: u32 = 64;
pub const LINE_TILE_SIZE: u32 = 68;
pub const LINE_WIN_USE: u32 = 72;
pub const LINE_MASK_MAIN: u32 = 80;
pub const LINE_MASK_SUB: u32 = 88;
pub const LINE_SPRITES_MAIN: u32 = 96;
pub const LINE_SPRITES_SUB: u32 = 97;
pub const LINE_SCROLL_X_SUB: u32 = 100;
pub const LINE_SCROLL_Y_SUB: u32 = 104;
pub const LINE_BRIGHTNESS_SUB: u32 = 108;
pub const LINE_PALETTE: u32 = 256;

/// Every field a program changes by line, except the palette's.
pub const LINE_FIELDS: usize = LINE_PALETTE as usize + 256;

pub const MIDDLE_LEFT: i32 = 8;
pub const MIDDLE_RIGHT: i32 = 256 - 9;

pub const WINDOW_USE_COUNT: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub hflip: u8,
    pub vflip: u8,
}

impl Cell {
    pub const SIZE: usize = 6;

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.tile == 0 && self.palette == 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub dots: [[u8; 8]; 8],
}

impl Tile {
    pub const SIZE: usize = 64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineSet {
    Main,
    Sub,
    WindowMain,
    WindowSub,
}

impl LineSet {
    pub(crate) fn field(self, layer: usize) -> u32 {
        match self {
            Self::Main => {
                if layer == 4 {
                    LINE_SPRITES_MAIN
                } else {
                    LINE_MAIN + layer as u32
                }
            }
            Self::Sub => {
                if layer == 4 {
                    LINE_SPRITES_SUB
                } else {
                    LINE_SUB + layer as u32
                }
            }
            Self::WindowMain => LINE_MASK_MAIN + layer as u32,
            Self::WindowSub => LINE_MASK_SUB + layer as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ColourRegion {
    Never = 0,
    Outside = 1,
    Inside = 2,
    Always = 3,
}

impl ColourRegion {
    #[must_use]
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::Outside,
            2 => Self::Inside,
            3 => Self::Always,
            _ => Self::Never,
        }
    }
}

pub const SIDE_GROUND_CELLS: usize = 4;
pub const SIDE_GROUND_FIRST: i32 = 7;
pub const SIDE_GROUND_END: i32 = 215;
pub const SIDE_PICTURE_COLUMNS: usize = 64;
pub const SIDE_PICTURE_ROWS: usize = 40;
pub const SIDE_PICTURE_ABOVE: i32 = 4;

pub const SPRITE_PALETTES: usize = 256;

/// A view into a line table with C-style line-number indexing: screen rows
/// are numbered 0..224 and `LINES_FIRST..=LINES_LAST` covers the tallest
/// window, matching the pointer arithmetic in `picture.c`.
pub struct LineValues<'a> {
    pub values: &'a mut [i32],
}

impl LineValues<'_> {
    fn index_of(&self, line: i32) -> Option<usize> {
        let index = line.checked_sub(LINES_FIRST)?;
        usize::try_from(index).ok()
    }

    #[must_use]
    pub fn get(&self, line: i32) -> Option<i32> {
        self.values.get(self.index_of(line)?).copied()
    }

    pub fn set(&mut self, line: i32, value: i32) {
        if let Some(index) = self.index_of(line)
            && let Some(slot) = self.values.get_mut(index)
        {
            *slot = value;
        }
    }

    #[must_use]
    pub fn screen(&self) -> &[i32] {
        let start = MARGIN_ROWS_MOST as usize;
        self.values
            .get(start..start + 224)
            .unwrap_or(&[])
    }

    pub fn screen_mut(&mut self) -> &mut [i32] {
        let start = MARGIN_ROWS_MOST as usize;
        self.values
            .get_mut(start..start + 224)
            .unwrap_or(&mut [])
    }
}

impl Index<i32> for LineValues<'_> {
    type Output = i32;

    fn index(&self, line: i32) -> &Self::Output {
        let index = self.index_of(line).unwrap_or(usize::MAX);
        &self.values[index]
    }
}

impl IndexMut<i32> for LineValues<'_> {
    fn index_mut(&mut self, line: i32) -> &mut Self::Output {
        let index = self.index_of(line).unwrap_or(usize::MAX);
        &mut self.values[index]
    }
}

pub const LAYER_COUNT: usize = LAYERS;

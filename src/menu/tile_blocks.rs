//! `tile_blocks.c`: the menus' pages, and rectangles in them: filling,
//! copying, swapping and colouring them, and a character's face.

use crate::data::tables::menus::{FACE_SIDE, FACE_TILES};
use crate::menu::{
    menu_cell, menu_colours, menu_letter_cell, MenuState, MENU_PAGES, MENU_ROW, PAGE_CELLS,
    TILES_FACES,
};
use crate::video::lines::Cell;
use crate::video::picture::Picture;

const PAGE_CELLS_TOTAL: usize = MENU_PAGES * PAGE_CELLS;

fn cell_index(at: u16) -> usize {
    usize::from(at) % PAGE_CELLS_TOTAL
}

/// `MenuFaceShow`: puts a character's face on a page, six by six cells, and
/// its colours into a palette.
pub fn menu_face_show(
    state: &mut MenuState,
    picture: &mut Picture,
    at: u16,
    character: u8,
    palette: u8,
    face_colours: &[[u16; 16]],
) {
    const COLOURS: usize = 16;
    for n in 0..FACE_TILES {
        let tile = TILES_FACES + u32::from(character) as u16 * FACE_TILES as u16 + n as u16;
        let index = cell_index(
            at.wrapping_add((n / FACE_SIDE * MENU_ROW + n % FACE_SIDE) as u16),
        );
        if let Some(slot) = state.cells.get_mut(index) {
            *slot = Cell {
                tile,
                palette,
                priority: 0,
                hflip: 0,
                vflip: 0,
            };
        }
    }
    if let Some(colours) = face_colours.get(usize::from(character)) {
        menu_colours(picture, usize::from(palette) * COLOURS, colours);
    }
}

/// `MenuTextRowsColour`: gives a rectangle of cells another palette,
/// priority and flips; their tiles stay. The lowest two bits of a cell's
/// palette stay.
pub fn menu_text_rows_colour(state: &mut MenuState, at: u16, width: u8, rows: u8, look: u8) {
    const PALETTE_KEPT: u8 = 3;
    let as_cell = menu_cell(0, look);
    for row in 0..usize::from(rows) {
        for column in 0..usize::from(width) {
            let index = cell_index(
                at.wrapping_add((row * MENU_ROW + column) as u16),
            );
            if let Some(of) = state.cells.get_mut(index) {
                of.palette = (of.palette & PALETTE_KEPT) | as_cell.palette;
                of.priority = as_cell.priority;
                of.hflip = as_cell.hflip;
                of.vflip = as_cell.vflip;
            }
        }
    }
}

/// `MenuTextLineAttributes`: sets how a line of text looks, which is two rows
/// high, whatever stood there.
pub fn menu_text_line_attributes(state: &mut MenuState, at: u16, width: u8, look: u8) {
    const LINE_ROWS: usize = 2;
    const LETTER: u16 = 0xFF;
    for row in 0..LINE_ROWS {
        for column in 0..usize::from(width) {
            let index = cell_index(
                at.wrapping_add((row * MENU_ROW + column) as u16),
            );
            if let Some(of) = state.cells.get_mut(index) {
                *of = menu_letter_cell((of.tile & LETTER) as u8, look);
            }
        }
    }
}

/// `MenuFill`: fills a stretch of the pages with one cell.
pub fn menu_fill(state: &mut MenuState, at: u16, cells: u16, with: Cell) {
    for n in 0..u32::from(cells) {
        let index = cell_index(at.wrapping_add(n as u16));
        if let Some(slot) = state.cells.get_mut(index) {
            *slot = with;
        }
    }
}

pub fn menu_fill_box(state: &mut MenuState, at: u16, width: u8, height: u8, with: Cell) {
    for row in 0..u32::from(height) {
        let row_at = at.wrapping_add((row * MENU_ROW as u32) as u16);
        menu_fill(state, row_at, u16::from(width), with);
    }
}

/// `MenuCopy`: copies a rectangle of cells to another place.
pub fn menu_copy(state: &mut MenuState, to: u16, from: u16, width: u8, height: u8) {
    for row in 0..u32::from(height) {
        for column in 0..u32::from(width) {
            let offset = (row * MENU_ROW as u32 + column) as u16;
            let source = state.cell(from.wrapping_add(offset));
            if let Some(slot) = state.cell_mut(to.wrapping_add(offset)) {
                *slot = source;
            }
        }
    }
}

/// `MenuSwap`: two rectangles of cells change places.
pub fn menu_swap(state: &mut MenuState, one: u16, other: u16, width: u8, height: u8) {
    for row in 0..u32::from(height) {
        for column in 0..u32::from(width) {
            let offset = (row * MENU_ROW as u32 + column) as u16;
            let one_at = one.wrapping_add(offset);
            let other_at = other.wrapping_add(offset);
            let kept = state.cell(one_at);
            let other_cell = state.cell(other_at);
            if let Some(slot) = state.cell_mut(one_at) {
                *slot = other_cell;
            }
            if let Some(slot) = state.cell_mut(other_at) {
                *slot = kept;
            }
        }
    }
}


/// The letter cell helper for sibling modules.
pub const fn menu_letter_cell_public(letter: u8, look: u8) -> Cell {
    menu_letter_cell(letter, look)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{LOOK_FIRST_PALETTE, LOOK_HFLIP, LOOK_IN_FRONT};
    use crate::video::picture::VideoResources;

    #[test]
    fn fill_copy_swap_colour_and_face_edit_pages() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let cell = menu_cell(0x123, LOOK_IN_FRONT | (LOOK_FIRST_PALETTE * 2));
        menu_fill(&mut state, 1, 4, cell);
        assert_eq!(state.cell(1), cell);
        assert_eq!(state.cell(4), cell);
        menu_fill_box(&mut state, 32, 2, 2, menu_cell(5, 0));
        assert_eq!(state.cell(32).tile, 5);
        assert_eq!(state.cell((32 + MENU_ROW + 1) as u16).tile, 5);
        menu_copy(&mut state, 100, 32, 2, 2);
        assert_eq!(state.cell(100).tile, 5);
        menu_swap(&mut state, 100, 200, 2, 2);
        assert_eq!(state.cell(200).tile, 5);
        assert_eq!(state.cell(100).tile, 0);

        let mut c = menu_letter_cell(0x41, (LOOK_FIRST_PALETTE * 3) | LOOK_HFLIP);
        c.tile |= 0x100;
        state.cells[0] = c;
        menu_text_rows_colour(&mut state, 0, 1, 1, (LOOK_FIRST_PALETTE * 2) | LOOK_IN_FRONT);
        let changed = state.cell(0);
        assert_eq!(changed.tile & 0xFF, 0x41);
        assert_eq!(changed.palette, 3);
        assert_eq!(changed.priority, 1);
        assert_eq!(changed.hflip, 0);
        menu_text_line_attributes(&mut state, 0, 1, (LOOK_FIRST_PALETTE * 4) | 1);
        assert_eq!(state.cell(0).tile, 0x141);
        assert_eq!(state.cell(0).palette, 4);
        let face = [[0x1111u16; 16], [0x2222; 16]];
        menu_face_show(&mut state, &mut picture, 0, 1, 2, &face);
        assert_eq!(state.cell(0).tile, TILES_FACES + FACE_TILES as u16);
        assert_eq!(state.cell(0).palette, 2);
        assert_eq!(picture.colours[32], 0x2222);
    }
}


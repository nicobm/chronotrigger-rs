//! `credits_lines.c`: lines of large letters over the map on layer 3, and the
//! wipe of that layer.

use crate::data::format::BlockSet;
use crate::field::field_video::FieldVideo;
use crate::field::{FieldMap, FieldState, DIALOGUE_ROLLS_UP, FIELD_MAP_CELLS, LAYER_3};
use crate::video::picture::{Cell, VideoResources};

const HALF_COLUMNS: u32 = 32;
const HALF_ROWS: u32 = 32;
const LINE_CELLS: u32 = 32;
const LETTER_PALETTE: u8 = 3;

fn put_cell(
    field_map: &FieldMap,
    video: &FieldVideo,
    resources: &mut VideoResources,
    mut column: u32,
    mut row: u32,
    cell: Cell,
) {
    let layer = &field_map.layers[LAYER_3];
    let columns = if layer.loop_columns != 0 {
        u32::from(layer.loop_columns)
    } else {
        HALF_COLUMNS
    };
    let rows = if layer.loop_rows != 0 {
        u32::from(layer.loop_rows)
    } else {
        2 * HALF_ROWS
    };
    if row >= rows {
        row -= HALF_ROWS;
        column += HALF_COLUMNS;
    }
    let mut y = row;
    while y < FIELD_MAP_CELLS as u32 {
        let mut x = column;
        while x < FIELD_MAP_CELLS as u32 {
            resources.map_put(video.maps[LAYER_3], x, y, cell);
            x += columns.max(1);
        }
        y += rows.max(1);
    }
}

fn in_view(first_edge: u8, last_edge: u8, tile: u8) -> bool {
    first_edge >> 1 < tile && last_edge >> 1 >= tile
}

fn tile_of(letter: u8) -> u16 {
    const DOT: u16 = 0x1B;
    const BEFORE_A: u8 = 0x40;
    if letter == b' ' {
        0
    } else if letter == b'.' {
        DOT
    } else {
        u16::from(letter.wrapping_sub(BEFORE_A))
    }
}

fn write_line(
    state: &mut FieldState,
    field_map: &FieldMap,
    video: &FieldVideo,
    resources: &mut VideoResources,
    credits_texts: &BlockSet<'_>,
) {
    const LAYER_ROWS: u32 = 2 * HALF_ROWS;
    let text = credits_texts
        .get(usize::from(state.credits.text))
        .unwrap_or(&[]);
    let row = u32::from(state.credits.row) % LAYER_ROWS;
    let mut at = usize::from(state.credits.text_at);
    let mut column = u32::from(state.credits.column) % LINE_CELLS;
    while column < LINE_CELLS {
        let mut cell = Cell::default();
        if at < text.len() && text[at] != b'/' {
            cell = Cell {
                tile: tile_of(text[at]),
                palette: LETTER_PALETTE,
                priority: 1,
                hflip: 0,
                vflip: 0,
            };
            at += 1;
        }
        put_cell(field_map, video, resources, column, row, cell);
        column += 1;
    }
    while at < text.len() && text[at] != b'/' {
        at += 1;
    }
    state.credits.row = state.credits.row.wrapping_add(1);
    if at < text.len() {
        state.credits.text_at = (at + 1) as u16;
        return;
    }
    state.credits.row = state.credits.row.wrapping_add(1);
    state.credits.text = state.credits.text.wrapping_add(1);
    state.credits.text_at = 0;
    state.credits.write_line = false;
}

fn wipe(
    field_map: &FieldMap,
    video: &FieldVideo,
    resources: &mut VideoResources,
    first_row: u32,
) {
    for row in first_row..first_row + HALF_ROWS {
        for column in 0..HALF_COLUMNS {
            put_cell(
                field_map,
                video,
                resources,
                column,
                row,
                Cell::default(),
            );
        }
    }
}

/// `FieldRunLetterLines`: one frame of the letters' work.
pub fn field_run_letter_lines(
    state: &mut FieldState,
    field_map: &FieldMap,
    video: &FieldVideo,
    resources: &mut VideoResources,
    credits_texts: &BlockSet<'_>,
) {
    if state.credits.write_line {
        write_line(state, field_map, video, resources, credits_texts);
        return;
    }
    if state.credits.wipe_upper || state.credits.wipe_lower {
        if state.credits.wipe_upper {
            wipe(field_map, video, resources, 0);
        }
        if state.credits.wipe_lower {
            wipe(field_map, video, resources, HALF_ROWS);
        }
        state.credits.wipe_upper = false;
        state.credits.wipe_lower = false;
        return;
    }
    if state.dialogue.own_text
        && !(in_view(
            field_map.view_left(),
            field_map.view_right(),
            state.field_doors.chest.column,
        ) && in_view(
            field_map.view_top(),
            field_map.view_bottom(),
            state.field_doors.chest.row,
        ))
    {
        state.dialogue.step = DIALOGUE_ROLLS_UP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::field::FieldState;
    use crate::video::picture::VideoResources;

    #[test]
    fn credits_lines_repeat_write_and_wipe_and_rollup_work() {
        let mut resources = VideoResources::new();
        let video = FieldVideo::new(&mut resources);
        let mut state = FieldState::default();
        let mut map = FieldMap::default();
        let texts = BlockSet::from_parts(vec![0, 5], b"AB/CD");
        state.credits.write_line = true;
        state.credits.text = 0;
        state.credits.text_at = 0;
        state.credits.column = 0;
        state.credits.row = 0;
        field_run_letter_lines(&mut state, &map, &video, &mut resources, &texts);
        assert_eq!(state.credits.row, 1);
        assert_eq!(state.credits.text_at, 3);
        assert!(state.credits.write_line);
        let cell = resources.map_cell(video.maps[LAYER_3], 0, 0);
        assert_eq!(cell.map(|c| c.tile), Some(1));
        assert_eq!(cell.map(|c| c.palette), Some(3));
        assert_eq!(cell.map(|c| c.priority), Some(1));
        let repeat = resources
            .map_cell(video.maps[LAYER_3], 32, 64);
        assert_eq!(repeat.map(|c| c.tile), Some(1));
        field_run_letter_lines(&mut state, &map, &video, &mut resources, &texts);
        assert_eq!(state.credits.row, 3);
        assert_eq!(state.credits.text, 1);
        assert_eq!(state.credits.text_at, 0);
        assert!(!state.credits.write_line);
        state.credits.wipe_upper = true;
        field_run_letter_lines(&mut state, &map, &video, &mut resources, &texts);
        assert!(!state.credits.wipe_upper);
        assert_eq!(
            resources.map_cell(video.maps[LAYER_3], 0, 0),
            Some(Cell::default())
        );
        state.dialogue.own_text = true;
        state.dialogue.step = 0;
        state.field_doors.chest.column = 40;
        map.layers[0].x = 0;
        map.layers[0].y = 0;
        field_run_letter_lines(&mut state, &map, &video, &mut resources, &texts);
        assert_eq!(state.dialogue.step, DIALOGUE_ROLLS_UP);
        state.dialogue.step = 0;
        state.field_doors.chest.column = 4;
        state.field_doors.chest.row = 4;
        field_run_letter_lines(&mut state, &map, &video, &mut resources, &texts);
        assert_eq!(state.dialogue.step, 0);
        state.credits.text = 9;
        state.credits.write_line = true;
        state.credits.row = 0;
        state.credits.text_at = 0;
        field_run_letter_lines(&mut state, &map, &video, &mut resources, &texts);
        assert_eq!(state.credits.text, 10);
        assert!(!state.credits.write_line);
    }
}

//! `window_tile_map.c`: the two maps of the dialogue window: its frame on
//! layer 1 and the letters that lie over it on layer 3.

use crate::field::field_video::{
    FIELD_FRAME_TILES, FIELD_FRAME_TILES_MORE, FIELD_OVER_LETTERS,
};
use crate::field::field_video::FieldVideo;
use crate::field::{FIELD_DIALOGUE_ROWS, LAYER_1, LAYER_3};
use crate::video::picture::{Cell, VideoResources};

const WINDOW_COLUMNS: usize = 32;
const INSIDE_ROWS: usize = 8;
const INSIDE_PAIRS: usize = (WINDOW_COLUMNS - 2) / 2;

#[derive(Clone, Copy)]
enum FrameTile {
    TopLeft = 0,
    TopLine = 1,
    TopRight = 3,
    LeftEdge = 4,
    RightEdge = 5,
    FootLeft = 8,
    FootLine = 9,
    FootRight = 11,
    Ground = 12,
}

fn put_frame(
    video: &FieldVideo,
    resources: &mut VideoResources,
    column: usize,
    row: usize,
    tile: u32,
) {
    resources.map_put(
        video.maps[LAYER_1],
        column as u32,
        (FIELD_DIALOGUE_ROWS + row) as u32,
        Cell {
            tile: tile as u16,
            palette: 0,
            priority: 1,
            hflip: 0,
            vflip: 0,
        },
    );
}

fn put_line(
    video: &FieldVideo,
    resources: &mut VideoResources,
    row: usize,
    left: FrameTile,
    line: FrameTile,
    right: FrameTile,
) {
    put_frame(
        video,
        resources,
        0,
        row,
        FIELD_FRAME_TILES + left as u32,
    );
    for column in 1..WINDOW_COLUMNS - 1 {
        put_frame(
            video,
            resources,
            column,
            row,
            FIELD_FRAME_TILES + line as u32 + ((column - 1) % 2) as u32,
        );
    }
    put_frame(
        video,
        resources,
        WINDOW_COLUMNS - 1,
        row,
        FIELD_FRAME_TILES + right as u32,
    );
}

/// `FieldMakeWindowFrame`: makes the map of the window's frame and its ground.
pub fn field_make_window_frame(video: &FieldVideo, resources: &mut VideoResources) {
    put_line(
        video,
        resources,
        0,
        FrameTile::TopLeft,
        FrameTile::TopLine,
        FrameTile::TopRight,
    );
    for row in 0..INSIDE_ROWS {
        let lower = (row % 2 * 2) as u32;
        put_frame(
            video,
            resources,
            0,
            row + 1,
            FIELD_FRAME_TILES + FrameTile::LeftEdge as u32 + lower,
        );
        for pair in 0..INSIDE_PAIRS {
            let other = (pair + row / 2) % 2 != 0;
            let first = (if other {
                FIELD_FRAME_TILES_MORE
            } else {
                FIELD_FRAME_TILES + FrameTile::Ground as u32
            }) + lower;
            put_frame(video, resources, 1 + pair * 2, row + 1, first);
            put_frame(video, resources, 2 + pair * 2, row + 1, first + 1);
        }
        put_frame(
            video,
            resources,
            WINDOW_COLUMNS - 1,
            row + 1,
            FIELD_FRAME_TILES + FrameTile::RightEdge as u32 + lower,
        );
    }
    put_line(
        video,
        resources,
        INSIDE_ROWS + 1,
        FrameTile::FootLeft,
        FrameTile::FootLine,
        FrameTile::FootRight,
    );
}

/// `FieldMakeLetterMap`: makes the map in which the window's letters appear.
pub fn field_make_letter_map(video: &FieldVideo, resources: &mut VideoResources) {
    const LETTER_PALETTE: u8 = 2;
    for row in 0..INSIDE_ROWS {
        for column in 0..WINDOW_COLUMNS {
            resources.map_put(
                video.maps[LAYER_3],
                column as u32,
                (FIELD_DIALOGUE_ROWS + row) as u32,
                Cell {
                    tile: (FIELD_OVER_LETTERS + (row * WINDOW_COLUMNS + column) as u32)
                        as u16,
                    palette: LETTER_PALETTE,
                    priority: 1,
                    hflip: 0,
                    vflip: 0,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::video::picture::VideoResources;

    #[test]
    fn window_frame_and_letter_maps_are_built() {
        let mut resources = VideoResources::new();
        let video = FieldVideo::new(&mut resources);
        field_make_window_frame(&video, &mut resources);
        let top = resources.map_cell(video.maps[LAYER_1], 0, FIELD_DIALOGUE_ROWS as u32);
        assert_eq!(top.map(|c| c.tile), Some(FIELD_FRAME_TILES as u16));
        assert_eq!(top.map(|c| c.priority), Some(1));
        let top_line = resources.map_cell(video.maps[LAYER_1], 1, FIELD_DIALOGUE_ROWS as u32);
        assert_eq!(
            top_line.map(|c| c.tile),
            Some((FIELD_FRAME_TILES + 1) as u16)
        );
        let top_line2 = resources.map_cell(video.maps[LAYER_1], 2, FIELD_DIALOGUE_ROWS as u32);
        assert_eq!(
            top_line2.map(|c| c.tile),
            Some((FIELD_FRAME_TILES + 2) as u16)
        );
        let right = resources.map_cell(video.maps[LAYER_1], 31, FIELD_DIALOGUE_ROWS as u32);
        assert_eq!(
            right.map(|c| c.tile),
            Some((FIELD_FRAME_TILES + 3) as u16)
        );
        let foot = resources.map_cell(
            video.maps[LAYER_1],
            0,
            (FIELD_DIALOGUE_ROWS + 9) as u32,
        );
        assert_eq!(
            foot.map(|c| c.tile),
            Some((FIELD_FRAME_TILES + 8) as u16)
        );
        field_make_letter_map(&video, &mut resources);
        let letter = resources.map_cell(
            video.maps[LAYER_3],
            1,
            (FIELD_DIALOGUE_ROWS + 2) as u32,
        );
        assert_eq!(
            letter.map(|c| c.tile),
            Some((FIELD_OVER_LETTERS as u16) + 2 * 32 + 1)
        );
        assert_eq!(letter.map(|c| c.palette), Some(2));
        assert_eq!(letter.map(|c| c.priority), Some(1));
    }
}

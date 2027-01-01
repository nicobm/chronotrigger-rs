//! `choice_pointer.c`: the hand beside the answers in the dialogue window.

use crate::field::field_video::{FIELD_OVER_LETTERS, FIELD_OVER_POINTER};
use crate::field::field_video::FieldVideo;
use crate::field::{Dialogue, FIELD_DIALOGUE_ROWS, LAYER_3};
use crate::video::picture::{Cell, VideoResources, SCREEN_COLUMNS};

/// `FieldChoiceShow`: shows the hand at the line where it is now.
pub fn field_choice_show(
    dialogue: &Dialogue,
    video: &FieldVideo,
    resources: &mut VideoResources,
) {
    const HAND_COLUMN: u32 = 2;
    const HAND_CELLS: u32 = 2;
    const LETTER_PALETTE: u8 = 2;
    const ROWS: u32 = crate::field::DIALOGUE_LINES as u32 * 2;
    for row in 0..ROWS {
        let hand = u32::from(dialogue.hand_line) == row / 2;
        for n in 0..HAND_CELLS {
            let column = HAND_COLUMN + n;
            let tile = if hand {
                FIELD_OVER_POINTER + row % 2 * HAND_CELLS + n
            } else {
                FIELD_OVER_LETTERS + row * SCREEN_COLUMNS as u32 + column
            };
            let map_row = FIELD_DIALOGUE_ROWS as u32 + row;
            if resources
                .map_cell(video.maps[LAYER_3], column, map_row)
                .is_some_and(|cell| cell.tile != tile as u16)
            {
                resources.map_put(
                    video.maps[LAYER_3],
                    column,
                    map_row,
                    Cell {
                        tile: tile as u16,
                        palette: LETTER_PALETTE,
                        priority: 1,
                        hflip: 0,
                        vflip: 0,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::video::picture::VideoResources;

    #[test]
    fn choice_pointer_sets_hand_and_letter_tiles() {
        let mut resources = VideoResources::new();
        let video = FieldVideo::new(&mut resources);
        let dialogue = Dialogue {
            hand_line: 1,
            ..Dialogue::default()
        };
        field_choice_show(&dialogue, &video, &mut resources);
        let hand = resources
            .map_cell(
                video.maps[LAYER_3],
                2,
                (FIELD_DIALOGUE_ROWS + 2) as u32,
            );
        assert_eq!(
            hand.map(|cell| cell.tile),
            Some(FIELD_OVER_POINTER as u16)
        );
        let hand_next = resources
            .map_cell(
                video.maps[LAYER_3],
                3,
                (FIELD_DIALOGUE_ROWS + 3) as u32,
            );
        assert_eq!(
            hand_next.map(|cell| cell.tile),
            Some((FIELD_OVER_POINTER + 3) as u16)
        );
        let letter = resources
            .map_cell(
                video.maps[LAYER_3],
                2,
                FIELD_DIALOGUE_ROWS as u32,
            );
        assert_eq!(
            letter.map(|cell| cell.tile),
            Some((FIELD_OVER_LETTERS as u16) + 2)
        );
        assert_eq!(letter.map(|cell| cell.palette), Some(2));
        let dialogue = Dialogue {
            hand_line: 0x80,
            ..Dialogue::default()
        };
        field_choice_show(&dialogue, &video, &mut resources);
        let none = resources
            .map_cell(
                video.maps[LAYER_3],
                2,
                (FIELD_DIALOGUE_ROWS + 2) as u32,
            );
        assert_eq!(
            none.map(|cell| cell.tile),
            Some((FIELD_OVER_LETTERS as u16) + 2 * 32 + 2)
        );
    }
}

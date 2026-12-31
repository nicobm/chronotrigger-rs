//! `staff_pages.c`: the short staff list, one of five pages.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    PAGE_LETTERS, ROLL_LETTERS, STAFF_PAGES, SceneStaffTables,
};
use crate::scene::video::SceneVideo;
use crate::scene::SceneState;
use crate::video::picture::{
    LAYER_1, Picture, SHOW_1, SHOW_SPRITES, SPRITES, Sprite, VideoResources,
};

const PAGE_FRAMES: u16 = 90;
const SPRITE_COLOURS_FIRST: usize = 128;
const SMALL_LETTERS_TILE: u32 = 16;

impl SceneState {
    /// `SceneStaffPageSetUp`: shows the next page of the short staff list.
    #[allow(clippy::too_many_arguments)]
    pub fn staff_page_setup(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        shown: &mut [u16; 256],
        tables: &SceneStaffTables,
    ) {
        const SHADES: [u16; 4] = [0x0000, 0x77BD, 0x4631, 0x1CE7];
        let page = usize::from(self.staff_next_page);
        self.staff_next_page = ((page + 1) % STAFF_PAGES) as u8;
        resources.tiles_write(
            video.over_tiles,
            0,
            tables.roll_letters.get(..ROLL_LETTERS).unwrap_or(&tables.roll_letters),
        );
        resources.tiles_write(
            video.sprite_tiles,
            SMALL_LETTERS_TILE,
            tables.page_letters.get(..PAGE_LETTERS).unwrap_or(&tables.page_letters),
        );
        for (i, shade) in SHADES.iter().enumerate() {
            if let Some(slot) = shown.get_mut(i) {
                *slot = *shade;
            }
            if let Some(slot) = shown.get_mut(SPRITE_COLOURS_FIRST + i) {
                *slot = *shade;
            }
        }
        let name_first = usize::from(tables.page_names_starts.get(page).copied().unwrap_or(0));
        let name_end = usize::from(tables.page_names_starts.get(page + 1).copied().unwrap_or(0));
        for part in tables.page_names.get(name_first..name_end).unwrap_or(&[]) {
            let cell = crate::video::picture::Cell {
                tile: u16::from(part.tile),
                ..crate::video::picture::Cell::default()
            };
            resources.map_put(
                video.maps[LAYER_1],
                u32::from(part.x),
                u32::from(part.y),
                cell,
            );
        }
        let duty_first = usize::from(tables.page_duties_starts.get(page).copied().unwrap_or(0));
        let duty_end = usize::from(tables.page_duties_starts.get(page + 1).copied().unwrap_or(0));
        for (count, part) in tables
            .page_duties
            .get(duty_first..duty_end)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            if count < SPRITES
                && let Some(slot) = picture.sprites.get_mut(count)
            {
                *slot = Sprite {
                    x: i16::from(part.x),
                    y: i16::from(part.y),
                    tile: u16::from(part.tile),
                    shown: true,
                    ..Sprite::default()
                };
            }
        }
        picture.mode = 0;
        video.layer_shows(picture, LAYER_1, video.over_tiles);
        picture.sprite_tiles = Some(video.sprite_tiles);
        picture.main = SHOW_1 | SHOW_SPRITES;
        picture.wide = true;
        picture.tall = true;
        self.fade_frames = 1;
        self.fade_left = 1;
        self.add_frame_task(SceneRoutine::FadeIn);
        self.add_frame_task(SceneRoutine::StaffPageWait);
    }

    /// `SceneStaffPageWait`: after 90 frames the page fades out and ends.
    pub fn staff_page_wait(&mut self) {
        if self.frame == PAGE_FRAMES {
            self.replace_task(Some(SceneRoutine::FadeOutAndEnd));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        ROLL_COLUMNS, RollText, STAFF_PAGES, ScenePart,
    };
    use crate::scene::SceneState;
    use crate::video::picture::VideoResources;

    fn tables() -> SceneStaffTables {
        let page_names = vec![
            crate::data::tables::scenes::PageLetter {
                x: 2,
                y: 3,
                tile: 4,
                rest: 0,
            };
            2
        ];
        let page_duties = vec![
            crate::data::tables::scenes::PageLetter {
                x: 5,
                y: 6,
                tile: 7,
                rest: 0,
            };
            2
        ];
        SceneStaffTables {
            roll_letters: vec![Default::default(); ROLL_LETTERS],
            page_letters: vec![Default::default(); PAGE_LETTERS],
            roll_short: RollText {
                lines: vec![[0; ROLL_COLUMNS]; 0],
                count: 0,
            },
            roll_long: RollText {
                lines: vec![[0; ROLL_COLUMNS]; 0],
                count: 0,
            },
            page_names,
            page_names_starts: vec![0, 2, 2, 2, 2, 2],
            page_duties,
            page_duties_starts: vec![0, 2, 2, 2, 2, 2],
            star_tiles: vec![],
            star_colours: vec![],
            last_words_tiles: vec![],
            last_words_map: vec![],
            last_words_colours: vec![],
            last_words_parts: vec![ScenePart::default(); 16],
        }
    }

    #[test]
    fn pages_cycle_and_set_up_map_and_sprites() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut shown = [0u16; 256];
        let tables = tables();
        scene.staff_page_setup(&video, &mut resources, &mut picture, &mut shown, &tables);
        assert_eq!(scene.staff_next_page, 1);
        assert_eq!(shown[0], 0);
        assert_eq!(shown[1], 0x77BD);
        assert_eq!(shown[SPRITE_COLOURS_FIRST + 3], 0x1CE7);
        assert_eq!(
            resources.map_cell(video.maps[LAYER_1], 2, 3).map(|cell| cell.tile),
            Some(4)
        );
        assert_eq!(picture.sprites[0].tile, 7);
        assert_eq!(picture.sprites[0].x, 5);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::FadeIn));
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::StaffPageWait));
        for _ in 0..20 {
            let page = scene.staff_next_page;
            scene.staff_page_setup(&video, &mut resources, &mut picture, &mut shown, &tables);
            assert_eq!(scene.staff_next_page, (page + 1) % STAFF_PAGES as u8);
        }
    }
}

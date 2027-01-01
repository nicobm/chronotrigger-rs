//! `tile_graphics_load.c`: the pictures a place is made of, from the data into
//! the sets of `field_video.h`.

use crate::data::cursor::parse_records;
use crate::data::tables::field::{
    FieldPlacesTables, FieldScreenTables, PlaceRecord, CREDITS_TILES, OVER_SET_TILES,
    PLACE_HAS_NONE,
};
use crate::field::field_video::{
    FIELD_FRAME_TILES, FIELD_FRAME_TILES_MORE, FIELD_OVER_LETTERS, FIELD_OVER_POINTER,
};
use crate::field::field_video::FieldVideo;
use crate::field::FieldMap;
use crate::system::game::Game;
use crate::video::lines::Tile;
use crate::video::picture::{TileSetId, VideoResources};

fn write_sheet(
    resources: &mut VideoResources,
    set: TileSetId,
    first: u32,
    sheet: &[u8],
    room: u32,
) {
    let count = (sheet.len() / Tile::SIZE).min(room as usize);
    let Some(bytes) = sheet.get(..count * Tile::SIZE) else {
        return;
    };
    let Ok(tiles) = parse_records::<Tile>(bytes) else {
        return;
    };
    resources.tiles_write(set, first, &tiles);
}

/// `FieldLoadTileGraphics`: loads the tiles that the first two layers are drawn
/// with.
pub fn field_load_tile_graphics(
    video: &FieldVideo,
    resources: &mut VideoResources,
    places: &FieldPlacesTables<'_>,
    place: &PlaceRecord,
) {
    const SHEETS: usize = 6;
    const FIRST: u32 = 0x100;
    const SHEET_TILES: u32 = 0x80;
    const LAST_SHEET_TILES: u32 = 0x7C;
    let set = usize::from(place.tile_set);
    if place.tile_set == PLACE_HAS_NONE {
        return;
    }
    let Some(sheets) = places.ground_sheet_sets.get(set) else {
        return;
    };
    for (n, &sheet) in sheets.iter().take(SHEETS).enumerate() {
        if sheet == PLACE_HAS_NONE {
            continue;
        }
        let block = places
            .ground_sheets
            .get(usize::from(sheet))
            .unwrap_or(&[]);
        write_sheet(
            resources,
            video.ground_tiles,
            FIRST + n as u32 * SHEET_TILES,
            block,
            if n == SHEETS - 1 {
                LAST_SHEET_TILES
            } else {
                SHEET_TILES
            },
        );
    }
}

/// `MapLoadLayer3Tiles`: loads layer 3's tiles.
pub fn map_load_layer3_tiles(
    video: &FieldVideo,
    resources: &mut VideoResources,
    field_map: &mut FieldMap,
    places: &FieldPlacesTables<'_>,
    place: &PlaceRecord,
) {
    let sheet = place.over_set;
    if sheet == PLACE_HAS_NONE {
        field_map.layer_3_given_up = true;
        return;
    }
    let block = places
        .over_sheets
        .get(usize::from(sheet))
        .unwrap_or(&[]);
    write_sheet(
        resources,
        video.over_tiles,
        0,
        block,
        OVER_SET_TILES as u32,
    );
}

/// `MapLoadOtherLayer3Tiles`: puts the credits' letters in place of layer 3's
/// first tiles.
pub fn map_load_other_layer3_tiles(
    video: &FieldVideo,
    resources: &mut VideoResources,
    screen: &FieldScreenTables<'_>,
) {
    let count = screen.credits_tiles.len().min(CREDITS_TILES);
    let tiles = screen
        .credits_tiles
        .get(..count)
        .unwrap_or(&screen.credits_tiles);
    resources.tiles_write(video.over_tiles, 0, tiles);
}

/// `WindowLoadFrameTiles`: loads the tiles of the dialogue window's frame.
pub fn window_load_frame_tiles(
    video: &FieldVideo,
    resources: &mut VideoResources,
    game: &Game,
    screen: &FieldScreenTables<'_>,
) {
    const FRAME: usize = 16;
    const MORE: usize = 4;
    let design = usize::from(game.settings.window_design & 7);
    let Some(frame) = screen.window_frame_tiles.get(design) else {
        return;
    };
    resources.tiles_write(
        video.ground_tiles,
        FIELD_FRAME_TILES,
        &frame[..FRAME],
    );
    resources.tiles_write(
        video.ground_tiles,
        FIELD_FRAME_TILES_MORE,
        &frame[FRAME..FRAME + MORE],
    );
}

/// `FieldLoadSmallSprites`: loads the tiles of the two small sprites.
pub fn field_load_small_sprites(
    video: &FieldVideo,
    resources: &mut VideoResources,
    screen: &FieldScreenTables<'_>,
) {
    const PLACES: [u32; 4] = [0x00, 0x10, 0x03, 0x13];
    for (half, &at) in PLACES.iter().enumerate() {
        let start = half * 2;
        let Some(tiles) = screen.small_sprite_tiles.get(start..start + 2) else {
            continue;
        };
        resources.tiles_write(video.sprite_tiles, at, tiles);
    }
}

/// `WindowLoadPointerTiles`: loads the four tiles of the pointer hand.
pub fn window_load_pointer_tiles(
    video: &FieldVideo,
    resources: &mut VideoResources,
    screen: &FieldScreenTables<'_>,
) {
    let count = screen.window_pointer_tiles.len().min(4);
    let Some(tiles) = screen.window_pointer_tiles.get(..count) else {
        return;
    };
    resources.tiles_write(video.over_tiles, FIELD_OVER_POINTER, tiles);
}

/// `WindowClearLetters`: empties the tiles that the dialogue letters are drawn
/// into.
pub fn window_clear_letters(video: &FieldVideo, resources: &mut VideoResources) {
    resources.tiles_clear(video.over_tiles, FIELD_OVER_LETTERS, 4 * 64);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldScreenTables, PlaceRecord,
    };
    use crate::field::field_video::{
        FIELD_FRAME_TILES, FIELD_FRAME_TILES_MORE, FIELD_OVER_LETTERS,
        FIELD_OVER_POINTER,
    };
    use crate::field::field_video::FieldVideo;
use crate::field::FieldMap;
    use crate::system::game::Game;
    use crate::video::lines::Tile;
    use crate::video::picture::VideoResources;

    fn tile(value: u8) -> Tile {
        Tile {
            dots: [[value; 8]; 8],
        }
    }

    fn screen_tables<'a>(
        credits_texts: BlockSet<'a>,
    ) -> FieldScreenTables<'a> {
        let mut frame = [Tile::default(); 20];
        for (n, slot) in frame.iter_mut().enumerate() {
            *slot = tile((n + 1) as u8);
        }
        FieldScreenTables {
            window_frame_tiles: vec![frame],
            window_design_colours: vec![[0; 8]],
            window_pointer_tiles: vec![tile(20), tile(21), tile(22), tile(23)],
            small_sprite_tiles: vec![
                tile(30),
                tile(31),
                tile(32),
                tile(33),
                tile(34),
                tile(35),
                tile(36),
                tile(37),
            ],
            credits_tiles: vec![tile(40); CREDITS_TILES],
            credits_texts,
            tunnel_window_sizes: vec![],
            tunnel_flicker_levels: vec![],
            tunnel_ground_reds: vec![],
            tunnel_ground_blues: vec![],
            tunnel_star_blues: vec![],
            tunnel_tint_shades: vec![],
        }
    }

    #[test]
    fn tile_graphics_sheets_frame_sprites_pointer_and_letters_load() {
        let mut resources = VideoResources::new();
        let video = FieldVideo::new(&mut resources);
        let mut sheet_bytes = Vec::new();
        sheet_bytes.extend_from_slice(&tile(0x77).dots.concat());
        sheet_bytes.extend_from_slice(&tile(0x88).dots.concat());
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let mut ground_sheets = [PLACE_HAS_NONE; 8];
        ground_sheets[0] = 0;
        let places = FieldPlacesTables {
            place_records: vec![],
            place_layouts: vec![],
            layout_tiles: vec![],
            layout_ground: vec![],
            ground_kinds: vec![],
            place_tile_sets: empty.clone(),
            place_over_sets: empty.clone(),
            ground_sheet_sets: vec![ground_sheets],
            ground_sheets: BlockSet::from_parts(vec![0, 128], &sheet_bytes),
            over_sheets: BlockSet::from_parts(vec![0, 128], &sheet_bytes),
            place_colours: vec![],
            place_exits: empty.clone(),
            place_chests: empty.clone(),
        };
        let place = PlaceRecord {
            tile_set: 0,
            over_set: 0,
            ..PlaceRecord::default()
        };
        field_load_tile_graphics(&video, &mut resources, &places, &place);
        assert_eq!(
            resources.tile(video.ground_tiles, 0x100).map(|t| t.dots[0][0]),
            Some(0x77)
        );
        assert_eq!(
            resources.tile(video.ground_tiles, 0x101).map(|t| t.dots[0][0]),
            Some(0x88)
        );
        let mut map = FieldMap::default();
        map_load_layer3_tiles(&video, &mut resources, &mut map, &places, &place);
        assert_eq!(
            resources.tile(video.over_tiles, 1).map(|t| t.dots[0][0]),
            Some(0x88)
        );
        let no_over = PlaceRecord {
            over_set: PLACE_HAS_NONE,
            ..place
        };
        map_load_layer3_tiles(&video, &mut resources, &mut map, &places, &no_over);
        assert!(map.layer_3_given_up);
        let screen = screen_tables(empty);
        map_load_other_layer3_tiles(&video, &mut resources, &screen);
        assert_eq!(
            resources.tile(video.over_tiles, 0).map(|t| t.dots[0][0]),
            Some(40)
        );
        let game = Game::default();
        window_load_frame_tiles(&video, &mut resources, &game, &screen);
        assert_eq!(
            resources.tile(video.ground_tiles, FIELD_FRAME_TILES).map(|t| t.dots[0][0]),
            Some(1)
        );
        assert_eq!(
            resources
                .tile(video.ground_tiles, FIELD_FRAME_TILES_MORE)
                .map(|t| t.dots[0][0]),
            Some(17)
        );
        field_load_small_sprites(&video, &mut resources, &screen);
        assert_eq!(
            resources.tile(video.sprite_tiles, 0).map(|t| t.dots[0][0]),
            Some(30)
        );
        assert_eq!(
            resources.tile(video.sprite_tiles, 0x10).map(|t| t.dots[0][0]),
            Some(32)
        );
        window_load_pointer_tiles(&video, &mut resources, &screen);
        assert_eq!(
            resources.tile(video.over_tiles, FIELD_OVER_POINTER).map(|t| t.dots[0][0]),
            Some(20)
        );
        resources.tiles_write(video.over_tiles, FIELD_OVER_LETTERS, &[tile(99)]);
        window_clear_letters(&video, &mut resources);
        assert_eq!(
            resources.tile(video.over_tiles, FIELD_OVER_LETTERS).map(|t| t.dots[0][0]),
            Some(0)
        );
    }
}

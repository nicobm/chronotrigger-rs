//! `map_tiles_draw.c`: a place's layers drawn into `field_maps`, from the
//! numbers of the 16-dot map tiles to the four cells that each is made of.

use crate::data::tables::field::{
    FieldPlacesTables, FieldSidesTables, MapTile, PlaceRecord, OVER_SET_TILES, PLACE_HAS_NONE,
    SET_TILES,
};
use crate::field::map_rooms::{map_room_covers, map_room_forget};
use crate::field::map_sides::{
    map_side_covers, map_side_forget, map_side_look, map_sides_draw_again,
};
use crate::field::field_video::FieldVideo;
use crate::field::{FieldMap, FieldScreen, LAYER_3, MAP_SIDE};
use crate::video::picture::{Cell, VideoResources, SCREEN_LINES, SCREEN_WIDTH, SHOW_1};

const SIDE: usize = 64;

/// The state of tiles that changed in the map's numbers and wait to be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapTilesWaiting {
    pub layers: [[u8; MAP_SIDE]; MAP_SIDE],
    pub any: bool,
}

impl Default for MapTilesWaiting {
    fn default() -> Self {
        Self {
            layers: [[0; MAP_SIDE]; MAP_SIDE],
            any: false,
        }
    }
}

/// The place tables and record that a map drawing needs.
pub struct MapDrawTables<'a> {
    pub places: &'a FieldPlacesTables<'a>,
    pub sides: &'a FieldSidesTables<'a>,
    pub place: &'a PlaceRecord,
    pub place_index: usize,
}

fn tile_there(layer: &crate::field::MapLayer, column: usize, row: usize) -> (usize, usize) {
    let mut column = column;
    let mut row = row;
    if layer.goes_round {
        let columns = usize::from(layer.loop_columns) / 2;
        let rows = usize::from(layer.loop_rows) / 2;
        if columns != 0 {
            column %= columns;
        }
        if rows != 0 {
            row %= rows;
        }
    }
    (
        (column as u8 & layer.column_mask) as usize,
        (row as u8 & layer.row_mask) as usize,
    )
}

fn looks(tables: &MapDrawTables<'_>, layer: usize, number: u16) -> Option<MapTile> {
    if usize::from(number) >= SET_TILES {
        return map_side_look(tables, usize::from(number) - SET_TILES);
    }
    if layer == LAYER_3 {
        if tables.place.over_set == PLACE_HAS_NONE {
            None
        } else {
            tables.places.map_over_tile_at(
                usize::from(tables.place.over_set),
                usize::from(number % OVER_SET_TILES as u16),
            )
        }
    } else if tables.place.tile_set == PLACE_HAS_NONE {
        None
    } else {
        tables
            .places
            .map_tile_at(usize::from(tables.place.tile_set), usize::from(number))
    }
}

/// `MapDrawNumber`: draws one map tile number into four cells.
pub fn map_draw_number(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    tables: &MapDrawTables<'_>,
    layer: usize,
    column: u32,
    row: u32,
    number: u16,
) {
    let look = looks(tables, layer, number).unwrap_or_default();
    let map = video.maps[layer];
    let x = column * 2;
    let y = row * 2;
    for (dx, dy, cell) in [
        (0u32, 0u32, look.cells[0]),
        (1, 0, look.cells[1]),
        (0, 1, look.cells[2]),
        (1, 1, look.cells[3]),
    ] {
        if let Some(slot) = resources.map_at(map, x + dx, y + dy) {
            *slot = cell;
        }
    }
    resources.map_changed(map, y, 2);
}

/// `MapDrawOwn`: draws the tile that stands at a place of a layer's map.
pub fn map_draw_own(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
    column: u32,
    row: u32,
) {
    let Some(of) = field_map.layers.get(layer) else {
        return;
    };
    let (tile_column, tile_row) = tile_there(of, column as usize, row as usize);
    let number = field_map
        .tiles
        .get(layer)
        .and_then(|tiles| tiles.get(tile_row))
        .and_then(|line| line.get(tile_column))
        .copied()
        .unwrap_or(0);
    map_draw_number(video, resources, tables, layer, column, row, number);
}

fn wait_no_more(
    waiting: &mut MapTilesWaiting,
    layer: usize,
    column: i32,
    row: i32,
    columns: i32,
    rows: i32,
) {
    if columns <= 0 || rows <= 0 {
        return;
    }
    let total = rows * columns;
    for n in 0..total {
        if !waiting.any {
            break;
        }
        let r = ((row + n / columns) % MAP_SIDE as i32).rem_euclid(MAP_SIDE as i32) as usize;
        let c = ((column + n % columns) % MAP_SIDE as i32).rem_euclid(MAP_SIDE as i32) as usize;
        waiting.layers[r][c] &= !(SHOW_1 << layer);
    }
}

/// `MapDrawTiles`: draws some tiles of a layer, wherever they stand in the map.
#[allow(clippy::too_many_arguments)]
pub fn map_draw_tiles(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
    column: i32,
    row: i32,
    columns: i32,
    rows: i32,
) {
    let of = &field_map.layers[layer];
    if layer == LAYER_3 && (!of.there || field_map.layer_3_given_up) {
        return;
    }
    for to_row in 0..SIDE {
        for to_column in 0..SIDE {
            let (tile_column, tile_row) = tile_there(of, to_column, to_row);
            if (tile_column as i32) >= column
                && (tile_column as i32) < column + columns
                && (tile_row as i32) >= row
                && (tile_row as i32) < row + rows
                && !map_side_covers(video, field_map, tables, layer, to_column as u32, to_row as u32)
                && !map_room_covers(video, tables, layer, to_column as u32, to_row as u32)
            {
                map_draw_own(
                    video,
                    resources,
                    field_map,
                    tables,
                    layer,
                    to_column as u32,
                    to_row as u32,
                );
            }
        }
    }
    wait_no_more(&mut video.waiting, layer, column, row, columns, rows);
}

fn is_on_screen(
    layer: usize,
    column: usize,
    row: usize,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
) -> bool {
    let of = &field_map.layers[layer];
    let x = field_screen.scroll_x[layer];
    let y = field_screen.scroll_y[layer] + 1;
    let left = x >> 4;
    let right = (x + SCREEN_WIDTH as i32 - 1) >> 4;
    let top = y >> 4;
    let foot = (y + SCREEN_LINES as i32 - 1) >> 4;
    of.goes_round
        || ((((column as i32 - left) & i32::from(of.column_mask)) <= right - left)
            && (((row as i32 - top) & i32::from(of.row_mask)) <= foot - top))
}

/// `MapTilesWait`: lets changed tiles wait to be drawn.
pub fn map_tiles_wait(
    waiting: &mut MapTilesWaiting,
    layer: usize,
    column: i32,
    row: i32,
    columns: i32,
    rows: i32,
) {
    if columns <= 0 || rows <= 0 {
        return;
    }
    for n in 0..rows * columns {
        let r = ((row + n / columns) % MAP_SIDE as i32).rem_euclid(MAP_SIDE as i32) as usize;
        let c = ((column + n % columns) % MAP_SIDE as i32).rem_euclid(MAP_SIDE as i32) as usize;
        waiting.layers[r][c] |= SHOW_1 << layer;
    }
    waiting.any = true;
}

/// `MapDrawWaiting`: draws those of the waiting tiles that are not on screen.
pub fn map_draw_waiting(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
) {
    if !video.waiting.any {
        return;
    }
    let mut drawn = [[0u8; MAP_SIDE]; MAP_SIDE];
    let mut layers = 0u8;
    video.waiting.any = false;
    for row in 0..MAP_SIDE {
        for column in 0..MAP_SIDE {
            let bits = video.waiting.layers[row][column];
            for layer in 0..8usize {
                if (bits >> layer) == 0 {
                    break;
                }
                if (bits >> layer & 1) != 0 && !is_on_screen(layer, column, row, field_map, field_screen)
                {
                    drawn[row][column] |= SHOW_1 << layer;
                }
            }
            video.waiting.layers[row][column] &= !drawn[row][column];
            video.waiting.any |= video.waiting.layers[row][column] != 0;
            layers |= drawn[row][column];
        }
    }
    for layer in 0..8usize {
        if (layers >> layer) == 0 {
            break;
        }
        if (layers >> layer & 1) == 0
            || (layer == LAYER_3
                && (!field_map.layers[layer].there || field_map.layer_3_given_up))
        {
            continue;
        }
        for row in 0..SIDE {
            for column in 0..SIDE {
                let (tile_column, tile_row) =
                    tile_there(&field_map.layers[layer], column, row);
                if (drawn[tile_row][tile_column] >> layer & 1) != 0
                    && !map_side_covers(
                        video,
                        field_map,
                        tables,
                        layer,
                        column as u32,
                        row as u32,
                    )
                    && !map_room_covers(video, tables, layer, column as u32, row as u32)
                {
                    map_draw_own(
                        video,
                        resources,
                        field_map,
                        tables,
                        layer,
                        column as u32,
                        row as u32,
                    );
                }
            }
        }
    }
    if layers & SHOW_1 != 0 {
        map_sides_draw_again(video, resources, field_map, tables);
    }
}

/// `MapClearLayerPicture`: empties a layer's part of the map that shows the place.
pub fn map_clear_layer_picture(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    tables: &MapDrawTables<'_>,
    layer: usize,
) {
    map_side_forget(video, tables, layer);
    map_room_forget(video, layer);
    wait_no_more(
        &mut video.waiting,
        layer,
        0,
        0,
        MAP_SIDE as i32,
        MAP_SIDE as i32,
    );
    let map = video.maps[layer];
    resources.map_fill(
        map,
        0,
        0,
        crate::field::FIELD_MAP_CELLS as u32,
        crate::field::FIELD_MAP_CELLS as u32,
        Cell::default(),
    );
}

/// `MapDrawLayer`: draws all of a layer.
#[allow(clippy::too_many_arguments)]
pub fn map_draw_layer(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
) {
    if layer == LAYER_3 {
        map_clear_layer_picture(video, resources, tables, layer);
    }
    map_side_forget(video, tables, layer);
    map_room_forget(video, layer);
    map_draw_tiles(
        video,
        resources,
        field_map,
        tables,
        layer,
        0,
        0,
        SIDE as i32,
        SIDE as i32,
    );
}

/// `MapDrawAll`: draws all three layers.
pub fn map_draw_all(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
) {
    for layer in 0..crate::field::FIELD_LAYERS {
        map_draw_layer(video, resources, field_map, tables, layer);
    }
}

/// `MapSetTile`: sets one tile number and draws it.
#[allow(clippy::too_many_arguments)]
pub fn map_set_tile(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &mut FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
    tile: crate::field::TileSpot,
    number: u16,
) {
    if let Some(slot) = field_map
        .tiles
        .get_mut(layer)
        .and_then(|tiles| tiles.get_mut(usize::from(tile.row)))
        .and_then(|line| line.get_mut(usize::from(tile.column)))
    {
        *slot = number;
    }
    map_draw_tiles(
        video,
        resources,
        field_map,
        tables,
        layer,
        i32::from(tile.column),
        i32::from(tile.row),
        1,
        1,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldSidesTables, MapTile, PlaceRecord,
    };
    use crate::field::field_video::FieldVideo;
    use crate::field::{FieldMap, FieldScreen, MapLayer};
    use crate::video::picture::{Cell, VideoResources};

    fn map_tile(number: u16) -> Vec<u8> {
        let cells = [
            Cell {
                tile: number,
                palette: 0,
                priority: 0,
                hflip: 0,
                vflip: 0,
            },
            Cell {
                tile: number + 1,
                palette: 0,
                priority: 0,
                hflip: 0,
                vflip: 0,
            },
            Cell {
                tile: number + 2,
                palette: 0,
                priority: 0,
                hflip: 0,
                vflip: 0,
            },
            Cell {
                tile: number + 3,
                palette: 0,
                priority: 0,
                hflip: 0,
                vflip: 0,
            },
        ];
        let mut bytes = Vec::new();
        for cell in cells {
            bytes.extend_from_slice(&cell.tile.to_le_bytes());
            bytes.push(cell.palette);
            bytes.push(cell.priority);
            bytes.push(cell.hflip);
            bytes.push(cell.vflip);
        }
        bytes
    }

    #[test]
    fn drawing_numbers_own_tiles_waiting_and_setting_work() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let tile_data = map_tile(0x10);
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let places = FieldPlacesTables {
            place_records: vec![],
            place_layouts: vec![],
            layout_tiles: vec![],
            layout_ground: vec![],
            ground_kinds: vec![],
            place_tile_sets: BlockSet::from_parts(vec![0, 24], &tile_data),
            place_over_sets: BlockSet::from_parts(vec![0, 24], &tile_data),
            ground_sheet_sets: vec![],
            ground_sheets: empty.clone(),
            over_sheets: empty.clone(),
            place_colours: vec![],
            place_exits: empty.clone(),
            place_chests: empty.clone(),
        };
        let sides = FieldSidesTables {
            side_set_of_place: vec![],
            side_sets: empty.clone(),
            side_looks: empty.clone(),
            side_art: empty.clone(),
            side_over_art: empty.clone(),
            side_tiles: vec![],
            place_rooms: empty,
        };
        let place = PlaceRecord {
            tile_set: 0,
            over_set: 0,
            ..PlaceRecord::default()
        };
        let tables = MapDrawTables {
            places: &places,
            sides: &sides,
            place: &place,
            place_index: 0,
        };
        let mut map = FieldMap {
            layers: [MapLayer {
                columns: 64,
                rows: 64,
                column_mask: 63,
                row_mask: 63,
                there: true,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        map.tiles[0][1][2] = 0;
        let screen = FieldScreen::default();
        map_draw_number(&mut video, &mut resources, &tables, 0, 2, 1, 0);
        let map_id = video.maps[0];
        assert_eq!(resources.map_cell(map_id, 4, 2).map(|c| c.tile), Some(0x10));
        assert_eq!(resources.map_cell(map_id, 5, 2).map(|c| c.tile), Some(0x11));
        assert_eq!(resources.map_cell(map_id, 4, 3).map(|c| c.tile), Some(0x12));
        assert_eq!(resources.map_cell(map_id, 5, 3).map(|c| c.tile), Some(0x13));
        map_draw_own(&mut video, &mut resources, &map, &tables, 0, 2, 1);
        map_draw_tiles(
            &mut video,
            &mut resources,
            &map,
            &tables,
            0,
            2,
            1,
            1,
            1,
        );
        map_tiles_wait(&mut video.waiting, 0, 2, 1, 1, 1);
        assert!(video.waiting.any);
        assert_eq!(video.waiting.layers[1][2], SHOW_1);
        map_draw_waiting(&mut video, &mut resources, &map, &screen, &tables);
        assert_eq!(video.waiting.layers[1][2], SHOW_1);
        map_set_tile(
            &mut video,
            &mut resources,
            &mut map,
            &tables,
            0,
            crate::field::TileSpot { column: 3, row: 1 },
            0,
        );
        assert_eq!(map.tiles[0][1][3], 0);
        map_clear_layer_picture(&mut video, &mut resources, &tables, 0);
        assert_eq!(resources.map_cell(map_id, 0, 0), Some(Cell::default()));
        map_draw_layer(&mut video, &mut resources, &map, &tables, 0);
        map_draw_all(&mut video, &mut resources, &map, &tables);
        let _: Option<MapTile> = None;
    }
}

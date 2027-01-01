//! `map_sides.c`: scenery beside a place that is narrower than a wide window.

use crate::data::cursor::parse_records;
use crate::data::tables::field::{MapTile, PlaceSide, PLACE_HAS_NO_SIDES, PLACE_HAS_NONE};
use crate::field::map_rooms::map_room_covers;
use crate::field::map_tiles_draw::{
    map_draw_number, map_draw_own, MapDrawTables,
};
use crate::field::field_video::FieldVideo;
use crate::field::{FieldMap, FieldScreen, MapCopy, FIELD_LAYERS, LAYER_1, MAP_SIDE, TILE_DOTS};
use crate::video::lines::Tile;
use crate::video::picture::{Picture, VideoResources, SCREEN_WIDTH};
use crate::video::view::View;

const ON_LEFT: usize = 0;
const ON_RIGHT: usize = 1;
const BOTH_SIDES: usize = 2;
const SIDES_MOST: usize = 8;
const BARS_MOST: usize = 8;
const BAR_COLUMNS: usize = 16;
const FIELD_SIDE_TILES: u32 = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LaidBar {
    pub row: u8,
    pub number: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapSidesState {
    pub shown: [[bool; BOTH_SIDES]; SIDES_MOST],
    pub art_is_there: bool,
    pub laid: [LaidBar; BARS_MOST],
    pub laid_count: u8,
    pub laid_drawn: bool,
    pub laid_changed: bool,
}

fn set_here(tables: &MapDrawTables<'_>) -> u16 {
    tables.sides.side_set_for_place(tables.place_index)
}

fn sides_here(tables: &MapDrawTables<'_>) -> Vec<PlaceSide> {
    let set = set_here(tables);
    if set == PLACE_HAS_NO_SIDES {
        return Vec::new();
    }
    tables
        .sides
        .side_set(usize::from(set))
        .unwrap_or_default()
}

/// `MapHasSides`: whether this place has scenery at its sides.
#[must_use]
pub fn map_has_sides(tables: &MapDrawTables<'_>) -> bool {
    set_here(tables) != PLACE_HAS_NO_SIDES
}

fn write_art(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    tables: &MapDrawTables<'_>,
) {
    let set = set_here(tables);
    if set == PLACE_HAS_NO_SIDES {
        return;
    }
    let ground = tables
        .sides
        .side_art_block(usize::from(set))
        .and_then(|bytes| parse_records::<Tile>(bytes).ok())
        .unwrap_or_default();
    let over = tables
        .sides
        .side_over_art_block(usize::from(set))
        .and_then(|bytes| parse_records::<Tile>(bytes).ok())
        .unwrap_or_default();
    resources.tiles_write(video.ground_tiles, FIELD_SIDE_TILES, &ground);
    resources.tiles_write(video.over_tiles, FIELD_SIDE_TILES, &over);
    video.sides.art_is_there = true;
}

fn first_column(side: &PlaceSide, hand: usize) -> i32 {
    if hand == ON_LEFT {
        i32::from(side.first) - i32::from(side.columns)
    } else {
        i32::from(side.last) + 1
    }
}

fn side_period(side: &PlaceSide, field_map: &FieldMap) -> u32 {
    let layer = &field_map.layers[usize::from(side.layer)];
    let mut rows = u32::from(layer.row_mask) + 1;
    if layer.goes_round && u32::from(layer.loop_rows) / 2 < rows {
        rows = u32::from(layer.loop_rows) / 2;
    }
    if u32::from(side.rows) == rows {
        rows
    } else {
        MAP_SIDE as u32
    }
}

fn is_gone(
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    side: &PlaceSide,
    hand: usize,
    number: &mut u16,
) -> bool {
    if side.goes == 0 {
        return false;
    }
    let Some(layout) = tables
        .places
        .place_layouts
        .get(usize::from(tables.place.layout))
    else {
        return false;
    };
    let layer = &field_map.layers[usize::from(side.layer)];
    let column = if hand == ON_LEFT {
        side.first
    } else {
        side.last
    };
    let layer_index = usize::from(side.layer);
    for row in u32::from(side.top)..u32::from(side.top) + u32::from(side.rows) {
        let of = row & u32::from(layer.row_mask);
        let value = field_map
            .tiles
            .get(layer_index)
            .and_then(|tiles| tiles.get(of as usize))
            .and_then(|line| line.get(usize::from(column)))
            .copied()
            .unwrap_or(0);
        *number = value;
        let layout_at = layout.tiles[layer_index] as usize
            + of as usize * (usize::from(layer.column_mask) + 1)
            + usize::from(column);
        if tables.places.layout_tiles.get(layout_at).copied() != Some(value) {
            return true;
        }
    }
    false
}

fn draw_side(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    side: &PlaceSide,
    hand: usize,
    stands: bool,
) {
    let first = first_column(side, hand);
    let period = side_period(side, field_map).max(1);
    let mut instead = 0u16;
    let gone = stands && is_gone(field_map, tables, side, hand, &mut instead);
    let layer = usize::from(side.layer);
    for row in 0..usize::from(side.rows) {
        let tile_start = side.tiles as usize
            + (row * 2 + usize::from(hand == ON_RIGHT)) * usize::from(side.columns);
        for n in 0..usize::from(side.columns) {
            let column = (first + n as i32).rem_euclid(MAP_SIDE as i32) as u32;
            let mut at = u32::from(side.top) + row as u32;
            while at < MAP_SIDE as u32 {
                if stands {
                    let number = if gone {
                        instead
                    } else {
                        tables
                            .sides
                            .side_tiles
                            .get(tile_start + n)
                            .copied()
                            .unwrap_or(0)
                    };
                    map_draw_number(video, resources, tables, layer, column, at, number);
                } else {
                    map_draw_own(video, resources, field_map, tables, layer, column, at);
                }
                at += period;
            }
        }
    }
}

/// `MapSideLook`: one of the side tiles that the converter made.
#[must_use]
pub fn map_side_look(tables: &MapDrawTables<'_>, number: usize) -> Option<MapTile> {
    let set = set_here(tables);
    if set == PLACE_HAS_NO_SIDES {
        return None;
    }
    tables.sides.side_look_at(usize::from(set), number)
}

fn goes_round_wider(side: &PlaceSide) -> bool {
    i32::from(side.last) - i32::from(side.first) + 1 + 2 * i32::from(side.columns)
        == MAP_SIDE as i32
}

fn edge_is_kept(
    side: &PlaceSide,
    hand: usize,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
) -> bool {
    let layer = usize::from(side.layer);
    let dot = field_screen.scroll_x[layer];
    let left = dot >= i32::from(side.first) * TILE_DOTS;
    let right = dot + SCREEN_WIDTH as i32 <= (i32::from(side.last) + 1) * TILE_DOTS;
    if goes_round_wider(side) {
        return true;
    }
    if layer == LAYER_1
        && (field_map.limits.left != side.first || field_map.limits.right != side.last)
    {
        return false;
    }
    if field_map.layers[layer].goes_round {
        return left && right;
    }
    if hand == ON_LEFT { left } else { right }
}

fn draw_bars(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    wide: bool,
) {
    let bars = video.sides.laid;
    let count = usize::from(video.sides.laid_count);
    for bar in bars.iter().take(count) {
        for column in 0..MAP_SIDE as u32 {
            if wide {
                map_draw_number(
                    video,
                    resources,
                    tables,
                    LAYER_1,
                    column,
                    u32::from(bar.row),
                    bar.number,
                );
            } else if !map_side_covers(video, field_map, tables, LAYER_1, column, u32::from(bar.row))
                && !map_room_covers(video, tables, LAYER_1, column, u32::from(bar.row))
            {
                map_draw_own(
                    video,
                    resources,
                    field_map,
                    tables,
                    LAYER_1,
                    column,
                    u32::from(bar.row),
                );
            }
        }
    }
    video.sides.laid_drawn = wide;
    video.sides.laid_changed = false;
}

/// `MapSidesDrawAgain`: redraws the sides of layer 1 that have changed.
pub fn map_sides_draw_again(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
) {
    let sides = sides_here(tables);
    for (n, side) in sides.iter().enumerate() {
        for hand in 0..BOTH_SIDES {
            if side.goes != 0
                && usize::from(side.layer) == LAYER_1
                && video
                    .sides
                    .shown
                    .get(n)
                    .and_then(|hands| hands.get(hand))
                    .copied()
                    .unwrap_or(false)
            {
                draw_side(video, resources, field_map, tables, side, hand, true);
            }
        }
    }
}

/// `MapSidesFollow`: lets a copied bar of layer 1 go on to the picture's
/// edges.
pub fn map_sides_follow(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    copy: &MapCopy,
) {
    let row = usize::from(copy.to_row % MAP_SIDE as u8);
    let column = usize::from(copy.to_column % MAP_SIDE as u8);
    let first = field_map
        .tiles
        .get(LAYER_1)
        .and_then(|tiles| tiles.get(row))
        .and_then(|line| line.get(column))
        .copied()
        .unwrap_or(0);
    map_sides_draw_again(video, resources, field_map, tables);
    if copy.first_row != copy.last_row
        || i32::from(copy.last_column) - i32::from(copy.first_column) + 1 < BAR_COLUMNS as i32
        || i32::from(copy.to_column) + BAR_COLUMNS as i32 > MAP_SIDE as i32
        || first == 0
    {
        return;
    }
    let mut same = 1usize;
    while same < BAR_COLUMNS {
        let value = field_map
            .tiles
            .get(LAYER_1)
            .and_then(|tiles| tiles.get(row))
            .and_then(|line| line.get(column + same))
            .copied()
            .unwrap_or(0);
        if value != first {
            break;
        }
        same += 1;
    }
    if same == BAR_COLUMNS && usize::from(video.sides.laid_count) < BARS_MOST {
        let index = usize::from(video.sides.laid_count);
        if let Some(bar) = video.sides.laid.get_mut(index) {
            *bar = LaidBar {
                row: copy.to_row,
                number: first,
            };
        }
        video.sides.laid_count = video.sides.laid_count.wrapping_add(1);
        video.sides.laid_changed = true;
    }
}

/// `MapSidesFit`: shows or takes away the sides for the present picture.
#[allow(clippy::too_many_arguments)]
pub fn map_sides_fit(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    picture: &Picture,
    view: &View,
) {
    let wide = picture.first_column(view) < 0;
    let sides = sides_here(tables);
    for come in 0..2usize {
        for (n, side) in sides.iter().enumerate() {
            for hand in 0..BOTH_SIDES {
                let stands = wide && edge_is_kept(side, hand, field_map, field_screen);
                let shown = video
                    .sides
                    .shown
                    .get(n)
                    .and_then(|hands| hands.get(hand))
                    .copied()
                    .unwrap_or(false);
                if stands == shown || stands != (come == 1) {
                    continue;
                }
                if stands && !video.sides.art_is_there {
                    write_art(video, resources, tables);
                }
                draw_side(video, resources, field_map, tables, side, hand, stands);
                if let Some(hands) = video.sides.shown.get_mut(n)
                    && let Some(slot) = hands.get_mut(hand)
                {
                    *slot = stands;
                }
                video.sides.laid_changed = true;
            }
        }
    }
    if video.sides.laid_count != 0 && (video.sides.laid_changed || video.sides.laid_drawn != wide) {
        draw_bars(video, resources, field_map, tables, wide);
    }
}

/// `MapSidesForget`: forgets what stood at the sides of a layer.
pub fn map_side_forget(video: &mut FieldVideo, tables: &MapDrawTables<'_>, layer: usize) {
    let sides = sides_here(tables);
    for n in 0..SIDES_MOST {
        if sides
            .get(n)
            .is_none_or(|side| usize::from(side.layer) == layer)
            && let Some(hands) = video.sides.shown.get_mut(n)
        {
            hands[ON_LEFT] = false;
            hands[ON_RIGHT] = false;
        }
    }
    video.sides.art_is_there = false;
    if layer == LAYER_1 {
        video.sides.laid_count = 0;
    }
}

/// `MapSideCovers`: whether the side scenery covers a place of a layer.
#[must_use]
pub fn map_side_covers(
    video: &FieldVideo,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
    column: u32,
    row: u32,
) -> bool {
    let sides = sides_here(tables);
    for (n, side) in sides.iter().enumerate() {
        if usize::from(side.layer) != layer
            || row.wrapping_sub(u32::from(side.top)) % side_period(side, field_map).max(1)
                >= u32::from(side.rows)
        {
            continue;
        }
        for hand in 0..BOTH_SIDES {
            if video
                .sides
                .shown
                .get(n)
                .and_then(|hands| hands.get(hand))
                .copied()
                .unwrap_or(false)
                && column.wrapping_sub(first_column(side, hand) as u32) % (MAP_SIDE as u32)
                    < u32::from(side.columns)
            {
                return true;
            }
        }
    }
    false
}

/// `MapSidesOpen`: how many dots of scenery lie beside layer 1 on each side.
#[must_use]
pub fn map_sides_open(video: &FieldVideo, tables: &MapDrawTables<'_>) -> (i32, i32) {
    let sides = sides_here(tables);
    let mut left = 0;
    let mut right = 0;
    if !sides.is_empty() && usize::from(sides[0].layer) == LAYER_1 {
        if video.sides.shown[0][ON_LEFT] {
            left = i32::from(sides[0].columns) * TILE_DOTS;
        }
        if video.sides.shown[0][ON_RIGHT] {
            right = i32::from(sides[0].columns) * TILE_DOTS;
        }
    }
    (left, right)
}

const _: () = {
    let _ = (FIELD_LAYERS, PLACE_HAS_NONE);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldSidesTables, PlaceLayout, PlaceRecord,
    };
    use crate::field::field_video::FieldVideo;
    use crate::field::{FieldMap, FieldScreen, MapLayer};
    use crate::video::picture::{Cell, Picture, VideoResources};
    use crate::video::view::View;

    fn side_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0, 2, 5, 1, 0, 4]);
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes
    }

    fn map_tile_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        for n in 0..4u16 {
            bytes.extend_from_slice(&(0x10 + n).to_le_bytes());
            bytes.extend_from_slice(&[0, 0, 0, 0]);
        }
        bytes
    }

    #[test]
    fn sides_fit_open_cover_follow_and_forget_work() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let side_data = side_bytes();
        let tile_data = map_tile_bytes();
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let places = FieldPlacesTables {
            place_records: vec![],
            place_layouts: vec![PlaceLayout {
                tiles: [0, 0, 0],
                ..PlaceLayout::default()
            }],
            layout_tiles: vec![0; 4096],
            layout_ground: vec![],
            ground_kinds: vec![],
            place_tile_sets: BlockSet::from_parts(vec![0, 24], &tile_data),
            place_over_sets: empty.clone(),
            ground_sheet_sets: vec![],
            ground_sheets: empty.clone(),
            over_sheets: empty.clone(),
            place_colours: vec![],
            place_exits: empty.clone(),
            place_chests: empty.clone(),
        };
        let sides = FieldSidesTables {
            side_set_of_place: vec![0],
            side_sets: BlockSet::from_parts(vec![0, 12], &side_data),
            side_looks: empty.clone(),
            side_art: empty.clone(),
            side_over_art: empty.clone(),
            side_tiles: vec![0; 8],
            place_rooms: empty,
        };
        let place = PlaceRecord {
            tile_set: 0,
            ..PlaceRecord::default()
        };
        let tables = MapDrawTables {
            places: &places,
            sides: &sides,
            place: &place,
            place_index: 0,
        };
        assert!(map_has_sides(&tables));
        let mut map = FieldMap {
            layers: [MapLayer {
                columns: 6,
                rows: 6,
                column_mask: 63,
                row_mask: 63,
                there: true,
                ..MapLayer::default()
            }; 3],
            limits: crate::data::tables::field::ScrollLimits {
                left: 2,
                right: 5,
                top: 0,
                bottom: 63,
            },
            ..FieldMap::default()
        };
        let screen = FieldScreen {
            scroll_x: [32, 0, 0],
            ..FieldScreen::default()
        };
        let mut picture = Picture::new();
        picture.wide = true;
        let view = View {
            margin: 4,
            ..View::default()
        };
        map_sides_fit(&mut video, &mut resources, &map, &screen, &tables, &picture, &view);
        assert!(video.sides.shown[0][ON_LEFT]);
        assert!(!video.sides.shown[0][ON_RIGHT]);
        assert!(video.sides.art_is_there);
        assert_eq!(map_sides_open(&video, &tables), (16, 0));
        assert!(map_side_covers(&video, &map, &tables, LAYER_1, 1, 0));
        assert!(!map_side_covers(&video, &map, &tables, LAYER_1, 3, 0));
        assert_eq!(
            resources.map_cell(video.maps[0], 2, 0),
            Some(Cell {
                tile: 0x10,
                palette: 0,
                priority: 0,
                hflip: 0,
                vflip: 0
            })
        );
        let copy = MapCopy {
            first_column: 0,
            last_column: 15,
            first_row: 1,
            last_row: 1,
            to_column: 0,
            to_row: 2,
            parts: 0,
        };
        map.tiles[0][2][..16].fill(0);
        map_sides_follow(&mut video, &mut resources, &map, &tables, &copy);
        assert_eq!(video.sides.laid_count, 0);
        map_side_forget(&mut video, &tables, LAYER_1);
        assert!(!video.sides.shown[0][ON_LEFT]);
        assert!(!video.sides.art_is_there);
    }
}

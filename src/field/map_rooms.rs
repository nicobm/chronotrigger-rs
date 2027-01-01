//! `map_rooms.c`: one room of a map that has several.

use crate::data::tables::field::{PlaceRoom, PLACES};
use crate::field::map_sides::{map_side_covers, map_sides_open};
use crate::field::map_tiles_draw::{map_draw_number, map_draw_own, MapDrawTables};
use crate::field::field_video::FieldVideo;
use crate::field::{FieldMap, FieldScreen, FIELD_LAYERS, LAYER_1, LAYER_3, MAP_SIDE, TILE_DOTS};
use crate::video::picture::{Picture, VideoResources, SCREEN_LINES, SCREEN_WIDTH};
use crate::video::view::View;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenedRoom {
    pub hides: bool,
    pub column: i32,
    pub row: i32,
    pub parts: u32,
    pub nearest: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapRoomsState {
    pub opened: [OpenedRoom; FIELD_LAYERS],
}

#[derive(Clone, Copy)]
struct Tiles {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

fn parts_here(tables: &MapDrawTables<'_>) -> Vec<PlaceRoom> {
    tables
        .sides
        .place_rooms_of(tables.place_index)
        .unwrap_or_default()
}

fn apart(from: i32, to: i32, first: i32, last: i32) -> i32 {
    if from > last {
        from - last
    } else if to < first {
        first - to
    } else {
        0
    }
}

fn part_distance(part: &PlaceRoom, of: Tiles) -> i32 {
    apart(of.left, of.right, i32::from(part.first), i32::from(part.last))
        + apart(
            of.top,
            of.bottom,
            i32::from(part.top),
            i32::from(part.top) + i32::from(part.rows) - 1,
        )
}

fn find_open(list: &[PlaceRoom], now: &mut OpenedRoom) {
    const ACROSS: i32 = SCREEN_WIDTH as i32 / TILE_DOTS / 2;
    const DOWN: i32 = SCREEN_LINES as i32 / TILE_DOTS / 2;
    let column = now.column;
    let row = now.row;
    let middle = Tiles {
        left: column,
        right: column,
        top: row,
        bottom: row,
    };
    let screen = Tiles {
        left: column - ACROSS,
        right: column + ACROSS - 1,
        top: row - DOWN,
        bottom: row + DOWN - 1,
    };
    for n in 1..list.len() {
        let nearest = list.get(now.nearest);
        let distance_n = part_distance(&list[n], middle);
        let distance_nearest = nearest.map_or(i32::MAX, |part| part_distance(part, middle));
        if list[n].beside == 0 && distance_n < distance_nearest {
            now.nearest = n;
        }
    }
    let nearest_room = list.get(now.nearest).map(|part| part.room);
    for n in 0..list.len() {
        if list[n].beside != 0
            || (Some(list[n].room) != nearest_room && part_distance(&list[n], screen) != 0)
        {
            continue;
        }
        for (other, part) in list.iter().enumerate() {
            if part.beside == 0 && part.room == list[n].room && other < 32 {
                now.parts |= 1u32 << other;
            }
        }
    }
}

fn seen_at(at: i32, middle: i32) -> i32 {
    let sides = MAP_SIDE as i32;
    middle + ((at - middle + sides / 2) & (sides - 1)) - sides / 2
}

fn is_open(of: &OpenedRoom, column: i32, row: i32, list: &[PlaceRoom]) -> bool {
    let x = seen_at(column, of.column);
    let y = seen_at(row, of.row);
    for (n, part) in list.iter().enumerate() {
        if n >= 32 {
            break;
        }
        if of.hides
            && (of.parts >> n & 1) != 0
            && part_distance(
                part,
                Tiles {
                    left: x,
                    right: x,
                    top: y,
                    bottom: y,
                },
            ) == 0
        {
            return true;
        }
    }
    !of.hides
}

fn has_rooms(layer: usize, field_map: &FieldMap) -> bool {
    let of = &field_map.layers[layer];
    (layer != LAYER_3 || of.there) && !of.on_its_own && !of.half_speed && !of.goes_round
}

fn shows_room(now: &OpenedRoom, list: &[PlaceRoom], room: u8) -> bool {
    list.iter().enumerate().any(|(n, part)| {
        n < 32 && (now.parts >> n & 1) != 0 && part.room == room
    })
}

fn beside_at<'a>(
    now: &OpenedRoom,
    list: &'a [PlaceRoom],
    column: i32,
    row: i32,
) -> Option<&'a PlaceRoom> {
    let mut other = None;
    let nearest_room = list.get(now.nearest).map(|part| part.room);
    for part in list {
        if part.beside == 0
            || part_distance(
                part,
                Tiles {
                    left: column,
                    right: column,
                    top: row,
                    bottom: row,
                },
            ) != 0
        {
            continue;
        }
        if Some(part.room) == nearest_room {
            return Some(part);
        }
        if other.is_none() && shows_room(now, list, part.room) {
            other = Some(part);
        }
    }
    other
}

#[allow(clippy::too_many_arguments)]
fn draw_beside(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
    now: &OpenedRoom,
    list: &[PlaceRoom],
    column: i32,
    row: i32,
) {
    let beside = beside_at(now, list, column, row);
    let mut x = 0i32;
    let mut y = 0i32;
    let from = match beside {
        Some(part) => {
            x = (column - i32::from(part.first)) % i32::from(part.columns.max(1));
            y = (row - i32::from(part.top)) % i32::from(part.high.max(1));
            Some(part)
        }
        None => list.get(now.nearest),
    };
    let Some(from) = from else {
        return;
    };
    let layer_of = &field_map.layers[layer];
    let tile_row =
        ((i32::from(from.from_row) + y) & i32::from(layer_of.row_mask)) as usize;
    let tile_column =
        ((i32::from(from.from_column) + x) & i32::from(layer_of.column_mask)) as usize;
    let number = field_map
        .tiles
        .get(layer)
        .and_then(|tiles| tiles.get(tile_row))
        .and_then(|line| line.get(tile_column))
        .copied()
        .unwrap_or(0);
    map_draw_number(
        video,
        resources,
        tables,
        layer,
        column as u32,
        row as u32,
        number,
    );
}

#[allow(clippy::too_many_arguments)]
fn fit_layer(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
    layer: usize,
    now: &OpenedRoom,
    list: &[PlaceRoom],
) {
    let before = video.rooms.opened[layer];
    video.rooms.opened[layer] = *now;
    for row in 0..MAP_SIDE as i32 {
        for column in 0..MAP_SIDE as i32 {
            let open = is_open(now, column, row, list);
            if (open && is_open(&before, column, row, list))
                || map_side_covers(
                    video,
                    field_map,
                    tables,
                    layer,
                    column as u32,
                    row as u32,
                )
            {
                continue;
            }
            if open {
                map_draw_own(
                    video,
                    resources,
                    field_map,
                    tables,
                    layer,
                    column as u32,
                    row as u32,
                );
            } else {
                draw_beside(
                    video,
                    resources,
                    field_map,
                    tables,
                    layer,
                    now,
                    list,
                    column,
                    row,
                );
            }
        }
    }
}

fn are_same(one: &OpenedRoom, other: &OpenedRoom) -> bool {
    one.hides == other.hides
        && one.parts == other.parts
        && one.column == other.column
        && one.row == other.row
        && one.nearest == other.nearest
}

fn stands(now: &OpenedRoom, list: &[PlaceRoom], field_map: &FieldMap) -> bool {
    let mut left = false;
    let mut right = false;
    let mut beside = false;
    let nearest_room = list.get(now.nearest).map(|part| part.room);
    for part in list {
        beside |= part.beside != 0;
        if Some(part.room) == nearest_room {
            left |= i32::from(part.first) <= i32::from(field_map.limits.left);
            right |= i32::from(part.last) >= i32::from(field_map.limits.right);
        }
    }
    !(left && right && beside)
}

/// `MapRoomsFit`: hides everything but the room that the view is in.
#[allow(clippy::too_many_arguments)]
pub fn map_rooms_fit(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    picture: &Picture,
    view: &View,
) {
    let list = parts_here(tables);
    if list.is_empty() {
        return;
    }
    let mut now = OpenedRoom::default();
    if picture.first_column(view) < 0 {
        now.hides = true;
        now.column = ((field_screen.scroll_x[LAYER_1] + SCREEN_WIDTH as i32 / 2) / TILE_DOTS)
            & (MAP_SIDE as i32 - 1);
        now.row = ((field_screen.scroll_y[LAYER_1] + SCREEN_LINES as i32 / 2) / TILE_DOTS)
            & (MAP_SIDE as i32 - 1);
        find_open(&list, &mut now);
        let (left, right) = map_sides_open(video, tables);
        if left != 0 || right != 0 || !stands(&now, &list, field_map) {
            now.column = MAP_SIDE as i32 / 2;
        }
    }
    for layer in 0..FIELD_LAYERS {
        if has_rooms(layer, field_map) && !are_same(&now, &video.rooms.opened[layer]) {
            fit_layer(
                video,
                resources,
                field_map,
                tables,
                layer,
                &now,
                &list,
            );
        }
    }
}

/// `MapRoomsForget`: forgets a layer's rooms.
pub fn map_room_forget(video: &mut FieldVideo, layer: usize) {
    if let Some(opened) = video.rooms.opened.get_mut(layer) {
        *opened = OpenedRoom::default();
    }
}

/// `MapRoomCovers`: whether the dark of the rooms covers a place of a layer.
#[must_use]
pub fn map_room_covers(
    video: &FieldVideo,
    tables: &MapDrawTables<'_>,
    layer: usize,
    column: u32,
    row: u32,
) -> bool {
    let list = parts_here(tables);
    let now = video
        .rooms
        .opened
        .get(layer)
        .copied()
        .unwrap_or_default();
    !is_open(&now, column as i32, row as i32, &list)
}

/// `MapRoomStands`: whether there is dark on either side of the nearest room.
#[must_use]
pub fn map_room_stands(
    video: &FieldVideo,
    field_map: &FieldMap,
    tables: &MapDrawTables<'_>,
) -> bool {
    let list = parts_here(tables);
    let now = video.rooms.opened[LAYER_1];
    now.hides && stands(&now, &list, field_map)
}

/// `MapRoomHides`: whether a place on the original's screen lies in the dark.
#[must_use]
pub fn map_room_hides(
    video: &FieldVideo,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    x: i32,
    y: i32,
) -> bool {
    let list = parts_here(tables);
    let column = (field_screen.scroll_x[LAYER_1] + x + MAP_SIDE as i32 * TILE_DOTS)
        / TILE_DOTS;
    let row = (field_screen.scroll_y[LAYER_1] + y + MAP_SIDE as i32 * TILE_DOTS)
        / TILE_DOTS;
    !is_open(&video.rooms.opened[LAYER_1], column, row, &list)
}

const _: () = {
    let _ = PLACES;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldSidesTables, PlaceLayout, PlaceRecord, PlaceRoom,
    };
    use crate::field::field_video::FieldVideo;
    use crate::field::{FieldMap, FieldScreen, MapLayer};
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    fn room_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[10, 20, 10, 10, 0, 0, 0, 0, 0, 0]);
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes
    }

    #[test]
    fn rooms_fit_hide_cover_and_forget_work() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let room_data = room_bytes();
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let places = FieldPlacesTables {
            place_records: vec![],
            place_layouts: vec![PlaceLayout::default()],
            layout_tiles: vec![0; 4096],
            layout_ground: vec![],
            ground_kinds: vec![],
            place_tile_sets: empty.clone(),
            place_over_sets: empty.clone(),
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
            place_rooms: BlockSet::from_parts(vec![0, 12], &room_data),
        };
        let place = PlaceRecord::default();
        let tables = MapDrawTables {
            places: &places,
            sides: &sides,
            place: &place,
            place_index: 0,
        };
        let map = FieldMap {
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
        let screen = FieldScreen::default();
        let mut picture = Picture::new();
        picture.wide = true;
        let view = View {
            margin: 8,
            ..View::default()
        };
        map_rooms_fit(&mut video, &mut resources, &map, &screen, &tables, &picture, &view);
        assert!(video.rooms.opened[0].hides);
        assert_eq!(video.rooms.opened[0].parts & 1, 1);
        assert_eq!(video.rooms.opened[0].nearest, 0);
        assert!(map_room_stands(&video, &map, &tables));
        assert!(map_room_covers(&video, &tables, 0, 0, 0));
        assert!(!map_room_covers(&video, &tables, 0, 15, 15));
        assert!(map_room_hides(&video, &screen, &tables, 0, 0));
        assert!(!map_room_hides(&video, &screen, &tables, 240, 240));
        let _ = PlaceRoom::default;
        map_room_forget(&mut video, 0);
        assert_eq!(video.rooms.opened[0], OpenedRoom::default());
        map_rooms_fit(&mut video, &mut resources, &map, &screen, &tables, &picture, &view);
        map_room_forget(&mut video, 0);
        assert!(!map_room_covers(&video, &tables, 0, 0, 0));
    }
}

//! `map_tile_changes.c`: single map tiles that change while the map is shown:
//! doors and chests.

use crate::field::{
    FieldMap, FieldState, MapHost, TileSpot, DOORS_REMEMBERED, LAYER_1,
};

const DOOR_ROWS: usize = 3;

struct DoorKind {
    closed: u16,
    beside: i8,
    rows: u8,
    open: [[u16; 2]; DOOR_ROWS],
}

const DOOR_KINDS: [DoorKind; 5] = [
    DoorKind {
        closed: 0x1E6,
        beside: 0,
        rows: 2,
        open: [[0x1E7, 0], [0x1E5, 0], [0, 0]],
    },
    DoorKind {
        closed: 0x1EC,
        beside: 1,
        rows: 2,
        open: [[0x1ED, 0x1EF], [0x1E9, 0x1EB], [0, 0]],
    },
    DoorKind {
        closed: 0x1EE,
        beside: -1,
        rows: 2,
        open: [[0x1EF, 0x1ED], [0x1EB, 0x1E9], [0, 0]],
    },
    DoorKind {
        closed: 0x1FA,
        beside: 1,
        rows: 3,
        open: [[0x1FB, 0x1FD], [0x1F7, 0x1F9], [0x1F3, 0x1F5]],
    },
    DoorKind {
        closed: 0x1FC,
        beside: -1,
        rows: 3,
        open: [[0x1FD, 0x1FB], [0x1F9, 0x1F7], [0x1F5, 0x1F3]],
    },
];

fn set_tile(field_map: &mut FieldMap, layer: usize, tile: TileSpot, number: u16) {
    if let Some(row) = field_map.tiles.get_mut(layer).and_then(|tiles| {
        tiles
            .get_mut(usize::from(tile.row))
            .and_then(|line| line.get_mut(usize::from(tile.column)))
    }) {
        *row = number;
    }
}

fn map_set_tile(
    field_map: &mut FieldMap,
    host: &mut dyn MapHost,
    layer: usize,
    tile: TileSpot,
    number: u16,
) {
    set_tile(field_map, layer, tile, number);
    host.map_draw_tiles(
        field_map,
        layer,
        i32::from(tile.column),
        i32::from(tile.row),
        1,
        1,
    );
}

fn remember_door(state: &mut FieldState, door: TileSpot) {
    for n in 0..usize::from(state.field_doors.opened_count) {
        if let Some(opened) = state.field_doors.opened.get(n)
            && opened.column == door.column
            && opened.row == door.row
        {
            return;
        }
    }
    if usize::from(state.field_doors.opened_count) < DOORS_REMEMBERED {
        let index = usize::from(state.field_doors.opened_count);
        if let Some(slot) = state.field_doors.opened.get_mut(index) {
            *slot = door;
        }
        state.field_doors.opened_count = state.field_doors.opened_count.wrapping_add(1);
    }
}

/// `MapOpenDoor`: opens the door whose foot is on that tile, and draws it.
pub fn map_open_door(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    host: &mut dyn MapHost,
    door: TileSpot,
) {
    let foot = field_map
        .tiles
        .get(LAYER_1)
        .and_then(|tiles| tiles.get(usize::from(door.row)))
        .and_then(|line| line.get(usize::from(door.column)))
        .copied()
        .unwrap_or(0);
    remember_door(state, door);
    for kind in &DOOR_KINDS {
        if kind.closed != foot {
            continue;
        }
        for row in 0..usize::from(kind.rows) {
            let up = i32::from(door.row) - row as i32;
            let column = crate::field::map_inside(field_map, i32::from(door.column), up);
            map_set_tile(field_map, host, LAYER_1, column, kind.open[row][0]);
            if kind.beside != 0 {
                let beside = crate::field::map_inside(
                    field_map,
                    i32::from(door.column) + i32::from(kind.beside),
                    up,
                );
                map_set_tile(field_map, host, LAYER_1, beside, kind.open[row][1]);
            }
        }
        return;
    }
}

/// `FieldReopenDoor`: puts the open door's tiles on the map without sound or
/// drawing. The narrow door's upper tile is the lower-half tile written twice.
pub fn map_reopen_door(field_map: &mut FieldMap, door: TileSpot) {
    let foot = field_map
        .tiles
        .get(LAYER_1)
        .and_then(|tiles| tiles.get(usize::from(door.row)))
        .and_then(|line| line.get(usize::from(door.column)))
        .copied()
        .unwrap_or(0);
    for kind in &DOOR_KINDS {
        if kind.closed != foot {
            continue;
        }
        if kind.closed == 0x1E6 {
            set_tile(field_map, LAYER_1, door, 0x1E7);
            let above = crate::field::map_inside(
                field_map,
                i32::from(door.column),
                i32::from(door.row) - 1,
            );
            set_tile(field_map, LAYER_1, above, 0x1E7);
        } else {
            for row in 0..usize::from(kind.rows) {
                let up = i32::from(door.row) - row as i32;
                let column =
                    crate::field::map_inside(field_map, i32::from(door.column), up);
                set_tile(field_map, LAYER_1, column, kind.open[row][0]);
                if kind.beside != 0 {
                    let beside = crate::field::map_inside(
                        field_map,
                        i32::from(door.column) + i32::from(kind.beside),
                        up,
                    );
                    set_tile(field_map, LAYER_1, beside, kind.open[row][1]);
                }
            }
        }
        return;
    }
}

/// `MapOpenChest`: draws the chest or the pot on a tile open, if the map has
/// the picture of one there.
pub fn map_open_chest(
    field_map: &mut FieldMap,
    host: &mut dyn MapHost,
    chest: TileSpot,
) {
    const CHEST_CLOSED: u16 = 0x1FE;
    const POT_CLOSED: u16 = 0x1E0;
    let tile = field_map
        .tiles
        .get(LAYER_1)
        .and_then(|tiles| tiles.get(usize::from(chest.row)))
        .and_then(|line| line.get(usize::from(chest.column)))
        .copied()
        .unwrap_or(0);
    if tile == CHEST_CLOSED || tile == POT_CLOSED {
        map_set_tile(field_map, host, LAYER_1, chest, tile.wrapping_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldState, MapCopy, MapHost, MapLayer, TileSpot};

    struct Host {
        drawn: Vec<(usize, i32, i32)>,
    }
    impl MapHost for Host {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {}
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, layer: usize, column: i32, row: i32, columns: i32, rows: i32) {
            if columns == 1 && rows == 1 {
                self.drawn.push((layer, column, row));
            }
        }
        fn map_tiles_wait(&mut self, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {}
    }

    #[test]
    fn doors_and_chests_change_tiles_and_remember_doors() {
        let mut state = FieldState::default();
        let mut map = FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let mut host = Host { drawn: Vec::new() };
        map.tiles[0][5][5] = 0x1EC;
        map_open_door(&mut state, &mut map, &mut host, TileSpot { column: 5, row: 5 });
        assert_eq!(map.tiles[0][5][5], 0x1ED);
        assert_eq!(map.tiles[0][5][6], 0x1EF);
        assert_eq!(map.tiles[0][4][5], 0x1E9);
        assert_eq!(map.tiles[0][4][6], 0x1EB);
        assert_eq!(state.field_doors.opened_count, 1);
        assert_eq!(host.drawn.len(), 4);
        map_open_door(&mut state, &mut map, &mut host, TileSpot { column: 5, row: 5 });
        assert_eq!(state.field_doors.opened_count, 1);
        map.tiles[0][4][0] = 0x1FC;
        map_open_door(&mut state, &mut map, &mut host, TileSpot { column: 0, row: 4 });
        assert_eq!(map.tiles[0][4][0], 0x1FD);
        assert_eq!(map.tiles[0][4][63], 0x1FB);
        assert_eq!(map.tiles[0][2][63], 0x1F3);
        assert_eq!(state.field_doors.opened_count, 2);
        map.tiles[0][7][7] = 0x1FE;
        map_open_chest(&mut map, &mut host, TileSpot { column: 7, row: 7 });
        assert_eq!(map.tiles[0][7][7], 0x1FF);
        map.tiles[0][8][8] = 0x1E0;
        map_open_chest(&mut map, &mut host, TileSpot { column: 8, row: 8 });
        assert_eq!(map.tiles[0][8][8], 0x1E1);
        map.tiles[0][9][9] = 0x123;
        map_open_chest(&mut map, &mut host, TileSpot { column: 9, row: 9 });
        assert_eq!(map.tiles[0][9][9], 0x123);
        for col in 0..64 {
            map_open_chest(&mut map, &mut host, TileSpot { column: col, row: 10 });
        }
        assert!(state.field_doors.opened_count <= 16);
    }
}

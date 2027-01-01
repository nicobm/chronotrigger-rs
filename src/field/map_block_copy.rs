//! `map_block_copy.c`: copying a block of the map over another place of it.

use crate::field::{
    FieldMap, MapCopy, MapHost, TileSpot, COPY_HEIGHTS, COPY_LAYER_1,
    COPY_LAYER_1_SET, COPY_LAYER_2_SET, COPY_PROPERTIES, COPY_SHAPES, FIELD_LAYERS, MAP_SIDE,
};

const SHOW_1: u8 = 1;

fn low_bits(to: u16, from: u16) -> u16 {
    (to & 0x100) | (from & 0xFF)
}

fn set_bit(to: u16, from: u16) -> u16 {
    (to & 0xFF) | (from & 0x100)
}

fn copy_tiles(field_map: &mut FieldMap, to: TileSpot, from: TileSpot, parts: u8) {
    const SET_PARTS: [u8; FIELD_LAYERS] = [
        COPY_LAYER_1_SET | COPY_SHAPES,
        COPY_LAYER_2_SET | COPY_SHAPES,
        0,
    ];
    let to_row = usize::from(to.row);
    let to_column = usize::from(to.column);
    let from_row = usize::from(from.row);
    let from_column = usize::from(from.column);
    for layer in 0..FIELD_LAYERS {
        let source = field_map.tiles[layer][from_row][from_column];
        let target = &mut field_map.tiles[layer][to_row][to_column];
        if parts & (COPY_LAYER_1 << layer) != 0 {
            *target = low_bits(*target, source);
        }
        if parts & SET_PARTS[layer] != 0 {
            *target = set_bit(*target, source);
        }
    }
}

fn copy_ground(field_map: &mut FieldMap, to: TileSpot, from: TileSpot, parts: u8) {
    let source = field_map.ground[usize::from(from.row)][usize::from(from.column)];
    let target = &mut field_map.ground[usize::from(to.row)][usize::from(to.column)];
    if parts & COPY_SHAPES != 0 {
        target.shape = source.shape;
    }
    if parts & COPY_PROPERTIES != 0 {
        target.push_way = source.push_way;
        target.push_step = source.push_step;
        target.door = source.door;
        target.upper_in_front = source.upper_in_front;
        target.square_closed = source.square_closed;
    }
    if parts & COPY_HEIGHTS != 0 {
        target.levels = source.levels;
        target.lower_in_front = source.lower_in_front;
        target.closed_to_objects = source.closed_to_objects;
    }
}

/// `MapCopyBlock`, `MapCopyBlockPlane`: copies a block of the map's tiles and
/// ground to another place on the same map.
pub fn map_copy_block(field_map: &mut FieldMap, copy: &MapCopy) {
    let columns = i32::from(copy.last_column) - i32::from(copy.first_column) + 1;
    let rows = i32::from(copy.last_row) - i32::from(copy.first_row) + 1;
    for row in 0..rows {
        let from_row = i32::from(copy.first_row) + row;
        let to_row = i32::from(copy.to_row) + row;
        if from_row >= MAP_SIDE as i32 || to_row >= MAP_SIDE as i32 {
            continue;
        }
        for column in 0..columns {
            let from_column = i32::from(copy.first_column) + column;
            let to_column = i32::from(copy.to_column) + column;
            if from_column < 0
                || to_column < 0
                || from_column >= MAP_SIDE as i32
                || to_column >= MAP_SIDE as i32
            {
                continue;
            }
            let from = TileSpot {
                column: from_column as u8,
                row: from_row as u8,
            };
            let to = TileSpot {
                column: to_column as u8,
                row: to_row as u8,
            };
            copy_tiles(field_map, to, from, copy.parts);
            copy_ground(field_map, to, from, copy.parts);
        }
    }
}

fn columns_of(copy: &MapCopy) -> i32 {
    i32::from(copy.last_column) - i32::from(copy.first_column) + 1
}

fn rows_of(copy: &MapCopy) -> i32 {
    i32::from(copy.last_row) - i32::from(copy.first_row) + 1
}

/// `MapDrawCopy`: draws the place that a block was copied to.
pub fn map_draw_copy(
    copy: &MapCopy,
    layers: u8,
    field_map: &FieldMap,
    _field_screen: &crate::field::FieldScreen,
    host: &mut dyn MapHost,
) {
    for layer in 0..FIELD_LAYERS {
        if layers & (SHOW_1 << layer) != 0 {
            host.map_draw_tiles(
                field_map,
                layer,
                i32::from(copy.to_column),
                i32::from(copy.to_row),
                columns_of(copy),
                rows_of(copy),
            );
        }
    }
    if layers & SHOW_1 != 0 {
        host.map_sides_follow(field_map, copy);
    }
}

/// `MapDrawCopyUnseen`: the same, but only as far as the place is not on the
/// game's own screen.
pub fn map_draw_copy_unseen(
    copy: &MapCopy,
    layers: u8,
    field_map: &FieldMap,
    field_screen: &crate::field::FieldScreen,
    host: &mut dyn MapHost,
) {
    for layer in 0..FIELD_LAYERS {
        if layers & (SHOW_1 << layer) != 0 {
            host.map_tiles_wait(
                layer,
                i32::from(copy.to_column),
                i32::from(copy.to_row),
                columns_of(copy),
                rows_of(copy),
            );
        }
    }
    host.map_draw_waiting(field_map, field_screen);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, MapCopy, MapGround, MapHost};

    struct Host {
        tiles: Vec<(usize, i32, i32)>,
        wait: usize,
        follow: usize,
    }
    impl MapHost for Host {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {
            self.wait += 1;
        }
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, layer: usize, c: i32, r: i32, _cs: i32, _rs: i32) {
            self.tiles.push((layer, c, r));
        }
        fn map_tiles_wait(&mut self, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {
            self.follow += 1;
        }
    }

    #[test]
    fn block_copy_copies_tiles_and_ground_and_draws_requests() {
        let mut map = FieldMap::default();
        map.tiles[0][1][2] = 0x1AB;
        map.tiles[1][1][2] = 0x022;
        map.ground[1][2] = MapGround {
            shape: 5,
            push_way: 2,
            levels: [
                crate::data::tables::field::GroundLevel {
                    height: 3,
                    apart: true,
                },
                crate::data::tables::field::GroundLevel {
                    height: 4,
                    apart: false,
                },
            ],
            ..MapGround::default()
        };
        let copy = MapCopy {
            first_column: 2,
            first_row: 1,
            last_column: 2,
            last_row: 1,
            to_column: 4,
            to_row: 3,
            parts: COPY_LAYER_1 | COPY_LAYER_2_SET | COPY_SHAPES | COPY_HEIGHTS,
        };
        map_copy_block(&mut map, &copy);
        assert_eq!(map.tiles[0][3][4], 0x1AB);
        assert_eq!(map.tiles[1][3][4], 0);
        assert_eq!(map.ground[3][4].shape, 5);
        assert_eq!(map.ground[3][4].levels[0].height, 3);
        let mut host = Host {
            tiles: Vec::new(),
            wait: 0,
            follow: 0,
        };
        map_draw_copy(&copy, 3, &map, &crate::field::FieldScreen::default(), &mut host);
        assert_eq!(host.tiles, vec![(0, 4, 3), (1, 4, 3)]);
        assert_eq!(host.follow, 1);
        map_draw_copy_unseen(&copy, 1, &map, &crate::field::FieldScreen::default(), &mut host);
        assert_eq!(host.wait, 1);
    }
}

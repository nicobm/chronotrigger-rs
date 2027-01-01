//! `map_layers_load.c`: a place's layout: its layers' tiles, the ground, its
//! settings, and the exits and chests entered on it.

use crate::data::tables::field::{
    FieldPlacesTables, MapGround, PlaceChest, PlaceExit, PlaceLayout, PlaceRecord, PLACES,
};
use crate::field::map_layer_setup::map_set_sizes;
use crate::field::{
    field_mixing_of, map_inside, FieldMap, FieldScreen, LAYER_1, LAYER_2, LAYER_3, MAP_SIDE,
    NO_CHEST, NO_EXIT,
};
use crate::system::game::{Game, story_byte};
use crate::video::picture::{SHOW_1, SHOW_2, SHOW_SPRITES};

const CHEST_CLOSED: u16 = 0x1FE;
const POT_CLOSED: u16 = 0x1E0;

fn take_settings(field_map: &mut FieldMap, field_screen: &mut FieldScreen, layout: &PlaceLayout) {
    for layer in 0..3 {
        let of = &mut field_map.layers[layer];
        of.columns = layout.sizes[layer][0];
        of.rows = layout.sizes[layer][1];
        of.there = layer != LAYER_3 || layout.has_layer_3;
    }
    field_map.layers[LAYER_2].on_its_own = layout.own_2;
    field_map.layers[LAYER_3].on_its_own = layout.own_3;
    field_map.layers[LAYER_2].half_speed = layout.half_speed_2;
    field_map.layers[LAYER_2].goes_round =
        layout.own_2 || layout.drift_2_x != 0 || layout.drift_2_y != 0;
    field_map.layers[LAYER_3].goes_round =
        layout.own_3 || layout.drift_3_x != 0 || layout.drift_3_y != 0;
    if layout.drift_2_x != 0 {
        field_map.layers[LAYER_2].drift_x = layout.drift_2_x;
    }
    if layout.drift_2_y != 0 {
        field_map.layers[LAYER_2].drift_y = layout.drift_2_y;
    }
    if layout.drift_3_x != 0 {
        field_map.layers[LAYER_3].drift_x = layout.drift_3_x;
    }
    if layout.drift_3_y != 0 {
        field_map.layers[LAYER_3].drift_y = layout.drift_3_y;
    }
    let mixing = field_mixing_of(layout.mixing);
    field_map.mixing = mixing;
    field_screen.mixing = mixing;
    field_map.main = layout.main;
    field_map.sub = layout.sub;
    if field_map.layer_3_given_up {
        field_map.main &= SHOW_1 | SHOW_2 | SHOW_SPRITES;
        field_map.sub &= SHOW_1 | SHOW_2 | SHOW_SPRITES;
    }
}

fn take_tiles(
    field_map: &mut FieldMap,
    layout: &PlaceLayout,
    layout_tiles: &[u16],
    layout_ground: &[u16],
    ground_kinds: &[MapGround],
) {
    field_map.tiles = [[[0; MAP_SIDE]; MAP_SIDE]; 3];
    field_map.ground = [[MapGround::default(); MAP_SIDE]; MAP_SIDE];
    for layer in 0..3 {
        let of = &field_map.layers[layer];
        let start = layout.tiles[layer] as usize;
        for row in 0..usize::from(of.rows).min(MAP_SIDE) {
            let columns = usize::from(of.columns).min(MAP_SIDE);
            let source_start = start.saturating_add(row.saturating_mul(usize::from(of.columns)));
            let source_end = source_start.saturating_add(columns);
            if !of.there {
                continue;
            }
            if let (Some(source), Some(dest)) = (
                layout_tiles.get(source_start..source_end),
                field_map.tiles[layer].get_mut(row).and_then(|line| line.get_mut(..columns)),
            ) {
                dest.copy_from_slice(source);
            }
        }
    }
    let rows = usize::from(field_map.layers[LAYER_1].rows).min(MAP_SIDE);
    let columns = usize::from(field_map.layers[LAYER_1].columns).min(MAP_SIDE);
    let ground_start = layout.ground as usize;
    for row in 0..rows {
        for column in 0..columns {
            let at = ground_start.saturating_add(row.saturating_mul(usize::from(field_map.layers[LAYER_1].columns)))
                .saturating_add(column);
            let kind = layout_ground.get(at).copied().unwrap_or(0);
            field_map.ground[row][column] =
                ground_kinds.get(usize::from(kind)).copied().unwrap_or_default();
        }
    }
}

fn take_exits(field_map: &mut FieldMap, exits: &[PlaceExit]) {
    field_map.exits = [[NO_EXIT; MAP_SIDE]; MAP_SIDE];
    for (number, exit) in exits.iter().enumerate() {
        for n in 0..i32::from(exit.length) {
            let tile = if exit.down {
                map_inside(
                    field_map,
                    i32::from(exit.column),
                    i32::from(exit.row) + n,
                )
            } else {
                map_inside(
                    field_map,
                    i32::from(exit.column) + n,
                    i32::from(exit.row),
                )
            };
            if let Some(line) = field_map.exits.get_mut(usize::from(tile.row))
                && let Some(slot) = line.get_mut(usize::from(tile.column))
            {
                *slot = number as u8;
            }
        }
    }
}

/// `MapLayersLoad`: loads the place's map: its settings, the tiles of its
/// layers, the ground, and the exits.
pub fn map_layers_load(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    game: &Game,
    place: &PlaceRecord,
    places: &FieldPlacesTables<'_>,
) {
    let Some(layout) = places.place_layouts.get(usize::from(place.layout)) else {
        return;
    };
    take_settings(field_map, field_screen, layout);
    map_set_sizes(field_map, place);
    take_tiles(
        field_map,
        layout,
        &places.layout_tiles,
        &places.layout_ground,
        &places.ground_kinds,
    );
    let exits = places
        .exits_of(usize::from(game.arrival.place) % PLACES)
        .unwrap_or_default();
    take_exits(field_map, &exits);
}

/// `MapChestTaken`: tells whether a chest is empty already, by its number among
/// all of the game.
#[must_use]
pub fn map_chest_taken(game: &Game, number: u16) -> bool {
    let at = story_byte::CHESTS + usize::from(number / 8);
    game.story
        .get(at)
        .is_some_and(|&byte| (byte >> (number % 8) & 1) != 0)
}

/// `MapTakeChest`: marks a chest as emptied.
pub fn map_take_chest(game: &mut Game, number: u16) {
    let at = story_byte::CHESTS + usize::from(number / 8);
    if let Some(byte) = game.story.get_mut(at) {
        *byte |= 1 << (number % 8);
    }
}

/// `MapTreasuresPlane`: enters the place's chests on the map, and puts the
/// picture of an open one where it has been emptied.
pub fn map_treasures_plane(
    field_map: &mut FieldMap,
    game: &Game,
    chests: &[PlaceChest],
) {
    field_map.chests = [[NO_CHEST; MAP_SIDE]; MAP_SIDE];
    for (number, chest) in chests.iter().enumerate() {
        let tile = map_inside(field_map, i32::from(chest.column), i32::from(chest.row));
        if let Some(line) = field_map.chests.get_mut(usize::from(tile.row))
            && let Some(slot) = line.get_mut(usize::from(tile.column))
        {
            *slot = number as u8;
        }
        let Some(picture) = field_map
            .tiles
            .get_mut(LAYER_1)
            .and_then(|tiles| tiles.get_mut(usize::from(tile.row)))
            .and_then(|line| line.get_mut(usize::from(tile.column)))
        else {
            continue;
        };
        if map_chest_taken(game, chest.number) && (*picture == CHEST_CLOSED || *picture == POT_CLOSED)
        {
            *picture = picture.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, GroundLevel, GroundShape, MapGround, PlaceLayout, PlaceRecord,
    };
    use crate::field::{FieldMap, FieldScreen, NO_CHEST, NO_EXIT};
    use crate::system::game::{Game, story_byte};

    fn exit_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[1, 0, 2, 1]);
        bytes.extend_from_slice(&7u16.to_le_bytes());
        bytes.extend_from_slice(&[3, 4, 5, 0]);
        bytes
    }

    fn chest_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[1, 1, 0, 0]);
        bytes.extend_from_slice(&9u16.to_le_bytes());
        bytes.extend_from_slice(&9u16.to_le_bytes());
        bytes
    }

    #[test]
    fn layout_settings_tiles_ground_exits_and_chests_load() {
        let exit_data = exit_bytes();
        let chest_data = chest_bytes();
        let ground = MapGround {
            shape: GroundShape::First as u8,
            levels: [
                GroundLevel {
                    height: 1,
                    apart: false,
                },
                GroundLevel {
                    height: 1,
                    apart: false,
                },
            ],
            ..MapGround::default()
        };
        let ground_other = MapGround {
            shape: GroundShape::Second as u8,
            ..ground
        };
        let layout = PlaceLayout {
            tiles: [0, 4, 8],
            ground: 0,
            sizes: [[2, 2], [2, 2], [2, 2]],
            has_layer_3: false,
            own_2: true,
            own_3: false,
            half_speed_2: true,
            drift_2_x: 2,
            drift_2_y: 0,
            drift_3_x: 3,
            drift_3_y: 4,
            main: 3,
            sub: 2,
            mixing: 0x40,
        };
        let places = FieldPlacesTables {
            place_records: vec![],
            place_layouts: vec![layout],
            layout_tiles: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
            layout_ground: vec![0, 1, 1, 0],
            ground_kinds: vec![ground, ground_other],
            place_tile_sets: BlockSet::from_parts(vec![0, 0], &[]),
            place_over_sets: BlockSet::from_parts(vec![0, 0], &[]),
            ground_sheet_sets: vec![],
            ground_sheets: BlockSet::from_parts(vec![0, 0], &[]),
            over_sheets: BlockSet::from_parts(vec![0, 0], &[]),
            place_colours: vec![],
            place_exits: BlockSet::from_parts(vec![0, 10], &exit_data),
            place_chests: BlockSet::from_parts(vec![0, 8], &chest_data),
        };
        let place = PlaceRecord {
            layout: 0,
            no_limits: true,
            ..PlaceRecord::default()
        };
        let mut map = FieldMap {
            layer_3_given_up: true,
            ..FieldMap::default()
        };
        let mut screen = FieldScreen::default();
        let game = Game {
            arrival: crate::system::game::Arrival {
                place: 0,
                ..crate::system::game::Arrival::default()
            },
            ..Game::default()
        };
        map_layers_load(&mut map, &mut screen, &game, &place, &places);
        assert_eq!(map.layers[0].columns, 2);
        assert!(!map.layers[2].there);
        assert!(map.layers[1].on_its_own);
        assert!(map.layers[1].half_speed);
        assert!(map.layers[1].goes_round);
        assert_eq!(map.layers[1].drift_x, 2);
        assert_eq!(map.layers[2].drift_x, 3);
        assert_eq!(map.layers[2].drift_y, 4);
        assert_eq!(map.layers[0].column_mask, 63);
        assert!(screen.mixing.half);
        assert_eq!(map.main, 3);
        assert_eq!(map.tiles[0][0][0], 1);
        assert_eq!(map.tiles[0][1][1], 4);
        assert_eq!(map.tiles[1][0][0], 5);
        assert_eq!(map.tiles[1][1][1], 8);
        assert_eq!(map.tiles[2][0][0], 0);
        assert_eq!(map.ground[0][0].shape, GroundShape::First as u8);
        assert_eq!(map.ground[0][1].shape, GroundShape::Second as u8);
        assert_eq!(map.ground[1][0].shape, GroundShape::Second as u8);
        assert_eq!(map.ground[1][1].shape, GroundShape::First as u8);
        assert_eq!(map.exits[0][1], 0);
        assert_eq!(map.exits[1][1], 0);
        assert_eq!(map.exits[0][0], NO_EXIT);
        let mut game = Game::default();
        assert!(!map_chest_taken(&game, 9));
        map_take_chest(&mut game, 9);
        assert!(map_chest_taken(&game, 9));
        assert_eq!(game.story[story_byte::CHESTS + 1] & 2, 2);
        map.tiles[0][1][1] = CHEST_CLOSED;
        let chests = places.chests_of(0).unwrap_or_default();
        map_treasures_plane(&mut map, &game, &chests);
        assert_eq!(map.chests[1][1], 0);
        assert_eq!(map.tiles[0][1][1], CHEST_CLOSED + 1);
        map.chests[0][0] = 3;
        assert_ne!(map.chests[0][0], NO_CHEST);
    }
}

//! `tile_animation.c`: the moving tiles of a place.

use crate::data::cursor::parse_records;
use crate::data::tables::field::{
    FieldMovingTables, PlaceRecord, MOVING_TILES, MOVING_TILE_GROUP,
    MOVING_TILE_STEPS, NO_MOVING_TILE,
};
use crate::video::lines::Tile;
use crate::video::picture::{TileSetId, VideoResources};

const SETS: u8 = 64;

/// `MovingTileState`: the clock and speeds of one moving tile slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovingTileState {
    pub clock: u16,
    pub speeds: [u16; MOVING_TILE_STEPS],
}

impl Default for MovingTileState {
    fn default() -> Self {
        Self {
            clock: 0,
            speeds: [0; MOVING_TILE_STEPS],
        }
    }
}

/// The moving tile clocks and which half is to run next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileAnimationState {
    pub moving_tiles: [MovingTileState; MOVING_TILES],
    pub latter_half: bool,
}

impl Default for TileAnimationState {
    fn default() -> Self {
        Self {
            moving_tiles: [MovingTileState::default(); MOVING_TILES],
            latter_half: false,
        }
    }
}

fn tile_set(place: &PlaceRecord) -> usize {
    usize::from(place.tile_set % SETS)
}

/// `FieldLoadTileAnimations`: gets the moving tiles of the place ready.
pub fn field_load_tile_animations(
    state: &mut TileAnimationState,
    place: &PlaceRecord,
    tables: &FieldMovingTables<'_>,
) {
    let Some(own) = tables.place_moving_tiles.get(tile_set(place)) else {
        return;
    };
    for (slot, moving) in state.moving_tiles.iter_mut().enumerate() {
        moving.clock = 0;
        if let Some(own) = own.get(slot) {
            moving.speeds = own.speeds;
        }
    }
}

fn tiles_of(block: &[u8], first: usize, count: usize) -> Option<Vec<Tile>> {
    let start = first.checked_mul(Tile::SIZE)?;
    let end = start.checked_add(count.checked_mul(Tile::SIZE)?)?;
    parse_records::<Tile>(block.get(start..end)?).ok()
}

/// `FieldMoveTiles`: shows the present pictures of half of the moving tiles,
/// the other half at the next call, and lets their clocks go on.
pub fn field_move_tiles(
    state: &mut TileAnimationState,
    resources: &mut VideoResources,
    field_ground_tiles: TileSetId,
    place: &PlaceRecord,
    tables: &FieldMovingTables<'_>,
) {
    const HALF: usize = MOVING_TILES / 2;
    const STEP_SHIFT: u32 = 9;
    let set = tile_set(place);
    let Some(own) = tables.place_moving_tiles.get(set) else {
        return;
    };
    let Some(sheet) = tables.moving_tile_sheets.get(set) else {
        return;
    };
    state.latter_half = !state.latter_half;
    let first = if state.latter_half { HALF } else { 0 };
    let end = (first + HALF).min(MOVING_TILES);
    let moving_tiles = state.moving_tiles;
    for slot in first..end {
        let Some(own) = own.get(slot) else {
            continue;
        };
        if own.tile == NO_MOVING_TILE {
            continue;
        }
        let Some(moving) = state.moving_tiles.get_mut(slot) else {
            continue;
        };
        let step = (u32::from(moving.clock) >> STEP_SHIFT) as usize & (MOVING_TILE_STEPS - 1);
        let Some(&picture) = own.pictures.get(step) else {
            continue;
        };
        let Some(shown) = tiles_of(sheet, usize::from(picture), MOVING_TILE_GROUP) else {
            continue;
        };
        let current: Vec<Tile> = (0..MOVING_TILE_GROUP)
            .filter_map(|n| resources.tile(field_ground_tiles, u32::from(own.tile) + n as u32))
            .collect();
        moving.clock = moving.clock.wrapping_add(moving.speeds.get(step).copied().unwrap_or(0));
        if current != shown {
            resources.tiles_write(field_ground_tiles, u32::from(own.tile), &shown);
        }
    }
    let _ = moving_tiles;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::MovingTile;
    use crate::video::lines::Tile;

    fn sheet_bytes(fill: u8) -> Vec<u8> {
        let mut bytes = vec![0u8; Tile::SIZE * 8];
        for tile in 0..8 {
            for (n, byte) in bytes[tile * Tile::SIZE..(tile + 1) * Tile::SIZE].iter_mut().enumerate() {
                *byte = fill.wrapping_add(tile as u8).wrapping_add((n == 0) as u8);
            }
        }
        bytes
    }

    #[test]
    fn moving_tiles_load_step_and_write_the_ground_set() {
        let mut resources = VideoResources::new();
        let ground = resources.add_tile_set(16, 32);
        let sheet = sheet_bytes(1);
        let blocks = BlockSet::from_parts(vec![0, sheet.len() as u32], &sheet);
        let mut own = [MovingTile::default(); MOVING_TILES];
        own[0].tile = 4;
        own[0].speeds = [1, 2, 3, 4, 5, 6, 7, 8];
        own[0].pictures = [0, 4, 0, 0, 0, 0, 0, 0];
        let table = [own; 64];
        let tables = FieldMovingTables {
            moving_tile_sheets: blocks,
            place_moving_tiles: table.to_vec(),
            place_moving_colours: Vec::new(),
            moving_colour_pictures: Vec::new(),
            moving_colour_lists: Vec::new(),
        };
        let place = PlaceRecord {
            tile_set: 0,
            ..PlaceRecord::default()
        };
        let mut state = TileAnimationState::default();
        field_load_tile_animations(&mut state, &place, &tables);
        assert_eq!(state.moving_tiles[0].speeds[0], 1);
        state.moving_tiles[0].clock = 512;
        field_move_tiles(&mut state, &mut resources, ground, &place, &tables);
        assert!(state.latter_half);
        assert_eq!(state.moving_tiles[0].clock, 512);
        field_move_tiles(&mut state, &mut resources, ground, &place, &tables);
        assert!(!state.latter_half);
        assert_eq!(state.moving_tiles[0].clock, 514);
        assert!(resources.tile(ground, 4).is_some());
    }
}

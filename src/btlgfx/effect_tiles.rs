//! `effect_tiles.c`: brings the tiles of a screen effect and of an action's
//! sprites to where they are shown from.

use crate::btlgfx::art::{
    BattleArt, EFFECT_LAYER_TILES, EFFECT_LAYER_TILES_COUNT, EFFECT_TILES, OWN_EFFECT_TILES,
};
use crate::data::tables::battle_gfx::{EFFECT_SET_TILES, EffectRecord};
use crate::video::picture::{Tile, VideoResources};

/// `BattleGfxLoadEffectTiles`: loads the 256 tiles of a screen effect from
/// eight sets behind the record's first, clearing the two empty cells.
pub fn battle_gfx_load_effect_tiles(
    resources: &mut VideoResources,
    art: BattleArt,
    records: &[EffectRecord],
    screen_tiles: &[[Tile; EFFECT_SET_TILES]],
    number: usize,
) {
    const SETS: usize = 8;
    const EMPTY: u32 = 0xEE;
    const EMPTY_TILES: u32 = 2;
    const ROW: u32 = 16;
    let Some(&record) = records.get(number) else {
        return;
    };
    let first = usize::from(record.first_set);
    for n in 0..SETS {
        let sets = screen_tiles.len();
        if sets == 0 {
            break;
        }
        let index = (first + n) % sets;
        let target = EFFECT_LAYER_TILES + n as u32 * EFFECT_SET_TILES as u32;
        if target + EFFECT_SET_TILES as u32 <= EFFECT_LAYER_TILES_COUNT
            && let Some(tiles) = screen_tiles.get(index)
        {
            resources.tiles_write(art.effect_layer_tiles, target, &tiles[..]);
        }
    }
    resources.tiles_clear(art.effect_layer_tiles, EFFECT_LAYER_TILES + EMPTY, EMPTY_TILES);
    resources.tiles_clear(
        art.effect_layer_tiles,
        EFFECT_LAYER_TILES + EMPTY + ROW,
        EMPTY_TILES,
    );
}

fn load_sprite_sets(
    resources: &mut VideoResources,
    art: BattleArt,
    sprite_tiles: &[[Tile; EFFECT_SET_TILES]],
    set: u8,
    place: usize,
    end: usize,
) {
    for offset in 0..end.saturating_sub(place) {
        let target = EFFECT_TILES
            + OWN_EFFECT_TILES
            + (place + offset) as u32 * EFFECT_SET_TILES as u32;
        let current = set.wrapping_add(offset as u8);
        if let Some(tiles) = sprite_tiles.get(usize::from(current)) {
            resources.tiles_write(art.sprite_tiles, target, &tiles[..]);
        }
    }
}

/// `BattleGfxLoadFourSpriteSets`: loads four sets into the first four places.
pub fn battle_gfx_load_four_sprite_sets(
    resources: &mut VideoResources,
    art: BattleArt,
    sprite_tiles: &[[Tile; EFFECT_SET_TILES]],
    set: u8,
) {
    load_sprite_sets(resources, art, sprite_tiles, set, 0, 4);
}

/// `BattleGfxLoadTwoSpriteSets`: loads two sets into the last two places.
pub fn battle_gfx_load_two_sprite_sets(
    resources: &mut VideoResources,
    art: BattleArt,
    sprite_tiles: &[[Tile; EFFECT_SET_TILES]],
    set: u8,
) {
    load_sprite_sets(resources, art, sprite_tiles, set, 4, 6);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(tag: u8) -> [Tile; EFFECT_SET_TILES] {
        let mut tiles = [Tile::default(); EFFECT_SET_TILES];
        for (index, tile) in tiles.iter_mut().enumerate() {
            tile.dots[0][0] = tag.wrapping_add(index as u8);
        }
        tiles
    }

    #[test]
    fn effect_tiles_cycle_sets_and_clear_empty_cells() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let records = vec![EffectRecord {
            first_set: 1,
            ..EffectRecord::default()
        }];
        let sets = [set(10), set(20), set(30)];
        battle_gfx_load_effect_tiles(&mut resources, art, &records, &sets, 0);
        let tiles = resources
            .tile_set(art.effect_layer_tiles)
            .expect("effect tiles");
        assert_eq!(tiles.tiles[0].dots[0][0], 20);
        assert_eq!(tiles.tiles[32].dots[0][0], 30);
        assert_eq!(tiles.tiles[64].dots[0][0], 10);
        assert_eq!(tiles.tiles[0xEE].dots[0][0], 0);
        assert_eq!(tiles.tiles[0xEE + 16].dots[0][0], 0);
    }

    #[test]
    fn sprite_sets_load_at_their_places() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let sets = [set(1), set(2), set(3), set(4), set(5), set(6)];
        battle_gfx_load_four_sprite_sets(&mut resources, art, &sets, 0);
        battle_gfx_load_two_sprite_sets(&mut resources, art, &sets, 4);
        let tiles = resources.tile_set(art.sprite_tiles).expect("sprite tiles");
        let first = (EFFECT_TILES + OWN_EFFECT_TILES) as usize;
        assert_eq!(tiles.tiles[first].dots[0][0], 1);
        assert_eq!(tiles.tiles[first + 4 * EFFECT_SET_TILES].dots[0][0], 5);
        assert_eq!(tiles.tiles[first + 5 * EFFECT_SET_TILES].dots[0][0], 6);
    }
}

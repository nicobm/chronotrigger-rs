//! `btlgfx_art.h`: the battle's sprite tiles, effect layer art and palette
//! numbering.

use crate::video::picture::{TileMapId, TileSetId, VideoResources};

pub const COMMON_TILES: u32 = 0;
pub const EFFECT_TILES: u32 = 0x200;
pub const OWN_EFFECT_TILES: u32 = 0xC0;
pub const FIGURE_TILES: u32 = 0x400;
pub const FIGURE_ROOM: u32 = 0x80;
pub const FIGURE_ROOMS: u32 = 2;
pub const BATTLE_SPRITE_TILES: u32 = FIGURE_TILES + 11 * FIGURE_ROOMS * FIGURE_ROOM;

pub const EFFECT_LAYER_TILES: u32 = 0;
pub const EFFECT_LAYER_LETTERS: u32 = 0x100;
pub const EFFECT_LAYER_TILES_COUNT: u32 = 512;
pub const EFFECT_MAP_CELLS: u16 = 256;
pub const EFFECT_PICTURE_ROWS: u32 = 64;
pub const EFFECT_WINDOW_ROWS: u32 = 64;
pub const EFFECT_ROUND_ROWS: u32 = 128;
pub const EFFECT_MAP_ROWS: u16 = 192;

pub const PALETTE_ACTION: u8 = 0;
pub const PALETTE_ENEMIES: u8 = 1;
pub const PALETTE_ROUND: u8 = 4;
pub const PALETTE_MEMBERS: u8 = 5;
pub const PALETTE_HANDS: u8 = 8;
pub const PALETTE_LOSS: u8 = 9;
pub const PALETTE_GAIN: u8 = 10;
pub const PALETTE_MARKS: u8 = 11;
pub const PALETTE_MARKS_2: u8 = 12;
pub const PALETTE_OWN: u8 = 13;
pub const BATTLE_PALETTES: u8 = PALETTE_OWN + 8;
pub const BATTLE_MORE_COLOURS: usize = (BATTLE_PALETTES - 8) as usize * 16;

/// `figure_tile`: the first tile of a large sprite of a figure's room.
#[must_use]
pub const fn figure_tile(figure: u32, room: u32, n: u32) -> u16 {
    (FIGURE_TILES + (figure * FIGURE_ROOMS + room) * FIGURE_ROOM + n / 8 * 32 + n % 8 * 2) as u16
}

/// The battle's own tile sets and effect map (the reference's globals of
/// `btlgfx_art.h`/`btlgfx_figures_state.c`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleArt {
    pub sprite_tiles: TileSetId,
    pub effect_layer_tiles: TileSetId,
    pub effect_layer_map: TileMapId,
}

impl BattleArt {
    #[must_use]
    pub fn new(resources: &mut VideoResources) -> Self {
        Self {
            sprite_tiles: resources.add_tile_set(16, BATTLE_SPRITE_TILES),
            effect_layer_tiles: resources.add_tile_set(4, EFFECT_LAYER_TILES_COUNT),
            effect_layer_map: resources.add_tile_map(EFFECT_MAP_CELLS, EFFECT_MAP_ROWS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battle_art_allocates_its_own_resources() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        assert_eq!(
            resources.tile_set(art.sprite_tiles).map(|set| set.count),
            Some(BATTLE_SPRITE_TILES)
        );
        assert_eq!(
            resources.tile_set(art.effect_layer_tiles).map(|set| set.count),
            Some(EFFECT_LAYER_TILES_COUNT)
        );
        assert_eq!(
            resources
                .tile_map(art.effect_layer_map)
                .map(|map| (map.width, map.height)),
            Some((EFFECT_MAP_CELLS, EFFECT_MAP_ROWS))
        );
        assert_eq!(figure_tile(0, 0, 0), FIGURE_TILES as u16);
        assert_eq!(figure_tile(0, 0, 8), (FIGURE_TILES + 32) as u16);
        assert_eq!(figure_tile(1, 1, 1), (FIGURE_TILES + 3 * FIGURE_ROOM + 2) as u16);
    }
}

//! `fighter_records.c`: services on the records of fighters and items. The
//! four digits of a number are ported; handing won items back and removing
//! fallen enemies wait for the battle rules/dissolve modules.

/// `BattleGfxNumberTiles`: gives the four digits of a number as tiles of the
/// sprites, thousands first, the noughts in front too.
pub fn battle_gfx_number_tiles(mut number: u32, tiles: &mut [u16; 4]) {
    const TEN: u32 = 10;
    const TILE_NOUGHT: u16 = 0x90;
    for place in (0..4).rev() {
        tiles[place] = TILE_NOUGHT + (number % TEN) as u16;
        number /= TEN;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_tiles_keep_leading_noughts() {
        let mut tiles = [0u16; 4];
        battle_gfx_number_tiles(42, &mut tiles);
        assert_eq!(tiles, [0x90, 0x90, 0x94, 0x92]);
        battle_gfx_number_tiles(12345, &mut tiles);
        assert_eq!(tiles, [0x92, 0x93, 0x94, 0x95]);
    }
}

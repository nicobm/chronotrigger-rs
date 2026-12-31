//! `world_1999.py`: the land around the map of the year 1999. No part itself:
//! `world_map` calls `whole_map`.

use std::collections::HashMap;

use crate::convert::pictures;
use crate::convert::CResult;

pub const WIDE: usize = 96;
pub const HIGH: usize = 64;
pub const BIG: usize = 256;
const FIRST_ROW: usize = 2;
const ROWS: usize = 35;
const WEST: usize = 14;
const EAST: usize = 50;
pub const OLD: usize = 0;
pub const NEW: usize = 7;
pub const OLD_MAP: usize = 0;
pub const NEW_MAP: usize = 2;
const SEA: (u8, u8) = (0, 205);

/// A big tile's 256 dots, each a colour or None.
pub type Look = [Option<u16>; BIG];

const INSTEAD: [(usize, usize, u8, u8); 4] = [
    (13, 6, 70, 19),
    (9, 10, 0, 97),
    (8, 15, 0, 96),
    (13, 36, 0, 8),
];

// 17 columns from EAST on, for each the big tiles of layers 1 and 2; beyond
// them is the deep sea.
const COAST: [&str; ROWS] = [
    "00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00dd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "000700dc00dd00dd00dd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "0007000700070007000700dc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00070007000700070007000700dc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "000300050006000700070007000700cc00cd00cd00dd00dd00dd00cd00cd00cd00cd",
    "004300360037000700070007000700dc00dd00de00070007000700dc00cd00cd00cd",
    "0041004600070007000700070007000700070007000700070007000700dc00cd00cd",
    "00070007000200030004000400040005001700070007000700070007000700dc00cd",
    "00070030006e004300230023003500360037000700022504000500060007000700cc",
    "00be0007007f002100230013002600460007002025213535003600370007000700cc",
    "00ce0007003000310039004300360027000700113512002600460007000700bc00cd",
    "00de000700070041004900530046000700300042003200260027000700bc00cd00cd",
    "000700070007000700070007000700070007007f002100260037000700dc00dd00cd",
    "0004240500070007000700bc00be00070007002000210026003700070007000700cc",
    "0076341500160007000700cc00ce00070007003000310036003700070007000700cc",
    "0686002300260027000700dc00ce00070007000700410046000700070007000700cc",
    "16790022002600270007000700cc00be00070007000700070007000700bc00bd00cd",
    "64990023001500160017000700cc00cd00bd00bd00bd00bd00bd00bd00cd00cd00cd",
    "12a40022003500360037000700dc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "259900350067004600070007000700cc00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "353500450055000700070007000700cc00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00450055000700070007000700bc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "0057000700070007000700bc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "000700070007000700bc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "00070007000700bc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "0007000700bc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "000700bc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "000700cc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
    "000700cc00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd00cd",
];

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn hex_row(row: &str) -> CResult<Vec<u8>> {
    let bytes = row.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err("world_1999: odd coast row".to_owned());
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let high = hex_nibble(pair[0]).ok_or_else(|| "world_1999: bad coast hex".to_owned())?;
        let low = hex_nibble(pair[1]).ok_or_else(|| "world_1999: bad coast hex".to_owned())?;
        out.push(high << 4 | low);
    }
    Ok(out)
}

/// The first seven tile blocks of a world record, each 8192 dots (padded or
/// cut to one sheet).
pub fn tile_stack(record: &[u8], blocks: &[Vec<u8>]) -> CResult<Vec<u8>> {
    let mut tiles: Vec<u8> = Vec::with_capacity(7 * 8192);
    for n in 0..7 {
        let block = *record
            .get(n)
            .ok_or_else(|| "world_1999: short world record".to_owned())?;
        if let Some(data) = blocks.get(usize::from(block)) {
            let mut decoded = pictures::tiles(data, 4)?;
            if decoded.len() > 8192 {
                decoded.truncate(8192);
            }
            decoded.resize(8192, 0);
            tiles.extend_from_slice(&decoded);
        } else {
            tiles.resize(tiles.len() + 8192, 0);
        }
    }
    Ok(tiles)
}

/// The picture of each big tile of a world: for both layers its 256 dots, each
/// a colour or None.
pub fn big_tiles(
    record: &[u8],
    blocks: &[Vec<u8>],
    big: &[u16],
    colours: &[u16],
) -> CResult<Vec<Look>> {
    let tiles = tile_stack(record, blocks)?;
    let mut out = Vec::with_capacity(2 * BIG);
    for number in 0..2 * BIG {
        let mut dots: [Option<u16>; 256] = [None; 256];
        for cell_index in 0..4 {
            let cell = *big
                .get(number * 4 + cell_index)
                .ok_or_else(|| "world_1999: short big-tile cells".to_owned())?;
            let flip = (if cell & 0x4000 != 0 { 7usize } else { 0 })
                | (if cell & 0x8000 != 0 { 56 } else { 0 });
            let start = usize::from(cell & 0x3FF) * 64;
            let palette = usize::from((cell >> 10) & 7) * 16;
            for at in 0..64 {
                let index = start + (at ^ flip);
                let nibble = tiles.get(index).copied().unwrap_or(0);
                if nibble != 0 {
                    let colour_index = palette + usize::from(nibble);
                    let colour = *colours
                        .get(colour_index)
                        .ok_or_else(|| "world_1999: colour index out of range".to_owned())?;
                    dots[cell_index * 64 + at] = Some(colour);
                }
            }
        }
        out.push(dots);
    }
    Ok(out)
}

fn instead(x: usize, y: usize) -> Option<(u8, u8)> {
    INSTEAD
        .iter()
        .find(|(ix, iy, _, _)| *ix == x && *iy == y)
        .map(|(_, _, one, two)| (*one, *two))
}

fn map_number(
    number: &HashMap<(usize, Look), usize>,
    layer: usize,
    look: &Look,
) -> CResult<u8> {
    let value = number
        .get(&(layer, *look))
        .ok_or_else(|| "world_1999: no matching big tile".to_owned())?;
    u8::try_from(*value).map_err(|_| "world_1999: big tile number above 255".to_owned())
}

/// The map of 1999 with its land around it. `looks`: `big_tiles()` of the
/// worlds of 1000 and of 1999.
pub fn whole_map(maps: &[Vec<u8>], looks: &[Vec<Look>]) -> CResult<Vec<u8>> {
    let old = maps
        .get(OLD_MAP)
        .ok_or_else(|| "world_1999: no old map".to_owned())?;
    let new = maps
        .get(NEW_MAP)
        .ok_or_else(|| "world_1999: no new map".to_owned())?;
    let old_looks = looks
        .first()
        .ok_or_else(|| "world_1999: no old looks".to_owned())?;
    let new_looks = looks
        .get(1)
        .ok_or_else(|| "world_1999: no new looks".to_owned())?;
    if old_looks.len() < 2 * BIG || new_looks.len() < 2 * BIG {
        return Err("world_1999: not enough big tiles for a world".to_owned());
    }
    let mut number: HashMap<(usize, Look), usize> = HashMap::new();
    for one in (0..2 * BIG).rev() {
        let layer = one / BIG;
        let look = new_looks[one];
        number.insert((layer, look), one % BIG);
    }
    let mut out = new.clone();
    if out.len() < 2 * WIDE * HIGH {
        return Err("world_1999: new map is too short".to_owned());
    }
    let coast: Vec<Vec<u8>> = COAST
        .iter()
        .map(|row| hex_row(row))
        .collect::<CResult<Vec<_>>>()?;
    for y in FIRST_ROW..FIRST_ROW + ROWS {
        for x in 0..WEST {
            let at = y * WIDE + x;
            let both = if let Some((one, two)) = instead(x, y) {
                (one, two)
            } else {
                let mut both = (0u8, 0u8);
                for layer in 0..2 {
                    let old_cell = *old
                        .get(layer * WIDE * HIGH + at)
                        .ok_or_else(|| "world_1999: old map cell out of range".to_owned())?;
                    let look = old_looks
                        .get(layer * BIG + usize::from(old_cell))
                        .ok_or_else(|| "world_1999: old look out of range".to_owned())?;
                    let value = map_number(&number, layer, look)?;
                    if layer == 0 {
                        both.0 = value;
                    } else {
                        both.1 = value;
                    }
                }
                both
            };
            let base = y * WIDE + x;
            out[base] = both.0;
            out[WIDE * HIGH + base] = both.1;
        }
        let row = coast
            .get(y - FIRST_ROW)
            .ok_or_else(|| "world_1999: missing coast row".to_owned())?;
        for x in EAST..WIDE {
            let at = 2 * (x - EAST);
            let both = if at + 2 <= row.len() {
                (row[at], row[at + 1])
            } else {
                SEA
            };
            let base = y * WIDE + x;
            out[base] = both.0;
            out[WIDE * HIGH + base] = both.1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_map_lays_the_instead_cells_and_the_sea() {
        let size = 2 * WIDE * HIGH;
        let maps = vec![vec![0u8; size], vec![0u8; size], vec![0u8; size]];
        let look_a: Look = [Some(1); 256];
        let look_b: Look = [Some(2); 256];
        let mut old_looks = Vec::new();
        old_looks.extend(std::iter::repeat_n(look_a, BIG));
        old_looks.extend(std::iter::repeat_n(look_b, BIG));
        let mut new_looks = Vec::new();
        new_looks.extend(std::iter::repeat_n(look_a, BIG));
        new_looks.extend(std::iter::repeat_n(look_b, BIG));
        let out = whole_map(&maps, &[old_looks, new_looks]).expect("map");
        assert_eq!(out.len(), size);
        assert_eq!(out[6 * WIDE + 13], 70);
        assert_eq!(out[WIDE * HIGH + 6 * WIDE + 13], 19);
        assert_eq!(out[10 * WIDE + 80], 0);
        assert_eq!(out[WIDE * HIGH + 10 * WIDE + 80], 205);
    }
}

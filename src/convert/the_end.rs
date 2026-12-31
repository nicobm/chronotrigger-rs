//! `the_end.py`: the picture of Crono and Marle by night over the words "THE END".

use crate::convert::bytes::{pack_u16s, read_u16};
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const PLACE: usize = 0x58;
pub const SCRIPT: u32 = 0x5A;
pub const FROM_SCRIPT: u32 = 0x58;
const MAP_CELLS: i32 = 32;
const LEFT: i32 = 1;
const DOWN: i32 = 2;
const CELL: usize = 6;

/// Layer 1 of the place with the picture in the middle, and the map tiles it needs for that.
pub fn centre(pack: &mut Pack) -> CResult<()> {
    let records = pack.data("place_records")?.to_vec();
    let record_at = PLACE * 14;
    let set_number = usize::from(*records.get(record_at + 1).ok_or("the_end: record short")?);
    let layout = usize::from(read_u16(&records, record_at + 4)?);
    let layouts = pack.data("place_layouts")?.to_vec();
    let layout_at = layout * 36;
    let first = crate::convert::bytes::read_u32(&layouts, layout_at)? as usize;
    let tiles = (MAP_CELLS / 2) as usize;
    let tile_data = pack.data("layout_tiles")?.to_vec();
    let mut numbers = Vec::with_capacity(tiles * tiles);
    for n in 0..tiles * tiles {
        numbers.push(read_u16(&tile_data, (first + n) * 2)?);
    }
    let mut sets = pack.blocks_of("place_tile_sets")?;
    let room = sets
        .get(set_number)
        .ok_or("the_end: no tile set")?
        .len();

    let cell = |x: i32, y: i32| -> CResult<&[u8]> {
        let x = (x + LEFT).rem_euclid(MAP_CELLS);
        let y = (y - DOWN).rem_euclid(MAP_CELLS);
        let tile = usize::from(
            *numbers
                .get((y / 2) as usize * tiles + (x / 2) as usize)
                .ok_or("the_end: tile out of bounds")?,
        );
        let at = (tile * 4 + (y % 2) as usize * 2 + (x % 2) as usize) * CELL;
        sets.get(set_number)
            .and_then(|set| set.get(at..at + CELL))
            .ok_or_else(|| "the_end: cell out of bounds".to_owned())
    };

    let mut made_keys: Vec<Vec<u8>> = Vec::new();
    let mut made_index: std::collections::HashMap<Vec<u8>, usize> = std::collections::HashMap::new();
    let empty = sets
        .get(set_number)
        .and_then(|set| set.get(..4 * CELL))
        .ok_or("the_end: set too short")?
        .to_vec();
    made_index.insert(empty.clone(), 0);
    made_keys.push(empty);

    let mut layer = Vec::with_capacity(tiles * tiles);
    for n in 0..tiles * tiles {
        let x = (n % tiles) as i32 * 2;
        let y = (n / tiles) as i32 * 2;
        let mut four = Vec::with_capacity(4 * CELL);
        for part in 0..4 {
            let cx = x + part % 2;
            let cy = y + part / 2;
            let bytes = cell(cx, cy)?.to_vec();
            four.extend_from_slice(&bytes);
        }
        let index = match made_index.get(&four) {
            Some(index) => *index,
            None => {
                let index = made_keys.len();
                made_index.insert(four.clone(), index);
                made_keys.push(four);
                index
            }
        };
        layer.push(u16::try_from(index).map_err(|_| "the_end: too many tiles")?);
    }
    let mut flat = Vec::with_capacity(made_keys.len() * 4 * CELL);
    for key in &made_keys {
        flat.extend_from_slice(key);
    }
    if flat.len() > room {
        return Err("more map tiles than a set has".to_owned());
    }
    flat.resize(room, 0);
    if let Some(slot) = sets.get_mut(set_number) {
        *slot = flat;
    }
    pack.change_blocks("place_tile_sets", &sets)?;
    pack.put("layout_tiles", first, &pack_u16s(&layer))
}

fn changed(data: &[u8], old: &[u8], new: &[u8]) -> CResult<Vec<u8>> {
    let count = data
        .windows(old.len())
        .filter(|window| *window == old)
        .count();
    if count != 1 {
        return Err("the script of THE END is not as it was".to_owned());
    }
    let at = data
        .windows(old.len())
        .position(|window| window == old)
        .ok_or("the script of THE END is not as it was")?;
    let mut out = Vec::with_capacity(data.len() - old.len() + new.len());
    out.extend_from_slice(&data[..at]);
    out.extend_from_slice(new);
    out.extend_from_slice(&data[at + old.len()..]);
    Ok(out)
}

/// An unpacked script, the byte before it included.
pub fn script(number: u32, mut block: Vec<u8>) -> CResult<Vec<u8>> {
    if number == FROM_SCRIPT {
        return changed(&block, &[0xDF, PLACE as u8, 0x02, 8, 8], &[0xDF, PLACE as u8, 0x02, 8, 9]);
    }
    if number == SCRIPT {
        let start = 1 + usize::from(read_u16(&block, 1 + 32)?);
        let tail = block
            .get(start..)
            .ok_or("the_end: script start out of bounds")?;
        let position = tail
            .windows(2)
            .position(|window| window == [0xB2, 0])
            .ok_or("the_end: no end of object")?;
        let end = start + position + 2;
        let slice = block
            .get(start..end)
            .ok_or("the_end: script slice out of bounds")?
            .to_vec();
        let new_slice = changed(&slice, &[0x8B, 0x08, 0x0C], &[0x8D, 0x00, 0x08, 0xF0, 0x0D])?;
        block.extend_from_slice(&new_slice);
        let pointer = block
            .len()
            .checked_sub(1)
            .and_then(|value| value.checked_sub(end - start + 2))
            .ok_or("the_end: script pointer underflow")?;
        let pointer = u16::try_from(pointer).map_err(|_| "the_end: script too long")?;
        let bytes = pointer.to_le_bytes();
        if let Some(slot) = block.get_mut(1 + 32..1 + 34) {
            slot.copy_from_slice(&bytes);
        }
    }
    Ok(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_rewrites_the_leading_place_and_appends_the_words() {
        let mut block = vec![0u8; 42];
        block[0] = 1;
        block[26] = 0xDF;
        block[27] = FROM_SCRIPT as u8;
        block[28] = 0x02;
        block[29] = 8;
        block[30] = 8;
        let changed_block = script(FROM_SCRIPT, block).expect("from script");
        assert_eq!(changed_block[29], 8);
        assert_eq!(changed_block[30], 9);

        let mut block = vec![0u8; 42];
        block[0] = 1;
        block[33] = 35;
        block[36] = 0x8B;
        block[37] = 0x08;
        block[38] = 0x0C;
        block[39] = 0xB2;
        block[40] = 0x00;
        let changed_block = script(SCRIPT, block).expect("script");
        assert_eq!(changed_block.len(), 49);
        assert_eq!(
            &changed_block[42..49],
            &[0x8D, 0x00, 0x08, 0xF0, 0x0D, 0xB2, 0x00]
        );
        let pointer = read_u16(&changed_block, 33).expect("pointer");
        assert_eq!(pointer, 41);
    }
}

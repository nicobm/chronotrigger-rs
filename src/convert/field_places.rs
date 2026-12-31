//! `field_places.py`: the places, their layouts, tile sets, sheets, colours, exits and chests.

use std::collections::{HashMap, HashSet};

use crate::convert::bytes::{push_number, read_u16};
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::{cells, tiles};
use crate::convert::the_end;
use crate::convert::CResult;

pub const PLACES: usize = 512;
pub const NOTHING: u8 = 0xFF;
const TILE_SETS: usize = 64;
const OVER_SETS: usize = 32;
const SHEETS: usize = 224;
const LAYOUTS: usize = 201;
const SHEET_TILES: usize = 128;

fn drift(setting: u8) -> i64 {
    let power = setting & 7;
    let step = if power == 0 {
        0i64
    } else {
        1i64 << (power - 1)
    };
    if setting & 8 != 0 { -step } else { step }
}

fn ground(shape: u8, first: u8, second: u8) -> [u8; 12] {
    let push = [0u8, 8, 16, 32][usize::from((first >> 2) & 3)];
    [
        shape,
        first & 3,
        push,
        (first >> 4) & 1,
        (first >> 6) & 1,
        first >> 7,
        second & 3,
        (second >> 2) & 1,
        (second >> 3) & 3,
        (second >> 5) & 1,
        (second >> 6) & 1,
        second >> 7,
    ]
}

struct Layouts {
    rows: Vec<Vec<i64>>,
    tiles: Vec<i64>,
    ground: Vec<i64>,
    kinds: Vec<[u8; 12]>,
    kind_of: HashMap<[u8; 12], i64>,
}

impl Layouts {
    fn new() -> Self {
        Self {
            rows: Vec::new(),
            tiles: Vec::new(),
            ground: Vec::new(),
            kinds: Vec::new(),
            kind_of: HashMap::new(),
        }
    }

    fn add(&mut self, data: &[u8]) -> CResult<()> {
        if data.len() < 6 {
            return Err("layout too short".to_owned());
        }
        let sizes = data[0];
        let switches = data[1];
        let drift_2 = data[2];
        let drift_3 = data[3];
        let screens = data[4];
        let mixing = data[5];
        let mut size = Vec::with_capacity(6);
        for n in [0u8, 2, 4, 6] {
            size.push((((sizes >> n) & 3) as i64 + 1) * 16);
        }
        for n in [0u8, 2] {
            size.push((((switches >> n) & 3) as i64 + 1) * 16);
        }
        let mut at = 6usize;
        let there = switches & 0x80 != 0;
        let mut low: Vec<&[u8]> = Vec::with_capacity(3);
        for layer in 0..3 {
            let count = if layer < 2 || there {
                (size[layer * 2] * size[layer * 2 + 1]) as usize
            } else {
                0
            };
            let end = at.checked_add(count).ok_or("layout count overflow")?;
            let slice = data
                .get(at..end)
                .ok_or("layout tiles out of bounds")?;
            low.push(slice);
            at = end;
        }
        let tiles_of = (size[0] * size[1]) as usize;
        let mut properties: Vec<(u8, u8, u8)> = Vec::new();
        while properties.len() < tiles_of && at < data.len() {
            let three = data
                .get(at..at + 3)
                .ok_or("layout ground out of bounds")?;
            at += 3;
            let mut run = 1usize;
            if three[0] & 0x80 != 0 {
                let byte = *data.get(at).ok_or("layout run out of bounds")?;
                at += 1;
                run = if byte == 0 { 256 } else { usize::from(byte) };
            }
            let item = (three[0] & 0x7F, three[1], three[2]);
            for _ in 0..run {
                properties.push(item);
            }
        }
        properties.resize(tiles_of, (0, 0, 0));
        let mut starts = Vec::with_capacity(3);
        for layer in 0..3 {
            starts.push(self.tiles.len() as i64);
            let wide = size[layer * 2] as usize;
            for (n, tile) in low[layer].iter().enumerate() {
                let more = if layer < 2 {
                    let prop = properties[n / wide * size[0] as usize + n % wide].0;
                    i64::from((prop >> layer) & 1)
                } else {
                    0
                };
                self.tiles.push(i64::from(*tile) | (more << 8));
            }
        }
        let ground_first = self.ground.len() as i64;
        for (extra, one, two) in properties {
            let kind = ground(extra >> 2, one, two);
            let index = match self.kind_of.get(&kind) {
                Some(index) => *index,
                None => {
                    let index = self.kinds.len() as i64;
                    self.kind_of.insert(kind, index);
                    self.kinds.push(kind);
                    index
                }
            };
            self.ground.push(index);
        }
        let moves = [
            drift(drift_2),
            drift(drift_2 >> 4),
            drift(drift_3),
            drift(drift_3 >> 4),
        ];
        let screen1 = i64::from((screens & 7) | ((screens & 8) << 1));
        let screen2 = i64::from(((screens >> 4) & 7) | ((screens >> 3) & 0x10));
        let mut row = Vec::with_capacity(21);
        row.extend_from_slice(&starts);
        row.push(ground_first);
        row.extend_from_slice(&size);
        row.push(i64::from(there));
        row.push(i64::from(switches & 0x10 != 0));
        row.push(i64::from(switches & 0x20 != 0));
        row.push(i64::from(switches & 0x40 != 0));
        row.extend_from_slice(&moves);
        row.push(screen1);
        row.push(screen2);
        row.push(i64::from(mixing));
        self.rows.push(row);
        Ok(())
    }
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share_japanese(&[
        "place_records",
        "place_layouts",
        "layout_tiles",
        "layout_ground",
        "ground_kinds",
        "place_tile_sets",
        "place_tile_sets.starts",
        "place_over_sets",
        "place_over_sets.starts",
        "ground_sheet_sets",
        "ground_sheets",
        "ground_sheets.starts",
        "over_sheets",
        "over_sheets.starts",
        "place_colours",
        "place_exits",
        "place_exits.starts",
        "place_chests",
        "place_chests.starts",
    ]);

    let mut records = Vec::with_capacity(PLACES);
    for n in 0..PLACES {
        records.push(rom.bytes(0xF60000 + (n as u32) * 14, 14)?.to_vec());
    }

    // ---- the records ----
    let mut rows: Vec<Vec<i64>> = Vec::with_capacity(PLACES);
    for record in &records {
        let left = record[10];
        let top = record[11];
        let right = record[12];
        let bottom = record[13];
        rows.push(vec![
            i64::from(record[0]),
            i64::from(record[1]),
            i64::from(record[2]),
            i64::from(record[3]),
            i64::from(read_u16(record, 4)?),
            i64::from(read_u16(record, 8)?),
            i64::from(left & 0x7F),
            i64::from(right),
            i64::from(top),
            i64::from(bottom),
            i64::from(left >> 7),
        ]);
    }
    pack.records_vec("place_records", "4B2H5Bx", &rows)?;

    // ---- the layouts ----
    let used: HashSet<i64> = rows.iter().map(|row| row[4]).collect();
    let mut layouts = Layouts::new();
    let mut empty = vec![0u8, 0, 0, 0, 0x03, 0];
    empty.extend(std::iter::repeat_n(0u8, 512));
    empty.extend_from_slice(&[0x80, 0, 0, 0]);
    for (number, place) in rom.u24(0xF61E00, LAYOUTS)?.into_iter().enumerate() {
        if used.contains(&(number as i64)) {
            let data = rom.unpack(place)?;
            layouts.add(&data)?;
        } else {
            layouts.add(&empty)?;
        }
    }
    pack.records_vec("place_layouts", "4I10B4b3B3x", &layouts.rows)?;
    let tiles_u16: Vec<u16> = layouts
        .tiles
        .iter()
        .map(|value| u16::try_from(*value).map_err(|_| "layout tile out of range".to_owned()))
        .collect::<CResult<_>>()?;
    pack.numbers_u16("layout_tiles", &tiles_u16)?;
    pack.numbers("layout_ground", "u16", &layouts.ground)?;
    let kinds: Vec<u8> = layouts.kinds.iter().flatten().copied().collect();
    pack.raw("ground_kinds", &kinds, 12)?;

    // ---- map tiles ----
    let tile_sets = |at: u32, count: usize, numbers: &HashSet<u16>, words: usize| -> CResult<Vec<Vec<u8>>> {
        let mut sets = Vec::with_capacity(count);
        for (number, place) in rom.u24(at, count)?.into_iter().enumerate() {
            let data = if numbers.contains(&(number as u16)) {
                rom.unpack(place)?
            } else {
                Vec::new()
            };
            let words_vec = crate::convert::bytes::read_u16s(&data)?;
            if !data.is_empty() && data.len() != words * 2 {
                return Err(format!("unexpected tile set size: {} bytes", data.len()));
            }
            sets.push(cells(&words_vec));
        }
        Ok(sets)
    };
    let ground_sets: HashSet<u16> = rows
        .iter()
        .map(|row| row[1] as u16)
        .filter(|value| *value != u16::from(NOTHING))
        .collect();
    let over_sets: HashSet<u16> = rows
        .iter()
        .map(|row| row[2] as u16)
        .filter(|value| *value != u16::from(NOTHING))
        .collect();
    let ground = tile_sets(0xF62100, TILE_SETS, &ground_sets, 512 * 4)?;
    pack.blocks("place_tile_sets", &ground)?;
    let over = tile_sets(0xF621C0, OVER_SETS, &over_sets, 256 * 4)?;
    pack.blocks("place_over_sets", &over)?;

    // ---- sheets of dots ----
    let places = rom.u24(0xF62220, SHEETS)?;
    let mut chosen: Vec<Vec<u8>> = Vec::with_capacity(TILE_SETS);
    for n in 0..TILE_SETS {
        chosen.push(rom.u8(0xF61C00 + (n as u32) * 8, 8)?);
    }
    let sheet_data: Vec<u8> = chosen.iter().flatten().copied().collect();
    pack.raw("ground_sheet_sets", &sheet_data, 8)?;
    let mut of_ground: HashSet<usize> = HashSet::new();
    for number in &ground_sets {
        if let Some(row) = chosen.get(usize::from(*number)) {
            for sheet in row {
                if *sheet != NOTHING {
                    of_ground.insert(usize::from(*sheet));
                }
            }
        }
    }
    let sheets = |numbers: &HashSet<u16>, planes: u32| -> CResult<Vec<Vec<u8>>> {
        let mut out = Vec::with_capacity(places.len());
        for (number, place) in places.iter().enumerate() {
            let mut data = if numbers.contains(&(number as u16)) {
                rom.unpack(*place)?
            } else {
                Vec::new()
            };
            let stride = planes as usize * 8;
            let pad = (stride - data.len() % stride) % stride;
            data.extend(std::iter::repeat_n(0u8, pad));
            out.push(tiles(&data, planes)?);
        }
        Ok(out)
    };
    let ground_sheet = sheets(
        &of_ground
            .iter()
            .map(|value| *value as u16)
            .collect(),
        4,
    )?;
    pack.blocks("ground_sheets", &ground_sheet)?;
    let over_sheet = sheets(&over_sets, 2)?;
    pack.blocks("over_sheets", &over_sheet)?;
    if rom.jp() {
        the_end::centre(pack)?;
    }

    // ---- colours ----
    let count = rows
        .iter()
        .filter(|row| row[3] != i64::from(NOTHING))
        .map(|row| row[3])
        .max()
        .unwrap_or(0)
        + 1;
    let colours = rom.bytes(0xF624C0, (count as usize) * 210)?;
    pack.raw("place_colours", colours, 210)?;

    // ---- exits ----
    let starts = rom.u16(0xE50000, PLACES + 1)?;
    let mut exits = Vec::with_capacity(PLACES);
    for pair in starts.windows(2) {
        let start = u32::from(pair[0]);
        let end = u32::from(pair[1]);
        let mut block = Vec::new();
        let mut at = start;
        while at < end {
            let b = rom.u8(0xE50000 + at, 7)?;
            let (column, row, size, low, facing, to_column, to_row) =
                (b[0], b[1], b[2], b[3], b[4], b[5], b[6]);
            push_number(&mut block, "u8", i64::from(column))?;
            push_number(&mut block, "u8", i64::from(row))?;
            push_number(&mut block, "u8", i64::from((size & 0x7F) + 1))?;
            push_number(&mut block, "u8", i64::from(size >> 7))?;
            push_number(
                &mut block,
                "u16",
                i64::from(low) | (i64::from(facing & 1) << 8),
            )?;
            push_number(&mut block, "u8", i64::from(to_column))?;
            push_number(&mut block, "u8", i64::from(to_row))?;
            push_number(
                &mut block,
                "u8",
                i64::from(((facing >> 1) & 0x0F) | (facing & 0x80)),
            )?;
            push_number(&mut block, "u8", 0)?;
            at += 7;
        }
        exits.push(block);
    }
    pack.blocks("place_exits", &exits)?;

    // ---- chests ----
    let starts = rom.u16(0xF5F000, PLACES + 1)?;
    let first = starts[0];
    let mut chests = Vec::with_capacity(PLACES);
    for number in 0..PLACES {
        let mut start = starts[number];
        let mut end = starts[number + 1];
        while start < end && rom.u16(0xF50000 + u32::from(start), 1)?[0] == 0 {
            let other = usize::from(rom.u16(0xF50002 + u32::from(start), 1)?[0]);
            if other >= PLACES {
                return Err("chest list points out of range".to_owned());
            }
            start = starts[other];
            end = starts[other + 1];
        }
        let mut block = Vec::new();
        let mut at = start;
        while at < end {
            let pair = rom.u16(0xF50000 + u32::from(at), 2)?;
            let position = pair[0];
            let holds = pair[1];
            let (kind, what) = if holds & 0x8000 != 0 {
                (1u8, (holds & 0x7FFF) * 2)
            } else if holds & 0x4000 != 0 {
                (2u8, 0)
            } else {
                (0u8, holds & 0x1FF)
            };
            push_number(&mut block, "u8", i64::from(position & 0xFF))?;
            push_number(&mut block, "u8", i64::from(position >> 8))?;
            push_number(&mut block, "u8", i64::from(kind))?;
            push_number(&mut block, "u8", 0)?;
            push_number(&mut block, "u16", i64::from(what))?;
            push_number(
                &mut block,
                "u16",
                i64::from((at - first) / 4),
            )?;
            at += 4;
        }
        chests.push(block);
    }
    pack.blocks("place_chests", &chests)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_and_ground_helpers_match_reference_bit_layout() {
        assert_eq!(drift(0), 0);
        assert_eq!(drift(1), 1);
        assert_eq!(drift(2), 2);
        assert_eq!(drift(4), 8);
        assert_eq!(drift(8), 0);
        assert_eq!(drift(9), -1);
        assert_eq!(drift(12), -8);
        let bytes = ground(0x12, 0x45, 0xE6);
        assert_eq!(bytes, [0x12, 1, 8, 0, 1, 0, 2, 1, 0, 1, 1, 1]);
    }

    #[test]
    fn layouts_add_parses_a_synthetic_empty_layout() {
        let mut data = vec![0u8, 0, 0, 0, 0x03, 0];
        data.extend(std::iter::repeat_n(0u8, 512));
        data.extend_from_slice(&[0x80, 0, 0, 0]);
        let mut layouts = Layouts::new();
        layouts.add(&data).expect("layout");
        assert_eq!(layouts.rows.len(), 1);
        let row = &layouts.rows[0];
        assert_eq!(&row[4..10], &[16, 16, 16, 16, 16, 16]);
        assert_eq!(row[10], 0);
        assert_eq!(layouts.tiles.len(), 512);
        assert_eq!(layouts.ground.len(), 256);
        assert_eq!(layouts.kinds.len(), 1);
        assert_eq!(row[18], 3);
    }
}

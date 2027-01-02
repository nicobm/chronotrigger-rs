//! `world_map.py`: the eight world maps: tiles, colours, the maps of both
//! layers, the kinds of ground, the regions, the exits and other places, and
//! the places' names. Both cartridges have the same ones but for the names and
//! some art.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures;
use crate::convert::scene_quilt::{pack_strip, share_strip};
use crate::convert::text::CODES_WITH_OPERAND;
use crate::convert::{cloud_field, world_1999, world_sky};
use crate::convert::CResult;

const RECORDS: u32 = 0xC6FD00;
const WORLDS: usize = 8;
const RECORD_BYTES: usize = 23;
const SPRITES: (u32, usize) = (0xC6FDF0, 14);
const TILES: (u32, usize) = (0xC6FE20, 37);
const COLOURS: (u32, usize) = (0xC6FEA0, 19);
const BIG_TILES: (u32, usize) = (0xC6FF00, 6);
const MAPS: (u32, usize) = (0xC6FF20, 8);
const LAYER_3: (u32, usize) = (0xC6FF40, 6);
const KINDS: (u32, usize) = (0xC6FF80, 7);
const REGIONS: (u32, usize) = (0xC6FFA0, 3);
const PLACES: (u32, usize) = (0xC6FFC0, 10);
const LAYER_3_TILES: [usize; 5] = [20, 21, 34, 35, 36];
const MIST_TILES: usize = 20;
const TO_PLACE: u16 = 0x1FF;
const FLOATING: usize = 5;
const CLOUDS_FROM: usize = 352;
const CLOUDS_FLAT_FROM: usize = 400;
const CLOUDS_WIDE: usize = 768;
const FIXED_COLOURS: u32 = 0xC6F5E0;
pub(crate) const NAMES: u32 = 0xC6F400;
const NAME_COUNT: usize = 112;
const NAME_ENDS: u8 = 9;

fn unpacked(rom: &Cartridge, place_and_count: (u32, usize)) -> CResult<Vec<Vec<u8>>> {
    let (place, count) = place_and_count;
    let places = rom.u24(place, count)?;
    let mut out = Vec::with_capacity(count);
    for at in places {
        out.push(rom.unpack(at)?);
    }
    Ok(out)
}

fn words(data: &[u8]) -> CResult<Vec<u16>> {
    let (chunks, rest) = data.as_chunks::<2>();
    if !rest.is_empty() {
        return Err("world_map: odd number of bytes for words".to_owned());
    }
    Ok(chunks
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect())
}

/// Two numbers a byte, the left one in the upper half.
fn halves(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 2);
    for byte in data {
        out.push(byte >> 4);
        out.push(byte & 15);
    }
    out
}

/// A place's name with its end: 0, in the Japanese version the end of a page.
pub(crate) fn place_name(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let mut at = place;
    loop {
        let code = *rom
            .u8(at, 1)?
            .first()
            .ok_or_else(|| "world_map: missing name byte".to_owned())?;
        at = at
            .checked_add(if CODES_WITH_OPERAND.contains(&code) {
                2
            } else {
                1
            })
            .ok_or_else(|| "world_map: name address overflow".to_owned())?;
        if code == 0 || (code == NAME_ENDS && rom.jp()) {
            let len = usize::try_from(at - place)
                .map_err(|_| "world_map: name too long".to_owned())?;
            return rom.bytes(place, len).map(<[u8]>::to_vec);
        }
    }
}

fn maps_of(rom: &Cartridge) -> CResult<Vec<Vec<u8>>> {
    let mut maps = unpacked(rom, MAPS)?;
    let tiles = unpacked(rom, TILES)?;
    let big = unpacked(rom, BIG_TILES)?;
    let colours = unpacked(rom, COLOURS)?;
    let records = rom.u16(RECORDS, WORLDS)?;
    let mut looks = Vec::new();
    for world in [world_1999::OLD, world_1999::NEW] {
        let record_number = u32::from(
            *records
                .get(world)
                .ok_or_else(|| "world_map: missing world record".to_owned())?,
        );
        let record = rom.u8(0xC60000 | record_number, RECORD_BYTES)?;
        let big_index = usize::from(
            *record
                .get(16)
                .ok_or_else(|| "world_map: short record for big tiles".to_owned())?,
        );
        let colour_index = usize::from(
            *record
                .get(10)
                .ok_or_else(|| "world_map: short record for colours".to_owned())?,
        );
        let big_block = big
            .get(big_index)
            .ok_or_else(|| "world_map: big tile block out of range".to_owned())?;
        let colour_block = colours
            .get(colour_index)
            .ok_or_else(|| "world_map: colour block out of range".to_owned())?;
        let big_words = words(big_block)?;
        let colour_words = words(colour_block)?;
        looks.push(world_1999::big_tiles(
            &record,
            &tiles,
            &big_words,
            &colour_words,
        )?);
    }
    let whole = world_1999::whole_map(&maps, &looks)?;
    let slot = maps
        .get_mut(world_1999::NEW_MAP)
        .ok_or_else(|| "world_map: no 1999 map slot".to_owned())?;
    *slot = whole;
    Ok(maps)
}

/// Layer 1 of the world over the clouds for a wide window, in which the clouds
/// do not come again.
fn clouds_below(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let records = rom.u16(RECORDS, WORLDS)?;
    let record_number = u32::from(
        *records
            .get(FLOATING)
            .ok_or_else(|| "world_map: missing floating world record".to_owned())?,
    );
    let record = rom.u8(0xC60000 | record_number, RECORD_BYTES)?;
    let colour_blocks = unpacked(rom, COLOURS)?;
    let big_blocks = unpacked(rom, BIG_TILES)?;
    let colour_index = usize::from(
        *record
            .get(10)
            .ok_or_else(|| "world_map: short floating record for colours".to_owned())?,
    );
    let big_index = usize::from(
        *record
            .get(16)
            .ok_or_else(|| "world_map: short floating record for big tiles".to_owned())?,
    );
    let colours = words(
        colour_blocks
            .get(colour_index)
            .ok_or_else(|| "world_map: floating colour block out of range".to_owned())?,
    )?;
    let big = words(
        big_blocks
            .get(big_index)
            .ok_or_else(|| "world_map: floating big tile block out of range".to_owned())?,
    )?;
    let blocks = unpacked(rom, TILES)?;
    let maps = unpacked(rom, MAPS)?;
    let map_index = usize::from(
        *record
            .get(17)
            .ok_or_else(|| "world_map: short floating record for maps".to_owned())?,
    );
    let one_map = maps
        .get(map_index)
        .ok_or_else(|| "world_map: floating map out of range".to_owned())?;
    let tiles = world_1999::tile_stack(&record, &blocks)?;
    let side = usize::try_from(cloud_field::SIDE)
        .map_err(|_| "world_map: bad cloud field side".to_owned())?;

    let mut art: Vec<Vec<u16>> = Vec::with_capacity(64 * 16);
    for y in 0..64 * 16usize {
        let mut row = Vec::with_capacity(side);
        for x in 0..side {
            let map_cell = usize::from(
                *one_map
                    .get((y >> 4) * 96 + (x >> 4))
                    .ok_or_else(|| "world_map: floating map cell out of range".to_owned())?,
            );
            let big_at = map_cell * 4 + ((y >> 3) & 1) * 2 + ((x >> 3) & 1);
            let cell = *big
                .get(big_at)
                .ok_or_else(|| "world_map: floating big tile cell out of range".to_owned())?;
            let across = if cell & 0x4000 != 0 {
                7 - (x % 8)
            } else {
                x % 8
            };
            let down = if cell & 0x8000 != 0 {
                7 - (y % 8)
            } else {
                y % 8
            };
            let tile_index = usize::from(cell & 0x3FF) * 64 + down * 8 + across;
            let dot = *tiles
                .get(tile_index)
                .ok_or_else(|| "world_map: floating tile dot out of range".to_owned())?;
            let value = ((cell >> 10) & 7) * 16 + u16::from(dot);
            row.push(value);
        }
        art.push(row);
    }

    let mut rows: Vec<Vec<u16>> = Vec::with_capacity(64 * 16);
    let repeat = CLOUDS_WIDE / side;
    let flat_rows = art
        .get(..CLOUDS_FROM)
        .ok_or_else(|| "world_map: clouds art too short".to_owned())?;
    for row in flat_rows {
        let mut wide = Vec::with_capacity(CLOUDS_WIDE);
        for _ in 0..repeat {
            wide.extend_from_slice(row);
        }
        rows.push(wide);
    }
    let lower_art = art
        .get(CLOUDS_FROM..)
        .ok_or_else(|| "world_map: clouds art too short".to_owned())?;
    let lower = cloud_field::cloud_field(
        lower_art,
        CLOUDS_WIDE,
        CLOUDS_FLAT_FROM - CLOUDS_FROM,
        &colours,
        3.0,
        1,
    )?;
    rows.extend(lower);
    let last = rows
        .last()
        .ok_or_else(|| "world_map: no cloud rows".to_owned())?;
    let first_dot = *last
        .first()
        .ok_or_else(|| "world_map: empty cloud row".to_owned())?;
    let palette = u8::try_from(first_dot >> 4)
        .map_err(|_| "world_map: cloud palette out of range".to_owned())?;
    pack_strip(pack, "world_wide_clouds", &rows, palette, 16)?;
    Ok(())
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    share_strip(pack, "world_wide_clouds")?;
    if !rom.jp() {
        clouds_below(rom, pack)?;
    }
    let tiles_unpacked = unpacked(rom, TILES)?;
    let mut tile_blocks = Vec::with_capacity(tiles_unpacked.len());
    for (n, data) in tiles_unpacked.iter().enumerate() {
        let planes = if LAYER_3_TILES.contains(&n) { 2 } else { 4 };
        tile_blocks.push(pictures::tiles(data, planes)?);
    }
    pack.blocks("world_tile_blocks", &tile_blocks)?;
    let sprite_unpacked = unpacked(rom, SPRITES)?;
    let mut sprite_blocks = Vec::with_capacity(sprite_unpacked.len());
    for data in &sprite_unpacked {
        sprite_blocks.push(pictures::tiles(data, 4)?);
    }
    pack.blocks("world_sprite_blocks", &sprite_blocks)?;
    pack.blocks("world_colour_blocks", &unpacked(rom, COLOURS)?)?;
    let fixed = rom.u16(FIXED_COLOURS, 3 * 16)?;
    pack.numbers_u16("world_fixed_colours", &fixed)?;
    let big_unpacked = unpacked(rom, BIG_TILES)?;
    let mut big_body = Vec::new();
    for data in &big_unpacked {
        let cells = words(data)?;
        big_body.extend_from_slice(&pictures::cells(&cells));
    }
    pack.raw("world_big_tiles", &big_body, 2 * 256 * 4 * 6)?;
    let maps = maps_of(rom)?;
    let mut map_body = Vec::new();
    for map in &maps {
        map_body.extend_from_slice(map);
    }
    pack.raw("world_maps", &map_body, 2 * 64 * 96)?;
    let kinds = unpacked(rom, KINDS)?;
    let mut kind_body = Vec::new();
    for data in &kinds {
        kind_body.extend_from_slice(&halves(data));
    }
    pack.raw("world_ground_kinds", &kind_body, 256 * 4)?;
    let regions = unpacked(rom, REGIONS)?;
    let mut region_body = Vec::new();
    for data in &regions {
        region_body.extend_from_slice(&halves(data));
    }
    pack.raw("world_regions", &region_body, 64 * 96)?;
    let layer_3_blocks = unpacked(rom, LAYER_3)?;
    let mut layer_3: Vec<Vec<u16>> = Vec::with_capacity(layer_3_blocks.len());
    let mut layer_maps: Vec<Vec<u8>> = Vec::with_capacity(layer_3_blocks.len());
    for data in &layer_3_blocks {
        let cells = words(data)?;
        layer_maps.push(pictures::cells(&cells));
        layer_3.push(cells);
    }
    pack.blocks("world_layer_3_maps", &layer_maps)?;
    let mist_data = tiles_unpacked
        .get(MIST_TILES)
        .ok_or_else(|| "world_map: no mist tile block".to_owned())?;
    let mist = pictures::tiles(mist_data, 2)?;
    let mut long_maps = Vec::with_capacity(layer_3.len());
    for (n, cells) in layer_3.iter().enumerate() {
        let long = world_sky::long_map(n, cells, &mist)?;
        long_maps.push(pictures::cells(&long));
    }
    pack.blocks("world_long_layer_3_maps", &long_maps)?;

    let mut rows: Vec<Vec<i64>> = Vec::new();
    let mut exits: Vec<Vec<i64>> = Vec::new();
    let mut events: Vec<Vec<i64>> = Vec::new();
    let mut marks: Vec<Vec<i64>> = Vec::new();
    let records = rom.u16(RECORDS, WORLDS)?;
    let packed_places = rom.u24(PLACES.0, PLACES.1)?;
    for world in 0..WORLDS {
        let record_number = u32::from(
            *records
                .get(world)
                .ok_or_else(|| "world_map: missing world record".to_owned())?,
        );
        let record = rom.u8(0xC60000 | record_number, RECORD_BYTES)?;
        let place_index = usize::from(
            *record
                .get(21)
                .ok_or_else(|| "world_map: short record for places".to_owned())?,
        );
        let packed_place = *packed_places
            .get(place_index)
            .ok_or_else(|| "world_map: place block out of range".to_owned())?;
        let places = rom.unpack(packed_place)?;
        let mut at = 0usize;
        let firsts = [
            i64::try_from(exits.len()).map_err(|_| "world_map: too many exits".to_owned())?,
            i64::try_from(events.len()).map_err(|_| "world_map: too many events".to_owned())?,
            i64::try_from(marks.len()).map_err(|_| "world_map: too many marks".to_owned())?,
        ];
        let mut counts = Vec::with_capacity(3);
        for (size, which) in [(7usize, 0usize), (3, 1), (3, 2)] {
            let count = usize::from(
                *places
                    .get(at)
                    .ok_or_else(|| "world_map: missing place count".to_owned())?,
            );
            at += 1;
            counts.push(i64::try_from(count).map_err(|_| "world_map: count too large".to_owned())?);
            for _ in 0..count {
                let slice = places
                    .get(at..at + size)
                    .ok_or_else(|| "world_map: place out of range".to_owned())?;
                let x = i64::from(slice[0]);
                let y = i64::from(slice[1]);
                if size == 7 {
                    let name = i64::from(slice[2]);
                    let low = i64::from(slice[3]);
                    let high = i64::from(slice[4]);
                    let to_x = i64::from(slice[5]);
                    let to_y = i64::from(slice[6]);
                    let place = (low | high << 8) & i64::from(TO_PLACE);
                    exits.push(vec![
                        x >> 7,
                        x & 0x7F,
                        y,
                        name,
                        place,
                        high >> 1,
                        to_x,
                        to_y,
                        0,
                    ]);
                } else {
                    let row = vec![x >> 7, x & 0x7F, y, i64::from(slice[2])];
                    if which == 1 {
                        events.push(row);
                    } else {
                        marks.push(row);
                    }
                }
                at += size;
            }
        }
        let mut row = Vec::with_capacity(25);
        for value in record.iter().take(7) {
            row.push(i64::from(*value));
        }
        for index in [8usize, 10, 11] {
            row.push(i64::from(
                *record
                    .get(index)
                    .ok_or_else(|| "world_map: short world record".to_owned())?,
            ));
        }
        let body = record
            .get(12..21)
            .ok_or_else(|| "world_map: short world record".to_owned())?;
        for value in body {
            row.push(i64::from(*value));
        }
        row.extend_from_slice(&counts);
        row.extend_from_slice(&firsts);
        rows.push(row);
    }
    pack.records_vec("world_records", "19B3B3H", &rows)?;
    pack.records_vec("world_exits", "4BH4B", &exits)?;
    pack.records_vec("world_events", "4B", &events)?;
    pack.records_vec("world_marks", "4B", &marks)?;
    let name_places = rom.u16(NAMES, NAME_COUNT)?;
    let mut place_names = Vec::with_capacity(name_places.len());
    for at in name_places {
        place_names.push(place_name(rom, 0xC60000 | u32::from(at))?);
    }
    pack.blocks("world_place_names", &place_names)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_halves_pack_little_endian() {
        assert_eq!(words(&[0x34, 0x12, 0x78, 0x56]).expect("words"), vec![0x1234, 0x5678]);
        assert!(words(&[1, 2, 3]).is_err());
        assert_eq!(halves(&[0xAB, 0x10]), vec![0xA, 0xB, 1, 0]);
    }
}

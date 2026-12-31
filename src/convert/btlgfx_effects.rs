//! `btlgfx_effects.py`: the art and the scripts of a battle's effects
//! (`src/data/btlgfx_effects_tables.h`): the tiles of the effect sprites, and
//! for the effects over the whole screen their tiles, maps, colours and
//! scripts.
//!
//! Tiles are kept once in the cartridge and put together by lists, turned
//! and with more planes made of the ones they have; here every set of a list
//! is there as it is seen.

use std::collections::BTreeSet;

use crate::convert::cartridge::Cartridge;
use crate::convert::effect_sides::side_blocks;
use crate::convert::pack::Pack;
use crate::convert::pictures::{cells, tiles};
use crate::convert::CResult;

const EFFECTS: usize = 139;
const SCRIPTS: usize = 148;
const SPRITE_SETS: usize = 256;
const SCREEN_SETS: usize = 128;
const COLOUR_SETS: usize = 71;
const CODE: u32 = 0x6594;
const CODE_END: u32 = 0xA233;
const MAP_CELLS: usize = 16;
const EMPTY_CELL: u16 = 0x00EE;

const CALL: u8 = 0x11;
const RETURN: u8 = 0x12;
const JUMP: u8 = 0x4A;
const LOOP_CALL: u8 = 0x4B;
const JUMP_BY_LOW: u8 = 0x50;
const JUMP_BY_HIGH: u8 = 0x51;
const END: u8 = 0xFF;

/// How many operands each opcode of the screen's scripts has: one but for these.
const fn make_operands() -> [u8; 122] {
    let mut operands = [1u8; 122];
    let overrides: [(usize, u8); 38] = [
        (0x04, 0),
        (0x06, 0),
        (0x09, 4),
        (0x0A, 4),
        (0x0E, 7),
        (0x0F, 3),
        (0x11, 2),
        (0x12, 0),
        (0x13, 3),
        (0x17, 3),
        (0x1C, 2),
        (0x22, 4),
        (0x23, 7),
        (0x24, 7),
        (0x27, 4),
        (0x28, 9),
        (0x29, 2),
        (0x2C, 2),
        (0x31, 2),
        (0x3C, 5),
        (0x40, 8),
        (0x42, 5),
        (0x43, 0),
        (0x46, 7),
        (0x49, 0),
        (0x4A, 2),
        (0x4B, 2),
        (0x55, 2),
        (0x56, 2),
        (0x58, 2),
        (0x59, 2),
        (0x5A, 2),
        (0x5F, 3),
        (0x61, 0),
        (0x6A, 2),
        (0x6F, 0),
        (0x78, 2),
        (0x79, 2),
    ];
    let mut index = 0usize;
    while index < overrides.len() {
        let (opcode, count) = overrides[index];
        operands[opcode] = count;
        index += 1;
    }
    operands
}

const OPERANDS: [u8; 122] = make_operands();

fn go_back(opcode: u8) -> Option<u8> {
    match opcode {
        0x29 => Some(1),
        0x3F => Some(0),
        0x55 => Some(1),
        0x56 => Some(1),
        0x71 => Some(0),
        0x76 => Some(0),
        _ => None,
    }
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "effect_sprite_tiles",
        "effect_screen_tiles",
        "effect_records",
        "effect_maps",
        "effect_maps.starts",
        "effect_side_maps",
        "effect_side_maps.starts",
        "effect_colours",
        "screen_script_code",
        "screen_script_starts",
        "screen_opcode_operands",
        "fall_curve",
        "screen_edge_points",
        "triangle_models",
        "scene_fades",
        "flash_kinds",
        "battle_sines",
    ]);

    let bits = rom.u8(rom.ver(0xCE_F03E, 0xCE_F002), 8)?;

    // ---- tiles ----
    let mut sprite_tiles = Vec::with_capacity(SPRITE_SETS * 32 * 64);
    for number in 0..SPRITE_SETS {
        sprite_tiles.extend_from_slice(&sprite_set(rom, number)?);
    }
    pack.raw("effect_sprite_tiles", &sprite_tiles, 32 * 64)?;

    let entries = rom.u16(0xCF_8000, SCREEN_SETS * 32)?;
    let mut screen_tiles = Vec::with_capacity(entries.len() * 64);
    for entry in entries {
        let place = 0xCF_0000u32
            .checked_add(u32::from(entry & 0x1FFF) << 3)
            .ok_or_else(|| "screen tile place overflow".to_owned())?;
        let data = rom.bytes(place, 16)?;
        let dots = tiles(data, 2)?;
        screen_tiles.extend_from_slice(&turned(&dots, entry));
    }
    pack.raw("effect_screen_tiles", &screen_tiles, 32 * 64)?;

    // ---- effects ----
    let mut records: Vec<Vec<i64>> = Vec::with_capacity(EFFECTS);
    let mut maps: Vec<Vec<u8>> = Vec::with_capacity(EFFECTS);
    for effect in 0..EFFECTS {
        let base = add(0xD1_A233, effect * 6)?;
        let pair = rom.u8(base, 2)?;
        let mut count = u32::from(
            *pair
                .first()
                .ok_or_else(|| "short effect header".to_owned())?,
        );
        let mut first_set = u32::from(
            *pair
                .get(1)
                .ok_or_else(|| "short effect header".to_owned())?,
        );
        let first_map = first_u16(rom, add(base, 2)?)?;
        let rows = *rom
            .u8(add(base, 5)?, 1)?
            .first()
            .ok_or_else(|| "short effect header".to_owned())?;
        first_set |= ((count >> 6) & 1) << 8;
        count &= 0x3F;
        let head = rom.u8(add(0xD1_6240, effect * 4)?, 4)?;
        records.push(vec![
            i64::from(*head.first().ok_or_else(|| "short effect record".to_owned())?),
            i64::from(*head.get(1).ok_or_else(|| "short effect record".to_owned())?),
            i64::from(*head.get(2).ok_or_else(|| "short effect record".to_owned())?),
            i64::from(*head.get(3).ok_or_else(|| "short effect record".to_owned())?),
            i64::from(first_set),
            i64::from(count),
        ]);
        let mut map_data = Vec::new();
        for n in 0..count {
            map_data.extend_from_slice(&effect_map(
                rom,
                u32::from(first_map) + n,
                usize::from(rows),
                first_set,
                &bits,
            )?);
        }
        maps.push(map_data);
    }
    pack.records_vec("effect_records", "4B2H", &records)?;
    pack.blocks("effect_maps", &maps)?;
    pack.blocks("effect_side_maps", &side_blocks(&maps)?)?;
    let mut colours = Vec::with_capacity(COLOUR_SETS * 6);
    for n in 0..COLOUR_SETS {
        colours.extend_from_slice(rom.bytes(add(0xD1_6002, n * 8)?, 6)?);
    }
    pack.raw("effect_colours", &colours, 6)?;

    // ---- scripts ----
    let code_place = 0xD1_0000u32
        .checked_add(CODE)
        .ok_or_else(|| "script code place overflow".to_owned())?;
    let code_end_place = 0xD1_0000u32
        .checked_add(CODE_END)
        .ok_or_else(|| "script code end overflow".to_owned())?;
    let mut code = rom
        .bytes(
            code_place,
            usize::try_from(code_end_place - code_place).map_err(|_| "script code too large")?,
        )?
        .to_vec();
    for at in words_of_scripts(rom)? {
        let start = at
            .checked_sub(CODE)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| format!("script word before code: {at:04X}"))?;
        let word = first_u16(rom, 0xD1_0000 | at)?;
        let way = u32::from(word)
            .checked_sub(CODE)
            .ok_or_else(|| format!("script target before code: {word:04X}"))?;
        let end = start
            .checked_add(2)
            .ok_or_else(|| "script word overflow".to_owned())?;
        let slot = code
            .get_mut(start..end)
            .ok_or_else(|| format!("script word outside code: {at:04X}"))?;
        let [lo, hi] = slot else {
            return Err("script word slot is not two bytes".to_owned());
        };
        *lo = (way & 0xFF) as u8;
        *hi = ((way >> 8) & 0xFF) as u8;
    }
    pack.raw("screen_script_code", &code, 1)?;

    let starts = rom.u16(0xD1_646C, SCRIPTS)?;
    let start_values: Vec<i64> = starts
        .into_iter()
        .map(|start| i64::from(start) - i64::from(CODE))
        .collect();
    pack.numbers("screen_script_starts", "u16", &start_values)?;
    pack.numbers_u8("screen_opcode_operands", &OPERANDS)?;

    // ---- shapes, curves and colour changes ----
    pack.numbers_i8(
        "fall_curve",
        &rom.s8(rom.ver(0xCE_F1D2, 0xCE_F196), 124)?,
    )?;
    pack.raw(
        "screen_edge_points",
        rom.bytes(rom.ver(0xCE_F28E, 0xCE_F252), 512)?,
        2,
    )?;
    pack.raw("triangle_models", rom.bytes(0xD1_EC5F, 112)?, 16)?;
    pack.raw(
        "scene_fades",
        rom.bytes(rom.ver(0xCE_EFFE, 0xCE_EFC2), 64)?,
        16,
    )?;
    pack.raw(
        "flash_kinds",
        rom.bytes(rom.ver(0xCE_F0E6, 0xCE_F0AA), 64)?,
        16,
    )?;
    pack.numbers_u8(
        "battle_sines",
        &rom.u8(rom.ver(0xCE_F48E, 0xCE_F452), 256)?,
    )?;
    Ok(())
}

fn add(base: u32, offset: usize) -> CResult<u32> {
    let offset = u32::try_from(offset).map_err(|_| "offset too large".to_owned())?;
    base.checked_add(offset)
        .ok_or_else(|| "cartridge address overflow".to_owned())
}

fn first_u16(rom: &Cartridge, place: u32) -> CResult<u16> {
    rom.u16(place, 1)?
        .first()
        .copied()
        .ok_or_else(|| format!("no word at {place:06X}"))
}

/// A tile of 64 dots as a list's word wants it: bit 14 mirrored, bit 15
/// upside down.
pub fn turned(tile: &[u8], entry: u16) -> Vec<u8> {
    let data = tile.get(..64).unwrap_or(tile);
    let mut rows: Vec<Vec<u8>> = data.chunks(8).map(<[u8]>::to_vec).collect();
    if entry & 0x4000 != 0 {
        for row in &mut rows {
            row.reverse();
        }
    }
    if entry & 0x8000 != 0 {
        rows.reverse();
    }
    let mut out = Vec::with_capacity(data.len());
    for row in rows {
        out.extend_from_slice(&row);
    }
    out
}

/// A tile of sixteen colours made of the two or three planes that it has.
/// `field` says which of the two upper planes are filled where the tile has
/// a dot.
fn sprite_tile(rom: &Cartridge, entry: u16, field: u8) -> CResult<Vec<u8>> {
    let data_place = 0xD0_0000u32
        .checked_add(u32::from(entry & 0x1FFF) << 3)
        .ok_or_else(|| "sprite tile place overflow".to_owned())?;
    let data = rom.bytes(data_place, 24)?;
    let mask_place = 0xCD_1300u32
        .checked_add(u32::from(field) * 2)
        .ok_or_else(|| "sprite mask place overflow".to_owned())?;
    let masks = rom.u8(mask_place, 2)?;
    let third_mask = *masks
        .first()
        .ok_or_else(|| "short sprite masks".to_owned())?;
    let fourth_mask = *masks.get(1).ok_or_else(|| "short sprite masks".to_owned())?;
    let mut out = Vec::with_capacity(64);
    for row in 0..8usize {
        let first = *data
            .get(row * 2)
            .ok_or_else(|| "short sprite tile data".to_owned())?;
        let second = *data
            .get(row * 2 + 1)
            .ok_or_else(|| "short sprite tile data".to_owned())?;
        let combined = first | second;
        let mut third = combined & third_mask;
        let mut fourth = combined & fourth_mask;
        if entry & 0x2000 == 0 {
            let own = *data
                .get(16 + row)
                .ok_or_else(|| "short sprite tile data".to_owned())?;
            let old_third = third;
            let old_fourth = fourth;
            third = (old_fourth & fourth_mask) | own;
            fourth = (old_third | own) & third_mask;
        }
        for dot in (0..8u8).rev() {
            let value = ((first >> dot) & 1)
                | (((second >> dot) & 1) << 1)
                | (((third >> dot) & 1) << 2)
                | (((fourth >> dot) & 1) << 3);
            out.push(value);
        }
    }
    Ok(turned(&out, entry))
}

fn sprite_set(rom: &Cartridge, number: usize) -> CResult<Vec<u8>> {
    let plane_place = add(0xCF_E000, number * 2)?;
    let plane_bytes = rom.u8(plane_place, 2)?;
    let [p0, p1] = <[u8; 2]>::try_from(plane_bytes.as_slice())
        .map_err(|_| "short sprite planes".to_owned())?;
    let planes = [p0, p1, p0, p1];
    let entries_place = add(0xCF_A000, number * 64)?;
    let entries = rom.u16(entries_place, 32)?;
    let mut out = Vec::with_capacity(32 * 64);
    for (n, entry) in entries.into_iter().enumerate() {
        let plane_value = *planes
            .get(n >> 3)
            .ok_or_else(|| "sprite plane index out of range".to_owned())?;
        let field = (plane_value >> (n & 6)) & 3;
        out.extend_from_slice(&sprite_tile(rom, entry, field)?);
    }
    Ok(out)
}

/// One picture of an effect, 16 by 16 cells of layer 3. Its packed form is a
/// step, two bytes a row that say which cells are not empty, and a byte for
/// each of those.
fn effect_map(
    rom: &Cartridge,
    number: u32,
    rows: usize,
    first_set: u32,
    bits: &[u8],
) -> CResult<Vec<u8>> {
    let pointer = first_u16(
        rom,
        0xD1_A575u32
            .checked_add(
                number
                    .checked_mul(2)
                    .ok_or_else(|| "effect map pointer overflow".to_owned())?,
            )
            .ok_or_else(|| "effect map pointer place overflow".to_owned())?,
    )?;
    let at = 0xD1_0000u32
        .checked_add(u32::from(pointer))
        .ok_or_else(|| "effect map place overflow".to_owned())?;
    let step = *rom
        .u8(at, 1)?
        .first()
        .ok_or_else(|| "short effect map".to_owned())?;
    let masks_place = at
        .checked_add(1)
        .ok_or_else(|| "effect map place overflow".to_owned())?;
    let masks = rom.u8(masks_place, rows * 2)?;
    let base = at
        .checked_add(1)
        .and_then(|value| value.checked_add(u32::try_from(rows * 2).ok()?))
        .ok_or_else(|| "effect map base overflow".to_owned())?;
    let mut offset = 0usize;
    let mut ring = 0usize;
    let mut words = vec![EMPTY_CELL; MAP_CELLS * MAP_CELLS];
    for row in 0..rows {
        for column in 0..MAP_CELLS {
            let mask = *masks
                .get(row * 2 + (column >> 3))
                .ok_or_else(|| "short effect map masks".to_owned())?;
            if mask & (0x80u8 >> (column & 7)) == 0 {
                continue;
            }
            let data_place = base
                .checked_add(
                    u32::try_from(offset).map_err(|_| "effect map offset too large".to_owned())?,
                )
                .ok_or_else(|| "effect map data place overflow".to_owned())?;
            let value = *rom
                .u8(data_place, 1)?
                .first()
                .ok_or_else(|| "short effect map data".to_owned())?;
            if step & 0x80 != 0 {
                ring += 1;
                offset = ring & 31;
            } else {
                offset += usize::from(step);
            }
            let tile = ((u16::from(value & 0x38)) << 2) | ((u16::from(value & 0x07)) << 1);
            let half = tile >> 1;
            let second_place = 0xCF_E200u32
                .checked_add((u32::from(half >> 3) + first_set) & 0xFF)
                .ok_or_else(|| "effect map second plane place overflow".to_owned())?;
            let second_byte = *rom
                .u8(second_place, 1)?
                .first()
                .ok_or_else(|| "short effect map second plane".to_owned())?;
            let bit = *bits
                .get(usize::from(half & 7))
                .ok_or_else(|| "short effect map bits".to_owned())?;
            let second = second_byte & bit;
            let mut word = tile;
            word |= if second != 0 { 0x3C00 } else { 0x3800 };
            word |= u16::from(value & 0xC0) << 8;
            let word_index = row * MAP_CELLS + column;
            if let Some(slot) = words.get_mut(word_index) {
                *slot = word;
            } else {
                return Err("effect map cell index out of range".to_owned());
            }
        }
    }
    Ok(cells(&words))
}

/// The places in the scripts' code that hold a place in it.
fn words_of_scripts(rom: &Cartridge) -> CResult<BTreeSet<u32>> {
    let byte = |at: u32| -> CResult<u8> {
        let place = 0xD1_0000 | at;
        rom.bytes(place, 1)?
            .first()
            .copied()
            .ok_or_else(|| "script byte read failed".to_owned())
    };
    let word = |at: u32| -> CResult<u16> { first_u16(rom, 0xD1_0000 | at) };

    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut words: BTreeSet<u32> = BTreeSet::new();
    let starts = rom.u16(0xD1_646C, SCRIPTS)?;
    let mut ways: Vec<u32> = starts
        .into_iter()
        .map(|start| {
            u32::from(start)
                .checked_add(1)
                .ok_or_else(|| "script start overflow".to_owned())
        })
        .collect::<CResult<_>>()?;
    while let Some(mut at) = ways.pop() {
        while !seen.contains(&at) {
            seen.insert(at);
            let code = byte(at)?;
            if code < 0x80 {
                at = at
                    .checked_add(1)
                    .ok_or_else(|| "script address overflow".to_owned())?;
                continue;
            }
            if code == END {
                break;
            }
            let opcode = code & 0x7F;
            let operands = at
                .checked_add(1)
                .ok_or_else(|| "script operand overflow".to_owned())?;
            if opcode == JUMP {
                words.insert(operands);
                at = u32::from(word(operands)?);
                continue;
            }
            if opcode == CALL || opcode == LOOP_CALL {
                words.insert(operands);
                ways.push(u32::from(word(operands)?));
            }
            if opcode == RETURN {
                break;
            }
            if let Some(offset) = go_back(opcode) {
                let back_at = operands
                    .checked_add(u32::from(offset))
                    .ok_or_else(|| "script back operand overflow".to_owned())?;
                let back = u32::from(byte(back_at)?);
                let target = operands
                    .checked_add(1)
                    .and_then(|value| value.checked_sub(back))
                    .ok_or_else(|| format!("script back target before start at {at:04X}"))?;
                ways.push(target);
            }
            if opcode == JUMP_BY_LOW || opcode == JUMP_BY_HIGH {
                let mut entry = operands
                    .checked_add(1)
                    .ok_or_else(|| "script jump table overflow".to_owned())?;
                let mut end = operands
                    .checked_add(33)
                    .ok_or_else(|| "script jump table overflow".to_owned())?;
                while entry < end {
                    let way = u32::from(word(entry)?);
                    words.insert(entry);
                    ways.push(way);
                    if way > entry {
                        end = end.min(way);
                    }
                    entry = entry
                        .checked_add(2)
                        .ok_or_else(|| "script jump table overflow".to_owned())?;
                }
                break;
            }
            let count = *OPERANDS
                .get(usize::from(opcode))
                .ok_or_else(|| format!("unknown screen script opcode {opcode:02X}"))?;
            at = operands
                .checked_add(u32::from(count))
                .ok_or_else(|| "script address overflow".to_owned())?;
        }
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turned_mirrors_and_flips_rows() {
        let tile: Vec<u8> = (0..64u8).collect();
        assert_eq!(turned(&tile, 0), tile);
        let mirrored = turned(&tile, 0x4000);
        assert_eq!(&mirrored[..8], &[7, 6, 5, 4, 3, 2, 1, 0]);
        let upside_down = turned(&tile, 0x8000);
        assert_eq!(&upside_down[..8], &[56, 57, 58, 59, 60, 61, 62, 63]);
        let both = turned(&tile, 0xC000);
        assert_eq!(&both[..8], &[63, 62, 61, 60, 59, 58, 57, 56]);
    }

    #[test]
    fn operands_keep_the_screen_script_table() {
        assert_eq!(OPERANDS.len(), 122);
        assert_eq!(OPERANDS[0x00], 1);
        assert_eq!(OPERANDS[0x04], 0);
        assert_eq!(OPERANDS[0x28], 9);
        assert_eq!(OPERANDS[0x79], 2);
        assert_eq!(go_back(0x29), Some(1));
        assert_eq!(go_back(0x00), None);
    }
}

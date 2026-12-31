//! `world_dial.py`: the dial on which the Epoch's time is chosen, and the map
//! of the whole era.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures;
use crate::convert::CResult;

const ERAS: usize = 7;
const SIGNS: usize = 7;
const WORLDS: usize = 8;
const STEPS: usize = 32;
const LISTED: usize = 64;
const GROUND_TILES: usize = 32;
const GROUND_SIDE: usize = 32;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let table = rom.u16(rom.ver(0xC27220, 0xC27174), 6)?;
    let tiles_at = u32::from(
        *table
            .first()
            .ok_or_else(|| "world_dial: missing tiles place".to_owned())?,
    );
    let colours_at = u32::from(
        *table
            .get(2)
            .ok_or_else(|| "world_dial: missing colours place".to_owned())?,
    );
    let ground_at = u32::from(
        *table
            .get(4)
            .ok_or_else(|| "world_dial: missing ground place".to_owned())?,
    );
    let tiles = rom.unpack(0xC30000 | tiles_at)?;
    let order = rom.u8(rom.ver(0xC27321, 0xC27275), LISTED)?;
    let mut joined = Vec::new();
    for n in &order {
        let start = usize::from(*n) * 32;
        let end = start
            .checked_add(32)
            .ok_or_else(|| "world_dial: listed tile overflow".to_owned())?;
        let slice = tiles
            .get(start..end)
            .ok_or_else(|| "world_dial: listed tile out of range".to_owned())?;
        joined.extend_from_slice(slice);
    }
    if let Some(rest) = tiles.get(LISTED * 32..) {
        joined.extend_from_slice(rest);
    }
    pack.raw("dial_sprite_tiles", &pictures::tiles(&joined, 4)?, 64)?;
    pack.raw("dial_colours", &rom.unpack(0xC60000 | colours_at)?, 2)?;
    let ground = rom.unpack(0xC60000 | ground_at)?;
    let ground_cells: Vec<u8> = ground
        .iter()
        .step_by(2)
        .take(GROUND_SIDE * GROUND_SIDE)
        .copied()
        .collect();
    pack.raw("dial_ground", &ground_cells, GROUND_SIDE)?;
    let dots = rom.bytes(0xC6F700, GROUND_TILES * 32)?;
    let mut nibbles = Vec::with_capacity(dots.len() * 2);
    for byte in dots {
        nibbles.push(byte >> 4);
        nibbles.push(byte & 15);
    }
    pack.raw("dial_ground_tiles", &nibbles, 64)?;
    let eras = rom.u16(rom.ver(0xC26C97, 0xC26BEB), 2 * ERAS)?;
    pack.numbers_u16("dial_places", &eras)?;
    let angles = rom.s16(rom.ver(0xC26CB3, 0xC26C07), ERAS)?;
    pack.numbers_i16("dial_angles", &angles)?;
    let needle_at = rom.ver(0xC26F2D, 0xC26E81);
    let mut needle = Vec::with_capacity(3);
    for n in 0..3u32 {
        let pair = rom.s8(needle_at + 2 * n, 2)?;
        let first = i64::from(*pair.first().ok_or("world_dial: short needle")?);
        let second = i64::from(*pair.get(1).ok_or("world_dial: short needle")?);
        needle.push([first, second]);
    }
    pack.records("dial_needle", "bb", &needle)?;
    let at = rom.ver(0xC271DD, 0xC27131);
    let pictures_at = rom.ver(0xC271EB, 0xC2713F);
    let mut signs = Vec::with_capacity(SIGNS * 4);
    for n in 0..SIGNS as u32 {
        signs.extend_from_slice(rom.bytes(at + 2 * n, 2)?);
        signs.extend_from_slice(rom.bytes(pictures_at + 2 * n, 2)?);
    }
    pack.raw("dial_signs", &signs, 4)?;

    let era_tiles = rom.bytes(0xC6F500, 64)?;
    pack.raw("era_map_sprite_tiles", &pictures::tiles(era_tiles, 4)?, 64)?;
    let era_colours = rom.u16(0xC6F540, 16)?;
    pack.numbers_u16("era_map_colours", &era_colours)?;
    let left = rom.s16(0xC6F560, STEPS)?;
    let right = rom.s16(0xC6F5A0, STEPS)?;
    let sizes = left
        .iter()
        .zip(right.iter())
        .map(|(a, b)| [i64::from(*a), i64::from(*b)])
        .collect::<Vec<[i64; 2]>>();
    pack.records("era_map_sizes", "hh", &sizes)?;
    let names = rom.u16(rom.ver(0xC268E4, 0xC26838), WORLDS)?;
    pack.numbers_u16("era_map_name_places", &names)?;
    pack.raw(
        "era_map_names",
        rom.bytes(rom.ver(0xC269F0, 0xC26944), WORLDS)?,
        1,
    )?;
    Ok(())
}

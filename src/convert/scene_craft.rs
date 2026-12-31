//! `scene_craft.py`: the flight under the ground: the glowing rock, the
//! craft's inside and outside, its sparks and its turns.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::cells;
use crate::convert::scene_planes::wider;
use crate::convert::scene_program::{
    dots, part_lists, whole, words, Axis, Program, PART,
};
use crate::convert::CResult;

const ROCK: (u32, u32) = (0x66, 0x69);
const ROCK_MAP: (u32, u32) = (0x69, 0x6C);
const COLOURS: (u32, u32) = (0x6C, 0x6F);
const FAR_COLOURS: (u32, u32) = (0x6F, 0x72);
const CABIN: (u32, u32) = (0x72, 0x75);
const CABIN_LOOKS: (u32, u32) = (0x75, 0x78);
const SIDE: (u32, u32) = (0x78, 0x7B);
const TURNS: (u32, u32) = (0x7B, 0x7E);

const BACKDROP: u16 = 0x6F69;
const ROCK_SIDE: usize = 64;
const SIDE_SIZE: usize = 64;
const CABIN_ROWS: usize = 7;
const HALF_ROW: usize = 16;
const CABIN_FIRST: u16 = 0x90;
const METER: (u16, u16) = (0xB7, 0xC7);
const METER_ROWS: (usize, usize) = (2, 3);
const METER_COLUMN: usize = 22;
const METER_COLUMNS: usize = 3;

const SPARK_TILES: u32 = 0x80E1;
const GLOWS: usize = 4;
const SPARKS: u32 = 0x80E9;
const SPARK_COUNT: usize = 8;
const LISTS: [u32; 3] = [0x8109, 0x8122, 0x819B];
const MOTION: u32 = 0x84F8;

/// The cabin's lower part: rows of tiles to the middle and back again.
fn cabin(looks: &[u8]) -> CResult<Vec<u16>> {
    let mut rows = Vec::new();
    for row in 0..CABIN_ROWS {
        let mut line: Vec<u16> = Vec::with_capacity(HALF_ROW * 2);
        for column in 0..HALF_ROW {
            line.push(CABIN_FIRST + 16 * row as u16 + column as u16);
        }
        let doubled = line.clone();
        line.extend(doubled.into_iter().rev());
        if row == METER_ROWS.0 || row == METER_ROWS.1 {
            let first = if row == METER_ROWS.0 {
                METER.0
            } else {
                METER.1
            };
            for n in 0..METER_COLUMNS {
                if let Some(slot) = line.get_mut(METER_COLUMN + n) {
                    *slot = first + n as u16;
                }
            }
        }
        let looks_row = looks
            .get(32 * row..32 * row + 32)
            .ok_or_else(|| format!("cabin looks row {row} out of range"))?;
        for (tile, look) in line.iter().zip(looks_row.iter()) {
            rows.push(*tile | (u16::from(*look) << 8));
        }
    }
    Ok(rows)
}

/// The craft from the side: lines of 64 dots, as tiles in rows of eight.
fn side_tiles(picture: &[u8]) -> CResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut top = 0usize;
    while top < picture.len() {
        for column in (0..SIDE_SIZE).step_by(8) {
            let first = top + column;
            for line in 0..8 {
                let start = first + line * SIDE_SIZE;
                let slice = picture
                    .get(start..start + 8)
                    .ok_or_else(|| "side picture index out of range".to_owned())?;
                out.extend_from_slice(slice);
            }
        }
        top += 8 * SIDE_SIZE;
    }
    Ok(out)
}

type Motion = (Vec<u8>, Vec<Vec<[i64; 9]>>);

/// How long each picture of the craft's turns shows and which it is; and the
/// pictures, each once.
fn motion(program: &Program<'_>) -> CResult<Motion> {
    let mut at = MOTION;
    let mut steps: Vec<u8> = Vec::new();
    let mut places: Vec<u32> = Vec::new();
    loop {
        let count = *program
            .u8(at, 1)?
            .first()
            .ok_or_else(|| "craft motion byte missing".to_owned())?;
        if count == 0 {
            break;
        }
        let raw_place = *program
            .u16(at + 1, 1)?
            .first()
            .ok_or_else(|| "craft motion place missing".to_owned())?;
        let place = program.own(u32::from(raw_place));
        let index = if let Some(index) = places.iter().position(|known| *known == place) {
            index
        } else {
            places.push(place);
            places.len() - 1
        };
        steps.push(count);
        steps.push(u8::try_from(index).map_err(|_| "too many craft pictures")?);
        at += 3;
    }
    let mut lists = Vec::with_capacity(places.len());
    for place in places {
        lists.push(program.parts(place, Axis::S8, Axis::S8, true, false)?);
    }
    Ok((steps, lists))
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    pack.raw(
        "craft_rock_tiles",
        &program.piece(ROCK.0, Some(ROCK.1))?,
        64,
    )?;
    let rock_map = program.piece(ROCK_MAP.0, Some(ROCK_MAP.1))?;
    pack.numbers_u8(
        "craft_rock_map",
        &wider(&rock_map, ROCK_SIDE, 2, 4, 40)?,
    )?;
    let mut colours: Vec<u16> = Vec::new();
    colours.push(BACKDROP);
    colours.extend(std::iter::repeat_n(0u16, 15));
    colours.extend(words(&program.piece(COLOURS.0, Some(COLOURS.1))?)?);
    let repeated = colours
        .get(0x50..0x70)
        .ok_or_else(|| "craft colours too short".to_owned())?
        .to_vec();
    let mut all_colours = colours;
    all_colours.extend(repeated);
    all_colours.extend(words(&program.plain(32, FAR_COLOURS.0, Some(FAR_COLOURS.1))?)?);
    pack.numbers_u16("craft_colours", &all_colours)?;
    let cabin_piece = whole(&program.piece(CABIN.0, Some(CABIN.1))?, 32);
    pack.raw("craft_cabin_tiles", &dots(&cabin_piece, 4)?, 64)?;
    let looks = program.piece(CABIN_LOOKS.0, Some(CABIN_LOOKS.1))?;
    pack.raw("craft_cabin_map", &cells(&cabin(&looks)?), 6)?;
    let side = program.piece(SIDE.0, Some(SIDE.1))?;
    pack.raw("craft_side_tiles", &side_tiles(&side)?, 64)?;
    let turns_piece = whole(&program.piece(TURNS.0, Some(TURNS.1))?, 32);
    pack.raw("craft_turn_tiles", &dots(&turns_piece, 4)?, 64)?;
    let mut glows: Vec<[i64; 9]> = Vec::with_capacity(GLOWS);
    for n in 0..GLOWS {
        let glow = program.part(
            SPARK_TILES + 2 * n as u32,
            Axis::U8,
            Axis::U8,
            true,
            false,
        )?;
        glows.push([0, 0, glow[2], glow[3], glow[4], glow[5], glow[6], glow[7], glow[8]]);
    }
    pack.records("craft_glows", PART, &glows)?;
    let mut sparks: Vec<[i64; 9]> = Vec::with_capacity(SPARK_COUNT);
    for n in 0..SPARK_COUNT {
        sparks.push(program.part(
            SPARKS + 4 * n as u32,
            Axis::S8,
            Axis::S8,
            true,
            false,
        )?);
    }
    pack.records("craft_sparks", PART, &sparks)?;
    let mut part_lists_all = Vec::with_capacity(LISTS.len());
    for place in LISTS {
        part_lists_all.push(program.parts(place, Axis::S8, Axis::S8, true, false)?);
    }
    part_lists(pack, "craft_parts", &part_lists_all)?;
    let (steps, lists) = motion(&program)?;
    pack.numbers_u8("craft_motion", &steps)?;
    part_lists(pack, "craft_turns", &lists)
}

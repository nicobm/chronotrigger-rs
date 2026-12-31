//! `scene_future.py`: the planet of the future that was refused.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_program::{dots, map_cells, whole, words, Axis, Program, PART};
use crate::convert::CResult;

const LETTERS: (u32, u32) = (0x63, 0x66);
const LIGHTS: (u32, u32) = (0x5D, 0x60);
const TILES: (u32, u32) = (0xCF, 0xCF);
const MAP: (u32, u32) = (0xB1, 0x54);
const COLOURS: (u32, u32) = (0x54, 0x57);
const GOALS: ((u32, u32), (u32, u32)) = ((0x57, 0x5A), (0x5A, 0x5D));
const LETTER_COLOURS: (u32, u32) = (0x60, 0x63);
const LIGHT_PART: u32 = 0x6640;
const TEXT: u32 = 0x6644;
const TEXT_ENDS: u8 = 0x40;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    let letters = program.piece(LETTERS.0, Some(LETTERS.1))?;
    let mut widened = Vec::new();
    for chunk in letters.chunks(16) {
        widened.extend_from_slice(chunk);
        widened.extend_from_slice(&[0u8; 16]);
    }
    pack.raw("scene_letter_pictures", &dots(&widened, 4)?, 64)?;
    let light = whole(&program.piece(LIGHTS.0, Some(LIGHTS.1))?, 32);
    pack.raw("future_light_tiles", &dots(&light, 4)?, 64)?;
    pack.raw(
        "future_tiles",
        &dots(&program.piece(TILES.0, Some(TILES.1))?, 8)?,
        64,
    )?;
    pack.raw(
        "future_map",
        &map_cells(&program.piece(MAP.0, Some(MAP.1))?)?,
        6,
    )?;
    pack.numbers_u16(
        "future_colours",
        &words(&program.piece(COLOURS.0, Some(COLOURS.1))?)?,
    )?;
    let mut goals = words(&program.piece(GOALS.0.0, Some(GOALS.0.1))?)?;
    goals.extend(words(&program.piece(GOALS.1.0, Some(GOALS.1.1))?)?);
    pack.numbers_u16("future_goals", &goals)?;
    pack.numbers_u16(
        "future_letter_colours",
        &words(&program.piece(LETTER_COLOURS.0, Some(LETTER_COLOURS.1))?)?,
    )?;
    let light_part = program.part(LIGHT_PART, Axis::U8, Axis::U8, false, false)?;
    pack.records("future_light", PART, &[light_part])?;
    let mut text = Vec::new();
    let mut at = TEXT;
    loop {
        let byte = program.u8(at, 1)?;
        let value = *byte.first().ok_or_else(|| "future text byte missing".to_owned())?;
        text.push(value);
        at += 1;
        if text.last() == Some(&TEXT_ENDS) {
            break;
        }
    }
    pack.numbers_u8("future_text", &text)
}

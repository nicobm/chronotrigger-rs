//! `btlgfx_windows.py`: what a battle's windows are made of (src/data/btlgfx_windows_tables.h): the font, the tiles of
//! the small sprites, the frames, the words in the windows, the messages.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::{cells, tiles};
use crate::convert::text::texts;
use crate::convert::CResult;

pub const ROWS: usize = 6;
pub const COLUMNS: usize = 32;
pub const COMMON_TILES: usize = 0x200;
pub const MESSAGES: usize = 14;
pub const SPEECHES: usize = 228;
pub const TECHNIQUES: usize = 128;

/// The sprite tiles that every battle has, by the numbers they had.
fn common_tiles(rom: &Cartridge) -> CResult<Vec<u8>> {
    let mut out = vec![0u8; COMMON_TILES * 64];
    for (first, place, count, planes) in [
        (0x00usize, 0xFF9CF0u32, 2usize, 4u32),
        (0x10, 0xFF9D30, 2, 4),
        (0x02, 0xD15E82, 2, 4),
        (0x06, 0xD15EC2, 2, 4),
        (0x190, 0xD14C80, 16, 2),
        (0x1A0, 0xD13900, 64, 4),
    ] {
        let data = rom.bytes(place, count * planes as usize * 8)?;
        let dots = tiles(data, planes)?;
        for n in 0..count {
            let source = dots
                .get(n * 64..n * 64 + 64)
                .ok_or_else(|| "common tile dots are short".to_owned())?;
            let at = (first + n) * 64;
            let target = out
                .get_mut(at..at + 64)
                .ok_or_else(|| "common tile slot out of range".to_owned())?;
            target.copy_from_slice(source);
        }
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "window_frames",
        "message_frame",
        "command_window_frame",
        "battle_text_colours",
        "message_times",
        "message_sounds",
    ]);
    pack.raw(
        "battle_font",
        &tiles(rom.bytes(0xFF8C60, 256 * 16)?, 2)?,
        64,
    )?;
    pack.raw("battle_common_tiles", &common_tiles(rom)?, 64)?;
    pack.raw("battle_text_colours", rom.bytes(0xFF9C68, 16)?, 8)?;

    // ---- the frames, cells of layer 1 ----
    let mut frames = Vec::new();
    for place in [0xD15800u32, 0xD15A50, 0xD15BD0] {
        let words = rom.u16(place, ROWS * COLUMNS)?;
        frames.extend(cells(&words));
    }
    pack.raw("window_frames", &frames, ROWS * COLUMNS * 6)?;
    pack.raw(
        "message_frame",
        &cells(&rom.u16(0xD15D50, 3 * COLUMNS)?),
        COLUMNS * 6,
    )?;
    pack.raw(
        "command_window_frame",
        &cells(&rom.u16(0xD159FC, 6 * 7)?),
        7 * 6,
    )?;

    // ---- the words in them, letters of the battle's font ----
    pack.raw(
        "command_words",
        rom.bytes(rom.ver(0xCCFA41, 0xCCFA5C), 2 * 42)?,
        42,
    )?;
    pack.raw(
        "technique_window_side",
        rom.bytes(rom.ver(0xCCFA95, 0xCCFAB0), 6 * 9)?,
        9,
    )?;
    let headings = rom.bytes(
        rom.ver(0xCCFB4B, 0xCCFB72),
        rom.ver(36usize, 32usize),
    )?;
    let rows: Vec<Vec<u8>> = if rom.jp() {
        // eight letters, and the marks over them
        (0..32).step_by(8).map(|at| headings[at..at + 8].to_vec()).collect()
    } else {
        let first = headings.get(..18).ok_or("headings are short")?.to_vec();
        let rest = headings.get(18..).ok_or("headings are short")?.to_vec();
        vec![first, Vec::new(), rest, Vec::new()]
    };
    let mut joined = Vec::new();
    for row in rows {
        let mut row = row;
        if row.len() < 18 {
            row.resize(18, 0xFF);
        }
        joined.extend_from_slice(&row);
    }
    pack.raw("technique_headings", &joined, 36)?;

    // ---- messages ----
    pack.numbers_u8("message_times", &rom.u8(0xCD019D, 8)?)?;
    pack.numbers_u8("message_sounds", &rom.u8(0xD1EE99, 16)?)?;
    pack.blocks(
        "battle_messages",
        &texts(rom, 0xCEEF11, Some(MESSAGES))?,
    )?;
    pack.blocks(
        "enemy_speeches",
        &texts(rom, rom.ver(0xCCCBC9, 0xCCD000), Some(SPEECHES))?,
    )?;
    pack.blocks(
        "technique_helps",
        &texts(rom, rom.ver(0xCC3A09, 0xCC3800), Some(TECHNIQUES))?,
    )?;
    Ok(())
}

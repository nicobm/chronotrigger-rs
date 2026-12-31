//! `btlgfx_figures.py`: numbers that the figures of a battle go by
//! (`src/data/btlgfx_figures_tables.h`). Their tiles, poses and animations
//! are in `field_figures.rs`.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

const STATE_LOOKS: usize = 16;
const STATE_MARKS: usize = 8;
const TURNS: usize = 32;
const GLOWS: usize = 14;
const MOVES: usize = 26;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "state_looks",
        "state_marks",
        "state_mark_frames",
        "glow_colours",
        "state_figure_colours",
        "pointer_colours",
        "mark_colours",
        "number_colours",
        "panel_colours",
        "hop_ways",
        "number_bounces",
        "fallen_pictures",
        "path_turns",
        "path_looks",
        "enemy_moves",
        "strikes_from_near",
        "speed_steps",
        "walk_pauses",
        "shake_frames",
        "shake_layers",
        "dissolve_fade",
        "dissolve_steps",
        "flash_times",
        "flash_steps",
    ]);

    // ---- states ----
    let rows = rom.u8(rom.ver(0xCC_F77F, 0xCC_F79A), STATE_LOOKS * 4)?;
    pack.raw("state_looks", &rows, 4)?;

    let mark_data = rom.u8(rom.ver(0xCC_F6D4, 0xCC_F6EF), STATE_MARKS * 16)?;
    let mut marks = Vec::with_capacity(STATE_MARKS * 6);
    for chunk in mark_data.as_chunks::<4>().0 {
        marks.extend_from_slice(&mark_bytes(chunk[0], chunk[1], chunk[2], chunk[3]));
    }
    pack.raw("state_marks", &marks, 4 * 6)?;

    pack.numbers_u8(
        "state_mark_frames",
        &rom.u8(rom.ver(0xCC_F5FD, 0xCC_F618), 7)?,
    )?;
    let places = rom.u16(rom.ver(0xCC_F754, 0xCC_F76F), GLOWS)?;
    let mut glow_colours = Vec::with_capacity(places.len() * 62 * 2);
    for place in places {
        glow_colours.extend_from_slice(rom.bytes(0xCE_0100 + u32::from(place), 62 * 2)?);
    }
    pack.raw("glow_colours", &glow_colours, 62 * 2)?;
    pack.numbers_u16(
        "state_figure_colours",
        &rom.u16(rom.ver(0xCC_F77B, 0xCC_F796), 2)?,
    )?;

    // ---- colours ----
    pack.numbers_u16("pointer_colours", &rom.u16(0xD1_5980, 62)?)?;
    let mut mark_colours = rom.bytes(0xD1_38F2, 6)?.to_vec();
    mark_colours.extend_from_slice(rom.bytes(0xD1_38FA, 6)?);
    pack.raw("mark_colours", &mark_colours, 6)?;
    pack.raw("number_colours", rom.bytes(0xD1_4D80, 16)?, 8)?;
    pack.numbers_u16("panel_colours", &rom.u16(0xFF_9E0A, 3)?)?;

    // ---- moves ----
    let across = rom.u8(rom.ver(0xCC_F494, 0xCC_F4AF), TURNS * 8)?;
    let down = rom.u8(rom.ver(0xCC_F594, 0xCC_F5AF), TURNS * 8)?;
    pack.raw("hop_ways", &interleave(&across, &down), 16)?;

    let mut number_bounces = rom.bytes(0xD1_5E10, 56)?.to_vec();
    number_bounces.extend_from_slice(rom.bytes(0xD1_5E49, 56)?);
    pack.raw("number_bounces", &number_bounces, 56)?;
    pack.raw("fallen_pictures", rom.bytes(0xD1_5F42, 28)?, 4)?;

    let ways = rom.u8(rom.ver(0xCC_F414, 0xCC_F42F), TURNS)?;
    let facings = rom.u8(rom.ver(0xCC_F434, 0xCC_F44F), TURNS)?;
    pack.raw("path_turns", &interleave(&ways, &facings), 2)?;

    let squares = rom.s8(rom.ver(0xCC_F454, 0xCC_F46F), TURNS)?;
    let corners = rom.s8(rom.ver(0xCC_F474, 0xCC_F48F), TURNS)?;
    let mut path_looks = Vec::with_capacity(4);
    for n in 0..4 {
        let base = n * 8;
        let mut row = [0i64; 6];
        for k in 0..3 {
            row[k] = i64::from(
                *squares
                    .get(base + k)
                    .ok_or_else(|| "path_looks square out of range".to_owned())?,
            );
            row[3 + k] = i64::from(
                *corners
                    .get(base + k)
                    .ok_or_else(|| "path_looks corner out of range".to_owned())?,
            );
        }
        path_looks.push(row);
    }
    pack.records("path_looks", "6b", &path_looks)?;

    let kinds = rom.u8(rom.ver(0xCC_FB91, 0xCC_FBB4), MOVES)?;
    let routines = rom.u8(rom.ver(0xCC_FBAB, 0xCC_FBCE), MOVES)?;
    pack.raw("enemy_moves", &interleave(&kinds, &routines), 2)?;
    pack.numbers_u8(
        "strikes_from_near",
        &rom.u8(rom.ver(0xCC_F63C, 0xCC_F657), 7)?,
    )?;

    let dots = rom.u8(rom.ver(0xCC_F4BC, 0xCC_F4D7), 8)?;
    let delays = rom.u8(rom.ver(0xCC_F5BC, 0xCC_F5D7), 8)?;
    pack.raw("speed_steps", &interleave(&dots, &delays), 2)?;
    pack.raw(
        "walk_pauses",
        rom.bytes(rom.ver(0xCC_F544, 0xCC_F55F), 16)?,
        4,
    )?;

    // ---- the screen's shakes and flashes, and how an enemy vanishes ----
    pack.raw("shake_frames", rom.bytes(0xD1_F69C, 16)?, 8)?;
    pack.raw("shake_layers", rom.bytes(0xD1_F6AC, 8)?, 4)?;
    pack.raw(
        "dissolve_fade",
        rom.bytes(rom.ver(0xCE_EFE1, 0xCE_EFA5), 9)?,
        9,
    )?;
    pack.numbers_u8(
        "dissolve_steps",
        &rom.u8(rom.ver(0xCE_EFEA, 0xCE_EFAE), 8)?,
    )?;
    pack.raw(
        "flash_times",
        rom.bytes(rom.ver(0xCE_F126, 0xCE_F0EA), 32)?,
        4,
    )?;
    pack.raw(
        "flash_steps",
        rom.bytes(rom.ver(0xCE_F146, 0xCE_F10A), 16)?,
        2,
    )?;

    // ---- what differs between the versions ----
    pack.raw("special_enemies", rom.bytes(0xE1_DE00, 40)?, 4)?;
    pack.numbers_u8("enemy_names_hidden", &rom.u8(0xE1_DE80, 251)?)?;
    Ok(())
}

fn mark_bytes(x: u8, y: u8, tile: u8, attributes: u8) -> [u8; 6] {
    let sx = if x > 127 { i16::from(x) - 256 } else { i16::from(x) } as i8 as u8;
    let sy = if y > 127 { i16::from(y) - 256 } else { i16::from(y) } as i8 as u8;
    let tile_word = u16::from(tile) | (u16::from(attributes & 1) << 8);
    let tile_bytes = tile_word.to_le_bytes();
    [
        sx,
        sy,
        tile_bytes[0],
        tile_bytes[1],
        (attributes >> 1) & 1,
        0,
    ]
}

fn interleave(first: &[u8], second: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(first.len().min(second.len()) * 2);
    for (a, b) in first.iter().zip(second.iter()) {
        out.push(*a);
        out.push(*b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_bytes_packs_signed_coordinates_and_tile_bit() {
        assert_eq!(
            mark_bytes(0xFE, 0x05, 0x34, 0b11),
            [0xFE, 0x05, 0x34, 0x01, 0x01, 0x00]
        );
        assert_eq!(interleave(&[1, 2], &[3, 4]), vec![1, 3, 2, 4]);
    }
}

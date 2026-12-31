//! `field_moving.py`: what moves by itself in a place.

use std::collections::HashSet;

use crate::convert::bytes::{pack_u32s, push_number};
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::tiles;
use crate::convert::CResult;

const SETS: usize = 64;
const TILE_SLOTS: usize = 12;
const COLOUR_SLOTS: usize = 6;
const STEPS: usize = 8;
const NO_TILES: u8 = 0x80;
const PICTURES: i64 = 0x6000;
const GROUND_TILES: i64 = 0x1000;
const IN_ORDER: u8 = 1;
const BY_LIST: u8 = 8;
const COLOUR_SETS: usize = 88;
const AT_REST: usize = 1;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "moving_tile_sheets",
        "moving_tile_sheets.starts",
        "place_moving_tiles",
        "place_moving_colours",
        "moving_colour_pictures",
        "moving_colour_lists",
    ]);

    let mut records = Vec::with_capacity(512);
    for n in 0..512 {
        records.push(rom.bytes(0xF60000 + (n as u32) * 14, 14)?.to_vec());
    }
    let used: HashSet<usize> = records
        .iter()
        .map(|record| usize::from(record[1]))
        .filter(|value| *value != 0xFF)
        .collect();

    // ---- the pictures' two sheets for each tile set ----
    let places = rom.u24(0xF62220, 224)?;
    let mut sheets = Vec::with_capacity(SETS);
    for number in 0..SETS {
        let mut room = vec![0u8; 0x2000];
        let pair = rom.u8(0xF61C00 + (number as u32) * 8 + 6, 2)?;
        for (part, sheet) in pair.into_iter().enumerate() {
            if used.contains(&number) && sheet != 0xFF {
                let data = rom.unpack(places[usize::from(sheet)])?;
                let start = part * 0x1000;
                let end = start + data.len();
                if end > room.len() {
                    room.resize(end, 0);
                }
                room[start..end].copy_from_slice(&data);
            }
        }
        if room.iter().any(|byte| *byte != 0) {
            sheets.push(tiles(&room, 4)?);
        } else {
            sheets.push(Vec::new());
        }
    }
    pack.blocks("moving_tile_sheets", &sheets)?;

    // ---- the tiles ----
    let mut rows: Vec<[i64; 17]> = Vec::with_capacity(SETS * TILE_SLOTS);
    let starts = rom.u16(0xFDF290, SETS)?;
    for number in 0..SETS {
        let mut at = 0xFDF310u32 + u32::from(starts[number]);
        for _ in 0..TILE_SLOTS {
            let pictures = usize::from(rom.u8(at, 1)?[0]);
            at += 1;
            if !used.contains(&number) || pictures == usize::from(NO_TILES) {
                let mut row = [0i64; 17];
                row[0] = 0xFFFF;
                rows.push(row);
                continue;
            }
            let word = i64::from(rom.u16(at, 1)?[0]);
            let times = rom.u8(at + 2, pictures)?;
            let shown = rom.u16(at + 2 + pictures as u32, pictures)?;
            at += 2 + (pictures as u32) * 3;
            let again = STEPS / pictures;
            let mut row = [0i64; 17];
            row[0] = (word - GROUND_TILES) >> 4;
            let mut index = 1usize;
            for _ in 0..again {
                for time in &times {
                    row[index] = i64::from(*time) << 2;
                    index += 1;
                }
            }
            for _ in 0..again {
                for address in &shown {
                    row[index] = (i64::from(*address) - PICTURES) >> 5;
                    index += 1;
                }
            }
            if index != 17 {
                return Err(format!(
                    "moving tile set {number}: {} pictures do not fill eight steps",
                    pictures
                ));
            }
            rows.push(row);
        }
    }
    let mut moving = Vec::with_capacity(rows.len() * 34);
    for row in &rows {
        for value in row {
            push_number(&mut moving, "u16", *value)?;
        }
    }
    pack.raw("place_moving_tiles", &moving, TILE_SLOTS * 34)?;

    // ---- the colours ----
    let mut rows: Vec<[i64; 7]> = Vec::new();
    let mut pictures: Vec<u16> = Vec::new();
    let mut lists: Vec<u8> = Vec::new();
    let starts = rom.u16(0xFDF9C7, COLOUR_SETS)?;
    for number in 0..COLOUR_SETS {
        let mut at = 0xFDFA77u32 + u32::from(starts[number]);
        for _ in 0..COLOUR_SLOTS {
            let head = rom.u8(at, 4)?;
            let (kind, first, count, frames) = (head[0], head[1], head[2], head[3]);
            if kind < 0x10 {
                at += 1;
                rows.push([0; 7]);
                continue;
            }
            at += 4;
            let steps = (kind & 15) + 1;
            let kind = kind >> 4;
            let mut shown = 0usize;
            let mut order = 0usize;
            if kind == IN_ORDER || kind == BY_LIST {
                let source = 0xF60000 | u32::from(rom.u16(at, 1)?[0]);
                let mut needed = usize::from(steps);
                at += 3;
                if kind == BY_LIST {
                    let listed = rom.u8(at, usize::from(steps))?;
                    at += u32::from(steps);
                    order = lists.len();
                    let max = listed.iter().copied().max().unwrap_or(0);
                    needed = usize::from(max) + 1;
                    lists.extend_from_slice(&listed);
                }
                shown = pictures.len();
                let values = rom.u16(source, needed * usize::from(count))?;
                pictures.extend_from_slice(&values);
            }
            rows.push([
                i64::from(kind),
                i64::from(steps),
                i64::from(first),
                i64::from(count),
                i64::from(frames),
                shown as i64,
                order as i64,
            ]);
        }
    }
    rows.extend(std::iter::repeat_n([0i64; 7], COLOUR_SLOTS * AT_REST));
    let mut colours = Vec::with_capacity(rows.len() * 10);
    for row in &rows {
        push_number(&mut colours, "u8", row[0])?;
        push_number(&mut colours, "u8", row[1])?;
        push_number(&mut colours, "u8", row[2])?;
        push_number(&mut colours, "u8", row[3])?;
        push_number(&mut colours, "u8", row[4])?;
        colours.push(0);
        push_number(&mut colours, "u16", row[5])?;
        push_number(&mut colours, "u16", row[6])?;
    }
    pack.raw("place_moving_colours", &colours, COLOUR_SLOTS * 10)?;
    pack.numbers_u16("moving_colour_pictures", &pictures)?;
    pack.numbers_u8("moving_colour_lists", &lists)?;
    let _ = pack_u32s;
    Ok(())
}

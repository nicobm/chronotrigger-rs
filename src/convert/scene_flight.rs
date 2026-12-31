//! `scene_flight.py`: the ending flight: the lands under it by night and by
//! day, the moon over the clouds, balloons, fireworks and the flyer, the
//! names, and the falling star of the last picture.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_planes::wider;
use crate::convert::scene_program::{
    dots, map_cells, part_lists, whole, words, Axis, Program, PART,
};
use crate::convert::scene_quilt::{lowered, pack_strip, quilt, share_strip};
use crate::convert::scene_race::strip;
use crate::convert::CResult;

const LAND: (u32, u32) = (0x7E, 0x81);
const NIGHT_MAPS: ((u32, u32), (u32, u32)) = ((0x81, 0x84), (0xD2, 0xD2));
const DAY_MAP: (u32, u32) = (0x84, 0x87);
const NIGHT_COLOURS: (u32, u32) = (0x96, 0x9C);
const DAY_COLOURS: [(u32, u32); 3] = [(0x99, 0x9F), (0x9C, 0xA2), (0x9F, 0xA5)];
const SPRITE_COLOURS: (u32, u32) = (0x90, 0x96);
const MORE_COLOURS: (u32, u32) = (0x8A, 0x8D);
const SIDE: usize = 64;
const LARGER: usize = 4;
const FIREWORKS: (u32, u32) = (0x87, 0x8A);
const FIREWORK_MOTIONS: u32 = 0x9C4E;
const MOTIONS: usize = 5;
const PAUSE: u32 = 0xA60A;
const BALLOONS: (u32, u32) = (0xBD, 0xBD);
const BALLOON_ORDER: (u32, u32) = (0xB4, 0x90);
const READY: u32 = 0x9D25;
const READY_PICTURES: usize = 4;
const READY_TILES: u16 = 0xD800;
const FLYER: (u32, u32) = (0xD8, 0xD8);
const FLYER_COLOURS: (u32, u32) = (0xA5, 0xAB);
const LINE: usize = 64;
const LARGE_LINES: usize = 32;
const SMALL_LINES: usize = 16;
const SMALL_PICTURES: usize = 17;
const MOON: (u32, u32) = (0xB7, 0xB7);
const MOON_MAP: (u32, u32) = (0xBA, 0xBA);
const CLOUDS: (u32, u32) = (0xC6, 0xC6);
const CLOUD_MAPS: ((u32, u32), (u32, u32)) = ((0xC9, 0xC9), (0xCC, 0xCC));
const CLOUD_COLOURS: (u32, u32) = (0x93, 0x99);
const CLOUD_CELLS: usize = 32;
const CLOUD_ROWS: (usize, usize) = (4, 6);
const CLOUDS_LONG: usize = 1024;
const CLOUD_LINES: usize = 16;
const CLOUD_PALETTES: (u8, u8) = (1, 2);
const SKY_FROM: u16 = 42;
const STAR_DUST: (u32, u32) = (0xC0, 0xC0);
const STAR_COLOURS: (u32, u32) = (0xA2, 0xA8);
const DUST_COLOURS: (u32, u32) = (0xAB, 0xB1);
const STAR: u32 = 0xA1E2;
const NAMES: u32 = 0xA651;
const NAMES_END: u32 = 0xAB1A;

/// The flyer from above and in seventeen steps of a half turn, all 32 dots
/// wide: tiles in rows of sixteen, a picture beside the other.
fn flyer_tiles(picture: &[u8]) -> CResult<Vec<u8>> {
    let mut rows: Vec<Vec<u8>> = Vec::new();
    let mut at = 0usize;
    let groups = [
        (LARGE_LINES, 1usize),
        (SMALL_LINES, 4),
        (SMALL_LINES, 4),
        (SMALL_LINES, 4),
        (SMALL_LINES, 4),
        (SMALL_LINES, 1),
    ];
    for (lines, pictures) in groups {
        for line in 0..lines {
            let mut row = Vec::with_capacity(128);
            for n in 0..pictures {
                let start = at + (n * lines + line) * LINE;
                if start < picture.len() {
                    let end = (start + 32).min(picture.len());
                    row.extend_from_slice(&picture[start..end]);
                }
            }
            if row.len() > 128 {
                return Err("flyer row too long".to_owned());
            }
            row.resize(128, 0);
            rows.push(row);
        }
        at += pictures * lines * LINE;
    }
    let mut out = Vec::new();
    for top in (0..rows.len()).step_by(8) {
        for column in (0..128).step_by(8) {
            for line in 0..8 {
                let row = rows
                    .get(top + line)
                    .ok_or_else(|| "flyer row missing".to_owned())?;
                let slice = row
                    .get(column..column + 8)
                    .ok_or_else(|| "flyer column missing".to_owned())?;
                out.extend_from_slice(slice);
            }
        }
    }
    Ok(out)
}

type Firework = (Vec<u8>, Vec<u16>, Vec<Vec<[i64; 9]>>);

/// Motions, each a list of frames and pictures; the pictures; the motion
/// that is nothing but a pause comes last.
fn fireworks(program: &Program<'_>) -> CResult<Firework> {
    let mut steps: Vec<u8> = Vec::new();
    let mut starts: Vec<u16> = vec![0];
    let mut places: Vec<u32> = Vec::new();
    let mut motions: Vec<u32> = Vec::new();
    for place in program.u16(FIREWORK_MOTIONS, MOTIONS)? {
        motions.push(program.own(u32::from(place)));
    }
    motions.push(PAUSE);
    for place in motions {
        let mut at = place + 2;
        loop {
            let count = *program
                .u8(at, 1)?
                .first()
                .ok_or_else(|| "firework step missing".to_owned())?;
            if count == 0 {
                break;
            }
            let raw_picture = *program
                .u16(at + 1, 1)?
                .first()
                .ok_or_else(|| "firework picture missing".to_owned())?;
            let picture = program.own(u32::from(raw_picture));
            let index = if let Some(index) = places.iter().position(|known| *known == picture) {
                index
            } else {
                places.push(picture);
                places.len() - 1
            };
            steps.push(count);
            steps.push(u8::try_from(index).map_err(|_| "too many firework pictures")?);
            at += 3;
        }
        starts.push(
            u16::try_from(steps.len() / 2).map_err(|_| "too many firework steps".to_owned())?,
        );
    }
    let mut lists = Vec::with_capacity(places.len());
    for place in places {
        lists.push(program.parts(place, Axis::S8, Axis::S8, false, true)?);
    }
    Ok((steps, starts, lists))
}

fn wide_clouds(program: &Program<'_>, pack: &mut Pack) -> CResult<()> {
    let tiles = dots(&program.piece(CLOUDS.0, Some(CLOUDS.1))?, 4)?;
    let colours = words(&program.plain(96, CLOUD_COLOURS.0, Some(CLOUD_COLOURS.1))?)?;
    let near_rows: Vec<usize> = (0..CLOUD_ROWS.0).collect();
    let far_rows: Vec<usize> = (0..CLOUD_ROWS.1).collect();
    let near = strip(
        &words(&program.piece(CLOUD_MAPS.0.0, Some(CLOUD_MAPS.0.1))?)?,
        &near_rows,
        &tiles,
        CLOUD_LINES,
    )?;
    let far = strip(
        &words(&program.piece(CLOUD_MAPS.1.0, Some(CLOUD_MAPS.1.1))?)?,
        &far_rows,
        &tiles,
        CLOUD_LINES,
    )?;
    let skies: Vec<u16> = far
        .iter()
        .map(|row| {
            let first = row.first().copied().unwrap_or(SKY_FROM);
            if !row.is_empty() && row.iter().all(|value| *value == first) {
                first
            } else {
                SKY_FROM
            }
        })
        .collect();
    let columns = 8 * CLOUD_CELLS;
    let mut heads: Vec<usize> = Vec::with_capacity(columns);
    for x in 0..columns {
        let mut found = None;
        for (y, row) in far.iter().enumerate() {
            let value = *row
                .get(x)
                .ok_or_else(|| "cloud column out of range".to_owned())?;
            if value < SKY_FROM {
                found = Some(y);
                break;
            }
        }
        heads.push(found.ok_or_else(|| "cloud sky head not found".to_owned())?);
    }
    let colour_of = |dot: u16| -> CResult<Option<u16>> {
        if dot == 0 {
            Ok(None)
        } else {
            colours
                .get(usize::from(dot))
                .copied()
                .map(Some)
                .ok_or_else(|| format!("cloud colour {dot} out of range"))
        }
    };
    let far_at = |x: usize, height: i64| -> CResult<Vec<u16>> {
        let mut out = Vec::with_capacity(far.len());
        for y in 0..far.len() {
            let shifted = y as i64 - height;
            let head = *heads
                .get(x)
                .ok_or_else(|| "cloud head column out of range".to_owned())?;
            if shifted < head as i64 {
                let sky = *skies
                    .get(y)
                    .ok_or_else(|| "cloud sky row missing".to_owned())?;
                out.push(sky);
            } else {
                let row_index = usize::try_from(shifted)
                    .map_err(|_| "cloud shifted row out of range".to_owned())?;
                let row = far
                    .get(row_index)
                    .ok_or_else(|| "cloud shifted row out of range".to_owned())?;
                let value = *row
                    .get(x)
                    .ok_or_else(|| "cloud shifted column out of range".to_owned())?;
                out.push(value);
            }
        }
        Ok(out)
    };
    let heights_even: Vec<i64> = (0..14).step_by(2).map(|value| value as i64).collect();
    let near_quilt = quilt(
        lowered(&near),
        4 * CLOUD_CELLS,
        &colour_of,
        CLOUDS_LONG,
        20,
        (24, 70),
        &heights_even,
        &[],
        60,
        2,
        40,
    )?;
    pack_strip(
        pack,
        "cloud_wide_map",
        &near_quilt,
        CLOUD_PALETTES.0,
        CLOUD_LINES as u16,
    )?;
    let heights_nine: Vec<i64> = (0..9).map(|value| value as i64).collect();
    let far_quilt = quilt(
        far_at,
        2 * CLOUD_CELLS,
        &colour_of,
        CLOUDS_LONG,
        14,
        (14, 44),
        &heights_nine,
        &[],
        60,
        2,
        20,
    )?;
    pack_strip(
        pack,
        "cloud_wide_far_map",
        &far_quilt,
        CLOUD_PALETTES.1,
        CLOUD_LINES as u16,
    )
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    pack.raw(
        "flight_land_tiles",
        &program.piece(LAND.0, Some(LAND.1))?,
        64,
    )?;
    let mut night_map = Vec::new();
    night_map.extend(program.piece(NIGHT_MAPS.0.0, Some(NIGHT_MAPS.0.1))?);
    night_map.extend(program.piece(NIGHT_MAPS.1.0, Some(NIGHT_MAPS.1.1))?);
    pack.raw("flight_night_map", &night_map, 1)?;
    pack.share(&["flight_day_map"]);
    if !rom.jp() {
        let day = program.piece(DAY_MAP.0, Some(DAY_MAP.1))?;
        pack.numbers_u8(
            "flight_day_map",
            &wider(&day, SIDE, LARGER, 2, 60)?,
        )?;
    }
    pack.numbers_u16(
        "flight_night_colours",
        &words(&program.plain(256, NIGHT_COLOURS.0, Some(NIGHT_COLOURS.1))?)?,
    )?;
    let mut day_colours = Vec::new();
    for colour in DAY_COLOURS {
        day_colours.extend(words(&program.plain(256, colour.0, Some(colour.1))?)?);
    }
    pack.numbers_u16("flight_day_colours", &day_colours)?;
    pack.numbers_u16(
        "flight_sprite_colours",
        &words(&program.plain(64, SPRITE_COLOURS.0, Some(SPRITE_COLOURS.1))?)?,
    )?;
    pack.numbers_u16(
        "flight_more_colours",
        &words(&program.piece(MORE_COLOURS.0, Some(MORE_COLOURS.1))?)?,
    )?;

    pack.raw(
        "firework_tiles",
        &dots(&program.piece(FIREWORKS.0, Some(FIREWORKS.1))?, 4)?,
        64,
    )?;
    let (steps, starts, lists) = fireworks(&program)?;
    pack.numbers_u8("firework_steps", &steps)?;
    pack.numbers_u16("firework_motions", &starts)?;
    part_lists(pack, "firework_parts", &lists)?;

    let balloons_piece = program.piece(BALLOONS.0, Some(BALLOONS.1))?;
    let balloon_tiles = dots(&whole(&balloons_piece, 32), 4)?;
    let order_piece = program.piece(BALLOON_ORDER.0, Some(BALLOON_ORDER.1))?;
    let mut ordered = Vec::with_capacity(order_piece.len() * 64);
    for tile in &order_piece {
        let start = usize::from(*tile) * 64;
        let mut one = [0u8; 64];
        if start < balloon_tiles.len() {
            let end = (start + 64).min(balloon_tiles.len());
            one[..end - start].copy_from_slice(&balloon_tiles[start..end]);
        }
        ordered.extend_from_slice(&one);
    }
    let mut ready: Vec<Vec<u16>> = Vec::with_capacity(READY_PICTURES);
    for n in 0..READY_PICTURES {
        ready.push(program.u16(READY + 8 * n as u32, 4)?);
    }
    pack.raw("ready_tiles", &ordered, 64)?;
    let mut ready_starts: Vec<u16> = Vec::with_capacity(ready.len() + 1);
    for entry in &ready {
        let tile = *entry.first().ok_or_else(|| "ready entry missing".to_owned())?;
        let offset = (i64::from(tile) - i64::from(READY_TILES)).div_euclid(32);
        ready_starts.push(u16::try_from(offset).map_err(|_| "ready tile offset out of range")?);
    }
    ready_starts.push(
        u16::try_from(order_piece.len()).map_err(|_| "too many ready tiles".to_owned())?,
    );
    pack.numbers_u16("ready_tile_starts", &ready_starts)?;
    let mut ready_sizes: Vec<u16> = Vec::new();
    for entry in &ready {
        if entry.len() < 4 {
            return Err("ready entry too short".to_owned());
        }
        ready_sizes.push(entry[2]);
        ready_sizes.push(entry[3]);
    }
    pack.numbers_u16("ready_sizes", &ready_sizes)?;
    let mut ready_lists = Vec::new();
    for entry in &ready {
        let place = *entry.get(1).ok_or_else(|| "ready place missing".to_owned())?;
        ready_lists.push(program.parts(
            program.own(u32::from(place)),
            Axis::U8,
            Axis::U8,
            false,
            true,
        )?);
    }
    part_lists(pack, "ready_parts", &ready_lists)?;

    let flyer_piece = program.piece(FLYER.0, Some(FLYER.1))?;
    pack.raw("flyer_tiles", &flyer_tiles(&flyer_piece)?, 64)?;
    pack.numbers_u16(
        "flyer_colours",
        &words(&program.plain(32, FLYER_COLOURS.0, Some(FLYER_COLOURS.1))?)?,
    )?;

    let mut moon = Vec::new();
    for byte in program.piece(MOON.0, Some(MOON.1))? {
        moon.push(byte & 15);
        moon.push(byte >> 4);
    }
    pack.raw("moon_tiles", &whole(&moon, 64), 64)?;
    pack.raw("moon_map", &program.piece(MOON_MAP.0, Some(MOON_MAP.1))?, 1)?;
    let cloud_tiles = dots(&program.piece(CLOUDS.0, Some(CLOUDS.1))?, 4)?;
    pack.raw("cloud_tiles", &cloud_tiles, 64)?;
    pack.raw(
        "cloud_map",
        &map_cells(&program.piece(CLOUD_MAPS.0.0, Some(CLOUD_MAPS.0.1))?)?,
        6,
    )?;
    pack.raw(
        "cloud_far_map",
        &map_cells(&program.piece(CLOUD_MAPS.1.0, Some(CLOUD_MAPS.1.1))?)?,
        6,
    )?;
    share_strip(pack, "cloud_wide_map")?;
    share_strip(pack, "cloud_wide_far_map")?;
    if !rom.jp() {
        wide_clouds(&program, pack)?;
    }
    pack.numbers_u16(
        "cloud_colours",
        &words(&program.plain(96, CLOUD_COLOURS.0, Some(CLOUD_COLOURS.1))?)?,
    )?;

    let dust = program.piece(STAR_DUST.0, Some(STAR_DUST.1))?;
    let mut widened = Vec::new();
    for chunk in dust.chunks(16) {
        widened.extend_from_slice(chunk);
        widened.extend_from_slice(&[0u8; 16]);
    }
    pack.raw("star_dust_tiles", &dots(&widened, 4)?, 64)?;
    pack.numbers_u16(
        "falling_star_colours",
        &words(&program.plain(32, STAR_COLOURS.0, Some(STAR_COLOURS.1))?)?,
    )?;
    pack.numbers_u16(
        "star_dust_colours",
        &words(&program.plain(32, DUST_COLOURS.0, Some(DUST_COLOURS.1))?)?,
    )?;
    let falling_star = program.parts(STAR, Axis::S8, Axis::S8, true, false)?;
    pack.records("falling_star", PART, &falling_star)?;
    pack.numbers_u8(
        "flight_names",
        &program.u8(NAMES, (NAMES_END - NAMES) as usize)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flyer_tiles_are_whole_tiles() {
        let picture = vec![1u8; 17 * 32 * 64];
        let out = flyer_tiles(&picture).expect("flyer");
        assert_eq!(out.len() % 64, 0);
        assert_eq!(out.len(), 14 * 16 * 64);
    }
}

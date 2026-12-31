//! `scene_race.py`: the bike race: the bikes from all sides, the road and the
//! land round it, what stands on the horizon, and the gauges.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::cells;
use crate::convert::scene_planes::{panorama, world};
use crate::convert::scene_program::{dots, whole, words, Axis, Program, PART};
use crate::convert::scene_quilt::{lowered, pack_strip, quilt, share_strip};
use crate::convert::scene_race_land::wide_land;
use crate::convert::CResult;

const BIKES: u32 = 0x06;
const WHEELS: u32 = 0x09;
const RIVAL: u32 = 0x0C;
const COLOURS: u32 = 0x0F;
const SPRITES: u32 = 0x12;
const LAND: u32 = 0x15;
const LAND_MAPS: [u32; 2] = [0x18, 0x1B];
const CITY: u32 = 0x1E;
const SKY: u32 = 0x21;
const MOUNTAINS: u32 = 0x24;
const SMALL_TILES: u32 = 0x27;
const LARGE_TILES: u32 = 0x2A;
const LAND_WIDE: usize = 64;
const LAND_HIGH: usize = 128;
const NO_ROAD_FROM: usize = 64;
const WORLD: usize = 512;
const PLAIN_SIDE: usize = 2;
const PLAIN_TRIES: usize = 40;

const LINE: usize = 64;
const SIDE: usize = 32;
const AT_BIKES: usize = 0x0A00;
const AT_SECOND: usize = 0x3800;
const AT_RIVAL: usize = 0x8A00;
const SECOND_WHEELS: [(u32, u32); 5] = [
    (0, 0x3808),
    (0, 0x3E08),
    (1, 0x4408),
    (2, 0x4C0C),
    (3, 0x520C),
];
const MIRRORS: [(u32, u32, u32); 4] = [
    (0x0A00, 0x5A00, 3),
    (0x2C00, 0x6C00, 2),
    (0x3800, 0x7800, 3),
    (0x8A00, 0xAE00, 4),
];
const RIVAL_SIDE: usize = 24;
const MOST_LINES: usize = 28;
const PLAYER_PICTURES: u32 = 0x528B;
const PLAYER_SIZES: u32 = 0x52EB;
const RIVAL_PICTURES: u32 = 0x51B1;
const WAYS: usize = 8;

const STRIP: usize = 32;
const LONG: usize = 256;
const CITY_ROWS: [usize; 2] = [1, 2];
const MOUNTAIN_ROWS: [usize; 3] = [0, 1, 2];
const SKY_ROWS: usize = 12;
const CLOUD_ROWS: usize = 5;
const PLAIN_COLUMNS: usize = 6;
const BLOCK: usize = 16;
const CITY_FITS: i64 = 170;
const MOUNTAINS_FIT: i64 = 170;
const CLOUDS_FIT: i64 = 215;
const CITY_SELDOM: [(i64, i64, i64); 2] = [(44, 66, 330), (90, 100, 170)];
const SKY_SELDOM: [(i64, i64, i64); 2] = [(0, 46, 760), (82, 98, 310)];
const SKY_MOVES: usize = 26;
const SKY_STAYS: usize = 44;

const LARGE: u32 = 0x5395;
const SMALL: u32 = 0x53AE;
const BOOSTS: [u32; 2] = [0x5385, 0x5389];
const MARKERS: [u32; 2] = [0x5391, 0x538D];
const STEER: [u32; 2] = [0x4319, 0x4329];
const EQUAL_DIGITS: u32 = 0x4772;
const EQUAL_DIGITS_COUNT: usize = 11;

fn copy_into(room: &mut [u8], at: usize, data: &[u8]) -> CResult<()> {
    let end = at
        .checked_add(data.len())
        .ok_or_else(|| "bike room offset overflow".to_owned())?;
    let slot = room
        .get_mut(at..end)
        .ok_or_else(|| "bike room index out of range".to_owned())?;
    slot.copy_from_slice(data);
    Ok(())
}

/// All pictures of the bikes with their second wheels, a place a dot.
fn bike_lines(program: &Program<'_>) -> CResult<Vec<u8>> {
    let mut room = vec![0u8; 0x10000];
    let bikes = program.piece(BIKES, None)?;
    let wheels = program.piece(WHEELS, None)?;
    let rival = program.piece(RIVAL, None)?;
    copy_into(&mut room, AT_BIKES, &bikes)?;
    copy_into(&mut room, AT_SECOND, &bikes)?;
    copy_into(&mut room, AT_RIVAL, &rival)?;
    for (tile, to) in SECOND_WHEELS {
        for line in 0..8usize {
            let to = to as usize + LINE * line;
            let from = 64 * tile as usize + 8 * line;
            let slice = wheels
                .get(from..from + 8)
                .ok_or_else(|| "bike wheels index out of range".to_owned())?;
            copy_into(&mut room, to, slice)?;
        }
    }
    Ok(room)
}

/// One of them as a square of SIDE dots, in its middle.
fn picture(room: &[u8], place: u32, lines: i64, wide: usize) -> CResult<Vec<Vec<u8>>> {
    let mut place = u64::from(place);
    let mut mirrored = false;
    for (source, copy, count) in MIRRORS {
        let start = u64::from(copy);
        let end = start + u64::from(count) * 24 * LINE as u64;
        if place >= start && place < end {
            place = place - start + u64::from(source);
            mirrored = true;
        }
    }
    let place = usize::try_from(place).map_err(|_| "bike picture place out of range")?;
    let mut rows = Vec::with_capacity(SIDE);
    for line in 0..SIDE {
        let row: Vec<u8> = if (line as i64) < lines {
            let start = place + LINE * line;
            if start <= room.len() {
                let end = (start + wide).min(room.len());
                room[start..end].to_vec()
            } else {
                Vec::new()
            }
        } else {
            vec![0u8; wide]
        };
        let row: Vec<u8> = if mirrored {
            row.into_iter().rev().collect()
        } else {
            row
        };
        let beside = (SIDE - wide) / 2;
        let mut out = vec![0u8; beside];
        out.extend(row);
        out.extend(std::iter::repeat_n(0u8, beside));
        rows.push(out);
    }
    Ok(rows)
}

/// Squares of SIDE dots as tiles, BLOCK in a row.
fn sheet(pictures: &[Vec<Vec<u8>>]) -> CResult<Vec<u8>> {
    let a_row = BLOCK * 8 / SIDE;
    let blank = vec![vec![0u8; SIDE]; SIDE];
    let mut out = Vec::new();
    let mut first = 0usize;
    while first < pictures.len() {
        let mut these: Vec<&Vec<Vec<u8>>> = Vec::with_capacity(a_row);
        for index in 0..a_row {
            if let Some(one) = pictures.get(first + index) {
                these.push(one);
            } else {
                these.push(&blank);
            }
        }
        let mut combined: Vec<Vec<u8>> = Vec::with_capacity(SIDE);
        for line in 0..SIDE {
            let mut row = Vec::new();
            for one in &these {
                let one_row = one
                    .get(line)
                    .ok_or_else(|| "sheet picture row missing".to_owned())?;
                row.extend_from_slice(one_row);
            }
            combined.push(row);
        }
        out.extend(block(&combined)?);
        first += a_row;
    }
    Ok(out)
}

/// Rows of dots, as many as a row of tiles has, as tiles.
fn block(rows: &[Vec<u8>]) -> CResult<Vec<u8>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let width = rows[0].len();
    if !rows.len().is_multiple_of(8) || !width.is_multiple_of(8) {
        return Err("block is not whole tiles".to_owned());
    }
    let mut out = Vec::new();
    for top in (0..rows.len()).step_by(8) {
        for column in (0..width).step_by(8) {
            for line in 0..8 {
                let row = rows
                    .get(top + line)
                    .ok_or_else(|| "block row missing".to_owned())?;
                let slice = row
                    .get(column..column + 8)
                    .ok_or_else(|| "block column missing".to_owned())?;
                out.extend_from_slice(slice);
            }
        }
    }
    Ok(out)
}

fn bikes(program: &Program<'_>, pack: &mut Pack) -> CResult<()> {
    let room = bike_lines(program)?;
    let mut pictures: Vec<Vec<Vec<u8>>> = Vec::new();
    let sizes = program.u16(PLAYER_SIZES, WAYS)?;
    let player_places = program.u16(PLAYER_PICTURES, 6 * WAYS)?;
    let rival_places = program.u16(RIVAL_PICTURES, 2 * WAYS)?;
    let groups: [(&str, &[u16], usize, bool); 2] = [
        ("player", &player_places, SIDE, false),
        ("rival", &rival_places, RIVAL_SIDE, true),
    ];
    for (name, places, wide, is_rival) in groups {
        let mut which: Vec<u8> = Vec::new();
        for (number, place) in places.iter().enumerate() {
            let lines: i64 = if is_rival {
                24
            } else {
                let size = i64::from(
                    *sizes
                        .get(number % WAYS)
                        .ok_or_else(|| "player size missing".to_owned())?,
                );
                (size + LINE as i64 - 1) / LINE as i64
            };
            let one = picture(&room, u32::from(*place), lines, wide)?;
            let index = if let Some(index) = pictures.iter().position(|known| *known == one) {
                index
            } else {
                pictures.push(one);
                pictures.len() - 1
            };
            which.push(u8::try_from(index).map_err(|_| "too many bike pictures")?);
        }
        pack.numbers_u8(&format!("race_{name}_pictures"), &which)?;
    }
    pack.raw("race_bike_tiles", &sheet(&pictures)?, 64)
}

/// A layer's rows of cells as rows of dots, each the number of its colour,
/// 0 for none.
pub(crate) fn strip(
    cells_: &[u16],
    rows: &[usize],
    tiles: &[u8],
    palette: usize,
) -> CResult<Vec<Vec<u16>>> {
    let mut out = Vec::new();
    for &row_index in rows {
        let start = STRIP * row_index;
        let cells_slice = cells_
            .get(start..start + STRIP)
            .ok_or_else(|| "strip map row out of range".to_owned())?;
        for line in 0..8usize {
            let mut here: Vec<u16> = Vec::with_capacity(STRIP * 8);
            for cell in cells_slice {
                let cell = *cell;
                let at = 64 * usize::from(cell & 0x3FF)
                    + 8 * if cell & 0x8000 != 0 { 7 - line } else { line };
                let eight = tiles
                    .get(at..at + 8)
                    .ok_or_else(|| "strip tile index out of range".to_owned())?;
                let first = i64::from((cell >> 10) & 7) * palette as i64;
                let dots: Vec<u8> = if cell & 0x4000 != 0 {
                    eight.iter().rev().copied().collect()
                } else {
                    eight.to_vec()
                };
                for dot in dots {
                    let value = if dot == 0 {
                        0
                    } else {
                        first + i64::from(dot)
                    };
                    here.push(
                        u16::try_from(value)
                            .map_err(|_| "strip colour out of range".to_owned())?,
                    );
                }
            }
            out.push(here);
        }
    }
    Ok(out)
}

/// A strip that is LONG cells long, by the numbers of the cells' columns in
/// the old one.
fn longer(rows: &[Vec<u16>], colours: &[u16], most: i64) -> CResult<Vec<usize>> {
    let edge = |column: usize| -> CResult<Vec<Option<u16>>> {
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let dot = *row
                .get(column)
                .ok_or_else(|| "longer column out of range".to_owned())?;
            if dot == 0 {
                out.push(None);
            } else {
                let colour = colours
                    .get(usize::from(dot))
                    .copied()
                    .ok_or_else(|| format!("race colour {dot} out of range"))?;
                out.push(Some(colour));
            }
        }
        Ok(out)
    };
    let mut columns = Vec::with_capacity(STRIP);
    for n in 0..STRIP {
        columns.push((edge(8 * n)?, edge(8 * n + 7)?));
    }
    let found = panorama(&columns, LONG, most)?;
    let mut out: Vec<usize> = (0..STRIP).collect();
    out.extend_from_slice(
        found
            .get(STRIP..)
            .ok_or_else(|| "panorama is too short".to_owned())?,
    );
    Ok(out)
}

fn horizon_tiles(program: &Program<'_>) -> CResult<(Vec<u8>, Vec<u8>)> {
    let small = program.piece(SMALL_TILES, None)?;
    let large = program.piece(LARGE_TILES, None)?;
    if small.len() > BLOCK * 32 {
        return Err("race small tiles are too long".to_owned());
    }
    let mut combined = small.clone();
    combined.extend(std::iter::repeat_n(0u8, BLOCK * 32 - small.len()));
    combined.extend_from_slice(&large);
    let tiles = dots(&whole(&combined, 32), 4)?;
    let mut widened = Vec::new();
    for at in (0..small.len()).step_by(16) {
        let end = (at + 16).min(small.len());
        widened.extend_from_slice(&small[at..end]);
        widened.extend_from_slice(&[0u8; 16]);
    }
    let few = dots(&widened, 4)?;
    Ok((tiles, few))
}

fn horizon(program: &Program<'_>, pack: &mut Pack, colours: &[u16]) -> CResult<()> {
    let (tiles, few) = horizon_tiles(program)?;
    let city = strip(
        &words(&program.piece(CITY, None)?)?,
        &CITY_ROWS,
        &tiles,
        16,
    )?;
    let order = longer(&city, colours, CITY_FITS)?;
    let mut city_bytes: Vec<Vec<u8>> = Vec::with_capacity(city.len());
    for row in &city {
        let mut out = Vec::with_capacity(order.len() * 8);
        for &n in &order {
            let slice = row
                .get(n * 8..n * 8 + 8)
                .ok_or_else(|| "race city column out of range".to_owned())?;
            for &dot in slice {
                out.push(u8::try_from(dot).map_err(|_| "race city colour out of range")?);
            }
        }
        city_bytes.push(out);
    }
    let mut city_tiles = Vec::new();
    for at in (0..8 * LONG).step_by(8 * BLOCK) {
        let mut chunk = Vec::new();
        for row in &city_bytes {
            let slice = row
                .get(at..at + 8 * BLOCK)
                .ok_or_else(|| "race city chunk out of range".to_owned())?;
            chunk.push(slice.to_vec());
        }
        city_tiles.extend(block(&chunk)?);
    }
    pack.raw("race_city_tiles", &city_tiles, 64)?;

    let mountains = words(&program.piece(MOUNTAINS, None)?)?;
    let order = longer(
        &strip(&mountains, &MOUNTAIN_ROWS, &few, 4)?,
        colours,
        MOUNTAINS_FIT,
    )?;
    pack.raw("race_mountain_tiles", &few, 64)?;
    let mut mountain_cells = Vec::new();
    for &row in &MOUNTAIN_ROWS {
        for &n in &order {
            let cell = *mountains
                .get(STRIP * row + n)
                .ok_or_else(|| "race mountain cell out of range".to_owned())?;
            mountain_cells.push(cell);
        }
    }
    pack.raw("race_mountains", &cells(&mountain_cells), 6)?;

    let sky = words(&program.piece(SKY, None)?)?;
    let cloud_rows: Vec<usize> = (0..CLOUD_ROWS).collect();
    let order = longer(
        &strip(&sky, &cloud_rows, &tiles, 16)?,
        colours,
        CLOUDS_FIT,
    )?;
    pack.raw("race_sky_tiles", &tiles, 64)?;
    let mut sky_cells = Vec::new();
    for row in 0..SKY_ROWS {
        for n in 0..LONG {
            let column = if row < CLOUD_ROWS {
                *order
                    .get(n)
                    .ok_or_else(|| "race sky order missing".to_owned())?
            } else {
                n % PLAIN_COLUMNS
            };
            let cell = *sky
                .get(STRIP * row + column)
                .ok_or_else(|| "race sky cell out of range".to_owned())?;
            sky_cells.push(cell);
        }
    }
    pack.raw("race_sky", &cells(&sky_cells), 6)
}

fn colour_lookup(colours: &[u16], dot: u16) -> CResult<Option<u16>> {
    if dot == 0 {
        Ok(None)
    } else {
        colours
            .get(usize::from(dot))
            .copied()
            .map(Some)
            .ok_or_else(|| format!("race colour {dot} out of range"))
    }
}

fn wide_horizon(program: &Program<'_>, pack: &mut Pack, colours: &[u16]) -> CResult<()> {
    let (tiles, few) = horizon_tiles(program)?;
    let wide = 8 * STRIP / 2;
    let long = 8 * LONG;
    let colour_of = |dot: u16| -> CResult<Option<u16>> { colour_lookup(colours, dot) };

    let city_strip = strip(
        &words(&program.piece(CITY, None)?)?,
        &CITY_ROWS,
        &tiles,
        16,
    )?;
    let heights_city = [0i64, 0, 1, 2, 3];
    let city = quilt(
        lowered(&city_strip),
        wide,
        &colour_of,
        long,
        12,
        (16, 40),
        &heights_city,
        &CITY_SELDOM,
        60,
        1,
        30,
    )?;
    let mut city_bytes: Vec<Vec<u8>> = Vec::with_capacity(city.len());
    for row in &city {
        let mut out = Vec::with_capacity(row.len());
        for &dot in row {
            out.push(u8::try_from(dot).map_err(|_| "race wide city colour out of range")?);
        }
        city_bytes.push(out);
    }
    let mut city_tiles = Vec::new();
    for at in (0..long).step_by(8 * BLOCK) {
        let mut chunk = Vec::new();
        for row in &city_bytes {
            let slice = row
                .get(at..at + 8 * BLOCK)
                .ok_or_else(|| "race wide city chunk out of range".to_owned())?;
            chunk.push(slice.to_vec());
        }
        city_tiles.extend(block(&chunk)?);
    }
    pack.raw("race_wide_city_tiles", &city_tiles, 64)?;

    let mountains = strip(
        &words(&program.piece(MOUNTAINS, None)?)?,
        &MOUNTAIN_ROWS,
        &few,
        4,
    )?;
    let heights_mountains: Vec<i64> = (0..9).map(|value| value as i64).collect();
    let mountain_quilt = quilt(
        lowered(&mountains),
        wide / 2,
        &colour_of,
        long,
        16,
        (12, 40),
        &heights_mountains,
        &[],
        60,
        1,
        10,
    )?;
    pack_strip(pack, "race_wide_mountains", &mountain_quilt, 0, 4)?;

    let sky_rows: Vec<usize> = (0..SKY_ROWS).collect();
    let sky = strip(
        &words(&program.piece(SKY, None)?)?,
        &sky_rows,
        &tiles,
        16,
    )?;
    let at_height = |x: usize, height: i64| -> CResult<Vec<u16>> {
        let mut out = Vec::with_capacity(sky.len());
        for y0 in 0..sky.len() {
            let mut y = y0 as i64;
            if y < SKY_MOVES as i64 + height {
                y = (y - height).max(0);
            } else if y < SKY_STAYS as i64 {
                let denominator = SKY_STAYS as i64 - SKY_MOVES as i64 - height;
                if denominator == 0 {
                    return Err("sky height division by zero".to_owned());
                }
                let numerator = (y - SKY_MOVES as i64 - height)
                    * (SKY_STAYS as i64 - SKY_MOVES as i64);
                y = SKY_MOVES as i64 + numerator.div_euclid(denominator);
            }
            let row = sky
                .get(y as usize)
                .ok_or_else(|| "race sky row out of range".to_owned())?;
            let value = *row
                .get(x)
                .ok_or_else(|| "race sky column out of range".to_owned())?;
            out.push(value);
        }
        Ok(out)
    };
    let heights_sky: Vec<i64> = (0..10).step_by(2).map(|value| value as i64).collect();
    let sky_quilt = quilt(
        at_height,
        wide,
        &colour_of,
        long,
        8,
        (8, 46),
        &heights_sky,
        &SKY_SELDOM,
        60,
        1,
        40,
    )?;
    pack_strip(pack, "race_wide_sky", &sky_quilt, 0, 256)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    let colours = words(&program.piece(COLOURS, None)?)?;
    pack.numbers_u16("race_colours", &colours)?;
    pack.raw("race_land_tiles", &program.piece(LAND, None)?, 64)?;
    pack.share(&["race_land"]);
    if !rom.jp() {
        let mut land = Vec::new();
        for map in LAND_MAPS {
            let piece = program.piece(map, None)?;
            let take = (LAND_WIDE * LAND_HIGH / 2).min(piece.len());
            land.extend_from_slice(&piece[..take]);
        }
        pack.numbers_u8(
            "race_land",
            &world(
                &land,
                LAND_WIDE,
                LAND_HIGH,
                NO_ROAD_FROM,
                WORLD,
                WORLD,
                PLAIN_SIDE,
                PLAIN_TRIES,
            )?,
        )?;
        let land_tiles = program.piece(LAND, None)?;
        let (wide_cells, wide_tiles) = wide_land(&land, &land_tiles, WORLD)?;
        pack.numbers_u16("race_wide_land", &wide_cells)?;
        pack.raw("race_wide_land_tiles", &wide_tiles, 64)?;
    }
    pack.share(&["race_wide_land", "race_wide_land_tiles"]);
    horizon(&program, pack, &colours)?;
    pack.share(&["race_wide_city_tiles"]);
    share_strip(pack, "race_wide_mountains")?;
    share_strip(pack, "race_wide_sky")?;
    if !rom.jp() {
        wide_horizon(&program, pack, &colours)?;
    }
    bikes(&program, pack)?;
    pack.raw(
        "race_sprite_tiles",
        &dots(&program.piece(SPRITES, None)?, 4)?,
        64,
    )?;
    let large = program.parts(LARGE, Axis::U8, Axis::U8, false, true)?;
    pack.records("race_large_parts", PART, &large)?;
    let small = program.parts(SMALL, Axis::U8, Axis::U8, false, false)?;
    pack.records("race_small_parts", PART, &small)?;
    let mut boosts = Vec::new();
    for place in BOOSTS {
        boosts.push(program.part(place, Axis::U8, Axis::U8, false, false)?);
    }
    pack.records("race_boosts", PART, &boosts)?;
    let mut markers = Vec::new();
    for place in MARKERS {
        markers.push(program.part(place, Axis::U8, Axis::U8, false, false)?);
    }
    pack.records("race_markers", PART, &markers)?;
    let mut steer = Vec::new();
    for place in STEER {
        steer.extend_from_slice(&program.u16(place, WAYS)?);
    }
    pack.numbers_u16("race_steer_buttons", &steer)?;
    pack.numbers_u16(
        "race_equal_digits",
        &program.u16(EQUAL_DIGITS, EQUAL_DIGITS_COUNT)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_decodes_cells_and_flips() {
        let tiles: Vec<u8> = (0..64u8).collect();
        let mut cells = vec![0u16; STRIP];
        cells[0] = 0x0400; // tile 0, palette 1, no flips
        let rows = strip(&cells, &[0], &tiles, 16).expect("strip");
        assert_eq!(rows.len(), 8);
        assert_eq!(&rows[0][..8], &[0, 17, 18, 19, 20, 21, 22, 23]);
        let mut flipped = vec![0u16; STRIP];
        flipped[0] = 0x4400; // flip horizontally
        let flipped_rows = strip(&flipped, &[0], &tiles, 16).expect("flipped");
        assert_eq!(&flipped_rows[0][..8], &[23, 22, 21, 20, 19, 18, 17, 0]);
    }

    #[test]
    fn picture_mirrors_and_pads_to_side() {
        let mut room = vec![0u8; 0x10000];
        for value in 0..64u8 {
            room[0x0A00 + value as usize] = value;
        }
        let rows = picture(&room, 0x5A00, 2, RIVAL_SIDE).expect("picture");
        assert_eq!(rows.len(), SIDE);
        assert_eq!(rows[0].len(), SIDE);
        assert_eq!(&rows[0][4..4 + 8], &[23, 22, 21, 20, 19, 18, 17, 16]);
        assert!(rows[2].iter().all(|dot| *dot == 0));
    }
}

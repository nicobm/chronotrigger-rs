//! `scene_staff.py`: the staff roll and the five short pages of names.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_program::{dots, map_cells, words, Axis, Program, PART};
use crate::convert::CResult;

const LETTERS: (u32, u32) = (0xAE, 0xB4);
const LETTER_BYTES: usize = 0x200;
const PAGE_LETTERS: usize = 0x300;
const PAGE_LETTER_BYTES: usize = 0x36 * 16;
const STARS: (u32, u32) = (0x33, 0x33);
const STAR_COLOURS: (u32, u32) = (0x39, 0x39);
const LAST_WORDS: (u32, u32) = (0x8D, 0x93);
const LAST_WORDS_MAP: (u32, u32) = (0xD5, 0xD5);
const LAST_COLOURS: (u32, u32) = (0xA8, 0xAE);
const STANDING: u32 = 0xA1A1;
const MAP_ROWS: usize = 8;
const ROLLS: [u32; 2] = [0xAB1A, 0xB099];
const PAGES: usize = 5;
const PAGE_NAMES: u32 = 0x6CAC;
const PAGE_DUTIES: u32 = 0x6CB6;
const NAMES_MAP: i64 = 0x0400;
const COLUMNS: usize = 32;
const FIRST_COLUMN: usize = 8;

/// Tiles of 4 colours.
fn widened(data: &[u8]) -> CResult<Vec<u8>> {
    let mut out = Vec::new();
    for chunk in data.as_chunks::<16>().0 {
        out.extend_from_slice(chunk);
        out.extend_from_slice(&[0u8; 16]);
    }
    dots(&out, 4)
}

/// Lines of tiles: a line of text ends with a stroke, the text with a
/// backslash; a 0 and the two bytes after it say nothing here.
fn roll(program: &Program<'_>, start: u32) -> CResult<Vec<Vec<u8>>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    let mut at = start;
    loop {
        let letter = *program
            .u8(at, 1)?
            .first()
            .ok_or_else(|| "roll letter missing".to_owned())?;
        at += 1;
        if letter == b'/' {
            let mut row = Vec::with_capacity(FIRST_COLUMN + line.len() + COLUMNS);
            row.extend(std::iter::repeat_n(0u8, FIRST_COLUMN));
            row.extend_from_slice(&line);
            row.extend(std::iter::repeat_n(0u8, COLUMNS));
            row.truncate(COLUMNS);
            lines.push(row);
            line.clear();
        } else if letter == b'\\' {
            return Ok(lines);
        } else if letter == 0 {
            at += 2;
        } else {
            line.push(if letter == b' ' {
                0
            } else {
                letter.wrapping_sub(b'@')
            });
        }
    }
}

/// Tiles at their places: column, line, tile.
fn page_names(program: &Program<'_>, start: u32) -> CResult<Vec<[i64; 4]>> {
    let mut out = Vec::new();
    let mut at = start;
    loop {
        let first = *program
            .u8(at, 1)?
            .first()
            .ok_or_else(|| "page names marker missing".to_owned())?;
        if first == 0xFF {
            break;
        }
        let word = *program
            .u16(at, 1)?
            .first()
            .ok_or_else(|| "page names place missing".to_owned())?;
        let mut place = i64::from(word) - NAMES_MAP;
        at += 2;
        loop {
            let letter = *program
                .u8(at, 1)?
                .first()
                .ok_or_else(|| "page name letter missing".to_owned())?;
            if letter == 0 {
                break;
            }
            if letter != b' ' {
                out.push([
                    place.rem_euclid(COLUMNS as i64),
                    place.div_euclid(COLUMNS as i64),
                    i64::from(letter.wrapping_sub(0x40)),
                    0,
                ]);
            }
            place += 1;
            at += 1;
        }
        at += 1;
    }
    Ok(out)
}

/// Small sprites: column, line, tile.
fn page_duties(program: &Program<'_>, start: u32) -> CResult<Vec<[i64; 4]>> {
    let mut out = Vec::new();
    let mut at = start;
    loop {
        let first = *program
            .u8(at, 1)?
            .first()
            .ok_or_else(|| "page duties marker missing".to_owned())?;
        if first == 0xFF {
            break;
        }
        let xy = program.u8(at, 2)?;
        let mut x = i64::from(xy[0]);
        let y = i64::from(xy[1]);
        at += 2;
        loop {
            let letter = *program
                .u8(at, 1)?
                .first()
                .ok_or_else(|| "page duty letter missing".to_owned())?;
            if letter == 0 {
                break;
            }
            if letter != b' ' {
                out.push([
                    x,
                    y,
                    i64::from(letter.wrapping_sub(0x21)),
                    0,
                ]);
            }
            x += 5;
            at += 1;
        }
        at += 1;
    }
    Ok(out)
}

fn lists(pack: &mut Pack, name: &str, all_lists: &[Vec<[i64; 4]>]) -> CResult<()> {
    let mut starts: Vec<u16> = vec![0];
    let mut rows: Vec<[i64; 4]> = Vec::new();
    let mut total = 0usize;
    for one in all_lists {
        total += one.len();
        starts.push(u16::try_from(total).map_err(|_| "too many page letters")?);
        rows.extend_from_slice(one);
    }
    pack.numbers_u16(&format!("{name}_starts"), &starts)?;
    pack.records(name, "4B", &rows)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    let letters = program.piece(LETTERS.0, Some(LETTERS.1))?;
    let roll_part = &letters[..LETTER_BYTES.min(letters.len())];
    pack.raw("roll_letters", &widened(roll_part)?, 64)?;
    let page_start = (PAGE_LETTERS - 0x200).min(letters.len());
    let page_end = (page_start + PAGE_LETTER_BYTES).min(letters.len());
    pack.raw("page_letters", &widened(&letters[page_start..page_end])?, 64)?;
    pack.raw(
        "star_tiles",
        &dots(&program.piece(STARS.0, Some(STARS.1))?, 4)?,
        64,
    )?;
    pack.numbers_u16(
        "star_colours",
        &words(&program.plain(32, STAR_COLOURS.0, Some(STAR_COLOURS.1))?)?,
    )?;
    pack.raw(
        "last_words_tiles",
        &dots(&program.piece(LAST_WORDS.0, Some(LAST_WORDS.1))?, 4)?,
        64,
    )?;
    let map_piece = program.piece(LAST_WORDS_MAP.0, Some(LAST_WORDS_MAP.1))?;
    let map_take = (2 * COLUMNS * MAP_ROWS).min(map_piece.len());
    pack.raw(
        "last_words_map",
        &map_cells(&map_piece[..map_take])?,
        6,
    )?;
    pack.numbers_u16(
        "last_words_colours",
        &words(&program.plain(32, LAST_COLOURS.0, Some(LAST_COLOURS.1))?)?,
    )?;
    let standing = program.parts(STANDING, Axis::U8, Axis::U8, false, true)?;
    pack.records("last_words_parts", PART, &standing)?;
    for (name, at) in ["roll_short", "roll_long"].into_iter().zip(ROLLS) {
        let mut flat = Vec::new();
        for row in roll(&program, at)? {
            flat.extend(row);
        }
        pack.numbers_u8(name, &flat)?;
    }
    let name_places = program.u16(PAGE_NAMES, PAGES)?;
    let mut name_lists = Vec::new();
    for place in name_places {
        name_lists.push(page_names(&program, program.own(u32::from(place)))?);
    }
    lists(pack, "page_names", &name_lists)?;
    let duty_places = program.u16(PAGE_DUTIES, PAGES)?;
    let mut duty_lists = Vec::new();
    for place in duty_places {
        duty_lists.push(page_duties(&program, program.own(u32::from(place)))?);
    }
    lists(pack, "page_duties", &duty_lists)
}

//! `pause.py`: the pause screen's data (src/data/pause_tables.h): what the menus' windows, letters, hand and small faces
//! are made of, and the names of the chapters and eras that a saved game is shown with. It is a part of its own, so that
//! the pause screen asks nothing of the menus.

use crate::convert::bytes::pack_u16s;
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::tiles;
use crate::convert::text::{common_words, text};
use crate::convert::CResult;

pub const DESIGNS: usize = 8;
pub const WINDOW_TILES: usize = 20;
pub const CHARACTERS: usize = 7;
pub const FACE_TILES: usize = 4;
pub const CHAPTERS: usize = 26;
pub const ERAS: usize = 8;
pub const PLACES: usize = 512;
pub const NAME_LETTERS: usize = 24;
pub const NO_LETTER: u16 = 0xFFFF;

/// The menus' small letters by their code, from 0x20 up. Sixteen of them are each version's own.
fn letters(rom: &Cartridge) -> CResult<Vec<u8>> {
    let mut data = rom.bytes(0xFF8E60, 0xE00)?.to_vec();
    let patch = rom.bytes(rom.ver(0xFFC9FC, 0xFFC896), 0x100)?;
    let target = data
        .get_mut(0x100..0x200)
        .ok_or_else(|| "letter sheet is too short".to_owned())?;
    target.copy_from_slice(patch);
    tiles(&data, 2)
}

/// Sets of four, by PauseColour: the letters of a menu, those of a choice that is not in force, the large letters,
/// and what the settings screen says a setting stands at.
fn letter_colours(rom: &Cartridge) -> CResult<Vec<u8>> {
    let mut out = Vec::with_capacity(32);
    for place in [
        0xFF9C68u32,
        0xFF9C70,
        0xFF9C78,
        rom.ver(0xFFCBB4, 0xFFCA4E),
    ] {
        out.extend_from_slice(rom.bytes(place, 8)?);
    }
    Ok(out)
}

/// The sixteen steps of a window's height as grey that is added to its colours, or taken away. Each is two
/// registers: whether to take away, and how much.
fn window_shades(rom: &Cartridge) -> CResult<Vec<i64>> {
    let words = rom.u16(rom.ver(0xC28771, 0xC2876D), 16)?;
    let mut out = Vec::with_capacity(16);
    for word in words {
        let amount = i64::from((word >> 8) & 31);
        out.push(if word & 0x80 != 0 { -amount } else { amount });
    }
    Ok(out)
}

/// Its four tiles, and its four colours, which are the last of the sprites' first sixteen. Only two planes count:
/// the menus make the other two of them (MenuFillUpperPlanes).
fn hand(rom: &Cartridge) -> CResult<(Vec<u8>, Vec<u16>)> {
    let mut data = rom.bytes(0xFF9CF0, 0x40)?.to_vec();
    data.extend_from_slice(rom.bytes(0xFF9D30, 0x40)?);
    let sheet = tiles(&data, 4)?;
    let dots = sheet.iter().map(|dot| dot & 3).collect();
    let colours = rom.u16(0xFF9DF0 + 12 * 2, 4)?;
    Ok((dots, colours))
}

fn faces(rom: &Cartridge) -> CResult<Vec<u8>> {
    let first = rom.u8(rom.ver(0xC2D4B4, 0xC2D55D), CHARACTERS)?;
    let sheet = tiles(
        rom.bytes(
            rom.ver(0xFFE55C, 0xFFDD90),
            CHARACTERS * FACE_TILES * 32,
        )?,
        4,
    )?;
    let mut out = Vec::with_capacity(CHARACTERS * FACE_TILES * 64);
    for at in first {
        let start_tile = usize::from(at)
            .checked_sub(0xE0)
            .ok_or_else(|| format!("face tile {at:02X} is below 0xE0"))?;
        let start = start_tile
            .checked_mul(64)
            .ok_or_else(|| "face slice overflow".to_owned())?;
        let end = start
            .checked_add(FACE_TILES * 64)
            .ok_or_else(|| "face slice overflow".to_owned())?;
        out.extend_from_slice(
            sheet
                .get(start..end)
                .ok_or_else(|| "face picture is outside the sheet".to_owned())?,
        );
    }
    Ok(out)
}

fn add_spelling(out: &mut Vec<u16>, of: &[u8]) -> CResult<()> {
    let mut i = 0usize;
    while i < of.len() {
        let value = match of.get(i).copied() {
            Some(value) => value,
            None => break,
        };
        if value == 1 || value == 2 {
            let next = *of
                .get(i + 1)
                .ok_or_else(|| "a spelling code has no operand".to_owned())?;
            out.push((u16::from(value) << 8) | u16::from(next));
            i += 1;
        } else {
            out.push(u16::from(value));
        }
        i += 1;
    }
    Ok(())
}

/// A text as numbers of the large letters (text_glyphs), the common words in it written out.
fn spelt(rom: &Cartridge, words: &[Vec<u8>], place: u32) -> CResult<Vec<u16>> {
    let data = text(rom, place)?;
    let mut out: Vec<u16> = Vec::new();
    let mut at = 0usize;
    let first_letter: u8 = rom.ver(0xA0, 0x40);
    while *data
        .get(at)
        .ok_or_else(|| "a name has no end".to_owned())?
        != 0
    {
        let code = *data
            .get(at)
            .ok_or_else(|| "a name has no end".to_owned())?;
        if code >= first_letter {
            add_spelling(
                &mut out,
                data.get(at..at + 1)
                    .ok_or_else(|| "name slice is short".to_owned())?,
            )?;
        } else if code == 1 || code == 2 {
            add_spelling(
                &mut out,
                data.get(at..at + 2)
                    .ok_or_else(|| "name code has no operand".to_owned())?,
            )?;
            at += 1;
        } else if code >= 0x21 {
            let word = words
                .get(usize::from(code - 0x21))
                .ok_or_else(|| format!("no common word {}", code - 0x21))?;
            add_spelling(&mut out, word)?;
        } else if code == 0x12 {
            let operand = *data
                .get(at + 1)
                .ok_or_else(|| "common word code has no operand".to_owned())?;
            if operand < 8 {
                return Err(format!("a name with the code {code} in it"));
            }
            let index = usize::from(operand) - 8 + 31;
            let word = words
                .get(index)
                .ok_or_else(|| format!("no common word {index}"))?;
            add_spelling(&mut out, word)?;
            at += 1;
        } else {
            return Err(format!("a name with the code {code} in it"));
        }
        at += 1;
    }
    if out.len() > NAME_LETTERS {
        return Err(format!("a name of {} letters", out.len()));
    }
    while out.len() < NAME_LETTERS {
        out.push(NO_LETTER);
    }
    Ok(out)
}

fn names(
    rom: &Cartridge,
    words: &[Vec<u8>],
    place: u32,
    count: usize,
) -> CResult<Vec<u8>> {
    let places = rom.u16(place, count)?;
    let mut out = Vec::with_capacity(count * NAME_LETTERS * 2);
    for at in places {
        let letters = spelt(rom, words, 0xFF_0000 | u32::from(at))?;
        out.extend_from_slice(&pack_u16s(&letters));
    }
    Ok(out)
}

/// The era of each place: half a byte for one, the lower half first.
fn place_eras(rom: &Cartridge) -> CResult<Vec<u8>> {
    let data = rom.u8(rom.ver(0xFFD296, 0xFFCF90), PLACES / 2)?;
    let mut out = Vec::with_capacity(PLACES);
    for byte in data {
        out.push(byte & 15);
        out.push(byte >> 4);
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    // The Latin letters are in the American version alone, the kana in the Japanese one; both are for both languages.
    pack.raw(
        if rom.jp() {
            "pause_letters_kana"
        } else {
            "pause_letters_latin"
        },
        &letters(rom)?,
        64,
    )?;
    pack.raw("pause_letter_colours", &letter_colours(rom)?, 8)?;
    pack.raw(
        "pause_window_tiles",
        &tiles(
            rom.bytes(0xFF9E10, DESIGNS * WINDOW_TILES * 32)?,
            4,
        )?,
        WINDOW_TILES * 64,
    )?;
    pack.raw(
        "pause_window_colours",
        rom.bytes(0xFFB210, DESIGNS * 16)?,
        16,
    )?;
    pack.numbers_u8(
        "pause_window_pattern",
        &rom.u8(rom.ver(0xC2EEF5, 0xC2F027), 16)?,
    )?;
    pack.numbers(
        "pause_window_shades",
        "s8",
        &window_shades(rom)?,
    )?;
    let (hand_tiles, hand_colours) = hand(rom)?;
    pack.raw("pause_hand", &hand_tiles, 64)?;
    pack.numbers_u16("pause_hand_colours", &hand_colours)?;
    pack.raw("pause_faces", &faces(rom)?, FACE_TILES * 64)?;
    pack.raw(
        "pause_face_colours",
        rom.bytes(rom.ver(0xFFCC84, 0xFFCB1E), CHARACTERS * 32)?,
        32,
    )?;

    let words = common_words(rom)?;
    pack.raw(
        "pause_chapters",
        &names(
            rom,
            &words,
            rom.ver(0xFFD03E, 0xFFCE34),
            CHAPTERS,
        )?,
        NAME_LETTERS * 2,
    )?;
    pack.numbers_u8(
        "pause_chapter_starts",
        &rom.u8(rom.ver(0xFFD024, 0xFFCE1A), CHAPTERS)?,
    )?;
    pack.raw(
        "pause_eras",
        &names(rom, &words, rom.ver(0xFFD396, 0xFFD090), ERAS)?,
        NAME_LETTERS * 2,
    )?;
    pack.numbers_u8("pause_place_eras", &place_eras(rom)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_concatenates_operand_codes_and_pads() {
        let mut out = Vec::new();
        add_spelling(&mut out, &[0x41, 1, 0x23, 0x42]).expect("spelling");
        assert_eq!(out, vec![0x41, 0x0123, 0x42]);
        assert_eq!(NO_LETTER, 0xFFFF);
    }
}

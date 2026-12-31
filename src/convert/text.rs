//! `text.py`: the text program's data (src/data/text_tables.h): the letters as dots with their widths, the common words, and the
//! names that a text can put in.
//!
//! For every part that has texts for the program:
//!
//! ```text
//! pack.blocks('help_texts', texts(rom, rom.ver(0xCC2EB1, 0xCC2E3F), 120))
//! ```
//!
//! A text is kept as the cartridge has it, codes and all, cut off behind its end code.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const GLYPH_ROWS: usize = 12;
pub const GLYPH_COLUMNS: usize = 12;

/// The codes with a byte behind them: the letters with numbers from 256 and from 512 up, a pause's length, and the second part of
/// the common words.
pub const CODES_WITH_OPERAND: &[u8] = &[1, 2, 3, 0x12];

/// One text, with its end code.
pub fn text(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let mut at = place;
    loop {
        let code = rom.u8(at, 1)?[0];
        at = if CODES_WITH_OPERAND.contains(&code) {
            at.checked_add(2)
                .ok_or_else(|| format!("text place overflow at {at:06X}"))?
        } else {
            at.checked_add(1)
                .ok_or_else(|| format!("text place overflow at {at:06X}"))?
        };
        if code == 0 {
            let size = usize::try_from(at - place)
                .map_err(|_| format!("text at {place:06X} too long"))?;
            return Ok(rom.bytes(place, size)?.to_vec());
        }
    }
}

/// The texts of a list of 16-bit places in the list's own bank. Without a count: as many as there is room for before the
/// first of them.
pub fn texts(rom: &Cartridge, place: u32, count: Option<usize>) -> CResult<Vec<Vec<u8>>> {
    let bank = place & 0xFF_0000;
    let count = match count {
        Some(count) => count,
        None => {
            let mut count = 0usize;
            let mut first = 0x1_0000u32;
            let low = place & 0xFFFF;
            while low
                .checked_add(u32::try_from(count * 2).map_err(|_| "text list too long")?)
                .ok_or_else(|| format!("text list at {place:06X} too long"))?
                < first
            {
                let offset = count
                    .checked_mul(2)
                    .ok_or_else(|| "text list too long".to_owned())?;
                let at = place
                    .checked_add(u32::try_from(offset).map_err(|_| "text list too long")?)
                    .ok_or_else(|| format!("text list at {place:06X} too long"))?;
                let word = rom.u16(at, 1)?[0];
                first = first.min(u32::from(word));
                count += 1;
            }
            count
        }
    };
    let places = rom.u16(place, count)?;
    let mut out = Vec::with_capacity(places.len());
    for at in places {
        out.push(text(rom, bank | u32::from(at))?);
    }
    Ok(out)
}

/// Each letter as 12 rows of 12 dots, 0 to 3. The font is in two parts, the left 8 dots of every letter and the right 4,
/// where two letters share a byte. A row is two bytes, one for each bit of the dots.
pub fn glyphs(rom: &Cartridge) -> CResult<(Vec<u8>, usize)> {
    let count: usize = rom.ver(256, 768);
    let wide = rom.bytes(0xFF2060, count * 24)?;
    let narrow = rom.bytes(rom.ver(0xFF3860, 0xFF6860), count * 12)?;
    let mut out = Vec::with_capacity(count * GLYPH_ROWS * GLYPH_COLUMNS);
    for glyph in 0..count {
        for row in 0..GLYPH_ROWS {
            let mut planes = [0u16; 2];
            for (plane, slot) in planes.iter_mut().enumerate() {
                let left = u16::from(wide[glyph * 24 + row * 2 + plane]);
                let right = u16::from(narrow[(glyph >> 1) * 24 + row * 2 + plane]);
                *slot = (left << 4) | if glyph & 1 != 0 { right & 15 } else { right >> 4 };
            }
            for dot in (0..GLYPH_COLUMNS).rev() {
                let dot = u32::try_from(dot).map_err(|_| "glyph dot is too big".to_owned())?;
                out.push(
                    (((u32::from(planes[0]) >> dot) & 1) as u8)
                        | ((((u32::from(planes[1]) >> dot) & 1) as u8) << 1),
                );
            }
        }
    }
    Ok((out, count))
}

/// How far the pen goes on. Every Japanese letter is 12 dots wide. The English table begins with letter 0xA0; those before
/// it are empty and in no text.
pub fn widths(rom: &Cartridge, count: usize) -> CResult<Vec<u8>> {
    if rom.jp() {
        return Ok(vec![12u8; count]);
    }
    let mut out = vec![0u8; 0xA0];
    out.extend(rom.u8(0xC260E6, 96)?);
    Ok(out)
}

/// The words that a text has as one code: their letters, without the number of letters before them.
pub fn common_words(rom: &Cartridge) -> CResult<Vec<Vec<u8>>> {
    let place = rom.ver(0xDEFA00, 0xF6A610);
    let bank = place & 0xFF_0000;
    let mut words = Vec::new();
    let mut first = 0x1_0000u32;
    let mut n = 0usize;
    let low: u32 = place & 0xFFFF;
    loop {
        let n2 = u32::try_from(n * 2).map_err(|_| "common word list too long")?;
        if low.checked_add(n2).ok_or("common word offset overflow")? >= first {
            break;
        }
        let at = place.checked_add(n2).ok_or("common word place overflow")?;
        let word_at = rom.u16(at, 1)?[0];
        first = first.min(u32::from(word_at));
        let base = bank | u32::from(word_at);
        let letters = rom.u8(base, 1)?[0];
        let start = base.checked_add(1).ok_or("common word overflow")?;
        let mut end = start;
        for _ in 0..letters {
            let code = rom.u8(end, 1)?[0];
            end = end
                .checked_add(if code == 1 || code == 2 { 2 } else { 1 })
                .ok_or("common word end overflow")?;
        }
        let size = usize::try_from(end - start).map_err(|_| "common word too long")?;
        words.push(rom.bytes(start, size)?.to_vec());
        n += 1;
    }
    Ok(words)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let (dots, count) = glyphs(rom)?;
    pack.raw("text_glyphs", &dots, GLYPH_ROWS * GLYPH_COLUMNS)?;
    pack.numbers_u8("text_glyph_widths", &widths(rom, count)?)?;
    pack.blocks("text_common_words", &common_words(rom)?)?;
    // A name of an item begins with its picture. Those that are shorter end with 0xEF in English and 0xFF in Japanese.
    let item_width: usize = rom.ver(11, 9);
    pack.raw(
        "item_names",
        rom.bytes(0xCC0B5E, 242 * item_width)?,
        item_width,
    )?;
    let technique_width: usize = rom.ver(11, 8);
    pack.raw(
        "technique_names",
        rom.bytes(rom.ver(0xCC15C4, 0xCC13E0), 117 * technique_width)?,
        technique_width,
    )?;
    let enemy_width: usize = rom.ver(11, 8);
    pack.raw(
        "enemy_names",
        rom.bytes(rom.ver(0xCC6500, 0xCC6700), 251 * enemy_width)?,
        enemy_width,
    )?;
    if !rom.jp() {
        pack.raw("text_second_nickname", rom.bytes(0xC26146, 5)?, 1)?;
    }
    Ok(())
}

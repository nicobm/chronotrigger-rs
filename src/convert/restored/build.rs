//! `convert/restored/build.py`: the sections of `game.dat` that are the
//! restored script's own.

use std::path::Path;

use crate::convert::pack::{Pack, RESTORED};
use crate::convert::restored::check::Checked;
use crate::convert::restored::letters::{DASH, WAVE};
use crate::convert::restored::{lists, markup, pictures};
use crate::convert::CResult;

const GLYPH_DOTS: usize = 144;
const SIGN_FIRST: usize = 0x100;
const SIGN_TILES: usize = 12;
const TILE_DOTS: usize = 64;

fn dialogue(pack: &mut Pack, english: &Pack, checked: &Checked) -> CResult<()> {
    for (number, texts) in checked.scripts.dialogue.iter().enumerate() {
        let name = format!("dialogue_texts_{number:02}");
        let mut blocks = english.blocks_of(&name)?;
        if blocks.len() != texts.len() {
            return Err(format!(
                "{name}: {} texts and {} decisions",
                blocks.len(),
                texts.len()
            ));
        }
        for (n, one) in texts.iter().enumerate() {
            let (shown, wrong) = checked.result(number, n);
            if !wrong.is_empty() {
                return Err(format!("{number}.{n}: {}", wrong.join("; ")));
            }
            let shown = shown.ok_or_else(|| format!("{number}.{n}: nothing is decided"))?;
            if shown != one.american
                && let Some(block) = blocks.get_mut(n)
            {
                *block = markup::encoded(&shown)?;
            }
        }
        pack.blocks(&name, &blocks)?;
    }
    Ok(())
}

fn letters(pack: &mut Pack, english: &Pack, widths: &[u8]) -> CResult<()> {
    let mut dots = english.data("text_glyphs")?.to_vec();
    for (number, drawing) in [(DASH, pictures::DASH), (WAVE, pictures::WAVE)] {
        let start = usize::from(number) * GLYPH_DOTS;
        let end = start + GLYPH_DOTS;
        let existing = dots
            .get(start..end)
            .ok_or_else(|| String::from("font is too short for Restored letters"))?;
        if existing.iter().any(|dot| *dot != 0) {
            return Err(format!("the font has a letter {number:02X} already"));
        }
        let glyph = pictures::glyph(drawing)?;
        if let Some(slot) = dots.get_mut(start..end) {
            slot.copy_from_slice(&glyph);
        }
    }
    pack.raw("text_glyphs", &dots, GLYPH_DOTS)?;
    pack.numbers_u8("text_glyph_widths", widths)
}

fn signs(pack: &mut Pack, english: &Pack) -> CResult<()> {
    let mut tiles = english.data("menu_loaded_tiles")?.to_vec();
    let at = SIGN_FIRST * TILE_DOTS;
    let size = SIGN_TILES * TILE_DOTS;
    let source = tiles
        .get(at..at + size)
        .ok_or_else(|| String::from("menu_loaded_tiles is too short for the sign"))?
        .to_vec();
    let drawn = pictures::heaven(&source)?;
    if let Some(slot) = tiles.get_mut(at..at + size) {
        slot.copy_from_slice(&drawn);
    }
    pack.raw("menu_loaded_tiles", &tiles, TILE_DOTS)
}

pub fn build(english: &Pack, checked: &Checked) -> CResult<Pack> {
    let mut pack = Pack::new();
    dialogue(&mut pack, english, checked)?;
    lists::add_to(&mut pack, &checked.lists, english)?;
    letters(&mut pack, english, &checked.widths)?;
    signs(&mut pack, english)?;
    Ok(pack)
}

/// The same in a `game.dat` that is there, whose other sections stay as they
/// are.
pub fn renew(path: &Path, checked: &Checked) -> CResult<usize> {
    let sections = crate::convert::pack::read(path)?;
    let kept: Vec<_> = sections
        .iter()
        .filter(|(language, _)| *language != RESTORED)
        .cloned()
        .collect();
    let mut english = Pack::new();
    for (language, section) in &kept {
        if *language == crate::convert::pack::BOTH || *language == crate::convert::pack::ENGLISH {
            english.raw(&section.name, &section.data, section.element)?;
        }
    }
    let restored = build(&english, checked)?;
    let restored_sections: Vec<(u32, crate::convert::pack::Section)> = restored
        .sections
        .into_iter()
        .map(|section| (RESTORED, section))
        .collect();
    crate::convert::pack::write_sections(path, &kept, Some(&restored_sections))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_signs_write_restored_sections() -> CResult<()> {
        let mut english = Pack::new();
        english.raw("text_glyphs", &vec![0u8; 256 * GLYPH_DOTS], GLYPH_DOTS)?;
        english.raw(
            "menu_loaded_tiles",
            &vec![0u8; (SIGN_FIRST + SIGN_TILES) * TILE_DOTS],
            TILE_DOTS,
        )?;
        let mut pack = Pack::new();
        let widths = vec![8u8; 256];
        letters(&mut pack, &english, &widths)?;
        signs(&mut pack, &english)?;
        let glyphs = pack.data("text_glyphs")?;
        assert_eq!(
            glyphs
                .get(usize::from(DASH) * GLYPH_DOTS..)
                .map(|slice| slice.iter().any(|dot| *dot != 0)),
            Some(true)
        );
        assert!(pack.data("menu_loaded_tiles").is_ok());
        assert!(!pack.sections.is_empty());
        Ok(())
    }
}

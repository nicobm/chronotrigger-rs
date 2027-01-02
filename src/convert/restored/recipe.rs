//! `convert/restored/recipe.py`: the restored script as a recipe for the
//! setup of a release.
//!
//! It has which bytes to take from where in the player's own cartridges, and
//! between them those that were written anew. No five bytes in a row are
//! written out that stand in what is taken from.

use std::collections::HashMap;
use std::path::Path;

use crate::convert::bytes::{pack_u16s, read_u16s, read_u32, read_u32s};
use crate::convert::pack::{
    self, BOTH, ENGLISH, Pack, RESTORED, Section,
};
use crate::convert::restored::build;
use crate::convert::restored::check::Checked;
use crate::convert::restored::ds::{
    self, ARCHIVE_HEAD, DsCartridge, ENGLISH as DS_ENGLISH, LANGUAGES,
};
use crate::convert::restored::letters::{FIRST_AMERICAN, restored_numbers};
use crate::convert::restored::markup::{self, EXTRA, FIRST_EXTRA_WORD, FIRST_WORD, WORDS_BEFORE};
use crate::convert::CResult;

pub const PLAIN: u8 = 0;
pub const TEXTS: u8 = 1;
pub const WIDE: u8 = 2;
pub const WIDE_SECTIONS: &[&str] = &["pause_chapters"];
pub const SHORTEST: usize = 5;
const STOPS: u16 = 1;
const UNSEEN: u16 = 2;
const NUMBERS: usize = 0x400;

fn restored_number(letter: char) -> CResult<u16> {
    restored_numbers()
        .get(&letter)
        .copied()
        .ok_or_else(|| format!("no restored number for {letter:?}"))
}

/// The letters and common words of a text as plain bytes.
pub fn spelled(text: &[u8], words: &[Vec<u8>]) -> CResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < text.len() {
        let code = *text.get(at).ok_or_else(|| "text ended early".to_owned())?;
        at += 1;
        if code >= FIRST_WORD && u16::from(code) < FIRST_AMERICAN {
            let index = usize::from(code - FIRST_WORD);
            let word = words
                .get(index)
                .ok_or_else(|| format!("common word {index} is missing"))?;
            out.extend_from_slice(word);
        } else if code == EXTRA
            && at < text.len()
            && text.get(at).is_some_and(|next| *next >= FIRST_EXTRA_WORD)
        {
            let next = *text.get(at).ok_or_else(|| "extra code ended early".to_owned())?;
            let index = usize::from(next - FIRST_EXTRA_WORD + WORDS_BEFORE);
            let word = words
                .get(index)
                .ok_or_else(|| format!("common word {index} is missing"))?;
            out.extend_from_slice(word);
            at += 1;
        } else {
            out.push(code);
        }
    }
    Ok(out)
}

/// By a DS letter's number, what it is in the American font.
pub fn ds_letters(cartridge: &DsCartridge) -> CResult<Vec<u16>> {
    let mut found = vec![0u16; NUMBERS];
    let mut ours = restored_numbers().clone();
    ours.remove(&'~');
    ours.remove(&'#');
    let right_quote = restored_number('’')?;
    ours.insert('\'', right_quote);
    ours.insert('\n', u16::from(markup::NEW_LINE));
    ours.insert('\0', STOPS);
    for (&number, &character) in cartridge.characters() {
        if let Ok(index) = usize::try_from(number)
            && index < NUMBERS
        {
            found[index] = ours.get(&character).copied().unwrap_or(0);
        }
    }
    for &(number, shown) in ds::CODES {
        let value = if let Some(name) = shown
            .strip_prefix('{')
            .and_then(|text| text.strip_suffix('}'))
        {
            u16::from(markup::code_of(name).unwrap_or(0))
        } else {
            let letter = shown
                .chars()
                .next()
                .ok_or_else(|| format!("DS code {number:x} has no letter"))?;
            restored_number(letter)?
        };
        if let Ok(index) = usize::try_from(number)
            && index < NUMBERS
        {
            found[index] = value;
        }
    }
    for &number in ds::UNSEEN {
        if let Ok(index) = usize::try_from(number)
            && index < NUMBERS
        {
            found[index] = UNSEEN;
        }
    }
    Ok(found)
}

fn ds_text(raw: &[u8], found: &[u16]) -> CResult<Vec<u8>> {
    let dot = restored_number('.')?;
    let dots_code = restored_number('…')?;
    let mut out = Vec::new();
    let mut at = 0usize;
    let mut dots = 0usize;
    while at < raw.len() {
        let mut number = u32::from(*raw.get(at).ok_or_else(|| "DS text ended early".to_owned())?);
        at += 1;
        if (0xC0..0xE0).contains(&number) && at < raw.len() {
            let second = u32::from(*raw.get(at).ok_or_else(|| "DS text ended early".to_owned())?);
            number = ((number & 0x1F) << 6) | (second & 0x3F);
            at += 1;
        } else if number >= 0x80 {
            number = u32::try_from(NUMBERS).map_err(|_| "number limit too large")?;
        }
        let code = usize::try_from(number)
            .ok()
            .filter(|number| *number < NUMBERS)
            .and_then(|number| found.get(number).copied())
            .unwrap_or(0);
        if code == STOPS {
            break;
        }
        if code == UNSEEN {
            continue;
        }
        dots = if code == dot { dots + 1 } else { 0 };
        let mut code = code;
        if dots == 3 {
            let keep = out.len().saturating_sub(2);
            out.truncate(keep);
            code = dots_code;
            dots = 0;
        }
        out.push(
            u8::try_from(code)
                .map_err(|_| format!("restored code {code} does not fit in a byte"))?,
        );
    }
    out.push(0);
    Ok(out)
}

/// All the English texts of the DS cartridges, as bytes of the text program.
pub fn ds_texts(cartridge: &DsCartridge) -> CResult<Vec<u8>> {
    let found = ds_letters(cartridge)?;
    let mut out = Vec::new();
    for name in cartridge.file_names() {
        if !(name.starts_with("msg/big/") && name.ends_with(".msg")) {
            continue;
        }
        let data = cartridge.file(name)?;
        if data.len() < ARCHIVE_HEAD + 4 {
            continue;
        }
        let first = usize::try_from(read_u32(data, ARCHIVE_HEAD)?)
            .map_err(|_| "bad DS archive head")?;
        if first < ARCHIVE_HEAD || !(first - ARCHIVE_HEAD).is_multiple_of(4) {
            return Err(format!("{name}: bad DS archive head"));
        }
        let count = (first - ARCHIVE_HEAD) / 4;
        let mut starts = Vec::with_capacity(count + 1);
        for n in 0..count {
            starts.push(usize::try_from(read_u32(data, ARCHIVE_HEAD + n * 4)?)
                .map_err(|_| "bad DS text start")?);
        }
        starts.push(data.len());
        let mut n = DS_ENGLISH;
        while n < count {
            let start = *starts
                .get(n)
                .ok_or_else(|| format!("{name}: DS text {n} is missing"))?;
            let end = *starts
                .get(n + 1)
                .ok_or_else(|| format!("{name}: DS text {n} has no end"))?;
            let raw = data
                .get(start..end)
                .ok_or_else(|| format!("{name}: DS text {n} is outside the archive"))?;
            out.extend(ds_text(raw, &found)?);
            n += LANGUAGES;
        }
    }
    Ok(out)
}

fn taken_from(
    english: &Pack,
    names: &[String],
    kinds: &HashMap<String, u8>,
    ds: &DsCartridge,
) -> CResult<Vec<u8>> {
    let words = english.blocks_of("text_common_words")?;
    let mut out = Vec::new();
    for name in names {
        let kind = *kinds
            .get(name)
            .ok_or_else(|| format!("no kind for section {name}"))?;
        let data = english.data(name)?;
        if kind == WIDE {
            out.extend(data.iter().step_by(2).copied());
        } else {
            out.extend_from_slice(data);
        }
        if kind == TEXTS {
            for one in english.blocks_of(name)? {
                out.extend(spelled(&one, &words)?);
            }
        }
    }
    out.extend(ds_texts(ds)?);
    Ok(out)
}

/// A variable-length integer as the setup reads it.
#[must_use]
pub fn number(mut n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while n >= 0x80 {
        out.push(((n & 0x7F) | 0x80) as u8);
        n >>= 7;
    }
    out.push(n as u8);
    out
}

pub struct Finder {
    data: Vec<u8>,
    places: HashMap<[u8; SHORTEST], Vec<usize>>,
}

impl Finder {
    #[must_use]
    pub fn new(data: &[u8]) -> Self {
        let mut places: HashMap<[u8; SHORTEST], Vec<usize>> = HashMap::new();
        if data.len() >= SHORTEST {
            for at in 0..=data.len() - SHORTEST {
                let mut key = [0u8; SHORTEST];
                key.copy_from_slice(&data[at..at + SHORTEST]);
                places.entry(key).or_default().push(at);
            }
        }
        Self {
            data: data.to_vec(),
            places,
        }
    }

    #[must_use]
    pub fn longest(&self, wanted: &[u8], at: usize) -> (usize, usize) {
        let Some(slice) = wanted.get(at..at + SHORTEST) else {
            return (0, 0);
        };
        let mut key = [0u8; SHORTEST];
        key.copy_from_slice(slice);
        let mut best = (0usize, 0usize);
        let Some(places) = self.places.get(&key) else {
            return best;
        };
        for &place in places {
            if best.0 > 0
                && self
                    .data
                    .get(place + best.0..place + best.0 + 1)
                    .unwrap_or(&[])
                    != wanted.get(at + best.0..at + best.0 + 1).unwrap_or(&[])
            {
                continue;
            }
            let mut n = SHORTEST;
            while at + n < wanted.len()
                && place + n < self.data.len()
                && self.data.get(place + n) == wanted.get(at + n)
            {
                n += 1;
            }
            if n > best.0 {
                best = (n, place);
            }
            if at + n == wanted.len() {
                break;
            }
        }
        best
    }
}

fn written(wanted: &[u8], first: usize, end: usize, own: &mut Vec<Vec<u8>>) -> Vec<u8> {
    if end > first {
        let bytes = wanted.get(first..end).unwrap_or_default().to_vec();
        own.push(bytes.clone());
        let mut out = number((end - first) * 2);
        out.extend_from_slice(&bytes);
        out
    } else {
        Vec::new()
    }
}

pub fn steps(wanted: &[u8], finder: &Finder, own: &mut Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0usize;
    let mut first = 0usize;
    while at < wanted.len() {
        let (n, place) = finder.longest(wanted, at);
        if n > 0 {
            out.extend(written(wanted, first, at, own));
            out.extend(number(n * 2 + 1));
            out.extend(number(place));
            at += n;
            first = at;
        } else {
            at += 1;
        }
    }
    out.extend(written(wanted, first, at, own));
    out
}

/// The recipe bytes and the stretches of this restored script that were
/// written anew.
pub fn recipe_sections(
    english: &Pack,
    restored: &[(u32, Section)],
    ds: &DsCartridge,
) -> CResult<(Vec<u8>, Vec<Vec<u8>>)> {
    let sections: Vec<&Section> = restored
        .iter()
        .filter(|(_, section)| !section.name.ends_with(".starts"))
        .map(|(_, section)| section)
        .collect();
    let mut starts: HashMap<String, &[u8]> = HashMap::new();
    for (_, section) in restored {
        if let Some(name) = section.name.strip_suffix(".starts") {
            starts.insert(name.to_owned(), section.data.as_slice());
        }
    }
    let mut names = Vec::with_capacity(sections.len());
    let mut kinds = HashMap::new();
    for section in &sections {
        let kind = if starts.contains_key(&section.name) {
            TEXTS
        } else if WIDE_SECTIONS.contains(&section.name.as_str()) {
            WIDE
        } else {
            PLAIN
        };
        names.push(section.name.clone());
        kinds.insert(section.name.clone(), kind);
    }
    let finder = Finder::new(&taken_from(english, &names, &kinds, ds)?);
    let mut own = Vec::new();
    let mut out = Vec::new();
    out.extend(pack_u16s(&[u16::try_from(sections.len())
        .map_err(|_| "too many restored sections")?]));
    for section in sections {
        let name = &section.name;
        let name_bytes = name.as_bytes();
        out.push(u8::try_from(name_bytes.len()).map_err(|_| format!("{name}: name is too long"))?);
        out.extend_from_slice(name_bytes);
        let element =
            u16::try_from(section.element).map_err(|_| format!("{name}: element is too large"))?;
        out.extend_from_slice(&element.to_le_bytes());
        let kind = *kinds
            .get(name)
            .ok_or_else(|| format!("no kind for section {name}"))?;
        out.push(kind);
        if kind == TEXTS {
            let start_data = starts
                .get(name)
                .ok_or_else(|| format!("{name}: no starts"))?;
            let starts_u32 = read_u32s(start_data)?;
            if starts_u32.is_empty() {
                return Err(format!("{name}: starts are empty"));
            }
            let mut diffs = Vec::new();
            for pair in starts_u32.windows(2) {
                let diff = pair
                    .get(1)
                    .ok_or_else(|| format!("{name}: starts pair is short"))?
                    .checked_sub(pair[0])
                    .ok_or_else(|| format!("{name}: starts go backwards"))?;
                diffs.push(
                    u16::try_from(diff)
                        .map_err(|_| format!("{name}: block is too long for a recipe"))?,
                );
            }
            out.extend(pack_u16s(&[u16::try_from(starts_u32.len() - 1)
                .map_err(|_| format!("{name}: too many blocks"))?]));
            out.extend(pack_u16s(&diffs));
        }
        let mut data = section.data.clone();
        if kind == WIDE {
            let numbers = read_u16s(&data)?;
            if numbers.iter().any(|number| *number >= 0xFF && *number != 0xFFFF) {
                return Err(format!("{name} has other numbers"));
            }
            data = numbers
                .iter()
                .map(|number| (*number & 0xFF) as u8)
                .collect();
        }
        out.extend_from_slice(
            &u32::try_from(data.len())
                .map_err(|_| format!("{name}: data is too long for a recipe"))?
                .to_le_bytes(),
        );
        out.extend(steps(&data, &finder, &mut own));
    }
    Ok((out, own))
}

/// The recipe for a restored `Pack` beside its English sections.
pub fn recipe(
    english: &Pack,
    restored: &Pack,
    ds: &DsCartridge,
) -> CResult<(Vec<u8>, Vec<Vec<u8>>)> {
    let english_sections: Vec<(u32, Section)> = english
        .sections
        .iter()
        .cloned()
        .map(|section| (BOTH, section))
        .collect();
    let restored_sections = pack::restored_beside(&english_sections, restored)?;
    recipe_sections(english, &restored_sections, ds)
}

/// Makes the C recipe of a `game.dat` that is already there, and writes it to
/// `path`. Returns its bytes and how many of them were written anew.
pub fn write(
    source: &Path,
    path: &Path,
    checked: &Checked,
    ds: &DsCartridge,
) -> CResult<(usize, usize)> {
    let sections: Vec<(u32, Section)> = pack::read(source)?
        .into_iter()
        .filter(|(language, _)| *language != RESTORED)
        .collect();
    let mut english = Pack::new();
    for (language, section) in &sections {
        if *language == BOTH || *language == ENGLISH {
            english.raw(&section.name, &section.data, section.element)?;
        }
    }
    let restored = build::build(&english, checked)?;
    let (data, own) = recipe(&english, &restored, ds)?;
    let own_bytes = own.iter().map(Vec::len).sum::<usize>();
    let mut text = String::from(
        "/* made by tools/convert/restored/recipe.py */\n#include \"restored.h\"\n\nconst u8 restored_recipe[] = {\n",
    );
    for chunk in data.chunks(32) {
        let line: Vec<String> = chunk.iter().map(u8::to_string).collect();
        text.push_str(&line.join(","));
        text.push_str(",\n");
    }
    text.push_str("};\nconst size_t restored_recipe_bytes = sizeof restored_recipe;\n");
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    println!(
        "{}: {} bytes, of them {} written anew",
        path.display(),
        data.len(),
        own_bytes
    );
    Ok((data.len(), own_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_steps_take_shared_bytes() -> CResult<()> {
        assert_eq!(number(0), vec![0]);
        assert_eq!(number(127), vec![127]);
        assert_eq!(number(128), vec![0x80, 1]);
        assert_eq!(number(300), vec![0xAC, 2]);
        let finder = Finder::new(b"hello world");
        let mut own = Vec::new();
        let out = steps(b"hello", &finder, &mut own);
        assert_eq!(out, vec![11, 0]);
        assert!(own.is_empty());
        let mut own = Vec::new();
        let out = steps(b"abc", &finder, &mut own);
        assert_eq!(out, vec![6, b'a', b'b', b'c']);
        assert_eq!(own, vec![b"abc".to_vec()]);
        assert!(restored_number(',').is_ok());
        assert_eq!(ds::FILE, "Chrono Trigger (USA) (En,Fr).nds");
        Ok(())
    }
}

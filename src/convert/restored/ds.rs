//! `convert/restored/ds.py`: the English texts of the DS version, from the
//! player's own cartridge.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::convert::bytes::{read_u16, read_u32};
use crate::convert::cartridge::sha1_hex;
use crate::convert::CResult;

pub const FILE: &str = "Chrono Trigger (USA) (En,Fr).nds";
pub const SHA1: &str = "11f9e8204e484eab42181b210c9f214584be75bf";
pub const GAME: &[u8; 4] = b"YQUE";
const FILE_NAMES_AT: usize = 0x40;
const FOLDER: u8 = 0x80;
const NAME_BYTES: u8 = 0x7F;
const NUMBER: u16 = 0x0FFF;
pub(crate) const LANGUAGES: usize = 4;
pub(crate) const ENGLISH: usize = 1;
pub(crate) const ARCHIVE_HEAD: usize = 16;
const FONT_TABLE: usize = 12;
const FONT_COUNT: usize = 8;
const NO_LETTER: u16 = 0xFFFF;
const FIRST_CHARACTER: u32 = 0x20;
const PAUSE: u32 = 0x195;
const PAUSE_ENDS: u32 = 0x196;
const PAGE_TURNS: u32 = 0x197;
const CLOSES: u32 = 0x198;
/// The text codes whose wording the DS font knows, in number order.
pub(crate) const CODES: &[(u32, &str)] = &[
    (0x38, " "),
    (0x56, "—"),
    (0x62, "♪"),
    (0x70, " "),
    (0x72, "x"),
    (0x16F, "{number}"),
    (0x177, "{Crono}"),
    (0x178, "{Marle}"),
    (0x179, "{Lucca}"),
    (0x17A, "{Robo}"),
    (0x17B, "{Frog}"),
    (0x17C, "{Ayla}"),
    (0x17D, "{Magus}"),
    (0x17E, "{Epoch}"),
    (0x17F, "{page}"),
    (0x180, "{notice}"),
    (0x181, "{item}"),
    (0x182, "{first}"),
    (0x183, "{second}"),
    (0x184, "{third}"),
    (0x188, "{crono}"),
];
/// The text codes around answers which the touch screen uses.
pub(crate) const UNSEEN: &[u32] = &[
    0x7A, 0x7F, 0x8D, 0x18A, 0x18B, 0x18C, 0x18D, 0x18E, 0x18F, 0x190, 0x191, 0x192, 0x193,
];

#[must_use]
pub fn there(references: &Path) -> bool {
    references.join(FILE).is_file()
}

fn unseen(number: u32) -> bool {
    UNSEEN.contains(&number)
}

fn code_of(number: u32) -> Option<&'static str> {
    CODES
        .iter()
        .find(|(code, _)| *code == number)
        .map(|(_, shown)| *shown)
}

pub struct DsCartridge {
    data: Vec<u8>,
    files: BTreeMap<String, u32>,
    order: Vec<String>,
    places: usize,
    characters: HashMap<u32, char>,
}

impl DsCartridge {
    pub fn load(path: &Path) -> CResult<Self> {
        let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::from_bytes(data).map_err(|error| format!("wrong dump: {} ({error})", path.display()))
    }

    pub fn from_bytes(data: Vec<u8>) -> CResult<Self> {
        let digest = sha1_hex(&data);
        if digest != SHA1 || data.get(12..16) != Some(GAME) {
            return Err(String::from("wrong dump"));
        }
        Self::parse(data)
    }

    #[cfg(test)]
    pub(crate) fn from_bytes_unchecked(data: Vec<u8>) -> CResult<Self> {
        Self::parse(data)
    }

    fn parse(data: Vec<u8>) -> CResult<Self> {
        let names = usize::try_from(read_u32(&data, FILE_NAMES_AT)?)
            .map_err(|_| "bad names place")?;
        let places = usize::try_from(read_u32(&data, FILE_NAMES_AT + 8)?)
            .map_err(|_| "bad file places")?;
        let mut files = BTreeMap::new();
        let mut order = Vec::new();
        folder(&data, names, 0, "", &mut files, &mut order)?;
        let characters = characters(&data, &files, places)?;
        Ok(Self {
            data,
            files,
            order,
            places,
            characters,
        })
    }

    pub fn file(&self, name: &str) -> CResult<&[u8]> {
        let number = usize::try_from(
            *self
                .files
                .get(name)
                .ok_or_else(|| format!("no DS file {name}"))?,
        )
        .map_err(|_| "bad DS file number")?;
        let at = self
            .places
            .checked_add(number.checked_mul(8).ok_or("DS file number overflow")?)
            .ok_or("DS file number overflow")?;
        let start = usize::try_from(read_u32(&self.data, at)?)
            .map_err(|_| "bad DS file start")?;
        let end = usize::try_from(read_u32(&self.data, at + 4)?)
            .map_err(|_| "bad DS file end")?;
        self.data
            .get(start..end)
            .ok_or_else(|| format!("DS file {name} is outside the image"))
    }

    pub fn archives(&self) -> Vec<String> {
        self.files
            .keys()
            .filter(|name| name.starts_with("msg/big/") && name.ends_with(".msg"))
            .filter_map(|name| name.get(8..name.len().saturating_sub(4)).map(str::to_owned))
            .collect()
    }

    /// The files in the order in which the cartridge's table lists them.
    #[must_use]
    pub fn file_names(&self) -> &[String] {
        &self.order
    }

    #[must_use]
    pub fn characters(&self) -> &HashMap<u32, char> {
        &self.characters
    }

    pub fn messages(&self, archive: &str) -> CResult<Vec<String>> {
        let data = self.file(&format!("msg/big/{archive}.msg"))?;
        let first = usize::try_from(read_u32(data, ARCHIVE_HEAD)?)
            .map_err(|_| "bad archive head")?;
        if first < ARCHIVE_HEAD || !(first - ARCHIVE_HEAD).is_multiple_of(4) {
            return Err(String::from("bad DS archive head"));
        }
        let count = (first - ARCHIVE_HEAD) / 4;
        let mut starts = Vec::with_capacity(count + 1);
        for n in 0..count {
            let at = ARCHIVE_HEAD + n * 4;
            starts.push(usize::try_from(read_u32(data, at)?).map_err(|_| "bad text start")?);
        }
        starts.push(data.len());
        let mut out = Vec::new();
        let mut n = ENGLISH;
        while n + 1 < starts.len() {
            let raw = data
                .get(starts[n]..starts[n + 1])
                .ok_or_else(|| format!("DS text {n} is outside the archive"))?;
            out.push(decode_text(raw, &self.characters)?);
            n += LANGUAGES;
        }
        Ok(out)
    }
}

fn folder(
    data: &[u8],
    names: usize,
    number: u16,
    path: &str,
    files: &mut BTreeMap<String, u32>,
    order: &mut Vec<String>,
) -> CResult<()> {
    let entry = names
        .checked_add(usize::from(number) * 8)
        .ok_or("DS names table overflow")?;
    let subtable = usize::try_from(read_u32(data, entry)?)
        .map_err(|_| "bad DS subtable")?;
    let mut file = u32::from(read_u16(data, entry + 4)?);
    let mut at = names
        .checked_add(subtable)
        .ok_or("DS names table overflow")?;
    loop {
        let first = *data.get(at).ok_or("DS directory is short")?;
        if first == 0 {
            break;
        }
        let size = usize::from(first & NAME_BYTES);
        let name_bytes = data
            .get(at + 1..at + 1 + size)
            .ok_or("DS file name is short")?;
        let name = std::str::from_utf8(name_bytes).map_err(|_| "DS file name is not ASCII")?;
        let is_folder = first & FOLDER != 0;
        at += 1 + size;
        if is_folder {
            let child = read_u16(data, at)? & NUMBER;
            at += 2;
            let full = format!("{path}{name}/");
            folder(data, names, child, &full, files, order)?;
        } else {
            let full = format!("{path}{name}");
            files.insert(full.clone(), file);
            order.push(full);
            file = file.checked_add(1).ok_or("DS file number overflow")?;
        }
    }
    Ok(())
}

fn characters(
    data: &[u8],
    files: &BTreeMap<String, u32>,
    places: usize,
) -> CResult<HashMap<u32, char>> {
    let number = usize::try_from(
        *files
            .get("msg/big/msgcmn.fnt")
            .ok_or("DS cartridge has no msg/big/msgcmn.fnt")?,
    )
    .map_err(|_| "bad DS font file number")?;
    let at = places
        .checked_add(number.checked_mul(8).ok_or("DS file number overflow")?)
        .ok_or("DS file number overflow")?;
    let start = usize::try_from(read_u32(data, at)?).map_err(|_| "bad DS font start")?;
    let end = usize::try_from(read_u32(data, at + 4)?).map_err(|_| "bad DS font end")?;
    let font = data.get(start..end).ok_or("DS font is outside the image")?;
    let count = usize::from(read_u16(font, FONT_COUNT)?);
    let mut found = HashMap::new();
    for character in 0..count.min(0x7F) {
        let number = read_u16(font, FONT_TABLE + character * 2)?;
        if number == NO_LETTER {
            continue;
        }
        let codepoint = u32::try_from(character).map_err(|_| "bad character")?;
        if codepoint < FIRST_CHARACTER && character != 0 && character != 10 {
            continue;
        }
        if let Some(letter) = char::from_u32(codepoint) {
            found.entry(u32::from(number)).or_insert(letter);
        }
    }
    Ok(found)
}

fn surrogate_escape(data: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < data.len() {
        match std::str::from_utf8(&data[at..]) {
            Ok(text) => {
                out.extend(text.chars().map(|letter| letter as u32));
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                if valid > 0
                    && let Ok(text) = std::str::from_utf8(&data[at..at + valid])
                {
                    out.extend(text.chars().map(|letter| letter as u32));
                }
                let bad = at + valid;
                let Some(&byte) = data.get(bad) else {
                    break;
                };
                out.push(0xDC00 + u32::from(byte));
                at = bad + 1;
            }
        }
    }
    out
}

fn decode_text(raw: &[u8], characters: &HashMap<u32, char>) -> CResult<String> {
    let mut out: Vec<Option<String>> = Vec::new();
    for number in surrogate_escape(raw) {
        if unseen(number) {
            continue;
        }
        if number == PAUSE_ENDS {
            let at = out
                .iter()
                .rposition(Option::is_none)
                .ok_or("DS pause has no start")?;
            let mut hex = String::new();
            for piece in out.get(at + 1..).unwrap_or(&[]) {
                let piece = piece
                    .as_deref()
                    .ok_or("DS pause length has another pause")?;
                hex.push_str(piece);
            }
            let wait = u32::from_str_radix(&hex, 16)
                .map_err(|_| format!("DS pause length is not hexadecimal: {hex:?}"))?;
            out.truncate(at);
            out.push(Some(format!("{{wait {wait}}}")));
            continue;
        }
        if number == PAUSE {
            out.push(None);
            continue;
        }
        if number == PAGE_TURNS {
            out.push(Some(String::from("{on}")));
            continue;
        }
        if number == CLOSES {
            out.push(Some(String::from("{wait 0}")));
            continue;
        }
        if let Some(text) = code_of(number) {
            out.push(Some(text.to_owned()));
            continue;
        }
        if let Some(&letter) = characters.get(&number) {
            if letter == '\0' {
                break;
            }
            out.push(Some(letter.to_string()));
            continue;
        }
        out.push(Some(format!("{{ds:{number:x}}}")));
    }
    Ok(out.into_iter().flatten().collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> Vec<u8> {
        let mut data = vec![0u8; 0x400];
        data[12..16].copy_from_slice(GAME);
        let names = 0x100usize;
        let places = 0x80usize;
        data[0x40..0x44].copy_from_slice(&(names as u32).to_le_bytes());
        data[0x48..0x4C].copy_from_slice(&(places as u32).to_le_bytes());
        let entries = [(0x40usize, 0u16, 0u16), (0x50, 0, 1), (0x60, 0, 2)];
        for (dir, (sub, first, parent)) in entries.iter().enumerate() {
            let at = names + dir * 8;
            data[at..at + 4].copy_from_slice(&(*sub as u32).to_le_bytes());
            data[at + 4..at + 6].copy_from_slice(&first.to_le_bytes());
            data[at + 6..at + 8].copy_from_slice(&parent.to_le_bytes());
        }
        let mut write_dir = |dir_offset: usize, entries: &[(&str, bool, u16)]| {
            let mut at = names + dir_offset;
            for (name, is_folder, child) in entries {
                let size = name.len() as u8;
                data[at] = size | if *is_folder { FOLDER } else { 0 };
                data[at + 1..at + 1 + name.len()].copy_from_slice(name.as_bytes());
                at += 1 + name.len();
                if *is_folder {
                    data[at..at + 2].copy_from_slice(&child.to_le_bytes());
                    at += 2;
                }
            }
            data[at] = 0;
        };
        write_dir(0x40, &[("msg", true, 1)]);
        write_dir(0x50, &[("big", true, 2)]);
        write_dir(0x60, &[("msgcmn.fnt", false, 0), ("msg.msg", false, 1)]);
        let font_at = 0x200usize;
        let mut font = vec![0xFFu8; 12 + 0x7F * 2];
        font[8..10].copy_from_slice(&0x7Fu16.to_le_bytes());
        font[12..14].copy_from_slice(&0u16.to_le_bytes());
        font[12 + 0x41 * 2..12 + 0x42 * 2].copy_from_slice(&0x100u16.to_le_bytes());
        let texts: Vec<Vec<u8>> = vec![
            vec![0],
            {
                let mut text = Vec::new();
                text.extend_from_slice("\u{100}".as_bytes());
                text.push(0);
                text
            },
            vec![0],
            vec![0],
            vec![0],
        ];
        let first_offset = (ARCHIVE_HEAD + texts.len() * 4) as u32;
        let mut starts = Vec::new();
        let mut current = first_offset;
        for text in &texts {
            starts.push(current);
            current += text.len() as u32;
        }
        let mut archive = vec![0u8; ARCHIVE_HEAD];
        for start in &starts {
            archive.extend_from_slice(&start.to_le_bytes());
        }
        for text in &texts {
            archive.extend_from_slice(text);
        }
        let archive_at = 0x300usize;
        data[places..places + 4].copy_from_slice(&(font_at as u32).to_le_bytes());
        data[places + 4..places + 8]
            .copy_from_slice(&((font_at + font.len()) as u32).to_le_bytes());
        data[places + 8..places + 12].copy_from_slice(&(archive_at as u32).to_le_bytes());
        data[places + 12..places + 16]
            .copy_from_slice(&((archive_at + archive.len()) as u32).to_le_bytes());
        data[font_at..font_at + font.len()].copy_from_slice(&font);
        data[archive_at..archive_at + archive.len()].copy_from_slice(&archive);
        data
    }

    #[test]
    fn ds_reads_nitrofs_font_and_messages() -> CResult<()> {
        let ds = DsCartridge::from_bytes_unchecked(synthetic())?;
        assert_eq!(ds.archives(), vec![String::from("msg")]);
        assert_eq!(
            ds.file_names(),
            &[
                String::from("msg/big/msgcmn.fnt"),
                String::from("msg/big/msg.msg")
            ]
        );
        let messages = ds.messages("msg")?;
        assert_eq!(messages.first().map(String::as_str), Some("A"));
        assert_eq!(messages.len(), 1);
        assert_eq!(ds.characters().get(&0x100), Some(&'A'));
        assert!(code_of(0x177) == Some("{Crono}"));
        assert!(unseen(0x7A));
        let _ = there(Path::new("."));
        Ok(())
    }
}

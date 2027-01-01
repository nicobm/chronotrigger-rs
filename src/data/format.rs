//! The `game.dat` container format (`native/ct/src/data/data.c` and
//! `native/ct/tools/convert/pack.py`).
//!
//! `FileHeader`: magic `CTDATA\0\0` (8 bytes), then four little-endian `u32`:
//! format (2), unused, section count, total file bytes. Every section header
//! is 60 bytes: `name[40]`, language, element bytes, element count, file
//! offset, byte length. Sections start on 16-byte boundaries.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::system::types::Language;

pub const MAGIC: [u8; 8] = *b"CTDATA\0\0";
pub const FORMAT: u32 = 2;
pub const NAME_BYTES: usize = 40;
pub const FILE_HEADER_BYTES: usize = 24;
pub const SECTION_HEADER_BYTES: usize = NAME_BYTES + 20;
pub const ALIGNMENT: usize = 16;

pub const FOR_BOTH: u32 = 0;
pub const FOR_ENGLISH: u32 = 1;
pub const FOR_JAPANESE: u32 = 2;
pub const FOR_RESTORED: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataError {
    Missing,
    TooShort,
    BadMagic,
    WrongFormat(u32),
    BadLength,
    MissingSection(String),
    WrongShape {
        name: String,
        expected: usize,
        found: usize,
        expected_count: u32,
        found_count: u32,
    },
    BadSectionBounds(String),
    BadBlocks(String),
    BadEncoding(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(f, "game.dat is missing, or not this game's"),
            Self::TooShort => write!(f, "game.dat is cut short"),
            Self::BadMagic => write!(f, "game.dat is missing, or not this game's"),
            Self::WrongFormat(v) => {
                write!(f, "game.dat is made for another version of the game (format {v})")
            }
            Self::BadLength => write!(f, "game.dat is cut short"),
            Self::MissingSection(name) => write!(f, "game.dat: a section is missing: {name}"),
            Self::WrongShape {
                name,
                expected,
                found,
                expected_count,
                found_count,
            } => write!(
                f,
                "game.dat: section {name} has wrong shape (element {found} vs {expected}, count \
                 {found_count} vs {expected_count})"
            ),
            Self::BadSectionBounds(name) => {
                write!(f, "game.dat: section {name} points outside the file")
            }
            Self::BadBlocks(name) => write!(f, "game.dat: block set {name} is malformed"),
            Self::BadEncoding(name) => write!(f, "game.dat: section name is not ASCII: {name}"),
        }
    }
}

impl std::error::Error for DataError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHeader {
    pub magic: [u8; 8],
    pub format: u32,
    pub none: u32,
    pub sections: u32,
    pub bytes: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionHeader {
    pub name: String,
    pub language: u32,
    pub element: u32,
    pub count: u32,
    pub at: u32,
    pub bytes: u32,
}

/// A section of blocks of different lengths, one after the other.
#[derive(Clone, Debug, Default)]
pub struct BlockSet<'a> {
    starts: Vec<u32>,
    bytes: &'a [u8],
}


impl<'a> BlockSet<'a> {
    #[cfg(test)]
    pub(crate) fn from_parts(starts: Vec<u32>, bytes: &'a [u8]) -> Self {
        Self { starts, bytes }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn get(&self, n: usize) -> Option<&'a [u8]> {
        let start = usize::try_from(*self.starts.get(n)?).ok()?;
        let end = usize::try_from(*self.starts.get(n + 1)?).ok()?;
        self.bytes.get(start..end)
    }
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let raw = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn parse_name(raw: &[u8]) -> Result<String, DataError> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let name = raw
        .get(..end)
        .ok_or(DataError::TooShort)?
        .to_vec();
    let text = String::from_utf8(name)
        .map_err(|_| DataError::BadEncoding(String::from("<non-utf8>")))?;
    if !text.is_ascii() {
        return Err(DataError::BadEncoding(text));
    }
    Ok(text)
}

/// The parsed `game.dat` file plus the selected language. The immutable file
/// bytes are shared with every table borrow; the language choice is atomic so
/// the render/audio sides can read the same table storage safely.
#[derive(Debug)]
pub struct Data {
    file: Vec<u8>,
    header: FileHeader,
    sections: Vec<SectionHeader>,
    restored: Vec<usize>,
    restored_there: bool,
    language: AtomicU8,
    in_restored: AtomicBool,
}

impl Data {
    /// Parses a `game.dat` image, validating headers and section bounds.
    pub fn from_bytes(file: Vec<u8>) -> Result<Self, DataError> {
        if file.len() < FILE_HEADER_BYTES {
            return Err(DataError::TooShort);
        }
        let raw_magic = file.get(0..8).ok_or(DataError::TooShort)?;
        let mut magic = [0u8; 8];
        magic.copy_from_slice(raw_magic);
        if magic != MAGIC {
            return Err(DataError::BadMagic);
        }
        let format = read_u32(&file, 8).ok_or(DataError::TooShort)?;
        if format != FORMAT {
            return Err(DataError::WrongFormat(format));
        }
        let none = read_u32(&file, 12).ok_or(DataError::TooShort)?;
        let section_count = read_u32(&file, 16).ok_or(DataError::TooShort)?;
        let total_bytes = read_u32(&file, 20).ok_or(DataError::TooShort)?;
        if usize::try_from(total_bytes).ok() != Some(file.len()) {
            return Err(DataError::BadLength);
        }
        let header = FileHeader {
            magic,
            format,
            none,
            sections: section_count,
            bytes: total_bytes,
        };
        let table_bytes = usize::try_from(section_count)
            .ok()
            .and_then(|n| n.checked_mul(SECTION_HEADER_BYTES))
            .and_then(|n| n.checked_add(FILE_HEADER_BYTES))
            .ok_or(DataError::TooShort)?;
        if table_bytes > file.len() {
            return Err(DataError::TooShort);
        }
        let mut sections = Vec::with_capacity(section_count as usize);
        for n in 0..section_count as usize {
            let base = FILE_HEADER_BYTES + n * SECTION_HEADER_BYTES;
            let name_raw = file
                .get(base..base + NAME_BYTES)
                .ok_or(DataError::TooShort)?;
            let name = parse_name(name_raw)?;
            let language = read_u32(&file, base + NAME_BYTES).ok_or(DataError::TooShort)?;
            let element = read_u32(&file, base + NAME_BYTES + 4).ok_or(DataError::TooShort)?;
            let count = read_u32(&file, base + NAME_BYTES + 8).ok_or(DataError::TooShort)?;
            let at = read_u32(&file, base + NAME_BYTES + 12).ok_or(DataError::TooShort)?;
            let bytes = read_u32(&file, base + NAME_BYTES + 16).ok_or(DataError::TooShort)?;
            let header_section = SectionHeader {
                name,
                language,
                element,
                count,
                at,
                bytes,
            };
            let start = usize::try_from(at).map_err(|_| DataError::BadSectionBounds(header_section.name.clone()))?;
            let len = usize::try_from(bytes)
                .map_err(|_| DataError::BadSectionBounds(header_section.name.clone()))?;
            if start.checked_add(len).is_none_or(|end| end > file.len()) {
                return Err(DataError::BadSectionBounds(header_section.name));
            }
            sections.push(header_section);
        }

        let mut restored: Vec<usize> = (0..sections.len()).collect();
        let mut restored_there = false;
        for (n, section) in sections.iter().enumerate() {
            for (own, candidate) in sections.iter().enumerate() {
                if candidate.language == FOR_RESTORED
                    && section.language != FOR_JAPANESE
                    && candidate.name == section.name
                {
                    if let Some(slot) = restored.get_mut(n) {
                        *slot = own;
                    }
                    restored_there = true;
                }
            }
        }

        Ok(Self {
            file,
            header,
            sections,
            restored,
            restored_there,
            language: AtomicU8::new(FOR_ENGLISH as u8),
            in_restored: AtomicBool::new(false),
        })
    }

    #[must_use]
    pub fn header(&self) -> &FileHeader {
        &self.header
    }

    #[must_use]
    pub fn sections(&self) -> &[SectionHeader] {
        &self.sections
    }

    #[must_use]
    pub fn restored_there(&self) -> bool {
        self.restored_there
    }

    #[must_use]
    pub fn has(&self, of: Language) -> bool {
        match of {
            Language::Restored => self.restored_there,
            Language::English | Language::Japanese => true,
        }
    }

    /// Select the language for subsequent table lookups (`data_language`).
    pub fn set_language(&self, of: Language) {
        let language = if of == Language::Japanese {
            FOR_JAPANESE
        } else {
            FOR_ENGLISH
        };
        self.language.store(language as u8, Ordering::Relaxed);
        self.in_restored
            .store(of == Language::Restored && self.restored_there, Ordering::Relaxed);
    }

    #[must_use]
    pub fn language(&self) -> Language {
        let lang = u32::from(self.language.load(Ordering::Relaxed));
        if self.in_restored.load(Ordering::Relaxed) {
            return Language::Restored;
        }
        if lang == FOR_JAPANESE {
            Language::Japanese
        } else {
            Language::English
        }
    }

    fn find(
        &self,
        name: &str,
        language: u32,
        in_restored: bool,
    ) -> Result<&SectionHeader, DataError> {
        for (n, section) in self.sections.iter().enumerate() {
            if (section.language == FOR_BOTH || section.language == language)
                && section.name == name
            {
                let index = if in_restored {
                    self.restored.get(n).copied().unwrap_or(n)
                } else {
                    n
                };
                return self
                    .sections
                    .get(index)
                    .ok_or_else(|| DataError::MissingSection(name.to_owned()));
            }
        }
        Err(DataError::MissingSection(name.to_owned()))
    }

    fn lookup_section(
        &self,
        name: &str,
        language: u32,
        in_restored: bool,
    ) -> Result<&SectionHeader, DataError> {
        let section = self.find(name, language, in_restored)?;
        let end = section
            .at
            .checked_add(section.bytes)
            .ok_or_else(|| DataError::BadSectionBounds(name.to_owned()))?;
        if usize::try_from(end).ok().is_none_or(|end| end > self.file.len()) {
            return Err(DataError::BadSectionBounds(name.to_owned()));
        }
        Ok(section)
    }

    /// Raw bytes and element count of a typed section, matching
    /// `data_section(name, sizeof(T), count, &found)`.
    pub fn section_bytes(
        &self,
        name: &str,
        element_size: usize,
        expected_count: u32,
    ) -> Result<(&[u8], u32), DataError> {
        let language = u32::from(self.language.load(Ordering::Relaxed));
        let in_restored = self.in_restored.load(Ordering::Relaxed);
        self.section_bytes_in(name, language, in_restored, element_size, expected_count)
    }

    fn section_bytes_in(
        &self,
        name: &str,
        language: u32,
        in_restored: bool,
        element_size: usize,
        expected_count: u32,
    ) -> Result<(&[u8], u32), DataError> {
        let section = self.lookup_section(name, language, in_restored)?;
        let expected_element = u32::try_from(element_size).unwrap_or(u32::MAX);
        let product = u64::from(section.element) * u64::from(section.count);
        if section.element != expected_element
            || (expected_count != 0 && section.count != expected_count)
            || product != u64::from(section.bytes)
        {
            return Err(DataError::WrongShape {
                name: name.to_owned(),
                expected: element_size,
                found: section.element as usize,
                expected_count,
                found_count: section.count,
            });
        }
        let start = usize::try_from(section.at)
            .map_err(|_| DataError::BadSectionBounds(name.to_owned()))?;
        let len = usize::try_from(section.bytes)
            .map_err(|_| DataError::BadSectionBounds(name.to_owned()))?;
        let bytes = self
            .file
            .get(start..start + len)
            .ok_or_else(|| DataError::BadSectionBounds(name.to_owned()))?;
        Ok((bytes, section.count))
    }

    /// Raw bytes and element count of a section for a given language,
    /// regardless of the selected one (`data_section_of`). The restored
    /// overlay is not applied.
    pub fn section_bytes_of(
        &self,
        japanese: bool,
        name: &str,
        element_size: usize,
        expected_count: u32,
    ) -> Result<(&[u8], u32), DataError> {
        let language = if japanese { FOR_JAPANESE } else { FOR_ENGLISH };
        self.section_bytes_in(name, language, false, element_size, expected_count)
    }

    /// A set of variable-length blocks (`data_blocks`): `name.starts` holds
    /// `u32` offsets and `name` holds the bytes.
    pub fn blocks(&self, name: &str, expected_count: u32) -> Result<BlockSet<'_>, DataError> {
        let starts_name = format!("{name}.starts");
        let starts_expected = if expected_count == 0 {
            0
        } else {
            expected_count.saturating_add(1)
        };
        let (starts_bytes, starts) = self.section_bytes(&starts_name, 4, starts_expected)?;
        let (bytes, _) = self.section_bytes(name, 1, 0)?;
        if starts == 0 {
            return Err(DataError::BadBlocks(name.to_owned()));
        }
        let count = usize::try_from(starts)
            .map_err(|_| DataError::BadBlocks(name.to_owned()))?;
        let mut offsets = Vec::with_capacity(count);
        for n in 0..count {
            let at = n * 4;
            offsets.push(
                read_u32(starts_bytes, at).ok_or_else(|| DataError::BadBlocks(name.to_owned()))?,
            );
        }
        let bytes_len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let monotonic = offsets.windows(2).all(|pair| {
            matches!(pair, [a, b] if a <= b)
        }) && offsets.first().is_some_and(|&first| first == 0)
            && offsets.last().is_some_and(|&last| last == bytes_len);
        if !monotonic {
            return Err(DataError::BadBlocks(name.to_owned()));
        }
        Ok(BlockSet { starts: offsets, bytes })
    }

    /// Parse a section of fixed-size records for the selected language.
    pub fn records<T: crate::data::cursor::DataRecord>(
        &self,
        name: &str,
        expected_count: u32,
    ) -> Result<Vec<T>, DataError> {
        let (bytes, _) = self.section_bytes(name, T::SIZE, expected_count)?;
        crate::data::cursor::parse_records(bytes)
    }

    /// Parse a section of fixed-size records for an explicit language.
    pub fn records_of<T: crate::data::cursor::DataRecord>(
        &self,
        japanese: bool,
        name: &str,
        expected_count: u32,
    ) -> Result<Vec<T>, DataError> {
        let (bytes, _) = self.section_bytes_of(japanese, name, T::SIZE, expected_count)?;
        crate::data::cursor::parse_records(bytes)
    }

    /// Total bytes of the file, for quick-save identity.
    #[must_use]
    pub fn size(&self) -> u32 {
        self.header.bytes
    }

    /// FNV-1a print of all bytes (`data_print` / `print_of`).
    #[must_use]
    pub fn print(&self) -> u32 {
        crate::system::print::print_of(&self.file)
    }
}

/// One section to write into a new `game.dat` image, as `pack.py` builds them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionSpec {
    pub name: String,
    pub language: u32,
    pub element: u32,
    pub data: Vec<u8>,
}

impl SectionSpec {
    #[must_use]
    pub fn new(name: &str, language: u32, element: u32, data: Vec<u8>) -> Self {
        Self {
            name: name.to_owned(),
            language,
            element,
            data,
        }
    }
}

/// Writes the CTDATA container (`write_sections` in `pack.py`): 16-byte
/// aligned section bodies, 60-byte section headers and the total size.
pub fn build_ctdata(sections: &[SectionSpec]) -> Result<Vec<u8>, DataError> {
    let head = FILE_HEADER_BYTES
        .checked_add(
            sections
                .len()
                .checked_mul(SECTION_HEADER_BYTES)
                .ok_or(DataError::TooShort)?,
        )
        .ok_or(DataError::TooShort)?;
    let first = head.div_ceil(ALIGNMENT) * ALIGNMENT;
    let mut table = Vec::with_capacity(sections.len() * SECTION_HEADER_BYTES);
    let mut body = Vec::new();
    let mut total = first;
    for section in sections {
        if section.name.is_empty()
            || section.name.len() >= NAME_BYTES
            || !section.name.is_ascii()
            || section.name.as_bytes().contains(&0)
        {
            return Err(DataError::BadEncoding(section.name.clone()));
        }
        if section.element == 0 {
            return Err(DataError::WrongShape {
                name: section.name.clone(),
                expected: 1,
                found: 0,
                expected_count: 0,
                found_count: 0,
            });
        }
        if !section.data.len().is_multiple_of(section.element as usize) {
            return Err(DataError::WrongShape {
                name: section.name.clone(),
                expected: section.element as usize,
                found: section.data.len(),
                expected_count: 0,
                found_count: 0,
            });
        }
        let bytes = u32::try_from(section.data.len()).map_err(|_| DataError::BadLength)?;
        let count = bytes / section.element;
        let at = u32::try_from(total).map_err(|_| DataError::BadLength)?;
        let mut name = [0u8; NAME_BYTES];
        name[..section.name.len()].copy_from_slice(section.name.as_bytes());
        table.extend_from_slice(&name);
        table.extend_from_slice(&section.language.to_le_bytes());
        table.extend_from_slice(&section.element.to_le_bytes());
        table.extend_from_slice(&count.to_le_bytes());
        table.extend_from_slice(&at.to_le_bytes());
        table.extend_from_slice(&bytes.to_le_bytes());
        body.extend_from_slice(&section.data);
        let pad = (ALIGNMENT - section.data.len() % ALIGNMENT) % ALIGNMENT;
        body.extend(std::iter::repeat_n(0u8, pad));
        total = total
            .checked_add(section.data.len() + pad)
            .ok_or(DataError::BadLength)?;
    }
    let total_u32 = u32::try_from(total).map_err(|_| DataError::BadLength)?;
    let sections_u32 = u32::try_from(sections.len()).map_err(|_| DataError::BadLength)?;
    let mut file = Vec::with_capacity(total);
    file.extend_from_slice(&MAGIC);
    file.extend_from_slice(&FORMAT.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&sections_u32.to_le_bytes());
    file.extend_from_slice(&total_u32.to_le_bytes());
    file.extend_from_slice(&table);
    file.resize(first, 0);
    file.extend_from_slice(&body);
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_file(sections: &[(&str, u32, u32, u32, &[u8])]) -> Vec<u8> {
        let head = FILE_HEADER_BYTES + sections.len() * SECTION_HEADER_BYTES;
        let first = head.div_ceil(ALIGNMENT) * ALIGNMENT;
        let mut total = first;
        let mut body = Vec::new();
        let mut table = Vec::new();
        for &(name, language, element, count, data) in sections {
            let mut name_bytes = [0u8; NAME_BYTES];
            let n = name.len().min(NAME_BYTES - 1);
            name_bytes[..n].copy_from_slice(&name.as_bytes()[..n]);
            table.extend_from_slice(&name_bytes);
            table.extend_from_slice(&language.to_le_bytes());
            table.extend_from_slice(&element.to_le_bytes());
            table.extend_from_slice(&count.to_le_bytes());
            table.extend_from_slice(&(total as u32).to_le_bytes());
            table.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(data);
            let pad = (ALIGNMENT - data.len() % ALIGNMENT) % ALIGNMENT;
            body.extend(std::iter::repeat_n(0u8, pad));
            total += data.len() + pad;
        }
        let mut file = Vec::new();
        file.extend_from_slice(&MAGIC);
        file.extend_from_slice(&FORMAT.to_le_bytes());
        file.extend_from_slice(&0u32.to_le_bytes());
        file.extend_from_slice(&(sections.len() as u32).to_le_bytes());
        file.extend_from_slice(&(total as u32).to_le_bytes());
        file.extend_from_slice(&table);
        file.resize(first, 0);
        file.extend_from_slice(&body);
        file
    }

    #[test]
    fn parses_sections_and_widens_language_rows() {
        let mut en_names = vec![b'A'; 16];
        en_names.extend_from_slice(&[0u8; 8]);
        let file = build_file(&[
            ("both", FOR_BOTH, 4, 2, &[1, 0, 0, 0, 2, 0, 0, 0]),
            ("names", FOR_ENGLISH, 24, 1, &en_names),
            ("names", FOR_JAPANESE, 24, 1, &[b'B'; 24]),
        ]);
        let data = Data::from_bytes(file).expect("valid fixture");
        assert!(data.has(Language::English));
        assert!(!data.has(Language::Restored));
        let (bytes, count) = data
            .section_bytes("both", 4, 2)
            .expect("both-language section");
        assert_eq!(count, 2);
        assert_eq!(bytes.len(), 8);
        data.set_language(Language::Japanese);
        let (bytes, _) = data.section_bytes("names", 24, 0).expect("japanese names");
        assert_eq!(bytes[0], b'B');
        data.set_language(Language::English);
        let (bytes, _) = data.section_bytes("names", 24, 0).expect("english names");
        assert_eq!(bytes[0], b'A');
    }

    #[test]
    fn restored_overlay_replaces_english_section() {
        let file = build_file(&[
            ("text", FOR_ENGLISH, 1, 1, b"E"),
            ("text", FOR_RESTORED, 1, 1, b"R"),
        ]);
        let data = Data::from_bytes(file).expect("valid fixture");
        assert!(data.has(Language::Restored));
        data.set_language(Language::Restored);
        let (bytes, _) = data.section_bytes("text", 1, 1).expect("restored text");
        assert_eq!(bytes, b"R");
        data.set_language(Language::Japanese);
        let (bytes, _) = data.section_bytes_of(false, "text", 1, 1).expect("english text");
        assert_eq!(bytes, b"E");
    }

    #[test]
    fn rejects_bad_magic_and_wrong_shape() {
        let file = build_file(&[("n", FOR_BOTH, 2, 1, &[0, 0])]);
        let mut bad = file.clone();
        bad[0] = b'X';
        assert!(matches!(Data::from_bytes(bad), Err(DataError::BadMagic)));
        let data = Data::from_bytes(file).expect("valid fixture");
        assert!(matches!(
            data.section_bytes("n", 4, 1),
            Err(DataError::WrongShape { .. })
        ));
        assert!(matches!(
            data.section_bytes("missing", 1, 0),
            Err(DataError::MissingSection(_))
        ));
    }

    #[test]
    fn writer_round_trips_container_and_restored_overlay() {
        let specs = [
            SectionSpec::new("both", FOR_BOTH, 4, vec![1, 0, 0, 0, 2, 0, 0, 0]),
            SectionSpec::new("text", FOR_ENGLISH, 1, b"hello".to_vec()),
            SectionSpec::new("text", FOR_RESTORED, 1, b"world".to_vec()),
        ];
        let bytes = build_ctdata(&specs).expect("build");
        let data = Data::from_bytes(bytes).expect("parse");
        assert_eq!(data.header().sections, 3);
        assert!(data.has(Language::Restored));
        data.set_language(Language::Restored);
        assert_eq!(data.section_bytes("text", 1, 5).expect("restored").0, b"world");
        data.set_language(Language::English);
        assert_eq!(data.section_bytes("text", 1, 5).expect("english").0, b"hello");
        assert!(build_ctdata(&[SectionSpec::new("bad", FOR_BOTH, 2, vec![1])]).is_err());
    }

    #[test]
    fn parses_blocks() {
        let starts = [0u8, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0];
        let file = build_file(&[
            ("blk.starts", FOR_BOTH, 4, 3, &starts),
            ("blk", FOR_BOTH, 1, 5, b"abcde"),
        ]);
        let data = Data::from_bytes(file).expect("valid fixture");
        let blocks = data.blocks("blk", 2).expect("blocks");
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks.get(0), Some(&b"ab"[..]));
        assert_eq!(blocks.get(1), Some(&b"cde"[..]));
    }
}

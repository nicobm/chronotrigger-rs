//! Typed game-data tables and loaders for every non-sound part of `game.dat`
//! (`native/ct/src/data/*_tables.h`, `*_tables.c`, and `tools/convert/*.py`).
//!
//! Each `*Tables` type mirrors one reference part and its fields keep the C
//! globals' `snake_case` names and reference types. `GameTables` joins them all
//! for one language selection. `Tile`, `Cell` and `Glyph` are the shared
//! picture primitives used by the tables and are read with the same sized
//! explicit little-endian record reader as every other `DataRecord`.

use super::cursor::{DataRecord, Reader, parse_records};
use super::format::{BlockSet, Data, DataError};
pub use crate::video::lines::{Cell, Tile};

pub mod battle_gfx;
pub mod enums;
pub mod field;
pub mod game;
pub mod items;
pub mod menus;
pub mod scenes;
pub mod text;
#[cfg(feature = "touch")]
pub mod touch_texts;
pub mod world;

pub use enums::{
    MenuList, MenuTextCodes, MemberPicture, SceneRoutine, ShellPictureNumber, WorldCommand,
    WorldEngineScript, WorldObjectKind, WorldRoutine, WorldValue,
};
pub use game::GameTables;

// Shared counts from `system/game.h` used by several data parts.
pub const CHARACTERS: usize = 7;
pub const MEMBERS: usize = 3;
pub const NAMES: usize = 8;
pub const NAME_LETTERS: usize = 6;

/// Read a C `bool` stored as one byte (`0` false, non-zero true).
#[inline]
pub(crate) fn read_bool(reader: &mut Reader<'_>) -> Option<bool> {
    Some(reader.u8()? != 0)
}

/// Implement `DataRecord` for a fixed-size C structure.
macro_rules! record {
    ($ty:ty, $size:expr, $reader:ident => $body:block) => {
        impl $crate::data::cursor::DataRecord for $ty {
            const SIZE: usize = $size;

            fn read(
                $reader: &mut $crate::data::cursor::Reader<'_>,
            ) -> Option<Self> {
                Some($body)
            }
        }
    };
}
pub(crate) use record;

/// The picture primitives live in `video::lines` so the game and its data
/// tables share one `Tile` and one `Cell` type.
impl DataRecord for Tile {
    const SIZE: usize = 64;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let mut dots = [[0u8; 8]; 8];
        for row in &mut dots {
            *row = reader.array::<8>()?;
        }
        Some(Self { dots })
    }
}

/// One map cell: tile, palette, priority and the two flips (`Cell` /
/// `nshvc_map_entry`, written by `convert/pictures.py` as `<H4B`).
impl DataRecord for Cell {
    const SIZE: usize = 6;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let tile = reader.u16()?;
        let palette = reader.u8()?;
        let priority = reader.u8()?;
        let hflip = u8::from(read_bool(reader)?);
        let vflip = u8::from(read_bool(reader)?);
        Some(Self {
            tile,
            palette,
            priority,
            hflip,
            vflip,
        })
    }
}

/// A text glyph: 12 rows of 12 dots, values 0 to 3 (`text_tables.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glyph {
    pub dots: [[u8; 12]; 12],
}

impl DataRecord for Glyph {
    const SIZE: usize = 144;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let mut dots = [[0u8; 12]; 12];
        for row in &mut dots {
            *row = reader.array::<12>()?;
        }
        Some(Self { dots })
    }
}

/// Read records from a section whose declared element is `element` bytes
/// (which may be a row wider than one `T`). The whole byte stream must be
/// whole `T::SIZE` records.
pub(crate) fn load_sequence<T: DataRecord>(
    data: &Data,
    name: &str,
    element: usize,
    count: u32,
) -> Result<Vec<T>, DataError> {
    let (bytes, _) = data.section_bytes(name, element, count)?;
    parse_records(bytes)
}

/// Split a flat vector into fixed rows, rejecting a partial row.
pub(crate) fn rows<T: Copy, const N: usize>(
    flat: Vec<T>,
    name: &str,
) -> Result<Vec<[T; N]>, DataError> {
    if N == 0 || !flat.len().is_multiple_of(N) {
        return Err(DataError::WrongShape {
            name: name.to_owned(),
            expected: N,
            found: flat.len(),
            expected_count: 0,
            found_count: 0,
        });
    }
    let (chunks, rest) = flat.as_chunks::<N>();
    if !rest.is_empty() {
        return Err(DataError::WrongShape {
            name: name.to_owned(),
            expected: N,
            found: flat.len(),
            expected_count: 0,
            found_count: 0,
        });
    }
    Ok(chunks.to_vec())
}

/// Split raw bytes into fixed rows of `N` bytes.
pub(crate) fn byte_rows<const N: usize>(
    flat: Vec<u8>,
    name: &str,
) -> Result<Vec<[u8; N]>, DataError> {
    rows(flat, name)
}

/// Read a block set's `n`th block as `T` records.
pub(crate) fn block_records<T: DataRecord>(
    set: &BlockSet<'_>,
    n: usize,
) -> Option<Vec<T>> {
    let bytes = set.get(n)?;
    parse_records(bytes).ok()
}

/// Build a synthetic `game.dat` fixture from named sections.
#[cfg(test)]
pub(crate) fn build_file(sections: &[(&str, u32, u32, Vec<u8>)]) -> Vec<u8> {
    use super::format::{
        ALIGNMENT, FILE_HEADER_BYTES, FORMAT, MAGIC, NAME_BYTES, SECTION_HEADER_BYTES,
    };
    let head = FILE_HEADER_BYTES + sections.len() * SECTION_HEADER_BYTES;
    let first = head.div_ceil(ALIGNMENT) * ALIGNMENT;
    let mut total = first;
    let mut body = Vec::new();
    let mut table = Vec::new();
    for (name, language, element, data) in sections {
        let mut name_bytes = [0u8; NAME_BYTES];
        let n = name.len().min(NAME_BYTES - 1);
        name_bytes[..n].copy_from_slice(&name.as_bytes()[..n]);
        table.extend_from_slice(&name_bytes);
        table.extend_from_slice(&language.to_le_bytes());
        table.extend_from_slice(&element.to_le_bytes());
        table.extend_from_slice(&(data.len() as u32 / *element).to_le_bytes());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitive_record_sizes_match_the_reference() {
        assert_eq!(Tile::SIZE, 64);
        assert_eq!(Cell::SIZE, 6);
        assert_eq!(Glyph::SIZE, 144);
        assert_eq!(<[[Cell; 32]; 32] as DataRecord>::SIZE, 32 * 32 * 6);
        assert_eq!(<[[[u8; 96]; 64]; 2] as DataRecord>::SIZE, 2 * 64 * 96);
    }

    #[test]
    fn cell_reads_fields_in_convert_order() {
        let bytes = [0x34, 0x12, 2, 1, 1, 0];
        let mut reader = Reader::new(&bytes);
        let cell = Cell::read(&mut reader).expect("cell");
        assert_eq!(
            cell,
            Cell {
                tile: 0x1234,
                palette: 2,
                priority: 1,
                hflip: 1,
                vflip: 0,
            }
        );
        assert!(reader.finish());
    }

    #[test]
    fn rows_reject_partial_rows() {
        assert!(rows::<u8, 3>(vec![1, 2, 3, 4], "test").is_err());
        assert_eq!(
            rows::<u8, 2>(vec![1, 2, 3, 4], "test").expect("two rows"),
            vec![[1, 2], [3, 4]]
        );
    }
}

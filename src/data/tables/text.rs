//! `native/ct/src/data/text_tables.h` and `shell_tables.h`.

use super::super::cursor::{DataRecord, Reader};
use super::super::format::{BlockSet, Data, DataError};
use super::{CHARACTERS, Glyph, NAME_LETTERS, NAMES};
pub use super::enums::{MemberPicture, ShellPictureNumber};

// ---- text_tables.h ----

pub const GLYPH_ROWS: usize = 12;
pub const GLYPH_COLUMNS: usize = 12;
pub const ITEM_NAMES: usize = 242;
pub const TECHNIQUE_NAMES: usize = 117;
pub const ENEMY_NAMES: usize = 251;
pub const NAME_ROW: usize = 11;
pub const NAME_END: u8 = 0xEF; // Japanese uses 0xFF (VER(0xEF, 0xFF)).
pub const NAME_END_JAPANESE: u8 = 0xFF;
pub const NAME_PICTURE: u8 = 0x2F;
pub const SECOND_NICKNAME_LETTERS: usize = 5;

#[derive(Clone, Debug)]
pub struct TextTables<'a> {
    pub text_glyphs: Vec<Glyph>,
    pub text_glyph_count: u32,
    pub text_glyph_widths: Vec<u8>,
    pub text_common_words: BlockSet<'a>,
    pub item_names: Vec<[u8; NAME_ROW]>,
    pub technique_names: Vec<[u8; NAME_ROW]>,
    pub enemy_names: Vec<[u8; NAME_ROW]>,
    pub text_second_nickname: Vec<u8>,
}

impl<'a> TextTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        let text_glyphs = data.records::<Glyph>("text_glyphs", 0)?;
        let text_glyph_count = u32::try_from(text_glyphs.len()).unwrap_or(u32::MAX);
        let text_glyph_widths =
            data.records::<u8>("text_glyph_widths", text_glyph_count)?;
        let text_common_words = data.blocks("text_common_words", 0)?;
        let item_names = data.records::<[u8; NAME_ROW]>(
            "item_names",
            u32::try_from(ITEM_NAMES).unwrap_or(u32::MAX),
        )?;
        let technique_names = data.records::<[u8; NAME_ROW]>(
            "technique_names",
            u32::try_from(TECHNIQUE_NAMES).unwrap_or(u32::MAX),
        )?;
        let enemy_names = data.records::<[u8; NAME_ROW]>(
            "enemy_names",
            u32::try_from(ENEMY_NAMES).unwrap_or(u32::MAX),
        )?;
        let text_second_nickname = data
            .section_bytes(
                "text_second_nickname",
                1,
                u32::try_from(SECOND_NICKNAME_LETTERS).unwrap_or(u32::MAX),
            )?
            .0
            .to_vec();
        Ok(Self {
            text_glyphs,
            text_glyph_count,
            text_glyph_widths,
            text_common_words,
            item_names,
            technique_names,
            enemy_names,
            text_second_nickname,
        })
    }

    #[must_use]
    pub fn name_end(japanese: bool) -> u8 {
        if japanese {
            NAME_END_JAPANESE
        } else {
            NAME_END
        }
    }
}

// ---- shell_tables.h ----

pub const LOCK_LETTERS: usize = 6;
pub const LOCK_LETTER: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockLetter {
    pub dots: [[u8; LOCK_LETTER]; LOCK_LETTER],
}

impl DataRecord for LockLetter {
    const SIZE: usize = LOCK_LETTER * LOCK_LETTER;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let mut dots = [[0u8; LOCK_LETTER]; LOCK_LETTER];
        for row in &mut dots {
            *row = reader.array::<LOCK_LETTER>()?;
        }
        Some(Self { dots })
    }
}

pub const PICTURE_HAND: u32 = 0;
pub const PICTURE_POINTER: u32 = 1;
pub const PICTURE_EXCHANGE: u32 = 2;
pub const PICTURE_PENCIL: u32 = 3;
pub const PICTURE_CHEST: u32 = 4;
pub const PICTURE_SAVE_LIGHT: u32 = 5;
pub const PICTURE_EPOCH_STANDS: u32 = PICTURE_SAVE_LIGHT + 4;
pub const PICTURE_EPOCH_FLIES: u32 = PICTURE_EPOCH_STANDS + 1;
pub const PICTURE_DACTYL_STANDS: u32 = PICTURE_EPOCH_FLIES + 2;
pub const PICTURE_DACTYL_FLIES: u32 = PICTURE_DACTYL_STANDS + 1;
pub const PICTURE_FACES: u32 = PICTURE_DACTYL_FLIES + 4;
pub const PICTURE_MEMBERS: u32 = PICTURE_FACES + NAMES as u32;

pub const MEMBER_STANDS: u8 = 0;
pub const MEMBER_RUNS: u8 = 1;
pub const MEMBER_DANCES: u8 = MEMBER_RUNS + 4;
pub const MEMBER_LEFT_ARM: u8 = MEMBER_DANCES + 8;
pub const MEMBER_RIGHT_ARM: u8 = MEMBER_LEFT_ARM + 1;
pub const MEMBER_LAUGHS: u8 = MEMBER_LEFT_ARM + 2;
pub const MEMBER_STARTS: u8 = MEMBER_LEFT_ARM + 3;
pub const MEMBER_PICTURES: u8 = MEMBER_STARTS + 1;

pub const SHELL_PICTURES: u32 =
    PICTURE_MEMBERS + CHARACTERS as u32 * MEMBER_PICTURES as u32;

pub const ERA_MAP_WIDE: usize = 32;
pub const ERA_MAP_HIGH: usize = 21;
pub const ERA_MAPS: usize = 8;

/// One world from above, in 15-bit colours (`EraMapPicture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EraMapPicture {
    pub colours: [[u16; ERA_MAP_WIDE]; ERA_MAP_HIGH],
}

impl Default for EraMapPicture {
    fn default() -> Self {
        Self {
            colours: [[0u16; ERA_MAP_WIDE]; ERA_MAP_HIGH],
        }
    }
}

/// A flexible shell picture (`ShellPicture`): fixed 36-byte header and the
/// `dots` bytes row by row after it. Kept as a safe parsed view over a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellPicture<'a> {
    pub wide: u8,
    pub high: u8,
    pub left: i8,
    pub top: i8,
    pub colours: [u16; 16],
    pub dots: &'a [u8],
}

impl<'a> ShellPicture<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let mut reader = Reader::new(bytes);
        let wide = reader.u8()?;
        let high = reader.u8()?;
        let left = reader.i8()?;
        let top = reader.i8()?;
        let mut colours = [0u16; 16];
        for colour in &mut colours {
            *colour = reader.u16()?;
        }
        let count = usize::from(wide).checked_mul(usize::from(high))?;
        let dots = reader.bytes(count)?;
        let pad = count & 1;
        reader.skip(pad)?;
        if !reader.finish() {
            return None;
        }
        Some(Self {
            wide,
            high,
            left,
            top,
            colours,
            dots,
        })
    }

    #[must_use]
    pub fn dot(&self, x: usize, y: usize) -> Option<u8> {
        if x >= usize::from(self.wide) || y >= usize::from(self.high) {
            return None;
        }
        self.dots.get(y * usize::from(self.wide) + x).copied()
    }
}

#[derive(Clone, Debug)]
pub struct ShellTables<'a> {
    pub first_names: Vec<[u8; NAME_LETTERS]>,
    pub lock_letters: Vec<LockLetter>,
    pub era_map_pictures: Vec<EraMapPicture>,
    pub touch_pictures: BlockSet<'a>,
}

impl<'a> ShellTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        let first_names = data.records::<[u8; NAME_LETTERS]>(
            "first_names",
            u32::try_from(NAMES).unwrap_or(u32::MAX),
        )?;
        let lock_letters = data.records::<LockLetter>(
            "lock_letters",
            u32::try_from(LOCK_LETTERS).unwrap_or(u32::MAX),
        )?;
        let flat = data.records::<u16>(
            "era_map_pictures",
            u32::try_from(ERA_MAPS * ERA_MAP_HIGH * ERA_MAP_WIDE).unwrap_or(u32::MAX),
        )?;
        let rows = super::rows::<u16, ERA_MAP_WIDE>(flat, "era_map_pictures")?;
        let (pictures, rest) = rows.as_chunks::<ERA_MAP_HIGH>();
        if !rest.is_empty() || pictures.len() != ERA_MAPS {
            return Err(DataError::WrongShape {
                name: String::from("era_map_pictures"),
                expected: ERA_MAP_HIGH,
                found: rows.len(),
                expected_count: u32::try_from(ERA_MAPS).unwrap_or(u32::MAX),
                found_count: u32::try_from(pictures.len()).unwrap_or(u32::MAX),
            });
        }
        let era_map_pictures = pictures
            .iter()
            .map(|colours| EraMapPicture { colours: *colours })
            .collect();
        let touch_pictures = data.blocks("touch_pictures", SHELL_PICTURES)?;
        Ok(Self {
            first_names,
            lock_letters,
            era_map_pictures,
            touch_pictures,
        })
    }

    #[must_use]
    pub fn shell_picture(&self, number: usize) -> Option<ShellPicture<'a>> {
        let bytes = self.touch_pictures.get(number)?;
        ShellPicture::parse(bytes)
    }

    #[must_use]
    pub fn member_picture(
        &self,
        member: u8,
        picture: u8,
    ) -> Option<ShellPicture<'a>> {
        let number = PICTURE_MEMBERS
            .checked_add(u32::from(member).checked_mul(u32::from(MEMBER_PICTURES))?)?
            .checked_add(u32::from(picture))?;
        self.shell_picture(usize::try_from(number).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::Data;
    use crate::data::tables::build_file;

    #[test]
    fn lock_letter_size_matches_header() {
        assert_eq!(LockLetter::SIZE, 144);
    }

    #[test]
    fn loads_text_tables_from_fixture() {
        let mut glyph = vec![0u8; 144];
        glyph[0] = 1;
        let mut item_names = vec![0u8; ITEM_NAMES * NAME_ROW];
        item_names[0] = 0x2F;
        let file = build_file(&[
            ("text_glyphs", 0, 144, glyph),
            ("text_glyph_widths", 0, 1, vec![9]),
            ("text_common_words.starts", 0, 4, [0u32, 3].into_iter().flat_map(u32::to_le_bytes).collect()),
            ("text_common_words", 0, 1, b"abc".to_vec()),
            ("item_names", 0, NAME_ROW as u32, item_names),
            ("technique_names", 0, NAME_ROW as u32, vec![0; TECHNIQUE_NAMES * NAME_ROW]),
            ("enemy_names", 0, NAME_ROW as u32, vec![0; ENEMY_NAMES * NAME_ROW]),
            ("text_second_nickname", 0, 1, vec![0; SECOND_NICKNAME_LETTERS]),
        ]);
        let data = Data::from_bytes(file).expect("fixture");
        let tables = TextTables::load(&data).expect("text tables");
        assert_eq!(tables.text_glyph_count, 1);
        assert_eq!(tables.text_glyphs[0].dots[0][0], 1);
        assert_eq!(tables.text_glyph_widths, vec![9]);
        assert_eq!(tables.item_names.len(), ITEM_NAMES);
        assert_eq!(tables.item_names[0][0], 0x2F);
        assert_eq!(tables.text_common_words.get(0), Some(&b"abc"[..]));
    }

    #[test]
    fn shell_picture_view_parses_dots() {
        let mut bytes = vec![0u8; 36 + 2];
        bytes[0] = 2;
        bytes[1] = 1;
        bytes[2] = (-2i8) as u8;
        bytes[3] = 3;
        bytes[36] = 4;
        bytes[37] = 5;
        let picture = ShellPicture::parse(&bytes).expect("picture");
        assert_eq!(picture.wide, 2);
        assert_eq!(picture.high, 1);
        assert_eq!(picture.left, -2);
        assert_eq!(picture.top, 3);
        assert_eq!(picture.dot(0, 0), Some(4));
        assert_eq!(picture.dot(1, 0), Some(5));
        assert_eq!(picture.dot(2, 0), None);
    }
    #[test]
    fn loads_shell_tables_and_picture_blocks_from_fixture() {
        let mut starts = vec![0u32; SHELL_PICTURES as usize + 1];
        for item in starts.iter_mut().skip(1) {
            *item = 38;
        }
        let block = {
            let mut b = vec![0u8; 38];
            b[0] = 1;
            b[1] = 1;
            b[36] = 7;
            b
        };
        let starts_bytes: Vec<u8> = starts.into_iter().flat_map(u32::to_le_bytes).collect();
        let file = build_file(&[
            ("first_names", 0, NAME_LETTERS as u32, vec![0; NAMES * NAME_LETTERS]),
            ("lock_letters", 0, 144, vec![0; LOCK_LETTERS * 144]),
            ("era_map_pictures", 0, 2, vec![0; ERA_MAPS * ERA_MAP_HIGH * ERA_MAP_WIDE * 2]),
            ("touch_pictures.starts", 0, 4, starts_bytes),
            ("touch_pictures", 0, 1, block),
        ]);
        let data = Data::from_bytes(file).expect("fixture");
        let tables = ShellTables::load(&data).expect("shell tables");
        assert_eq!(tables.first_names.len(), NAMES);
        assert_eq!(tables.lock_letters.len(), LOCK_LETTERS);
        assert_eq!(tables.era_map_pictures.len(), ERA_MAPS);
        assert_eq!(tables.era_map_pictures[0].colours.len(), ERA_MAP_HIGH);
        let picture = tables.shell_picture(0).expect("picture 0");
        assert_eq!(picture.dots, &[7]);
        assert_eq!(picture.dot(0, 0), Some(7));
        assert!(tables.shell_picture(1).is_none());
        assert_eq!(SHELL_PICTURES, 144);
    }

}

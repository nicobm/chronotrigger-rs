//! The shared text program (`native/ct/src/world/text.h`, `text_*.c`).
//!
//! Each window of text owns a [`TextWriter`]. It sets the canvas, margin,
//! inserts and speed, starts on a text of a block list and steps it once a
//! frame. The canvas is one line of letters in a tile set of the
//! `VideoResources` arena. `TextWriter` keeps an owned copy of the selected
//! text's bytes so a snapshot clones it safely (the reference stores a
//! BlockSet pointer and index).

use crate::data::format::BlockSet;
use crate::data::tables::text::{ITEM_NAMES, NAME_END, NAME_END_JAPANESE, NAME_PICTURE, SECOND_NICKNAME_LETTERS};
use crate::system::game::{member_there, Game, CHARACTERS, NAME_LETTERS};

const CRONO: u8 = 0;
const MARLE: u8 = 1;
const EPOCH: u8 = CHARACTERS as u8;
use crate::system::types::LanguageState;
use crate::video::picture::{TileSetId, VideoResources};
use crate::world::tables::TextData;

pub use crate::data::tables::text::{GLYPH_COLUMNS, GLYPH_ROWS};

/// Why a step ended (`TextStop`, `$7E0215`). But for the last they are the
/// text's own codes; the next step goes on by them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TextStop {
    #[default]
    Over = 0,
    Pause = 3,
    Begins = 4,
    LineEnds = 5,
    LineEndsIndented = 6,
    LineWaits = 7,
    LineWaitsIndented = 8,
    PageEnds = 9,
    PageEndsIndented = 10,
    PageWaits = 11,
    PageWaitsIndented = 12,
    StepDone = 16,
}

impl TextStop {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Over),
            3 => Some(Self::Pause),
            4 => Some(Self::Begins),
            5 => Some(Self::LineEnds),
            6 => Some(Self::LineEndsIndented),
            7 => Some(Self::LineWaits),
            8 => Some(Self::LineWaitsIndented),
            9 => Some(Self::PageEnds),
            10 => Some(Self::PageEndsIndented),
            11 => Some(Self::PageWaits),
            12 => Some(Self::PageWaitsIndented),
            16 => Some(Self::StepDone),
            _ => None,
        }
    }
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[must_use]
pub const fn text_new_line(stop: TextStop) -> bool {
    matches!(
        stop,
        TextStop::LineEnds
            | TextStop::LineEndsIndented
            | TextStop::LineWaits
            | TextStop::LineWaitsIndented
    )
}

#[must_use]
pub const fn text_new_page(stop: TextStop) -> bool {
    matches!(
        stop,
        TextStop::PageEnds
            | TextStop::PageEndsIndented
            | TextStop::PageWaits
            | TextStop::PageWaitsIndented
    )
}

pub const TEXT_LINE_ROWS: usize = 16;
pub const TEXT_FIRST_ROW: i32 = 4;

/// A line of letters: two rows of tiles, `columns` in each, one tile behind
/// the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextCanvas {
    pub tiles: Option<TileSetId>,
    pub first: u16,
    pub row_apart: u16,
    pub columns: u8,
}

/// `TextMargin` (`$7E0214`).
pub const TEXT_MARGIN_WINDOW: u8 = 0;
pub const TEXT_MARGIN_FROM_SECOND_LINE: u8 = 1;
pub const TEXT_MARGIN_NONE: u8 = 2;

pub const TEXT_INSERTS: usize = 8;
pub const TEXT_WORD_MOST: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextWriter {
    // set before the start, and between steps
    pub canvas: TextCanvas,
    pub margin: u8,
    pub letters_a_step: u8,
    pub inserts: [u32; TEXT_INSERTS],
    pub item: u8,

    // what a step leaves
    pub stop: TextStop,
    pub pause: u8,
    pub dots: u16,
    pub letters_in_line: u8,

    // the program's own
    pub number: u16,
    pub at: u32,
    pub inserts_used: u8,
    pub word: [u16; TEXT_WORD_MOST],
    pub word_letters: u8,
    pub word_at: u8,

    /// The selected text block's bytes (`writer.texts` in the reference, made
    /// owned so the writer clones with game state).
    pub text_bytes: Vec<u8>,
}

impl Default for TextWriter {
    fn default() -> Self {
        Self {
            canvas: TextCanvas::default(),
            margin: 0,
            letters_a_step: 0,
            inserts: [0; TEXT_INSERTS],
            item: 0,
            stop: TextStop::Over,
            pause: 0,
            dots: 0,
            letters_in_line: 0,
            number: 0,
            at: 0,
            inserts_used: 0,
            word: [0; TEXT_WORD_MOST],
            word_letters: 0,
            word_at: 0,
            text_bytes: Vec::new(),
        }
    }
}

/// The text state the world keeps in `GameState`: the place-name/era-name
/// writer (`world_name_writer` in `world_craft.h`). Field, menu and battle
/// keep their own `TextWriter`s in their state and call the same functions.
#[derive(Clone, Debug, Default)]
pub struct TextState {
    pub world_name: TextWriter,
}

impl TextWriter {
    pub fn new() -> Self {
        Self::default()
    }
}

/// `TextCanvasClear`: a whole line of letters becomes empty.
pub fn text_canvas_clear(canvas: &TextCanvas, resources: &mut VideoResources) {
    let Some(tiles) = canvas.tiles else {
        return;
    };
    let columns = u32::from(canvas.columns);
    resources.tiles_clear(tiles, u32::from(canvas.first), columns);
    resources.tiles_clear(
        tiles,
        u32::from(canvas.first) + u32::from(canvas.row_apart),
        columns,
    );
}

const MARGIN_WINDOW: i32 = 8;

/// `TextStart`: finds a text in its list and sets the state so that the next
/// step draws the first letter.
pub fn text_start(writer: &mut TextWriter, texts: &BlockSet, number: u16) {
    writer.number = number;
    writer.at = 0;
    writer.dots = if writer.margin == TEXT_MARGIN_WINDOW {
        MARGIN_WINDOW as u16
    } else {
        0
    };
    writer.stop = TextStop::Begins;
    writer.pause = 0;
    writer.letters_in_line = 0;
    writer.inserts_used = 0;
    writer.word_letters = 0;
    writer.word_at = 0;
    writer.text_bytes = texts
        .get(usize::from(number))
        .unwrap_or(&[])
        .to_vec();
}

/// `TextStep`: draws as many letters as asked for, or up to the next stop.
pub fn text_step(
    writer: &mut TextWriter,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
    resources: &mut VideoResources,
) {
    if !text_resume(writer, language) {
        return;
    }
    let mut left = writer.letters_a_step;
    while left != 0 {
        if !text_read_on(writer, data, game, language) {
            return;
        }
        let letter = text_next_letter(writer);
        text_draw_letter(writer, letter, data, resources);
        left -= 1;
    }
    writer.stop = TextStop::StepDone;
}

fn text_new_line_at(writer: &mut TextWriter, margin: u16) {
    writer.dots = if writer.margin == TEXT_MARGIN_NONE {
        margin.saturating_sub(MARGIN_WINDOW as u16)
    } else {
        margin
    };
    writer.letters_in_line = 0;
}

/// `TextResume`: deals with what stopped the text at the last step. False when
/// the text is over.
pub fn text_resume(writer: &mut TextWriter, language: LanguageState) -> bool {
    match writer.stop {
        TextStop::Over => false,
        TextStop::LineEnds
        | TextStop::LineWaits
        | TextStop::PageEnds
        | TextStop::PageWaits => {
            text_new_line_at(writer, MARGIN_WINDOW as u16);
            true
        }
        TextStop::LineEndsIndented
        | TextStop::LineWaitsIndented
        | TextStop::PageEndsIndented
        | TextStop::PageWaitsIndented => {
            text_new_line_at(writer, language.ver(20, 32));
            true
        }
        _ => true,
    }
}

fn next_byte(writer: &mut TextWriter) -> u8 {
    let at = writer.at as usize;
    if let Some(&byte) = writer.text_bytes.get(at) {
        writer.at = writer.at.saturating_add(1);
        byte
    } else {
        TextStop::Over as u8
    }
}

fn say_letter(writer: &mut TextWriter, letter: u16) {
    writer.word[0] = letter;
    writer.word_letters = 1;
    writer.word_at = 0;
}

/// `TextReadOn`: reads on until there is a letter to draw; false when a code
/// stops the step.
pub fn text_read_on(
    writer: &mut TextWriter,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) -> bool {
    while writer.word_at >= writer.word_letters {
        let code = next_byte(writer);
        let first_letter = language.ver(0xA0, 0x40);
        if code >= first_letter {
            say_letter(writer, u16::from(code));
        } else if code >= 33 {
            if let Some(word) = data.common_word(usize::from(code - 33)) {
                text_say_word(writer, word, word.len() as u32, TEXT_WORD_MOST as u32);
            } else {
                text_say_word(writer, &[], 0, TEXT_WORD_MOST as u32);
            }
        } else if code == 1 || code == 2 {
            let next = next_byte(writer);
            say_letter(writer, (u16::from(code) << 8) | u16::from(next));
        } else if code == TextStop::Pause as u8 {
            writer.pause = next_byte(writer);
            writer.stop = TextStop::Pause;
            return false;
        } else if code <= TextStop::PageWaitsIndented as u8 {
            if let Some(stop) = TextStop::from_u8(code) {
                writer.stop = stop;
            } else {
                writer.stop = TextStop::Over;
            }
            return false;
        } else if code <= 15 {
            // The three number codes 13, 14, 15; their digit_0 depends on the language.
            let which = usize::from(writer.inserts_used % TEXT_INSERTS as u8);
            writer.inserts_used = writer.inserts_used.wrapping_add(1);
            let largest = match code {
                13 => 0xFF,
                14 => 0xFFFF,
                15 => 0xFF_FFFF,
                _ => 0,
            };
            let number = writer.inserts.get(which).copied().unwrap_or(0) & largest;
            text_say_number(writer, number, language);
        } else if code == 18 {
            let extra = next_byte(writer);
            text_extra_code(writer, extra, data, game, language);
        } else {
            text_put_in(writer, code, data, game, language);
        }
    }
    true
}

/// `TextNextLetter`: of the word that is being written.
pub fn text_next_letter(writer: &mut TextWriter) -> u16 {
    let at = usize::from(writer.word_at);
    let letter = writer.word.get(at).copied().unwrap_or(0);
    writer.word_at = writer.word_at.wrapping_add(1);
    letter
}

/// `TextSayWord`: a word is written next, up to so many letters from so many
/// bytes. A letter is one byte, or two when the first is 1 or 2.
pub fn text_say_word(writer: &mut TextWriter, letters: &[u8], bytes: u32, most: u32) {
    writer.word_letters = 0;
    writer.word_at = 0;
    let bytes = usize::try_from(bytes).unwrap_or(letters.len()).min(letters.len());
    let most = usize::try_from(most).unwrap_or(TEXT_WORD_MOST).min(TEXT_WORD_MOST);
    let mut at = 0usize;
    while at < bytes && usize::from(writer.word_letters) < most {
        let first = letters.get(at).copied().unwrap_or(0);
        let mut letter = u16::from(first);
        if (first == 1 || first == 2) && at + 1 < bytes {
            at += 1;
            letter = (u16::from(first) << 8) | u16::from(letters.get(at).copied().unwrap_or(0));
        }
        let slot = usize::from(writer.word_letters);
        if slot < TEXT_WORD_MOST {
            writer.word[slot] = letter;
        }
        writer.word_letters = writer.word_letters.saturating_add(1);
        at += 1;
    }
}

/// `TextSayName`: a name is written next, up to the sign that ends it, or so
/// many letters if there is none.
pub fn text_say_name(writer: &mut TextWriter, letters: &[u8], end: u8, most: u32) {
    let mut count = 0usize;
    while (count as u32) < most {
        match letters.get(count) {
            Some(&byte) if byte != end => count += 1,
            _ => break,
        }
    }
    text_say_word(writer, letters, count as u32, count as u32);
}

/// `TextSayGivenName`: the name the player gave, or its first letters.
pub fn text_say_given_name(writer: &mut TextWriter, character: u8, most: u32, game: &Game) {
    if let Some(name) = game.names.get(usize::from(character)) {
        text_say_name(writer, name, 0, most);
    } else {
        text_say_name(writer, &[], 0, most);
    }
}

/// `TextSayNumber`: decimal digits without leading zeros; zero is one digit.
pub fn text_say_number(writer: &mut TextWriter, mut number: u32, language: LanguageState) {
    let digit_0: u16 = language.ver(0xD4, 0x73);
    let mut digits = 1usize;
    let mut rest = number / 10;
    while rest != 0 {
        digits += 1;
        rest /= 10;
    }
    writer.word_letters = digits as u8;
    writer.word_at = 0;
    for at in (0..digits).rev() {
        if let Some(slot) = writer.word.get_mut(at) {
            *slot = digit_0.wrapping_add((number % 10) as u16);
        }
        number /= 10;
    }
}

fn next_insert(writer: &mut TextWriter) -> u8 {
    let index = usize::from(writer.inserts_used % TEXT_INSERTS as u8);
    writer.inserts_used = writer.inserts_used.wrapping_add(1);
    writer.inserts.get(index).copied().unwrap_or(0) as u8
}

fn say_technique(
    writer: &mut TextWriter,
    data: &TextData<'_>,
    language: LanguageState,
) {
    let technique = next_insert(writer);
    let Some(name) = data.technique_names.get(usize::from(technique)) else {
        return;
    };
    let end = if language.japanese { NAME_END_JAPANESE } else { NAME_END };
    if !language.japanese && name.first().copied() == Some(NAME_PICTURE) {
        let rest = name.get(1..).unwrap_or(&[]);
        text_say_name(writer, rest, end, (name.len().saturating_sub(1)) as u32);
    } else {
        text_say_name(writer, name, end, language.ver(11, 8));
    }
}

fn say_enemy(writer: &mut TextWriter, data: &TextData<'_>, language: LanguageState) {
    let enemy = next_insert(writer);
    let Some(name) = data.enemy_names.get(usize::from(enemy)) else {
        return;
    };
    let most = language.ver(11, 8);
    text_say_word(writer, name, most, most);
}

/// `TextExtraCode`: text code 18.
pub fn text_extra_code(
    writer: &mut TextWriter,
    code: u8,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) {
    const SAY_TECHNIQUE: u8 = 0;
    const SAY_ENEMY: u8 = 1;
    const FIRST_WORD: u8 = 8;
    const WORDS_BEFORE: u8 = 31;

    if code == SAY_TECHNIQUE {
        say_technique(writer, data, language);
    } else if code == SAY_ENEMY {
        say_enemy(writer, data, language);
    } else if code >= FIRST_WORD {
        let number = usize::from(code - FIRST_WORD) + usize::from(WORDS_BEFORE);
        if let Some(word) = data.common_word(number) {
            text_say_word(writer, word, word.len() as u32, TEXT_WORD_MOST as u32);
        }
    }
    let _ = game;
}

fn say_second_nickname(
    writer: &mut TextWriter,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) {
    if language.japanese {
        text_say_given_name(writer, MARLE, 3, game);
    } else {
        text_say_word(
            writer,
            data.second_nickname,
            SECOND_NICKNAME_LETTERS as u32,
            SECOND_NICKNAME_LETTERS as u32,
        );
    }
}

/// `TextPutIn`: the codes that name somebody or something.
pub fn text_put_in(
    writer: &mut TextWriter,
    code: u8,
    data: &TextData<'_>,
    game: &Game,
    language: LanguageState,
) {
    const CODE_NUMBERED: u8 = 17;
    const CODE_FIRST_CHARACTER: u8 = 19;
    const CODE_LAST_CHARACTER: u8 = 25;
    const CODE_FIRST_NICKNAME: u8 = 26;
    const CODE_MEMBER: u8 = 27;
    const CODE_LAST_MEMBER: u8 = 29;
    const CODE_SECOND_NICKNAME: u8 = 30;
    const CODE_ITEM: u8 = 31;
    const CODE_EPOCH: u8 = 32;
    const GIVEN_NAME_LETTERS: u32 = (NAME_LETTERS - 1) as u32;

    if code == CODE_NUMBERED {
        let character = next_insert(writer);
        if usize::from(character) < CHARACTERS {
            text_say_given_name(writer, character, GIVEN_NAME_LETTERS, game);
        }
    } else if (CODE_FIRST_CHARACTER..=CODE_LAST_CHARACTER).contains(&code) {
        text_say_given_name(writer, code - CODE_FIRST_CHARACTER, GIVEN_NAME_LETTERS, game);
    } else if code == CODE_FIRST_NICKNAME {
        text_say_given_name(
            writer,
            CRONO,
            language.ver(GIVEN_NAME_LETTERS, 2),
            game,
        );
    } else if (CODE_MEMBER..=CODE_LAST_MEMBER).contains(&code) {
        let place = usize::from(code - CODE_MEMBER);
        if member_there(game, place) {
            let character = game.march.get(place).copied().unwrap_or(0) & 7;
            text_say_given_name(writer, character, GIVEN_NAME_LETTERS, game);
        }
    } else if code == CODE_SECOND_NICKNAME {
        say_second_nickname(writer, data, game, language);
    } else if code == CODE_ITEM {
        if usize::from(writer.item) < ITEM_NAMES
            && let Some(name) = data.item_names.get(usize::from(writer.item))
        {
            let rest = name.get(1..).unwrap_or(&[]);
            let end = if language.japanese { NAME_END_JAPANESE } else { NAME_END };
            text_say_name(writer, rest, end, language.ver(10, 8));
        }
    } else if code == CODE_EPOCH {
        text_say_given_name(writer, EPOCH, GIVEN_NAME_LETTERS, game);
    }
}

fn columns_changed(canvas: &TextCanvas, first: u32, count: u32, resources: &mut VideoResources) {
    let Some(tiles) = canvas.tiles else {
        return;
    };
    resources.tiles_changed(tiles, u32::from(canvas.first) + first, count);
    resources.tiles_changed(
        tiles,
        u32::from(canvas.first) + u32::from(canvas.row_apart) + first,
        count,
    );
}

/// `TextDrawLetter`: draws one letter where the pen stands and moves the pen
/// on by the letter's width.
pub fn text_draw_letter(
    writer: &mut TextWriter,
    letter: u16,
    data: &TextData<'_>,
    resources: &mut VideoResources,
) {
    let canvas = writer.canvas;
    let Some(tiles) = canvas.tiles else {
        return;
    };
    let Some(glyph) = data.glyph(letter) else {
        return;
    };
    let from = i32::from(writer.dots);
    let mut to = (from + GLYPH_COLUMNS as i32 + 7) & !7;
    if to > i32::from(canvas.columns) * 8 {
        to = i32::from(canvas.columns) * 8;
    }
    for row in 0..GLYPH_ROWS as i32 {
        for x in from..to {
            let value = if x - from < GLYPH_COLUMNS as i32 {
                glyph.dots[row as usize][(x - from) as usize]
            } else {
                0
            };
            let row_abs = TEXT_FIRST_ROW + row;
            let tile_offset = if row_abs >= 8 {
                i32::from(canvas.row_apart)
            } else {
                0
            } + x.div_euclid(8);
            let tile = i32::from(canvas.first) + tile_offset;
            if let Ok(tile_index) = u32::try_from(tile)
                && let Some(target) = resources.tile_at(tiles, tile_index)
            {
                target.dots[(row_abs & 7) as usize][(x & 7) as usize] = value;
            }
        }
    }
    if from < to {
        let first = (from / 8) as u32;
        let tiles_start = (from / 8) * 8;
        let count = ((to - tiles_start) / 8) as u32;
        columns_changed(&canvas, first, count, resources);
    }
    writer.dots = writer
        .dots
        .wrapping_add(u16::from(data.glyph_width(letter)));
    writer.letters_in_line = writer.letters_in_line.wrapping_add(1);
}

/// `VER` helper for callers that only have a `LanguageState`.
#[must_use]
pub fn ver<T>(language: LanguageState, english: T, japanese: T) -> T {
    language.ver(english, japanese)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::Data;
    use crate::data::tables::build_file;
    use crate::data::tables::Glyph;
    use crate::system::game::Game;
    use crate::system::types::Language;
    use crate::video::picture::VideoResources;

    fn block_list(blocks: &[&[u8]]) -> (Vec<u8>, Vec<u8>) {
        let mut bytes = Vec::new();
        let mut starts = Vec::new();
        for block in blocks {
            starts.push(bytes.len() as u32);
            bytes.extend_from_slice(block);
        }
        starts.push(bytes.len() as u32);
        let starts_bytes: Vec<u8> = starts.iter().flat_map(|n| n.to_le_bytes()).collect();
        (starts_bytes, bytes)
    }

    #[test]
    fn digits_have_no_leading_zeros() {
        let mut writer = TextWriter::new();
        let language = LanguageState::default();
        text_say_number(&mut writer, 0, language);
        assert_eq!(writer.word_letters, 1);
        assert_eq!(writer.word[0], 0xD4);
        text_say_number(&mut writer, 1024, language);
        assert_eq!(writer.word_letters, 4);
        assert_eq!(&writer.word[..4], &[0xD5, 0xD4, 0xD6, 0xD8]);
    }

    #[test]
    fn canvas_clear_and_draw_letter_use_tile_ids() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(16, 128);
        let mut glyph = Glyph::default();
        for (y, row) in glyph.dots.iter_mut().enumerate() {
            for (x, dot) in row.iter_mut().enumerate() {
                *dot = ((x + y) % 4) as u8;
            }
        }
        let glyphs = vec![glyph; 4];
        let widths = vec![8u8, 9, 10, 11];
        let data = TextData {
            glyphs: &glyphs,
            glyph_widths: &widths,
            ..TextData::empty()
        };
        let mut writer = TextWriter::new();
        writer.canvas = TextCanvas {
            tiles: Some(set),
            first: 8,
            row_apart: 32,
            columns: 32,
        };
        text_canvas_clear(&writer.canvas, &mut resources);
        writer.dots = 0;
        text_draw_letter(&mut writer, 1, &data, &mut resources);
        assert_eq!(writer.dots, 9);
        assert_eq!(writer.letters_in_line, 1);
        let tile = resources.tile(set, 8).expect("tile");
        assert_eq!(tile.dots[4][0], 0);
        assert_eq!(tile.dots[5][1], glyphs[1].dots[1][1]);
        // Row 4 is the first row of the lower line's tile.
        let lower = resources.tile(set, 40).expect("lower tile");
        assert_eq!(lower.dots[0][0], glyphs[1].dots[4][0]);
        assert_eq!(writer.stop, TextStop::Over);
    }

    #[test]
    fn read_on_handles_letters_codes_and_inserts() {
        // Text: 'A', pause 2, 'B', line end, 'C' (English letters are >= 0xA0).
        let text = [0xA1, 3, 2, 0xA2, 5, 0xA3];
        let (starts_bytes, texts_bytes) = block_list(&[&text]);
        let (words_starts, words_bytes) = block_list(&[b"hi"]);
        let file = build_file(&[
            ("texts.starts", 0, 4, starts_bytes),
            ("texts", 0, 1, texts_bytes),
            ("common.starts", 0, 4, words_starts),
            ("common", 0, 1, words_bytes),
        ]);
        let data_file = Data::from_bytes(file).expect("fixture");
        let texts = data_file.blocks("texts", 1).expect("texts");
        let words = data_file.blocks("common", 1).expect("words");
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(16, 64);
        let glyphs = vec![Glyph::default(); 260];
        let widths = vec![8u8; 260];
        let text_data = TextData {
            glyphs: &glyphs,
            glyph_widths: &widths,
            common_words: Some(&words),
            ..TextData::empty()
        };
        let game = Game::default();
        let language = LanguageState {
            now: Language::English,
            japanese: false,
        };
        let mut writer = TextWriter::new();
        writer.canvas = TextCanvas {
            tiles: Some(set),
            first: 0,
            row_apart: 16,
            columns: 16,
        };
        writer.letters_a_step = 8;
        text_start(&mut writer, &texts, 0);
        assert_eq!(writer.stop, TextStop::Begins);
        text_step(&mut writer, &text_data, &game, language, &mut resources);
        assert_eq!(writer.stop, TextStop::Pause);
        assert_eq!(writer.pause, 2);
        assert_eq!(writer.word[0], 0xA1);
        // Step again: resumes after pause and reads B then stops at line end.
        text_step(&mut writer, &text_data, &game, language, &mut resources);
        assert_eq!(writer.stop, TextStop::LineEnds);
        assert_eq!(writer.word[0], 0xA2);
        // Next resumes at the new line margin (8 dots).
        text_step(&mut writer, &text_data, &game, language, &mut resources);
        assert_eq!(writer.stop, TextStop::Over);
        assert_eq!(writer.dots, 8 + 8);
    }

    #[test]
    fn writer_and_common_words_clone_for_snapshots() {
        let mut writer = TextWriter::new();
        writer.text_bytes = vec![0xA1, 0xA2];
        writer.at = 1;
        let copy = writer.clone();
        writer.text_bytes.clear();
        assert_eq!(copy.text_bytes, vec![0xA1, 0xA2]);
        assert_eq!(copy.at, 1);
    }
}

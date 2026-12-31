//! `pause_art.c`: the pause screen's own 256 by 224 dot screen.

pub use crate::data::tables::menus::PauseColour;

use crate::data::tables::menus::{
    PAUSE_FIRST_LETTER, PAUSE_LETTER_COLOURS, PAUSE_NO_LETTER, PAUSE_STORY_NAME,
    PAUSE_WINDOW_DESIGNS, PAUSE_WINDOW_PATTERN, PAUSE_WINDOW_SHADES,
};
use crate::data::tables::{Glyph, Tile};
use crate::pause::PauseData;
use crate::video::picture::{SCREEN_LINES, SCREEN_WIDTH};

pub const LETTER_DOTS: i32 = 8;
pub const ART_HAND: i32 = 16;
pub const ART_FACE: i32 = 16;

const TILE: i32 = 8;
const GREY_MOST: i32 = 31;
const BLANK: u8 = 0xFF;
const SPACE_LARGE: u8 = 0xEF;
const MARK_VOICED: u8 = 0x71;
const MARK_HALF_VOICED: u8 = 0x72;
const VOICED_BEFORE: u8 = 0x40;
const HALF_VOICED_BEFORE: u8 = 0x17;

/// A 256 by 224 dot screen of 0xAARRGGBB colours (`ArtScreen`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtScreen {
    pub dots: Vec<u32>,
}

impl Default for ArtScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl ArtScreen {
    #[must_use]
    pub fn new() -> Self {
        Self {
            dots: vec![0; SCREEN_WIDTH * SCREEN_LINES],
        }
    }

    pub fn clear(&mut self) {
        self.dots.fill(0);
    }

    #[must_use]
    pub fn at(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= SCREEN_WIDTH as i32 || y >= SCREEN_LINES as i32 {
            return 0;
        }
        self.dots
            .get(y as usize * SCREEN_WIDTH + x as usize)
            .copied()
            .unwrap_or(0)
    }

    fn put(&mut self, x: i32, y: i32, colour: u32) {
        if y >= 0
            && y < SCREEN_LINES as i32
            && x >= 0
            && x < SCREEN_WIDTH as i32
            && let Some(slot) = self.dots.get_mut(y as usize * SCREEN_WIDTH + x as usize)
        {
            *slot = colour;
        }
    }
}

/// A window by its upper left dot, so many letters wide and high with its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArtBox {
    pub x: i16,
    pub y: i16,
    pub columns: u8,
    pub rows: u8,
}

/// A 15-bit colour, red lowest, with some grey added or taken away.
#[must_use]
pub fn colour_of(colour: u16, grey: i32) -> u32 {
    let mut whole = 0xFFu32;
    for shift in [0u32, 5, 10] {
        let part = (i32::from((colour >> shift) & GREY_MOST as u16) + grey)
            .clamp(0, GREY_MOST);
        let expanded = (part << 3 | part >> 2) as u32;
        whole = (whole << 8) | (expanded & 0xFF);
    }
    whole
}

pub fn art_clear(screen: &mut ArtScreen) {
    screen.clear();
}

pub fn art_dot(screen: &mut ArtScreen, x: i32, y: i32, colour: u16) {
    screen.put(x, y, colour_of(colour, 0));
}

pub fn art_tile(
    screen: &mut ArtScreen,
    x: i32,
    y: i32,
    tile: &Tile,
    colours: &[u16],
    mirrored: bool,
) {
    for row in 0..TILE as usize {
        for column in 0..TILE as usize {
            let dot = tile
                .dots
                .get(row)
                .and_then(|line| line.get(column))
                .copied()
                .unwrap_or(0);
            if dot != 0 {
                let colour = colours.get(usize::from(dot)).copied().unwrap_or(0);
                let dx = if mirrored {
                    TILE - 1 - column as i32
                } else {
                    column as i32
                };
                art_dot(screen, x + dx, y + row as i32, colour);
            }
        }
    }
}

fn window_tile(box_: &ArtBox, x: u32, y: u32, pattern: &[u8]) -> usize {
    const ABOVE: u32 = 0;
    const SIDES: u32 = 4;
    const OTHER_SIDES: u32 = 6;
    const BELOW: u32 = 8;
    const EDGE: u32 = 1;
    const LAST_CORNER: u32 = 3;
    let left = x == 0;
    let right = x + 1 == u32::from(box_.columns);
    if y == 0 || y + 1 == u32::from(box_.rows) {
        let row = if y == 0 { ABOVE } else { BELOW };
        return (row
            + if left {
                0
            } else if right {
                LAST_CORNER
            } else {
                EDGE + (x - 1) % 2
            }) as usize;
    }
    if left || right {
        return (if y % 2 == 1 { SIDES } else { OTHER_SIDES } + u32::from(right)) as usize;
    }
    let at = ((y - 1) % PAUSE_WINDOW_PATTERN as u32 * PAUSE_WINDOW_PATTERN as u32
        + (x - 1) % PAUSE_WINDOW_PATTERN as u32) as usize;
    usize::from(pattern.get(at).copied().unwrap_or(0))
}

/// A window as the menus have it: sixteen strips with some grey added or
/// taken away.
pub fn art_window(screen: &mut ArtScreen, box_: &ArtBox, design: u32, data: &PauseData<'_>) {
    let designs = PAUSE_WINDOW_DESIGNS as u32;
    let Some(tiles) = data.window_tiles.get((design % designs) as usize) else {
        return;
    };
    let Some(colours) = data.window_colours.get((design % designs) as usize) else {
        return;
    };
    let wide = i32::from(box_.columns) * TILE;
    let high = i32::from(box_.rows) * TILE;
    if high <= 0 || wide <= 0 {
        return;
    }
    for y in 0..high {
        let shade_at = ((y * PAUSE_WINDOW_SHADES as i32 + (PAUSE_WINDOW_SHADES as i32 - 1)) / high)
            as usize;
        let grey = i32::from(data.window_shades.get(shade_at).copied().unwrap_or(0));
        for x in 0..wide {
            let tile_index = window_tile(
                box_,
                (x / TILE) as u32,
                (y / TILE) as u32,
                data.window_pattern,
            );
            let Some(tile) = tiles.get(tile_index) else {
                continue;
            };
            let dot = tile
                .dots
                .get((y % TILE) as usize)
                .and_then(|line| line.get((x % TILE) as usize))
                .copied()
                .unwrap_or(0);
            if dot != 0 {
                let colour = colours.get(usize::from(dot)).copied().unwrap_or(0);
                screen.put(
                    i32::from(box_.x) + x,
                    i32::from(box_.y) + y,
                    colour_of(colour, grey),
                );
            }
        }
    }
}

// ---- signs and letters ----

fn next_sign(text: &mut &str) -> Option<u32> {
    let ch = text.chars().next()?;
    if ch == '\0' {
        return None;
    }
    *text = &text[ch.len_utf8()..];
    Some(ch as u32)
}

struct LetterRow {
    first: u8,
    signs: &'static str,
}

const ROWS_LATIN: &[LetterRow] = &[
    LetterRow {
        first: 0xA0,
        signs: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!?/",
    },
    LetterRow {
        first: 0xE3,
        signs: ":&()'.,=-+%#",
    },
];

const ROWS_KANA: &[LetterRow] = &[
    LetterRow {
        first: 0x80,
        signs: "ハはヒひフふヘへホほカかキきクくケけコこサさシしスすセせソそタた",
    },
    LetterRow {
        first: 0xA0,
        signs: "チちツつテてトとウうアあイいエえオおナなニにヌぬネねノのマまミみ",
    },
    LetterRow {
        first: 0xC0,
        signs: "ヤやユゆヨよワわンんヲをッっャゃムむメめモもラらリりルるレれロろ",
    },
    LetterRow {
        first: 0xE0,
        signs: "ュゅョょァーィ",
    },
    LetterRow {
        first: 0xE8,
        signs: "ゥ",
    },
    LetterRow {
        first: 0xEA,
        signs: "ェ",
    },
    LetterRow {
        first: 0xEC,
        signs: "ォ",
    },
    LetterRow {
        first: 0xF0,
        signs: "。",
    },
    LetterRow {
        first: 0xF9,
        signs: "、",
    },
];

const ROWS_LARGE_JAPANESE: &[LetterRow] = &[
    LetterRow {
        first: 0x73,
        signs: "0123456789",
    },
    LetterRow {
        first: 0x7D,
        signs: "X",
    },
    LetterRow {
        first: 0xF1,
        signs: "ABYLR",
    },
    LetterRow {
        first: 0xE9,
        signs: "！",
    },
    LetterRow {
        first: 0xEB,
        signs: "？",
    },
    LetterRow {
        first: 0xEE,
        signs: "「」",
    },
    LetterRow {
        first: 0xFF,
        signs: " ",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Letter {
    code: u8,
    mark: u8,
    kana: bool,
}

fn code_in(rows: &[LetterRow], sign: u32) -> u8 {
    for row in rows {
        let mut code = row.first;
        let mut signs = row.signs;
        while let Some(there) = next_sign(&mut signs) {
            if there == sign {
                return code;
            }
            code = code.wrapping_add(1);
        }
    }
    BLANK
}

fn letter_of(sign: u32) -> Letter {
    const KANA: u32 = 0x3000;
    const MARKS: [u8; 3] = [0, MARK_VOICED, MARK_HALF_VOICED];
    if sign < KANA {
        return Letter {
            code: code_in(ROWS_LATIN, sign),
            mark: 0,
            kana: false,
        };
    }
    for (i, mark) in MARKS.iter().enumerate() {
        let code = code_in(ROWS_KANA, sign - i as u32);
        if code != BLANK {
            return Letter {
                code,
                mark: *mark,
                kana: true,
            };
        }
    }
    Letter {
        code: BLANK,
        mark: 0,
        kana: true,
    }
}

#[must_use]
pub fn art_has_letters(text: &str) -> bool {
    let mut text = text;
    while let Some(sign) = next_sign(&mut text) {
        if sign != u32::from(b' ') && letter_of(sign).code == BLANK {
            return false;
        }
    }
    true
}

#[must_use]
pub fn art_letters(text: &str) -> usize {
    let mut text = text;
    let mut count = 0;
    while next_sign(&mut text).is_some() {
        count += 1;
    }
    count
}

/// The game's own large letter codes; `|` becomes `new_line`.
pub fn art_large_codes(
    text: &str,
    new_line: u8,
    codes: &mut [u8],
    most: usize,
    japanese: bool,
) -> usize {
    let mut text = text;
    let mut count = 0usize;
    while let Some(sign) = next_sign(&mut text) {
        if count >= most || count >= codes.len() {
            break;
        }
        let letter = letter_of(sign);
        let before = if letter.mark == 0 {
            0
        } else if letter.mark == MARK_VOICED {
            VOICED_BEFORE
        } else {
            HALF_VOICED_BEFORE
        };
        let other = if japanese {
            code_in(ROWS_LARGE_JAPANESE, sign)
        } else {
            BLANK
        };
        let code = if sign == u32::from(b'|') {
            new_line
        } else if japanese && other != BLANK {
            other
        } else if sign == u32::from(b' ') {
            if japanese { BLANK } else { SPACE_LARGE }
        } else {
            letter.code.wrapping_sub(before)
        };
        if let Some(slot) = codes.get_mut(count) {
            *slot = code;
        }
        count += 1;
    }
    count
}

// ---- small ----

fn put_letter(
    screen: &mut ArtScreen,
    x: i32,
    y: i32,
    letter: Letter,
    colour: PauseColour,
    data: &PauseData<'_>,
) {
    let tiles = if letter.kana {
        data.letters_kana
    } else {
        Some(data.letters_latin)
    };
    let Some(tiles) = tiles else {
        return;
    };
    if letter.code == BLANK || letter.code < PAUSE_FIRST_LETTER as u8 {
        return;
    }
    let Some(colours) = data.letter_colours.get(colour as usize) else {
        return;
    };
    let index = usize::from(letter.code) - PAUSE_FIRST_LETTER;
    if let Some(tile) = tiles.get(index) {
        art_tile(screen, x, y, tile, colours, false);
    }
    if letter.mark != 0 {
        let mark_index = usize::from(letter.mark).wrapping_sub(PAUSE_FIRST_LETTER);
        if let Some(tile) = tiles.get(mark_index) {
            art_tile(screen, x, y - TILE, tile, colours, false);
        }
    }
}

pub fn art_text(
    screen: &mut ArtScreen,
    mut x: i32,
    y: i32,
    text: &str,
    colour: PauseColour,
    data: &PauseData<'_>,
) {
    let mut text = text;
    while let Some(sign) = next_sign(&mut text) {
        put_letter(screen, x, y, letter_of(sign), colour, data);
        x += LETTER_DOTS;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn art_codes(
    screen: &mut ArtScreen,
    mut x: i32,
    y: i32,
    codes: &[u8],
    count: usize,
    colour: PauseColour,
    data: &PauseData<'_>,
    japanese: bool,
) {
    const VOICED: u8 = 0x40;
    const HALF_VOICED: u8 = 0x69;
    const OTHERS: u8 = 0x73;
    for &code in codes.iter().take(count) {
        let mut letter = Letter {
            code,
            mark: 0,
            kana: japanese,
        };
        if japanese && (VOICED..OTHERS).contains(&code) {
            let half = code >= HALF_VOICED;
            letter.code = code.wrapping_add(if half {
                HALF_VOICED_BEFORE
            } else {
                VOICED_BEFORE
            });
            letter.mark = if half {
                MARK_HALF_VOICED
            } else {
                MARK_VOICED
            };
        }
        put_letter(screen, x, y, letter, colour, data);
        x += LETTER_DOTS;
    }
}

// ---- large ----

fn put_glyph(
    screen: &mut ArtScreen,
    x: i32,
    y: i32,
    glyph: &Glyph,
    colour: PauseColour,
    data: &PauseData<'_>,
) {
    let colours = data
        .letter_colours
        .get(colour as usize)
        .copied()
        .unwrap_or([0; PAUSE_LETTER_COLOURS]);
    for (row, line) in glyph.dots.iter().enumerate() {
        for (column, dot) in line.iter().enumerate() {
            if *dot != 0 {
                let colour = colours.get(usize::from(*dot)).copied().unwrap_or(0);
                art_dot(screen, x + column as i32, y + row as i32, colour);
            }
        }
    }
}

pub fn art_text_large(
    screen: &mut ArtScreen,
    mut x: i32,
    y: i32,
    text: &str,
    colour: PauseColour,
    data: &PauseData<'_>,
) -> i32 {
    let mut text = text;
    while let Some(sign) = next_sign(&mut text) {
        let letter = letter_of(sign);
        if letter.kana {
            let before = if letter.mark == 0 {
                0
            } else if letter.mark == MARK_VOICED {
                VOICED_BEFORE
            } else {
                HALF_VOICED_BEFORE
            };
            if letter.code != BLANK
                && let Some(glyphs) = data.glyphs_kana
                && let Some(glyph) =
                    glyphs.get(usize::from(letter.code.wrapping_sub(before)))
            {
                put_glyph(screen, x, y, glyph, colour, data);
            }
            x += 12;
        } else if letter.code != BLANK {
            if let Some(glyph) = data.glyphs_latin.get(usize::from(letter.code)) {
                put_glyph(screen, x, y, glyph, colour, data);
            }
            x += i32::from(
                data.widths_latin
                    .get(usize::from(letter.code))
                    .copied()
                    .unwrap_or(0),
            );
        } else {
            x += i32::from(
                data.widths_latin
                    .get(usize::from(SPACE_LARGE))
                    .copied()
                    .unwrap_or(0),
            );
        }
    }
    x
}

pub fn art_story_name(
    screen: &mut ArtScreen,
    mut x: i32,
    y: i32,
    letters: &[u16],
    data: &PauseData<'_>,
) {
    for &letter in letters.iter().take(PAUSE_STORY_NAME) {
        if letter == PAUSE_NO_LETTER {
            break;
        }
        let at = usize::from(letter);
        if at < data.text_glyphs.len() {
            if let Some(glyph) = data.text_glyphs.get(at) {
                put_glyph(screen, x, y, glyph, PauseColour::Large, data);
            }
            x += i32::from(data.text_glyph_widths.get(at).copied().unwrap_or(0));
        }
    }
}

// ---- pictures ----

fn put_square(screen: &mut ArtScreen, x: i32, y: i32, tiles: &[Tile], colours: &[u16]) {
    for (i, tile) in tiles.iter().enumerate().take(4) {
        art_tile(
            screen,
            x + (i % 2) as i32 * TILE,
            y + (i / 2) as i32 * TILE,
            tile,
            colours,
            false,
        );
    }
}

pub fn art_hand(screen: &mut ArtScreen, x: i32, y: i32, data: &PauseData<'_>) {
    put_square(
        screen,
        x - ART_HAND,
        y - 1,
        data.hand,
        data.hand_colours,
    );
}

pub fn art_face(screen: &mut ArtScreen, x: i32, y: i32, character: usize, data: &PauseData<'_>) {
    if let (Some(tiles), Some(colours)) = (
        data.faces.get(character),
        data.face_colours.get(character),
    ) {
        put_square(screen, x, y, tiles, colours);
    }
}

pub fn art_pause(screen: &mut ArtScreen, x: i32, y: i32, data: &PauseData<'_>) {
    const TOP: i32 = 1;
    const BOTTOM: i32 = 6;
    const BAR: i32 = 2;
    const FIRST: i32 = 1;
    const SECOND: i32 = 5;
    const LIT: usize = 3;
    let white = data
        .letter_colours
        .get(PauseColour::White as usize)
        .and_then(|colours| colours.get(LIT))
        .copied()
        .unwrap_or(0);
    for row in TOP..=BOTTOM {
        for beside in 0..BAR {
            art_dot(screen, x + FIRST + beside, y + row, white);
            art_dot(screen, x + SECOND + beside, y + row, white);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::menus::PAUSE_WINDOW_TILES;
    use crate::pause::PauseData;

    fn empty_data<'a>() -> PauseData<'a> {
        PauseData {
            letters_latin: &[],
            letters_kana: None,
            letter_colours: &[],
            glyphs_latin: &[],
            glyphs_kana: None,
            widths_latin: &[],
            window_tiles: &[],
            window_colours: &[],
            window_pattern: &[],
            window_shades: &[],
            hand: &[],
            hand_colours: &[],
            faces: &[],
            face_colours: &[],
            chapters: &[],
            chapter_starts: &[],
            eras: &[],
            place_eras: &[],
            text_glyphs: &[],
            text_glyph_widths: &[],
            window_designs: PAUSE_WINDOW_DESIGNS,
        }
    }

    #[test]
    fn colour_expansion_and_dots_match_reference() {
        assert_eq!(colour_of(0, 0), 0xFF00_0000);
        assert_eq!((colour_of(31, 0) >> 16) & 0xFF, 0xFF);
        assert_eq!(colour_of(0, 5), 0xFF29_2929);
        let mut screen = ArtScreen::new();
        art_dot(&mut screen, 2, 3, 0x001F);
        assert_eq!(screen.at(2, 3), 0xFFFF_0000);
        screen.put(-1, 0, 1);
        screen.put(256, 0, 1);
        screen.put(0, 224, 1);
        assert_eq!(screen.at(-1, 0), 0);
    }

    #[test]
    fn utf8_letters_and_large_codes_follow_the_rows() {
        assert!(art_has_letters("Ab 9!ハは"));
        assert!(!art_has_letters("é"));
        assert_eq!(art_letters("Abハ"), 3);
        let mut codes = [0u8; 8];
        let count = art_large_codes("A|1", 0x0A, &mut codes, 8, false);
        assert_eq!(count, 3);
        assert_eq!(codes[..3], [0xA0, 0x0A, 0xD5]);
        let count = art_large_codes("A", 0x0A, &mut codes, 8, true);
        assert_eq!(count, 1);
        assert_eq!(codes[0], 0xF1);
    }

    #[test]
    fn window_and_pause_icon_draw_nothing_outside_the_screen() {
        let mut tile = Tile::default();
        tile.dots[0][0] = 1;
        let mut tiles = [[Tile::default(); PAUSE_WINDOW_TILES]; 1];
        tiles[0] = [tile; PAUSE_WINDOW_TILES];
        let pattern = [0u8; 16];
        let mut colours = [[0u16; 8]; 1];
        colours[0][1] = 0x001F;
        let shades = [0i8; PAUSE_WINDOW_SHADES];
        let data = PauseData {
            letter_colours: &[[0, 0, 0, 0x7FFF]],
            window_tiles: &tiles,
            window_colours: &colours,
            window_pattern: &pattern,
            window_shades: &shades,
            ..empty_data()
        };
        let mut screen = ArtScreen::new();
        let box_ = ArtBox {
            x: -1,
            y: -1,
            columns: 4,
            rows: 4,
        };
        art_window(&mut screen, &box_, 0, &data);
        assert_eq!(screen.at(-1, -1), 0);
        assert_ne!(screen.at(7, 7), 0);
        art_clear(&mut screen);
        assert_eq!(screen.at(7, 7), 0);
        art_pause(&mut screen, 0, 0, &data);
        assert_eq!(screen.at(1, 1), 0xFFFF_FFFF);
        assert_eq!(screen.at(0, 0), 0);
    }
}

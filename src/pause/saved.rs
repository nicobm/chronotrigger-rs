//! `pause_saved.c`: the quick save as the menu shows a saved game.

use crate::data::tables::menus::{
    PAUSE_CHAPTERS, PAUSE_ERAS, PAUSE_PLACES, PAUSE_STORY_NAME,
};
use crate::data::tables::{NAME_LETTERS, NAMES};
use crate::pause::art::{
    ArtBox, ArtScreen, LETTER_DOTS, PauseColour, art_codes, art_face, art_story_name, art_text,
    art_window,
};
use crate::pause::{PauseData, PauseHost, PausePage};
use crate::system::game::{Game, PARTY, PlayTime};
use crate::system::language::language_names_fit;
use crate::system::types::LanguageState;

/// Where the two answers stand, in dots.
pub const SAVED_ANSWERS_X: i32 = 200;
pub const SAVED_YES_Y: i32 = 96;
pub const SAVED_NO_Y: i32 = 112;

fn at(letters: i32) -> i32 {
    letters * LETTER_DOTS
}

#[derive(Clone, Copy)]
struct MenuWord {
    count: usize,
    english: [u8; 7],
    japanese: [u8; 7],
}

impl MenuWord {
    const fn new(english: &[u8], japanese: &[u8]) -> Self {
        let mut en = [0u8; 7];
        let mut jp = [0u8; 7];
        let mut i = 0;
        while i < english.len() && i < 7 {
            en[i] = english[i];
            i += 1;
        }
        let mut i = 0;
        while i < japanese.len() && i < 7 {
            jp[i] = japanese[i];
            i += 1;
        }
        Self {
            count: english.len(),
            english: en,
            japanese: jp,
        }
    }

    fn codes(&self, japanese: bool) -> [u8; 7] {
        if japanese { self.japanese } else { self.english }
    }
}

const WORD_TIME: MenuWord = MenuWord::new(&[0xB3, 0xA8, 0xAC, 0xA4], &[0x3C, 0x3A, 0xF7, 0x38]);
const WORD_MONEY: MenuWord = MenuWord::new(&[0xA6], &[0x39]);
const WORD_SAVES: MenuWord = MenuWord::new(
    &[0xB2, 0xBA, 0xCF, 0xBE, 0xFF, 0xEE, 0xFF],
    &[0x9A, 0xE5, 0x44, 0x8B, 0xAD, 0x99, 0xA9],
);
const WORD_LEVEL: MenuWord = MenuWord::new(&[0xAB, 0xB5], &[0xF4, 0x3D]);
const WORD_HP: MenuWord = MenuWord::new(&[0xA7, 0xAF], &[0xF6, 0xF8]);
const WORD_MP: MenuWord = MenuWord::new(&[0xAC, 0xAF], &[0xF7, 0xF8]);

fn put_word(
    screen: &mut ArtScreen,
    column: i32,
    row: i32,
    word: &MenuWord,
    japanese: bool,
    data: &PauseData<'_>,
) {
    let codes = word.codes(japanese);
    art_codes(
        screen,
        at(column),
        at(row),
        &codes,
        word.count,
        PauseColour::White,
        data,
        japanese,
    );
}

const BLANK: u8 = 0xFF;
const MOST_DIGITS: usize = 7;

fn number_codes(number: u32, digits: usize, japanese: bool) -> [u8; MOST_DIGITS] {
    const ZERO_EN: u8 = 0xD4;
    const ZERO_JP: u8 = 0x73;
    let zero = if japanese { ZERO_JP } else { ZERO_EN };
    let mut codes = [BLANK; MOST_DIGITS];
    let mut value = number;
    let digits = digits.min(MOST_DIGITS);
    for i in (1..=digits).rev() {
        codes[i - 1] = if value == 0 && i < digits {
            BLANK
        } else {
            zero + (value % 10) as u8
        };
        value /= 10;
    }
    codes
}

fn put_number(
    screen: &mut ArtScreen,
    column: i32,
    row: i32,
    number: u32,
    digits: usize,
    japanese: bool,
    data: &PauseData<'_>,
) {
    let codes = number_codes(number, digits, japanese);
    art_codes(
        screen,
        at(column),
        at(row),
        &codes,
        digits.min(MOST_DIGITS),
        PauseColour::White,
        data,
        japanese,
    );
}

// ---- the party ----

fn is_there(saved: &Game, member: u8) -> bool {
    (member & crate::system::game::NOBODY) == 0
        && usize::from(member) < crate::system::game::CHARACTERS
        && saved
            .characters
            .get(usize::from(member))
            .is_some_and(|character| character.hp_most != 0)
}

fn put_level(
    screen: &mut ArtScreen,
    column: i32,
    row: i32,
    level: u8,
    japanese: bool,
    data: &PauseData<'_>,
) {
    const MOST_LEVEL: u8 = 99;
    const STAR: u8 = 0x2F;
    if level < MOST_LEVEL {
        put_number(screen, column, row, u32::from(level), 2, japanese, data);
    } else {
        let stars = [STAR, STAR];
        art_codes(
            screen,
            at(column),
            at(row),
            &stars,
            stars.len(),
            PauseColour::White,
            data,
            japanese,
        );
    }
}

fn put_member(
    screen: &mut ArtScreen,
    saved: &Game,
    number: usize,
    row: i32,
    japanese: bool,
    data: &PauseData<'_>,
) {
    const FACE: i32 = 15;
    const NAME: i32 = 18;
    const LEVEL_WORD: i32 = 24;
    const HP_NUMBER: i32 = 20;
    const SECOND_NUMBER: i32 = 27;
    let Some(who) = saved.characters.get(number) else {
        return;
    };
    let Some(name) = saved.names.get(number) else {
        return;
    };
    let mut letters = 0usize;
    while letters < NAME_LETTERS - 1 && name[letters] != 0 {
        letters += 1;
    }
    art_face(screen, at(FACE), at(row), number, data);
    art_codes(
        screen,
        at(NAME),
        at(row),
        name,
        letters,
        PauseColour::White,
        data,
        japanese,
    );
    put_word(screen, LEVEL_WORD, row, &WORD_LEVEL, japanese, data);
    put_level(screen, SECOND_NUMBER, row, who.level, japanese, data);
    put_word(screen, NAME, row + 1, &WORD_HP, japanese, data);
    put_number(screen, HP_NUMBER, row + 1, u32::from(who.hp), 3, japanese, data);
    put_word(screen, LEVEL_WORD, row + 1, &WORD_MP, japanese, data);
    put_number(screen, SECOND_NUMBER, row + 1, u32::from(who.mp), 2, japanese, data);
}

fn put_party(
    screen: &mut ArtScreen,
    saved: &Game,
    japanese: bool,
    data: &PauseData<'_>,
) {
    const FIRST_ROW: i32 = 17;
    const ROWS_EACH: i32 = 3;
    let mut row = FIRST_ROW;
    for place in 0..PARTY {
        let Some(&member) = saved.march.get(place) else {
            continue;
        };
        if is_there(saved, member) {
            put_member(screen, saved, usize::from(member), row, japanese, data);
            row += ROWS_EACH;
        }
    }
}

// ---- the game ----

fn chapter_of(story_progress: u8, starts: &[u8]) -> usize {
    let mut chapter = PAUSE_CHAPTERS - 1;
    while chapter > 0
        && story_progress
            < starts.get(chapter).copied().unwrap_or(u8::MAX)
    {
        chapter -= 1;
    }
    chapter
}

fn put_time(
    screen: &mut ArtScreen,
    row: i32,
    time: &PlayTime,
    japanese: bool,
    data: &PauseData<'_>,
) {
    const HOURS: i32 = 8;
    const COLON_AT: i32 = 10;
    const MINUTES: i32 = 11;
    const MOST_HOURS: u32 = 99;
    const MOST_MINUTES: u32 = 59;
    const COLON: u8 = 0x2D;
    let over = time.past_hundred_hours;
    let hours = if over {
        MOST_HOURS
    } else {
        u32::from(time.hour_tens) * 10 + u32::from(time.hour_ones)
    };
    let minutes = if over {
        MOST_MINUTES
    } else {
        u32::from(time.minute_tens) * 10 + u32::from(time.minute_ones)
    };
    put_number(screen, HOURS, row, hours, 2, japanese, data);
    art_codes(
        screen,
        at(COLON_AT),
        at(row),
        &[COLON],
        1,
        PauseColour::White,
        data,
        japanese,
    );
    put_number(screen, MINUTES, row, minutes, 2, japanese, data);
}

fn put_figures(
    screen: &mut ArtScreen,
    saved: &Game,
    japanese: bool,
    data: &PauseData<'_>,
) {
    const WORDS: i32 = 3;
    const TIME_ROW: i32 = 20;
    const MONEY_ROW: i32 = 22;
    const SAVES_ROW: i32 = 24;
    const MONEY: i32 = 5;
    const MONEY_WORD: i32 = 12;
    const SAVES: i32 = 10;
    const ERA_X: i32 = 32;
    const ERA_Y: i32 = 140;
    const MOST_SAVES: u16 = 999;
    const MONEY_MARK_AT: usize = 0x190;
    const NO_MONEY: u8 = 0x80;
    let money = if saved.story.get(MONEY_MARK_AT).copied().unwrap_or(0) & NO_MONEY != 0 {
        0
    } else {
        saved.money
    };
    let place = usize::from(saved.arrival.place) % PAUSE_PLACES;
    let era = usize::from(data.place_eras.get(place).copied().unwrap_or(0))
        % PAUSE_ERAS;
    if let Some(letters) = data.eras.get(era) {
        art_story_name(screen, ERA_X, ERA_Y, letters, data);
    }
    put_word(screen, WORDS, TIME_ROW, &WORD_TIME, japanese, data);
    put_time(screen, TIME_ROW, &saved.time, japanese, data);
    put_number(screen, MONEY, MONEY_ROW, money, MOST_DIGITS, japanese, data);
    put_word(screen, MONEY_WORD, MONEY_ROW, &WORD_MONEY, japanese, data);
    put_word(screen, WORDS, SAVES_ROW, &WORD_SAVES, japanese, data);
    put_number(
        screen,
        SAVES,
        SAVES_ROW,
        u32::from(saved.times_saved.min(MOST_SAVES)),
        3,
        japanese,
        data,
    );
}

fn put_question(
    screen: &mut ArtScreen,
    page: PausePage,
    japanese: bool,
    data: &PauseData<'_>,
) {
    const LINES: usize = 3;
    const X: i32 = 188;
    const Y: i32 = 60;
    const DOWN: i32 = 12;
    let english: [&str; LINES] = match page {
        PausePage::Save => ["Erase", "old", "save?"],
        PausePage::Load => ["Load", "this", "save?"],
        PausePage::Saved => ["Game", "saved.", ""],
        PausePage::First => ["", "", ""],
    };
    let japanese_text: [&str; LINES] = match page {
        PausePage::Save => ["これをけして", "かきこんでも", "いいですか?"],
        PausePage::Load => ["これを", "ロードして", "いいですか?"],
        PausePage::Saved => ["セーブ", "しました", ""],
        PausePage::First => ["", "", ""],
    };
    for line in 0..LINES {
        let text = if japanese {
            japanese_text[line]
        } else {
            english[line]
        };
        art_text(
            screen,
            X,
            Y + line as i32 * DOWN,
            text,
            PauseColour::White,
            data,
        );
    }
    if page != PausePage::Saved {
        art_text(
            screen,
            SAVED_ANSWERS_X,
            SAVED_YES_Y,
            if japanese { "はい" } else { "Yes" },
            PauseColour::White,
            data,
        );
        art_text(
            screen,
            SAVED_ANSWERS_X,
            SAVED_NO_Y,
            if japanese { "いいえ" } else { "No" },
            PauseColour::White,
            data,
        );
    }
}

/// `saved_draw`: the quick save as the menu shows a saved game.
pub fn saved_draw(
    screen: &mut ArtScreen,
    saved: Option<&Game>,
    page: PausePage,
    host: &dyn PauseHost,
    data: &PauseData<'_>,
) {
    let Some(saved) = saved else {
        return;
    };
    let mut shown: Game = saved.clone();
    let japanese = host.language_japanese();
    let language = LanguageState {
        now: if japanese {
            crate::system::types::Language::Japanese
        } else {
            crate::system::types::Language::English
        },
        japanese,
    };
    let mut names = [[0u8; NAME_LETTERS]; NAMES];
    for (slot, name) in names.iter_mut().zip(host.first_names()) {
        *slot = *name;
    }
    language_names_fit(&language, &mut shown, &names);
    let boxes = [
        ArtBox {
            x: 16,
            y: 16,
            columns: 28,
            rows: 4,
        },
        ArtBox {
            x: 176,
            y: 48,
            columns: 8,
            rows: 10,
        },
        ArtBox {
            x: 16,
            y: 128,
            columns: 12,
            rows: 10,
        },
        ArtBox {
            x: 112,
            y: 128,
            columns: 16,
            rows: 10,
        },
    ];
    let design = u32::from(shown.settings.window_design);
    for box_ in &boxes {
        art_window(screen, box_, design, data);
    }
    let story = shown.story.first().copied().unwrap_or(0);
    let chapter = chapter_of(story, data.chapter_starts);
    if let Some(letters) = data.chapters.get(chapter) {
        let letters: &[u16; PAUSE_STORY_NAME] = letters;
        art_story_name(screen, 64, 28, letters, data);
    }
    put_figures(screen, &shown, japanese, data);
    put_party(screen, &shown, japanese, data);
    put_question(screen, page, japanese, data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_leading_blanks_and_a_last_digit() {
        assert_eq!(number_codes(0, 3, false), [BLANK, BLANK, 0xD4, BLANK, BLANK, BLANK, BLANK]);
        assert_eq!(number_codes(7, 3, false)[..3], [BLANK, BLANK, 0xD4 + 7]);
        assert_eq!(number_codes(123, 3, false)[..3], [0xD4 + 1, 0xD4 + 2, 0xD4 + 3]);
        assert_eq!(number_codes(5, 2, true)[..2], [BLANK, 0x73 + 5]);
    }

    #[test]
    fn chapter_starts_select_the_last_chapter_reached() {
        let starts = [0, 5, 10, 20];
        assert_eq!(chapter_of(0, &starts), 0);
        assert_eq!(chapter_of(5, &starts), 1);
        assert_eq!(chapter_of(10, &starts), 2);
        assert_eq!(chapter_of(19, &starts), 2);
        assert_eq!(chapter_of(20, &starts), 3);
        assert_eq!(chapter_of(200, &starts), 3);
    }

    #[test]
    fn member_presence_requires_a_living_character() {
        let mut game = Game::default();
        game.characters[0].hp_most = 10;
        assert!(is_there(&game, 0));
        assert!(!is_there(&game, 1));
        assert!(!is_there(&game, 0x80));
        assert!(!is_there(&game, 7));
    }
}

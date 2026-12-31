//! `native/ct/src/data/touch_texts.c`: what the texts say of the pad's
//! buttons, said anew for a finger.

use crate::data::format::BlockSet;
use crate::pause::art::art_large_codes;
use crate::system::types::Language;
use crate::world::text::TextStop;

use super::field::DIALOGUE_LISTS;

/// `MENU_NOTICES`: the notice list stands in for dialogue list 26.
pub const MENU_NOTICES: usize = DIALOGUE_LISTS;
pub const TEXTS_MOST: usize = 40;
pub const BYTES_MOST: usize = 8192;

/// One replacement of words in a dialogue or menu-notice text (`NewWords`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewWords {
    pub list: u8,
    pub number: u16,
    pub from: u16,
    pub bytes: u16,
    pub words: &'static str,
}

const WORDS_ENGLISH: &[NewWords] = &[
    NewWords { list: 1, number: 94, from: 14, bytes: 19, words: "Touch Drink much times!" },
    NewWords { list: 1, number: 166, from: 0, bytes: 18, words: "Touch 1 2 3 4 5 to dance!!" },
    NewWords { list: 1, number: 166, from: 19, bytes: 13, words: "Touch Stop to stop." },
    NewWords { list: 2, number: 3, from: 24, bytes: 34, words: "Run after him, and touch Talk|to catch him!" },
    NewWords { list: 2, number: 4, from: 49, bytes: 64, words: "Stand before the console and touch|Code to access the|secret passage, squeek." },
    NewWords { list: 2, number: 36, from: 137, bytes: 25, words: "Touch Time for the time gauge." },
    NewWords { list: 2, number: 36, from: 163, bytes: 28, words: "Then touch the era you want." },
    NewWords { list: 2, number: 40, from: 68, bytes: 25, words: "Time displays the time gauge." },
    NewWords { list: 2, number: 40, from: 94, bytes: 50, words: "Touch a destination in time|to select it." },
    NewWords { list: 2, number: 40, from: 145, bytes: 52, words: "Touch Board and Land to board and|get off the device, and Go to|warp through time." },
    NewWords { list: 2, number: 41, from: 51, bytes: 25, words: "Time displays the time gauge." },
    NewWords { list: 2, number: 41, from: 77, bytes: 50, words: "Touch a destination in time|to select it." },
    NewWords { list: 2, number: 41, from: 128, bytes: 52, words: "Touch Board and Land to board and|get off the device, and Go to|warp through time." },
    NewWords { list: 3, number: 61, from: 0, bytes: 45, words: "After running and dashing|here and there, I'm pooped!" },
    NewWords { list: 3, number: 63, from: 12, bytes: 29, words: "Touch 1, 2, 3 and 4 to dance!" },
    NewWords { list: 6, number: 94, from: 0, bytes: 18, words: "Touch Move to move the" },
    NewWords { list: 6, number: 115, from: 0, bytes: 37, words: "Hold down Run to|escape from battle!" },
    NewWords { list: 7, number: 14, from: 61, bytes: 47, words: "Use the stick to steer.|Touch Boost for a Turbo Boost." },
    NewWords { list: 7, number: 108, from: 68, bytes: 20, words: "You can change perspective." },
    NewWords { list: 7, number: 109, from: 56, bytes: 20, words: "You can change perspective." },
    NewWords { list: 9, number: 119, from: 32, bytes: 30, words: "Touch Party to|switch party members." },
    NewWords { list: 9, number: 121, from: 130, bytes: 19, words: "the light and touch Enter." },
    NewWords { list: 20, number: 25, from: 0, bytes: 28, words: "Touch Talk while facing the|bell." },
    NewWords { list: 20, number: 25, from: 53, bytes: 17, words: "touch Stop!" },
    NewWords { list: 20, number: 31, from: 23, bytes: 25, words: "Touch Drink as fast as you can!" },
    NewWords { list: MENU_NOTICES as u8, number: 0, from: 14, bytes: 27, words: "then touch|the tick." },
];

const WORDS_RESTORED: &[NewWords] = &[
    NewWords { list: 20, number: 31, from: 25, bytes: 38, words: "Touch Drink as fast as you can!" },
];

const WORDS_JAPANESE: &[NewWords] = &[
    NewWords { list: 1, number: 94, from: 12, bytes: 8, words: "「のむ」をれんだ！" },
    NewWords { list: 1, number: 166, from: 0, bytes: 9, words: "1から5でダンス" },
    NewWords { list: 1, number: 166, from: 11, bytes: 5, words: "「とまる」でやめる" },
    NewWords { list: 2, number: 3, from: 19, bytes: 14, words: "はしっておいかけて|「はなす」で" },
    NewWords { list: 2, number: 4, from: 40, bytes: 21, words: "そのまえで|「あんごう」にふれるで" },
    NewWords { list: 2, number: 36, from: 121, bytes: 9, words: "「じだい」で" },
    NewWords { list: 2, number: 36, from: 146, bytes: 16, words: "いきたいじだいにふれると" },
    NewWords { list: 2, number: 40, from: 38, bytes: 6, words: "「じだい」デ" },
    NewWords { list: 2, number: 40, from: 56, bytes: 35, words: "タイムゲージノ|イキサキニ フレテ エラブ" },
    NewWords { list: 2, number: 40, from: 93, bytes: 5, words: "「のる」「おりる」「いく」デ" },
    NewWords { list: 2, number: 41, from: 29, bytes: 6, words: "「じだい」デ" },
    NewWords { list: 2, number: 41, from: 47, bytes: 35, words: "タイムゲージノ|イキサキニ フレテ エラブ" },
    NewWords { list: 2, number: 41, from: 84, bytes: 5, words: "「のる」「おりる」「いく」デ" },
    NewWords { list: 3, number: 61, from: 0, bytes: 8, words: "あちこち" },
    NewWords { list: 3, number: 63, from: 14, bytes: 8, words: "1から4で" },
    NewWords { list: 6, number: 94, from: 19, bytes: 5, words: "「うごかす」で" },
    NewWords { list: 6, number: 115, from: 0, bytes: 11, words: "「にげる」をおしつづけると" },
    NewWords { list: 7, number: 14, from: 67, bytes: 31, words: "スティックヲ タオスト|ソノムキニ、イドウスル。" },
    NewWords { list: 7, number: 14, from: 99, bytes: 12, words: "ターボハ「ブースト」ニフレロ。" },
    NewWords { list: 7, number: 108, from: 42, bytes: 4, words: "" },
    NewWords { list: 7, number: 109, from: 33, bytes: 4, words: "" },
    NewWords { list: 9, number: 119, from: 11, bytes: 5, words: "「なかま」で" },
    NewWords { list: 9, number: 121, from: 107, bytes: 9, words: "「はいる」をおせば" },
    NewWords { list: 12, number: 155, from: 7, bytes: 3, words: "Yの" },
    NewWords { list: 12, number: 156, from: 7, bytes: 3, words: "Yの" },
    NewWords { list: 12, number: 157, from: 7, bytes: 3, words: "Yの" },
    NewWords { list: 12, number: 158, from: 7, bytes: 3, words: "Yの" },
    NewWords { list: 12, number: 159, from: 4, bytes: 4, words: "Xの" },
    NewWords { list: 12, number: 160, from: 7, bytes: 3, words: "Xの" },
    NewWords { list: 12, number: 161, from: 7, bytes: 3, words: "Xの" },
    NewWords { list: 12, number: 162, from: 4, bytes: 4, words: "Xの" },
    NewWords { list: 20, number: 25, from: 7, bytes: 9, words: "「はなす」をおしな。" },
    NewWords { list: 20, number: 25, from: 32, bytes: 6, words: "「とまる」だ。" },
    NewWords { list: 20, number: 31, from: 18, bytes: 8, words: "「のむ」をれんだ！" },
    NewWords { list: MENU_NOTICES as u8, number: 3, from: 0, bytes: 15, words: "チェックにふれてください" },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextList {
    Dialogue(usize),
    MenuNotices,
}

impl TextList {
    fn list_number(self) -> u8 {
        match self {
            Self::Dialogue(number) => number as u8,
            Self::MenuNotices => MENU_NOTICES as u8,
        }
    }
}

fn list_of<'a>(
    number: u8,
    dialogue_texts: &'a [BlockSet<'a>],
    menu_notices: &'a BlockSet<'a>,
) -> Option<&'a BlockSet<'a>> {
    if usize::from(number) == MENU_NOTICES {
        Some(menu_notices)
    } else {
        dialogue_texts.get(usize::from(number))
    }
}

fn add(bytes: &mut [u8], at: &mut usize, from: &[u8]) {
    let room = BYTES_MOST.saturating_sub(*at);
    let take = from.len().min(room);
    if let Some(slot) = bytes.get_mut(*at..*at + take) {
        slot.copy_from_slice(&from[..take]);
    }
    *at += take;
}

fn new_line_of(text: &[u8]) -> u8 {
    let ends = TextStop::LineEnds.as_u8();
    let indented = TextStop::LineEndsIndented.as_u8();
    for &byte in text {
        if byte == ends || byte == indented {
            return byte;
        }
    }
    ends
}

fn is_of(words: &NewWords, text: &NewWords) -> bool {
    words.list == text.list && words.number == text.number
}

fn restored_words(english: &NewWords, restored: bool) -> Option<&'static NewWords> {
    if !restored {
        return None;
    }
    WORDS_RESTORED.iter().find(|words| is_of(words, english))
}

/// The rewritten texts built by `touch_texts_make`.
#[derive(Clone, Debug, Default)]
pub struct TouchTexts {
    starts: Vec<u32>,
    bytes: Vec<u8>,
    made_of: Vec<(u8, u16)>,
}

impl TouchTexts {
    /// `touch_texts_make`: builds the texts with the touch controls' words.
    #[must_use]
    pub fn make(
        dialogue_texts: &[BlockSet<'_>],
        menu_notices: &BlockSet<'_>,
        language: Language,
    ) -> Self {
        let japanese = language == Language::Japanese;
        let restored = language == Language::Restored;
        let words = if japanese {
            WORDS_JAPANESE
        } else {
            WORDS_ENGLISH
        };
        let mut made = Self {
            starts: Vec::new(),
            bytes: vec![0; BYTES_MOST],
            made_of: Vec::new(),
        };
        let mut next = 0usize;
        let mut at = 0usize;
        while next < words.len() && made.made_of.len() < TEXTS_MOST {
            let first = &words[next];
            let Some(text) = list_of(first.list, dialogue_texts, menu_notices)
                .and_then(|list| list.get(usize::from(first.number)))
            else {
                break;
            };
            let mut read = 0usize;
            made.made_of.push((first.list, first.number));
            if let Ok(start) = u32::try_from(at) {
                made.starts.push(start);
            }
            while next < words.len() && is_of(&words[next], first) {
                let own = restored_words(&words[next], restored);
                let words_now = own.unwrap_or(&words[next]);
                let from = usize::from(words_now.from);
                let prefix = text.get(read..from).unwrap_or(&[]);
                add(&mut made.bytes, &mut at, prefix);
                let mut written = 0usize;
                if let Some(slot) = made.bytes.get_mut(at..) {
                    written = art_large_codes(
                        words_now.words,
                        new_line_of(text),
                        slot,
                        BYTES_MOST - at,
                        japanese,
                    );
                }
                at += written;
                read = from.saturating_add(usize::from(words_now.bytes));
                next += 1;
            }
            let rest = text.get(read..).unwrap_or(&[]);
            add(&mut made.bytes, &mut at, rest);
        }
        if let Ok(end) = u32::try_from(at) {
            made.starts.push(end);
        }
        made
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.made_of.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.made_of.is_empty()
    }

    #[must_use]
    pub fn made_of(&self) -> &[(u8, u16)] {
        &self.made_of
    }

    #[must_use]
    pub fn block(&self, n: usize) -> Option<&[u8]> {
        let start = usize::try_from(*self.starts.get(n)?).ok()?;
        let end = usize::try_from(*self.starts.get(n + 1)?).ok()?;
        self.bytes.get(start..end)
    }

    /// `touch_text`: the rewritten block for a dialogue or notice list, when
    /// touch controls are shown; otherwise the caller keeps the original.
    pub fn touch_text(
        &self,
        list: TextList,
        number: &mut u16,
        touch_shows: bool,
    ) -> Option<&[u8]> {
        if !touch_shows {
            return None;
        }
        let wanted = list.list_number();
        for (n, &(made_list, made_number)) in self.made_of.iter().enumerate() {
            if made_list == wanted && made_number == *number {
                *number = u16::try_from(n).unwrap_or(*number);
                return self.block(n);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_list() -> BlockSet<'static> {
        BlockSet::from_parts(vec![0], &[])
    }

    #[test]
    fn new_line_prefers_the_first_line_end_code() {
        assert_eq!(new_line_of(b"abc"), 5);
        assert_eq!(new_line_of(&[b'a', 6, b'b', 5]), 6);
        assert_eq!(new_line_of(&[b'a', 5, b'b', 6]), 5);
    }

    #[test]
    fn english_and_japanese_words_are_rewritten_and_selected() {
        let bytes = b"XXXXXXXXXXXXXXABCDEFGHIJKLMNOPQRSend";
        let mut lists: Vec<BlockSet<'_>> = Vec::new();
        for _ in 0..DIALOGUE_LISTS {
            lists.push(empty_list());
        }
        // A 167-entry list where only number 94 has the text.
        let mut starts = vec![0u32; 168];
        for start in starts.iter_mut().skip(95) {
            *start = bytes.len() as u32;
        }
        lists[1] = BlockSet::from_parts(starts, bytes);
        let notices = empty_list();
        let made = TouchTexts::make(&lists, &notices, Language::English);
        assert!(made.len() > 1);
        assert_eq!(made.made_of()[0], (1, 94));
        let block = made.block(0).expect("block");
        assert_eq!(&block[..14], b"XXXXXXXXXXXXXX");
        assert!(block.ends_with(b"end"));
        assert!(block.len() > 14 + 4);
        let mut number = 94u16;
        assert!(made
            .touch_text(TextList::Dialogue(1), &mut number, true)
            .is_some());
        assert_eq!(number, 0);
        let mut number = 94u16;
        assert!(made
            .touch_text(TextList::Dialogue(1), &mut number, false)
            .is_none());
    }

    #[test]
    fn restored_words_only_apply_in_the_restored_language() {
        let restored = WORDS_RESTORED[0];
        let english = WORDS_ENGLISH
            .iter()
            .find(|words| words.list == restored.list && words.number == restored.number)
            .expect("english entry");
        assert!(restored_words(english, true).is_some());
        assert!(restored_words(english, false).is_none());
    }
}

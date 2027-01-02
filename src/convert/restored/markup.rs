//! `convert/restored/markup.py`: a text of the text program written so that
//! it can be read, and back again.

use std::sync::LazyLock;

use regex::Regex;

use crate::convert::CResult;
use crate::convert::restored::letters::{
    FIRST_AMERICAN, FIRST_JAPANESE, american_letters, japanese_letters, restored_numbers,
};

pub const END: u8 = 0;
pub const PAUSE: u8 = 3;
pub const NEW_LINE: u8 = 6;
pub const EXTRA: u8 = 18;
pub const FIRST_WORD: u8 = 33;
pub const FIRST_EXTRA_WORD: u8 = 8;
pub const WORDS_BEFORE: u8 = 31;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Code(String),
    Letter(char),
    Empty,
}

const NAMED: &[(u8, &str)] = &[
    (4, "stop"),
    (5, "line"),
    (7, "button line"),
    (8, "button"),
    (9, "on line"),
    (10, "on"),
    (11, "page line"),
    (12, "page"),
    (13, "8"),
    (14, "16"),
    (15, "24"),
    (17, "who"),
    (19, "Crono"),
    (20, "Marle"),
    (21, "Lucca"),
    (22, "Robo"),
    (23, "Frog"),
    (24, "Ayla"),
    (25, "Magus"),
    (26, "crono"),
    (27, "first"),
    (28, "second"),
    (29, "third"),
    (30, "marle"),
    (31, "item"),
    (32, "Epoch"),
];

fn code_name(code: u8) -> Option<&'static str> {
    NAMED
        .iter()
        .find(|(number, _)| *number == code)
        .map(|(_, name)| *name)
}

pub(crate) fn code_of(name: &str) -> Option<u8> {
    NAMED
        .iter()
        .find(|(_, named)| *named == name)
        .map(|(number, _)| *number)
}

fn extra_of(name: &str) -> Option<u8> {
    match name {
        "tech" => Some(0),
        "enemy" => Some(1),
        _ => None,
    }
}

fn extra_name(extra: u8) -> CResult<&'static str> {
    match extra {
        0 => Ok("tech"),
        1 => Ok("enemy"),
        other => Err(format!("no extra code {other}")),
    }
}

fn token_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> =
        LazyLock::new(|| Regex::new(r"(?s)\{([^{}]*)\}|(.)").map_err(|error| error.to_string()));
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

/// A text of a cartridge as characters. `words`: the cartridge's common words.
pub fn readable(text: &[u8], words: &[Vec<u8>], japanese: bool) -> CResult<String> {
    let (letters, first) = if japanese {
        (japanese_letters(), FIRST_JAPANESE)
    } else {
        (american_letters(), FIRST_AMERICAN)
    };
    let mut out = String::new();
    let mut at = 0usize;
    while at < text.len() {
        let code = text[at];
        at += 1;
        if u16::from(code) >= first {
            match letters.get(&u16::from(code)) {
                Some(letter) => out.push(*letter),
                None => out.push_str(&format!("{{?{code:x}}}")),
            }
        } else if code >= FIRST_WORD {
            let index = usize::from(code - FIRST_WORD);
            let word = words
                .get(index)
                .ok_or_else(|| format!("common word {index} is missing"))?;
            out.push_str(&readable(word, words, japanese)?);
        } else if code == 1 || code == 2 {
            let second = *text
                .get(at)
                .ok_or_else(|| "text ends inside a two-byte letter".to_owned())?;
            at += 1;
            let number = (u16::from(code) << 8) | u16::from(second);
            match letters.get(&number) {
                Some(letter) => out.push(*letter),
                None => out.push_str(&format!("{{?{number:x}}}")),
            }
        } else if code == END {
            break;
        } else if code == PAUSE {
            let wait = *text
                .get(at)
                .ok_or_else(|| "pause has no length".to_owned())?;
            at += 1;
            out.push_str(&format!("{{wait {wait}}}"));
        } else if code == NEW_LINE {
            out.push('\n');
        } else if code == EXTRA {
            let extra = *text
                .get(at)
                .ok_or_else(|| "extra code is missing".to_owned())?;
            at += 1;
            if extra >= FIRST_EXTRA_WORD {
                let index = usize::from(extra - FIRST_EXTRA_WORD + WORDS_BEFORE);
                let word = words
                    .get(index)
                    .ok_or_else(|| format!("common word {index} is missing"))?;
                out.push_str(&readable(word, words, japanese)?);
            } else {
                out.push_str(&format!("{{{}}}", extra_name(extra)?));
            }
        } else if let Some(name) = code_name(code) {
            out.push_str(&format!("{{{name}}}"));
        } else {
            out.push_str(&format!("{{?{code:x}}}"));
        }
    }
    Ok(out)
}

/// The quotation marks and dots of a keyboard as the font has them.
pub fn plain_signs(text: &str) -> String {
    let text = text
        .replace("...", "…")
        .replace('\'', "’")
        .replace("--", "—");
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for letter in text.chars() {
        if letter == '"' {
            out.push(if inside { '”' } else { '“' });
            inside = !inside;
        } else {
            out.push(letter);
        }
    }
    out
}

/// `(what is in braces, None)` and `(None, a letter)`, one after the other.
pub fn tokens(text: &str) -> CResult<Vec<Token>> {
    let regex = token_regex()?;
    let mut out = Vec::new();
    for found in regex.captures_iter(text) {
        if let Some(code) = found.get(1) {
            if code.as_str().is_empty() {
                out.push(Token::Empty);
            } else {
                out.push(Token::Code(code.as_str().to_owned()));
            }
        } else if let Some(letter) = found.get(2) {
            let letter = letter
                .as_str()
                .chars()
                .next()
                .ok_or_else(|| "empty letter token".to_owned())?;
            out.push(Token::Letter(letter));
        }
    }
    Ok(out)
}

/// The bytes of a readable text for the English text program, with its end
/// code, and without common words.
pub fn encoded(text: &str) -> CResult<Vec<u8>> {
    let mut out = Vec::new();
    for token in tokens(text)? {
        match token {
            Token::Letter('\n') => out.push(NEW_LINE),
            Token::Letter(letter) => {
                let number = *restored_numbers()
                    .get(&letter)
                    .ok_or_else(|| format!("no letter for {letter:?} in {text:?}"))?;
                let byte = u8::try_from(number)
                    .map_err(|_| format!("letter {letter:?} does not fit in a byte"))?;
                out.push(byte);
            }
            Token::Code(code) => {
                if let Some(length) = code.strip_prefix("wait ") {
                    let wait = length
                        .parse::<u8>()
                        .map_err(|_| format!("bad wait length {length:?} in {text:?}"))?;
                    out.extend_from_slice(&[PAUSE, wait]);
                } else if let Some(extra) = extra_of(&code) {
                    out.extend_from_slice(&[EXTRA, extra]);
                } else if let Some(number) = code_of(&code) {
                    out.push(number);
                } else {
                    return Err(format!("no code {{{code}}} in {text:?}"));
                }
            }
            Token::Empty => return Err(format!("empty code in {text:?}")),
        }
    }
    out.push(END);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::restored::letters::{AMERICAN, DASH, JAPANESE, WAVE};

    #[test]
    fn readable_reads_letters_pauses_and_words() {
        let mut words = Vec::new();
        words.resize(usize::from(WORDS_BEFORE) + 1, Vec::new());
        words[0] = vec![0xA0];
        words[usize::from(WORDS_BEFORE)] = vec![0xA1];
        let data = vec![
            0xA0,
            PAUSE,
            12,
            NEW_LINE,
            FIRST_WORD,
            EXTRA,
            0,
            EXTRA,
            1,
            EXTRA,
            8,
            0,
        ];
        let shown = readable(&data, &words, false).expect("readable");
        assert_eq!(shown, "A{wait 12}\nA{tech}{enemy}B");
        assert_eq!(AMERICAN.chars().count(), 84);
        assert_eq!(JAPANESE.chars().next(), Some('バ'));
        assert!(american_letters().contains_key(&FIRST_AMERICAN));
        assert!(japanese_letters().contains_key(&FIRST_JAPANESE));
        assert!(restored_numbers().contains_key(&'—'));
        let _ = (DASH, WAVE);
    }

    #[test]
    fn markup_round_trips_restored_signs_and_codes() {
        assert_eq!(plain_signs("... -- \"hi\" 'x'"), "… — “hi” ’x’");
        let bytes = encoded("A—~{wait 12}{page}{tech}").expect("encoded");
        assert_eq!(bytes[0], 0xA0);
        assert_eq!(u8::try_from(DASH).ok(), bytes.get(1).copied());
        assert_eq!(u8::try_from(WAVE).ok(), bytes.get(2).copied());
        assert!(encoded('Ω'.to_string().as_str()).is_err());
        let parsed = tokens("{wait 12}A").expect("tokens");
        assert_eq!(
            parsed,
            vec![Token::Code("wait 12".to_owned()), Token::Letter('A')]
        );
        let input = "Hello“world”{page}";
        let bytes = encoded(input).expect("encoded");
        let back = readable(&bytes, &[], false).expect("readable");
        assert_eq!(back, input);
    }
}

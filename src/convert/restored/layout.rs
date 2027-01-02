//! `convert/restored/layout.py`: lines and pages for the dialogue window:
//! four lines, as wide as the American version's widest.

use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};

use crate::convert::CResult;
use crate::convert::restored::letters::restored_numbers;
use crate::convert::restored::markup::{Token, tokens};

pub const LINES: usize = 4;
pub const EDGE: i32 = 8;
pub const INDENT: i32 = 20;
pub const RIGHT: i32 = 240;
pub const NAME_DOTS: usize = 55;
pub const DASH_DOTS: usize = 9;
pub const WAVE_DOTS: usize = 8;
pub const CLOSES: &str = "{wait 0}";
pub const DOES_NOT_FIT: &str = "does not fit:";

const LAYOUT_NAMES: &[&str] = &[
    "Crono", "crono", "Marle", "marle", "Lucca", "Robo", "Frog", "Ayla", "Magus",
    "Epoch", "first", "second", "third", "who",
];
const OTHERS: &[(&str, usize)] = &[
    ("item", 70),
    ("tech", 70),
    ("enemy", 70),
    ("8", 21),
    ("16", 35),
    ("24", 49),
];

fn page_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> =
        LazyLock::new(|| Regex::new(r"\s*\{(page|on)(?: line)?\}\s*").map_err(|e| e.to_string()));
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

fn speaker_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> = LazyLock::new(|| {
        Regex::new(r"^(?:\{\w+\}|[A-Z][\w.’&-]*(?: (?:[A-Z\d][\w.’&-]*|&))*):")
            .map_err(|e| e.to_string())
    });
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

fn sentence_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> = LazyLock::new(|| {
        RegexBuilder::new(r"[.!?:,…—]\W*$")
            .build()
            .map_err(|e| e.to_string())
    });
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

fn slash_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> =
        LazyLock::new(|| Regex::new(r"\s+/\s+").map_err(|e| e.to_string()));
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

pub fn speaker_match(text: &str) -> bool {
    match speaker_regex() {
        Ok(regex) => regex.is_match(text),
        Err(_) => false,
    }
}

/// The speaker at the start of a text, including its colon, as the
/// American version writes it.
#[must_use]
pub fn speaker_at(text: &str) -> Option<String> {
    let regex = speaker_regex().ok()?;
    regex.find(text).map(|found| found.as_str().to_owned())
}

fn dot_name(code: &str, name_dots: usize) -> usize {
    if LAYOUT_NAMES.contains(&code) {
        name_dots
    } else {
        OTHERS
            .iter()
            .find(|(name, _)| *name == code)
            .map_or(0, |(_, dots)| *dots)
    }
}

/// The dots of every letter.
#[derive(Clone)]
pub struct Layout {
    widths: Vec<u8>,
}

impl Layout {
    #[must_use]
    pub fn new(widths: &[u8]) -> Self {
        Self {
            widths: widths.to_vec(),
        }
    }

    #[must_use]
    pub fn widths(&self) -> &[u8] {
        &self.widths
    }

    pub fn dots(&self, text: &str) -> CResult<usize> {
        self.dots_with_name(text, NAME_DOTS)
    }

    pub fn dots_with_name(&self, text: &str, name_dots: usize) -> CResult<usize> {
        let mut wide = 0usize;
        for token in tokens(text)? {
            match token {
                Token::Letter(letter) => {
                    if letter == '\n' {
                        continue;
                    }
                    let number = *restored_numbers()
                        .get(&letter)
                        .ok_or_else(|| format!("no letter number for {letter:?}"))?;
                    let width = *self
                        .widths
                        .get(usize::from(number))
                        .ok_or_else(|| format!("no width for letter {number:04x}"))?;
                    wide += usize::from(width);
                }
                Token::Code(code) => wide += dot_name(&code, name_dots),
                Token::Empty => {}
            }
        }
        Ok(wide)
    }

    fn wrapped(&self, text: &str, first: i32, begin: i32) -> CResult<Vec<String>> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let mut room = i64::from(RIGHT - first);
        for word in blank_split(text) {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && i64::try_from(self.dots(&longer)?).unwrap_or(i64::MAX) > room {
                lines.push(line);
                line = word.to_owned();
                room = i64::from(RIGHT - begin);
            } else {
                line = longer;
            }
            if i64::try_from(self.dots(&line)?).unwrap_or(i64::MAX) > room {
                return Err(format!("does not fit: too long for a line: {line}"));
            }
        }
        lines.push(line);
        Ok(lines)
    }

    fn page_lines(&self, text: &str, begin: i32, first: bool) -> CResult<Vec<String>> {
        let mut lines = Vec::new();
        let slash = slash_regex()?;
        let parts: Vec<&str> = slash.split(text).collect();
        for (n, part) in parts.into_iter().enumerate() {
            let lead = if first && n == 0 {
                let trimmed = part.trim_start();
                &part[..part.len() - trimmed.len()]
            } else {
                ""
            };
            let first_dots = (if n != 0 || !first { begin } else { EDGE })
                + i32::try_from(self.dots(lead)?).unwrap_or(0);
            let wrapped = self.wrapped(part.trim(), first_dots, begin)?;
            if let Some((head, rest)) = wrapped.split_first() {
                lines.push(format!("{lead}{head}"));
                lines.extend(rest.iter().cloned());
            }
        }
        Ok(lines)
    }

    fn pages(&self, mut text: &str, begin: i32, mut first: bool) -> CResult<Vec<Vec<String>>> {
        let mut pages = Vec::new();
        loop {
            let lines = self.page_lines(text, begin, first)?;
            if lines.len() <= LINES {
                pages.push(lines);
                return Ok(pages);
            }
            let mut ends = Vec::new();
            for (start, end) in sentence_matches_from(text, 0) {
                let candidate = text
                    .get(..end)
                    .ok_or_else(|| "sentence end out of bounds".to_owned())?
                    .trim_end_matches([' ', '/']);
                if self.page_lines(candidate, begin, first)?.len() <= LINES {
                    ends.push(start);
                }
            }
            let Some(&last) = ends.last() else {
                return Err(format!("does not fit: a sentence longer than a page: {text}"));
            };
            let mut best = ends.len() - 1;
            let rest_best = text
                .get(last..)
                .ok_or_else(|| "sentence start out of bounds".to_owned())?
                .trim_start_matches([' ', '/']);
            if best != 0 && self.page_lines(rest_best, begin, false)?.len() == 1 {
                best -= 1;
            }
            let Some((_, end)) = sentence_search_from(text, ends[best]) else {
                return Err(String::from("does not fit: no sentence end after split"));
            };
            let head = text
                .get(..end)
                .ok_or_else(|| "sentence end out of bounds".to_owned())?
                .trim_end_matches([' ', '/']);
            pages.push(self.page_lines(head, begin, first)?);
            text = text
                .get(end..)
                .ok_or_else(|| "sentence end out of bounds".to_owned())?
                .trim_start_matches([' ', '/']);
            first = false;
        }
    }

    pub fn laid_out(
        &self,
        text: &str,
        at_edge: bool,
        choice: Option<(usize, usize)>,
        answers: &[String],
        waits: Option<u32>,
    ) -> CResult<String> {
        let begin = if at_edge { EDGE } else { INDENT };
        let line = if at_edge { "{line}" } else { "\n" };
        let page = if at_edge { "{page line}" } else { "{page}" };
        let closes = text.ends_with(CLOSES);
        let text = if closes {
            text.strip_suffix(CLOSES)
                .ok_or_else(|| "missing closes suffix".to_owned())?
        } else {
            text
        };
        let parts = page_parts(text)?;
        let mut out: Vec<Vec<String>> = Vec::new();
        let mut breaks: Vec<String> = Vec::new();
        let mut n = 0usize;
        while n < parts.len() {
            let part = if n == 0 {
                parts[n].trim_end()
            } else {
                parts[n].trim()
            };
            let pages = if part.trim().is_empty() {
                vec![vec![String::new()]]
            } else {
                self.pages(part, begin, n == 0 || speaker_match(part))?
            };
            let count = pages.len();
            for (k, lines) in pages.into_iter().enumerate() {
                out.push(lines);
                let next = parts.get(n + 1).map(String::as_str);
                let br = if k + 1 < count || next.is_none() || next == Some("page") {
                    page.to_owned()
                } else if at_edge {
                    String::from("{on line}")
                } else {
                    String::from("{on}")
                };
                breaks.push(br);
            }
            n += 2;
        }
        if let Some(choice) = choice {
            self.with_answers(&mut out, &mut breaks, choice, answers, page)?;
        }
        if closes {
            breaks = vec![
                if at_edge { "{on line}" } else { "{on}" }.to_owned();
                breaks.len()
            ];
            for lines in &mut out {
                let Some(last) = lines.last_mut() else {
                    continue;
                };
                if !last.contains("{wait ") {
                    let wait = waits.filter(|value| *value != 0).unwrap_or(12);
                    last.push_str(&format!("{{wait {wait}}}"));
                }
            }
        }
        let limit = breaks.len().min(out.len().saturating_sub(1));
        for index in 0..limit {
            if !breaks[index].contains(" line")
                && out
                    .get(index + 1)
                    .and_then(|lines| lines.first())
                    .is_some_and(|first| speaker_match(first))
            {
                breaks[index] = breaks[index].replace('}', " line}");
            }
        }
        let mut shown = String::new();
        for (index, lines) in out.iter().enumerate() {
            shown.push_str(&lines.join(line));
            if index + 1 < out.len()
                && let Some(found) = breaks.get(index)
            {
                shown.push_str(found);
            }
        }
        if closes {
            shown.push_str(CLOSES);
        }
        Ok(shown)
    }

    fn with_answers(
        &self,
        out: &mut Vec<Vec<String>>,
        breaks: &mut Vec<String>,
        (first, last): (usize, usize),
        answers: &[String],
        page: &str,
    ) -> CResult<()> {
        if last < first || last - first + 1 != answers.len() {
            return Err(format!(
                "does not fit: {} answers for the lines {} to {}",
                answers.len(),
                first,
                last
            ));
        }
        let Some(question) = out.last().cloned() else {
            return Err(String::from("does not fit: no question"));
        };
        if question.len() > first {
            let before = if first == 0 {
                question.clone()
            } else {
                question
                    .get(..question.len() - first)
                    .ok_or_else(|| "question line range".to_owned())?
                    .to_vec()
            };
            let last_line = before
                .last()
                .ok_or_else(|| "question has no line".to_owned())?;
            let regex = sentence_regex()?;
            if !regex.is_match(last_line) {
                return Err(format!(
                    "does not fit: the question is too long for the lines over its answers: {}",
                    question.join(" / ")
                ));
            }
            out.pop();
            out.push(before);
            out.push(if first == 0 {
                Vec::new()
            } else {
                question
                    .get(question.len() - first..)
                    .ok_or_else(|| "question line range".to_owned())?
                    .to_vec()
            });
            breaks.pop();
            breaks.push(page.to_owned());
            breaks.push(page.to_owned());
        } else if question.len() < first
            && let Some(last_question) = out.last_mut()
        {
            last_question.resize(first, String::new());
        }
        if let Some(question) = out.last_mut() {
            for answer in answers {
                question.push(format!("   {answer}"));
            }
        }
        Ok(())
    }
}

fn blank_split(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (index, letter) in text.char_indices() {
        if letter != ' ' {
            continue;
        }
        let mut after = text[index + 1..].chars();
        let mut inside = false;
        for next in after.by_ref() {
            if next == '{' {
                break;
            }
            if next == '}' {
                inside = true;
                break;
            }
        }
        if !inside {
            out.push(&text[start..index]);
            start = index + 1;
        }
    }
    out.push(&text[start..]);
    out
}

fn page_parts(text: &str) -> CResult<Vec<String>> {
    let regex = page_regex()?;
    let mut parts = Vec::new();
    let mut last = 0usize;
    for found in regex.captures_iter(text) {
        let whole = found
            .get(0)
            .ok_or_else(|| "empty page match".to_owned())?;
        parts.push(text[last..whole.start()].to_owned());
        let group = found
            .get(1)
            .ok_or_else(|| "page match has no group".to_owned())?;
        parts.push(group.as_str().to_owned());
        last = whole.end();
    }
    parts.push(text[last..].to_owned());
    Ok(parts)
}

fn sentence_matches_from(text: &str, start: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = start;
    while i < text.len() {
        let previous = text.get(..i).and_then(|head| head.chars().next_back());
        let after_sentence = previous.is_some_and(|letter| {
            matches!(letter, '.' | '!' | '?' | '…' | '—' | '♪' | '♥')
        });
        if after_sentence {
            let mut j = i;
            if let Some(close) = text.get(j..).and_then(|rest| rest.chars().next())
                && (close == '”' || close == ')')
            {
                j += close.len_utf8();
            }
            let whitespace_start = j;
            while let Some(letter) = text.get(j..).and_then(|rest| rest.chars().next()) {
                if letter.is_whitespace() {
                    j += letter.len_utf8();
                } else {
                    break;
                }
            }
            if j > whitespace_start
                && let Some(next) = text.get(j..).and_then(|rest| rest.chars().next())
                && !(next.is_ascii_lowercase() || next.is_whitespace())
            {
                out.push((i, j));
                i = j;
                continue;
            }
        }
        let Some(letter) = text.get(i..).and_then(|rest| rest.chars().next()) else {
            break;
        };
        i += letter.len_utf8();
    }
    out
}

fn sentence_search_from(text: &str, start: usize) -> Option<(usize, usize)> {
    sentence_matches_from(text, start).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new(&[8u8; 256])
    }

    #[test]
    fn layout_wraps_pages_and_answers() {
        let layout = layout();
        assert_eq!(layout.dots("Hello {Crono}").expect("dots"), 5 * 8 + 8 + 55);
        let shown = layout
            .laid_out("Hello world.", false, None, &[], None)
            .expect("layout");
        assert_eq!(shown, "Hello world.");
        let answers = vec![String::from("Yes"), String::from("No")];
        let shown = layout
            .laid_out(
                "Do you agree?{page}",
                false,
                Some((1, 2)),
                &answers,
                None,
            )
            .expect("answers");
        assert!(shown.contains("   Yes"));
        assert!(!shown.ends_with("{wait 0}"));
        let closing = layout
            .laid_out("Bye.{wait 0}", false, None, &[], Some(9))
            .expect("closes");
        assert!(closing.ends_with(CLOSES));
        assert!(closing.contains("{wait"));
    }

    #[test]
    fn layout_wraps_long_lines_with_spaces_inside_braces() {
        let layout = layout();
        let text = "One two {wait 12} three";
        assert_eq!(blank_split(text), vec!["One", "two", "{wait 12}", "three"]);
        assert_eq!(blank_split("One {wait 12}"), vec!["One", "{wait 12}"]);
        let _ = layout;
    }
}

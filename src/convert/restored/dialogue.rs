//! `convert/restored/dialogue.py`: the restored text for each text of the
//! dialogue, from its three sources and what was decided.

use regex::Regex;

use crate::convert::pymath::pyround_i32;
use crate::convert::restored::decisions::{Decision, Source};
use crate::convert::restored::layout::{DOES_NOT_FIT, Layout, RIGHT, EDGE, speaker_match};
use crate::convert::restored::markup;
use crate::convert::restored::sources::{Scripts, Text, CLOSES};
use crate::convert::restored::terms;
use crate::convert::CResult;

const SOFT_SET: &[char] = &['.', '!', '?', ':', '…', '—', '♪', '*', ')', '”'];
const MIDDLE: &str = "{middle} ";

fn regex(pattern: &str) -> CResult<Regex> {
    Regex::new(pattern).map_err(|error| error.to_string())
}

/// An official text without the lines it was broken into: those that end a
/// sentence stay.
pub fn flowing(text: &str) -> CResult<String> {
    let page = regex(r"\s*\{(page|on)(?: line)?\}\s*")?;
    let mut replaced = String::new();
    let mut last = 0usize;
    for found in page.captures_iter(text) {
        let whole = found.get(0).ok_or_else(|| "empty page match".to_owned())?;
        replaced.push_str(&text[last..whole.start()]);
        let group = found.get(1).ok_or_else(|| "page match has no group".to_owned())?;
        replaced.push('{');
        replaced.push_str(group.as_str());
        replaced.push('}');
        last = whole.end();
    }
    replaced.push_str(&text[last..]);
    let line = regex(r"\s*\{line\}\s*")?;
    let text = line.replace_all(&replaced, "\n");
    let newline = regex(r" *\n *")?;
    let text = newline.replace_all(text.trim(), "\n");
    let mut out = String::with_capacity(text.len());
    let mut previous: Option<char> = None;
    for letter in text.chars() {
        if letter == '\n' {
            if previous.is_some_and(|prev| SOFT_SET.contains(&prev)) {
                out.push_str(" / ");
            } else {
                out.push(' ');
            }
        } else {
            out.push(letter);
        }
        previous = Some(letter);
    }
    Ok(out)
}

pub struct Dialogue {
    pub layout: Layout,
    pub names: Vec<(String, String)>,
    pub pattern: terms::Pattern,
}

impl Dialogue {
    pub fn new(scripts: &Scripts, widths: &[u8]) -> CResult<Self> {
        let names = terms::table(&scripts.american, &scripts.ds)?;
        let pattern = terms::pattern_of(&names);
        Ok(Self {
            layout: Layout::new(widths),
            names,
            pattern,
        })
    }

    pub fn ds(&self, one: &Text) -> String {
        terms::established(&one.ds, &one.american, &self.names, &self.pattern)
    }

    fn answers(&self, text: &str, one: &Text) -> CResult<(String, Vec<String>)> {
        if text.contains(" * ") {
            let mut parts = text.split(" * ");
            let question = parts.next().unwrap_or_default().trim().to_owned();
            let answers = parts.map(|answer| answer.trim().to_owned()).collect();
            return Ok((question, answers));
        }
        let Some((first, last)) = one.choice else {
            return Err(String::from("text has no choice"));
        };
        let count = last.saturating_sub(first) + 1;
        let regex = regex(r"\n|\{(?:line|page|page line)\}")?;
        let matches: Vec<_> = regex.find_iter(text).collect();
        if matches.len() < count {
            return Err(format!(
                "text has less than {} answer breaks",
                count
            ));
        }
        let breaks = &matches[matches.len() - count..];
        let mut ends: Vec<usize> = breaks.iter().skip(1).map(|found| found.start()).collect();
        ends.push(text.len());
        let first = breaks
            .first()
            .ok_or_else(|| "text has no answer breaks".to_owned())?;
        let cut = if first.as_str().contains("page") {
            first.end()
        } else {
            first.start()
        };
        let question = text.get(..cut).unwrap_or_default().to_owned();
        let answers = breaks
            .iter()
            .zip(ends.iter())
            .filter_map(|(found, &end)| {
                text.get(found.end()..end).map(|answer| answer.trim().to_owned())
            })
            .collect();
        Ok((question, answers))
    }

    fn word_at(raw: &str, at: usize, word: &str) -> Option<usize> {
        let mut rest = raw.get(at..)?;
        let mut consumed = 0usize;
        for expected in word.chars() {
            let found = rest.chars().next()?;
            let same = found == expected
                || (matches!(expected, '“' | '”') && matches!(found, '“' | '”'));
            if !same {
                return None;
            }
            consumed += found.len_utf8();
            rest = rest.get(found.len_utf8()..)?;
        }
        Some(at + consumed)
    }

    fn match_words(raw: &str, words: &[&str], at: usize, index: usize) -> Option<usize> {
        let Some(word) = words.get(index) else {
            return Some(at);
        };
        let next = Self::word_at(raw, at, word)?;
        if index + 1 == words.len() {
            return Some(next);
        }
        for separator in [" / ", " "] {
            if let Some(rest) = raw.get(next..)
                && rest.starts_with(separator)
                && let Some(end) = Self::match_words(raw, words, next + separator.len(), index + 1)
            {
                return Some(end);
            }
        }
        None
    }

    fn changed(raw: &str, old: &str, new: &str) -> CResult<String> {
        let words: Vec<&str> = old.split(' ').collect();
        let mut start = 0usize;
        while start <= raw.len() {
            if let Some(end) = Self::match_words(raw, &words, start, 0) {
                let mut out = String::new();
                out.push_str(raw.get(..start).unwrap_or_default());
                out.push_str(new);
                out.push_str(raw.get(end..).unwrap_or_default());
                return Ok(out);
            }
            let Some(letter) = raw.get(start..).and_then(|rest| rest.chars().next()) else {
                break;
            };
            start += letter.len_utf8();
        }
        Err(format!("{old:?} is not in {raw:?}"))
    }

    pub fn text(&self, one: &Text, decision: &Decision) -> CResult<String> {
        if decision.source == Source::American {
            return Ok(one.american.clone());
        }
        let raw = decision.text.clone();
        let mut raw = if let Some(raw) = raw {
            raw
        } else {
            let base = decision.base.unwrap_or(decision.source);
            let mut raw = if base == Source::American {
                one.american.clone()
            } else {
                self.ds(one)
            };
            let closes = raw.ends_with(CLOSES);
            if closes {
                raw = raw.strip_suffix(CLOSES).unwrap_or(&raw).to_owned();
            }
            if one.choice.is_some() {
                let (question, answers) = self.answers(&raw, one)?;
                let mut all = vec![question];
                all.extend(answers);
                raw = all.join(" * ");
            }
            raw = flowing(&raw)?;
            for (old, new) in &decision.edits {
                raw = Self::changed(
                    &raw,
                    &markup::plain_signs(old),
                    &markup::plain_signs(new),
                )?;
            }
            if closes {
                raw.push_str(CLOSES);
            }
            raw
        };
        if decision.text.is_some() {
            raw = markup::plain_signs(&raw);
            if let Some(rest) = raw.strip_prefix(MIDDLE) {
                return self.in_the_middle(rest, one);
            }
        }
        let mut answers = Vec::new();
        if one.choice.is_some() {
            let (question, found) = self.answers(&raw, one)?;
            raw = question;
            answers = found;
        }
        let wait_regex = regex(r"\{wait ([1-9]\d*)\}")?;
        let waits: Vec<u32> = wait_regex
            .captures_iter(&one.american)
            .filter_map(|found| found.get(1))
            .filter_map(|found| found.as_str().parse::<u32>().ok())
            .collect();
        if one.american.ends_with(CLOSES) && !raw.ends_with(CLOSES) {
            raw.push_str(CLOSES);
        }
        raw = flowing(&raw)?;
        if let Some(lead) = leading_spaces(&one.american)
            && !speaker_match(&raw)
        {
            raw = format!("{lead}{raw}");
        }
        let last_wait = waits.last().copied();
        match self.laid_out(&raw, one, &answers, last_wait) {
            Ok(shown) => Ok(shown),
            Err(error) if error.starts_with(DOES_NOT_FIT) => {
                self.laid_out(&raw.replace(" / ", " "), one, &answers, last_wait)
            }
            Err(error) => Err(error),
        }
    }

    fn in_the_middle(&self, raw: &str, one: &Text) -> CResult<String> {
        let line = if one.american.contains("{line}") {
            "{line}"
        } else {
            "\n"
        };
        let blank = self.layout.dots(" ")?;
        if blank == 0 {
            return Err(String::from("space has no width"));
        }
        let mut lines = Vec::new();
        for part in raw.split(" / ") {
            let wide = self.layout.dots(part)? as i32;
            let count = pyround_i32(f64::from(RIGHT - EDGE - wide) / 2.0 / blank as f64)
                .max(0) as usize;
            lines.push(format!("{}{part}", " ".repeat(count)));
        }
        let prefix = if one.american.starts_with('\n') || one.american.starts_with("{line}") {
            line
        } else {
            ""
        };
        Ok(format!("{prefix}{}", lines.join(line)))
    }

    fn laid_out(
        &self,
        raw: &str,
        one: &Text,
        answers: &[String],
        waits: Option<u32>,
    ) -> CResult<String> {
        let at_edge = one.american.contains("{line}")
            || (!speaker_match(&one.american) && !one.american.contains('\n'));
        let separator = regex(r"(\{(?:page|on)\})")?;
        let mut pages = Vec::new();
        let mut last = 0usize;
        for found in separator.captures_iter(raw) {
            let whole = found.get(0).ok_or_else(|| "page separator error".to_owned())?;
            pages.push(raw[last..whole.start()].to_owned());
            pages.push(whole.as_str().to_owned());
            last = whole.end();
        }
        pages.push(raw[last..].to_owned());
        let mut filled = String::new();
        for mut part in pages {
            if part.contains(" / ") && self.line_count(&part, at_edge)? > 4 {
                part = part.replace(" / ", " ");
            }
            filled.push_str(&part);
        }
        self.layout
            .laid_out(&filled, at_edge, one.choice, answers, waits)
    }

    fn line_count(&self, part: &str, at_edge: bool) -> CResult<usize> {
        let text = self
            .layout
            .laid_out(&part.replace(CLOSES, ""), at_edge, None, &[], None)?;
        let split = regex(r"\n|\{(?:line|page|page line|on|on line)\}")?;
        Ok(split.split(&text).count())
    }
}

fn leading_spaces(text: &str) -> Option<&str> {
    let count = text.chars().take_while(|letter| *letter == ' ').count();
    if (2..=4).contains(&count)
        && text
            .chars()
            .nth(count)
            .is_some_and(|letter| !letter.is_whitespace())
    {
        text.get(..count)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flowing_and_lead_handle_lines_and_pauses() {
        assert_eq!(
            flowing("Hello.{page}\nNext").expect("flowing"),
            "Hello.{page}Next"
        );
        assert_eq!(
            flowing("A.\nB").expect("flowing"),
            "A. / B"
        );
        assert_eq!(
            flowing("A\nB").expect("flowing"),
            "A B"
        );
        assert_eq!(
            flowing("A {page line} B").expect("flowing"),
            "A{page}B"
        );
        assert_eq!(leading_spaces("  text"), Some("  "));
        assert_eq!(leading_spaces(" text"), None);
        assert_eq!(leading_spaces("    text"), Some("    "));
        assert_eq!(leading_spaces("     text"), None);
    }
}

//! `convert/restored/decisions.py`: what was decided for each text
//! (native/ct/localization), and the text that comes of it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::convert::CResult;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    American,
    Ds,
    Changed,
    New,
}

impl Source {
    #[must_use]
    pub fn from_char(letter: char) -> Option<Self> {
        match letter {
            's' => Some(Self::American),
            'd' => Some(Self::Ds),
            'h' => Some(Self::Changed),
            'x' => Some(Self::New),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::American => 's',
            Self::Ds => 'd',
            Self::Changed => 'h',
            Self::New => 'x',
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::American => "SNES English retained",
            Self::Ds => "DS English adopted",
            Self::Changed => "Hybrid restoration",
            Self::New => "Original Japanese retranslated",
        }
    }
}

pub const CLASSES: &[(char, &str)] = &[
    ('S', "Censorship restoration: attraction, anatomy, bodily humour"),
    ('A', "Censorship restoration: alcohol"),
    ('R', "Censorship restoration: religion and the supernatural"),
    ('P', "Censorship restoration: harsh language"),
    ('V', "Censorship restoration: violence and death"),
    ('M', "Missing content restored"),
    ('T', "Translation correction"),
    ('N', "Characterization and nuance"),
    ('F', "Formatting adjustment"),
];

#[must_use]
pub fn class_label(letter: char) -> Option<&'static str> {
    CLASSES
        .iter()
        .find(|(class, _)| *class == letter)
        .map(|(_, label)| *label)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub number: usize,
    pub source: Source,
    pub classes: String,
    pub text: Option<String>,
    pub base: Option<Source>,
    pub edits: Vec<(String, String)>,
    pub reason: String,
}

fn edit_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> =
        LazyLock::new(|| Regex::new(r"\[([^\[\]>]*)>([^\[\]>]*)\]").map_err(|e| e.to_string()));
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

fn parsed(line: &str, seen: &BTreeMap<usize, Decision>) -> CResult<Decision> {
    let (line, reason) = match line.find("  # ") {
        Some(at) => (&line[..at], line[at + 4..].trim()),
        None => (line, ""),
    };
    let line = line.trim_end();
    let (number, rest) = line
        .split_once(' ')
        .ok_or_else(|| format!("not a decision: {line}"))?;
    let number = number
        .parse::<usize>()
        .map_err(|_| format!("not a decision: {line}"))?;
    if let Some(same) = rest.strip_prefix('=') {
        let same = same
            .parse::<usize>()
            .map_err(|_| format!("not a decision: {line}"))?;
        let mut one = seen
            .get(&same)
            .cloned()
            .ok_or_else(|| format!("decision {same} is not there"))?;
        one.number = number;
        return Ok(one);
    }
    let mut chars = rest.chars();
    let source_letter = chars
        .next()
        .ok_or_else(|| format!("not a decision: {line}"))?;
    let source =
        Source::from_char(source_letter).ok_or_else(|| format!("not a decision: {line}"))?;
    let after_source = chars.as_str();
    let (classes, mut text) = if after_source.is_empty() {
        (String::new(), None)
    } else {
        let remainder = after_source
            .strip_prefix(' ')
            .ok_or_else(|| format!("not a decision: {line}"))?;
        let token_end = remainder.find(' ').unwrap_or(remainder.len());
        let token = &remainder[..token_end];
        let is_classes = !token.is_empty()
            && token
                .chars()
                .all(|letter| class_label(letter).is_some());
        if is_classes {
            let text = if token_end < remainder.len() {
                Some(remainder[token_end + 1..].to_owned())
            } else {
                None
            };
            (token.to_owned(), text)
        } else {
            (String::new(), Some(remainder.to_owned()))
        }
    };
    let mut base = None;
    let mut edits = Vec::new();
    if source == Source::Changed {
        let raw = text.take().unwrap_or_default();
        let (base_name, rest) = raw.split_once(' ').unwrap_or((raw.as_str(), ""));
        base = match base_name.chars().next() {
            Some(letter) => Source::from_char(letter)
                .filter(|kind| matches!(kind, Source::American | Source::Ds)),
            None => None,
        };
        let regex = edit_regex()?;
        for found in regex.captures_iter(rest) {
            let old = found
                .get(1)
                .map(|found| found.as_str().to_owned())
                .unwrap_or_default();
            let new = found
                .get(2)
                .map(|found| found.as_str().to_owned())
                .unwrap_or_default();
            edits.push((old, new));
        }
        if base.is_none() || edits.is_empty() || !regex.replace_all(rest, "").trim().is_empty() {
            return Err(format!("not a change: {line}"));
        }
        text = None;
    } else if (source == Source::New) != text.as_deref().is_some_and(|text| !text.is_empty()) {
        return Err(format!(
            "a text where none belongs, or none where one does: {line}"
        ));
    }
    Ok(Decision {
        number,
        source,
        classes,
        text,
        base,
        edits,
        reason: reason.to_owned(),
    })
}

/// The decisions of a file by their numbers. A missing file has no decisions.
pub fn read(name: &str, folder: &Path) -> CResult<BTreeMap<usize, Decision>> {
    let path = folder.join(format!("{name}.txt"));
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut found: BTreeMap<usize, Decision> = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let one = parsed(line, &found)
            .map_err(|error| format!("{}, line {}: {error}", path.display(), index + 1))?;
        if found.contains_key(&one.number) {
            return Err(format!(
                "{}, line {}: {} is there twice",
                path.display(),
                index + 1,
                one.number
            ));
        }
        found.insert(one.number, one);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decisions_parse_every_line_form() {
        let mut seen = BTreeMap::new();
        let american = parsed("20 s", &seen).expect("s");
        assert_eq!(american.source, Source::American);
        assert_eq!(american.text, None);
        seen.insert(20, american.clone());
        let same = parsed("16 =20", &seen).expect("same");
        assert_eq!(same.number, 16);
        assert_eq!(same.source, Source::American);
        let changed = parsed("75 h A d [shum>some] [th>z]  # why", &seen).expect("changed");
        assert_eq!(changed.source, Source::Changed);
        assert_eq!(changed.classes, "A");
        assert_eq!(changed.base, Some(Source::Ds));
        assert_eq!(
            changed.edits,
            vec![
                (String::from("shum"), String::from("some")),
                (String::from("th"), String::from("z"))
            ]
        );
        assert_eq!(changed.reason, "why");
        let new = parsed("79 x N {Robo}: This fluid...", &seen).expect("new");
        assert_eq!(new.source, Source::New);
        assert_eq!(new.text.as_deref(), Some("{Robo}: This fluid..."));
        assert!(parsed("1 h A d", &seen).is_err());
        assert!(parsed("1 x", &seen).is_err());
        assert!(parsed("1 d text", &seen).is_err());
        assert!(parsed("bad", &seen).is_err());
    }
}

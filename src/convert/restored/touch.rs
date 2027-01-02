//! `convert/restored/touch.py`: the words about the pad's buttons in the
//! restored texts, for which `src/data/touch_texts.c` has others.
//!
//! The places there are counted in bytes, so they move when a text is written
//! anew. `wrong_with` says for which texts the table `words_restored` has to
//! have a line, and where its lines do not stand on such words.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::convert::restored::check::Checked;
use crate::convert::restored::{markup, sources};
use crate::convert::CResult;

const LISTS: usize = sources::ARCHIVES.len();

fn row_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> = LazyLock::new(|| {
        Regex::new(r#"(?s)\{ (\d+), (\d+), (\d+), (\d+), "([^"]*)" \}"#)
            .map_err(|error| error.to_string())
    });
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

fn buttons_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> = LazyLock::new(|| {
        Regex::new(r"Button|button|Press|L ?& ?R|LRXYB|Control Pad")
            .map_err(|error| error.to_string())
    });
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchRow {
    pub number: usize,
    pub n: usize,
    pub at: usize,
    pub size: usize,
    pub words: String,
}

/// Rows of `const TouchText words_<name>[] = { ... };` in the source file.
pub fn table(source: &Path, name: &str) -> CResult<Vec<TouchRow>> {
    let text = std::fs::read_to_string(source)
        .map_err(|error| format!("{}: {error}", source.display()))?;
    let marker = format!("words_{name}[] = {{");
    let body = text
        .split_once(&marker)
        .and_then(|(_, rest)| rest.split_once("\n};"))
        .map(|(body, _)| body)
        .ok_or_else(|| format!("{}: no words_{name} table", source.display()))?;
    let regex = row_regex()?;
    let mut out = Vec::new();
    for found in regex.captures_iter(body) {
        let part = |index: usize| -> CResult<usize> {
            let group = found
                .get(index)
                .ok_or_else(|| format!("touch row has no field {index}"))?;
            group
                .as_str()
                .parse::<usize>()
                .map_err(|_| format!("bad touch number {:?}", group.as_str()))
        };
        let words = found
            .get(5)
            .map(|group| group.as_str().to_owned())
            .ok_or_else(|| String::from("touch row has no words"))?;
        out.push(TouchRow {
            number: part(1)?,
            n: part(2)?,
            at: part(3)?,
            size: part(4)?,
            words,
        });
    }
    Ok(out)
}

/// Where the table's lines do not match the restored texts.
pub fn wrong_with(checked: &Checked, source: &Path) -> CResult<Vec<String>> {
    let own: std::collections::BTreeMap<(usize, usize), (usize, usize)> = table(source, "restored")?
        .into_iter()
        .map(|row| ((row.number, row.n), (row.at, row.size)))
        .collect();
    let english: BTreeSet<(usize, usize)> = table(source, "english")?
        .into_iter()
        .filter(|row| row.number < LISTS)
        .map(|row| (row.number, row.n))
        .collect();
    let own_keys: BTreeSet<(usize, usize)> = own.keys().copied().collect();
    let keys: BTreeSet<(usize, usize)> = english.union(&own_keys).copied().collect();
    let buttons = buttons_regex()?;
    let mut wrong = Vec::new();
    for (number, n) in keys {
        let Some(shown) = checked.result(number, n).0 else {
            continue;
        };
        let Some(one) = checked
            .scripts
            .dialogue
            .get(number)
            .and_then(|texts| texts.get(n))
        else {
            continue;
        };
        let changed = shown != one.american;
        if changed != own.contains_key(&(number, n)) {
            wrong.push(format!(
                "{number}.{n}: touch_texts.c has {} for it in words_restored",
                if changed { "nothing" } else { "a line too many" }
            ));
        } else if changed {
            let Some(&(at, size)) = own.get(&(number, n)) else {
                continue;
            };
            let raw = markup::encoded(&shown)?;
            let words = if at <= raw.len() && at.saturating_add(size) <= raw.len() {
                markup::readable(&raw[at..at + size], &[], false)?
            } else {
                String::new()
            };
            let without = if at <= raw.len() && at.saturating_add(size) <= raw.len() {
                let mut rest = raw.get(..at).unwrap_or_default().to_vec();
                rest.extend_from_slice(raw.get(at + size..).unwrap_or_default());
                Some(markup::readable(&rest, &[], false)?)
            } else {
                None
            };
            if at.saturating_add(size) > raw.len()
                || !buttons.is_match(&words)
                || without.is_none_or(|without| buttons.is_match(&without))
            {
                wrong.push(format!(
                    "{number}.{n}: touch_texts.c has another place for {words:?}"
                ));
            }
        }
    }
    Ok(wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_reads_touch_rows() -> CResult<()> {
        let path = std::env::temp_dir().join(format!(
            "chronotrigger-rs-touch-test-{}.c",
            std::process::id()
        ));
        std::fs::write(
            &path,
            "const TouchText words_restored[] = {\n{ 1, 2, 3, 4, \"Press {A}\" },\n};\n",
        )
        .map_err(|error| error.to_string())?;
        let rows = table(&path, "restored")?;
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            rows,
            vec![TouchRow {
                number: 1,
                n: 2,
                at: 3,
                size: 4,
                words: String::from("Press {A}"),
            }]
        );
        Ok(())
    }
}

//! `convert/restored/check.py`: everything about the restored script that can
//! be checked without playing.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::convert::restored::decisions::{self, Decision};
use crate::convert::restored::dialogue::Dialogue;
use crate::convert::restored::layout::{DASH_DOTS, EDGE, INDENT, LINES, Layout, WAVE_DOTS};
use crate::convert::restored::letters::{DASH, WAVE};
use crate::convert::restored::lists::{Lists, TABLES};
use crate::convert::restored::markup;
use crate::convert::restored::sources::{CLOSES, Scripts, Text};
use crate::convert::restored::touch;
use crate::convert::text;
use crate::convert::CResult;

const WINDOW: usize = 241;
const WIDEST_NAME: usize = 55;

struct Patterns {
    inserts: Regex,
    waits: Regex,
    pages: Regex,
    ends: Regex,
    strangers: Regex,
}

fn patterns() -> CResult<&'static Patterns> {
    static FOUND: LazyLock<Result<Patterns, String>> = LazyLock::new(|| {
        let pattern = |text: &str| Regex::new(text).map_err(|error| error.to_string());
        Ok(Patterns {
            inserts: pattern(r"\{(8|16|24|who|tech|enemy|item)\}")?,
            waits: pattern(r"\{wait [1-9]\d*\}")?,
            pages: pattern(r"\{(?:page|page line|on|on line)\}")?,
            ends: pattern(r"\n|\{(?:line|button|button line)\}")?,
            strangers: pattern(
                r"Fiendlord|[Ff]iends?\b|Dimensional Vortex|Lost Sanctum|Dream Devourer|Time's Eclipse|Masa and Mune's|\b(?:Hi|Mid)-(?:Potion|Ether)|Megalixir|Capsule|Touch Screen|stylus|Kaeru|Grandleon|Silbird",
            )?,
        })
    });
    match &*FOUND {
        Ok(found) => Ok(found),
        Err(error) => Err(error.clone()),
    }
}

pub fn widths(scripts: &Scripts) -> CResult<Vec<u8>> {
    let mut found = text::widths(&scripts.american, 256)?;
    while found.len() <= usize::from(WAVE) {
        found.push(0);
    }
    if let Some(slot) = found.get_mut(usize::from(DASH)) {
        *slot = u8::try_from(DASH_DOTS).unwrap_or(0);
    }
    if let Some(slot) = found.get_mut(usize::from(WAVE)) {
        *slot = u8::try_from(WAVE_DOTS).unwrap_or(0);
    }
    Ok(found)
}

/// What is wrong with a text of the dialogue.
pub fn wrong_with(shown: &str, one: &Text, layout: &Layout) -> CResult<Vec<String>> {
    let found = patterns()?;
    let mut wrong = Vec::new();
    let bytes = markup::encoded(shown)?;
    let back = markup::readable(&bytes, &[], false)?
        .replace("{?f4}", "—")
        .replace("{?f5}", "~");
    if back != shown {
        wrong.push(String::from("does not come back from its bytes"));
    }
    let inserts = |text: &str| -> Vec<String> {
        found
            .inserts
            .captures_iter(text)
            .filter_map(|capture| capture.get(1))
            .map(|group| group.as_str().to_owned())
            .collect()
    };
    if inserts(shown) != inserts(&one.american) {
        wrong.push(format!(
            "puts in {:?} and not {:?}",
            inserts(shown),
            inserts(&one.american)
        ));
    }
    if shown.ends_with(CLOSES) != one.american.ends_with(CLOSES) {
        wrong.push(String::from(
            "the window closes by itself in only one of the two",
        ));
    }
    if found.waits.is_match(&one.american) && !found.waits.is_match(shown) {
        wrong.push(String::from("has no pause any more"));
    }
    let unquoted = shown.replace('’', "'");
    for found_name in found.strangers.find_iter(&unquoted) {
        let name = found_name.as_str();
        if !one.american.contains(name) {
            wrong.push(format!("has a name of the DS version: {name}"));
        }
    }
    let mut begins = vec![String::new()];
    begins.extend(
        found
            .pages
            .find_iter(shown)
            .map(|found| found.as_str().to_owned()),
    );
    let pages: Vec<&str> = found.pages.split(shown).collect();
    for (page, begin) in pages.iter().zip(begins.iter()) {
        let mut breaks = vec![begin.clone()];
        breaks.extend(
            found
                .ends
                .find_iter(page)
                .map(|found| found.as_str().to_owned()),
        );
        let lines: Vec<&str> = found.ends.split(page).collect();
        if lines.len() > LINES {
            wrong.push(format!("{} lines on a page", lines.len()));
        }
        for (line, begin) in lines.iter().zip(breaks.iter()) {
            let margin = if begin.is_empty() || begin.contains("line") {
                EDGE
            } else {
                INDENT
            };
            let wide = margin + i32::try_from(layout.dots_with_name(line, WIDEST_NAME)?).unwrap_or(0);
            if wide > WINDOW as i32 && shown != one.american {
                wrong.push(format!(
                    "may be too wide with a long name ({wide}): {line}"
                ));
            }
        }
        if page.trim().is_empty() && pages.len() > 1 {
            wrong.push(String::from("an empty page"));
        }
    }
    if let Some(choice) = one.choice
        && shown != one.american
    {
        let (first, last) = choice;
        let lines: Vec<&str> = found
            .ends
            .split(pages.last().copied().unwrap_or(""))
            .collect();
        if lines.len() != last + 1
            || lines
                .iter()
                .enumerate()
                .any(|(n, line)| n >= first && line.trim().is_empty())
        {
            wrong.push(format!(
                "its answers are not on the lines ({first}, {last})"
            ));
        }
    }
    Ok(wrong)
}

pub struct Checked {
    pub scripts: Scripts,
    pub widths: Vec<u8>,
    pub dialogue: Dialogue,
    pub lists: Lists,
    pub decided: Vec<BTreeMap<usize, Decision>>,
}

impl Checked {
    pub fn new(scripts: Scripts, folder: &Path) -> CResult<Self> {
        let widths = widths(&scripts)?;
        let dialogue = Dialogue::new(&scripts, &widths)?;
        let lists = Lists::new(&scripts, &dialogue.layout, folder)?;
        let mut decided = Vec::with_capacity(26);
        for number in 0..26 {
            decided.push(decisions::read(&format!("{number:02}"), folder)?);
        }
        Ok(Self {
            scripts,
            widths,
            dialogue,
            lists,
            decided,
        })
    }

    pub fn result(&self, number: usize, n: usize) -> (Option<String>, Vec<String>) {
        let Some(one) = self
            .scripts
            .dialogue
            .get(number)
            .and_then(|texts| texts.get(n))
        else {
            return (None, vec![String::from("no such text")]);
        };
        let Some(decision) = self
            .decided
            .get(number)
            .and_then(|list| list.get(&n))
        else {
            return (None, vec![String::from("nothing is decided")]);
        };
        match self.dialogue.text(one, decision) {
            Ok(shown) => match wrong_with(&shown, one, &self.dialogue.layout) {
                Ok(wrong) => (Some(shown), wrong),
                Err(error) => (None, vec![error]),
            },
            Err(error) => (None, vec![error]),
        }
    }
}

/// An earlier text that is the same in all three.
#[must_use]
pub fn same_as_before(texts: &[Text], n: usize) -> Option<usize> {
    let one = texts.get(n)?;
    (0..n).find(|&k| {
        texts.get(k).is_some_and(|other| {
            other.japanese == one.japanese
                && other.american == one.american
                && other.ds == one.ds
                && other.choice == one.choice
        })
    })
}

pub fn run(checked: &Checked, numbers: &[usize], touch_source: &Path) -> CResult<bool> {
    let mut bad = 0usize;
    for (number, texts) in checked.scripts.dialogue.iter().enumerate() {
        if !numbers.is_empty() && !numbers.contains(&number) {
            continue;
        }
        for n in 0..texts.len() {
            for wrong in checked.result(number, n).1 {
                bad += 1;
                println!("{number}.{n}: {wrong}");
            }
        }
        if let Some(decided) = checked.decided.get(number) {
            for &n in decided.keys() {
                if n >= texts.len() {
                    bad += 1;
                    println!("{number}.{n}: no such text");
                }
            }
        }
    }
    if numbers.is_empty() {
        for table in TABLES {
            for n in 0..table.count {
                for wrong in checked.lists.wrong_with(table, n) {
                    bad += 1;
                    println!("{}.{n}: {wrong}", table.name);
                }
            }
            if let Some(decided) = checked.lists.decided.get(table.name) {
                for &n in decided.keys() {
                    if n >= table.count {
                        bad += 1;
                        println!("{}.{n}: no such text", table.name);
                    }
                }
            }
        }
        for wrong in touch::wrong_with(checked, touch_source)? {
            bad += 1;
            println!("{wrong}");
        }
    }
    println!("{bad} wrong");
    Ok(bad != 0)
}

pub fn show(checked: &Checked, number: usize, first: usize, last: Option<usize>) -> CResult<()> {
    let texts = checked
        .scripts
        .dialogue
        .get(number)
        .ok_or_else(|| format!("no dialogue list {number}"))?;
    let last = last.filter(|value| *value != 0).unwrap_or(first);
    for n in first..=last.min(texts.len().saturating_sub(1)) {
        let (shown, wrong) = checked.result(number, n);
        let source = checked
            .decided
            .get(number)
            .and_then(|list| list.get(&n))
            .map(|decision| decision.source.as_char())
            .unwrap_or('?');
        let suffix = if wrong.is_empty() {
            String::new()
        } else {
            format!(" WRONG: {}", wrong.join("; "))
        };
        println!("@{n} {source}{suffix}");
        if let Some(shown) = shown {
            println!("{shown}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_with_checks_bytes_inserts_and_lines() {
        let layout = Layout::new(&[8u8; 256]);
        let one = Text {
            american: "A{8}".to_owned(),
            ..Text::default()
        };
        assert!(wrong_with("A{8}", &one, &layout).expect("wrong").is_empty());
        let no_insert = wrong_with("A", &one, &layout).expect("wrong");
        assert!(no_insert.iter().any(|one| one.contains("puts in")));
        let too_many = wrong_with("A{8}\nB\nC\nD\nE", &one, &layout).expect("wrong");
        assert!(too_many.iter().any(|one| one.contains("lines on a page")));
        let texts = vec![
            Text {
                american: String::from("Hi"),
                ..Text::default()
            },
            Text {
                american: String::from("Hi"),
                ..Text::default()
            },
        ];
        assert_eq!(same_as_before(&texts, 1), Some(0));
    }
}

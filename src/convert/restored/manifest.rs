//! `convert/restored/manifest.py`: what became of every text, for whoever goes
//! on with the script.
//!
//! One line for each text: where it is in the three versions and in the game,
//! who says it, what it was made from, what was wrong with the American one,
//! why, and how far it has been looked at. None of the texts themselves is in
//! it, as they are not ours to give away.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::convert::restored::check::Checked;
use crate::convert::restored::decisions::{self, Decision, Source};
use crate::convert::restored::layout::speaker_at;
use crate::convert::restored::lists::{TableKind, TABLES};
use crate::convert::restored::sources::ARCHIVES;
use crate::convert::restored::terms;
use crate::convert::CResult;

pub const PATH: &str = "manifest.json";
pub const OPEN: &str = "open.txt";

fn left_open(folder: &Path) -> CResult<BTreeSet<String>> {
    let path = folder.join(OPEN);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut found = BTreeSet::new();
    for line in text.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(number) = parts.next() else {
            continue;
        };
        for n in parts {
            found.insert(format!("{number}.{n}"));
        }
    }
    Ok(found)
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub section: String,
    pub places: Option<Vec<String>>,
    pub speaker: Option<Option<String>>,
    pub japanese: Option<usize>,
    pub american: Option<usize>,
    pub ds: Option<String>,
    pub kind: Option<&'static str>,
    pub source: Source,
    pub from: Option<Source>,
    pub classes: Vec<String>,
    pub reason: Option<String>,
    pub changed: bool,
    pub open: bool,
    pub checked: Vec<String>,
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            letter if (letter as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", letter as u32));
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

impl Entry {
    pub fn to_json(&self) -> String {
        let mut fields = vec![
            format!("\"id\": {}", json_string(&self.id)),
            format!("\"section\": {}", json_string(&self.section)),
        ];
        if let Some(places) = &self.places {
            let list: Vec<String> = places.iter().map(|place| json_string(place)).collect();
            fields.push(format!("\"places\": [{}]", list.join(", ")));
        }
        if let Some(speaker) = &self.speaker {
            match speaker {
                Some(speaker) => fields.push(format!("\"speaker\": {}", json_string(speaker))),
                None => fields.push(String::from("\"speaker\": null")),
            }
        }
        if let Some(japanese) = self.japanese {
            fields.push(format!("\"japanese\": {japanese}"));
        }
        if let Some(american) = self.american {
            fields.push(format!("\"american\": {american}"));
        }
        if let Some(ds) = &self.ds {
            fields.push(format!("\"ds\": {}", json_string(ds)));
        }
        if let Some(kind) = self.kind {
            fields.push(format!("\"kind\": {}", json_string(kind)));
        }
        fields.push(format!("\"source\": {}", json_string(self.source.label())));
        if let Some(from) = self.from {
            fields.push(format!("\"from\": {}", json_string(from.label())));
        }
        if !self.classes.is_empty() {
            let list: Vec<String> = self
                .classes
                .iter()
                .map(|class| json_string(class))
                .collect();
            fields.push(format!("\"classes\": [{}]", list.join(", ")));
        }
        if let Some(reason) = &self.reason {
            fields.push(format!("\"reason\": {}", json_string(reason)));
        }
        fields.push(format!("\"changed\": {}", self.changed));
        fields.push(format!(
            "\"reviewed\": {}",
            json_string(if self.open {
                "open"
            } else {
                "read in all three versions"
            })
        ));
        fields.push(format!(
            "\"checked\": {}",
            json_string(&if self.checked.is_empty() {
                String::from("yes")
            } else {
                self.checked.join("; ")
            })
        ));
        format!("{{{}}}", fields.join(", "))
    }
}

fn speaker_label(shown: Option<&str>, american: &str) -> Option<String> {
    let text = shown.filter(|text| !text.is_empty()).unwrap_or(american);
    let found = speaker_at(text.trim_start())?;
    let label: String = found
        .chars()
        .filter(|letter| !matches!(letter, '{' | '}' | ':'))
        .collect();
    Some(label)
}

#[allow(clippy::too_many_arguments)]
fn entry(
    name: &str,
    n: usize,
    decision: Option<&Decision>,
    wrong: Vec<String>,
    changed: bool,
    is_open: bool,
    more: More,
) -> Entry {
    let source = decision.map_or(Source::American, |decision| decision.source);
    let from = if source == Source::Changed {
        decision.and_then(|decision| decision.base)
    } else {
        None
    };
    let classes = decision.map_or_else(Vec::new, |decision| {
        decision
            .classes
            .chars()
            .filter_map(|letter| decisions::class_label(letter).map(str::to_owned))
            .collect()
    });
    let reason = decision
        .map(|decision| decision.reason.clone())
        .filter(|reason| !reason.is_empty());
    Entry {
        id: format!("{name}.{n}"),
        section: more.section,
        places: more.places,
        speaker: more.speaker,
        japanese: more.japanese,
        american: more.american,
        ds: more.ds,
        kind: more.kind,
        source,
        from,
        classes,
        reason,
        changed,
        open: is_open,
        checked: wrong,
    }
}

struct More {
    section: String,
    places: Option<Vec<String>>,
    speaker: Option<Option<String>>,
    japanese: Option<usize>,
    american: Option<usize>,
    ds: Option<String>,
    kind: Option<&'static str>,
}

pub fn entries(checked: &Checked, folder: &Path) -> CResult<Vec<Entry>> {
    let is_open = left_open(folder)?;
    let mut found = Vec::new();
    for (number, texts) in checked.scripts.dialogue.iter().enumerate() {
        let name = format!("{number:02}");
        for (n, one) in texts.iter().enumerate() {
            let (shown, wrong) = checked.result(number, n);
            let decision = checked
                .decided
                .get(number)
                .and_then(|decided| decided.get(&n));
            let changed = shown.as_deref() != Some(one.american.as_str());
            let ds = format!("{}.msg {}", ARCHIVES[number], 4 * n + 1);
            found.push(entry(
                &name,
                n,
                decision,
                wrong,
                changed,
                is_open.contains(&format!("{name}.{n}")),
                More {
                    section: format!("dialogue_texts_{name}"),
                    places: Some(one.places.iter().map(|place| format!("{place:03X}")).collect()),
                    speaker: Some(speaker_label(shown.as_deref(), &one.american)),
                    japanese: Some(n),
                    american: Some(n),
                    ds: Some(ds),
                    kind: None,
                },
            ));
        }
    }
    for table in TABLES {
        let own: Option<HashMap<usize, usize>> = if table.name == "item_names" {
            let mut map = HashMap::new();
            for (theirs, ours, count) in terms::ITEM_RUNS {
                for k in 0..count {
                    map.insert(ours + k, theirs + k);
                }
            }
            Some(map)
        } else {
            None
        };
        let originals = checked
            .lists
            .originals
            .get(table.name)
            .ok_or_else(|| format!("lists have no table {}", table.name))?;
        for (n, one) in originals.iter().enumerate() {
            let archive = if own.is_some() {
                Some("item")
            } else {
                table.archive
            };
            let at = if let Some(own) = &own {
                own.get(&n).copied()
            } else {
                Some(n)
            };
            let wrong = checked.lists.wrong_with(table, n);
            let shown = checked.lists.text(table, n)?;
            let decision = checked
                .lists
                .decided
                .get(table.name)
                .and_then(|decided| decided.get(&n));
            let ds = if let Some(archive) = archive
                && !one.ds.is_empty()
            {
                let at = at.ok_or_else(|| format!("{} {n} has no DS place", table.name))?;
                Some(format!("{archive}.msg {}", 4 * at + 1))
            } else {
                None
            };
            found.push(entry(
                table.name,
                n,
                decision,
                wrong,
                shown != one.american,
                false,
                More {
                    section: table.sections.first().copied().unwrap_or_default().to_owned(),
                    places: None,
                    speaker: None,
                    japanese: Some(n),
                    american: Some(n),
                    ds,
                    kind: Some(match table.kind {
                        TableKind::Names => "name",
                        TableKind::Texts | TableKind::Places => "text",
                    }),
                },
            ));
        }
    }
    Ok(found)
}

pub fn counts(found: &[Entry]) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    out.push((String::from("Texts examined"), found.len()));
    out.push((
        String::from("  of them dialogue"),
        found
            .iter()
            .filter(|entry| entry.section.starts_with("dialogue"))
            .count(),
    ));
    for source in [
        Source::American,
        Source::Ds,
        Source::Changed,
        Source::New,
    ] {
        out.push((
            source.label().to_owned(),
            found
                .iter()
                .filter(|entry| entry.source == source)
                .count(),
        ));
    }
    out.push((
        String::from("Not as in the American version"),
        found.iter().filter(|entry| entry.changed).count(),
    ));
    for (_, label) in decisions::CLASSES {
        out.push((
            (*label).to_owned(),
            found
                .iter()
                .filter(|entry| entry.classes.iter().any(|class| class == label))
                .count(),
        ));
    }
    out.push((
        String::from("Any censorship restored"),
        found
            .iter()
            .filter(|entry| {
                entry
                    .classes
                    .iter()
                    .any(|class| class.starts_with("Censorship"))
            })
            .count(),
    ));
    out.push((
        String::from("More than one good reading"),
        found.iter().filter(|entry| entry.open).count(),
    ));
    out.push((
        String::from("With something wrong"),
        found
            .iter()
            .filter(|entry| !entry.checked.is_empty())
            .count(),
    ));
    out
}

pub fn write(checked: &Checked, folder: &Path) -> CResult<Vec<Entry>> {
    let found = entries(checked, folder)?;
    let path = folder.join(PATH);
    let mut out = String::from("[\n");
    let lines: Vec<String> = found.iter().map(Entry::to_json).collect();
    out.push_str(&lines.join(",\n"));
    out.push_str("\n]\n");
    std::fs::write(&path, out).map_err(|error| format!("{}: {error}", path.display()))?;
    for (name, count) in counts(&found) {
        println!("{name:<62} {count:>5}");
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_and_left_open_reads_notes() -> CResult<()> {
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        let folder = std::env::temp_dir().join(format!(
            "chronotrigger-rs-manifest-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        std::fs::write(
            folder.join(OPEN),
            "# note\n01 2 3\n\n02 4\n",
        )
        .map_err(|error| error.to_string())?;
        let open = left_open(&folder)?;
        let _ = std::fs::remove_dir_all(&folder);
        assert!(open.contains("01.2"));
        assert!(open.contains("01.3"));
        assert!(open.contains("02.4"));
        assert!(speaker_label(Some("{Crono}: Hi"), "x").as_deref() == Some("Crono"));
        Ok(())
    }
}

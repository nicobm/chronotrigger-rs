//! `convert/restored/lists.py`: the texts beside the dialogue: names, what
//! things do, what is said in battle, chapters and places.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::convert::restored::decisions::{self, Decision, Source};
use crate::convert::restored::layout::Layout;
use crate::convert::restored::letters::{
    american_letters, japanese_letters, restored_numbers,
};
use crate::convert::restored::markup;
use crate::convert::restored::sources::{self, Scripts};
use crate::convert::restored::terms;
use crate::convert::world_map;
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const NAME_END: u8 = 0xEF;
pub const NAME_BLANK: u8 = 0xFF;
pub const PICTURE: u8 = 0x2F;
pub const ROW: usize = 11;
pub const PICTURED: usize = 10;
pub const CHAPTERS_WIDE: i32 = 125;
pub const BLANK: char = ' ';
pub const STORY_LETTERS: usize = 24;
pub const NO_STORY_LETTER: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableKind {
    Names,
    Texts,
    Places,
}

pub struct Table {
    pub name: &'static str,
    pub sections: &'static [&'static str],
    pub kind: TableKind,
    pub widest: usize,
    pub count: usize,
    pub archive: Option<&'static str>,
}

pub const TABLES: &[Table] = &[
    Table {
        name: "item_names",
        sections: &["item_names"],
        kind: TableKind::Names,
        widest: PICTURED,
        count: 242,
        archive: None,
    },
    Table {
        name: "technique_names",
        sections: &["technique_names"],
        kind: TableKind::Names,
        widest: ROW,
        count: 117,
        archive: Some("tech"),
    },
    Table {
        name: "enemy_names",
        sections: &["enemy_names"],
        kind: TableKind::Names,
        widest: ROW,
        count: 251,
        archive: Some("monster"),
    },
    Table {
        name: "item_helps",
        sections: &["menu_item_help"],
        kind: TableKind::Texts,
        widest: 212,
        count: 242,
        archive: None,
    },
    Table {
        name: "technique_helps",
        sections: &["technique_helps", "menu_technique_help"],
        kind: TableKind::Texts,
        widest: 218,
        count: 121,
        archive: Some("tec_mes"),
    },
    Table {
        name: "enemy_speeches",
        sections: &["enemy_speeches"],
        kind: TableKind::Texts,
        widest: 233,
        count: 227,
        archive: Some("mon_tec"),
    },
    Table {
        name: "battle_messages",
        sections: &["battle_messages"],
        kind: TableKind::Texts,
        widest: 233,
        count: 14,
        archive: None,
    },
    Table {
        name: "setting_helps",
        sections: &["menu_setting_help"],
        kind: TableKind::Texts,
        widest: 212,
        count: 50,
        archive: None,
    },
    Table {
        name: "notices",
        sections: &["menu_notices"],
        kind: TableKind::Texts,
        widest: 212,
        count: 7,
        archive: None,
    },
    Table {
        name: "era_names",
        sections: &["menu_era_names"],
        kind: TableKind::Texts,
        widest: 120,
        count: 8,
        archive: None,
    },
    Table {
        name: "chest_texts",
        sections: &["chest_texts"],
        kind: TableKind::Texts,
        widest: 233,
        count: 3,
        archive: None,
    },
    Table {
        name: "chapter_names",
        sections: &["menu_chapter_names"],
        kind: TableKind::Texts,
        widest: 120,
        count: 26,
        archive: Some("ev_title"),
    },
    Table {
        name: "place_names",
        sections: &["world_place_names"],
        kind: TableKind::Places,
        widest: 96,
        count: 112,
        archive: Some("w_map"),
    },
];

fn list_places(name: &str) -> Option<(u32, u32, usize)> {
    Some(match name {
        "item_helps" => (0xCC2EB1, 0xCC2E3F, 242),
        "technique_helps" => (0xCC3A09, 0xCC3800, 121),
        "enemy_speeches" => (0xCCCBC9, 0xCCD000, 227),
        "battle_messages" => (0xCEEF11, 0xCEEF11, 14),
        "setting_helps" => (0xFFD3FE, 0xFFD0CD, 50),
        "notices" => (0xFFCF3B, 0xFFCD95, 4),
        "era_names" => (0xFFD396, 0xFFD090, 8),
        "chest_texts" => (0xDEFF00, 0xF6AC10, 3),
        "chapter_names" => (0xFFD03E, 0xFFCE34, 26),
        _ => return None,
    })
}

fn rows(name: &str) -> Option<(u32, usize, u32, usize)> {
    Some(match name {
        "item_names" => (0xCC0B5E, 11, 0xCC0B5E, 9),
        "technique_names" => (0xCC15C4, 11, 0xCC13E0, 8),
        "enemy_names" => (0xCC6500, 11, 0xCC6700, 8),
        _ => return None,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct One {
    pub japanese: String,
    pub american: String,
    pub ds: String,
    pub pictured: bool,
}

fn name(row: &[u8], letters: &HashMap<u16, char>) -> String {
    let mut out = String::new();
    for &letter in row {
        if letter == NAME_END || letter == NAME_BLANK {
            out.push(' ');
        } else if let Some(&shown) = letters.get(&u16::from(letter)) {
            out.push(shown);
        }
    }
    out.trim().to_owned()
}

fn names(rom: &crate::convert::cartridge::Cartridge, place: u32, long: usize, count: usize) -> CResult<Vec<String>> {
    let mut out = Vec::with_capacity(count);
    let letters = if rom.jp() {
        japanese_letters()
    } else {
        american_letters()
    };
    for n in 0..count {
        let at = place
            .checked_add(
                u32::try_from(n.checked_mul(long).ok_or("name offset overflow")?)
                    .map_err(|_| "name offset overflow")?,
            )
            .ok_or("name offset overflow")?;
        out.push(name(rom.bytes(at, long)?, letters));
    }
    Ok(out)
}

/// A table's texts in the three versions.
pub fn originals(scripts: &Scripts, table: &Table) -> CResult<Vec<One>> {
    let us = &scripts.american;
    let jp = &scripts.japanese;
    let (american, japanese) = match table.kind {
        TableKind::Names => {
            let (ours, long, theirs, short) =
                rows(table.name).ok_or_else(|| format!("no name rows for {}", table.name))?;
            (
                names(us, ours, long, table.count)?,
                names(jp, theirs, short, table.count)?,
            )
        }
        TableKind::Places => {
            let mut both = Vec::new();
            for (rom, words, jp) in [
                (us, &scripts.american_words, false),
                (jp, &scripts.japanese_words, true),
            ] {
                let places = rom.u16(world_map::NAMES, table.count)?;
                let mut found = Vec::with_capacity(places.len());
                for at in places {
                    let bytes = world_map::place_name(rom, 0xC60000 | u32::from(at))?;
                    let shown = markup::readable(&bytes, words, jp)?;
                    found.push(shown.replace("{on line}", ""));
                }
                both.push(found);
            }
            let mut iter = both.into_iter();
            let american = iter.next().unwrap_or_default();
            let japanese = iter.next().unwrap_or_default();
            (american, japanese)
        }
        TableKind::Texts => {
            let (american_place, japanese_place, japanese_count) =
                list_places(table.name).ok_or_else(|| format!("no list places for {}", table.name))?;
            let (ours, mut theirs) = sources::lists(
                us,
                jp,
                &scripts.american_words,
                &scripts.japanese_words,
                american_place,
                japanese_place,
                table.count,
                Some(japanese_count),
            )?;
            if theirs.len() < table.count {
                theirs.resize(table.count, String::new());
            }
            (ours, theirs)
        }
    };
    let mut ds = Vec::new();
    if table.name == "item_names" {
        let own = scripts.ds.messages("item")?;
        ds.resize(table.count, String::new());
        for (theirs, ours, count) in terms::ITEM_RUNS {
            for n in 0..count {
                let theirs = theirs + n;
                let ours = ours + n;
                if theirs < own.len()
                    && ours < table.count
                    && let (Some(slot), Some(text)) = (ds.get_mut(ours), own.get(theirs))
                {
                    *slot = text.clone();
                }
            }
        }
    } else if let Some(archive) = table.archive {
        ds = scripts.ds.messages(archive)?;
    }
    let pictured = table.name == "technique_names";
    let mut out = Vec::with_capacity(table.count);
    for n in 0..table.count {
        let is_pictured = if pictured {
            let (place, width, _, _) =
                rows(table.name).ok_or_else(|| format!("no rows for {}", table.name))?;
            let at = place
                .checked_add(
                    u32::try_from(n.checked_mul(ROW).ok_or("name offset overflow")?)
                        .map_err(|_| "name offset overflow")?,
                )
                .ok_or("name offset overflow")?;
            let row = us.bytes(at, width)?;
            row.first().copied() == Some(PICTURE)
        } else {
            false
        };
        out.push(One {
            japanese: japanese.get(n).cloned().unwrap_or_default(),
            american: american.get(n).cloned().unwrap_or_default(),
            ds: ds
                .get(n)
                .map(|one| terms::strip_mark(one))
                .unwrap_or_default(),
            pictured: is_pictured,
        });
    }
    Ok(out)
}

pub struct Lists {
    pub originals: HashMap<&'static str, Vec<One>>,
    pub decided: HashMap<&'static str, BTreeMap<usize, Decision>>,
    pub layout: Layout,
}

impl Lists {
    pub fn new(scripts: &Scripts, layout: &Layout, folder: &Path) -> CResult<Self> {
        let mut found_originals = HashMap::new();
        let mut decided = HashMap::new();
        for table in TABLES {
            found_originals.insert(table.name, originals(scripts, table)?);
            decided.insert(table.name, decisions::read(table.name, folder)?);
        }
        Ok(Self {
            originals: found_originals,
            decided,
            layout: Layout::new(layout.widths()),
        })
    }

    pub fn text(&self, table: &Table, n: usize) -> CResult<String> {
        let one = self
            .originals
            .get(table.name)
            .and_then(|rows| rows.get(n))
            .ok_or_else(|| format!("{} has no text {n}", table.name))?;
        let Some(decision) = self
            .decided
            .get(table.name)
            .and_then(|found| found.get(&n))
        else {
            return Ok(one.american.clone());
        };
        if decision.source == Source::American {
            return Ok(one.american.clone());
        }
        let mut raw = if decision.source == Source::New {
            decision
                .text
                .clone()
                .ok_or_else(|| format!("{} {n}: no new text", table.name))?
        } else {
            let base = decision.base.unwrap_or(decision.source);
            let mut raw = if base == Source::American {
                one.american.clone()
            } else {
                one.ds.clone()
            };
            for (old, new) in &decision.edits {
                if !raw.contains(old) {
                    return Err(format!("{old:?} is not in {raw:?}"));
                }
                raw = raw.replacen(old, new, 1);
            }
            raw
        };
        raw = markup::plain_signs(&raw);
        if table.name == "chapter_names" {
            let blank = self.layout.dots(" ")?;
            if blank == 0 {
                return Err(String::from("space has no width"));
            }
            let wide = self.layout.dots(&raw)? as i32;
            let count = crate::convert::pymath::pyround_i32(
                f64::from(CHAPTERS_WIDE - wide) / 2.0 / blank as f64,
            )
            .max(0) as usize;
            raw = format!("{}{raw}", " ".repeat(count));
        }
        Ok(raw)
    }

    pub fn wrong_with(&self, table: &Table, n: usize) -> Vec<String> {
        let mut wrong = Vec::new();
        let shown = match self.text(table, n) {
            Ok(shown) => shown,
            Err(error) => {
                wrong.push(error);
                return wrong;
            }
        };
        if let Err(error) = markup::encoded(&shown) {
            wrong.push(error);
            return wrong;
        }
        let Some(one) = self
            .originals
            .get(table.name)
            .and_then(|rows| rows.get(n))
        else {
            return wrong;
        };
        if shown == one.american {
            return wrong;
        }
        if shown.trim().is_empty() {
            wrong.push(String::from("is empty"));
        }
        if table.kind == TableKind::Names {
            let widest = table.widest.saturating_sub(usize::from(one.pictured));
            let count = shown.chars().count();
            if count < widest && run_together(&shown) {
                wrong.push(format!(
                    "there is room for a blank between its words: {shown}"
                ));
            }
            if count > widest {
                wrong.push(format!(
                    "{count} letters, and there is room for {widest}: {shown}"
                ));
            }
        } else {
            match self.layout.dots_with_name(&shown, 45) {
                Ok(dots) if dots > table.widest => wrong.push(format!(
                    "{dots} dots, and there is room for {}: {shown}",
                    table.widest
                )),
                Ok(_) => {}
                Err(error) => wrong.push(error),
            }
        }
        wrong
    }
}

fn run_together(text: &str) -> bool {
    let mut previous: Option<char> = None;
    for letter in text.chars() {
        if let Some(before) = previous
            && (before.is_ascii_lowercase() || before == '.')
            && letter.is_ascii_uppercase()
        {
            return true;
        }
        previous = Some(letter);
    }
    false
}

fn row(name: &str, before: &[u8], pictured: bool) -> CResult<Vec<u8>> {
    let lead = before
        .first()
        .copied()
        .filter(|first| pictured || *first == PICTURE);
    let mut letters = Vec::new();
    if let Some(lead) = lead {
        letters.push(lead);
    }
    let numbers = restored_numbers();
    for letter in name.chars() {
        if letter == ' ' {
            letters.push(NAME_BLANK);
        } else {
            let number = *numbers
                .get(&letter)
                .ok_or_else(|| format!("no restored number for {letter:?}"))?;
            let byte = u8::try_from(number)
                .map_err(|_| format!("letter {letter:?} does not fit in a name"))?;
            letters.push(byte);
        }
    }
    if letters.len() > before.len() {
        return Err(format!(
            "{name}: {} letters but room for {}",
            letters.len(),
            before.len()
        ));
    }
    letters.resize(before.len(), NAME_END);
    Ok(letters)
}

fn stops_early(row: &[u8]) -> bool {
    let mut end = row.len();
    while end > 0 && matches!(row[end - 1], NAME_END | NAME_BLANK) {
        end -= 1;
    }
    row[..end].contains(&NAME_END)
}

/// The sections of these tables that are not the American version's.
pub fn add_to(pack: &mut Pack, lists: &Lists, english: &Pack) -> CResult<()> {
    for table in TABLES {
        let mut changed: BTreeMap<usize, String> = BTreeMap::new();
        if let Some(decided) = lists.decided.get(table.name) {
            for &n in decided.keys() {
                let shown = lists.text(table, n)?;
                let american = lists
                    .originals
                    .get(table.name)
                    .and_then(|rows| rows.get(n))
                    .map(|one| one.american.as_str())
                    .unwrap_or("");
                if shown != american {
                    changed.insert(n, shown);
                }
            }
        }
        if changed.is_empty() {
            continue;
        }
        for section in table.sections {
            if table.kind == TableKind::Names {
                let (size, _) = english.shape(section)?;
                let mut data = english.data(section)?.to_vec();
                if table.name != "enemy_names" {
                    for n in 0..table.count {
                        let start = n * size;
                        let row_bytes = data
                            .get(start + 1..start + size)
                            .ok_or_else(|| format!("{section} row {n} is short"))?;
                        if stops_early(row_bytes) {
                            let shown = lists.text(table, n)?;
                            changed.insert(n, shown);
                        }
                    }
                }
                for (n, shown) in &changed {
                    let start = n * size;
                    let before = data
                        .get(start..start + size)
                        .ok_or_else(|| format!("{section} row {n} is short"))?
                        .to_vec();
                    let encoded = row(shown, &before, table.name == "item_names")?;
                    if let Some(slot) = data.get_mut(start..start + size) {
                        slot.copy_from_slice(&encoded);
                    }
                }
                pack.raw(section, &data, size)?;
            } else {
                let mut blocks = english.blocks_of(section)?;
                for (n, shown) in &changed {
                    let encoded = markup::encoded(shown)?;
                    if let Some(block) = blocks.get_mut(*n) {
                        *block = encoded;
                    }
                }
                pack.blocks(section, &blocks)?;
            }
        }
        if table.name == "chapter_names" {
            story_names(pack, english, "pause_chapters", &changed)?;
        }
    }
    Ok(())
}

fn story_names(
    pack: &mut Pack,
    english: &Pack,
    section: &str,
    changed: &BTreeMap<usize, String>,
) -> CResult<()> {
    let (size, _) = english.shape(section)?;
    let mut data = english.data(section)?.to_vec();
    let numbers = restored_numbers();
    for (n, shown) in changed {
        let mut letters = Vec::with_capacity(STORY_LETTERS);
        for letter in shown.chars() {
            let number = *numbers
                .get(&letter)
                .ok_or_else(|| format!("no restored number for {letter:?}"))?;
            letters.push(number);
        }
        if letters.len() > STORY_LETTERS {
            return Err(format!("{section} chapter {n} is too long"));
        }
        letters.resize(STORY_LETTERS, NO_STORY_LETTER);
        let mut bytes = Vec::with_capacity(STORY_LETTERS * 2);
        for letter in letters {
            bytes.extend_from_slice(&letter.to_le_bytes());
        }
        let start = n * size;
        if bytes.len() != size {
            return Err(format!("{section} has an unexpected element size"));
        }
        if let Some(slot) = data.get_mut(start..start + size) {
            slot.copy_from_slice(&bytes);
        }
    }
    pack.raw(section, &data, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_rows_and_tables_work() {
        let letters = american_letters();
        assert_eq!(name(&[0xA0, 0xA1, 0xA2], letters), "ABC");
        assert_eq!(name(&[0xA0, NAME_BLANK, 0xA1], letters), "A B");
        assert_eq!(TABLES.len(), 13);
        let _ = BLANK;
        let before = [PICTURE, b'A', b'B', NAME_END];
        let encoded = row("AB", &before, true).expect("row");
        assert_eq!(encoded[0], PICTURE);
        assert_eq!(encoded.len(), before.len());
        assert!(stops_early(&[0x41, NAME_END, 0x42, NAME_END]));
        assert!(!stops_early(&[0x41, NAME_BLANK, 0x42, NAME_END]));
        assert!(run_together("LodeSword"));
        assert!(!run_together("Lode Sword"));
    }
}

//! `convert/restored/terms.py`: the DS version's names for what the American
//! version had named before it, and the words for the first.

use std::sync::LazyLock;

use regex::Regex;

use crate::convert::cartridge::Cartridge;
use crate::convert::restored::ds::DsCartridge;
use crate::convert::restored::letters::american_letters;
use crate::convert::CResult;

pub const ITEMS: usize = 242;
pub const TECHNIQUES: usize = 117;
pub const NAME: usize = 11;
pub const ITEM_RUNS: [(usize, usize, usize); 6] = [
    (1, 1, 89),
    (112, 91, 32),
    (162, 124, 24),
    (201, 149, 39),
    (260, 189, 19),
    (303, 208, 24),
];
pub const MARKS: &str = "{ds:";
pub const WORDS_BEFORE: usize = 31;
pub const ORDINARY: &[&str] = &[
    "Mop", "Fist", "Rainbow", "Seed", "Horn", "Fang", "Petal", "Feather", "Pendant",
    "Tools", "Swallow", "Heal", "Barrier", "Shield", "Ribbon", "Relic", "Accessory",
    "Dummy", "Jerky", "Raise", "Cleave", "Frenzy", "Aura", "Allure", "Kiss", "Charm",
    "Inferno", "Dropdown", "Electrocute", "Ice", "Fire", "Water", "Haste", "Cure",
];
pub const WORDS: &[(&str, &str)] = &[
    ("Fiendlord's Keep", "Magus's Castle"),
    ("the Fiendlord's", "Magus's"),
    ("The Fiendlord's", "Magus's"),
    ("Fiendlord's", "Magus's"),
    ("the Fiendlord", "Magus"),
    ("The Fiendlord", "Magus"),
    ("Fiendlord", "Magus"),
    ("Tyranno Lair", "Tyrano Lair"),
    ("Black Tyranno", "Black Tyrano"),
    ("Mountain of Woe", "Mt. Woe"),
    ("Derelict Factory", "Factory"),
    ("Hero's Badge", "Hero Medal"),
    ("hero's badge", "Hero Medal"),
    ("Denadoro Mountains", "Denadoro Mts."),
    ("Earthbound Isle", "Earthbound Island"),
    ("Schala's Amulet", "Amulet"),
    ("KO'd", "fallen"),
    ("Doppel Doll", "Clone"),
    ("Naga Bromide", "Naga-ette Bromide"),
    ("Master of Kitchens", "Chef"),
    ("Strange Construct", "Strange Creature"),
    ("Tera Mutant", "Terra Mutant"),
    ("Diva Flea", "Flea Plus"),
    ("Red Gemstone", "Red Rock"),
    ("fiends", "Mystics"),
    ("Fiends", "Mystics"),
    ("fiend", "Mystic"),
    ("Fiend", "Mystic"),
    ("reptites", "Reptites"),
    ("reptite", "Reptite"),
    ("dreamstone", "Dreamstone"),
    ("Terasaur", "Terrasaur"),
    ("Turbo Ether", "Hyper Ether"),
];

fn fixed_name(name: &str) -> Option<Option<&'static str>> {
    match name {
        "C.Trigger" => Some(Some("Chrono Trigger")),
        "Toma’sPop" | "BikeKey" => Some(None),
        "CharmTop" => Some(Some("Charm Bra")),
        "FleaVest" => Some(Some("Flea Bra")),
        "DoublevBomb" => Some(Some("Double Bomb")),
        "SilverErng" => Some(Some("Silver Earring")),
        "GoldErng" => Some(Some("Gold Earring")),
        "R’bowHelm" => Some(Some("Rainbow Helm")),
        "Lightning2" => Some(Some("Lightning 2")),
        "SunStone" => Some(Some("Sun Stone")),
        _ => None,
    }
}

fn names(rom: &Cartridge, place: u32, count: usize) -> CResult<Vec<String>> {
    let mut out = Vec::with_capacity(count);
    for number in 0..count {
        let at = place
            .checked_add(
                u32::try_from(number.checked_mul(NAME).ok_or("name offset overflow")?)
                    .map_err(|_| "name offset overflow")?,
            )
            .ok_or("name offset overflow")?;
        let row = rom.bytes(at, NAME)?;
        let text: String = row
            .iter()
            .filter_map(|letter| american_letters().get(&u16::from(*letter)).copied())
            .collect();
        out.push(text.trim().to_owned());
    }
    Ok(out)
}

pub fn spaced(name: &str) -> String {
    let mut out = String::new();
    let mut previous = None;
    for letter in name.chars() {
        if previous.is_some_and(|prev: char| prev.is_ascii_lowercase())
            && (letter.is_ascii_uppercase() || letter.is_ascii_digit())
        {
            out.push(' ');
        }
        out.push(letter);
        previous = Some(letter);
    }
    out
}

pub(crate) fn strip_mark(text: &str) -> String {
    if let Some(rest) = text.strip_prefix(MARKS)
        && let Some(end) = rest.find('}')
        && end > 0
        && rest[..end]
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '_')
    {
        return text[end + MARKS.len() + 1..].to_owned();
    }
    text.to_owned()
}

pub fn table(rom: &Cartridge, ds: &DsCartridge) -> CResult<Vec<(String, String)>> {
    let mut found: Vec<(String, String)> = WORDS
        .iter()
        .map(|(theirs, ours)| ((*theirs).to_owned(), (*ours).to_owned()))
        .collect();
    let item_names = names(rom, 0xCC0B5E, ITEMS)?;
    let other_items = ds.messages("item")?;
    let mut insert = |theirs: String, ours: String| {
        let theirs = strip_mark(&theirs);
        let theirs = theirs.trim();
        let ours = match fixed_name(&ours) {
            Some(Some(name)) => Some(name.to_owned()),
            Some(None) => None,
            None => Some(spaced(&ours)),
        };
        let Some(ours) = ours else {
            return;
        };
        if !theirs.is_empty()
            && !ours.is_empty()
            && theirs != ours
            && !ORDINARY.contains(&theirs)
            && !found.iter().any(|(name, _)| name == theirs)
        {
            found.push((theirs.to_owned(), ours));
        }
    };
    for (theirs_start, ours_start, count) in ITEM_RUNS {
        for n in 0..count {
            let theirs = theirs_start + n;
            let ours = ours_start + n;
            if let (Some(theirs), Some(ours)) =
                (other_items.get(theirs), item_names.get(ours))
            {
                insert(theirs.clone(), ours.clone());
            }
        }
    }
    let techniques = ds.messages("tech")?;
    let technique_names = names(rom, 0xCC15C4, TECHNIQUES)?;
    for (theirs, ours) in techniques.iter().zip(technique_names.iter()) {
        insert(theirs.clone(), ours.clone());
    }
    found.sort_by_key(|(name, _)| std::cmp::Reverse(name.chars().count()));
    Ok(found)
}

#[derive(Clone, Debug)]
pub struct Pattern {
    names: Vec<(String, String)>,
}

impl Pattern {
    pub fn new(names: &[(String, String)]) -> Self {
        Self {
            names: names.to_vec(),
        }
    }

    pub fn replace_all(&self, text: &str) -> String {
        let mut out = String::new();
        let mut at = 0usize;
        while at < text.len() {
            let previous = text.get(..at).and_then(|head| head.chars().next_back());
            let mut matched = None;
            for (theirs, ours) in &self.names {
                if text.get(at..).is_some_and(|rest| rest.starts_with(theirs)) {
                    let before_ok = previous.is_none_or(|letter| !letter.is_ascii_alphabetic());
                    let end = at + theirs.len();
                    let next = text.get(end..).and_then(|rest| rest.chars().next());
                    let after_ok = next.is_none_or(|letter| !letter.is_ascii_alphabetic());
                    if before_ok && after_ok {
                        matched = Some((end, ours.as_str()));
                        break;
                    }
                }
            }
            if let Some((end, ours)) = matched {
                out.push_str(ours);
                at = end;
            } else {
                let Some(letter) = text.get(at..).and_then(|rest| rest.chars().next()) else {
                    break;
                };
                out.push(letter);
                at += letter.len_utf8();
            }
        }
        out
    }
}

pub fn pattern_of(names: &[(String, String)]) -> Pattern {
    Pattern::new(names)
}

fn number_regex() -> CResult<&'static Regex> {
    static REGEX: LazyLock<Result<Regex, String>> =
        LazyLock::new(|| Regex::new(r"\{(?:8|16|24|who|tech|enemy)\}").map_err(|e| e.to_string()));
    match &*REGEX {
        Ok(regex) => Ok(regex),
        Err(error) => Err(error.clone()),
    }
}

#[derive(Clone, Debug)]
pub struct LabelMatch {
    pub start: usize,
    pub end: usize,
    pub prefix: String,
    pub label: String,
}

fn label_char(letter: char) -> bool {
    letter.is_ascii_alphabetic()
        || matches!(letter, '.' | '\'' | '’' | '&' | '-' | ' ')
}

fn parse_label_at(text: &str, at: usize) -> Option<(usize, String)> {
    let rest = text.get(at..)?;
    let first = rest.chars().next()?;
    if !first.is_ascii_uppercase() {
        return None;
    }
    let first_len = first.len_utf8();
    // Alternative 1: [A-Z][A-Za-z.' ’&-]{1,24}
    let mut consumed = 0usize;
    let mut label = String::new();
    for letter in text.get(at + first_len..)?.chars() {
        if consumed >= 24 || !label_char(letter) {
            break;
        }
        label.push(letter);
        consumed += 1;
    }
    if consumed >= 1 {
        let end = at + first_len + label.len();
        if text.get(end..).and_then(|rest| rest.chars().next()) == Some(':') {
            return Some((end + 1, format!("{first}{label}")));
        }
    }
    // Alternative 2: [A-Z]+ \d
    let mut upper = String::new();
    for letter in rest.chars() {
        if letter.is_ascii_uppercase() {
            upper.push(letter);
        } else {
            break;
        }
    }
    let after_upper = rest.get(upper.len()..)?;
    let after_space = after_upper.strip_prefix(' ')?;
    let digit = after_space.chars().next()?;
    if digit.is_ascii_digit() {
        let end = at + upper.len() + 1 + digit.len_utf8();
        if text.get(end..).and_then(|rest| rest.chars().next()) == Some(':') {
            return Some((end + 1, format!("{upper} {digit}")));
        }
    }
    None
}

pub fn label_matches(text: &str) -> Vec<LabelMatch> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < text.len() {
        let mut candidate = None;
        if at == 0 {
            candidate = Some((0usize, String::new()));
        }
        if text.get(at..).is_some_and(|rest| rest.starts_with('\n')) {
            candidate = Some((1usize, String::from("\n")));
        }
        if text.get(at..).is_some_and(|rest| rest.starts_with("{page}")) {
            candidate = Some((6usize, String::from("{page}")));
        }
        if text.get(at..).is_some_and(|rest| rest.starts_with("{on}")) {
            candidate = Some((4usize, String::from("{on}")));
        }
        if let Some((prefix_len, prefix)) = candidate {
            let label_at = at + prefix_len;
            if let Some((end, label)) = parse_label_at(text, label_at) {
                let next = text.get(end..).and_then(|rest| rest.chars().next());
                if matches!(next, Some(' ') | Some('\n')) {
                    out.push(LabelMatch {
                        start: at,
                        end,
                        prefix,
                        label,
                    });
                    at = end;
                    continue;
                }
            }
        }
        let Some(letter) = text.get(at..).and_then(|rest| rest.chars().next()) else {
            break;
        };
        at += letter.len_utf8();
    }
    out
}

pub fn established(
    ds_text: &str,
    american: &str,
    _names: &[(String, String)],
    pattern: &Pattern,
) -> String {
    let mut text = ds_text
        .replace("{notice}\n", "")
        .replace("{notice}", "");
    text = pattern.replace_all(&text);
    let regex = match number_regex() {
        Ok(regex) => regex,
        Err(_) => return text,
    };
    let numbers: Vec<String> = regex
        .find_iter(american)
        .map(|found| found.as_str().to_owned())
        .collect();
    let mut numbers = numbers.into_iter();
    let mut replaced = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("{number}") {
        replaced.push_str(rest.get(..at).unwrap_or_default());
        replaced.push_str(
            &numbers
                .next()
                .unwrap_or_else(|| String::from("{number}")),
        );
        rest = rest.get(at + "{number}".len()..).unwrap_or_default();
    }
    replaced.push_str(rest);
    text = replaced;
    let ours = label_matches(american);
    let theirs = label_matches(&text);
    let same = ours.len() == theirs.len();
    let mut result = String::new();
    let mut last = 0usize;
    for (index, found) in theirs.iter().enumerate() {
        result.push_str(&text[last..found.start]);
        let label = if same {
            ours.get(index)
                .map(|one| one.label.clone())
                .unwrap_or_else(|| found.label.clone())
        } else {
            found.label.clone()
        };
        result.push_str(&found.prefix);
        result.push_str(&label.to_ascii_uppercase());
        result.push(':');
        last = found.end;
    }
    result.push_str(&text[last..]);
    result
        .replace("!?", "?!")
        .replace('\'', "’")
        .replace("...", "…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaced_and_pattern_and_labels_work() {
        assert_eq!(spaced("LodeSword"), "Lode Sword");
        assert_eq!(spaced("SunStone2"), "Sun Stone 2");
        let names = vec![
            (String::from("Fiendlord"), String::from("Magus")),
            (String::from("Tyranno Lair"), String::from("Tyrano Lair")),
        ];
        let pattern = pattern_of(&names);
        assert_eq!(
            pattern.replace_all("The Fiendlord waits; Fiends."),
            "The Magus waits; Fiends."
        );
        assert_eq!(
            pattern.replace_all("Fiendlord's Tower"),
            "Magus's Tower"
        );
        let labels = label_matches("Crono: Hi\nRobo: Yo");
        assert_eq!(
            labels.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(),
            vec!["Crono", "Robo"]
        );
        let text = established(
            "Crono: Hello!?",
            "Crono: Hello!?",
            &[],
            &pattern,
        );
        assert!(text.contains("CRONO:"));
        assert!(text.contains("?!"));
        assert!(!text.contains('’'));
        assert!(american_letters().contains_key(&0xA0));
        assert!(!MARKS.is_empty());
        assert!(!WORDS.is_empty());
    }
}

//! `convert/restored/sources.py`: the three scripts side by side.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::convert::bytes::read_u16;
use crate::convert::cartridge::{Cartridge, Version};
use crate::convert::field_scripts;
use crate::convert::restored::ds::DsCartridge;
use crate::convert::restored::markup;
use crate::convert::text;
use crate::convert::CResult;

pub const CLOSES: &str = "{wait 0}";

pub const ARCHIVES: [&str; 26] = [
    "msg04", "cmes2", "mesi0", "mess0", "mesk3", "mesk2", "cmes0", "cmes1", "cmes4",
    "mest0", "mest1", "mest2", "mest3", "mest4", "mest5", "kmes0", "kmes1", "kmes2",
    "msg01", "msg03", "mesk0", "mesk1", "mesk4", "msg02", "cmes3", "cmes5",
];
const SAY: [u8; 3] = [0xBB, 0xC1, 0xC2];
const ASK: [u8; 3] = [0xC0, 0xC3, 0xC4];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub japanese: String,
    pub american: String,
    pub ds: String,
    pub places: Vec<u16>,
    pub choice: Option<(usize, usize)>,
}

#[must_use]
pub fn ended(one: &str) -> String {
    if let Some(at) = one.find(CLOSES) {
        format!("{}{CLOSES}", &one[..at])
    } else {
        one.to_owned()
    }
}

pub struct Scripts {
    pub american: Cartridge,
    pub japanese: Cartridge,
    pub ds: DsCartridge,
    pub american_words: Vec<Vec<u8>>,
    pub japanese_words: Vec<Vec<u8>>,
    pub places: HashMap<(usize, usize), BTreeSet<u16>>,
    pub choices: HashMap<(usize, usize), (usize, usize)>,
    pub dialogue: Vec<Vec<Text>>,
}

impl Scripts {
    pub fn load(usa: &Path, jp: &Path, ds: &Path) -> CResult<Self> {
        let american = Cartridge::load(Version::Us, usa)?;
        let japanese = Cartridge::load(Version::Jp, jp)?;
        let ds = DsCartridge::load(ds)?;
        Self::from_cartridges(american, japanese, ds)
    }

    pub fn from_cartridges(
        american: Cartridge,
        japanese: Cartridge,
        ds: DsCartridge,
    ) -> CResult<Self> {
        let american_words = text::common_words(&american)?;
        let japanese_words = text::common_words(&japanese)?;
        let (places, choices) = uses(&american)?;
        let mut dialogue = Vec::new();
        for (number, &(american_place, japanese_place, count)) in
            field_scripts::TEXT_LISTS.iter().enumerate()
        {
            let (ours, theirs) = lists(
                &american,
                &japanese,
                &american_words,
                &japanese_words,
                american_place,
                japanese_place,
                count,
                None,
            )?;
            let ds_texts = ds.messages(ARCHIVES[number])?;
            let mut texts = Vec::with_capacity(count);
            for n in 0..count {
                texts.push(Text {
                    japanese: theirs
                        .get(n)
                        .cloned()
                        .ok_or_else(|| format!("Japanese text {number}.{n} is missing"))?,
                    american: ours
                        .get(n)
                        .cloned()
                        .ok_or_else(|| format!("American text {number}.{n} is missing"))?,
                    ds: ds_texts
                        .get(n)
                        .cloned()
                        .ok_or_else(|| format!("DS text {number}.{n} is missing"))?,
                    places: places
                        .get(&(number, n))
                        .map_or_else(Vec::new, |found| found.iter().copied().collect()),
                    choice: choices.get(&(number, n)).copied(),
                });
            }
            dialogue.push(texts);
        }
        Ok(Self {
            american,
            japanese,
            ds,
            american_words,
            japanese_words,
            places,
            choices,
            dialogue,
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub fn lists(
    american: &Cartridge,
    japanese: &Cartridge,
    american_words: &[Vec<u8>],
    japanese_words: &[Vec<u8>],
    american_place: u32,
    japanese_place: u32,
    count: usize,
    japanese_count: Option<usize>,
) -> CResult<(Vec<String>, Vec<String>)> {
    let ours = text::texts(american, american_place, Some(count))?
        .into_iter()
        .map(|one| markup::readable(&one, american_words, false).map(|shown| ended(&shown)))
        .collect::<CResult<Vec<_>>>()?;
    let japanese_count = japanese_count.unwrap_or(count);
    let theirs = text::texts(japanese, japanese_place, Some(japanese_count))?
        .into_iter()
        .map(|one| markup::readable(&one, japanese_words, true).map(|shown| ended(&shown)))
        .collect::<CResult<Vec<_>>>()?;
    Ok((ours, theirs))
}

fn uses(
    american: &Cartridge,
) -> CResult<(
    HashMap<(usize, usize), BTreeSet<u16>>,
    HashMap<(usize, usize), (usize, usize)>,
)> {
    let mut places: HashMap<(usize, usize), BTreeSet<u16>> = HashMap::new();
    let mut choices: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    let mut list_numbers: HashMap<u32, usize> = HashMap::new();
    for (number, &(us, _, _)) in field_scripts::TEXT_LISTS.iter().enumerate() {
        list_numbers.insert(us, number);
    }
    let scripts = american.u24(0xFCF9F0, field_scripts::SCRIPTS)?;
    for place in 0..field_scripts::FIRST_WORLD {
        let record = american.bytes(0xF60000 + (place as u32) * 14, 14)?;
        let number = usize::from(read_u16(record, 8)?);
        if (231..=235).contains(&number) || (320..=322).contains(&number) {
            continue;
        }
        let place_addr = *scripts
            .get(number)
            .ok_or_else(|| format!("script {number} is missing"))?;
        let block = american.unpack(place_addr)?;
        let script = block
            .get(1..)
            .ok_or_else(|| format!("script {number} is empty"))?;
        let objects = usize::from(*block.first().ok_or_else(|| "empty script".to_owned())?);
        let commands = field_scripts::commands_of(script, objects)?;
        let mut named = BTreeSet::new();
        for &at in &commands {
            if script.get(at).copied() == Some(field_scripts::SET_TEXT) {
                let bytes = script
                    .get(at + 1..at + 4)
                    .ok_or_else(|| "SET_TEXT operand out of bounds".to_owned())?;
                let operand = u32::from(bytes[0])
                    | (u32::from(bytes[1]) << 8)
                    | (u32::from(bytes[2]) << 16);
                let list = *list_numbers
                    .get(&operand)
                    .ok_or_else(|| format!("a script names a text list not there: {operand:06X}"))?;
                named.insert(list);
            }
        }
        for &at in &commands {
            let command = *script.get(at).ok_or_else(|| "script command out of bounds".to_owned())?;
            if !SAY.contains(&command) && !ASK.contains(&command) {
                continue;
            }
            let text_number = usize::from(
                *script
                    .get(at + 1)
                    .ok_or_else(|| "text command out of bounds".to_owned())?,
            );
            for &one in &named {
                places
                    .entry((one, text_number))
                    .or_default()
                    .insert(place as u16);
                if ASK.contains(&command) {
                    let lines = *script
                        .get(at + 2)
                        .ok_or_else(|| "choice lines out of bounds".to_owned())?;
                    choices.insert(
                        (one, text_number),
                        (usize::from((lines >> 2) & 3), usize::from(lines & 3)),
                    );
                }
            }
        }
    }
    Ok((places, choices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ended_keeps_the_closing_pause_only() {
        assert_eq!(ended("Hi{wait 0} and more"), "Hi{wait 0}");
        assert_eq!(ended("Hi"), "Hi");
        assert_eq!(ARCHIVES.len(), 26);
        assert_eq!(Text::default().american, "");
    }
}

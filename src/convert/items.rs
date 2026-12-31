//! `items.py`: items, gear, techniques and the characters of a new game (src/data/items_tables.h).

use std::collections::HashMap;

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const ITEMS: usize = 242;
pub const FIRST_ARMOUR: usize = 0x5A;
pub const FIRST_HELMET: usize = 0x7B;
pub const FIRST_ACCESSORY: usize = 0x94;
pub const FIRST_USED_ITEM: usize = 0xBC;
pub const NONE: u8 = 0xFF;
pub const GIVES_STATE: u8 = 0x80;
pub const RAISES: u8 = 0x40;
pub const ANSWERS: u8 = 0x40;
pub const ONE_FRIEND: u8 = 0x00;
pub const WHOLE_PARTY: u8 = 0x01;
pub const TECHNIQUES: usize = 117;
pub const FIRST_TRIPLE: usize = 0x66;
pub const CHARACTERS: usize = 7;
pub const OWN: usize = 8;
pub const PAIRS: usize = 15;
pub const LEARNING_TRIPLES: usize = 10;
pub const TRIPLES: usize = 15;

/// Where a field of enum FighterField stands in the cartridge's records, by its place in them.
pub fn fighter_field(place: u32) -> CResult<usize> {
    let number = match place {
        0x1D..=0x26 => usize::try_from(place - 0x1D).map_err(|_| "bad fighter field")?,
        0x29 => 10,
        0x36..=0x42 => 11 + usize::try_from(place - 0x36).map_err(|_| "bad fighter field")?,
        0x12 => 24,
        _ => return Err(format!("no fighter field at {place:04X}")),
    };
    Ok(number)
}

/// Cuts a flat list into rows of `size` values, keeping a short final row as Python's slicing does.
pub fn cut<T: Copy>(numbers: &[T], size: usize) -> Vec<Vec<T>> {
    if size == 0 {
        return Vec::new();
    }
    numbers.chunks(size).map(<[T]>::to_vec).collect()
}

fn rows_to_i64(rows: &[Vec<u8>]) -> Vec<Vec<i64>> {
    rows.iter()
        .map(|row| row.iter().map(|&value| i64::from(value)).collect())
        .collect()
}

fn get_row<'a, T>(rows: &'a [Vec<T>], index: usize, what: &str) -> CResult<&'a [T]> {
    rows.get(index)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("no {what} row {index}"))
}

fn field<T: Copy>(row: &[T], index: usize, what: &str) -> CResult<T> {
    row.get(index)
        .copied()
        .ok_or_else(|| format!("{what} row is too short for field {index}"))
}

fn items(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let general = cut(
        &rom.u8(0xCC06A4, 6 * FIRST_ACCESSORY)?,
        6,
    );
    let accessories = cut(
        &rom.u8(0xCC0A1C, 4 * (FIRST_USED_ITEM - FIRST_ACCESSORY))?,
        4,
    );
    let used = cut(&rom.u8(0xCC0ABC, 3 * (ITEMS - FIRST_USED_ITEM))?, 3);
    let weapon_effects = cut(&rom.u8(0xCC0262, 5 * FIRST_ARMOUR)?, 5);
    let armour_effects = cut(
        &rom.u8(0xCC047E, 3 * (FIRST_ACCESSORY - FIRST_ARMOUR))?,
        3,
    );
    let accessory_effects = cut(&rom.u8(0xCC052C, 4 * accessories.len())?, 4);
    let use_effects = cut(&rom.u8(0xCC05CC, 4 * used.len())?, 4);
    let reaches = rom.u8(rom.ver(0xCC1BB5, 0xCC1872), used.len())?;
    let effects = cut(&rom.u8(rom.ver(0xCC2A05, 0xCC27F2), 3 * 57)?, 3);

    let mut facts: Vec<Vec<i64>> = Vec::new();
    let mut strengths: Vec<Vec<u8>> = Vec::with_capacity(weapon_effects.len() + armour_effects.len());
    strengths.extend(weapon_effects.iter().cloned());
    strengths.extend(armour_effects.iter().cloned());
    for (item, row) in general.iter().enumerate() {
        let flags = field(row, 0, "general item")?;
        let low = field(row, 1, "general item")?;
        let high = field(row, 2, "general item")?;
        let wearers = field(row, 3, "general item")?;
        let extras = field(row, 4, "general item")?;
        let bonus = field(row, 5, "general item")?;
        let strength = field(
            get_row(&strengths, item, "item strength")?,
            0,
            "item strength",
        )?;
        facts.push(vec![
            i64::from(low) | (i64::from(high) << 8),
            i64::from(flags),
            i64::from(wearers),
            i64::from(extras),
            i64::from(strength),
            i64::from(bonus & 0x0F),
            i64::from(bonus & 0xF0),
        ]);
    }
    for (row, effect) in accessories.iter().zip(accessory_effects.iter()) {
        let flags = field(row, 0, "accessory")?;
        let low = field(row, 1, "accessory")?;
        let high = field(row, 2, "accessory")?;
        let wearers = field(row, 3, "accessory")?;
        let raises = field(effect, 1, "accessory effect")? & RAISES;
        let extra = field(effect, 2, "accessory effect")?;
        facts.push(vec![
            i64::from(low) | (i64::from(high) << 8),
            i64::from(flags),
            i64::from(wearers),
            if raises != 0 { i64::from(extra) } else { 0 },
            0,
            0,
            0,
        ]);
    }
    for row in &used {
        let flags = field(row, 0, "used item")?;
        let low = field(row, 1, "used item")?;
        let high = field(row, 2, "used item")?;
        facts.push(vec![
            i64::from(low) | (i64::from(high) << 8),
            i64::from(flags),
            0,
            0,
            0,
            0,
            0,
        ]);
    }
    pack.records_vec("item_facts", "H6B", &facts)?;

    let raises = cut(
        &rom.u8(rom.ver(0xCC29D7, 0xCC2694), 2 * 22)?,
        2,
    );
    pack.records_vec("figure_raises", "2B", &rows_to_i64(&raises))?;
    let weapon_records: Vec<Vec<i64>> = weapon_effects
        .iter()
        .map(|row| {
            Ok(vec![
                i64::from(field(row, 0, "weapon effect")?),
                i64::from(field(row, 2, "weapon effect")?),
                i64::from(field(row, 3, "weapon effect")?),
            ])
        })
        .collect::<CResult<Vec<_>>>()?;
    pack.records_vec("weapon_records", "3B", &weapon_records)?;

    let mut rows: Vec<Vec<i64>> = Vec::new();
    for row in &armour_effects {
        let defence = field(row, 0, "armour effect")?;
        let effect = usize::from(field(row, 1, "armour effect")?);
        let worn = field(row, 2, "armour effect")?;
        let (armour_field, bits) = if worn != 0 {
            let e = get_row(&effects, effect, "armour effect")?;
            let place = u32::from(field(e, 0, "armour effect")?);
            (
                i64::try_from(fighter_field(place)?).map_err(|_| "bad armour field")?,
                i64::from(field(e, 1, "armour effect")?),
            )
        } else {
            (i64::from(NONE), 0)
        };
        rows.push(vec![i64::from(defence), armour_field, bits]);
    }
    pack.records_vec("armour_records", "3B", &rows)?;

    let mut rows: Vec<Vec<i64>> = Vec::new();
    for row in &accessory_effects {
        let uses = field(row, 0, "accessory effect")?;
        let starts = field(row, 1, "accessory effect")?;
        let which = field(row, 2, "accessory effect")?;
        let value = field(row, 3, "accessory effect")?;
        let gives = starts & GIVES_STATE;
        rows.push(vec![
            if gives != 0 { i64::from(which) } else { i64::from(NONE) },
            if gives != 0 { i64::from(value) } else { 0 },
            if starts & RAISES != 0 { i64::from(which) } else { 0 },
            if uses & ANSWERS != 0 { i64::from(value) } else { 0 },
        ]);
    }
    pack.records_vec("accessory_records", "4B", &rows)?;

    let mut rows: Vec<Vec<i64>> = Vec::new();
    for (row, reach) in use_effects.iter().zip(reaches.iter()) {
        let mut kind = field(row, 0, "item use")?;
        let mut first = field(row, 1, "item use")?;
        let mut second = field(row, 2, "item use")?;
        let mut third = field(row, 3, "item use")?;
        let mut reach = *reach;
        if kind == NONE {
            kind = 0;
            first = 0;
            second = 0;
            third = 0;
        }
        if kind == 0 {
            reach = ONE_FRIEND;
        }
        let gives = kind & 0x40;
        let cures = kind & 0x04;
        rows.push(vec![
            i64::from(kind),
            if gives != 0 { 0 } else { i64::from(first) },
            if gives != 0 { 0 } else { i64::from(second) },
            if gives != 0 { 0 } else { i64::from(third & 0x3F) },
            i64::from(cures != 0 && third & 0x80 != 0),
            i64::from(cures != 0 && third & 0x40 != 0),
            if gives != 0 { i64::from(first) } else { i64::from(NONE) },
            if gives != 0 { i64::from(second) } else { 0 },
            i64::from(reach),
        ]);
    }
    pack.records_vec("item_uses", "9B", &rows)?;
    Ok(())
}

fn techniques(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let records = cut(
        &rom.u8(
            rom.ver(0xCC1BEB, 0xCC18A8),
            11 * (TECHNIQUES + CHARACTERS),
        )?,
        11,
    );
    let mut reaches = cut(
        &rom.u8(rom.ver(0xCC1ACB, 0xCC1788), 2 * TECHNIQUES)?,
        2,
    );
    reaches.extend(std::iter::repeat_n(vec![7u8, 0u8], CHARACTERS));
    let who = cut(&rom.u8(rom.ver(0xCC249F, 0xCC215C), 3 * 52)?, 3);
    let costs = rom.u8(rom.ver(0xCC253B, 0xCC21F8), 0x80)?;
    let waits = rom.u8(rom.ver(0xCC2BDC, 0xCC2A4A), TECHNIQUES)?;
    let third_waits = rom.u8(
        rom.ver(0xCC2C51, 0xCC2ABF),
        TECHNIQUES - FIRST_TRIPLE,
    )?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for (number, (record, reach_row)) in records.iter().zip(reaches.iter()).enumerate() {
        let group = field(record, 0, "technique")?;
        let how = field(record, 1, "technique")?;
        let note = field(record, 2, "technique")?;
        let elements = field(record, 3, "technique")?;
        let characters = get_row(&who, usize::from(group & 0x7F), "technique who")?;
        let steps = record
            .get(5..8)
            .ok_or_else(|| "technique row is short".to_owned())?;
        let effects = record
            .get(8..11)
            .ok_or_else(|| "technique row is short".to_owned())?;
        let both = if number < TECHNIQUES {
            field(&waits, number, "technique wait")?
        } else {
            0
        };
        let third = if (FIRST_TRIPLE..TECHNIQUES).contains(&number) {
            field(
                &third_waits,
                number - FIRST_TRIPLE,
                "third technique wait",
            )?
        } else {
            0
        };
        let reach = field(reach_row, 0, "technique reach")?;
        let area = field(reach_row, 1, "technique reach")?;
        let mut row: Vec<i64> = characters.iter().map(|&v| i64::from(v)).collect();
        for (step, one) in steps.iter().zip(characters.iter()) {
            if *one != NONE {
                let cost = field(&costs, usize::from(step & 0x7F), "technique cost")?;
                row.push(i64::from(cost));
            } else {
                row.push(0);
            }
        }
        row.push(i64::from(both >> 4));
        row.push(i64::from(both & 0x0F));
        row.push(i64::from(third));
        for step in steps {
            row.push(if step & 0x80 != 0 {
                i64::from(NONE)
            } else {
                i64::from(*step)
            });
        }
        row.extend(effects.iter().map(|&v| i64::from(v)));
        row.push(i64::from(reach));
        row.push(i64::from(area & 0x3F));
        row.push(i64::from(group >> 7));
        row.push(i64::from(how & 0x07));
        row.push(i64::from((how >> 6) & 1));
        row.push(i64::from((how >> 5) & 1));
        row.push(i64::from(how >> 7));
        row.push(i64::from(note >> 7));
        row.push(i64::from(elements));
        rows.push(row);
    }
    pack.records_vec("technique_records", "24B", &rows)?;

    let members = rom.u8(
        rom.ver(0xCC2963, 0xCC2620),
        CHARACTERS + PAIRS + TRIPLES,
    )?;
    let mut learning: Vec<(u8, u8, u8, Vec<u8>)> = Vec::new();
    let mut at = rom.ver(0xCC2778, 0xCC2435);
    for _ in 0..(PAIRS + LEARNING_TRIPLES) {
        let head = rom.u8(at, 3)?;
        let bits = field(&head, 0, "learning")?;
        let first = field(&head, 1, "learning")?;
        let count = field(&head, 2, "learning")?;
        let need_at = rom.u16(at + 3, 1)?[0];
        let count_usize = usize::from(count);
        let needs = rom.u8(0xCC0000 + u32::from(need_at), 3 * count_usize)?;
        learning.push((bits, first, count, needs));
        at += 5;
    }
    let stone_data = rom.u8(
        rom.ver(0xCC2935, 0xCC25F2) + 3 * LEARNING_TRIPLES as u32,
        3 * (TRIPLES - LEARNING_TRIPLES),
    )?;
    let stones = cut(&stone_data, 3);
    let last = i64::from(
        learning
            .last()
            .ok_or_else(|| "no learning records".to_owned())?
            .1,
    ) + 1;
    let member_groups = members
        .get(CHARACTERS..)
        .ok_or_else(|| "member groups are missing".to_owned())?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for (group, &bits) in member_groups.iter().enumerate() {
        let mut characters: Vec<i64> = Vec::new();
        for n in 0..CHARACTERS {
            if bits & (0x80u8 >> n) != 0 {
                characters.push(i64::try_from(n).map_err(|_| "bad character")?);
            }
        }
        while characters.len() < 3 {
            characters.push(i64::from(NONE));
        }
        let (first, count, needs): (i64, i64, Vec<i64>) = if group < learning.len() {
            let (own_bits, first, count, needs) = &learning[group];
            if *own_bits != bits {
                return Err(format!(
                    "learning group {group} has bits {own_bits:02X}, members say {bits:02X}"
                ));
            }
            (
                i64::from(*first),
                i64::from(*count),
                needs.iter().map(|&value| i64::from(value)).collect(),
            )
        } else {
            let stone = get_row(
                &stones,
                group - learning.len(),
                "technique stone",
            )?;
            let mut by_character: HashMap<i64, i64> = HashMap::new();
            for &need in stone {
                let adjusted = i64::from(need) - 1;
                let key = adjusted.div_euclid(OWN as i64);
                let value = adjusted.rem_euclid(OWN as i64) + 1;
                by_character.insert(key, value);
            }
            let first = last + i64::try_from(group).map_err(|_| "bad group")?
                - i64::try_from(learning.len()).map_err(|_| "bad learning count")?;
            let mut needs = Vec::new();
            for &one in &characters {
                needs.push(*by_character.get(&one).ok_or_else(|| {
                    format!("no stone need for character {one}")
                })?);
            }
            (first, 1, needs)
        };
        let mut row: Vec<i64> = characters;
        row.push(first);
        row.push(count);
        let mut needs = needs;
        needs.truncate(9);
        while needs.len() < 9 {
            needs.push(0);
        }
        row.extend(needs);
        for (at, value) in row.iter_mut().enumerate() {
            if at >= 5 && *value == i64::from(NONE) {
                *value = 0;
            }
        }
        rows.push(row);
    }
    pack.records_vec("technique_groups", "14B", &rows)?;
    Ok(())
}

fn word(one: &[u8], at: usize) -> CResult<i64> {
    let lo = *one
        .get(at)
        .ok_or_else(|| format!("character record field {at} is missing"))?;
    let hi = *one
        .get(at + 1)
        .ok_or_else(|| format!("character record field {} is missing", at + 1))?;
    Ok(i64::from(lo) | (i64::from(hi) << 8))
}

fn long(one: &[u8], at: usize) -> CResult<i64> {
    let hi = *one
        .get(at + 2)
        .ok_or_else(|| format!("character record field {} is missing", at + 2))?;
    Ok(word(one, at)? | (i64::from(hi) << 16))
}

fn characters(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for number in 0..CHARACTERS {
        let place = 0xCC0000u32 + 80 * u32::try_from(number).map_err(|_| "bad character")?;
        let one = rom.u8(place, 80)?;
        let mut row: Vec<i64> = Vec::with_capacity(52);
        row.push(i64::from(one[0]));
        row.push(i64::from(one[2]));
        row.push(word(&one, 3)?);
        row.push(word(&one, 5)?);
        row.push(word(&one, 7)?);
        row.push(word(&one, 9)?);
        for &value in one.get(11..18).ok_or("character slice")? {
            row.push(i64::from(value));
        }
        row.push(i64::from(one[18]));
        row.push(long(&one, 19)?);
        row.push(long(&one, 22)?);
        for (start, end) in [
            (25usize, 28usize),
            (29, 34),
            (34, 37),
            (37, 39),
            (39, 43),
        ] {
            for &value in one
                .get(start..end)
                .ok_or("character slice is missing")?
            {
                row.push(i64::from(value));
            }
        }
        row.push(word(&one, 43)?);
        row.push(word(&one, 45)?);
        for offset in [0x2Fusize, 0x30, 0x31, 0x34, 0x32, 0x33, 0x35] {
            row.push(i64::from(
                *one.get(offset)
                    .ok_or_else(|| format!("character field {offset} is missing"))?,
            ));
        }
        for &value in one.get(54..61).ok_or("character slice")? {
            row.push(i64::from(value));
        }
        for &value in one.get(61..63).ok_or("character slice")? {
            row.push(i64::from(value));
        }
        row.push(word(&one, 63)?);
        rows.push(row);
    }
    pack.records_vec(
        "start_characters",
        "2B4H7BB2x2I3B5B3B2B4Bx2H7B7B2BH",
        &rows,
    )?;
    let mut elements = Vec::with_capacity(CHARACTERS);
    for number in 0..CHARACTERS {
        let place = 0xCC0000u32 + 80 * u32::try_from(number).map_err(|_| "bad character")? + 1;
        elements.push(rom.u8(place, 1)?[0] & 0xF0);
    }
    pack.numbers_u8("character_elements", &elements)?;
    Ok(())
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "item_facts",
        "figure_raises",
        "weapon_records",
        "armour_records",
        "accessory_records",
        "item_uses",
        "technique_records",
        "technique_groups",
        "start_characters",
        "character_elements",
    ]);
    items(rom, pack)?;
    techniques(rom, pack)?;
    characters(rom, pack)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_handles_short_final_rows() {
        assert_eq!(cut(&[1, 2, 3, 4, 5], 2), vec![vec![1, 2], vec![3, 4], vec![5]]);
        assert!(cut(&[1, 2], 0).is_empty());
    }

    #[test]
    fn fighter_field_matches_the_table() {
        assert_eq!(fighter_field(0x1D).expect("first"), 0);
        assert_eq!(fighter_field(0x26).expect("end of first run"), 9);
        assert_eq!(fighter_field(0x29).expect("middle"), 10);
        assert_eq!(fighter_field(0x36).expect("second run"), 11);
        assert_eq!(fighter_field(0x42).expect("end of second run"), 23);
        assert_eq!(fighter_field(0x12).expect("last"), 24);
        assert!(fighter_field(0x1C).is_err());
    }
}

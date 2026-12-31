//! `battle_enemies.py`: the kinds of enemies and their scripts (src/data/battle_enemies_tables.h).

use crate::convert::cartridge::Cartridge;
use crate::convert::items::{cut, fighter_field, NONE};
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const KINDS: usize = 256;
pub const END_OF_LIST: u8 = 0xFE;
pub const END: u8 = 0xFF;
pub const SET: i64 = 0;
pub const ADD: i64 = 1;
pub const TAKE: i64 = 2;
pub const WITH_ALL: i64 = 0;
pub const WITH_HALF: i64 = 1;
pub const WITH_LEFT: i64 = 2;

pub const PARTY: i64 = 1;
pub const ALL_ENEMIES: i64 = 11;

pub const ALWAYS: i64 = 0;
pub const HALF_LIFE: i64 = 1;
pub const IN_STATE: i64 = 2;
pub const IS_KIND: i64 = 3;
pub const PRESENT: i64 = 4;
pub const FEW_ENEMIES: i64 = 5;
pub const COUNTER: i64 = 6;
pub const HP_AT_MOST: i64 = 7;
pub const AT_LEAST: i64 = 8;
pub const AT_MOST: i64 = 9;
pub const IS: i64 = 10;
pub const WITHIN_32: i64 = 11;
pub const WITHIN_48: i64 = 12;
pub const NOT_ON_THE_LEFT: i64 = 13;
pub const HIT_BY_TECHNIQUE: i64 = 14;
pub const HIT_BY_NUMBER: i64 = 15;
pub const HIT_BY_SPECIAL: i64 = 16;
pub const HIT_BY_ELEMENT: i64 = 17;
pub const CHANCE: i64 = 18;
pub const ONLY_KIND: i64 = 19;
pub const FEW_MEMBERS: i64 = 20;
pub const STRUCK_DOWN: i64 = 21;

pub const WALK: i64 = 0;
pub const ATTACK: i64 = 1;
pub const TECHNIQUE: i64 = 2;
pub const ONE_OF_FOUR: i64 = 3;
pub const REPLACE: i64 = 4;
pub const DIE: i64 = 5;
pub const CHANGE: i64 = 6;
pub const COUNT_UP: i64 = 7;
pub const COUNT_FROM_ZERO: i64 = 8;
pub const RAISE: i64 = 9;

fn target(number: u8) -> CResult<i64> {
    let value = match number {
        0x00 => 0,
        0x01 => 1,
        0x03 => 2,
        0x04 => 3,
        0x05 => 4,
        0x06 => 5,
        0x07 => 6,
        0x08 => 7,
        0x37 => 8,
        0x0E => 9,
        0x15 => 10,
        0x16 => 11,
        0x17 => 12,
        0x18 => 13,
        0x38 => 14,
        0x19 => 15,
        0x27..=0x2E => 16 + i64::from(number - 0x27),
        _ => return Err(format!("unknown target {number:02X}")),
    };
    Ok(value)
}

fn field(place: u32) -> CResult<i64> {
    i64::try_from(fighter_field(place)?).map_err(|_| "fighter field out of range".to_owned())
}

/// One condition of four bytes: kind, who, field, otherwise, special, number.
pub fn condition(of: &[u8]) -> CResult<[i64; 6]> {
    let bytes: [u8; 4] = of
        .try_into()
        .map_err(|_| format!("a condition is {} bytes, not 4", of.len()))?;
    let [number, first, second, third] = bytes;
    let kind: i64;
    let mut who = 0i64;
    let mut at_field = i64::from(NONE);
    let mut otherwise = 0i64;
    let mut special = 0i64;
    let value: i64;
    match number {
        0x00 => {
            kind = ALWAYS;
            value = 0;
        }
        0x01 => {
            kind = HALF_LIFE;
            who = target(first)?;
            value = 0;
        }
        0x02 => {
            kind = IN_STATE;
            who = if first != 0 { ALL_ENEMIES } else { PARTY };
            at_field = field(0x1D + u32::from(second))?;
            value = i64::from(third);
        }
        0x03 => {
            kind = IS_KIND;
            who = target(first)?;
            value = i64::from(second);
        }
        0x04 => {
            kind = PRESENT;
            value = i64::from(second);
            otherwise = i64::from(third);
        }
        0x05 => {
            kind = FEW_ENEMIES;
            value = i64::from(first);
        }
        0x07 => {
            if second == 1 {
                return Err("counter condition has half life 1".to_owned());
            }
            kind = COUNTER;
            value = i64::from(first);
        }
        0x08 => {
            kind = HP_AT_MOST;
            who = target(first)?;
            value = i64::from(second) | (i64::from(third) << 8);
        }
        0x09 | 0x0B => {
            kind = if number == 0x09 { AT_LEAST } else { AT_MOST };
            who = target(first)?;
            at_field = field(u32::from(second))?;
            value = i64::from(third);
        }
        0x0C | 0x1F => {
            kind = if number == 0x0C {
                WITHIN_32
            } else {
                WITHIN_48
            };
            who = target(first)?;
            otherwise = i64::from(second);
            value = 0;
        }
        0x10 => {
            if (second, third) != (1, 1) {
                return Err("not on the left condition needs 1, 1".to_owned());
            }
            kind = NOT_ON_THE_LEFT;
            value = 0;
        }
        0x11..=0x13 => {
            if third != 0 {
                return Err("hit by technique condition has a third byte".to_owned());
            }
            kind = HIT_BY_TECHNIQUE + i64::from(number - 0x11);
            special = i64::from(first);
            value = if number == 0x12 {
                i64::from(second)
            } else {
                0
            };
        }
        0x15 => {
            if third != 0 {
                return Err("hit by element condition has a third byte".to_owned());
            }
            kind = HIT_BY_ELEMENT;
            value = i64::from(first);
        }
        0x17 => {
            kind = CHANCE;
            value = i64::from(first);
        }
        0x18 | 0x23..=0x28 => {
            kind = IS;
            who = target(second)?;
            at_field = field(u32::from(third))?;
            value = i64::from(first);
        }
        0x1A => {
            if third != 0 || (second != 0 && second != 1) {
                return Err("only kind condition has bad bytes".to_owned());
            }
            kind = ONLY_KIND;
            special = i64::from(second);
            value = i64::from(first);
        }
        0x1B => {
            kind = FEW_MEMBERS;
            value = i64::from(first);
        }
        0x20 => {
            kind = STRUCK_DOWN;
            value = 0;
        }
        other => return Err(format!("condition {other:02X}")),
    }
    Ok([kind, who, at_field, otherwise, special, value])
}

/// The figures an action changes, without those that change nothing.
pub fn changes(pairs: &[u8], added: bool) -> CResult<Vec<[i64; 3]>> {
    if !pairs.len().is_multiple_of(2) {
        return Err("a change pair is odd".to_owned());
    }
    let mut found: Vec<[i64; 3]> = Vec::new();
    for pair in pairs.as_chunks::<2>().0 {
        let at_field = field(u32::from(pair[0]))?;
        let value = pair[1];
        let one = if !added {
            [at_field, SET, i64::from(value)]
        } else if value & 0x80 != 0 {
            [at_field, TAKE, i64::from(value & 0x7F)]
        } else {
            [at_field, ADD, i64::from(value)]
        };
        if !found.contains(&one) && one != [at_field, ADD, 0] {
            found.push(one);
        }
    }
    Ok(found)
}

fn byte_at(rest: &[u8], index: usize) -> CResult<u8> {
    rest.get(index)
        .copied()
        .ok_or_else(|| format!("action rest has no byte {index}"))
}

fn drop_last(rest: &[u8]) -> CResult<&[u8]> {
    let end = rest
        .len()
        .checked_sub(1)
        .ok_or_else(|| "action has an empty rest".to_owned())?;
    rest.get(..end)
        .ok_or_else(|| "action rest is short".to_owned())
}

fn from_start_drop_last(rest: &[u8], start: usize) -> CResult<&[u8]> {
    let end = rest
        .len()
        .checked_sub(1)
        .ok_or_else(|| "action has an empty rest".to_owned())?;
    if start >= end {
        return Ok(&[]);
    }
    rest.get(start..end)
        .ok_or_else(|| "action rest is short".to_owned())
}

fn head_two(rest: &[u8]) -> CResult<&[u8]> {
    let end = rest.len().min(2);
    rest.get(..end)
        .ok_or_else(|| "action rest is short".to_owned())
}

pub fn action(of: &[u8]) -> CResult<Vec<i64>> {
    let number = *of
        .first()
        .ok_or_else(|| "an action has no number".to_owned())?;
    let rest = of.get(1..).unwrap_or(&[]);
    let kind: i64;
    let mut who = 0i64;
    let mut value = 0i64;
    let mut move_ = 0i64;
    let mut line = 0i64;
    let mut called = 0i64;
    let mut comes_with = 0i64;
    let mut partners = [0i64; 2];
    let mut changed: Vec<[i64; 3]> = Vec::new();
    match number {
        0x00 => {
            kind = WALK;
            who = target(byte_at(rest, 1)?)?;
            move_ = i64::from(byte_at(rest, 2)?);
        }
        0x01 => {
            kind = ATTACK;
            value = i64::from(byte_at(rest, 0)?);
            who = target(byte_at(rest, 1)?)?;
            move_ = i64::from(byte_at(rest, 2)?);
        }
        0x02 | 0x12 | 0x15 => {
            kind = TECHNIQUE;
            value = i64::from(byte_at(rest, 0)?);
            who = target(byte_at(rest, 1)?)?;
            partners[0] = target(byte_at(rest, 2)?)?;
            partners[1] = target(byte_at(rest, 3)?)?;
            line = i64::from(
                *rest
                    .last()
                    .ok_or_else(|| "technique action is empty".to_owned())?,
            );
            changed = changes(from_start_drop_last(rest, 4)?, number == 0x15)?;
        }
        0x04 => {
            kind = ONE_OF_FOUR;
        }
        0x07 => {
            kind = REPLACE;
            called = i64::from(byte_at(rest, 0)?);
            value = i64::from(byte_at(rest, 1)?);
            comes_with = if byte_at(rest, 2)? != 0 {
                WITH_ALL
            } else {
                WITH_LEFT
            };
        }
        0x0A => {
            kind = DIE;
            value = i64::from(byte_at(rest, 0)?);
            line = i64::from(byte_at(rest, 1)?);
        }
        0x0B => {
            if byte_at(rest, 2)? != 0 {
                return Err("change action has a third flag".to_owned());
            }
            kind = CHANGE;
            changed = changes(head_two(rest)?, false)?;
            line = i64::from(byte_at(rest, 3)?);
        }
        0x0C | 0x14 => {
            kind = CHANGE;
            changed = changes(drop_last(rest)?, true)?;
            line = i64::from(
                *rest
                    .last()
                    .ok_or_else(|| "change action is empty".to_owned())?,
            );
        }
        0x11 => {
            kind = CHANGE;
            changed = changes(drop_last(rest)?, false)?;
            line = i64::from(
                *rest
                    .last()
                    .ok_or_else(|| "change action is empty".to_owned())?,
            );
        }
        0x0D => {
            kind = match byte_at(rest, 0)? {
                0x04 => COUNT_UP,
                0x40 => COUNT_FROM_ZERO,
                other => return Err(format!("change action count {other:02X}")),
            };
            line = i64::from(byte_at(rest, 1)?);
        }
        0x0F => {
            kind = CHANGE;
            line = i64::from(byte_at(rest, 0)?);
        }
        0x10 => {
            kind = RAISE;
            value = i64::from(byte_at(rest, 1)?);
            line = i64::from(byte_at(rest, 2)?);
            comes_with = if byte_at(rest, 0)? != 0 {
                WITH_HALF
            } else {
                WITH_ALL
            };
        }
        0x16 => {
            if byte_at(rest, 0)? != 0 {
                return Err("raise action has a first flag".to_owned());
            }
            kind = RAISE;
            value = i64::from(byte_at(rest, 1)?);
            changed = changes(from_start_drop_last(rest, 2)?, false)?;
            line = i64::from(
                *rest
                    .last()
                    .ok_or_else(|| "raise action is empty".to_owned())?,
            );
        }
        other => return Err(format!("action {other:02X}")),
    }
    let mut filled: Vec<i64> = Vec::new();
    for one in &changed {
        filled.extend_from_slice(one);
    }
    let pads = 5usize.saturating_sub(changed.len());
    for _ in 0..pads {
        filled.extend_from_slice(&[i64::from(NONE), 0, 0]);
    }
    let mut row = vec![
        kind,
        who,
        value,
        move_,
        partners[0],
        partners[1],
        line,
        called,
        comes_with,
        i64::try_from(changed.len()).map_err(|_| "too many changes")?,
    ];
    row.extend(filled);
    Ok(row)
}

fn length_of(number: u8) -> CResult<usize> {
    let length = match number {
        0x00 => 4,
        0x01 => 4,
        0x02 => 6,
        0x04 => 1,
        0x07 => 4,
        0x0A => 3,
        0x0B => 5,
        0x0C => 4,
        0x0D => 3,
        0x0F => 2,
        0x10 => 4,
        0x11 => 10,
        0x12 => 16,
        0x14 => 10,
        0x15 => 16,
        0x16 => 12,
        other => return Err(format!("unknown enemy action {other:02X}")),
    };
    Ok(length)
}

fn scripts(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let mut places = rom.u16(rom.ver(0xCC8B08, 0xCC8A58), KINDS)?;
    places.push(rom.ver(0x8D08u16, 0x8C58u16));
    places.push(rom.ver(0x8D1Eu16, 0x8C6Eu16));
    let mut parts: Vec<[i64; 4]> = Vec::new();
    let mut conditions: Vec<[i64; 6]> = Vec::new();
    let mut actions: Vec<Vec<i64>> = Vec::new();
    let mut rows: Vec<[i64; 3]> = Vec::new();
    for place in places {
        let mut at = 0xCC0000u32 + u32::from(place);
        let first = i64::try_from(parts.len()).map_err(|_| "too many script parts")?;
        let mut counts: Vec<i64> = Vec::new();
        for _ in 0..2 {
            let mut count = 0i64;
            let mut broken = false;
            while rom.u8(at, 1)?[0] != END {
                let first_condition =
                    i64::try_from(conditions.len()).map_err(|_| "too many conditions")?;
                let first_action =
                    i64::try_from(actions.len()).map_err(|_| "too many actions")?;
                while rom.u8(at, 1)?[0] != END_OF_LIST {
                    let of = rom.u8(at, 4)?;
                    conditions.push(condition(&of)?);
                    at += 4;
                }
                at += 1;
                loop {
                    let next = rom.u8(at, 1)?[0];
                    if next == END_OF_LIST || next == END {
                        break;
                    }
                    let length = length_of(next)?;
                    let of = rom.u8(at, length)?;
                    actions.push(action(&of)?);
                    at += u32::try_from(length).map_err(|_| "bad action length")?;
                }
                broken = rom.u8(at, 1)?[0] == END;
                let condition_count = i64::try_from(conditions.len())
                    .map_err(|_| "too many conditions")?
                    - first_condition;
                let action_count = i64::try_from(actions.len())
                    .map_err(|_| "too many actions")?
                    - first_action;
                parts.push([
                    first_condition,
                    first_action,
                    condition_count,
                    action_count,
                ]);
                count += 1;
                if broken {
                    break;
                }
                at += 1;
            }
            at += 1;
            counts.push(count);
            if broken {
                if counts.len() < 2 {
                    counts.push(0);
                }
                counts.truncate(2);
                break;
            }
        }
        while counts.len() < 2 {
            counts.push(0);
        }
        rows.push([first, counts[0], counts[1]]);
    }
    pack.records("enemy_scripts", "HBB", &rows)?;
    pack.records("script_parts", "HHBB", &parts)?;
    pack.records("script_conditions", "5BxH", &conditions)?;
    pack.records_vec("script_actions", "25B", &actions)?;
    Ok(())
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "enemy_records",
        "enemy_loot",
        "enemy_scripts",
        "script_parts",
        "script_conditions",
        "script_actions",
    ]);
    let data = rom.u8(rom.ver(0xCC4700, 0xCC4800), 23 * KINDS)?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for one in cut(&data, 23) {
        if one.len() != 23 {
            return Err("short enemy record".to_owned());
        }
        let low = one[0];
        let high = one[1];
        let mut row = vec![i64::from(low) | (i64::from(high) << 8)];
        row.extend(one[2..].iter().map(|&value| i64::from(value)));
        rows.push(row);
    }
    pack.records_vec("enemy_records", "H21Bx", &rows)?;

    let data = rom.u8(rom.ver(0xCC5E00, 0xCC6000), 7 * KINDS)?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for one in cut(&data, 7) {
        if one.len() != 7 {
            return Err("short enemy loot".to_owned());
        }
        rows.push(vec![
            i64::from(one[0]) | (i64::from(one[1]) << 8),
            i64::from(one[2]) | (i64::from(one[3]) << 8),
            i64::from(one[4]),
            i64::from(one[5]),
            i64::from(one[6]),
        ]);
    }
    pack.records_vec("enemy_loot", "HH3Bx", &rows)?;
    scripts(rom, pack)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_map_targets_and_fields() {
        let half = condition(&[0x01, 0x07, 0, 0]).expect("half life");
        assert_eq!(half, [HALF_LIFE, 6, i64::from(NONE), 0, 0, 0]);
        let hp = condition(&[0x08, 0x27, 0x34, 0x12]).expect("hp at most");
        assert_eq!(hp, [HP_AT_MOST, 16, i64::from(NONE), 0, 0, 0x1234]);
        assert!(condition(&[0x77, 0, 0, 0]).is_err());
    }

    #[test]
    fn changes_deduplicate_and_drop_no_ops() {
        let found = changes(&[0x1D, 5, 0x1D, 5, 0x29, 0], false).expect("changes");
        assert_eq!(found, vec![[0, SET, 5], [10, SET, 0]]);
        let added = changes(&[0x1D, 0x85, 0x1D, 1, 0x29, 0], true).expect("added");
        assert_eq!(added, vec![[0, TAKE, 5], [0, ADD, 1]]);
    }

    #[test]
    fn action_encodes_a_technique() {
        let row = action(&[0x02, 9, 0x07, 0x27, 0x27, 0]).expect("technique");
        assert_eq!(row.len(), 25);
        assert_eq!(row[0], TECHNIQUE);
        assert_eq!(row[1], 6);
        assert_eq!(row[2], 9);
        assert_eq!(row[3], 0);
        assert_eq!(row[4], 16);
        assert_eq!(row[5], 16);
        assert_eq!(row[9], 0);
    }
}

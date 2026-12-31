//! `battle_attacks.py`: what attacks do (src/data/battle_attacks_tables.h).

use crate::convert::cartridge::Cartridge;
use crate::convert::items::{cut, fighter_field, CHARACTERS, NONE, TECHNIQUES};
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const HEAL: u8 = 0;
pub const CURE: u8 = 1;
pub const GIVE_STATE: u8 = 2;
pub const STRIKE: u8 = 3;
pub const DRAIN: u8 = 5;
pub const STEAL: u8 = 6;
pub const HEAL_FOR_LIFE: u8 = 7;
pub const STRIKE_AGAIN: u8 = 8;
pub const AILMENTS: u8 = 1; // the row of states a blow can give one of
pub const ONE_ENEMY: u8 = 0x07;
pub const STEP: &str = "24B";
pub const STEPS: usize = 69; // what the party's techniques and plain attacks name, up to the last

// enum EffectKind by the kinds of the cartridge; those above 14 hex are what armour does, which is with the armour
pub const CRITICAL: i64 = 1;
pub const SCALE: i64 = 2;
pub const KIND: i64 = 3;
pub const STATE_FOR_KIND: i64 = 7;
pub const STATE: i64 = 8;
pub const SCALE_ELEMENT: i64 = 11;
pub const CHANCES: [u8; 5] = [0x08, 0x09, 0x0C, 0x0E, 0x12];

fn effect_number(kind: u8) -> Option<i64> {
    Some(match kind {
        0x00 => 1,
        0x02 => 2,
        0x03 => 3,
        0x04 => 4,
        0x05 => 5,
        0x06 => 6,
        0x07 => 7,
        0x08 => 8,
        0x09 => 9,
        0x0A => 10,
        0x0B => 11,
        0x0C => 12,
        0x0E => 13,
        0x0F => 14,
        0x10 => 15,
        0x11 => 16,
        0x12 => 18,
        0x13 => 19,
        _ => return None,
    })
}

/// One step's twelve bytes as the fields of struct AttackStep.
pub fn step(of: &[u8]) -> CResult<[i64; 24]> {
    let bytes: [u8; 12] = of
        .try_into()
        .map_err(|_| format!("a step is {} bytes, not 12", of.len()))?;
    let [
        kind,
        first,
        second,
        accuracy,
        evasion,
        strength_kind,
        defence,
        flags,
        more,
        power,
        spared,
        looks,
    ] = bytes;
    let mut heals = 0i64;
    let mut strength = 0i64;
    let mut lifts = 0i64;
    let mut both = 0i64;
    let mut bits = 0i64;
    let mut chance = 0i64;
    let mut divisor = 0i64;
    let mut times = 0i64;
    let mut row = i64::from(NONE);
    let strikes = kind == STRIKE || kind == STRIKE_AGAIN;
    if kind == HEAL || kind == HEAL_FOR_LIFE {
        heals = i64::from(second);
        strength = i64::from(first & 0x1F);
    } else if kind == CURE {
        heals = i64::from(second);
        strength = i64::from(first & 0x1F);
        lifts = i64::from(first >> 7);
        both = i64::from((first >> 6) & 1);
    } else if kind == DRAIN {
        heals = i64::from(first);
        strength = i64::from(second);
    } else if kind == GIVE_STATE {
        row = i64::from(first);
        bits = i64::from(second);
        chance = i64::from(strength_kind);
        divisor = i64::from(defence);
    } else if kind == STEAL {
        chance = i64::from(first);
    } else if kind == STRIKE_AGAIN {
        times = i64::from(first);
    } else if flags & 0x04 != 0 {
        if second != 0 {
            row = i64::from(AILMENTS);
            bits = i64::from(second);
            chance = i64::from(first);
        } else {
            row = i64::from(NONE);
            bits = 0;
            chance = 0;
        }
    }
    let field = |place: u8| -> CResult<i64> {
        if strikes && place != 0 {
            Ok(i64::try_from(fighter_field(u32::from(place))?)
                .map_err(|_| "fighter field out of range")?)
        } else {
            Ok(i64::from(NONE))
        }
    };
    let always = i64::from((flags >> 5) & 1 != 0 || (strikes && accuracy == 0));
    Ok([
        i64::from(kind),
        heals,
        strength,
        lifts,
        both,
        row,
        bits,
        chance,
        divisor,
        times,
        if strikes { i64::from(strength_kind) } else { 0 },
        if strikes { i64::from(power) } else { 0 },
        field(accuracy)?,
        field(evasion)?,
        field(defence)?,
        i64::from(more & 0x03),
        always,
        i64::from((flags >> 4) & 1),
        i64::from(spared),
        i64::from(flags >> 7),
        i64::from((flags >> 6) & 1),
        i64::from(more >> 7),
        i64::from(looks >> 7),
        i64::from((looks >> 6) & 1),
    ])
}

pub fn effect(kind: u8, first: u8, second: u8) -> CResult<[i64; 7]> {
    let mut chance = 0i64;
    let mut times = 0i64;
    let mut over = 0i64;
    let mut kinds = 0i64;
    let mut bits = 0i64;
    let mut field = i64::from(NONE);
    if (kind, first, second) == (0, 0, 0) {
        return Ok([0, 0, 0, 0, 0, i64::from(NONE), 0]);
    }
    let Some(mut number) = effect_number(kind) else {
        return Ok([0, 0, 0, 0, 0, i64::from(NONE), 0]);
    };
    if number == CRITICAL {
        times = i64::from(second);
    } else if number == SCALE || number == SCALE_ELEMENT {
        times = i64::from(first);
        over = i64::from(second);
    } else if number == KIND {
        kinds = i64::from(first);
        times = i64::from(second);
        over = 2;
    } else if number == STATE_FOR_KIND {
        chance = 80;
        kinds = i64::from(first);
        bits = i64::from(second);
    } else if CHANCES.contains(&kind) {
        chance = i64::from(first);
        bits = if number == STATE { i64::from(second) } else { 0 };
    } else if kind == 0x0F {
        field = i64::try_from(fighter_field(u32::from(first))?)
            .map_err(|_| "fighter field out of range")?;
        bits = i64::from(second);
    } else if kind == 0x10 {
        over = i64::from(second);
    } else if kind == 0x11 || kind == 0x13 {
        // the attacker or the target; doubled or the most
        number += i64::from(second);
    }
    Ok([number, chance, times, over, kinds, field, bits])
}

fn enemy_attacks(
    rom: &Cartridge,
    records: u32,
    reaches: u32,
    steps: u32,
    count: usize,
) -> CResult<Vec<Vec<i64>>> {
    let mut rows = Vec::with_capacity(count);
    for number in 0..count {
        let offset = u32::try_from(11 * number).map_err(|_| "too many enemy records")?;
        let record = rom.u8(records + offset, 11)?;
        let flags = record[0];
        let note = record[1];
        let elements = record[2];
        let own = record[4];
        if own as usize != number || flags != 0 {
            return Err(format!(
                "enemy attack {number} has own {own} and flags {flags:#04X}"
            ));
        }
        let (reach, area) = if reaches != 0 {
            let data = rom.u8(reaches + u32::try_from(2 * number).map_err(|_| "too many reaches")?, 2)?;
            (data[0], data[1])
        } else {
            (ONE_ENEMY, 0)
        };
        let step_data = rom.u8(
            steps + u32::try_from(12 * number).map_err(|_| "too many enemy steps")?,
            12,
        )?;
        let mut row: Vec<i64> = step(&step_data)?.to_vec();
        row.extend_from_slice(&[
            i64::from(record[7]),
            i64::from(elements),
            i64::from(reach),
            i64::from(area),
            i64::from((note >> 4) & 1),
        ]);
        rows.push(row);
    }
    Ok(rows)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "attack_steps",
        "enemy_techniques",
        "enemy_blows",
        "added_effects",
        "strike_areas",
    ]);
    let technique_records = cut(
        &rom.u8(
            rom.ver(0xCC1BEB, 0xCC18A8),
            11 * (TECHNIQUES + CHARACTERS),
        )?,
        11,
    );
    let mut named: Vec<u8> = Vec::new();
    for record in &technique_records {
        for &one in record.get(5..8).ok_or("technique record is short")? {
            if one & 0x80 == 0 {
                named.push(one);
            }
        }
    }
    let most = named
        .iter()
        .copied()
        .max()
        .ok_or_else(|| "no named attack steps".to_owned())?;
    if usize::from(most) >= STEPS {
        return Err(format!("named attack step {most} is beyond {STEPS}"));
    }

    let steps_data = rom.u8(rom.ver(0xCC213F, 0xCC1DFC), 12 * STEPS)?;
    let mut steps = Vec::with_capacity(STEPS);
    for one in cut(&steps_data, 12) {
        steps.push(step(&one)?);
    }
    pack.records("attack_steps", STEP, &steps)?;

    let rows = enemy_attacks(
        rom,
        rom.ver(0xCC6FCA, 0xCC6F01),
        rom.ver(0xCC86C9, 0xCC8600),
        rom.ver(0xCC7AC9, 0xCC7A00),
        255,
    )?;
    pack.records_vec("enemy_techniques", "29B", &rows)?;
    let rows = enemy_attacks(
        rom,
        rom.ver(0xCC88CA, 0xCC8801),
        0,
        rom.ver(0xCC89C6, 0xCC8908),
        22,
    )?;
    pack.records_vec("enemy_blows", "29B", &rows)?;

    let effect_data = rom.u8(rom.ver(0xCC2A05, 0xCC27F2), 3 * 57)?;
    let mut effects = Vec::with_capacity(57);
    for one in cut(&effect_data, 3) {
        if one.len() != 3 {
            return Err("short added effect row".to_owned());
        }
        effects.push(effect(one[0], one[1], one[2])?);
    }
    pack.records("added_effects", "7B", &effects)?;

    let places = rom.u16(rom.ver(0xCC2AB0, 0xCC291E), 12)?;
    let mut rows: Vec<[i64; 4]> = vec![[0, 0, 0, 0]];
    for &place in places.iter().skip(1) {
        let data = rom.u8(0xCC0000 + u32::from(place), 5)?;
        let count = data[0];
        let shape = data[1];
        let middle = data[2];
        let size = data[3];
        if count != 1 {
            return Err(format!("strike area has count {count}"));
        }
        let shape = match shape {
            0 | 4 => 0,
            1 | 2 => 1,
            3 | 5 => 2,
            6 => 3,
            other => return Err(format!("unknown strike shape {other}")),
        };
        let middle = match middle {
            0 | 3 => 0,
            5 | 6 => 3,
            1 | 2 => 1,
            4 => 2,
            other => return Err(format!("unknown strike middle {other}")),
        };
        rows.push([
            i64::from(shape),
            i64::from(middle),
            i64::from(size & 0x7F),
            i64::from(size >> 7),
        ]);
    }
    pack.records("strike_areas", "4B", &rows)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_encodes_a_plain_strike() {
        // kind STRIKE, first=1, second=2, accuracy=0x1D, evasion=0, strength_kind=7, defence=0x29,
        // flags=0, more=0, power=9, spared=10, looks=0
        let of = [STRIKE, 1, 2, 0x1D, 0, 7, 0x29, 0, 0, 9, 10, 0];
        let row = step(&of).expect("step");
        assert_eq!(row[0], i64::from(STRIKE));
        assert_eq!(row[10], 7);
        assert_eq!(row[11], 9);
        assert_eq!(row[12], 0); // accuracy 0x1D is fighter field 0
        assert_eq!(row[13], i64::from(NONE));
        assert_eq!(row[14], 10); // defence 0x29 is field 10
        assert_eq!(row[18], 10); // spared
    }

    #[test]
    fn effect_and_chance_are_mapped() {
        let critical = effect(0x00, 3, 4).expect("critical");
        assert_eq!(critical, [1, 0, 4, 0, 0, i64::from(NONE), 0]);
        let chance = effect(0x08, 5, 6).expect("chance");
        assert_eq!(chance, [8, 5, 0, 0, 0, i64::from(NONE), 6]);
        let empty = effect(0, 0, 0).expect("empty");
        assert_eq!(empty, [0, 0, 0, 0, 0, i64::from(NONE), 0]);
    }
}

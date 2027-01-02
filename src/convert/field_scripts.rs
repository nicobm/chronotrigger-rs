//! `field_scripts.py`: the event scripts of the places and all that is said there.

use std::collections::{HashMap, HashSet};

use crate::convert::bytes::read_u16;
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::the_end;
use crate::convert::CResult;

pub(crate) const SCRIPTS: usize = 513;
pub(crate) const FIRST_WORLD: usize = 0x1F0;
const FUNCTIONS: usize = 16;
pub(crate) const SET_TEXT: u8 = 0xB8;
const COPY: u8 = 0x4E;
const FORWARD: u8 = 0x10;
const BACK: u8 = 0x11;

pub(crate) const TEXT_LISTS: [(u32, u32, usize); 26] = [
    (0xD8D000, 0xDED000, 78),
    (0xD8DD80, 0xF70290, 254),
    (0xDEC000, 0xF6AD10, 187),
    (0xDEE300, 0xDEEE00, 145),
    (0xF6A000, 0xF8F000, 106),
    (0xF6B230, 0xFCBF1C, 144),
    (0xF70000, 0xF70000, 217),
    (0xF701B2, 0xF701B2, 110),
    (0xF70290, 0xF70608, 128),
    (0xF74900, 0xF77000, 240),
    (0xF74AE0, 0xF771E0, 178),
    (0xF74C44, 0xF77344, 179),
    (0xF74DAA, 0xF774AA, 187),
    (0xF74F20, 0xF77620, 244),
    (0xF75108, 0xF77808, 175),
    (0xF84650, 0xF85000, 247),
    (0xF84850, 0xF85200, 256),
    (0xF84A50, 0xF85400, 166),
    (0xF9B000, 0xF9B000, 197),
    (0xF9B18A, 0xF9B234, 247),
    (0xFCBA00, 0xFCBC00, 203),
    (0xFCBB96, 0xFCBD96, 196),
    (0xFF4460, 0xD8F000, 81),
    (0xFF5860, 0xF9B18A, 85),
    (0xFF6B00, 0xF70494, 186),
    (0xFF8400, 0xDEE700, 39),
];
const OWN_TEXTS: usize = 3;

const MEMORY_PLACES: [(u32, u32); 34] = [
    (0x002142, 1),
    (0x7E0105, 5),
    (0x7E0110, 2),
    (0x7E011E, 1),
    (0x7E01FA, 1),
    (0x7E0200, 8),
    (0x7E027E, 51),
    (0x7E0350, 1),
    (0x7E0380, 4),
    (0x7E04FB, 1),
    (0x7E0520, 60),
    (0x7E0BD7, 2),
    (0x7E0BE0, 1),
    (0x7E1100, 128),
    (0x7E1600, 128),
    (0x7E1680, 128),
    (0x7E1D1A, 4),
    (0x7E1D2A, 2),
    (0x7E1D37, 4),
    (0x7E1DF9, 1),
    (0x7E1E10, 1),
    (0x7E2000, 1024),
    (0x7E2600, 560),
    (0x7E2830, 7),
    (0x7E2837, 32),
    (0x7E2980, 9),
    (0x7E29AC, 1),
    (0x7E29AE, 1),
    (0x7E2A21, 1),
    (0x7E2C23, 48),
    (0x7E2C53, 3),
    (0x7F0000, 512),
    (0x7F0400, 384),
    (0x7F1521, 1),
];

fn static_length(command: u8) -> Option<usize> {
    match command {
        0x00 | 0x08 | 0x09 | 0x0F | 0x17 | 0x1B | 0x1D | 0x2A | 0x2B | 0x32 | 0x57 | 0x5C | 0x62
        | 0x68 | 0x6A | 0x6C | 0x6D | 0x7E | 0x90 | 0x91 | 0xAE..=0xB4 | 0xB9 | 0xBA | 0xBC
        | 0xBD | 0xDA | 0xED | 0xEE | 0xF2 | 0xF3 | 0xF8 | 0xF9 | 0xFA => Some(1),
        0x0A..=0x0E | 0x10 | 0x11 | 0x19 | 0x1E | 0x1F | 0x20 | 0x25 | 0x26 | 0x29 | 0x2D
        | 0x30 | 0x31 | 0x33..=0x39 | 0x3B | 0x3C | 0x3F..=0x44 | 0x47 | 0x55 | 0x5A | 0x71
        | 0x72 | 0x73 | 0x75 | 0x76 | 0x77 | 0x7C | 0x7D | 0x7F | 0x80 | 0x81 | 0x82 | 0x84
        | 0x87 | 0x89 | 0x8A | 0x8E | 0x8F | 0x94 | 0x95 | 0x9E | 0x9F | 0xA6..=0xAD | 0xB5
        | 0xB6 | 0xBB | 0xC1 | 0xC2 | 0xC7 | 0xC8 | 0xCA | 0xCB | 0xD0 | 0xD1 | 0xD3 | 0xD4
        | 0xD6 | 0xE3 | 0xE8 | 0xEA | 0xF0 | 0xF4 => Some(2),
        0x02..=0x07 | 0x18 | 0x1A | 0x1C | 0x23 | 0x24 | 0x27 | 0x28 | 0x2C | 0x2F | 0x4F
        | 0x51 | 0x52 | 0x5B | 0x5D | 0x5E | 0x5F | 0x61 | 0x63..=0x67 | 0x69 | 0x6B | 0x6F
        | 0x83 | 0x8B | 0x8C | 0x92 | 0x96..=0x99 | 0x9C | 0x9D | 0xA0 | 0xA1 | 0xB7 | 0xC0
        | 0xC3 | 0xC4 | 0xC9 | 0xCD | 0xCE | 0xCF | 0xD2 | 0xD5 | 0xD7 | 0xD8 | 0xE7 | 0xEB => {
            Some(3)
        }
        0x21 | 0x22 | 0x50 | 0x53 | 0x54 | 0x56 | 0x58 | 0x59 | 0x60 | 0x7A | 0x9A | 0xB8
        | 0xCC | 0xEC => Some(4),
        0x12 | 0x14 | 0x15 | 0x16 | 0x48 | 0x49 | 0x4A | 0x4C | 0x4D | 0x7B | 0x8D
        | 0xDC..=0xE2 | 0xE6 => Some(5),
        0x13 | 0x4B => Some(6),
        0xD9 => Some(7),
        0xE4 | 0xE5 => Some(8),
        0xFE => Some(18),
        _ => None,
    }
}

fn jump_at(command: u8) -> Option<usize> {
    match command {
        0x12 | 0x14 | 0x15 | 0x16 => Some(4),
        0x13 => Some(5),
        0x18 | 0x1A | 0x27 | 0x28 | 0xC9 | 0xCF | 0xD2 => Some(2),
        0xCC => Some(3),
        0x2D | 0x30 | 0x31 | 0x34..=0x39 | 0x3B | 0x3C | 0x3F..=0x44 => Some(1),
        _ => None,
    }
}

fn memory(address: u32) -> CResult<Vec<u8>> {
    let mut address = address;
    if address & 0xFFFF < 0x2000 && address >> 16 < 0x40 {
        address = 0x7E0000 | (address & 0xFFFF);
    }
    for (what, (first, count)) in MEMORY_PLACES.iter().enumerate() {
        if *first <= address && address < first + count {
            let offset = u16::try_from(address - first).map_err(|_| "memory offset too large")?;
            return Ok(vec![
                u8::try_from(what).map_err(|_| "memory index too large")?,
                (offset & 0xFF) as u8,
                (offset >> 8) as u8,
            ]);
        }
    }
    Err(format!("a script reaches for {address:06X}"))
}

fn command_length(script: &[u8], at: usize) -> CResult<usize> {
    let command = *script.get(at).ok_or("script command out of bounds")?;
    if command == COPY {
        return Ok(4 + usize::from(read_u16(script, at + 4)?));
    }
    if command == 0x2E {
        let kind = script.get(at + 1).ok_or("script short")? >> 4;
        return Ok(match kind {
            4 | 5 => 6,
            8 => 3 + usize::from(read_u16(script, at + 3)?),
            _ => 2,
        });
    }
    if command == 0x88 {
        let kind = script.get(at + 1).ok_or("script short")? >> 4;
        if kind == 8 {
            return Ok(2 + usize::from(read_u16(script, at + 2)?));
        }
        return Ok(match kind {
            2 | 3 => 4,
            4 | 5 => 5,
            _ => 2,
        });
    }
    if command == 0xF1 {
        return Ok(if *script.get(at + 1).ok_or("script short")? != 0 {
            3
        } else {
            2
        });
    }
    if command == 0xFF {
        let second = *script.get(at + 1).ok_or("script short")?;
        return Ok(if second == 0x90 || second == 0x97 {
            5
        } else {
            2
        });
    }
    static_length(command).ok_or_else(|| format!("unknown script command {command:02X}"))
}

pub(crate) fn commands_of(script: &[u8], objects: usize) -> CResult<Vec<usize>> {
    let head = (objects * FUNCTIONS * 2).min(script.len() & !1);
    let mut ways = Vec::new();
    for at in (0..head).step_by(2) {
        ways.push(usize::from(read_u16(script, at)?));
    }
    let mut found = HashSet::new();
    while let Some(mut at) = ways.pop() {
        while at < script.len() && !found.contains(&at) {
            found.insert(at);
            let command = script[at];
            if command == FORWARD {
                let step = *script.get(at + 1).ok_or("script jump out of bounds")?;
                at += 1 + usize::from(step);
            } else if command == BACK {
                let step = *script.get(at + 1).ok_or("script jump out of bounds")?;
                at = at
                    .checked_add(1)
                    .and_then(|value| value.checked_sub(usize::from(step)))
                    .ok_or("script backward jump out of range")?;
            } else {
                if let Some(offset) = jump_at(command) {
                    let jump = at + offset;
                    let distance = *script.get(jump).ok_or("script jump out of bounds")?;
                    ways.push(jump + usize::from(distance));
                }
                at += command_length(script, at)?;
            }
        }
    }
    let mut result: Vec<usize> = found.into_iter().collect();
    result.sort_unstable();
    Ok(result)
}

pub fn text(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let mut at = place;
    loop {
        let code = rom.u8(at, 1)?[0];
        at += if code == 1 || code == 2 || code == 3 || code == 0x12 {
            2
        } else {
            1
        };
        if code == 0 {
            return Ok(rom.bytes(place, (at - place) as usize)?.to_vec());
        }
    }
}

pub fn texts(rom: &Cartridge, place: u32, count: Option<usize>) -> CResult<Vec<Vec<u8>>> {
    let bank = place & 0xFF0000;
    let count = match count {
        Some(count) => count,
        None => {
            let mut count = 0usize;
            let mut first = 0x10000u32;
            while (place & 0xFFFF) + (count as u32) * 2 < first {
                let value = u32::from(rom.u16(place + (count as u32) * 2, 1)?[0]);
                first = first.min(value);
                count += 1;
            }
            count
        }
    };
    let mut out = Vec::with_capacity(count);
    for at in rom.u16(place, count)? {
        out.push(text(rom, bank | u32::from(at))?);
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&["own_scripts"]);

    let mut records = Vec::with_capacity(FIRST_WORLD);
    for n in 0..FIRST_WORLD {
        records.push(rom.bytes(0xF60000 + (n as u32) * 14, 14)?);
    }
    let used: HashSet<u16> = records
        .iter()
        .map(|record| read_u16(record, 8))
        .collect::<CResult<_>>()?;
    let mut lists: HashMap<u32, usize> = HashMap::new();
    for (number, (us, jp, _)) in TEXT_LISTS.iter().enumerate() {
        lists.insert(rom.ver(*us, *jp), number);
    }

    let scripts_address = rom.ver(0xFCF9F0, 0xF6A000);
    let mut scripts = Vec::with_capacity(SCRIPTS);
    for (number, place) in rom.u24(scripts_address, SCRIPTS)?.into_iter().enumerate() {
        if !used.contains(&(number as u16))
            || (231..=235).contains(&number)
            || ((320..=322).contains(&number) && !rom.jp())
        {
            scripts.push(Vec::new());
            continue;
        }
        let unpacked = rom.unpack(place)?;
        let mut block = the_end::script(number as u32, unpacked)?;
        if block.is_empty() {
            scripts.push(block);
            continue;
        }
        let objects = usize::from(block[0]);
        let found = commands_of(block.get(1..).unwrap_or(&[]), objects)?;
        // `script` in the reference is a view of `block[1..]`; an index `at`
        // in it is `at + 1` in `block`, and its operand `at + 1..at + 4` is
        // `block[at + 2..at + 5]`.
        for at in found {
            let command_at = at + 1;
            let command = *block
                .get(command_at)
                .ok_or_else(|| "script command out of bounds".to_owned())?;
            if command != SET_TEXT && !(0x48..=0x4E).contains(&command) {
                continue;
            }
            let operand_bytes = block
                .get(command_at + 1..command_at + 4)
                .ok_or_else(|| "script operand out of bounds".to_owned())?;
            let operand = u32::from(operand_bytes[0])
                | (u32::from(operand_bytes[1]) << 8)
                | (u32::from(operand_bytes[2]) << 16);
            if command == SET_TEXT {
                let number = *lists
                    .get(&operand)
                    .ok_or_else(|| format!("a script names a text list not there: {operand:06X}"))?;
                let byte = u8::try_from(number).map_err(|_| "text list number too large")?;
                let slot = block
                    .get_mut(command_at + 1..command_at + 4)
                    .ok_or_else(|| "script operand out of bounds".to_owned())?;
                slot[0] = byte;
                slot[1] = 0;
                slot[2] = 0;
            } else {
                let replacement = memory(operand)?;
                let slot = block
                    .get_mut(command_at + 1..command_at + 4)
                    .ok_or_else(|| "script operand out of bounds".to_owned())?;
                slot.copy_from_slice(&replacement);
            }
        }
        scripts.push(block);
    }
    pack.blocks("place_scripts", &scripts)?;
    pack.raw("own_scripts", rom.bytes(0xC05D37, 25 + 24 + 6)?, 1)?;

    for (number, (us, jp, count)) in TEXT_LISTS.iter().enumerate() {
        let place = rom.ver(*us, *jp);
        let blocks = texts(rom, place, Some(*count))?;
        pack.blocks(&format!("dialogue_texts_{number:02}"), &blocks)?;
    }
    let chest = texts(rom, rom.ver(0xDEFF00, 0xF6AC10), Some(OWN_TEXTS))?;
    pack.blocks("chest_texts", &chest)?;
    Ok(())
}

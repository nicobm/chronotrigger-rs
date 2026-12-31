//! `scene_core.py`: what all scenes share: the scripts of their two
//! objects, the sines, the letters made of sprites.

use std::collections::BTreeMap;

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_program::{Axis, Program, PART};
use crate::convert::CResult;

pub const SINES: u32 = 0xC0_F900;

/// enum SceneRoutine of `data/scene_core_tables.h` from 1 on, by their
/// places in the US program.
pub const ROUTINES: &str = "3176 347A 3495 34AB 34C2 34E3 3749 3754 37FA 380B 3843 388B 3D72 3F59 416D 424D 4283 428B 42BD 42CE 4339 43F2 \
4447 449C 44CE 44FE 4643 464D 4677 4755 485D 4D0D 4F54 5221 55F9 5640 564D 5654 56A9 56EB 579B 5855 5B99 5BBF \
5BCF 5C57 5C98 5D01 5D20 5D32 5D71 5DA7 5DB4 5DE9 5E1E 5FFE 6212 63D5 63F5 63FE 6403 6422 6439 64BF 65DD 66DD \
6844 69AF 6A23 6A51 6A74 6A97 6BE5 7193 7286 72FF 7325 737E 73AA 73C6 76A5 7721 783C 7868 78AB 79F8 7A35 7BF2 \
7ED1 7EE8 7F58 7FC4 7FCB 8079 81C4 81F1 8205 824A 82F5 831F 835B 8790 87CC 8850 891B 89C0 8A01 8AF5 8B52 8BAF \
8C05 8C14 8CD0 8D56 8DF3 8E44 8E88 9080 90C1 96FB 9702 9897 98AC 98F6 98FB 9900 9919 992A 996F 997D 999C 99B5 \
99FA 9A0C 9ABD 9AF3 9B4F 9BF9 9C58 9CE2 9D45 9D48 9DBC 9E19 9E2B 9E7B 9EFC 9F2B 9F39 9F47 9F73 9F8A 9FA9 9FC8 \
9FEA";

/// Where the scripts begin: enum SceneScript, in its order.
pub const SCRIPTS: [u32; 38] = [
    0x5B05, 0x5B51, // title
    0x552A, 0x5568, 0x5604, 0x5635, // turning picture
    0x633D, 0x63A6, // future refused
    0x7157, 0x71A5, 0x72A4, 0x72C3, 0x72E4, 0x72FC, // whirl
    0x6902, 0x693A, 0x6898, 0x68A1, // warp
    0x7C73, 0x7CF3, // craft
    0x3F14, 0x400A, 0x3F6A, 0x3FAC, 0x404D, 0x40C3, 0x415E, 0x41A6, 0x4211, // race
    0x90CF, 0x9341, 0x9450, 0x97A6, 0x9613, 0x970F, 0x9317, // ending flight
    0x93E3, 0x9417, // staff roll
];

const SET: i64 = 0;
const ADD: i64 = 1;
const SET_FROM: i64 = 2;
const ADD_FROM: i64 = 3;
const LOOP: i64 = 4;
const LOOP_FRAMES: i64 = 5;
const RUN: i64 = 6;
const FRAME_TASK: i64 = 7;
const NO_FRAME_TASK: i64 = 8;
const BLANK_TASK: i64 = 9;
const NO_BLANK_TASK: i64 = 10;
const PUT: i64 = 11;
const OTHER_WORD: i64 = 12;
const OTHER_SCRIPT: i64 = 13;
const SCREEN: i64 = 14;
const CALL: i64 = 15;
const RETURN: i64 = 16;
const WAIT_MARK: i64 = 17;
const SOUND: i64 = 18;
const FRAME_ENDS: i64 = 19;
const GO_ON_NEXT_FRAME: i64 = 20;
const GO_ON: i64 = 21;
const SCENE_ENDS: i64 = 22;

const OBJECTS: [u32; 2] = [0x0A00, 0x0B00];
const SCRIPT_PLACE: u32 = 0x20;
/// enum SceneNumber: what a script writes outside of its objects.
const NUMBERS: [u32; 28] = [
    0x21, 0x44, 0x49, 0x4A, 0x4B, 0x4C, 0x4E, 0x64, 0x6B, 0x6E, 0x72, 0x7B, 0x7D, 0x7F,
    0x81, 0x85, 0x9F, 0xA3, 0x350, 0x384, 0x38A, 0x38C, 0x38D, 0x38E, 0x390, 0x396, 0x521,
    0x523,
];
/// enum SceneScreen: the picture's settings a script changes.
const SCREEN_SETTINGS: [u8; 9] = [0x1A, 0x25, 0x26, 0x27, 0x2C, 0x2D, 0x2E, 0x31, 0x33];

#[derive(Clone, Debug)]
struct Command {
    does: i64,
    word: i64,
    value: i64,
    last: i64,
    target: Option<u32>,
}

struct Reader<'p, 'r> {
    program: &'p Program<'r>,
    found: BTreeMap<u32, Command>,
}

fn routine_tokens() -> impl Iterator<Item = &'static str> {
    ROUTINES.split_whitespace()
}

fn routine_number(place: u32) -> CResult<i64> {
    let wanted = format!("{place:04X}");
    routine_tokens()
        .position(|token| token == wanted)
        .map(|index| index as i64 + 1)
        .ok_or_else(|| format!("no routine at {place:04X}"))
}

fn routine_token(number: i64) -> CResult<&'static str> {
    let index = usize::try_from(number - 1).map_err(|_| format!("bad routine {number}"))?;
    routine_tokens()
        .nth(index)
        .ok_or_else(|| format!("bad routine {number}"))
}

impl<'p, 'r> Reader<'p, 'r> {
    fn new(program: &'p Program<'r>) -> Self {
        Self {
            program,
            found: BTreeMap::new(),
        }
    }

    fn follow(&mut self, place: u32) -> CResult<()> {
        let mut todo = vec![place];
        while let Some(mut at) = todo.pop() {
            while !self.found.contains_key(&at) {
                let (next, ends, others) = self.command(at)?;
                todo.extend(others);
                if ends {
                    break;
                }
                at = next;
            }
        }
        Ok(())
    }

    fn put(&self, place: u32, value: i64) -> CResult<(i64, i64, i64)> {
        for (number, page) in OBJECTS.iter().enumerate() {
            if *page <= place && place < page + SCRIPT_PLACE {
                let word = ((number as i64) << 4) | ((place - page) >> 1) as i64;
                return Ok((OTHER_WORD, word, value));
            }
        }
        let index = NUMBERS
            .iter()
            .position(|number| *number == place)
            .ok_or_else(|| format!("no scene number at {place:04X}"))?;
        Ok((PUT, index as i64, value))
    }

    fn command(&mut self, at: u32) -> CResult<(u32, bool, Vec<u32>)> {
        let program = self.program;
        let byte = |n: u32| -> CResult<u8> {
            program
                .u8(at + n, 1)?
                .first()
                .copied()
                .ok_or_else(|| format!("missing byte at {at:04X}"))
        };
        let word = |n: u32| -> CResult<u16> {
            program
                .u16(at + n, 1)?
                .first()
                .copied()
                .ok_or_else(|| format!("missing word at {at:04X}"))
        };
        let number = |n: u32| -> CResult<i64> {
            program
                .s16(at + n, 1)?
                .first()
                .copied()
                .map(i64::from)
                .ok_or_else(|| format!("missing number at {at:04X}"))
        };
        let code = byte(0)?;
        let mut size = 1u32;
        let mut ends = false;
        let mut target: Option<u32> = None;
        let note: (i64, i64, i64);
        if code < 0x80 {
            let kind = code & 0xF0;
            let one = i64::from(code & 0x0F);
            if kind & 0x20 != 0 {
                size = 2;
                note = (
                    if kind == 0x20 { SET_FROM } else { ADD_FROM },
                    one,
                    i64::from((byte(1)? & 0x1E) >> 1),
                );
            } else {
                size = 3;
                note = (if kind == 0 { SET } else { ADD }, one, number(1)?);
            }
        } else if code < 0xA0 {
            size = 5;
            note = (
                if code < 0x90 { LOOP } else { LOOP_FRAMES },
                i64::from(code & 0x0F),
                i64::from(word(1)?),
            );
            target = Some(u32::from(word(3)?));
        } else if code == 0xF0 {
            size = 3;
            note = (RUN, 0, routine_number(u32::from(word(1)?))?);
        } else if code == 0xF1 {
            size = 4;
            note = self.put(u32::from(word(1)?), i64::from(byte(3)?))?;
        } else if code == 0xF2 {
            size = 5;
            let first = word(1)?;
            if OBJECTS
                .iter()
                .any(|page| *page + SCRIPT_PLACE == u32::from(first))
            {
                let index = OBJECTS
                    .iter()
                    .position(|page| *page + SCRIPT_PLACE == u32::from(first))
                    .ok_or_else(|| format!("bad object page {first:04X}"))?;
                note = (OTHER_SCRIPT, index as i64, 0);
                target = Some(u32::from(word(3)?));
            } else {
                note = self.put(u32::from(first), number(3)?)?;
            }
        } else if code == 0xF3 {
            size = 3;
            note = (CALL, 0, 0);
            target = Some(u32::from(word(1)?));
        } else if code == 0xF4 {
            note = (RETURN, 0, 0);
            ends = true;
        } else if code == 0xF5 {
            size = 2;
            note = (WAIT_MARK, 0, i64::from(byte(1)?));
        } else if code == 0xF6 {
            size = 5;
            let value = i64::from(
                program
                    .s16(at + 2, 1)?
                    .first()
                    .copied()
                    .ok_or_else(|| format!("missing sound number at {at:04X}"))?,
            );
            let note = (SOUND, i64::from(byte(1)?), value);
            self.found.insert(
                at,
                Command {
                    does: note.0,
                    word: note.1,
                    value: note.2,
                    last: i64::from(byte(4)?),
                    target: None,
                },
            );
            return Ok((at + size, false, Vec::new()));
        } else if (0xF7..=0xFA).contains(&code) {
            let does = match code {
                0xF7 => NO_BLANK_TASK,
                0xF8 => BLANK_TASK,
                0xF9 => NO_FRAME_TASK,
                _ => FRAME_TASK,
            };
            size = 3;
            note = (does, 0, routine_number(u32::from(word(1)?))?);
        } else if code == 0xFB {
            size = 3;
            let setting = byte(2)?;
            let index = SCREEN_SETTINGS
                .iter()
                .position(|entry| *entry == setting)
                .ok_or_else(|| format!("no screen setting {setting:02X}"))?;
            note = (SCREEN, index as i64, i64::from(byte(1)?));
        } else if code == 0xFC {
            note = (FRAME_ENDS, 0, 0);
        } else if code == 0xFD || code == 0xFE {
            note = (if code == 0xFD { GO_ON_NEXT_FRAME } else { GO_ON }, 0, 0);
            target = Some(u32::from(word(1)?));
            ends = true;
        } else if code == 0xFF {
            note = (SCENE_ENDS, 0, 0);
            ends = true;
        } else {
            return Err(format!("no script command at {at:04X}"));
        }
        self.found.insert(
            at,
            Command {
                does: note.0,
                word: note.1,
                value: note.2,
                last: 0,
                target,
            },
        );
        // The race's first script goes on where chance sends it.
        if note.0 == RUN && routine_token(note.2)? == "3F59" {
            ends = true;
        }
        Ok((
            at + size,
            ends,
            target.map(|place| vec![place]).unwrap_or_default(),
        ))
    }
}

fn scripts(pack: &mut Pack, program: &Program<'_>) -> CResult<()> {
    let mut reader = Reader::new(program);
    for place in SCRIPTS {
        reader.follow(place)?;
    }
    let places: Vec<u32> = reader.found.keys().copied().collect();
    let mut number: BTreeMap<u32, usize> = BTreeMap::new();
    for (index, place) in places.iter().enumerate() {
        number.insert(*place, index);
    }
    let mut rows: Vec<[i64; 4]> = Vec::with_capacity(places.len());
    for place in &places {
        let command = reader
            .found
            .get(place)
            .ok_or_else(|| format!("script at {place:04X} missing"))?;
        let last = match command.target {
            None => command.last,
            Some(target) => *number
                .get(&target)
                .ok_or_else(|| format!("script target {target:04X} missing"))? as i64,
        };
        rows.push([command.does, command.word, command.value, last]);
    }
    pack.records("scene_scripts", "BBhH", &rows)?;
    let mut starts: Vec<u16> = Vec::with_capacity(SCRIPTS.len());
    for place in SCRIPTS {
        let index = *number
            .get(&place)
            .ok_or_else(|| format!("script start {place:04X} missing"))?;
        starts.push(u16::try_from(index).map_err(|_| "too many scripts")?);
    }
    pack.numbers_u16("scene_script_starts", &starts)
}

fn letters(pack: &mut Pack, program: &Program<'_>) -> CResult<()> {
    let first = 0x41u32;
    let count = 32usize;
    pack.numbers_u8(
        "scene_letter_widths",
        &program.u8(0x662F + first, count)?,
    )?;
    pack.numbers_u8("scene_letter_tiles", &program.u8(0x664F + first, count)?)
}

fn digits(pack: &mut Pack, program: &Program<'_>) -> CResult<()> {
    let mut rows = Vec::with_capacity(5);
    for n in 0..5u32 {
        rows.push(program.part(0x3A7E + 4 * n, Axis::U8, Axis::U8, false, false)?);
    }
    pack.records("scene_digits", PART, &rows)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    // The scripts are the same in both but for the title's first, whose tasks
    // go by the language themselves.
    pack.share(&["scene_scripts", "scene_script_starts", "scene_sines"]);
    if !rom.jp() {
        scripts(pack, &program)?;
    }
    letters(pack, &program)?;
    digits(pack, &program)?;
    pack.numbers_u8("scene_sines", &rom.u8(SINES, 1024)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_match_the_reference_sizes() {
        assert_eq!(SCRIPTS.len(), 38);
        assert_eq!(OBJECTS.len(), 2);
        assert_eq!(NUMBERS.len(), 28);
        assert_eq!(SCREEN_SETTINGS.len(), 9);
        assert_eq!(routine_tokens().count(), 155);
        assert_eq!(routine_number(0x3F59).expect("routine"), 14);
        assert_eq!(routine_token(14).expect("token"), "3F59");
    }
}

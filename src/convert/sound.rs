//! `sound.py`: songs and effects as events, and the instruments as 16-bit sound.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::convert::bytes::{read_u16, read_u16s};
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

// The kinds of an event, in the order of SoundEventKind (src/data/sound_tables.h).
pub const KINDS: [&str; 52] = [
    "NOTE",
    "TIE",
    "REST",
    "END",
    "VOLUME",
    "VOLUME_FADE",
    "PAN",
    "PAN_FADE",
    "SLIDE",
    "VIBRATO",
    "VIBRATO_OFF",
    "TREMOLO",
    "TREMOLO_OFF",
    "PAN_LOOP",
    "PAN_LOOP_OFF",
    "NOISE_RATE",
    "NOISE_RATE_STEP",
    "NOISE",
    "PITCH_MOD",
    "ECHO",
    "OCTAVE",
    "OCTAVE_STEP",
    "TRANSPOSE",
    "TRANSPOSE_STEP",
    "DETUNE",
    "INSTRUMENT",
    "ATTACK",
    "DECAY",
    "SUSTAIN_LEVEL",
    "SUSTAIN_RATE",
    "ENVELOPE_RESET",
    "LOOP_START",
    "LOOP_END",
    "SLUR_ON",
    "SLUR_OFF",
    "ROLL_ON",
    "ROLL_OFF",
    "LENGTH",
    "EFFECT_TRACK",
    "TEMPO",
    "TEMPO_FADE",
    "ECHO_VOLUME",
    "ECHO_VOLUME_FADE",
    "SONG_VOLUME",
    "JUMP_ON_PASS",
    "JUMP",
    "ECHO_FEEDBACK",
    "ECHO_FILTER",
    "MARK",
    "JUMP_AT_LEVEL",
    "PERCUSSION",
    "EXPRESSION",
];

pub const EVENT: &str = "I5B3x"; // SoundEvent
pub const SONG: &str = "16I16B48B2B2x"; // SoundSong
pub const EFFECT: &str = "2IB3x"; // SoundEffect
pub const INSTRUMENT: &str = "3IH4B2x"; // SoundInstrument
pub const NO_TRACK: u32 = 0xFFFF_FFFF;
pub const AN_END: i64 = 0;

pub const LENGTHS: usize = 14; // a note's byte is its semitone times this and its length
pub const FIRST_TIE: u8 = 0xA8;
pub const FIRST_REST: u8 = 0xB6;
pub const FIRST_COMMAND: u8 = 0xC4;
pub const SEMITONES: i64 = 12; // an octave is kept as so many

#[derive(Clone, Copy)]
enum Layout {
    Fixed(i64),
    Pattern(&'static str),
}

fn command(code: u8) -> Option<(&'static str, Layout)> {
    let result = match code {
        0xC4 => ("VOLUME", Layout::Pattern("v")),
        0xC5 => ("VOLUME_FADE", Layout::Pattern("tv")),
        0xC6 => ("PAN", Layout::Pattern("v")),
        0xC7 => ("PAN_FADE", Layout::Pattern("tv")),
        0xC8 => ("SLIDE", Layout::Pattern("tv")),
        0xC9 => ("VIBRATO", Layout::Pattern("trL")),
        0xCA => ("VIBRATO_OFF", Layout::Pattern("")),
        0xCB => ("TREMOLO", Layout::Pattern("trL")),
        0xCC => ("TREMOLO_OFF", Layout::Pattern("")),
        0xCD => ("PAN_LOOP", Layout::Pattern("tv")),
        0xCE => ("PAN_LOOP_OFF", Layout::Pattern("")),
        0xCF => ("NOISE_RATE", Layout::Pattern("v")),
        0xD0 => ("NOISE", Layout::Fixed(1)),
        0xD1 => ("NOISE", Layout::Fixed(0)),
        0xD2 => ("PITCH_MOD", Layout::Fixed(1)),
        0xD3 => ("PITCH_MOD", Layout::Fixed(0)),
        0xD4 => ("ECHO", Layout::Fixed(1)),
        0xD5 => ("ECHO", Layout::Fixed(0)),
        0xD6 => ("OCTAVE", Layout::Pattern("v")),
        0xD7 => ("OCTAVE_STEP", Layout::Fixed(SEMITONES)),
        0xD8 => ("OCTAVE_STEP", Layout::Fixed(0x100 - SEMITONES)),
        0xD9 => ("TRANSPOSE", Layout::Pattern("v")),
        0xDA => ("TRANSPOSE_STEP", Layout::Pattern("v")),
        0xDB => ("DETUNE", Layout::Pattern("v")),
        0xDC => ("INSTRUMENT", Layout::Pattern("v")),
        0xDD => ("ATTACK", Layout::Pattern("v")),
        0xDE => ("DECAY", Layout::Pattern("v")),
        0xDF => ("SUSTAIN_LEVEL", Layout::Pattern("v")),
        0xE0 => ("SUSTAIN_RATE", Layout::Pattern("v")),
        0xE1 => ("ENVELOPE_RESET", Layout::Pattern("")),
        0xE2 => ("LOOP_START", Layout::Pattern("v")),
        0xE3 => ("LOOP_END", Layout::Pattern("")),
        0xE4 => ("SLUR_ON", Layout::Pattern("")),
        0xE5 => ("SLUR_OFF", Layout::Pattern("")),
        0xE6 => ("ROLL_ON", Layout::Pattern("")),
        0xE7 => ("ROLL_OFF", Layout::Pattern("")),
        0xE8 => ("LENGTH", Layout::Pattern("t")),
        0xE9 | 0xEA => ("EFFECT_TRACK", Layout::Pattern("e")),
        0xEB..=0xEF | 0xFE | 0xFF => ("END", Layout::Pattern("")),
        0xF0 => ("TEMPO", Layout::Pattern("v")),
        0xF1 => ("TEMPO_FADE", Layout::Pattern("tv")),
        0xF2 => ("ECHO_VOLUME", Layout::Pattern("v")),
        0xF3 => ("ECHO_VOLUME_FADE", Layout::Pattern("tv")),
        0xF4 => ("SONG_VOLUME", Layout::Pattern("v")),
        0xF5 => ("JUMP_ON_PASS", Layout::Pattern("va")),
        0xF6 => ("JUMP", Layout::Pattern("a")),
        0xF7 => ("ECHO_FEEDBACK", Layout::Pattern("tv")),
        0xF8 => ("ECHO_FILTER", Layout::Pattern("tv")),
        0xF9 => ("MARK", Layout::Pattern("v")),
        0xFA => ("JUMP_AT_LEVEL", Layout::Pattern("va")),
        0xFB => ("PERCUSSION", Layout::Fixed(1)),
        0xFC => ("PERCUSSION", Layout::Fixed(0)),
        0xFD => ("EXPRESSION", Layout::Pattern("v")),
        _ => return None,
    };
    Some(result)
}

fn last_of_track(kind: &str) -> bool {
    matches!(kind, "END" | "JUMP" | "EFFECT_TRACK")
}

pub const NOISE_RATES: i64 = 32; // a noise's byte from here on is a change of the rate there is

/// The driver counts 5.25 ms a step where the songs' tempos were written for 4.875, and adds 20/256 for it. The
/// fastest come out over 255 and start again from the slowest.
#[must_use]
pub fn made_up_tempo(tempo: i64) -> i64 {
    (tempo + ((tempo * 20) >> 8)) & 0xFF
}

fn value_of(kind: &str, value: i64) -> i64 {
    match kind {
        "VOLUME" | "VOLUME_FADE" => value & 0x7F,
        "PAN" | "PAN_FADE" | "EXPRESSION" => (value * 2) & 0xFF,
        "OCTAVE" => (value * SEMITONES) & 0xFF,
        "ATTACK" => value & 0x0F,
        "DECAY" | "SUSTAIN_LEVEL" => value & 7,
        "SUSTAIN_RATE" => value & 0x1F,
        "LOOP_START" => {
            if value != 0 {
                (value + 1) & 0xFF
            } else {
                0
            }
        }
        "TEMPO" | "TEMPO_FADE" => made_up_tempo(value),
        "ECHO_FILTER" => value & 3,
        "MARK" | "JUMP_AT_LEVEL" => value & 0x0F,
        _ => value,
    }
}

pub const PROGRAM: (u32, u32) = (0xC724C3, 0xC72431);
pub const PROGRAM_AT: u32 = 0x0200;
pub const EFFECT_SETS: [(u32, u32); 2] = [(0xC74309, 0xC74277), (0xC75B0B, 0xC75A79)];
pub const EFFECTS_AT: u32 = 0x2F00;
pub const FIXED_SAMPLES: (u32, u32) = (0xC740B4, 0xC74022);
pub const FIXED_SAMPLES_AT: u32 = 0x4700;
pub const FIXED_PLACES: (u32, u32) = (0xC742B7, 0xC74225);
pub const FIXED_ENVELOPES: (u32, u32) = (0xC742DD, 0xC7424B);
pub const FIXED_TUNINGS: (u32, u32) = (0xC742F3, 0xC74261);
pub const NOTE_PITCHES_AT: u32 = 0x1D6D;
pub const VIBRATO_RANGES_AT: u32 = 0x1D87;
pub const ECHO_FILTERS_AT: u32 = 0x1D93;
pub const NOTE_LENGTHS_AT: u32 = 0x1DB3;
pub const PULSE_WAVE_AT: u32 = 0x1DC2;
pub const PULSE_WAVE_BYTES: usize = 45;
pub const PULSE_WAVE_LOOP: usize = 9;
pub const PULSE_WAVE_TUNING: [u8; 2] = [0xE1, 0x00];
pub const PULSE_WAVE_ENVELOPE: [u8; 2] = [0xFF, 0xE0]; // the program itself puts these in
pub const EFFECTS_OF_A_SET: usize = 256;
pub const VIBRATO_RANGES: usize = 12;

pub const SHORT_SONGS: (u32, u32) = (0xC70A98, 0xC70A98);
pub const SONG_COUNT: (u32, u32) = (0xC70AE9, 0xC70AE9);
pub const SAMPLE_PLACES: u32 = 0xC70AEA;
pub const SAMPLE_LOOPS: u32 = 0xC70BA4;
pub const SAMPLE_TUNINGS: u32 = 0xC70C20;
pub const SAMPLE_ENVELOPES: u32 = 0xC70C9C;
pub const SONG_PLACES: (u32, u32) = (0xC70D18, 0xC70D18);
pub const SONG_SAMPLES: (u32, u32) = (0xC70E11, 0xC70E0B);
pub const SONG_SETTINGS: (u32, u32) = (0xC7241D, 0xC7238F);
pub const DRUM_KITS: (u32, u32) = (0xC71871, 0xC7182B);
pub const SAMPLES: usize = 62;
pub const FIXED_INSTRUMENTS: usize = 9;
pub const SAMPLES_OF_A_SONG: usize = 16;
pub const DRUMS: usize = 12;
pub const SONG_HEADER: u32 = 36; // where it was written for, the end, two sets of eight tracks

pub const BLOCK_BYTES: usize = 9;
pub const BLOCK_VALUES: usize = 16;
pub const MOST_PASSES: usize = 1000; // of a loop, until it comes round to where it was

fn offset(value: u32) -> CResult<usize> {
    usize::try_from(value).map_err(|_| format!("offset {value} is too big"))
}

fn block_with_length(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let length = usize::from(rom.u16(place, 1)?[0]);
    let start = place
        .checked_add(2)
        .ok_or_else(|| "block place overflow".to_owned())?;
    Ok(rom.bytes(start, length)?.to_vec())
}

fn block_with_pair(rom: &Cartridge, pair: (u32, u32)) -> CResult<Vec<u8>> {
    block_with_length(rom, rom.ver(pair.0, pair.1))
}

fn word(data: &[u8], at: usize) -> CResult<u16> {
    read_u16(data, at)
}

#[derive(Clone, Debug, Default)]
struct Operands {
    a: Option<i64>,
    v: Option<i64>,
    t: Option<i64>,
    r: Option<i64>,
    s: Option<i64>,
    e: Option<(i64, bool)>,
}

#[derive(Clone)]
struct Event {
    kind: &'static str,
    operands: Operands,
    size: usize,
}

fn kind_index(kind: &str) -> CResult<i64> {
    let index = KINDS
        .iter()
        .position(|&one| one == kind)
        .ok_or_else(|| format!("unknown sound event kind {kind}"))?;
    i64::try_from(index).map_err(|_| "sound event kind index is too big".to_owned())
}

struct Tracks {
    lengths: Vec<u8>,
    rows: Vec<[i64; 6]>,
}

struct EventMap {
    base: i64,
    numbers: HashMap<i64, i64>,
}

impl EventMap {
    fn number(&self, place: u32) -> CResult<i64> {
        let offset = (i64::from(place) - self.base) & 0xFFFF;
        self.numbers
            .get(&offset)
            .copied()
            .ok_or_else(|| format!("no sound event at place {place:04X}"))
    }
}

impl Tracks {
    /// All events, one song or set of effects after the other. The first is an end.
    fn new(lengths: Vec<u8>) -> Self {
        Self {
            lengths,
            rows: vec![[0, 3, 0, 0, 0, 0]],
        }
    }

    /// The byte's kind and operands, and how many bytes they take.
    fn event(&self, data: &[u8], at: usize) -> CResult<(&'static str, Operands, usize)> {
        let code = *data
            .get(at)
            .ok_or_else(|| format!("sound event byte {at} is missing"))?;
        if code < FIRST_COMMAND {
            let kind = if code < FIRST_TIE {
                "NOTE"
            } else if code < FIRST_REST {
                "TIE"
            } else {
                "REST"
            };
            let note_value = if kind == "NOTE" {
                i64::try_from(usize::from(code) / LENGTHS)
                    .map_err(|_| "bad note value".to_owned())?
            } else {
                0
            };
            let length_index = usize::from(code) % LENGTHS;
            let length = i64::from(
                *self
                    .lengths
                    .get(length_index)
                    .ok_or_else(|| format!("note length {length_index} is missing"))?,
            );
            let operands = Operands {
                v: Some(note_value),
                t: Some(length),
                ..Default::default()
            };
            return Ok((kind, operands, 1));
        }
        let (mut kind, layout) = command(code).ok_or_else(|| format!("sound command {code:02X}"))?;
        match layout {
            Layout::Fixed(value) => {
                let operands = Operands {
                    v: Some(value),
                    ..Default::default()
                };
                Ok((kind, operands, 1))
            }
            Layout::Pattern(pattern) => {
                let mut operands = Operands::default();
                let mut size = 1usize;
                for part in pattern.chars() {
                    let byte = *data
                        .get(at + size)
                        .ok_or_else(|| format!("sound command {code:02X} is short"))?;
                    size += 1;
                    match part {
                        'a' => {
                            let high = *data.get(at + size).ok_or_else(|| {
                                format!("sound command {code:02X} address is short")
                            })?;
                            size += 1;
                            operands.a = Some(i64::from(byte) | (i64::from(high) << 8));
                        }
                        'e' => {
                            operands.e = Some((i64::from(byte), code == 0xEA));
                        }
                        'L' => {
                            operands.v = Some(if byte == 0 {
                                0
                            } else {
                                i64::from(byte & 0x3F) + 1
                            });
                            operands.s = Some(if byte >= 0xC0 {
                                2
                            } else if byte >= 0x80 {
                                1
                            } else {
                                0
                            });
                        }
                        'v' => {
                            operands.v = Some(value_of(kind, i64::from(byte)));
                        }
                        't' => {
                            operands.t = Some(i64::from(byte));
                        }
                        'r' => {
                            operands.r = Some(i64::from(byte));
                        }
                        other => return Err(format!("unknown sound layout {other:?}")),
                    }
                }
                if kind == "NOISE_RATE"
                    && let Some(value) = operands.v
                    && value >= NOISE_RATES
                {
                    kind = "NOISE_RATE_STEP";
                    operands.v = Some(value % NOISE_RATES);
                }
                Ok((kind, operands, size))
            }
        }
    }

    /// Follows the tracks from `starts` through every jump. `base` is the place of the first byte of `data` as its
    /// own jumps count places, which start again from 0 after 0xFFFF. Gives back a function from a place to the
    /// number of its event.
    fn add(
        &mut self,
        data: &[u8],
        base: i64,
        starts: &[u32],
        effect_place: Option<&[u16]>,
    ) -> CResult<EventMap> {
        let map_offset = |place: i64| -> i64 { (place - base) & 0xFFFF };
        let mut found: BTreeMap<usize, Event> = BTreeMap::new();
        let mut to_do: Vec<i64> = starts
            .iter()
            .map(|&place| map_offset(i64::from(place)))
            .collect();
        while let Some(top) = to_do.pop() {
            let mut at = top;
            loop {
                let key = usize::try_from(at)
                    .map_err(|_| format!("sound event offset {at} is out of range"))?;
                if found.contains_key(&key) {
                    break;
                }
                let (mut kind, mut operands, size) = self.event(data, key)?;
                if let Some((effect, second)) = operands.e {
                    let address = match effect_place {
                        Some(named) => {
                            let index = effect * 2 + if second { 1 } else { 0 };
                            let index = usize::try_from(index)
                                .map_err(|_| "effect track index is negative".to_owned())?;
                            let word = *named
                                .get(index)
                                .ok_or_else(|| format!("effect track {index} is missing"))?;
                            if word >> 8 != 0 {
                                Some(i64::from(word))
                            } else {
                                None
                            }
                        }
                        None => {
                            return Err("an effect track without a table".to_owned());
                        }
                    };
                    operands.a = address;
                    if operands.a.is_none() {
                        kind = "END";
                        operands = Operands::default();
                    }
                }
                if let Some(address) = operands.a {
                    let offset = map_offset(address);
                    operands.a = Some(offset);
                    to_do.push(offset);
                }
                found.insert(key, Event {
                    kind,
                    operands,
                    size,
                });
                if last_of_track(kind) {
                    break;
                }
                at = at
                    .checked_add(i64::try_from(size).map_err(|_| "bad event size")?)
                    .ok_or_else(|| "sound event offset overflow".to_owned())?;
            }
        }
        let places: Vec<usize> = found.keys().copied().collect();
        let first_number = i64::try_from(self.rows.len()).map_err(|_| "too many sound events")?;
        let mut numbers: HashMap<i64, i64> = HashMap::new();
        for (index, at) in places.iter().enumerate() {
            let offset = i64::try_from(*at).map_err(|_| "sound event offset is too big")?;
            let number = first_number
                + i64::try_from(index).map_err(|_| "too many sound events")?;
            numbers.insert(offset, number);
        }
        for (index, at) in places.iter().enumerate() {
            let event = found
                .get(at)
                .ok_or_else(|| format!("no sound event at offset {at:04X}"))?;
            if !last_of_track(event.kind) {
                let next = places
                    .get(index + 1)
                    .ok_or_else(|| format!("two readings of the same track at offset {at:04X}"))?;
                if *next != at + event.size {
                    return Err(format!(
                        "two readings of the same track at offset {at:04X}"
                    ));
                }
            }
            let target = match event.operands.a {
                Some(offset) => *numbers
                    .get(&offset)
                    .ok_or_else(|| format!("no sound event at offset {offset:04X}"))?,
                None => 0,
            };
            self.rows.push([
                target,
                kind_index(event.kind)?,
                event.operands.v.unwrap_or(0),
                event.operands.t.unwrap_or(0),
                event.operands.r.unwrap_or(0),
                event.operands.s.unwrap_or(0),
            ]);
        }
        Ok(EventMap { base, numbers })
    }

    /// Whether an effect's track never comes to an end: it runs into a loop that is played for ever.
    fn endless(&self, mut at: i64) -> CResult<bool> {
        let mut loops: Vec<i64> = Vec::new();
        let mut seen: HashSet<i64> = HashSet::new();
        loop {
            let index = usize::try_from(at).map_err(|_| "sound event index is negative")?;
            let row = *self
                .rows
                .get(index)
                .ok_or_else(|| format!("no sound event row {at}"))?;
            let target = row[0];
            let kind_number = usize::try_from(row[1]).map_err(|_| "bad event kind index")?;
            let kind = *KINDS
                .get(kind_number)
                .ok_or_else(|| format!("no sound event kind {kind_number}"))?;
            let value = row[2];
            if kind == "END" {
                return Ok(false);
            }
            if kind == "LOOP_START" {
                if value == 0 {
                    return Ok(true);
                }
                loops.push(at);
            } else if kind == "LOOP_END" && !loops.is_empty() {
                loops.pop();
            } else if kind == "JUMP" || kind == "EFFECT_TRACK" {
                if seen.contains(&at) {
                    return Ok(true);
                }
                seen.insert(at);
                at = target;
                continue;
            }
            at += 1;
        }
    }
}

fn songs(rom: &Cartridge, tracks: &mut Tracks) -> CResult<Vec<Vec<i64>>> {
    let count = usize::from(rom.u8(rom.ver(SONG_COUNT.0, SONG_COUNT.1), 1)?[0]);
    let sample_bytes = rom.u8(
        rom.ver(SONG_SAMPLES.0, SONG_SAMPLES.1),
        count * SAMPLES_OF_A_SONG * 2,
    )?;
    let samples: Vec<u8> = sample_bytes.iter().step_by(2).copied().collect();
    let settings = rom.u8(
        rom.ver(SONG_SETTINGS.0, SONG_SETTINGS.1),
        count * 2,
    )?;
    let kits = rom.u8(
        rom.ver(DRUM_KITS.0, DRUM_KITS.1),
        count * DRUMS * 3,
    )?;
    let places = rom.u24(rom.ver(SONG_PLACES.0, SONG_PLACES.1), count)?;
    let mut rows: Vec<Vec<i64>> = Vec::with_capacity(count);
    for (n, place) in places.into_iter().enumerate() {
        let data = block_with_length(rom, place)?;
        let base = u32::from(word(&data, 0)?);
        let none = u32::from(word(&data, 2)?);
        let mut named = Vec::with_capacity(16);
        for i in 0..16 {
            named.push(u32::from(word(&data, 4 + i * 2)?));
        }
        let starts: Vec<u32> = named
            .iter()
            .copied()
            .filter(|&at| at != none)
            .collect();
        let number = tracks.add(
            &data,
            i64::from(base) - i64::from(SONG_HEADER),
            &starts,
            None,
        )?;
        let mut kit: Vec<i64> = Vec::with_capacity(DRUMS * 4);
        let kit_start = n * DRUMS * 3;
        for drum in 0..DRUMS {
            let instrument = *kits
                .get(kit_start + drum * 3)
                .ok_or_else(|| "drum kit is short".to_owned())?;
            let note = *kits
                .get(kit_start + drum * 3 + 1)
                .ok_or_else(|| "drum kit is short".to_owned())?;
            let pan = *kits
                .get(kit_start + drum * 3 + 2)
                .ok_or_else(|| "drum kit is short".to_owned())?;
            kit.push(i64::from(instrument));
            kit.push(i64::from(note));
            kit.push(i64::from((u16::from(pan) * 2) & 0xFF));
            kit.push(i64::from(pan < 0x80));
        }
        let mut row: Vec<i64> = Vec::with_capacity(82);
        for &at in &named {
            if at == none {
                row.push(i64::from(NO_TRACK));
            } else {
                row.push(number.number(at)?);
            }
        }
        let sample_start = n * SAMPLES_OF_A_SONG;
        let sample_slice = samples
            .get(sample_start..sample_start + SAMPLES_OF_A_SONG)
            .ok_or_else(|| "song samples are short".to_owned())?;
        row.extend(sample_slice.iter().map(|&value| i64::from(value)));
        row.extend(kit);
        let setting0 = *settings
            .get(n * 2)
            .ok_or_else(|| "song settings are short".to_owned())?;
        let setting1 = *settings
            .get(n * 2 + 1)
            .ok_or_else(|| "song settings are short".to_owned())?;
        row.push(i64::from(setting1));
        row.push(i64::from(setting0 & 0x0F));
        rows.push(row);
    }
    Ok(rows)
}

fn effects(rom: &Cartridge, tracks: &mut Tracks) -> CResult<Vec<Vec<i64>>> {
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for set in EFFECT_SETS {
        let data = block_with_pair(rom, set)?;
        let mut named = Vec::with_capacity(EFFECTS_OF_A_SET * 2);
        for i in 0..EFFECTS_OF_A_SET * 2 {
            named.push(word(&data, i * 2)?);
        }
        let starts: Vec<u32> = named
            .iter()
            .copied()
            .filter(|&at| at >> 8 != 0)
            .map(u32::from)
            .collect();
        let number = tracks.add(&data, i64::from(EFFECTS_AT), &starts, Some(&named))?;
        let mut starts_numbers: Vec<i64> = Vec::with_capacity(EFFECTS_OF_A_SET * 2);
        for &at in &named {
            if at >> 8 != 0 {
                starts_numbers.push(number.number(u32::from(at))?);
            } else {
                starts_numbers.push(i64::from(NO_TRACK));
            }
        }
        for pair in starts_numbers.as_chunks::<2>().0 {
            let mut endless = false;
            for &start in pair {
                if start != i64::from(NO_TRACK) && tracks.endless(start)? {
                    endless = true;
                }
            }
            rows.push(vec![pair[0], pair[1], i64::from(endless)]);
        }
    }
    Ok(rows)
}

fn clamp(value: i64) -> i64 {
    value.clamp(-32768, 32767)
}

/// The 15-bit values of whole packed blocks, from the two values before them on; and the last two.
pub fn decode(data: &[u8], mut before: i64, mut before_that: i64) -> (Vec<i64>, i64, i64) {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < data.len() {
        let head = data[at];
        let shift = u32::from(head >> 4);
        let way = u32::from((head >> 2) & 3);
        let end = (at + BLOCK_BYTES).min(data.len());
        for &byte in &data[at + 1..end] {
            for nibble_value in [byte >> 4, byte & 15] {
                let mut nibble = i64::from(nibble_value);
                nibble -= (nibble >> 3) << 4;
                let mut value = if shift <= 12 {
                    (nibble << shift) >> 1
                } else {
                    (nibble >> 3) << 11
                };
                if way == 1 {
                    value += before + ((-before) >> 4);
                } else if way == 2 {
                    value +=
                        2 * before + ((-before * 3) >> 5) - before_that + (before_that >> 4);
                } else if way == 3 {
                    value +=
                        2 * before + ((-before * 13) >> 6) - before_that + ((before_that * 3) >> 4);
                }
                let value = ((((clamp(value) << 1) & 0xFFFF) ^ 0x8000) - 0x8000) >> 1;
                out.push(value);
                before_that = before;
                before = value;
            }
        }
        at += BLOCK_BYTES;
    }
    (out, before, before_that)
}

/// An instrument's sound from its packed blocks at `at`: 16-bit values, where the loop starts in them (their number
/// for none). `loop` counts bytes.
///
/// A block is made from the two values before it, so a loop comes out differently on each pass until it has the same
/// two before it again. So all of the passes are written out, and the loop goes round where the sound itself does. A
/// sound without a loop stops as its last block begins.
pub fn sample(data: &[u8], at: usize, loop_offset: usize) -> CResult<(Vec<i64>, usize)> {
    let mut size = BLOCK_BYTES;
    loop {
        let index = at
            .checked_add(size)
            .and_then(|value| value.checked_sub(BLOCK_BYTES))
            .ok_or_else(|| "sample offset overflow".to_owned())?;
        let byte = *data
            .get(index)
            .ok_or_else(|| "sample block end is missing".to_owned())?;
        if byte & 1 != 0 {
            break;
        }
        size = size
            .checked_add(BLOCK_BYTES)
            .ok_or_else(|| "sample is too long".to_owned())?;
    }
    let last_index = at
        .checked_add(size)
        .and_then(|value| value.checked_sub(BLOCK_BYTES))
        .ok_or_else(|| "sample offset overflow".to_owned())?;
    let looped = *data
        .get(last_index)
        .ok_or_else(|| "sample block end is missing".to_owned())?
        & 2
        != 0;
    let end = at
        .checked_add(size)
        .ok_or_else(|| "sample end overflow".to_owned())?;
    let blocks = data
        .get(at..end)
        .ok_or_else(|| "sample blocks are outside the data".to_owned())?;
    let (mut values, mut before, mut before_that) = decode(blocks, 0, 0);
    if !looped {
        let keep = values.len().saturating_sub(BLOCK_VALUES);
        values.truncate(keep);
        let start = values.len();
        let doubled = values.iter().map(|value| value * 2).collect();
        return Ok((doubled, start));
    }
    let mut passes: HashMap<(i64, i64), usize> = HashMap::new();
    passes.insert((before, before_that), values.len());
    for _ in 0..MOST_PASSES {
        let tail = blocks.get(loop_offset..).unwrap_or(&[]);
        let (again, new_before, new_before_that) = decode(tail, before, before_that);
        before = new_before;
        before_that = new_before_that;
        values.extend_from_slice(&again);
        if let Some(&start) = passes.get(&(before, before_that)) {
            let doubled = values.iter().map(|value| value * 2).collect();
            return Ok((doubled, start));
        }
        passes.insert((before, before_that), values.len());
    }
    Err("a loop that does not come round".to_owned())
}

struct Instruments {
    values: Vec<i64>,
    rows: Vec<[i64; 8]>,
}

impl Instruments {
    fn new() -> Self {
        Self {
            values: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// `tuning` and `envelope` are the two bytes of each as they stand.
    fn add(
        &mut self,
        data: &[u8],
        at: usize,
        loop_offset: usize,
        tuning: &[u8],
        envelope: &[u8],
    ) -> CResult<()> {
        let (values, start) = sample(data, at, loop_offset)?;
        let tail = values.get(start..).unwrap_or(&[]);
        let mut after: Vec<i64> = tail.iter().take(3).copied().collect();
        while after.len() < 3 {
            after.push(0);
        }
        let t0 = *tuning
            .first()
            .ok_or_else(|| "instrument tuning is short".to_owned())?;
        let t1 = *tuning
            .get(1)
            .ok_or_else(|| "instrument tuning is short".to_owned())?;
        let e0 = *envelope
            .first()
            .ok_or_else(|| "instrument envelope is short".to_owned())?;
        let e1 = *envelope
            .get(1)
            .ok_or_else(|| "instrument envelope is short".to_owned())?;
        if e0 & 0x80 == 0 {
            return Err("an instrument without an envelope".to_owned());
        }
        let first = i64::try_from(self.values.len())
            .map_err(|_| "too many instrument values")?
            + 1;
        self.rows.push([
            first,
            i64::try_from(values.len()).map_err(|_| "instrument is too long")?,
            i64::try_from(start).map_err(|_| "instrument loop is too far")?,
            i64::from(t0) << 8 | i64::from(t1),
            i64::from(e0 & 15),
            i64::from((e0 >> 4) & 7),
            i64::from(e1 >> 5),
            i64::from(e1 & 31),
        ]);
        self.values.push(0);
        self.values.extend_from_slice(&values);
        self.values.extend_from_slice(&after);
        Ok(())
    }
}

/// The fixed ones, the pulse wave, then the songs' samples from number 1 on.
fn instruments(rom: &Cartridge, program: &[u8]) -> CResult<Instruments> {
    let mut made = Instruments::new();
    let fixed = block_with_pair(rom, FIXED_SAMPLES)?;
    let places = block_with_pair(rom, FIXED_PLACES)?;
    let envelopes = block_with_pair(rom, FIXED_ENVELOPES)?;
    let tunings = block_with_pair(rom, FIXED_TUNINGS)?;
    for n in 0..FIXED_INSTRUMENTS {
        let at = read_u16(&places, n * 4)?;
        let loop_at = read_u16(&places, n * 4 + 2)?;
        let sample_at = i64::from(at) - i64::from(FIXED_SAMPLES_AT);
        let loop_offset = i64::from(loop_at) - i64::from(at);
        let sample_at =
            usize::try_from(sample_at).map_err(|_| "fixed sample offset is negative".to_owned())?;
        let loop_offset = usize::try_from(loop_offset)
            .map_err(|_| "fixed sample loop offset is negative".to_owned())?;
        let tuning = tunings
            .get(n * 2..n * 2 + 2)
            .ok_or_else(|| "fixed tunings are short".to_owned())?;
        let envelope = envelopes
            .get(n * 2..n * 2 + 2)
            .ok_or_else(|| "fixed envelopes are short".to_owned())?;
        made.add(&fixed, sample_at, loop_offset, tuning, envelope)?;
    }
    let pulse_at = offset(PULSE_WAVE_AT - PROGRAM_AT)?;
    let pulse_end = pulse_at
        .checked_add(PULSE_WAVE_BYTES)
        .ok_or_else(|| "pulse wave slice overflow".to_owned())?;
    let pulse = program
        .get(pulse_at..pulse_end)
        .ok_or_else(|| "pulse wave is outside the program".to_owned())?;
    made.add(
        pulse,
        0,
        PULSE_WAVE_LOOP,
        &PULSE_WAVE_TUNING,
        &PULSE_WAVE_ENVELOPE,
    )?;
    let loops = rom.u16(SAMPLE_LOOPS, SAMPLES)?;
    let places = rom.u24(SAMPLE_PLACES, SAMPLES)?;
    for (n, place) in places.into_iter().enumerate() {
        let data = block_with_length(rom, place)?;
        let loop_offset = usize::from(
            *loops
                .get(n)
                .ok_or_else(|| "sample loop table is short".to_owned())?,
        );
        let tuning_offset = u32::try_from(n * 2).map_err(|_| "sample index is too big")?;
        let tuning = rom.bytes(SAMPLE_TUNINGS + tuning_offset, 2)?;
        let envelope = rom.bytes(SAMPLE_ENVELOPES + tuning_offset, 2)?;
        made.add(&data, 0, loop_offset, tuning, envelope)?;
    }
    Ok(made)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&["sound_events", "sound_songs", "sound_effects"]);
    let program = block_with_pair(rom, PROGRAM)?;
    let table = |at: u32, size: usize| -> CResult<&[u8]> {
        let start = at
            .checked_sub(PROGRAM_AT)
            .ok_or_else(|| format!("table address {at:04X} is before the program"))?;
        let start = offset(start)?;
        let end = start
            .checked_add(size)
            .ok_or_else(|| format!("table at {at:04X} is too long"))?;
        program
            .get(start..end)
            .ok_or_else(|| format!("table at {at:04X} is outside the program"))
    };
    // The US version has two songs more, and the others are the same: one record for both languages.
    let lengths = table(NOTE_LENGTHS_AT, LENGTHS)?.to_vec();
    let mut tracks = Tracks::new(lengths);
    let song_rows = songs(rom, &mut tracks)?;
    let effect_rows = effects(rom, &mut tracks)?;
    pack.records("sound_events", EVENT, &tracks.rows)?;
    pack.records_vec("sound_songs", SONG, &song_rows)?;
    pack.records_vec("sound_effects", EFFECT, &effect_rows)?;

    let made = instruments(rom, &program)?;
    pack.records("sound_instruments", INSTRUMENT, &made.rows)?;
    pack.numbers("sound_sample_values", "s16", &made.values)?;
    let pitches = read_u16s(table(NOTE_PITCHES_AT, 24)?)?;
    pack.numbers_u16("note_pitches", &pitches)?;
    pack.raw("vibrato_ranges", table(VIBRATO_RANGES_AT, VIBRATO_RANGES)?, 1)?;
    pack.raw("sound_echo_filters", table(ECHO_FILTERS_AT, 32)?, 8)?;
    pack.raw(
        "short_song_requests",
        rom.bytes(rom.ver(SHORT_SONGS.0, SHORT_SONGS.1), 64)?,
        4,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_matches_the_driver_rounding() {
        assert_eq!(made_up_tempo(0), 0);
        assert_eq!(made_up_tempo(120), (120 + 9) & 0xFF);
        assert_eq!(made_up_tempo(255), (255 + 19) & 0xFF);
    }

    #[test]
    fn decode_reads_simple_blocks_and_values_stay_in_range() {
        // A block with head 0 and eight literal bytes: 16 nibbles.
        let data = [0u8, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
        let (values, before, before_that) = decode(&data, 0, 0);
        assert_eq!(values.len(), 16);
        assert_eq!(values[0], 0);
        assert_eq!(values[1], 1);
        assert_eq!(values[2], 1);
        assert_eq!(before, values[15]);
        assert_eq!(before_that, values[14]);
        assert!(values.iter().all(|&value| (-32768..=32767).contains(&value)));
    }

    #[test]
    fn kind_table_has_expected_first_and_last() {
        assert_eq!(KINDS[0], "NOTE");
        assert_eq!(KINDS[3], "END");
        assert_eq!(KINDS[51], "EXPRESSION");
        assert_eq!(kind_index("END").expect("end"), 3);
        assert_eq!(command(0xC4).map(|(kind, _)| kind), Some("VOLUME"));
        assert!(command(0xC0).is_none());
    }
}

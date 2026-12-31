//! `menu_screens.py`: what the menus' screens are laid out by (src/data/menu_screens_tables.h): the lists of window
//! commands with all that they lead to, which are values from line to line, the places of the hand, the mixing of the
//! layers and the shading, and the menus' own texts.
//!
//! The lists lie in the bank of the menus' data. A command is its number and a record whose length a table has. The
//! places of tiles and of tables in the work RAM become columns, rows and kinds here.

use crate::convert::bytes::read_u16;
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const BANK: u32 = 0xFF_0000;

/// The lists, in the order of enum MenuList. A list that only one version has is empty in the other.
pub const LISTS: &[(&str, Option<u32>, Option<u32>)] = &[
    ("MAIN_CHOICES", Some(0xBD2E), Some(0xBB52)),
    ("MAIN_CHOSEN", Some(0xBD51), Some(0xBB75)),
    ("EQUIP_PANEL", Some(0xBD74), Some(0xBB98)),
    ("EQUIP_SCREEN", Some(0xBDCD), Some(0xBBF1)),
    ("EQUIP_BACK", Some(0xBDEF), Some(0xBC13)),
    ("MEMBER_WINDOW", Some(0xBE0E), Some(0xBC32)),
    ("EMPTY_WINDOW", Some(0xBE15), Some(0xBC39)),
    ("EQUIP_VALUES", Some(0xBE1C), Some(0xBC40)),
    ("EQUIP_ONE_MEMBER", Some(0xBE26), Some(0xBC4A)),
    ("EQUIP_MEMBERS", Some(0xBE5B), Some(0xBC7F)),
    ("EQUIP_PLACES", Some(0xBE6D), Some(0xBC91)),
    ("EQUIP_LIST_GLIDES", Some(0xBEA4), Some(0xBCC8)),
    ("EQUIP_PLACES_AGAIN", Some(0xBEBD), Some(0xBCE1)),
    ("EQUIP_COMPARED", Some(0xBEE2), Some(0xBD06)),
    ("EQUIP_LIST", Some(0xBEEC), Some(0xBD10)),
    ("ORDER", Some(0xBF05), Some(0xBD29)),
    ("ACTIVE_ALONE", Some(0xBF48), Some(0xBD6C)),
    ("ORDER_CHOOSE", Some(0xBF7B), Some(0xBD9F)),
    ("ORDER_WHOM", None, Some(0xBD5E)),
    ("ORDER_CANNOT", None, Some(0xBD65)),
    ("TECH_SCREEN", Some(0xBFA0), Some(0xBDC4)),
    ("TECH_CHOOSE", Some(0xBFDA), Some(0xBDFE)),
    ("TECH_MEMBER_PANEL", Some(0xC01F), Some(0xBE43)),
    ("TECH_MARKED", Some(0xC026), Some(0xBE4A)),
    ("TECH_EMPTY_PANEL", Some(0xC030), Some(0xBE54)),
    ("TECH_CLOSED", Some(0xC037), Some(0xBE5B)),
    ("TECH_CHOOSE_LAYERS", Some(0xC042), Some(0xBE66)),
    ("TECH_TARGET", Some(0xC056), Some(0xBE7A)),
    ("ITEM_PANEL", Some(0xC05D), Some(0xBE81)),
    ("ITEM_SCREEN", Some(0xC0A6), Some(0xBECA)),
    ("ITEM_FACTS", Some(0xC0D5), Some(0xBEF9)),
    ("ITEM_MEMBERS", Some(0xC0E4), Some(0xBF23)),
    ("SLOTS", Some(0xC0ED), Some(0xBF2C)),
    ("SAVE_CHOOSE", Some(0xC138), Some(0xBF77)),
    ("SLOT_NUMBERS", Some(0xC15E), Some(0xBF9D)),
    ("SLOT_MEMBER", Some(0xC168), Some(0xBFA7)),
    ("SAVE_QUESTION", Some(0xC16F), Some(0xBFAE)),
    ("QUESTION_DONE", Some(0xC191), Some(0xBFD0)),
    ("FILES", Some(0xC322), Some(0xC161)),
    ("FILES_FINISHED", Some(0xC36B), Some(0xC1AA)),
    ("FILE_DELETE", Some(0xC391), Some(0xC1DA)),
    ("FILES_WHICH", None, Some(0xC1D0)),
    ("SETTINGS_TEXTS", Some(0xC19C), Some(0xBFDB)),
    ("SETTINGS_WINDOWS", Some(0xC1B9), Some(0xBFF8)),
    ("SETTINGS_CHOOSE", Some(0xC1F6), Some(0xC035)),
    ("SHOP", Some(0xC213), Some(0xC052)),
    ("SHOP_COMMANDS", Some(0xC2B0), Some(0xC0EF)),
    ("SHOP_BUY", Some(0xC2C1), Some(0xC100)),
    ("SHOP_SELL", Some(0xC2CB), Some(0xC10A)),
    ("SHOP_MEMBERS", Some(0xC2D5), Some(0xC114)),
    ("SHOP_COUNT", Some(0xC2DE), Some(0xC11D)),
    ("SHOP_EQUIPMENT", Some(0xC309), Some(0xC148)),
    ("SHOP_COMPARED", Some(0xC318), Some(0xC157)),
    ("SHOP_FACTS_WEAPON", Some(0), None),
    ("SHOP_FACTS_ARMOUR", Some(1), None),
    ("SHOP_FACTS_HELMET", Some(2), None),
    ("SHOP_FACTS_ACCESSORY", Some(3), None),
    ("SHOP_FACTS_OTHER", Some(4), None),
    ("NAME", Some(0xC3BC), Some(0xC205)),
    ("NAME_ENTERED", Some(0xC41F), Some(0xC268)),
    ("MODE", Some(0xC429), Some(0xC272)),
];

// enum MenuCommandKind
pub const FILL: i64 = 0;
pub const COPY: i64 = 1;
pub const WINDOW: i64 = 2;
pub const FRAME: i64 = 3;
pub const INSIDE: i64 = 4;
pub const SWAP: i64 = 5;
pub const TEXT: i64 = 6;
pub const PLACE: i64 = 7;
pub const LINES: i64 = 8;
pub const KEPT: i64 = 9;
pub const KEPT_BEFORE: i64 = 10;
pub const KEPT_EDGES: i64 = 11;
pub const HANDS: i64 = 12;
pub const MIX: i64 = 13;
pub const SHADING: i64 = 14;

// enum MenuLineKind, by how the channel works and which register it feeds, with how the values lie in a run
pub const LINE_MODE: i64 = 8;
pub const LINE_MATHS_LIGHT: i64 = 13;
pub const RUNS_MOST: usize = 24;
pub const MIXED: u32 = 0x9680;

fn line_kind(d2: u8, d3: u8) -> CResult<(i64, Option<&'static str>)> {
    Ok(match (d2, d3) {
        (0x02, 0x0D) => (1, Some("<H")),
        (0x02, 0x0E) => (2, Some("<H")),
        (0x02, 0x0F) => (3, Some("<H")),
        (0x02, 0x10) => (4, Some("<H")),
        (0x42, 0x11) => (5, None),
        (0x02, 0x12) => (6, Some("<H")),
        (0x03, 0x0D) => (7, Some("<HH")),
        (0x00, 0x05) => (8, Some("<B")),
        (0x00, 0x2C) => (9, Some("<B")),
        (0x04, 0x26) => (10, Some("<BBBB")),
        (0x00, 0x29) => (11, Some("<B")),
        (0x40, 0x31) => (12, None),
        (0x01, 0x31) => (13, Some("<BB")),
        other => return Err(format!("unknown line kind {other:?}")),
    })
}

#[derive(Clone, Debug, Default)]
struct Command {
    kind: i64,
    look: i64,
    design: i64,
    how: i64,
    column: i64,
    row: i64,
    width: i64,
    height: i64,
    from_column: i64,
    from_row: i64,
    tile: i64,
    number: i64,
}

impl Command {
    fn values(&self) -> [i64; 12] {
        [
            self.kind,
            self.look,
            self.design,
            self.how,
            self.column,
            self.row,
            self.width,
            self.height,
            self.from_column,
            self.from_row,
            self.tile,
            self.number,
        ]
    }
}

struct Lists<'a> {
    rom: &'a Cartridge,
    commands: Vec<Command>,
    runs: Vec<Vec<[i64; 6]>>,
    hands: Vec<Vec<[i64; 6]>>,
    mixes: Vec<[i64; 18]>,
    shades: Vec<Vec<[i64; 2]>>,
    lengths: u32,
}

fn raw_byte(raw: &[u8], at: usize) -> CResult<u8> {
    raw.get(at)
        .copied()
        .ok_or_else(|| format!("raw byte {at} is missing"))
}

fn unpack_form(form: &str, raw: &[u8], at: usize) -> CResult<(Vec<i64>, usize)> {
    match form {
        "<H" => Ok((vec![i64::from(read_u16(raw, at)?)], 2)),
        "<HH" => Ok((
            vec![
                i64::from(read_u16(raw, at)?),
                i64::from(read_u16(raw, at + 2)?),
            ],
            4,
        )),
        "<B" => Ok((vec![i64::from(raw_byte(raw, at)?)], 1)),
        "<BB" => Ok((
            vec![i64::from(raw_byte(raw, at)?), i64::from(raw_byte(raw, at + 1)?)],
            2,
        )),
        "<BBBB" => Ok((
            vec![
                i64::from(raw_byte(raw, at)?),
                i64::from(raw_byte(raw, at + 1)?),
                i64::from(raw_byte(raw, at + 2)?),
                i64::from(raw_byte(raw, at + 3)?),
            ],
            4,
        )),
        other => Err(format!("unknown run form {other}")),
    }
}

impl<'a> Lists<'a> {
    fn new(rom: &'a Cartridge) -> Self {
        Self {
            rom,
            commands: Vec::new(),
            runs: Vec::new(),
            hands: Vec::new(),
            mixes: Vec::new(),
            shades: Vec::new(),
            lengths: BANK | rom.ver(0xBD18, 0xBB3C),
        }
    }

    fn number_runs(&mut self, what: Vec<[i64; 6]>) -> CResult<i64> {
        if let Some(pos) = self.runs.iter().position(|existing| existing == &what) {
            return i64::try_from(pos).map_err(|_| "too many runs".to_owned());
        }
        let pos = self.runs.len();
        self.runs.push(what);
        i64::try_from(pos).map_err(|_| "too many runs".to_owned())
    }

    fn number_mix(&mut self, what: [i64; 18]) -> CResult<i64> {
        if let Some(pos) = self.mixes.iter().position(|existing| existing == &what) {
            return i64::try_from(pos).map_err(|_| "too many mixes".to_owned());
        }
        let pos = self.mixes.len();
        self.mixes.push(what);
        i64::try_from(pos).map_err(|_| "too many mixes".to_owned())
    }

    fn number_shades(&mut self, what: Vec<[i64; 2]>) -> CResult<i64> {
        if let Some(pos) = self.shades.iter().position(|existing| existing == &what) {
            return i64::try_from(pos).map_err(|_| "too many shadings".to_owned());
        }
        let pos = self.shades.len();
        self.shades.push(what);
        i64::try_from(pos).map_err(|_| "too many shadings".to_owned())
    }

    /// A table of runs: so many lines, and their value. With bit 7 each line has a value of its own; where the
    /// values lie elsewhere (form None) that is one of the values of menu_line_table a line.
    fn run_list(&mut self, raw: &[u8], form: Option<&str>, kind: i64) -> CResult<i64> {
        let mut rows: Vec<[i64; 6]> = Vec::new();
        let mut at = 0usize;
        loop {
            let lines = raw_byte(raw, at)?;
            if lines == 0 {
                break;
            }
            at += 1;
            if let Some(form) = form {
                if lines & 0x80 != 0 {
                    return Err("a value for each line".to_owned());
                }
                let (mut values, size) = unpack_form(form, raw, at)?;
                at += size;
                if kind == LINE_MODE {
                    let first = *values.first().ok_or("a run has no values")?;
                    values = vec![first & 7];
                }
                if kind == LINE_MATHS_LIGHT {
                    let second = *values
                        .get(1)
                        .ok_or("a light run has no second value")?;
                    if second & 0xE0 != 0xE0 {
                        return Err("light of one colour".to_owned());
                    }
                    values[1] = second & 0x1F;
                }
                let mut entry = [0i64; 6];
                entry[0] = i64::from(lines);
                for (index, value) in values.iter().take(4).enumerate() {
                    entry[index + 2] = *value;
                }
                rows.push(entry);
            } else {
                rows.push([
                    i64::from(lines & 0x7F),
                    i64::from(lines >> 7),
                    0,
                    0,
                    0,
                    0,
                ]);
                at += 2;
            }
        }
        if rows.len() > RUNS_MOST {
            return Err("too many runs".to_owned());
        }
        self.number_runs(rows)
    }

    /// Six bytes a place: across, down, and where up, down, left and right lead. Those behind the last that anything
    /// leads to are not places: the tables were copied longer than they are.
    fn hand_places(&mut self, raw: &[u8]) -> CResult<(usize, usize)> {
        let mut rows: Vec<Vec<i64>> = Vec::new();
        let mut at = 0usize;
        while at < raw.len() {
            let end = (at + 6).min(raw.len());
            let chunk = raw
                .get(at..end)
                .ok_or_else(|| "hand place chunk is out of range".to_owned())?;
            rows.push(chunk.iter().map(|&value| i64::from(value)).collect());
            at += 6;
        }
        let mut last = 0usize;
        let mut n = 0usize;
        while n < rows.len() {
            if n > last {
                break;
            }
            for &to in rows[n].get(2..).unwrap_or(&[]) {
                last = last.max((to & 0x7F) as usize);
            }
            n += 1;
        }
        // places that nothing leads to, but that the screen begins on
        while last + 1 < rows.len() {
            let next = &rows[last + 1];
            let mut max_to = 0i64;
            for &to in next.get(2..).unwrap_or(&[]) {
                max_to = max_to.max(to & 0x7F);
            }
            let second = next.get(1).copied().unwrap_or(0);
            if max_to < rows.len() as i64 && second >= 0x17 {
                last += 1;
            } else {
                break;
            }
        }
        rows.truncate(last + 1);
        let mut full_rows: Vec<[i64; 6]> = Vec::with_capacity(rows.len());
        for row in rows {
            let array: [i64; 6] = row
                .try_into()
                .map_err(|_| "hand places are not six bytes each".to_owned())?;
            full_rows.push(array);
        }
        let first = self.hands.iter().map(Vec::len).sum();
        let places = full_rows.len();
        self.hands.push(full_rows);
        Ok((first, places))
    }

    /// The picture unit's registers from $2123 to $2132.
    fn mix(&mut self, raw: &[u8]) -> CResult<i64> {
        let mut of_layer = [0i64; 6];
        for (n, slot) in of_layer.iter_mut().enumerate() {
            let byte = raw_byte(raw, n / 2)?;
            *slot = i64::from((byte >> ((n % 2) * 4)) & 15);
        }
        let mut logic = [0i64; 6];
        for (n, slot) in logic.iter_mut().enumerate() {
            let byte = if n < 4 {
                raw_byte(raw, 7)?
            } else {
                raw_byte(raw, 8)?
            };
            let shift = if n < 4 { n * 2 } else { (n - 4) * 2 };
            *slot = i64::from((byte >> shift) & 3);
        }
        let mut usage = [0i64; 6];
        for n in 0..6 {
            let bits = of_layer[n];
            let how = logic[n];
            usage[n] = ((bits >> 1) & 1)
                | ((bits & 1) << 1)
                | (((bits >> 3) & 1) << 2)
                | (((bits >> 2) & 1) << 3)
                | (how << 4);
        }
        if raw_byte(raw, 15)? != 0xE0 || raw_byte(raw, 13)? & 0xCD != 0 {
            return Err("another mix".to_owned());
        }
        let mut values = [0i64; 18];
        values[..6].copy_from_slice(&usage);
        for n in 0..4 {
            values[6 + n] = i64::from(raw_byte(raw, 3 + n)?);
            values[10 + n] = i64::from(raw_byte(raw, 9 + n)?);
        }
        let thirteen = raw_byte(raw, 13)?;
        values[14] = i64::from((thirteen >> 4) & 3);
        values[15] = i64::from((thirteen >> 1) & 1);
        values[16] = i64::from(raw_byte(raw, 14)?);
        values[17] = 0;
        self.number_mix(values)
    }

    fn shading(&mut self, raw: &[u8]) -> CResult<i64> {
        let mut parts: Vec<[i64; 2]> = Vec::new();
        let mut at = 0usize;
        loop {
            let first = raw_byte(raw, at)?;
            if first & 0x80 != 0 {
                break;
            }
            let second = raw_byte(raw, at + 1)?;
            parts.push([i64::from(first), i64::from(second)]);
            at += 2;
        }
        self.number_shades(parts)
    }

    /// Commands 10 and 14: a table copied to where the last command said.
    fn bytes_command(
        &mut self,
        to: Option<u32>,
        channel: Option<(i64, i64, Option<&'static str>)>,
        place: u32,
    ) -> CResult<()> {
        let count = usize::from(self.rom.u8(BANK | place, 1)?[0]);
        let mut raw = self
            .rom
            .u8(BANK | (place + 1), count)?;
        raw.extend_from_slice(&[0u8; 8]);
        let row = if let Some((number, kind, form)) = channel {
            let run = self.run_list(&raw, form, kind)?;
            Command {
                kind: LINES,
                column: number,
                row: kind,
                number: run,
                ..Default::default()
            }
        } else {
            match to {
                Some(0x9380) => {
                    let hand_raw = raw
                        .get(..count)
                        .ok_or_else(|| "hand table is short".to_owned())?;
                    let (first, places) = self.hand_places(hand_raw)?;
                    Command {
                        kind: HANDS,
                        number: i64::try_from(first).map_err(|_| "too many hand places")?,
                        width: i64::try_from(places).map_err(|_| "too many hand places")?,
                        ..Default::default()
                    }
                }
                Some(MIXED) => {
                    let mix = self.mix(&raw)?;
                    Command {
                        kind: MIX,
                        number: mix,
                        ..Default::default()
                    }
                }
                Some(0x9D99) => {
                    let shades = self.shading(&raw)?;
                    Command {
                        kind: SHADING,
                        number: shades,
                        ..Default::default()
                    }
                }
                Some(0x969A) | Some(0x9710) => {
                    let marks = place == self.rom.ver(0xBB68, 0xB98C)
                        || place == self.rom.ver(0xBB76, 0xB99A);
                    let number = self.run_list(&raw, if marks { None } else { Some("<H") }, 0)?;
                    let kind = if to == Some(0x969A) {
                        KEPT
                    } else {
                        KEPT_BEFORE
                    };
                    Command {
                        kind,
                        number,
                        ..Default::default()
                    }
                }
                Some(0x9750) => {
                    let number = self.run_list(&raw, Some("<BBBB"), 0)?;
                    Command {
                        kind: KEPT_EDGES,
                        number,
                        ..Default::default()
                    }
                }
                Some(0x4E00) => return Ok(()),
                other => {
                    let text = other.map_or_else(|| "None".to_owned(), |value| format!("{value:04X}"));
                    return Err(format!("a table to {text}"));
                }
            }
        };
        self.commands.push(row);
        Ok(())
    }

    fn add(&mut self, place: u32) -> CResult<()> {
        let mut at = place;
        let mut to: Option<u32> = None;
        let mut channel: Option<(i64, i64, Option<&'static str>)> = None;
        loop {
            let command = self.rom.u8(BANK | at, 1)?[0];
            if command & 0x80 != 0 {
                return Ok(());
            }
            let size = usize::from(self.rom.u8(self.lengths + u32::from(command), 1)?[0]) + 1;
            let d = self.rom.u8(BANK | (at + 1), size)?;
            at += u32::try_from(size + 1).map_err(|_| "command is too big")?;
            let word = u32::from(raw_byte(&d, 0)?) | (u32::from(raw_byte(&d, 1)?) << 8);
            let mut row: Option<Command> = None;
            match command {
                0 => {
                    let tile =
                        u32::from(raw_byte(&d, 2)?) | (u32::from(raw_byte(&d, 3)?) << 8);
                    row = Some(Command {
                        kind: FILL,
                        number: i64::from(word / 2),
                        tile: i64::from(tile & 0x3FF),
                        look: i64::from((tile >> 8) & 0xFC),
                        ..Default::default()
                    });
                }
                2 | 16 => {
                    row = Some(Command {
                        kind: if command == 2 { COPY } else { SWAP },
                        from_column: i64::from(raw_byte(&d, 0)?),
                        from_row: i64::from(raw_byte(&d, 1)?),
                        column: i64::from(raw_byte(&d, 2)?),
                        row: i64::from(raw_byte(&d, 3)?),
                        width: i64::from(raw_byte(&d, 4)?),
                        height: i64::from(raw_byte(&d, 5)?),
                        ..Default::default()
                    });
                }
                4 | 18 | 20 => {
                    let kind = match command {
                        4 => WINDOW,
                        18 => FRAME,
                        20 => INSIDE,
                        _ => return Err(format!("bad frame command {command}")),
                    };
                    row = Some(Command {
                        kind,
                        design: i64::from(raw_byte(&d, 0)?),
                        look: i64::from(raw_byte(&d, 1)?),
                        column: i64::from(raw_byte(&d, 2)?),
                        row: i64::from(raw_byte(&d, 3)?),
                        width: i64::from(raw_byte(&d, 4)?),
                        height: i64::from(raw_byte(&d, 5)?),
                        ..Default::default()
                    });
                }
                6 => {
                    row = Some(Command {
                        kind: TEXT,
                        number: i64::from(word),
                        column: i64::from(raw_byte(&d, 2)?),
                        row: i64::from(raw_byte(&d, 3)?),
                        how: i64::from(raw_byte(&d, 4)?),
                        ..Default::default()
                    });
                }
                8 => {
                    to = Some(word);
                    channel = None;
                    if (0x2E00..0x5E00).contains(&word) {
                        row = Some(Command {
                            kind: PLACE,
                            number: i64::from((word - 0x2E00) / 2),
                            ..Default::default()
                        });
                    }
                }
                12 => {
                    let (kind, form) = line_kind(raw_byte(&d, 2)?, raw_byte(&d, 3)?)?;
                    channel = Some((i64::from((word >> 4) & 7), kind, form));
                }
                10 | 14 => {
                    self.bytes_command(to, channel, word)?;
                    channel = None;
                }
                other => return Err(format!("command {other}")),
            }
            if let Some(row) = row {
                self.commands.push(row);
            }
            if command == 12 {
                let next = self.rom.u8(BANK | at, 1)?[0];
                if next != 10 && next != 14 {
                    let line_channel = channel
                        .ok_or_else(|| "the line channel is missing".to_owned())?;
                    let number = self.run_list(&[0u8; 8], Some("<H"), 0)?;
                    self.commands.push(Command {
                        kind: LINES,
                        column: line_channel.0,
                        row: line_channel.1,
                        number,
                        ..Default::default()
                    });
                    channel = None;
                }
            }
        }
    }
}

// ---- the texts ----

pub const TEXTS: usize = 64;
pub const END: u8 = 0;
pub const NEW_LINE: u8 = 1;
pub const GO_TO: u8 = 2;
pub const NUMBER: u8 = 3;
pub const INSERT: u8 = 4;
pub const NAME: u8 = 5;
pub const PALETTE: u8 = 6;
pub const SIGN: u8 = 7;
pub const BLANKS: u8 = 8;
pub const MODE: u8 = 9;
pub const LOOK: u8 = 10;
pub const HEX: u8 = 11;
pub const BELOW: u8 = 12;

// enum MenuValue, by where the original has the value.
pub const VALUES: [u16; 37] = [
    0x9AE0, 0x9AA2, 0x9A93, 0x9ACF, 0x9A97, 0x9A99, 0x9ACD, 0x9ACE, 0x9AC6, 0x9AC7, 0x9AC8, 0x9AC9,
    0x9ACA, 0x9ACB, 0x9ACC, 0x9AA3, 0x9ABB, 0x9ABD, 0x9B1C, 0x9B1D, 0x9B1E, 0x9B1F, 0x9B20, 0x9B21,
    0x9B22, 0x9B23, 0x9B24, 0x9B25, 0x9D96, 0x2C53, 0x98C4, 0x98C0, 0x9890, 0x0D4D, 0x04CB, 0x1044,
    0x0F00,
];
pub const WEARERS: u16 = 0x9890;
pub const WEARERS_FIRST: u16 = 64;

fn values_index(word: u32) -> CResult<u8> {
    let index = VALUES
        .iter()
        .position(|&value| u32::from(value) == word)
        .ok_or_else(|| format!("no menu value {word:04X}"))?;
    u8::try_from(index).map_err(|_| "menu value index is too big".to_owned())
}

fn look_of(word: u32) -> CResult<u8> {
    let look = match word {
        0x0D4D..=0x0D57 => word - 0x0D4D,
        0x0D5D => 11,
        0x0D5E => 12,
        0x0051 => 13,
        _ => return Err(format!("no text look {word:04X}")),
    };
    u8::try_from(look).map_err(|_| "look out of range".to_owned())
}

fn push_value(out: &mut Vec<u8>, value: i64) -> CResult<()> {
    out.push(u8::try_from(value).map_err(|_| format!("text value out of range: {value}"))?);
    Ok(())
}

/// One text. What a value is comes in place of where it is, and a text within a text is written out.
pub fn text(
    rom: &Cartridge,
    bank: u32,
    mut at: u32,
    out: &mut Vec<u8>,
    inside: bool,
) -> CResult<()> {
    loop {
        let code = rom.u8((bank << 16) | at, 1)?[0];
        let d: [u8; 4] = if at < 0xFFFB {
            let data = rom.u8((bank << 16) | (at + 1), 4)?;
            data.try_into()
                .map_err(|_| "text lookahead is short".to_owned())?
        } else {
            [0; 4]
        };
        at += 1;
        let word = u32::from(d[0]) | (u32::from(d[1]) << 8);
        if code >= 16 {
            out.push(code);
        } else if code == END {
            if !inside {
                out.push(END);
            }
            return Ok(());
        } else if code == NEW_LINE {
            out.push(NEW_LINE);
        } else if code == GO_TO {
            push_value(out, i64::from(GO_TO))?;
            push_value(out, i64::from((word / 2) % 32))?;
            push_value(out, i64::from(word / 64))?;
            at += 2;
        } else if code == NUMBER {
            push_value(out, i64::from(NUMBER))?;
            push_value(out, i64::from(values_index(word)?))?;
            push_value(out, i64::from(d[2]))?;
            at += 4;
        } else if code == INSERT {
            if d[2] == 0x7E {
                out.push(INSERT);
            } else {
                text(rom, u32::from(d[2]), word, out, true)?;
            }
            at += 3;
        } else if code == NAME {
            let diff = i64::from(word) - i64::from(WEARERS);
            let wearer = diff.div_euclid(6);
            let value = if (0..7).contains(&wearer) {
                i64::from(WEARERS_FIRST) + wearer
            } else {
                i64::from(values_index(word)?)
            };
            push_value(out, i64::from(NAME))?;
            push_value(out, value)?;
            at += 2;
        } else if code == PALETTE {
            push_value(out, i64::from(PALETTE))?;
            push_value(out, i64::from(look_of(word)?))?;
            at += 2;
        } else if code == SIGN {
            out.push(SIGN);
            at += 2;
        } else if code == BLANKS || code == MODE || code == LOOK {
            push_value(out, i64::from(code))?;
            push_value(out, i64::from(d[0]))?;
            at += 1;
        } else if code == BELOW {
            push_value(out, i64::from(BELOW))?;
            push_value(out, i64::from(d[0]))?;
            let value = u32::from(d[1]) | (u32::from(d[2]) << 8);
            push_value(out, i64::from(values_index(value)?))?;
            at += 3;
        } else {
            return Err(format!("text code {code}"));
        }
    }
}

fn menu_texts(rom: &Cartridge) -> CResult<Vec<Vec<u8>>> {
    let places = rom.u16(BANK | rom.ver(0xC457, 0xC2A0), TEXTS)?;
    let mut out = Vec::with_capacity(TEXTS);
    for place in places {
        let mut one = Vec::new();
        text(rom, 0xFF, u32::from(place), &mut one, false)?;
        out.push(one);
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let mut lists = Lists::new(rom);
    let mut starts: Vec<i64> = Vec::new();
    let facts = rom.u16(rom.ver(0xC2DFC5, 0xC2E070), 5)?;
    for &(name, us, jp) in LISTS {
        starts.push(
            i64::try_from(lists.commands.len()).map_err(|_| "too many menu commands")?,
        );
        let place = if name.starts_with("SHOP_FACTS") {
            let index = usize::try_from(
                us.ok_or_else(|| format!("{name} has no shop fact number"))?,
            )
            .map_err(|_| "bad shop fact index".to_owned())?;
            let value = *facts
                .get(index)
                .ok_or_else(|| format!("{name} has no shop fact at {index}"))?;
            Some(u32::from(value))
        } else if rom.jp() {
            jp
        } else {
            us
        };
        if let Some(place) = place {
            lists.add(place)?;
        }
    }
    starts.push(
        i64::try_from(lists.commands.len()).map_err(|_| "too many menu commands")?,
    );
    pack.numbers("menu_list_starts", "u16", &starts)?;
    let commands: Vec<[i64; 12]> = lists.commands.iter().map(Command::values).collect();
    pack.records("menu_commands", "10B2H", &commands)?;

    let mut run_rows: Vec<Vec<i64>> = Vec::new();
    for runs in &lists.runs {
        let mut row: Vec<i64> = Vec::with_capacity(1 + 6 * RUNS_MOST);
        row.push(i64::try_from(runs.len()).map_err(|_| "too many runs")?);
        for run in runs {
            row.extend(run.iter().copied());
        }
        let pad = 6 * RUNS_MOST.saturating_sub(runs.len());
        row.extend(std::iter::repeat_n(0i64, pad));
        run_rows.push(row);
    }
    let run_form = format!("Bx{}", "BB4H".repeat(RUNS_MOST));
    pack.records_vec("menu_run_lists", &run_form, &run_rows)?;

    let mut hand_rows: Vec<[i64; 6]> = Vec::new();
    for places in &lists.hands {
        for place in places {
            hand_rows.push(*place);
        }
    }
    pack.records("menu_hand_places", "6B", &hand_rows)?;
    pack.records("menu_mixes", "18B", &lists.mixes)?;
    let most = 12usize;
    let mut shading_rows: Vec<Vec<i64>> = Vec::new();
    for parts in &lists.shades {
        let mut row: Vec<i64> = Vec::with_capacity(1 + 2 * most);
        row.push(i64::try_from(parts.len()).map_err(|_| "too many shading parts")?);
        for part in parts {
            row.push(part[0]);
            row.push(part[1]);
        }
        let pad = 2 * most.saturating_sub(parts.len());
        row.extend(std::iter::repeat_n(0i64, pad));
        shading_rows.push(row);
    }
    let shading_form = format!("B{}", "BB".repeat(most));
    pack.records_vec("menu_shadings", &shading_form, &shading_rows)?;
    pack.blocks("menu_texts", &menu_texts(rom)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_looks_are_found() {
        assert_eq!(values_index(0x9AE0).expect("first value"), 0);
        assert_eq!(values_index(0x0F00).expect("last value"), 36);
        assert!(values_index(0x1234).is_err());
        assert_eq!(look_of(0x0D4D).expect("first look"), 0);
        assert_eq!(look_of(0x0D57).expect("eleventh look"), 10);
        assert_eq!(look_of(0x0D5D).expect("few hp"), 11);
        assert_eq!(look_of(0x0051).expect("plain"), 13);
        assert!(look_of(0x0D58).is_err());
    }

    #[test]
    fn line_kinds_and_run_forms_parse() {
        let (kind, form) = line_kind(0x02, 0x0D).expect("line kind");
        assert_eq!(kind, 1);
        assert_eq!(form, Some("<H"));
        assert!(line_kind(0, 0).is_err());
        let raw = [0x02u8, 0x34, 0x12, 0x00];
        let (values, size) = unpack_form("<H", &raw, 1).expect("unpack");
        assert_eq!(values, vec![0x1234]);
        assert_eq!(size, 2);
        assert!(matches!(line_kind(0x42, 0x11), Ok((5, None))));
    }
}

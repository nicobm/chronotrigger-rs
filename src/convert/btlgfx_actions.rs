//! `btlgfx_actions.py`: what a battle's actions look like
//! (`src/data/btlgfx_actions_tables.h`): which script, art, colours and frames
//! each weapon, technique, item and enemy's attack has, the animation
//! scripts, the lists of frames and colours they play, and how the pictures
//! of the effect sprites are made of tiles.
//!
//! The cartridge keeps the party's scripts and all lists of frames in bank
//! CE and the enemies' scripts and all lists of colours in bank CD, each
//! found by pointers of two bytes. Here all scripts are one section: the
//! party's, the enemies', and the pieces that all of them call.

use std::collections::{BTreeMap, HashSet};

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

const PARTY_BANK: u32 = 0xCE_0000;
const PARTY_END: u32 = 0x8870;
const ENEMY_BANK: u32 = 0xCD_0000;
const ENEMY_FROM: u32 = 0x6E0C;
const ENEMY_END: u32 = 0xEE23;
const COMMON_FROM: u32 = 0xD428;
const COMMON_END: u32 = 0xDC10;
const COMMON_PIECES: usize = 78;
const NO_PLACE: u32 = 0xFFFF_FFFF;
const PARTS: usize = 16;
const LISTS: usize = 16;
const LAYOUTS: usize = 32;
const FRAMES_END: u32 = COMMON_FROM;
const COLOURS_FROM: u32 = 0xEE23;
const COLOURS_END: u32 = 0xF200;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "weapon_looks",
        "party_technique_looks",
        "item_looks",
        "enemy_technique_looks",
        "enemy_attack_looks",
        "character_attack_scripts",
        "weapon_sounds",
        "weapon_colours",
        "action_scripts",
        "action_script_heads",
        "script_common_pieces",
        "action_frames",
        "action_frame_sets",
        "action_colours",
        "action_colour_starts",
        "effect_small_colours",
        "effect_large_colours",
        "effect_pieces",
        "effect_layouts",
        "fighter_effect_colours",
    ]);

    // ---- who has which look ----
    let mut weapons = Vec::with_capacity(95 * 3);
    for n in 0..95 * 3 {
        weapons.push(rom.u8(add(0xCD_4015, n * 5)?, 5)?);
    }
    let mut techniques = Vec::with_capacity(128);
    for n in 0..128 {
        techniques.push(rom.u8(add(0xCD_45A6, n * 7)?, 7)?);
    }
    let mut items = Vec::with_capacity(32);
    for n in 0..32 {
        items.push(rom.u8(add(0xCD_5C26, n * 7)?, 7)?);
    }
    let mut enemy_techniques = Vec::with_capacity(256);
    for n in 0..256 {
        enemy_techniques.push(rom.u8(add(0xCD_5526, n * 7)?, 7)?);
    }
    let mut enemy_attacks = Vec::with_capacity(512);
    for n in 0..256 {
        for second in 0..2 {
            let mut row = rom.u8(add(0xCD_4926, second * 0x600 + n * 6)?, 6)?;
            row.push(0xFF);
            enemy_attacks.push(row);
        }
    }

    let script_tables: [(u32, u32, usize); 5] = [
        (PARTY_BANK, 0xCD_5EC6, 21),
        (PARTY_BANK, 0xCD_5EF0, 128),
        (PARTY_BANK, 0xCD_63F0, 96),
        (ENEMY_BANK, 0xCD_5FF0, 256),
        (ENEMY_BANK, 0xCD_61F0, 256),
    ];
    let mut heads: Vec<[i64; 32]> = Vec::new();
    let mut first_head: Vec<usize> = Vec::with_capacity(script_tables.len());
    for &(bank, table, count) in &script_tables {
        first_head.push(heads.len());
        for address in rom.u16(table, count)? {
            heads.push(script_head(rom, bank, u32::from(address))?);
        }
    }

    let mut frames = Frames::new(rom);
    let frame_tables = [
        rom.u16(0xCD_64B0, 95)?,
        rom.u16(0xCD_656E, 128)?,
        rom.u16(0xCD_666E, 256)?,
    ];
    let colour_tables = [
        rom.u16(0xCD_686E, 95)?,
        rom.u16(0xCD_692C, 128)?,
        rom.u16(0xCD_6C2C, 96)?,
        rom.u16(0xCD_6A2C, 256)?,
    ];
    let lookup = Lookup {
        first_head: &first_head,
        frame_tables: &frame_tables,
        colour_tables: &colour_tables,
    };
    let form = "4H3Bx";

    let weapon_rows: Vec<[i64; 7]> = weapons
        .iter()
        .map(|row| {
            let mut look_row = Vec::with_capacity(7);
            look_row.push(0);
            look_row.extend_from_slice(row);
            look_row.push(0xFF);
            lookup.look(&mut frames, &look_row, 0, 0, 0, 0)
        })
        .collect::<CResult<_>>()?;
    let weapon_rows = together(&weapon_rows, 3)?;
    pack.records_vec("weapon_looks", &form.repeat(3), &weapon_rows)?;

    let technique_rows: Vec<[i64; 7]> = techniques
        .iter()
        .map(|row| lookup.look(&mut frames, row, 1, 48, 1, 1))
        .collect::<CResult<_>>()?;
    pack.records("party_technique_looks", form, &technique_rows)?;

    let item_rows: Vec<[i64; 7]> = items
        .iter()
        .map(|row| lookup.look(&mut frames, row, 2, 48, 2, 1))
        .collect::<CResult<_>>()?;
    pack.records("item_looks", form, &item_rows)?;

    let enemy_attack_rows: Vec<[i64; 7]> = enemy_attacks
        .iter()
        .map(|row| lookup.look(&mut frames, row, 3, 48, 3, 2))
        .collect::<CResult<_>>()?;
    let enemy_attack_rows = together(&enemy_attack_rows, 2)?;
    pack.records_vec("enemy_attack_looks", &form.repeat(2), &enemy_attack_rows)?;

    let enemy_technique_rows: Vec<[i64; 7]> = enemy_techniques
        .iter()
        .map(|row| lookup.look(&mut frames, row, 4, 48, 3, 2))
        .collect::<CResult<_>>()?;
    pack.records("enemy_technique_looks", form, &enemy_technique_rows)?;

    // A weapon's script is its bearer's: character_attack_scripts.
    // A weapon has three looks, an enemy two attacks: each together is one element.
    pack.raw(
        "character_attack_scripts",
        rom.bytes(0xCD_4000, 21)?,
        7,
    )?;
    let sound_first = rom.u8(0xCD_6D4C, 95)?;
    let sound_second = rom.u8(0xCD_6DAC, 95)?;
    let sounds: Vec<[i64; 2]> = sound_first
        .iter()
        .zip(sound_second.iter())
        .map(|(&a, &b)| [i64::from(a), i64::from(b)])
        .collect();
    pack.records("weapon_sounds", "2B", &sounds)?;
    let sets = rom.u8(0xCD_6CEC, 95)?;
    let mut weapon_colours = Vec::with_capacity(sets.len() * 6);
    for number in sets {
        weapon_colours.extend_from_slice(rom.bytes(
            0xD1_4B00 + u32::from(number) * 6,
            6,
        )?);
    }
    pack.raw("weapon_colours", &weapon_colours, 6)?;

    // ---- scripts ----
    let mut scripts = Vec::new();
    scripts.extend_from_slice(rom.bytes(PARTY_BANK, PARTY_END as usize)?);
    scripts.extend_from_slice(rom.bytes(
        ENEMY_BANK + ENEMY_FROM,
        (ENEMY_END - ENEMY_FROM) as usize,
    )?);
    scripts.extend_from_slice(rom.bytes(
        PARTY_BANK + COMMON_FROM,
        (COMMON_END - COMMON_FROM) as usize,
    )?);
    pack.raw("action_scripts", &scripts, 1)?;
    pack.records("action_script_heads", "32I", &heads)?;
    let common_addresses = rom.u16(PARTY_BANK, COMMON_PIECES)?;
    let common_pieces: Vec<i64> = common_addresses
        .into_iter()
        .map(|address| i64::from(place_in_scripts(PARTY_BANK, u32::from(address))))
        .collect();
    pack.numbers("script_common_pieces", "u32", &common_pieces)?;
    pack.records("action_frames", "B2b3B", &frames.rows)?;
    pack.records_vec("action_frame_sets", "16I16B", &frames.sets)?;

    // ---- colours ----
    let steps = rom.u8(
        ENEMY_BANK + COLOURS_FROM,
        (COLOURS_END - COLOURS_FROM) as usize,
    )?;
    let colour_rows: Vec<[i64; 4]> = steps
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            [
                i64::from(pair[0]),
                i64::from((pair[1] & 3) * 4),
                i64::from(pair[1] >> 7),
                0,
            ]
        })
        .collect();
    pack.records("action_colours", "4B", &colour_rows)?;
    pack.raw("effect_small_colours", rom.bytes(0xD1_4100, 768)?, 6)?;
    pack.raw("effect_large_colours", rom.bytes(0xD1_4400, 1792)?, 14)?;
    pack.raw("fighter_effect_colours", rom.bytes(0xD1_4D90, 768)?, 24)?;

    // ---- layouts ----
    let mut used: HashSet<u32> = HashSet::new();
    for row in &weapons {
        used.insert(u32::from(
            *row.get(2).ok_or_else(|| "short weapon look".to_owned())?,
        ));
    }
    for row in techniques
        .iter()
        .chain(items.iter())
        .chain(enemy_techniques.iter())
        .chain(enemy_attacks.iter())
    {
        let layout = *row.get(3).ok_or_else(|| "short action look".to_owned())?;
        used.insert(48 + u32::from(layout));
    }
    let mut pointers = rom.u16(0xD1_0000, 48)?;
    pointers.extend(rom.u16(0xD1_0060, 256)?);
    let single = rom.u8(0xD1_50A2, 96)?;
    let mut pieces: Vec<[i64; 7]> = Vec::new();
    let mut layouts: Vec<[i64; 2]> = Vec::new();
    // First the single sprites that every action has.
    for number in 0..16usize {
        layouts.push([
            i64::try_from(pieces.len()).map_err(|_| "too many effect pieces")?,
            1,
        ]);
        let tile = *single
            .get(number * 6)
            .ok_or_else(|| "short single effect sprite".to_owned())?;
        let marks = *single
            .get(number * 6 + 1)
            .ok_or_else(|| "short single effect sprite".to_owned())?;
        pieces.push(piece(0, 0, i64::from(tile), i64::from(marks)));
    }
    for (number, pointer) in pointers.iter().enumerate() {
        let found = if used.contains(&u32::try_from(number).map_err(|_| "layout number")?) {
            let place = add(0xD1_0000, usize::from(*pointer))?;
            layout_pieces(rom, &rom.unpack(place)?)?
        } else {
            Vec::new()
        };
        for index in 0..LAYOUTS {
            let own: &[[i64; 7]] = found.get(index).map_or(&[], Vec::as_slice);
            layouts.push([
                i64::try_from(pieces.len()).map_err(|_| "too many effect pieces")?,
                i64::try_from(own.len()).map_err(|_| "too many effect pieces")?,
            ]);
            pieces.extend_from_slice(own);
        }
    }
    pack.records("effect_pieces", "2BH4B", &pieces)?;
    pack.records("effect_layouts", "2H", &layouts)?;
    Ok(())
}

fn add(base: u32, offset: usize) -> CResult<u32> {
    let offset = u32::try_from(offset).map_err(|_| "offset too large".to_owned())?;
    base.checked_add(offset)
        .ok_or_else(|| "cartridge address overflow".to_owned())
}

/// Where a pointer of a script leads to in the section of all scripts.
pub fn place_in_scripts(bank: u32, address: u32) -> u32 {
    if bank == PARTY_BANK {
        if (COMMON_FROM..COMMON_END).contains(&address) {
            return PARTY_END + ENEMY_END - ENEMY_FROM + address - COMMON_FROM;
        }
        return if address < PARTY_END { address } else { NO_PLACE };
    }
    if (ENEMY_FROM..ENEMY_END).contains(&address) {
        return PARTY_END + address - ENEMY_FROM;
    }
    NO_PLACE
}

/// For both sets of parts of a script the place each part begins at. The
/// script has two words of bits, high byte first, the first part the highest,
/// and then a pointer for each bit that is set.
fn script_head(rom: &Cartridge, bank: u32, address: u32) -> CResult<[i64; 32]> {
    if place_in_scripts(bank, address) == NO_PLACE {
        return Ok([i64::from(NO_PLACE); 32]);
    }
    let header_place = bank
        .checked_add(address)
        .ok_or_else(|| "script header address overflow".to_owned())?;
    let header = rom.u8(header_place, 4)?;
    let [high, low, second_high, second_low] = <[u8; 4]>::try_from(header.as_slice())
        .map_err(|_| "short script header".to_owned())?;
    let mut at = address
        .checked_add(4)
        .ok_or_else(|| "script header address overflow".to_owned())?;
    let mut places = [i64::from(NO_PLACE); 2 * PARTS];
    let mut index = 0usize;
    for bits in [
        u16::from(high) << 8 | u16::from(low),
        u16::from(second_high) << 8 | u16::from(second_low),
    ] {
        for part in 0..PARTS {
            if bits & (0x8000u16 >> part) != 0 {
                let pointer_place = bank
                    .checked_add(at)
                    .ok_or_else(|| "script pointer address overflow".to_owned())?;
                let pointer = rom.u16(pointer_place, 1)?;
                let pointer = *pointer
                    .first()
                    .ok_or_else(|| "short script pointer".to_owned())?;
                places[index] = i64::from(place_in_scripts(bank, u32::from(pointer)));
                at = at
                    .checked_add(2)
                    .ok_or_else(|| "script pointer address overflow".to_owned())?;
            }
            index += 1;
        }
    }
    Ok(places)
}

struct Frames<'a> {
    rom: &'a Cartridge,
    rows: Vec<[i64; 6]>,
    sets: Vec<Vec<i64>>,
    numbers: BTreeMap<u32, usize>,
}

impl<'a> Frames<'a> {
    fn new(rom: &'a Cartridge) -> Self {
        Self {
            rom,
            rows: Vec::new(),
            sets: Vec::new(),
            numbers: BTreeMap::new(),
        }
    }

    fn number(&mut self, address: u32) -> CResult<usize> {
        let key = if (PARTY_END..FRAMES_END).contains(&address) {
            address
        } else {
            0
        };
        if let Some(found) = self.numbers.get(&key) {
            return Ok(*found);
        }
        let number = self.sets.len();
        let built = if key != 0 {
            self.build(key)?
        } else {
            vec![0i64; 2 * LISTS]
        };
        self.numbers.insert(key, number);
        self.sets.push(built);
        Ok(number)
    }

    fn build(&mut self, mut at: u32) -> CResult<Vec<i64>> {
        let mut lists = vec![i64::try_from(self.rows.len()).map_err(|_| "too many frames")?];
        let mut middles = vec![0i64; LISTS];
        let mut steps = 0i64;
        loop {
            let place = PARTY_BANK
                .checked_add(at)
                .ok_or_else(|| "frame address overflow".to_owned())?;
            let data = self.rom.u8(place, 4)?;
            let [picture, x_byte, y_byte, time] = <[u8; 4]>::try_from(data.as_slice())
                .map_err(|_| "short frame".to_owned())?;
            let x = if x_byte & 0x80 != 0 {
                i64::from(x_byte) - 256
            } else {
                i64::from(x_byte)
            };
            let y = if y_byte & 0x80 != 0 {
                i64::from(y_byte) - 256
            } else {
                i64::from(y_byte)
            };
            self.rows.push([
                i64::from(picture & 0x1F),
                x,
                y,
                i64::from(time & 0x7F),
                i64::from(time >> 7),
                i64::from(picture & 0xE0),
            ]);
            at = at
                .checked_add(4)
                .ok_or_else(|| "frame address overflow".to_owned())?;
            steps += 1;
            if picture & 0xE0 == 0 {
                continue;
            }
            if picture & 0x80 == 0 && picture & 0x40 != 0 {
                let index = lists.len().saturating_sub(1);
                if let Some(middle) = middles.get_mut(index) {
                    *middle = steps;
                }
                steps = 0;
                continue;
            }
            if picture & 0x80 == 0 {
                let index = lists.len().saturating_sub(1);
                if let Some(middle) = middles.get_mut(index) {
                    *middle = 0;
                }
            }
            steps = 0;
            if lists.len() == LISTS {
                let mut out = lists;
                out.extend(middles);
                return Ok(out);
            }
            lists.push(i64::try_from(self.rows.len()).map_err(|_| "too many frames")?);
        }
    }
}

fn layout_pieces(_rom: &Cartridge, data: &[u8]) -> CResult<Vec<Vec<[i64; 7]>>> {
    let mut data = data.to_vec();
    data.extend_from_slice(&[0, 0]);
    let mut layouts = Vec::new();
    let mut at = 0usize;
    while layouts.len() < LAYOUTS {
        let header = *data
            .get(at)
            .ok_or_else(|| "layout data ended early".to_owned())?;
        if header == 0 {
            break;
        }
        let rows = usize::from(header & 0x0F);
        let masks_start = at + 1;
        let masks_end = masks_start
            .checked_add(rows)
            .ok_or_else(|| "layout mask overflow".to_owned())?;
        let masks = data
            .get(masks_start..masks_end)
            .ok_or_else(|| "layout masks ended early".to_owned())?
            .to_vec();
        at = masks_end;
        let mut pieces = Vec::new();
        for (row, mask) in masks.iter().enumerate() {
            for column in 0..8usize {
                if mask & (0x80u8 >> column) == 0 {
                    continue;
                }
                let tile = *data
                    .get(at)
                    .ok_or_else(|| "layout piece ended early".to_owned())?;
                let marks = *data
                    .get(at + 1)
                    .ok_or_else(|| "layout piece ended early".to_owned())?;
                pieces.push(piece(
                    i64::try_from(column * 16).map_err(|_| "layout coordinate")?,
                    i64::try_from(row * 16).map_err(|_| "layout coordinate")?,
                    i64::from(tile),
                    i64::from(marks),
                ));
                at += 2;
            }
        }
        layouts.push(pieces);
        at += 2;
    }
    Ok(layouts)
}

fn piece(x: i64, y: i64, tile: i64, marks: i64) -> [i64; 7] {
    [
        x,
        y,
        tile | ((marks & 1) << 8),
        (marks >> 1) & 7,
        (marks >> 4) & 3,
        (marks >> 6) & 1,
        marks >> 7,
    ]
}

fn together<const N: usize>(rows: &[[i64; N]], count: usize) -> CResult<Vec<Vec<i64>>> {
    if count == 0 {
        return Err("together: group size must be positive".to_owned());
    }
    let mut out = Vec::new();
    for chunk in rows.chunks(count) {
        if chunk.len() != count {
            return Err("together: incomplete last group".to_owned());
        }
        let mut row = Vec::with_capacity(N * count);
        for one in chunk {
            row.extend_from_slice(one);
        }
        out.push(row);
    }
    Ok(out)
}

struct Lookup<'a> {
    first_head: &'a [usize],
    frame_tables: &'a [Vec<u16>],
    colour_tables: &'a [Vec<u16>],
}

impl Lookup<'_> {
    fn colours_at(&self, table: usize, number: u16) -> CResult<i64> {
        let address = *self
            .colour_tables
            .get(table)
            .and_then(|rows| rows.get(usize::from(number)))
            .ok_or_else(|| format!("no colour table {table} entry {number}"))?;
        let address = u32::from(address);
        if (COLOURS_FROM..COLOURS_END).contains(&address) {
            Ok(i64::from((address - COLOURS_FROM) / 2))
        } else {
            Ok(0)
        }
    }

    fn look(
        &self,
        frames: &mut Frames<'_>,
        row: &[u8],
        script_table: usize,
        layouts_from: i64,
        colours: usize,
        frame_table: usize,
    ) -> CResult<[i64; 7]> {
        let [script, pictures, pictures_2, layouts, colour, frame, layer_effect] =
            <[u8; 7]>::try_from(row).map_err(|_| format!("look row has {} fields", row.len()))?;
        let head = *self
            .first_head
            .get(script_table)
            .ok_or_else(|| format!("no script table {script_table}"))?;
        let first = i64::try_from(head).map_err(|_| "script head too large")? + i64::from(script);
        let layout_number = layouts_from + i64::from(layouts);
        let colour = self.colours_at(colours, u16::from(colour))?;
        let address = *self
            .frame_tables
            .get(frame_table)
            .and_then(|rows| rows.get(usize::from(frame)))
            .ok_or_else(|| format!("no frame table {frame_table} entry {frame}"))?;
        let frame_number = frames.number(u32::from(address))?;
        let frame_number = i64::try_from(frame_number).map_err(|_| "frame number too large")?;
        Ok([
            first,
            layout_number,
            colour,
            frame_number,
            i64::from(pictures),
            i64::from(pictures_2),
            i64::from(layer_effect),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_in_scripts_maps_banks_and_common_pieces() {
        assert_eq!(place_in_scripts(PARTY_BANK, 0x1234), 0x1234);
        assert_eq!(place_in_scripts(PARTY_BANK, PARTY_END), NO_PLACE);
        assert_eq!(place_in_scripts(PARTY_BANK, COMMON_FROM), 0x10887);
        assert_eq!(place_in_scripts(PARTY_BANK, COMMON_END), NO_PLACE);
        assert_eq!(place_in_scripts(ENEMY_BANK, ENEMY_FROM), PARTY_END);
        assert_eq!(place_in_scripts(ENEMY_BANK, ENEMY_END), NO_PLACE);
    }

    #[test]
    fn piece_and_together_pack_fields() {
        assert_eq!(
            piece(16, 32, 0xAB, 0xFD),
            [16, 32, 0x1AB, 6, 3, 1, 1]
        );
        let rows = [[1i64, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12]];
        assert_eq!(
            together(&rows, 2).expect("together"),
            vec![
                vec![1, 2, 3, 4, 5, 6],
                vec![7, 8, 9, 10, 11, 12]
            ]
        );
        assert!(together(&rows[..3], 2).is_err());
    }
}

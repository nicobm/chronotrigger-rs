//! `shell.py`: what the program round the game shows of it (src/data/shell_tables.h): the touch controls' pictures and
//! the letters of a lock, and the names that the game itself gives. The controls' windows and words are
//! drawn with what the pause screen has (pause.py).
//!
//! A picture is cut to its dots, with the place of its first dot from the point it stands on, a palette and a byte a dot.
//! They are all here together because the controls are over every part of the game at once and may not wait for one to load
//! its art.

use std::collections::{BTreeMap, HashMap};

use crate::convert::bytes::{read_u16, read_u16s};
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::tiles;
use crate::convert::text::glyphs;
use crate::convert::CResult;

pub const TILE: usize = 64; // bytes of a tile, a dot each
pub const MEMBERS: usize = 7;
pub const FACES: usize = 8; // the last face is the Epoch's
pub const ERAS: usize = 8;

// Animations of the seven, by their lists (figure_movements_table).
pub const RUNNING: usize = 6;
pub const DANCES: [usize; 4] = [0x1B, 0x15, 0x1A, 0x09]; // what the buttons X, Y, L and R do in the dance of old, by its script
pub const TENT: u32 = 0x1B2;
pub const TENT_DEEDS: [usize; 4] = [4, 3, 6, 5]; // Norstein Bekkler's: which function of a member's object has the pose for the
// left arm, the right one, the laugh and the start
pub const SET_POSE: u8 = 0xAC;
pub const UP: i64 = 0;
pub const DOWN: i64 = 1;
pub const LEFT: i64 = 2;
pub const RIGHT: i64 = 3;

fn signed(byte: u8) -> i64 {
    if byte > 127 {
        i64::from(byte) - 256
    } else {
        i64::from(byte)
    }
}

/// One block: wide, high, the first dot from the point it stands on, the 16 colours, the dots; `dots` is
/// {(x, y): colour}. An even number of bytes, so that the next one's colours stand well.
fn picture(dots: &BTreeMap<(i64, i64), u8>, colours: &[u16]) -> CResult<Vec<u8>> {
    if colours.len() != 16 {
        return Err(format!("a picture has {} colours, not 16", colours.len()));
    }
    if dots.is_empty() {
        return Err("a picture has no dots".to_owned());
    }
    let mut left = i64::MAX;
    let mut right = i64::MIN;
    let mut top = i64::MAX;
    let mut bottom = i64::MIN;
    for &(x, y) in dots.keys() {
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y);
    }
    let wide = right
        .checked_sub(left)
        .and_then(|value| value.checked_add(1))
        .ok_or_else(|| "picture width overflow".to_owned())?;
    let high = bottom
        .checked_sub(top)
        .and_then(|value| value.checked_add(1))
        .ok_or_else(|| "picture height overflow".to_owned())?;
    let wide_u8 = u8::try_from(wide).map_err(|_| format!("picture width {wide} is too big"))?;
    let high_u8 = u8::try_from(high).map_err(|_| format!("picture height {high} is too big"))?;
    let left_signed =
        i8::try_from(left).map_err(|_| format!("picture left {left} is too far"))?;
    let top_signed = i8::try_from(top).map_err(|_| format!("picture top {top} is too far"))?;
    let wide_usize = usize::try_from(wide).map_err(|_| "picture width is negative")?;
    let high_usize = usize::try_from(high).map_err(|_| "picture height is negative")?;
    let size = wide_usize
        .checked_mul(high_usize)
        .ok_or_else(|| "picture size overflow".to_owned())?;
    let mut rows = vec![0u8; size];
    for (&(x, y), &dot) in dots {
        let dx = usize::try_from(x - left).map_err(|_| "picture dot x is off the picture")?;
        let dy = usize::try_from(y - top).map_err(|_| "picture dot y is off the picture")?;
        let index = dy
            .checked_mul(wide_usize)
            .and_then(|value| value.checked_add(dx))
            .ok_or_else(|| "picture dot index overflow".to_owned())?;
        let slot = rows
            .get_mut(index)
            .ok_or_else(|| "picture dot is outside the picture".to_owned())?;
        *slot = dot;
    }
    let mut out = Vec::with_capacity(36 + rows.len() + 1);
    out.push(wide_u8);
    out.push(high_u8);
    out.push(left_signed as u8);
    out.push(top_signed as u8);
    for colour in colours {
        out.extend_from_slice(&colour.to_le_bytes());
    }
    out.extend_from_slice(&rows);
    if rows.len() % 2 != 0 {
        out.push(0);
    }
    Ok(out)
}

fn put(
    dots: &mut BTreeMap<(i64, i64), u8>,
    x: i64,
    y: i64,
    tile: &[u8],
    hflip: bool,
    vflip: bool,
) {
    for (i, &dot) in tile.iter().enumerate() {
        if dot != 0 {
            let across = (i % 8) as i64;
            let down = (i / 8) as i64;
            let px = x + if hflip { 7 - across } else { across };
            let py = y + if vflip { 7 - down } else { down };
            dots.insert((px, py), dot);
        }
    }
}

fn tile_of(sheet: &[u8], n: usize) -> CResult<&[u8]> {
    let start = n
        .checked_mul(TILE)
        .ok_or_else(|| "tile index overflow".to_owned())?;
    let end = start
        .checked_add(TILE)
        .ok_or_else(|| "tile index overflow".to_owned())?;
    sheet
        .get(start..end)
        .ok_or_else(|| format!("tile {n} is outside the sheet"))
}

// ---- the menus' ----

/// Two tiles by two, whose colours are the last four of a palette.
fn menu_sprite(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let mut data = rom.bytes(place, 0x40)?.to_vec();
    data.extend(rom.bytes(place + 0x40, 0x40)?);
    let sheet = tiles(&data, 4)?;
    let mut dots = BTreeMap::new();
    for part in 0..4usize {
        let tile = tile_of(&sheet, part)?;
        let masked: Vec<u8> = tile.iter().map(|dot| dot & 3).collect();
        put(
            &mut dots,
            ((part % 2) * 8) as i64,
            ((part / 2) * 8) as i64,
            &masked,
            false,
            false,
        );
    }
    let mut colours = rom.u16(0xFF9DF0 + 2 * 12, 4)?;
    colours.extend([0u16; 12]);
    picture(&dots, &colours)
}

/// The lit picture of one of the main menu's six choices, by the row it stands in there.
fn choice(rom: &Cartridge, number: u32) -> CResult<Vec<u8>> {
    let icons = tiles(rom.bytes(0xFFDBE4, 0x95 * 24)?, 3)?;
    let mut dots = BTreeMap::new();
    for part in 0..4u32 {
        let index = 64 + (part / 2) * 12 + 2 * number + part % 2;
        put(
            &mut dots,
            i64::from((part % 2) * 8),
            i64::from((part / 2) * 8),
            tile_of(&icons, index as usize)?,
            false,
            false,
        );
    }
    let mut colours = rom.u16(0xFFCC24 + 16 * number, 8)?;
    colours.extend([0u16; 8]);
    picture(&dots, &colours)
}

/// Six tiles by six. That of the Epoch lies apart.
fn face(rom: &Cartridge, number: usize) -> CResult<Vec<u8>> {
    let first = if number < MEMBERS {
        let number = u32::try_from(number).map_err(|_| "face number is too big")?;
        0xFF0000u32
            .checked_add(
                number
                    .checked_mul(36 * 32)
                    .ok_or_else(|| "face address overflow".to_owned())?,
            )
            .ok_or_else(|| "face address overflow".to_owned())?
    } else {
        0xFFEB88
    };
    let sheet = tiles(rom.bytes(first, 36 * 32)?, 4)?;
    let mut dots = BTreeMap::new();
    for y in 0..48usize {
        for x in 0..48usize {
            let index = (y / 8 * 6 + x / 8) * TILE + (y % 8) * 8 + (x % 8);
            let colour = *sheet
                .get(index)
                .ok_or_else(|| "face dot is outside the sheet".to_owned())?;
            dots.insert((x as i64, y as i64), colour);
        }
    }
    let places = rom.u16(0xFFCE78, FACES)?;
    let place = *places
        .get(number)
        .ok_or_else(|| format!("no face {number}"))?;
    let colours = rom.u16(0xFF0000 + u32::from(place), 16)?;
    picture(&dots, &colours)
}

// ---- figures ----

struct Figure<'a> {
    rom: &'a Cartridge,
    art: Vec<u8>,
    layouts: u32,
    sprites: usize,
    colours: Vec<u16>,
    moves: Vec<u8>,
    way_bytes: usize,
}

impl<'a> Figure<'a> {
    fn new(rom: &'a Cartridge, record: u32, packed: bool) -> CResult<Self> {
        let fields = rom.u8(record, 5)?;
        let art = fields[0];
        let layouts = fields[1];
        let colours = fields[2];
        let moves = fields[3];
        let size = fields[4];
        let place = rom.u24(0xE42000 + 3 * u32::from(art), 1)?[0];
        let art = if packed {
            rom.unpack(place)?
        } else {
            let low = usize::try_from(place & 0xFFFF)
                .map_err(|_| "figure art low address is too big".to_owned())?;
            let length = 0x10000usize
                .checked_sub(low)
                .ok_or_else(|| "figure art length overflow".to_owned())?;
            rom.bytes(place, length)?.to_vec()
        };
        let layouts = rom.u24(0xE42300 + 3 * u32::from(layouts), 1)?[0];
        let sprites = match size & 3 {
            0 => 4,
            1 => 8,
            2 => 12,
            other => return Err(format!("figure sprite size {other} is not known")),
        };
        let mut palette = vec![0u16];
        palette.extend(rom.u16(0xE40000 + 24 * u32::from(colours), 12)?);
        palette.extend([0u16, 0, 0x7FFF]);
        let pair = rom.u16(0xE42600 + 2 * u32::from(moves), 2)?;
        let first = pair[0];
        let end = pair[1];
        if end < first {
            return Err(format!("figure moves end {end} is before {first}"));
        }
        let span = usize::from(end - first);
        let move_bytes = rom.u8(0xE40000 + u32::from(first), span)?;
        Ok(Self {
            rom,
            art,
            layouts,
            sprites,
            colours: palette,
            moves: move_bytes,
            way_bytes: span / 4,
        })
    }

    /// Its poses up to the end of the list.
    fn animation(&self, way: usize, number: usize) -> CResult<Vec<u8>> {
        let at = way
            .checked_mul(self.way_bytes)
            .and_then(|value| value.checked_add(number * 4))
            .ok_or_else(|| "animation offset overflow".to_owned())?;
        if at > self.moves.len() {
            return Err("animation starts past its moves".to_owned());
        }
        let end = self
            .moves
            .iter()
            .skip(at)
            .position(|&byte| byte == 0xFF)
            .map(|offset| at + offset)
            .ok_or_else(|| "an animation has no end".to_owned())?;
        Ok(self
            .moves
            .get(at..end)
            .ok_or_else(|| "animation slice is out of range".to_owned())?
            .to_vec())
    }

    /// Sprites of two tiles by two: the upper halves of four, then their lower ones; behind all their places.
    fn pose(&self, number: usize) -> CResult<Vec<u8>> {
        let skip = number
            .checked_mul(self.sprites)
            .and_then(|value| value.checked_mul(10))
            .ok_or_else(|| "pose offset overflow".to_owned())?;
        let at = self
            .layouts
            .checked_add(u32::try_from(skip).map_err(|_| "pose offset is too big")?)
            .ok_or_else(|| "pose address overflow".to_owned())?;
        let words = self.rom.u16(at, self.sprites * 4)?;
        let places_at = at
            .checked_add(u32::try_from(self.sprites * 8).map_err(|_| "pose offset is too big")?)
            .ok_or_else(|| "pose address overflow".to_owned())?;
        let places = self.rom.u8(places_at, self.sprites * 2)?;
        let mut dots = BTreeMap::new();
        for sprite in 0..self.sprites {
            for part in 0..4usize {
                let word_index =
                    (sprite / 4) * 16 + (part / 2) * 8 + (sprite % 4) * 2 + (part % 2);
                let word = *words
                    .get(word_index)
                    .ok_or_else(|| "pose word is missing".to_owned())?;
                let art_start = usize::from(word & 0x3FF) * 32;
                if let Some(art) = self.art.get(art_start..art_start + 32) {
                    let dots_tile = tiles(art, 4)?;
                    let place_x = signed(
                        *places
                            .get(sprite * 2)
                            .ok_or_else(|| "pose place is missing".to_owned())?,
                    );
                    let place_y = signed(
                        *places
                            .get(sprite * 2 + 1)
                            .ok_or_else(|| "pose place is missing".to_owned())?,
                    );
                    let x = place_x + ((part % 2) as i64) * 8;
                    let y = place_y + ((part / 2) as i64) * 8;
                    put(
                        &mut dots,
                        x,
                        y,
                        &dots_tile,
                        word & 0x4000 != 0,
                        false,
                    );
                }
            }
        }
        picture(&dots, &self.colours)
    }
}

/// The poses that the clone of a member takes when it is told to, by the place's script: its objects 1 to 7.
fn tent_poses(rom: &Cartridge, number: usize) -> CResult<Vec<u8>> {
    let script = event_script(rom, TENT)?;
    let mut poses = Vec::with_capacity(TENT_DEEDS.len());
    for deed in TENT_DEEDS {
        let offset = (number + 1) * 32 + deed * 2;
        let at = usize::from(read_u16(&script, offset)?);
        let command = *script
            .get(at)
            .ok_or_else(|| format!("object {} of the tent has no pose", number + 1))?;
        if command != SET_POSE {
            return Err(format!("object {} of the tent has no pose", number + 1));
        }
        let pose = *script
            .get(at + 1)
            .ok_or_else(|| format!("object {} of the tent has no pose", number + 1))?;
        poses.push(pose);
    }
    Ok(poses)
}

/// Behind the number of its objects.
fn event_script(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let number = rom.u16(0xF60008 + 14 * place, 1)?[0];
    let table = rom.ver(0xFCF9F0u32, 0xF6A000u32);
    let packed_at = table
        .checked_add(3 * u32::from(number))
        .ok_or_else(|| "script table address overflow".to_owned())?;
    let packed_place = rom.u24(packed_at, 1)?[0];
    let data = rom.unpack(packed_place)?;
    Ok(data.get(1..).unwrap_or(&[]).to_vec())
}

/// As enum MemberPicture has them.
fn member_pictures(rom: &Cartridge, number: u32, tent: &[u8]) -> CResult<Vec<Vec<u8>>> {
    let record = 0xE4F000u32
        .checked_add(5u32.checked_mul(number).ok_or("member number is too big")?)
        .ok_or("member record overflow")?;
    let figure = Figure::new(rom, record, false)?;
    let run = figure.animation(RIGHT as usize, RUNNING)?;
    let run: Vec<u8> = if run.len() == 4 {
        run
    } else {
        let mut out = Vec::with_capacity(4);
        for index in [0usize, 1, 3, 4] {
            out.push(
                *run.get(index)
                    .ok_or_else(|| "member run animation is short".to_owned())?,
            );
        }
        out
    };
    let down = figure.animation(DOWN as usize, 0)?;
    let mut poses: Vec<u8> = vec![*down
        .first()
        .ok_or_else(|| "member down animation is empty".to_owned())?];
    poses.extend_from_slice(&run);
    for dance in DANCES {
        let steps = figure.animation(DOWN as usize, dance)?;
        let first = *steps
            .first()
            .ok_or_else(|| "member dance animation is empty".to_owned())?;
        let second = *steps
            .get(1 % steps.len())
            .ok_or_else(|| "member dance animation is short".to_owned())?;
        poses.push(first);
        poses.push(second);
    }
    poses.extend_from_slice(tent);
    let mut pictures = Vec::with_capacity(poses.len());
    for pose in poses {
        pictures.push(figure.pose(usize::from(pose))?);
    }
    Ok(pictures)
}

// ---- a chest ----

pub const CHEST_PLACE: u32 = 0x2F;
pub const CHEST_SHUT: usize = 0x1E0; // a wooden one, and the number of its tile on the map

fn block(rom: &Cartridge, table: u32, number: u32) -> CResult<Vec<u8>> {
    let at = table
        .checked_add(
            number
                .checked_mul(3)
                .ok_or_else(|| "block table index overflow".to_owned())?,
        )
        .ok_or_else(|| "block table address overflow".to_owned())?;
    let place = rom.u24(at, 1)?[0];
    rom.unpack(place)
}

/// A map's tile of 16 dots: four small ones out of the place's sheets, which lie from tile 256 on.
fn chest(rom: &Cartridge) -> CResult<Vec<u8>> {
    const FIRST_TILE: i64 = 0x100;
    const SHEET: usize = 0x1000;
    let record = rom.u8(0xF60000 + 14 * CHEST_PLACE, 4)?;
    let mut sheets = vec![0u8; 6 * SHEET];
    let numbers_at = 0xF61C00 + 8 * u32::from(record[1]);
    let numbers = rom.u8(numbers_at, 6)?;
    for (part, &number) in numbers.iter().enumerate() {
        if number != 0xFF {
            let data = block(rom, 0xF62220, u32::from(number))?;
            let take = data.len().min(SHEET);
            let start = part * SHEET;
            let target = sheets
                .get_mut(start..start + take)
                .ok_or_else(|| "chest sheets are too small".to_owned())?;
            target.copy_from_slice(
                data.get(..take)
                    .ok_or_else(|| "chest sheet block is short".to_owned())?,
            );
        }
    }
    let map_block = block(rom, 0xF62100, u32::from(record[1]))?;
    let words_at = CHEST_SHUT * 8;
    let word_bytes = map_block
        .get(words_at..words_at + 8)
        .ok_or_else(|| "chest map block is short".to_owned())?;
    let words = read_u16s(word_bytes)?;
    let palette = i64::from((words[0] >> 10) & 7);
    for word in &words {
        if i64::from((*word >> 10) & 7) != palette {
            return Err("the chest has more than one palette".to_owned());
        }
    }
    let mut dots = BTreeMap::new();
    for (part, &word) in words.iter().enumerate() {
        let tile = (i64::from(word & 0x3FF) - FIRST_TILE) * 32;
        let start = usize::try_from(tile)
            .map_err(|_| "chest tile is below the first tile".to_owned())?;
        let sheet_slice = sheets
            .get(start..start + 32)
            .ok_or_else(|| "chest tile is outside the sheets".to_owned())?;
        let dots_tile = tiles(sheet_slice, 4)?;
        put(
            &mut dots,
            ((part % 2) * 8) as i64,
            ((part / 2) * 8) as i64,
            &dots_tile,
            word & 0x4000 != 0,
            word & 0x8000 != 0,
        );
    }
    let address = i64::from(0xF624C0u32)
        + 210 * i64::from(record[3])
        + 30 * (palette - 1);
    let address = u32::try_from(address).map_err(|_| "chest colours address is out of range")?;
    let mut colours = vec![0u16];
    colours.extend(rom.u16(address, 15)?);
    picture(&dots, &colours)
}

// ---- the worlds ----

fn world_record(rom: &Cartridge, world: u32) -> CResult<Vec<u8>> {
    let place_at = 0xC6FD00u32
        .checked_add(2 * world)
        .ok_or_else(|| "world table address overflow".to_owned())?;
    let place = rom.u16(place_at, 1)?[0];
    rom.u8(0xC60000 + u32::from(place), 24)
}

fn world_colours(rom: &Cartridge, world: u32) -> CResult<Vec<u16>> {
    let record = world_record(rom, world)?;
    let number = *record
        .get(10)
        .ok_or_else(|| "world record is short".to_owned())?;
    let data = block(rom, 0xC6FEA0, u32::from(number))?;
    let words = read_u16s(&data)?;
    if words.len() != 256 {
        return Err(format!("world colours have {} values, not 256", words.len()));
    }
    Ok(words)
}

/// The Epoch and the Dactyls: the pictures that a script of the world's objects shows.
struct Craft<'a> {
    rom: &'a Cartridge,
    kept: Vec<u8>,
    sheet: Vec<u8>,
    colours: Vec<u16>,
}

impl<'a> Craft<'a> {
    const KEPT: u32 = 0xC800; // where the tiles lie that such a script fetches one after the other

    fn new(rom: &'a Cartridge, world: u32, palette: usize) -> CResult<Self> {
        let kept = block(rom, 0xC6FDF0, 1)?;
        let mut sheet = vec![0u8; 0x4000];
        let record = world_record(rom, world)?;
        let parts = record
            .get(12..16)
            .ok_or_else(|| "world record is short".to_owned())?;
        for (part, &number) in parts.iter().enumerate() {
            if number < 0x80 {
                let data = block(rom, 0xC6FDF0, u32::from(number))?;
                let take = data.len().min(0x1000);
                let start = part * 0x1000;
                let target = sheet
                    .get_mut(start..start + take)
                    .ok_or_else(|| "craft sheet is too small".to_owned())?;
                target.copy_from_slice(
                    data.get(..take)
                        .ok_or_else(|| "craft sheet block is short".to_owned())?,
                );
            }
        }
        let colours = world_colours(rom, world)?;
        let start = 128 + 16 * palette;
        let end = start + 16;
        let colours = colours
            .get(start..end)
            .ok_or_else(|| "craft palette is outside the world colours".to_owned())?
            .to_vec();
        Ok(Self {
            rom,
            kept,
            sheet,
            colours,
        })
    }

    /// The first pictures of a script, without the one on the craft's back, who sits in the leader's own tiles.
    fn frames(&mut self, script: u32, count: usize) -> CResult<Vec<Vec<u8>>> {
        const SHOW: u8 = 4;
        const SEND: u8 = 6;
        const BACK: u8 = 3;
        const RIDER: u16 = 0x100;
        let mut at = i64::from(rom_place(self.rom, script)?);
        let rides = DACTYL_SCRIPTS.contains(&script);
        let mut out = Vec::new();
        while out.len() < count {
            let address = u32::try_from(at).map_err(|_| "craft script address is out of range")?;
            let command = self.rom.u8(address, 1)?[0];
            if command == SHOW {
                let word = self.rom.u16(
                    address
                        .checked_add(1)
                        .ok_or_else(|| "craft script address overflow".to_owned())?,
                    1,
                )?[0];
                let place = 0xC30000u32 | u32::from(word);
                let parts = i64::from(self.rom.u8(place, 1)?[0]);
                let mut dots = BTreeMap::new();
                let mut part = parts - 1;
                while part >= 0 {
                    let field_at = place
                        .checked_add(1)
                        .and_then(|value| {
                            value.checked_add(u32::try_from(4 * part).ok()?)
                        })
                        .ok_or_else(|| "craft part address overflow".to_owned())?;
                    let data = self.rom.bytes(field_at, 4)?;
                    let x = signed(data[0]);
                    let y = signed(data[1]);
                    let word = u16::from(data[2]) | (u16::from(data[3]) << 8);
                    if !(rides && (word & 0x1FF) == RIDER) {
                        self.part(&mut dots, x, y, word)?;
                    }
                    part -= 1;
                }
                out.push(picture(&dots, &self.colours)?);
                at += 4;
            } else if command == SEND {
                let values = self.rom.u16(
                    address
                        .checked_add(2)
                        .ok_or_else(|| "craft script address overflow".to_owned())?,
                    3,
                )?;
                let source = values[0];
                let target = values[1];
                let size = values[2];
                let src_start = i64::from(source) - i64::from(Self::KEPT);
                let src_start = usize::try_from(src_start)
                    .map_err(|_| "craft kept source is before the kept tiles".to_owned())?;
                let size = usize::from(size);
                let src_end = src_start
                    .checked_add(size)
                    .ok_or_else(|| "craft kept source overflow".to_owned())?;
                let content = self
                    .kept
                    .get(src_start..src_end)
                    .ok_or_else(|| "craft kept source is out of range".to_owned())?
                    .to_vec();
                let dst_start = usize::from(target) * 2;
                let dst_end = dst_start
                    .checked_add(size)
                    .ok_or_else(|| "craft sheet target overflow".to_owned())?;
                self.sheet
                    .get_mut(dst_start..dst_end)
                    .ok_or_else(|| "craft sheet target is out of range".to_owned())?
                    .copy_from_slice(&content);
                at += 8;
            } else if command == BACK {
                let offset = self.rom.u8(
                    address
                        .checked_add(1)
                        .ok_or_else(|| "craft script address overflow".to_owned())?,
                    1,
                )?[0];
                at = at
                    .checked_add(signed(offset))
                    .ok_or_else(|| "craft script back offset overflow".to_owned())?;
            } else {
                return Err(format!("a craft has no command {command}"));
            }
        }
        Ok(out)
    }

    fn part(
        &self,
        dots: &mut BTreeMap<(i64, i64), u8>,
        x: i64,
        y: i64,
        word: u16,
    ) -> CResult<()> {
        let hflip = word & 0x4000 != 0;
        let vflip = word & 0x8000 != 0;
        let hf = i64::from(hflip);
        let vf = i64::from(vflip);
        for part in 0..4usize {
            let tile = usize::from(word & 0x1FF) + (part % 2) + (part / 2) * 16;
            let start = tile * 32;
            let slice = self
                .sheet
                .get(start..start + 32)
                .ok_or_else(|| "craft tile is outside the sheet".to_owned())?;
            let dots_tile = tiles(slice, 4)?;
            let px = x + (((part % 2) as i64) ^ hf) * 8;
            let py = y + (((part / 2) as i64) ^ vf) * 8;
            put(dots, px, py, &dots_tile, hflip, vflip);
        }
        Ok(())
    }
}

fn rom_place(rom: &Cartridge, script: u32) -> CResult<u32> {
    let table = 0xC3E000u32
        .checked_add(2 * script)
        .ok_or_else(|| "script place table overflow".to_owned())?;
    let word = rom.u16(table, 1)?[0];
    Ok(0xC30000 | u32::from(word))
}

pub const EPOCH_STANDS: u32 = 0x18;
pub const EPOCH_FLIES: u32 = 28;
pub const DACTYL_STANDS: u32 = 0x24;
pub const DACTYL_FLIES: u32 = 37;
pub const DACTYL_SCRIPTS: [u32; 2] = [DACTYL_STANDS, DACTYL_FLIES];
pub const DACTYLS_WORLD: u32 = 3;

const ERA_BLOCKS_WIDE: usize = 96;
const ERA_BLOCKS_HIGH: usize = 64;
const ERA_SIZE: usize = 3;
const ERA_ONE_LAYER: u32 = 5;

struct EraMap<'a> {
    sheet: &'a [u8],
    colours: &'a [u16],
    big: &'a [u16],
    maps: &'a [u8],
    world: u32,
    seen: HashMap<(u8, u8), [i64; 3]>,
}

impl EraMap<'_> {
    /// Each dot's colour, None where it is clear.
    fn block_dots(&self, layer: usize, number: usize) -> CResult<Vec<Option<u16>>> {
        let base = layer * 1024 + number * 4;
        let mut out = Vec::with_capacity(256);
        for offset in 0..4 {
            let word = *self
                .big
                .get(base + offset)
                .ok_or_else(|| "big tile table is short".to_owned())?;
            let palette = usize::from((word >> 10) & 7) * 16;
            let tile_index = usize::from(word & 0x3FF);
            let start = tile_index * 64;
            let tile = self
                .sheet
                .get(start..start + 64)
                .ok_or_else(|| "world sheet tile is out of range".to_owned())?;
            for &dot in tile {
                if dot == 0 {
                    out.push(None);
                } else {
                    let index = palette + usize::from(dot);
                    let colour = *self
                        .colours
                        .get(index)
                        .ok_or_else(|| "world colour is missing".to_owned())?;
                    out.push(Some(colour));
                }
            }
        }
        Ok(out)
    }

    /// The three parts of the colour of one block, summed.
    fn light(&mut self, at: usize) -> CResult<[i64; 3]> {
        let first = *self
            .maps
            .get(at)
            .ok_or_else(|| "world map is short".to_owned())?;
        let second = *self
            .maps
            .get(ERA_BLOCKS_WIDE * ERA_BLOCKS_HIGH + at)
            .ok_or_else(|| "world map is short".to_owned())?;
        let pair = (first, second);
        if let Some(&cached) = self.seen.get(&pair) {
            return Ok(cached);
        }
        let lower = self.block_dots(0, usize::from(first))?;
        let upper = if self.world != ERA_ONE_LAYER {
            self.block_dots(1, usize::from(second))?
        } else {
            lower.clone()
        };
        let mut dots: Vec<u16> = Vec::with_capacity(upper.len().min(lower.len()));
        for (over, under) in upper.iter().zip(lower.iter()) {
            let value = match over {
                Some(value) => *value,
                None => match under {
                    Some(value) => *value,
                    None => *self
                        .colours
                        .first()
                        .ok_or_else(|| "world has no colours".to_owned())?,
                },
            };
            dots.push(value);
        }
        let mut parts = [0i64; 3];
        for (index, shift) in [0u32, 5, 10].into_iter().enumerate() {
            let mut total = 0i64;
            for &dot in &dots {
                total += i64::from((u32::from(dot) >> shift) & 31);
            }
            parts[index] = total;
        }
        self.seen.insert(pair, parts);
        Ok(parts)
    }
}

/// The whole world, 96 by 64 blocks of 16 dots, each dot of the picture the light of three blocks by three.
fn era_map(rom: &Cartridge, world: u32) -> CResult<Vec<u16>> {
    let record = world_record(rom, world)?;
    let mut sheet = vec![0u8; 0x8000];
    let parts = record
        .get(..7)
        .ok_or_else(|| "world record is short".to_owned())?;
    for (part, &number) in parts.iter().enumerate() {
        if number < 0x80 {
            let data = block(rom, 0xC6FE20, u32::from(number))?;
            let start = part * 0x1000;
            let target = sheet
                .get_mut(start..start + data.len())
                .ok_or_else(|| "world sheet is too small".to_owned())?;
            target.copy_from_slice(&data);
        }
    }
    let sheet = tiles(&sheet, 4)?;
    let colours = world_colours(rom, world)?;
    let big_number = *record
        .get(16)
        .ok_or_else(|| "world record is short".to_owned())?;
    let big_data = block(rom, 0xC6FF00, u32::from(big_number))?;
    if big_data.len() != 2048 * 2 {
        return Err(format!(
            "world big table has {} bytes, not 4096",
            big_data.len()
        ));
    }
    let big = read_u16s(&big_data)?;
    let maps_number = *record
        .get(17)
        .ok_or_else(|| "world record is short".to_owned())?;
    let maps = block(rom, 0xC6FF20, u32::from(maps_number))?;
    let mut em = EraMap {
        sheet: &sheet,
        colours: &colours,
        big: &big,
        maps: &maps,
        world,
        seen: HashMap::new(),
    };
    let mut out = Vec::new();
    for y in 0..(ERA_BLOCKS_HIGH / ERA_SIZE) {
        for x in 0..(ERA_BLOCKS_WIDE / ERA_SIZE) {
            let mut parts: Vec<[i64; 3]> = Vec::with_capacity(ERA_SIZE * ERA_SIZE);
            for j in 0..ERA_SIZE {
                for i in 0..ERA_SIZE {
                    let at = (y * ERA_SIZE + j) * ERA_BLOCKS_WIDE + x * ERA_SIZE + i;
                    parts.push(em.light(at)?);
                }
            }
            let mut total = 0i64;
            for k in 0..3usize {
                let mut sum = 0i64;
                for part in &parts {
                    sum += part[k];
                }
                let average = sum / (256 * ERA_SIZE * ERA_SIZE) as i64;
                total += average << (5 * k);
            }
            out.push(
                u16::try_from(total).map_err(|_| "world map colour is out of range".to_owned())?,
            );
        }
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&["touch_pictures"]);
    let names = event_script(rom, 0)?;
    let marker = [0x4E, 0x23, 0x2C, 0x7E, 0x32, 0x00];
    let at = names
        .windows(marker.len())
        .position(|window| window == marker)
        .ok_or_else(|| "the first names marker is missing".to_owned())?
        + marker.len();
    let first_names = names
        .get(at..at + 48)
        .ok_or_else(|| "the first names are short".to_owned())?
        .to_vec();
    pack.raw("first_names", &first_names, 6)?;
    let (dots, count) = glyphs(rom)?;
    if count == 0 {
        return Err("the font has no glyphs".to_owned());
    }
    let size = dots.len() / count;
    let mut first: Vec<u32> = Vec::new();
    for (letter, number) in [
        ('A', 241u32),
        ('B', 242),
        ('L', 244),
        ('R', 245),
        ('X', 125),
        ('Y', 243),
    ] {
        let us = 0xA0u32 + (letter as u32) - ('A' as u32);
        first.push(rom.ver(us, number));
    }
    let mut lock = Vec::with_capacity(first.len() * size);
    for n in first {
        let start = (n as usize)
            .checked_mul(size)
            .ok_or_else(|| "lock letter index overflow".to_owned())?;
        let end = start
            .checked_add(size)
            .ok_or_else(|| "lock letter slice overflow".to_owned())?;
        lock.extend_from_slice(
            dots.get(start..end)
                .ok_or_else(|| "lock letter is outside the font".to_owned())?,
        );
    }
    pack.raw("lock_letters", &lock, size)?;
    if rom.jp() {
        return Ok(());
    }
    let mut epoch = Craft::new(rom, 0, 0)?;
    let mut dactyls = Craft::new(rom, DACTYLS_WORLD, 4)?;
    let mut pictures: Vec<Vec<u8>> = vec![
        menu_sprite(rom, 0xFF9CF0)?,
        menu_sprite(rom, 0xFF9D70)?,
        choice(rom, 4)?,
        choice(rom, 5)?,
        chest(rom)?,
    ];
    let light = Figure::new(rom, 0xE4F023 + 5 * 0x79, true)?;
    let poses = light.animation(DOWN as usize, 0)?;
    for pose in poses {
        pictures.push(light.pose(usize::from(pose))?);
    }
    pictures.extend(epoch.frames(EPOCH_STANDS, 1)?);
    pictures.extend(epoch.frames(EPOCH_FLIES, 2)?);
    pictures.extend(dactyls.frames(DACTYL_STANDS, 1)?);
    pictures.extend(dactyls.frames(DACTYL_FLIES, 4)?);
    for number in 0..FACES {
        pictures.push(face(rom, number)?);
    }
    for number in 0..MEMBERS {
        let member = u32::try_from(number).map_err(|_| "member number is too big")?;
        let tent = tent_poses(rom, number)?;
        pictures.extend(member_pictures(rom, member, &tent)?);
    }
    pack.blocks("touch_pictures", &pictures)?;
    let mut colours = Vec::new();
    for world in 0..ERAS {
        colours.extend(era_map(
            rom,
            u32::try_from(world).map_err(|_| "world number is too big")?,
        )?);
    }
    pack.numbers_u16("era_map_pictures", &colours)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_and_picture_header_are_small_and_even() {
        assert_eq!(signed(0), 0);
        assert_eq!(signed(127), 127);
        assert_eq!(signed(128), -128);
        assert_eq!(signed(255), -1);
        let mut dots = BTreeMap::new();
        dots.insert((0, 0), 1u8);
        dots.insert((1, 0), 2u8);
        dots.insert((0, 1), 3u8);
        let colours = [0u16; 16];
        let picture = picture(&dots, &colours).expect("picture");
        assert_eq!(picture[0], 2); // wide
        assert_eq!(picture[1], 2); // high
        assert_eq!(picture[2], 0); // left
        assert_eq!(picture[3], 0); // top
        assert_eq!(picture.len() % 2, 0);
        assert_eq!(picture.len(), 36 + 4);
    }
}



//! `menu_pictures.py`: the menus' tiles and colours (src/data/menu_pictures_tables.h).
//!
//! The cartridge has the letters and signs with four colours and other pictures with eight. When the menus opened, their
//! planes were spread, doubled and filled in the work RAM, a piece at a time, and each piece was sent off before the next
//! was made in the same place. That is done here in the same order, so that every tile is the one the screens expect
//! under its number.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::tiles;
use crate::convert::CResult;

pub const BANK: u32 = 0xFF_0000;
pub const LAYER_TILES: usize = 1024;
pub const FRONT_TILES: usize = 256;
pub const SPRITE_TILES: usize = 512;

/// The work RAM the tiles were made in, and the picture's memory.
struct Work<'a> {
    rom: &'a Cartridge,
    ram: Vec<u8>,
    layer: Vec<u8>,
    front: Vec<u8>,
    sprites: Vec<u8>,
}

fn offset32(value: u32) -> CResult<usize> {
    usize::try_from(value).map_err(|_| format!("offset {value} is too big"))
}

impl<'a> Work<'a> {
    fn new(rom: &'a Cartridge) -> Self {
        Self {
            rom,
            ram: vec![0u8; 0x1_0000],
            layer: vec![0u8; LAYER_TILES * 32],
            front: vec![0u8; FRONT_TILES * 16],
            sprites: vec![0u8; SPRITE_TILES * 32],
        }
    }

    fn load(&mut self, to: u32, place: u32, size: u32) -> CResult<()> {
        let size = offset32(size)?;
        let data = self.rom.bytes(BANK | place, size)?;
        let start = offset32(to)?;
        let end = start
            .checked_add(size)
            .ok_or_else(|| "work load offset overflow".to_owned())?;
        let target = self
            .ram
            .get_mut(start..end)
            .ok_or_else(|| "work load is outside the RAM".to_owned())?;
        target.copy_from_slice(data);
        Ok(())
    }

    fn copy(&mut self, to: u32, start: u32, size: u32) -> CResult<()> {
        let start = offset32(start)?;
        let size = offset32(size)?;
        let end = start
            .checked_add(size)
            .ok_or_else(|| "work copy source overflow".to_owned())?;
        let source = self
            .ram
            .get(start..end)
            .ok_or_else(|| "work copy source is outside the RAM".to_owned())?
            .to_vec();
        let dest = offset32(to)?;
        let dest_end = dest
            .checked_add(size)
            .ok_or_else(|| "work copy target overflow".to_owned())?;
        let target = self
            .ram
            .get_mut(dest..dest_end)
            .ok_or_else(|| "work copy target is outside the RAM".to_owned())?;
        target.copy_from_slice(&source);
        Ok(())
    }

    /// The dots of the first planes together in the planes named: they move to other colours of the sixteen.
    fn fill(&mut self, at: u32, count: u32, planes: &[u8]) -> CResult<()> {
        let start = offset32(at)?;
        let span = offset32(
            count
                .checked_mul(32)
                .ok_or_else(|| "work fill count overflow".to_owned())?,
        )?;
        let end = start
            .checked_add(span)
            .ok_or_else(|| "work fill range overflow".to_owned())?;
        if end > self.ram.len() {
            return Err("work fill is outside the RAM".to_owned());
        }
        let only3 = planes.len() == 1 && planes.first() == Some(&3);
        let only2 = planes.len() == 1 && planes.first() == Some(&2);
        for tile in (start..end).step_by(32) {
            for line in (tile..tile + 16).step_by(2) {
                let mut dots = self.ram[line] | self.ram[line + 1];
                if only3 {
                    dots |= self.ram[line + 16];
                }
                for plane in [2u8, 3u8] {
                    if planes.contains(&plane) {
                        let index = line + 14 + usize::from(plane & 1) + 2;
                        self.ram[index] = dots;
                    }
                }
                if only2 {
                    self.ram[line + 17] = 0;
                }
            }
        }
        Ok(())
    }
}

fn send_into(
    dest: &mut [u8],
    ram: &[u8],
    at: u32,
    start: u32,
    size: u32,
) -> CResult<()> {
    let start = offset32(start)?;
    let size = offset32(size)?;
    let end = start
        .checked_add(size)
        .ok_or_else(|| "work send source overflow".to_owned())?;
    let source = ram
        .get(start..end)
        .ok_or_else(|| "work send source is outside the RAM".to_owned())?
        .to_vec();
    let dest_start = offset32(at)?;
    let dest_end = dest_start
        .checked_add(size)
        .ok_or_else(|| "work send target overflow".to_owned())?;
    let target = dest
        .get_mut(dest_start..dest_end)
        .ok_or_else(|| "work send target is outside the picture".to_owned())?;
    target.copy_from_slice(&source);
    Ok(())
}

fn shared_tiles(rom: &Cartridge) -> CResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let mut work = Work::new(rom);
    // The letters, for the layer in front as they are, and spread to sixteen colours for the others.
    work.load(0x5000, 0x8E60, 0x0E00)?;
    work.load(0x5100, rom.ver(0xC9FC, 0xC896), 0x0100)?;
    for n in 0..0xF0u32 {
        work.copy(0x3000 + n * 32, 0x4F00 + n * 16, 16)?;
    }
    work.fill(0x33E0, 1, &[2])?;
    let from = rom.ver(0x4880u32, 0x3C60u32);
    let to = rom.ver(0x49C0u32, 0x3DA0u32);
    let mut at = from;
    while at < to {
        work.fill(at, 1, &[2])?;
        at += 32;
    }
    send_into(&mut work.layer, &work.ram, 0, 0x2E00, 0x2000)?;
    send_into(&mut work.front, &work.ram, 0, 0x4E00, 0x1000)?;
    // Pictures of eight colours, some of them in the upper half of sixteen.
    if !rom.jp() {
        work.load(0x4E00, 0xD5E4, 0x0600)?;
    }
    let at = rom.ver(0x5400u32, 0x4E00u32);
    let place = rom.ver(0xDBE4u32, 0xD298u32);
    let count = rom.ver(0x95u32, 0x75u32);
    for n in 0..count {
        let address = BANK
            | place
                .checked_add(n * 24)
                .ok_or_else(|| "menu picture address overflow".to_owned())?;
        let data = rom.bytes(address, 24)?;
        let dest = offset32(at)? + usize::try_from(n * 32).map_err(|_| "bad n")?;
        let target = work
            .ram
            .get_mut(dest..dest + 32)
            .ok_or_else(|| "menu picture is outside the RAM".to_owned())?;
        target[..16].copy_from_slice(data.get(..16).ok_or("menu picture is short")?);
        for (i, line) in data.get(16..24).ok_or("menu picture is short")?.iter().enumerate() {
            target[16 + i * 2] = *line;
            target[16 + i * 2 + 1] = 0;
        }
    }
    work.fill(at, rom.ver(8u32, 0x18), &[3])?;
    work.copy(0x2E00, 0x4E00, rom.ver(0x12A0u32, 0x0EA0u32))?;
    send_into(
        &mut work.layer,
        &work.ram,
        0x100 * 32,
        0x2E00,
        rom.ver(0x1300u32, 0x0D00u32),
    )?;
    // The windows' designs, 20 tiles each. The faces between, which had to share this room, are menu_face_tiles.
    work.load(0x2E00, 0x9E10, 0x1400)?;
    work.copy(0x4200, rom.ver(0x5F00u32, 0x5B00u32), 0x01A0)?;
    work.fill(0x2E00, 0xA4, &[3])?;
    send_into(
        &mut work.layer,
        &work.ram,
        0x300 * 32,
        0x2E00,
        rom.ver(0x2000u32, 0x1700u32),
    )?;
    let face_data = rom.bytes(BANK | rom.ver(0xE55Cu32, 0xDD90u32), 0x380)?;
    let layer_start = offset32(0x1E0 * 32)?;
    work.layer
        .get_mut(layer_start..layer_start + 0x380)
        .ok_or_else(|| "face tiles are outside the layer".to_owned())?
        .copy_from_slice(face_data);
    // The hand and the other sprites.
    let bars = rom.ver(0x5C00u32, 0x5800u32);
    for byte in work
        .ram
        .get_mut(0x2E00..0x3E00)
        .ok_or_else(|| "sprite work area is short".to_owned())?
    {
        *byte = 0;
    }
    work.copy(0x2E80, bars, 0x0180)?;
    work.copy(0x3080, bars + 0x0180, 0x0180)?;
    work.copy(0x3200, 0x2E00, 0x0400)?;
    work.fill(0x3200, 0x20, &[3])?;
    for (to, place) in [
        (0x3200u32, 0x9CF0u32),
        (0x3400, 0x9D30),
        (0x3240, 0x9D70),
        (0x3440, 0x9DB0),
    ] {
        work.load(to, place, 0x40)?;
    }
    work.fill(0x3200, 4, &[2, 3])?;
    work.fill(0x3400, 4, &[2, 3])?;
    send_into(&mut work.sprites, &work.ram, 0, 0x2E00, 0x0800)?;
    // The digits that jump out of who is healed.
    work.load(0x5000, 0x9390, 0xA0)?;
    for byte in work
        .ram
        .get_mut(0x8E80..0x8E80 + 0x140)
        .ok_or_else(|| "digit work area is short".to_owned())?
    {
        *byte = 0;
    }
    for n in 0..10u32 {
        work.copy(0x8E80 + n * 32, 0x5000 + n * 16, 16)?;
    }
    work.fill(0x8E80, 10, &[2])?;
    send_into(&mut work.sprites, &work.ram, 0x174 * 32, 0x8E80, 0x140)?;
    Ok((
        tiles(&work.layer, 4)?,
        tiles(&work.front, 2)?,
        tiles(&work.sprites, 4)?,
    ))
}

/// Tiles with a whole number in each: 0 to 99 with two digits, the digits 0 to 9 alone, then the hundreds none, 1
/// and 2, each beside the left part of the ten tens. The digits are five dots wide: the ones fill a tile's right
/// side, and the tens, moved left by five, stick out.
fn shop_numbers(rom: &Cartridge) -> CResult<Vec<u8>> {
    let digits = rom.bytes(BANK | rom.ver(0xCAFCu32, 0xC996u32), 160)?;
    let mut digit: Vec<Vec<u8>> = Vec::with_capacity(10);
    for n in 0..10usize {
        let start = n * 16;
        let chunk = digits
            .get(start..start + 16)
            .ok_or_else(|| "shop digits are short".to_owned())?;
        digit.push(chunk.to_vec());
    }
    let hundreds: Vec<Vec<u8>> = vec![
        vec![0u8; 16],
        digit
            .get(1)
            .ok_or_else(|| "shop digit 1 is missing".to_owned())?
            .clone(),
        digit
            .get(2)
            .ok_or_else(|| "shop digit 2 is missing".to_owned())?
            .clone(),
    ];
    let mut out: Vec<u8> = Vec::with_capacity(0x8C0);
    for tens_row in &digit {
        for ones_row in &digit {
            for n in 0..16usize {
                let tens_byte = tens_row[n];
                let ones_byte = ones_row[n];
                out.push((((u16::from(tens_byte) << 5) & 0xFF) as u8) | ones_byte);
            }
        }
    }
    for d in &digit {
        out.extend_from_slice(d);
    }
    for (left, hundred) in hundreds.iter().enumerate() {
        for (tens, digit_row) in digit.iter().enumerate() {
            if left == 0 && tens == 0 {
                out.extend(std::iter::repeat_n(0u8, 16));
            } else {
                for n in 0..16usize {
                    let high = u16::from(hundred[n]);
                    let low = u16::from(digit_row[n]);
                    out.push(
                        (((high << 2) & 0xFF) as u8)
                            | (((low >> 3) & 3) as u8),
                    );
                }
            }
        }
    }
    let limit = 0x1100usize / 2;
    if out.len() > limit {
        out.truncate(limit);
    }
    tiles(&out, 2)
}

fn colours(
    rom: &Cartridge,
    pack: &mut Pack,
    name: &str,
    us: u32,
    jp: u32,
    count: usize,
    palettes: Option<usize>,
) -> CResult<()> {
    let listed = rom.u16(BANK | rom.ver(us, jp), count)?;
    if let Some(palettes) = palettes {
        if palettes == 0 {
            return Err(format!("menu {name} has no palettes"));
        }
        let width = count / palettes;
        if width == 0 || !count.is_multiple_of(palettes) {
            return Err(format!("menu {name} palettes do not divide {count}"));
        }
        let mut rows: Vec<Vec<i64>> = Vec::new();
        let mut at = 0usize;
        while at < count {
            let row = listed
                .get(at..at + width)
                .ok_or_else(|| format!("menu {name} colours are short"))?;
            rows.push(row.iter().map(|&value| i64::from(value)).collect());
            at += width;
        }
        pack.records_vec(
            &format!("menu_{name}_colours"),
            &format!("{width}H"),
            &rows,
        )?;
    } else {
        pack.numbers_u16(&format!("menu_{name}_colours"), &listed)?;
    }
    Ok(())
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&["menu_window_colours"]);
    let (layer, front, sprites) = shared_tiles(rom)?;
    pack.raw("menu_loaded_tiles", &layer, 64)?;
    pack.raw("menu_loaded_front_tiles", &front, 64)?;
    pack.raw("menu_loaded_sprite_tiles", &sprites, 64)?;
    pack.raw("menu_shop_number_tiles", &shop_numbers(rom)?, 64)?;
    // Seven characters, and the Epoch somewhere else.
    let mut faces = rom.bytes(BANK, 7 * 0x480)?.to_vec();
    faces.extend(rom.bytes(BANK | rom.ver(0xEB88u32, 0xE3BCu32), 0x480)?);
    pack.raw("menu_face_tiles", &tiles(&faces, 4)?, 36 * 64)?;
    // The pictures behind the choice of a mode. The last twelve tiles have only four colours.
    let mode = rom.ver(0xF008u32, 0xE83Cu32);
    let mut whole = rom.bytes(BANK | mode, 0x480)?.to_vec();
    for n in 0..12u32 {
        whole.extend(rom.bytes(BANK | (mode + 0x480 + n * 16), 16)?);
        whole.extend([0u8; 16]);
    }
    pack.raw("menu_mode_tiles", &tiles(&whole, 4)?, 64)?;
    let unpacked = rom.unpack(BANK | rom.ver(0xE8DCu32, 0xE110u32))?;
    let length = unpacked.len().min(0x600);
    pack.raw(
        "menu_exchange_tiles",
        &tiles(&unpacked[..length], 2)?,
        64,
    )?;
    if rom.jp() {
        // "No data", a word that is put together out of seven letters' tiles.
        let places = rom.u24(0xC2D370, 7)?;
        let mut data = Vec::new();
        for place in places {
            data.extend(rom.bytes(place, 16)?);
        }
        pack.raw("menu_no_data_tiles", &tiles(&data, 2)?, 64)?;
    }

    // ---- colours ----
    let mut first = vec![0u16; 256];
    for (at, us, jp, count) in [
        (0usize, 0x9C68u32, 0x9C68u32, 4usize),
        (4, 0x9C68, 0x9C68, 4),
        (16, 0x9C78, 0x9C78, 4),
        (20, 0xCBBC, 0xCA56, 4),
        (112, 0xCBC4, 0xCA5E, 16),
        (128, 0x9DF0, 0x9DF0, 16),
    ] {
        let data = rom.u16(BANK | rom.ver(us, jp), count)?;
        let target = first
            .get_mut(at..at + count)
            .ok_or_else(|| "menu first colours slice is out of range".to_owned())?;
        target.copy_from_slice(&data);
    }
    pack.numbers_u16("menu_first_colours", &first)?;
    colours(rom, pack, "window", 0xB210, 0xB210, 64, Some(8))?;
    colours(rom, pack, "hand", 0x9DF0, 0x9DF0, 16, None)?;
    colours(rom, pack, "low", 0x9C70, 0x9C70, 4, None)?;
    colours(rom, pack, "letter", 0xCBAC, 0xCA46, 4, None)?;
    colours(rom, pack, "second_letter", 0xCBB4, 0xCA4E, 4, None)?;
    colours(rom, pack, "settings", 0xCBE4, 0xCA7E, 24, None)?;
    colours(rom, pack, "dull_choice", 0xCC14, 0xCAAE, 8, None)?;
    colours(rom, pack, "choice", 0xCC24, 0xCABE, 48, Some(6))?;
    colours(rom, pack, "small_picture", 0xCC84, 0xCB1E, 112, Some(7))?;
    colours(rom, pack, "technique", 0xCDF4, 0xCC4E, 8, None)?;
    colours(rom, pack, "second_technique", 0xCE04, 0xCC5E, 8, None)?;
    colours(rom, pack, "files", 0xCE30, 0xCC8A, 16, None)?;
    colours(rom, pack, "mode", 0xCE9A, 0xCCF4, 16, None)?;
    colours(rom, pack, "number", 0xCB9C, 0xCA36, 4, None)?;
    colours(rom, pack, "exchange", 0xF706, 0xEF3A, 8, None)?;
    colours(rom, pack, "choice_edge", 0x9E0A, 0x9E0A, 3, None)?;
    let face_places = rom.u16(BANK | rom.ver(0xCE78u32, 0xCCD2u32), 8)?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for place in face_places {
        let data = rom.u16(BANK | u32::from(place), 16)?;
        rows.push(data.into_iter().map(i64::from).collect());
    }
    pack.records_vec("menu_face_colours", "16H", &rows)?;
    // A picture for each kind of magic: English has them larger, with twice the colours.
    let element_places = rom.u16(
        BANK | rom.ver(0xCE92u32, 0xCCECu32),
        rom.ver(5usize, 4usize),
    )?;
    let mut values: Vec<u16> = Vec::new();
    let per_picture = rom.ver(16usize, 8usize);
    for place in element_places {
        values.extend(rom.u16(BANK | u32::from(place), per_picture)?);
    }
    pack.numbers_u16("menu_element_colours", &values)?;
    let element_words = rom.u16(
        BANK | rom.ver(0xCE88u32, 0xCCE2u32),
        rom.ver(5usize, 4usize),
    )?;
    let rows: Vec<[i64; 3]> = element_words
        .into_iter()
        .map(|word| {
            [
                i64::from(word & 0x3FF),
                i64::from((word >> 8) & 0xFC),
                0,
            ]
        })
        .collect();
    pack.records("menu_element_pictures", "H2B", &rows)?;
    Ok(())
}

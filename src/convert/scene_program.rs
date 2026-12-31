//! `scene_program.py`: the scenes' program and packed art pieces.

use crate::convert::bytes::read_u16s;
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::cells;
use crate::convert::CResult;

pub const PROGRAM: u32 = 0xC3_1313;
pub const PIECES: u32 = 0xFE_0000;
pub const START: u32 = 0x3000;
pub const MOVED: [(u32, u32); 3] = [(0x5B11, 0x0C), (0x5D32, 0x37), (0x61D9, 0x70)];
pub const PART: &str = "hhH6B";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    U8,
    S8,
}

pub struct Program<'a> {
    rom: &'a Cartridge,
    data: Vec<u8>,
}

fn signed(byte: u8) -> i64 {
    if byte & 0x80 != 0 {
        i64::from(byte) - 0x100
    } else {
        i64::from(byte)
    }
}

impl<'a> Program<'a> {
    pub fn new(rom: &'a Cartridge) -> CResult<Self> {
        Ok(Self {
            rom,
            data: rom.unpack(PROGRAM)?,
        })
    }

    fn offset(&self, place: u32) -> CResult<usize> {
        let mut back = 0u32;
        if self.rom.jp() {
            for (first, less) in MOVED {
                if place >= first {
                    back = less;
                }
            }
        }
        let relative = place
            .checked_sub(back)
            .and_then(|at| at.checked_sub(START))
            .ok_or_else(|| format!("program address out of range: {place:04X}"))?;
        usize::try_from(relative).map_err(|_| format!("program address out of range: {place:04X}"))
    }

    pub fn u8(&self, place: u32, count: usize) -> CResult<Vec<u8>> {
        let at = self.offset(place)?;
        self.data
            .get(at..at.saturating_add(count))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| format!("program read out of bounds at {place:04X}"))
    }

    pub fn s8(&self, place: u32, count: usize) -> CResult<Vec<i64>> {
        Ok(self.u8(place, count)?.into_iter().map(signed).collect())
    }

    pub fn u16(&self, place: u32, count: usize) -> CResult<Vec<u16>> {
        let at = self.offset(place)?;
        let slice = self
            .data
            .get(at..at.saturating_add(2 * count))
            .ok_or_else(|| format!("program read out of bounds at {place:04X}"))?;
        read_u16s(slice)
    }

    pub fn s16(&self, place: u32, count: usize) -> CResult<Vec<i16>> {
        let at = self.offset(place)?;
        let slice = self
            .data
            .get(at..at.saturating_add(2 * count))
            .ok_or_else(|| format!("program read out of bounds at {place:04X}"))?;
        let mut out = Vec::with_capacity(count);
        for at in (0..slice.len()).step_by(2) {
            out.push(i16::from_le_bytes([slice[at], slice[at + 1]]));
        }
        Ok(out)
    }

    #[must_use]
    pub fn own(&self, address: u32) -> u32 {
        if self.rom.jp() {
            for (first, less) in MOVED.iter().rev() {
                if address + less >= *first {
                    return address + less;
                }
            }
        }
        address
    }

    pub fn piece_place(&self, us: u32, jp: Option<u32>) -> CResult<u32> {
        let index = self.rom.ver(us, jp.unwrap_or(us));
        Ok(self.rom.u24(PIECES + index, 1)?[0])
    }

    pub fn piece(&self, us: u32, jp: Option<u32>) -> CResult<Vec<u8>> {
        let place = self.piece_place(us, jp)?;
        self.rom.unpack(place)
    }

    pub fn plain(&self, size: usize, us: u32, jp: Option<u32>) -> CResult<Vec<u8>> {
        let place = self.piece_place(us, jp)?;
        Ok(self.rom.bytes(place, size)?.to_vec())
    }

    pub fn parts(
        &self,
        place: u32,
        across: Axis,
        down: Axis,
        clipped: bool,
        large: bool,
    ) -> CResult<Vec<[i64; 9]>> {
        let count = i32::from(self.u8(place, 1)?[0]) - 1;
        let mut out = Vec::new();
        if count < 0 {
            return Ok(out);
        }
        for n in 0..count as u32 {
            out.push(self.part(place + 1 + 4 * n, across, down, clipped, large)?);
        }
        Ok(out)
    }

    pub fn part(
        &self,
        place: u32,
        across: Axis,
        down: Axis,
        clipped: bool,
        large_in: bool,
    ) -> CResult<[i64; 9]> {
        let bytes = self.u8(place, 4)?;
        let mut tile = u16::from(bytes[0]);
        let mut looks = bytes[1];
        let x = bytes[2];
        let y = bytes[3];
        let mut large = large_in;
        if clipped {
            large = looks & 0x10 != 0;
            looks &= !0x10;
        }
        tile |= u16::from(looks & 1) << 8;
        Ok([
            if across == Axis::S8 { signed(x) } else { i64::from(x) },
            if down == Axis::S8 { signed(y) } else { i64::from(y) },
            i64::from(tile),
            i64::from((looks >> 1) & 7),
            i64::from((looks >> 4) & 3),
            i64::from((looks >> 6) & 1),
            i64::from(looks >> 7),
            i64::from(large),
            0,
        ])
    }
}

pub fn part_lists(pack: &mut Pack, name: &str, lists: &[Vec<[i64; 9]>]) -> CResult<()> {
    let mut starts = vec![0u16];
    let mut rows: Vec<[i64; 9]> = Vec::new();
    let mut total = 0usize;
    for one in lists {
        total += one.len();
        starts.push(u16::try_from(total).map_err(|_| "too many parts")?);
        rows.extend_from_slice(one);
    }
    pack.numbers_u16(&format!("{name}_starts"), &starts)?;
    pack.records(name, PART, &rows)
}

pub fn dots(data: &[u8], planes: u32) -> CResult<Vec<u8>> {
    if planes == 4 {
        return crate::convert::pictures::tiles(data, 4);
    }
    let mut low = Vec::new();
    let mut high = Vec::new();
    let whole = data.len() / 64 * 64;
    for tile in (0..whole).step_by(64) {
        low.push(crate::convert::pictures::tiles(&data[tile..tile + 32], 4)?);
        high.push(crate::convert::pictures::tiles(
            &data[tile + 32..tile + 64],
            4,
        )?);
    }
    let mut out = Vec::with_capacity(low.len() * 64);
    for (one, two) in low.iter().zip(high.iter()) {
        for (a, b) in one.iter().zip(two.iter()) {
            out.push(*a | (*b << 4));
        }
    }
    Ok(out)
}

#[must_use]
pub fn whole(data: &[u8], size: usize) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    data[..data.len() / size * size].to_vec()
}

pub fn words(data: &[u8]) -> CResult<Vec<u16>> {
    let whole = whole(data, 2);
    read_u16s(&whole)
}

pub fn map_cells(data: &[u8]) -> CResult<Vec<u8>> {
    Ok(cells(&words(data)?))
}

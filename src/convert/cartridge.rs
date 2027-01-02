//! `cartridge.py`: reading the player's own cartridge.

use std::path::Path;

use crate::convert::bytes::{read_s16, read_u16s, read_u32};
use crate::convert::CResult;

pub const USA_SHA1: &str = "de5822f4f2f7a55acb8926d4c0eaa63d5d989312";
pub const JAPAN_SHA1: &str = "a82f0fba9bb111ffd0a878853a4563917d9b67bb";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Us,
    Jp,
}

impl Version {
    #[must_use]
    pub const fn sha1(self) -> &'static str {
        match self {
            Self::Us => USA_SHA1,
            Self::Jp => JAPAN_SHA1,
        }
    }
}

pub struct Cartridge {
    data: Vec<u8>,
    version: Version,
    jp: bool,
}

impl Cartridge {
    pub fn load(version: Version, path: &Path) -> CResult<Self> {
        let data = std::fs::read(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        Self::from_bytes(version, data).map_err(|error| format!("{}: {error}", path.display()))
    }

    #[cfg(test)]
    pub(crate) fn from_bytes_unchecked(version: Version, data: Vec<u8>) -> Self {
        Self {
            data,
            version,
            jp: version == Version::Jp,
        }
    }

    pub fn from_bytes(version: Version, data: Vec<u8>) -> CResult<Self> {
        let digest = sha1_hex(&data);
        if digest != version.sha1() {
            return Err(format!("wrong dump: SHA-1 {digest}"));
        }
        Ok(Self {
            data,
            version,
            jp: version == Version::Jp,
        })
    }

    /// Builds a cartridge view that uses the USA data for both language slots.
    #[must_use]
    pub fn as_usa_for_both(&self) -> Self {
        Self {
            data: self.data.clone(),
            version: Version::Us,
            jp: false,
        }
    }

    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    #[must_use]
    pub const fn jp(&self) -> bool {
        self.jp
    }

    #[must_use]
    pub fn ver<T>(&self, us: T, jp: T) -> T {
        if self.jp { jp } else { us }
    }

    fn offset(&self, place: u32) -> CResult<usize> {
        let bank = place >> 16;
        if !(0xC0..=0xFF).contains(&bank) {
            return Err(format!("not a place in the cartridge: {place:06X}"));
        }
        usize::try_from(place - 0xC0_0000).map_err(|_| format!("bad place {place:06X}"))
    }

    pub fn bytes(&self, place: u32, size: usize) -> CResult<&[u8]> {
        let at = self.offset(place)?;
        self.data
            .get(at..at.saturating_add(size))
            .ok_or_else(|| format!("read out of bounds at {place:06X} ({size} bytes)"))
    }

    pub fn u8(&self, place: u32, count: usize) -> CResult<Vec<u8>> {
        Ok(self.bytes(place, count)?.to_vec())
    }

    pub fn s8(&self, place: u32, count: usize) -> CResult<Vec<i8>> {
        Ok(self
            .bytes(place, count)?
            .iter()
            .map(|byte| *byte as i8)
            .collect())
    }

    pub fn u16(&self, place: u32, count: usize) -> CResult<Vec<u16>> {
        read_u16s(self.bytes(place, count * 2)?)
    }

    pub fn s16(&self, place: u32, count: usize) -> CResult<Vec<i16>> {
        let mut out = Vec::with_capacity(count);
        let data = self.bytes(place, count * 2)?;
        for at in (0..data.len()).step_by(2) {
            out.push(read_s16(data, at)?);
        }
        Ok(out)
    }

    pub fn u24(&self, place: u32, count: usize) -> CResult<Vec<u32>> {
        let data = self.bytes(place, count * 3)?;
        let mut out = Vec::with_capacity(count);
        for at in (0..data.len()).step_by(3) {
            out.push(
                u32::from(data[at])
                    | (u32::from(data[at + 1]) << 8)
                    | (u32::from(data[at + 2]) << 16),
            );
        }
        Ok(out)
    }

    pub fn u32(&self, place: u32, count: usize) -> CResult<Vec<u32>> {
        let data = self.bytes(place, count * 4)?;
        let mut out = Vec::with_capacity(count);
        for at in (0..data.len()).step_by(4) {
            out.push(read_u32(data, at)?);
        }
        Ok(out)
    }

    pub fn unpack(&self, place: u32) -> CResult<Vec<u8>> {
        Ok(self.unpack_size(place)?.0)
    }

    pub fn unpack_size(&self, place: u32) -> CResult<(Vec<u8>, usize)> {
        let d = &self.data;
        let o = self.offset(place)?;
        let word = u16::from_le_bytes([
            *d.get(o).ok_or("unpack: start out of bounds")?,
            *d.get(o + 1).ok_or("unpack: start out of bounds")?,
        ]);
        let mut end = o + 2 + usize::from(word);
        let end_byte = *d.get(end).ok_or("unpack: block end out of bounds")?;
        let wide = end_byte & 0xC0 != 0;
        let (back, shift) = if wide { (0x7FFu16, 3u16) } else { (0xFFFu16, 4u16) };
        let mut i = o + 2;
        let mut out: Vec<u8> = Vec::new();
        let mut left = 8usize;
        loop {
            while i != end {
                let flags = *d.get(i).ok_or("unpack: flags out of bounds")?;
                i += 1;
                let items = left;
                left = 8;
                for bit in 0..items {
                    if (flags >> bit) & 1 != 0 {
                        let lo = *d.get(i).ok_or("unpack: word out of bounds")?;
                        let hi = *d.get(i + 1).ok_or("unpack: word out of bounds")?;
                        i += 2;
                        let word = u16::from(lo) | (u16::from(hi) << 8);
                        let distance = usize::from(word & back);
                        let start = out
                            .len()
                            .checked_sub(distance)
                            .ok_or("unpack: back reference before start")?;
                        let length = usize::from((word >> 8) >> shift) + 3;
                        for k in 0..length {
                            let value = *out
                                .get(start + k)
                                .ok_or("unpack: back reference out of range")?;
                            out.push(value);
                        }
                    } else {
                        let value = *d.get(i).ok_or("unpack: literal out of bounds")?;
                        i += 1;
                        out.push(value);
                    }
                }
            }
            let end_byte = *d.get(end).ok_or("unpack: block end out of bounds")?;
            let items = usize::from(end_byte & 0x3F);
            if items == 0 {
                return Ok((out, end + 1 - o));
            }
            left = items;
            i = end + 3;
            let lo = *d.get(end + 1).ok_or("unpack: next end out of bounds")?;
            let hi = *d.get(end + 2).ok_or("unpack: next end out of bounds")?;
            end = o + usize::from(lo) + (usize::from(hi) << 8);
        }
    }
}

/// Pure-Rust SHA-1, lowercase hex.
#[must_use]
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let at = i * 4;
            *word = u32::from_be_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, word) in w.iter().enumerate() {
            let (f, k) = if i < 20 {
                ((b & c) | ((!b) & d), 0x5A82_7999u32)
            } else if i < 40 {
                (b ^ c ^ d, 0x6ED9_EBA1)
            } else if i < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC)
            } else {
                (b ^ c ^ d, 0xCA62_C1D6)
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_standard_vectors() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn cartridge_address_and_reads_are_checked() {
        let mut data = vec![0u8; 0xC1_0000];
        data[0x100] = 0x34;
        data[0x101] = 0x12;
        let digest = sha1_hex(&data);
        let rom = Cartridge {
            data,
            version: Version::Us,
            jp: false,
        };
        assert_eq!(rom.u16(0xC0_0100, 1).expect("u16"), vec![0x1234]);
        assert_eq!(rom.ver(1, 2), 1);
        assert_eq!(rom.u8(0xC0_0100, 2).expect("bytes"), vec![0x34, 0x12]);
        assert!(rom.u8(0xB0_0000, 1).is_err());
        assert_eq!(digest.len(), 40);
    }
}

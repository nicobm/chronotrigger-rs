//! Safe little-endian reader and fixed-size record parsing for `game.dat`
//! sections. No `unsafe` casts: every field is read explicitly.

use super::format::DataError;

/// A fixed-layout structure read from a section. `SIZE` must equal the C
/// `sizeof` of the reference record, including explicit padding.
pub trait DataRecord: Sized {
    const SIZE: usize;

    fn read(reader: &mut Reader<'_>) -> Option<Self>;
}

impl DataRecord for u8 {
    const SIZE: usize = 1;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.u8()
    }
}

impl DataRecord for i8 {
    const SIZE: usize = 1;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.i8()
    }
}

impl DataRecord for u16 {
    const SIZE: usize = 2;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.u16()
    }
}

impl DataRecord for i16 {
    const SIZE: usize = 2;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.i16()
    }
}

impl DataRecord for u32 {
    const SIZE: usize = 4;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.u32()
    }
}

impl DataRecord for i32 {
    const SIZE: usize = 4;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.i32()
    }
}

impl DataRecord for u64 {
    const SIZE: usize = 8;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.u64()
    }
}

impl DataRecord for i64 {
    const SIZE: usize = 8;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        reader.i64()
    }
}

/// Fixed arrays of records, read in order. Used for the reference's fixed-size
/// rows and nested arrays (for example `u8[8][8]` or `Cell[32][32]`).
impl<T: DataRecord, const N: usize> DataRecord for [T; N] {
    const SIZE: usize = T::SIZE * N;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let mut items = Vec::with_capacity(N);
        for _ in 0..N {
            items.push(T::read(reader)?);
        }
        items.try_into().ok()
    }
}

/// Bounds-checked little-endian cursor.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    #[must_use]
    pub fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.at)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    pub fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }

    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        self.take(n)
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(*self.take(1)?.first()?)
    }

    pub fn i8(&mut self) -> Option<i8> {
        Some(self.u8()? as i8)
    }

    pub fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }

    pub fn u32(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Option<i32> {
        Some(self.u32()? as i32)
    }

    pub fn u64(&mut self) -> Option<u64> {
        let b = self.take(8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn i64(&mut self) -> Option<i64> {
        Some(self.u64()? as i64)
    }

    /// A fixed array of `N` bytes.
    pub fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let slice = self.take(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Some(out)
    }

    pub fn finish(&self) -> bool {
        self.at == self.bytes.len()
    }
}

/// Parses every `T::SIZE`-byte record in `bytes`, requiring whole records.
pub fn parse_records<T: DataRecord>(bytes: &[u8]) -> Result<Vec<T>, DataError> {
    if T::SIZE == 0 || !bytes.len().is_multiple_of(T::SIZE) {
        return Err(DataError::WrongShape {
            name: String::from("<records>"),
            expected: T::SIZE,
            found: bytes.len(),
            expected_count: 0,
            found_count: 0,
        });
    }
    let count = bytes.len() / T::SIZE;
    let mut out = Vec::with_capacity(count);
    let mut reader = Reader::new(bytes);
    for _ in 0..count {
        let record = T::read(&mut reader).ok_or(DataError::WrongShape {
            name: String::from("<records>"),
            expected: T::SIZE,
            found: T::SIZE,
            expected_count: count as u32,
            found_count: 0,
        })?;
        out.push(record);
    }
    if !reader.finish() {
        return Err(DataError::WrongShape {
            name: String::from("<records>"),
            expected: T::SIZE,
            found: reader.at(),
            expected_count: count as u32,
            found_count: 0,
        });
    }
    Ok(out)
}

/// A byte record (used for tables whose rows are raw bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawByte(pub u8);

impl DataRecord for RawByte {
    const SIZE: usize = 1;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self(reader.u8()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_reads_little_endian_fields() {
        let bytes = [0x34, 0x12, 0x78, 0x56, 0x34, 0x12, 0xff];
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.u16(), Some(0x1234));
        assert_eq!(reader.u32(), Some(0x1234_5678));
        assert_eq!(reader.i8(), Some(-1));
        assert!(reader.finish());
    }

    #[test]
    fn parse_records_rejects_partial_row() {
        let bytes = [1u8, 2, 3];
        let result: Result<Vec<u16>, _> = parse_records(&bytes);
        assert!(result.is_err());
    }
}

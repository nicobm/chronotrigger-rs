//! Small little-endian byte helpers shared by the converter parts.

use crate::convert::CResult;

pub fn read_u16(data: &[u8], at: usize) -> CResult<u16> {
    let pair = data
        .get(at..at + 2)
        .ok_or_else(|| format!("read_u16 out of bounds at {at}"))?;
    Ok(u16::from_le_bytes([pair[0], pair[1]]))
}

pub fn read_s16(data: &[u8], at: usize) -> CResult<i16> {
    Ok(read_u16(data, at)? as i16)
}

pub fn read_u32(data: &[u8], at: usize) -> CResult<u32> {
    let word = data
        .get(at..at + 4)
        .ok_or_else(|| format!("read_u32 out of bounds at {at}"))?;
    Ok(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

pub fn read_u16s(data: &[u8]) -> CResult<Vec<u16>> {
    let (chunks, rest) = data.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(format!("{} bytes are not whole u16 values", data.len()));
    }
    Ok(chunks
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect())
}

pub fn read_s16s(data: &[u8]) -> CResult<Vec<i16>> {
    let (chunks, rest) = data.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(format!("{} bytes are not whole s16 values", data.len()));
    }
    Ok(chunks
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect())
}

pub fn read_u32s(data: &[u8]) -> CResult<Vec<u32>> {
    let (chunks, rest) = data.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(format!("{} bytes are not whole u32 values", data.len()));
    }
    Ok(chunks.iter().map(|word| u32::from_le_bytes(*word)).collect())
}

pub fn pack_u16s(values: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 2);
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

pub fn pack_s16s(values: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 2);
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

pub fn pack_u32s(values: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 4);
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// Writes one value in the given Python-struct-style integer kind.
pub fn push_number(out: &mut Vec<u8>, kind: &str, value: i64) -> CResult<()> {
    match kind {
        "u8" | "B" => {
            let v = u8::try_from(value).map_err(|_| format!("u8 out of range: {value}"))?;
            out.push(v);
        }
        "s8" | "b" => {
            let v = i8::try_from(value).map_err(|_| format!("s8 out of range: {value}"))?;
            out.push(v as u8);
        }
        "u16" | "H" => {
            let v = u16::try_from(value).map_err(|_| format!("u16 out of range: {value}"))?;
            out.extend_from_slice(&v.to_le_bytes());
        }
        "s16" | "h" => {
            let v = i16::try_from(value).map_err(|_| format!("s16 out of range: {value}"))?;
            out.extend_from_slice(&v.to_le_bytes());
        }
        "u32" | "I" => {
            let v = u32::try_from(value).map_err(|_| format!("u32 out of range: {value}"))?;
            out.extend_from_slice(&v.to_le_bytes());
        }
        "s32" | "i" => {
            let v = i32::try_from(value).map_err(|_| format!("s32 out of range: {value}"))?;
            out.extend_from_slice(&v.to_le_bytes());
        }
        other => return Err(format!("unknown number kind: {other}")),
    }
    Ok(())
}

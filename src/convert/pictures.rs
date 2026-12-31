//! `pictures.py`: the cartridge's art and maps decoded into what the game uses.

use crate::convert::CResult;

/// Tiles of 1, 2, 3 or 4 bit planes as a byte a dot.
pub fn tiles(data: &[u8], planes: u32) -> CResult<Vec<u8>> {
    if !(1..=4).contains(&planes) || !data.len().is_multiple_of(planes as usize * 8) {
        return Err(format!(
            "{} bytes are not whole tiles of {planes} planes",
            data.len()
        ));
    }
    let stride = planes as usize * 8;
    let mut out = Vec::with_capacity(data.len() / stride * 64);
    for tile in (0..data.len()).step_by(stride) {
        for row in 0..8 {
            let mut line = [0u8; 4];
            for (plane, slot) in line.iter_mut().take(planes as usize).enumerate() {
                let pair = plane & !1;
                let alone = pair + 1 == planes as usize;
                let index = tile
                    + pair * 8
                    + if alone { row } else { row * 2 + (plane & 1) };
                *slot = data[index];
            }
            for dot in (0..8).rev() {
                let mut value = 0u8;
                for (plane, bits) in line.iter().take(planes as usize).enumerate() {
                    value |= ((bits >> dot) & 1) << plane;
                }
                out.push(value);
            }
        }
    }
    Ok(out)
}

/// Map cells from the cartridge's 16-bit ones.
#[must_use]
pub fn cells(words: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 6);
    for word in words {
        out.extend_from_slice(&(word & 0x3FF).to_le_bytes());
        out.push(((word >> 10) & 7) as u8);
        out.push(((word >> 13) & 1) as u8);
        out.push(((word >> 14) & 1) as u8);
        out.push((word >> 15) as u8);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_decode_four_planes_and_cells_pack_six_bytes() {
        let data = vec![0x80u8; 32];
        let dots = tiles(&data, 4).expect("tiles");
        assert_eq!(dots.len(), 64);
        assert_eq!(cells(&[0x0401]), vec![1, 0x00, 1, 0, 0, 0]);
    }
}

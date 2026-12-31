//! `field_numbers.py`: numbers that the field, the battle's display, the
//! menus and the scenes reckon with (`src/data/field_numbers_tables.h`).
//! Both versions have the same.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

const SLOPES: usize = 22;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "ground_slopes",
        "quarter_directions",
        "facing_of_angle",
        "sine_table",
        "fine_sine_table",
        "random_numbers",
        "small_wave_offsets",
    ]);

    let shifts = rom.u8(0xC0_9BF5, SLOPES)?;
    let beginnings = rom.u8(0xC0_9C0B, SLOPES)?;
    let sides = rom.u8(0xC0_9C21, SLOPES)?;
    let rows = slope_rows(&shifts, &beginnings, &sides)?;
    pack.records("ground_slopes", "4B", &rows)?;
    pack.raw("quarter_directions", rom.bytes(0xC0_F300, 1024)?, 32)?;
    pack.numbers_u8("facing_of_angle", &rom.u8(0xC0_F700, 256)?)?;
    pack.numbers_i8("sine_table", &rom.s8(0xC0_F800, 256)?)?;
    pack.numbers_u8("fine_sine_table", &rom.u8(0xC0_F900, 1024)?)?;
    pack.numbers_u8("random_numbers", &rom.u8(0xC0_FE00, 256)?)?;
    pack.numbers_i16("small_wave_offsets", &rom.s16(0xC0_FF30, 64)?)?;
    Ok(())
}

fn slope_rows(shifts: &[u8], beginnings: &[u8], sides: &[u8]) -> CResult<Vec<[i64; 4]>> {
    if shifts.len() != beginnings.len() || shifts.len() != sides.len() {
        return Err("ground slopes: lengths differ".to_owned());
    }
    Ok(shifts
        .iter()
        .zip(beginnings.iter())
        .zip(sides.iter())
        .map(|((&shift, &beginning), &side)| {
            [
                i64::from(shift & 7),
                i64::from(shift >> 7),
                i64::from(beginning),
                i64::from(u8::from(side != 0)),
            ]
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_rows_split_shift_and_side() {
        let rows = slope_rows(&[0x83, 0x45], &[10, 20], &[0, 7]).expect("rows");
        assert_eq!(rows, vec![[3, 1, 10, 0], [5, 0, 20, 1]]);
    }
}

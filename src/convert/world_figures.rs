//! `world_figures.py`: the numbers of the world maps: sines, directions,
//! chance, speeds, pictures by the way one looks. The game goes by the US
//! version's.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const WAYS: usize = 4;

fn pairs(values: &[i16]) -> CResult<Vec<[i64; 2]>> {
    let (chunks, rest) = values.as_chunks::<2>();
    if !rest.is_empty() {
        return Err("world_figures: odd number of values for pairs".to_owned());
    }
    Ok(chunks
        .iter()
        .map(|pair| [i64::from(pair[0]), i64::from(pair[1])])
        .collect())
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "world_quarter_directions",
        "world_facing_of_angle",
        "world_sines",
        "world_fine_sines",
        "world_chance_numbers",
        "world_noise",
    ]);
    pack.raw("world_quarter_directions", rom.bytes(0xC0F300, 32 * 32)?, 1)?;
    pack.raw("world_facing_of_angle", rom.bytes(0xC0F700, 256)?, 1)?;
    pack.raw("world_sines", rom.bytes(0xC0F800, 256)?, 1)?;
    pack.raw("world_fine_sines", rom.bytes(0xC0F900, 1024)?, 1)?;
    pack.raw("world_chance_numbers", rom.bytes(0xC0FE00, 256)?, 1)?;
    pack.numbers_i16("world_noise", &rom.s16(0xC00000, 224)?)?;

    pack.raw("world_way_to_look", rom.bytes(0xC22509, WAYS)?, 1)?;
    pack.raw("world_walking_pictures", rom.bytes(0xC2397F, WAYS * 2)?, 2)?;
    pack.raw("world_standing_pictures", rom.bytes(0xC239AA, WAYS)?, 1)?;
    pack.records(
        "world_epoch_speeds",
        "hh",
        &pairs(&rom.s16(0xC24899, WAYS * 2)?)?,
    )?;
    pack.raw("world_epoch_pictures", rom.bytes(0xC248C5, 2 * WAYS)?, WAYS)?;
    pack.records(
        "world_dactyl_speeds",
        "hh",
        &pairs(&rom.s16(0xC25037, WAYS * 2)?)?,
    )?;
    pack.raw("world_dactyl_pictures", rom.bytes(0xC25047, WAYS)?, 1)?;
    pack.records(
        "world_dactyl_shadows",
        "hH",
        &pairs(&rom.s16(0xC2508F, 4)?)?,
    )?;
    pack.records(
        "world_wing_places",
        "hh",
        &pairs(&rom.s16(0xC2543C, WAYS * 2 * 2)?)?,
    )?;
    pack.raw("world_wing_pictures", rom.bytes(0xC2548C, 2 * WAYS)?, WAYS)?;

    let speeds = rom.u32(0xC6F640, 16 * 2)?;
    let signed_pairs = speeds
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let one = i64::from(pair[0]);
            let two = i64::from(pair[1]);
            let one = if one >= 0x8000_0000 {
                one - 0x1_0000_0000
            } else {
                one
            };
            let two = if two >= 0x8000_0000 {
                two - 0x1_0000_0000
            } else {
                two
            };
            [one, two]
        })
        .collect::<Vec<[i64; 2]>>();
    pack.records("world_chance_speeds", "ii", &signed_pairs)?;
    pack.raw("world_ground_tilts", rom.bytes(0xC6EB23, 24)?, 1)?;
    pack.raw(
        "world_dot_patterns",
        rom.bytes(rom.ver(0xC27C28, 0xC27B7C), 4 * 8)?,
        8,
    )?;
    pack.raw(
        "world_name_sprites",
        rom.bytes(rom.ver(0xC257B0, 0xC257B9), 9)?,
        1,
    )?;
    pack.raw(
        "world_name_offsets",
        rom.bytes(rom.ver(0xC257B9, 0xC257C2), 9)?,
        1,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_keep_pairs_of_signed_values() {
        let result = pairs(&[-1, 2, 3, -4]).expect("pairs");
        assert_eq!(result, vec![[-1, 2], [3, -4]]);
        assert!(pairs(&[1, 2, 3]).is_err());
    }
}

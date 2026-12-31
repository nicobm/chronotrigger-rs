//! `battle_party.py`: growth, waits, the battles that play by themselves (src/data/battle_party_tables.h).

use crate::convert::cartridge::Cartridge;
use crate::convert::items::{cut, NONE};
use crate::convert::pack::Pack;
use crate::convert::CResult;

pub const CHARACTERS: usize = 7;
pub const MEMBERS: usize = 3;
pub const SHOWS: usize = 3;
pub const MENU_WAITS: i64 = 1;
pub const MENU_ANSWERED: i64 = 3;
pub const ORDER_NONE: i64 = 0;
pub const ORDER_TECHNIQUE: i64 = 2;
pub const BANK: u32 = 0xFD_0000;

/// One member's order: menu, kind, target, two partners, number.
pub fn order(of: &[u8]) -> CResult<[i64; 6]> {
    let bytes: [u8; 7] = of
        .try_into()
        .map_err(|_| format!("an order is {} bytes, not 7", of.len()))?;
    let [menu, kind, _second, target, _fifth, partners, number] = bytes;
    if menu != 0x41 {
        if menu != 0x01 {
            return Err(format!("order menu {menu:02X}"));
        }
        return Ok([
            MENU_WAITS,
            ORDER_NONE,
            0,
            i64::from(NONE),
            i64::from(NONE),
            0,
        ]);
    }
    if kind & 0xF0 != 0x20 {
        return Err(format!("order kind {kind:02X}"));
    }
    let low = partners & 0x0F;
    let high = partners >> 4;
    let both = [
        if low == 0x0F { i64::from(NONE) } else { i64::from(low) },
        if high == 0x0F {
            i64::from(NONE)
        } else {
            i64::from(high)
        },
    ];
    Ok([
        MENU_ANSWERED,
        ORDER_TECHNIQUE,
        i64::from(target),
        both[0],
        both[1],
        i64::from(number),
    ])
}

fn numbers_i64<T: Copy + Into<i64>>(rows: &[Vec<T>]) -> Vec<Vec<i64>> {
    rows.iter()
        .map(|row| row.iter().map(|&value| value.into()).collect())
        .collect()
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "hit_point_gains",
        "magic_point_gains",
        "growth_of_characters",
        "experience_for_level",
        "points_for_technique",
        "wait_added_by_speed",
        "show_points",
        "show_orders",
        "battle_random_numbers",
    ]);
    for (name, us, jp) in [
        ("hit_point_gains", 0xCC258Au32, 0xCC2247u32),
        ("magic_point_gains", 0xCC25C2, 0xCC227F),
    ] {
        let data = rom.u8(rom.ver(us, jp), 8 * CHARACTERS)?;
        let rows = numbers_i64(&cut(&data, 8));
        pack.records_vec(name, "8B", &rows)?;
    }
    let data = rom.u8(rom.ver(0xCC25FA, 0xCC22B7), 7 * CHARACTERS)?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for row in cut(&data, 7) {
        if row.len() != 7 {
            return Err("short character growth row".to_owned());
        }
        rows.push(vec![
            i64::from(row[0]),
            i64::from(row[1]),
            i64::from(row[2]),
            i64::from(row[5]),
            i64::from(row[3]),
            i64::from(row[4]),
            i64::from(row[6]),
        ]);
    }
    pack.records_vec("growth_of_characters", "7B", &rows)?;
    pack.numbers_u16(
        "experience_for_level",
        &rom.u16(rom.ver(0xCC2632, 0xCC22EF), 100)?,
    )?;
    let data = rom.u16(rom.ver(0xCC26FA, 0xCC23B7), 8 * CHARACTERS)?;
    let rows: Vec<Vec<i64>> = cut(&data, 8)
        .iter()
        .map(|row| row.iter().map(|&value| i64::from(value)).collect())
        .collect();
    pack.records_vec("points_for_technique", "8H", &rows)?;
    let data = rom.s8(rom.ver(0xCC2E31, 0xCC2D5B), 8 * 16)?;
    let rows: Vec<Vec<i64>> = cut(&data, 16)
        .iter()
        .map(|row| row.iter().map(|&value| i64::from(value)).collect())
        .collect();
    pack.records_vec("wait_added_by_speed", "16b", &rows)?;

    let show_places = rom.u16(0xFDB99C, SHOWS)?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for at in show_places {
        let data = rom.u16(BANK + u32::from(at), 4 * CHARACTERS)?;
        rows.push(data.into_iter().map(i64::from).collect());
    }
    pack.records_vec("show_points", "28H", &rows)?;

    let show_places = rom.u16(0xFDB957, SHOWS)?;
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for at in show_places {
        let data = rom.u8(BANK + u32::from(at), 7 * MEMBERS)?;
        let mut row: Vec<i64> = Vec::new();
        for one in cut(&data, 7) {
            if one.len() != 7 {
                return Err("short show order row".to_owned());
            }
            row.extend_from_slice(&order(&one)?);
        }
        rows.push(row);
    }
    pack.records_vec("show_orders", "18B", &rows)?;
    pack.numbers_u8("battle_random_numbers", &rom.u8(0xFDBA61, 256)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_maps_wait_and_technique() {
        assert_eq!(
            order(&[0x01, 0, 0, 0, 0, 0, 9]).expect("wait"),
            [MENU_WAITS, ORDER_NONE, 0, i64::from(NONE), i64::from(NONE), 0]
        );
        assert_eq!(
            order(&[0x41, 0x25, 0, 3, 0, 0xF5, 7]).expect("technique"),
            [MENU_ANSWERED, ORDER_TECHNIQUE, 3, 5, i64::from(NONE), 7]
        );
        assert!(order(&[0x02, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(order(&[0x41, 0x10, 0, 0, 0, 0, 0]).is_err());
    }
}

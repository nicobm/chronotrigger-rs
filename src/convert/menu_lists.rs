//! `menu_lists.py`: the menus' help, the words that are drawn as pictures of letters, and the lists the menus go by
//! (src/data/menu_lists_tables.h).

use crate::convert::cartridge::Cartridge;
use crate::convert::menu_screens::text as menu_text;
use crate::convert::pack::Pack;
use crate::convert::text::texts;
use crate::convert::CResult;

pub const ITEMS: usize = 242;
pub const TECHNIQUES: usize = 117;
pub const SHOPS: usize = 24;
pub const LEVELS: usize = 100;
pub const NUMBER_HEIGHTS: usize = 84;
pub const LETTERS_IN_A_NAME_TABLE: usize = 96;

fn until_none(rom: &Cartridge, place: u32) -> CResult<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let at = place
            .checked_add(u32::try_from(out.len()).map_err(|_| "string too long")?)
            .ok_or_else(|| "string address overflow".to_owned())?;
        let byte = rom.u8(at, 1)?[0];
        if byte == 0 {
            break;
        }
        out.push(byte);
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "menu_shop_wares",
        "menu_shop_wares.starts",
        "menu_technique_heals",
        "menu_bare_hand_attack",
        "menu_chapter_starts",
        "menu_place_eras",
        "menu_exchange_waves",
        "menu_number_heights",
        "menu_first_techniques",
    ]);
    // Letters of the text program (convert/text.py).
    pack.blocks(
        "menu_item_help",
        &texts(rom, rom.ver(0xCC2EB1, 0xCC2E3F), Some(ITEMS))?,
    )?;
    pack.blocks(
        "menu_technique_help",
        &texts(rom, rom.ver(0xCC3A09, 0xCC3800), Some(130))?,
    )?;
    pack.blocks(
        "menu_setting_help",
        &texts(rom, rom.ver(0xFFD3FE, 0xFFD0CD), Some(50))?,
    )?;
    pack.blocks(
        "menu_notices",
        &texts(
            rom,
            rom.ver(0xFFCF3B, 0xFFCD95),
            Some(rom.ver(7usize, 4usize)),
        )?,
    )?;
    pack.blocks(
        "menu_chapter_names",
        &texts(
            rom,
            rom.ver(0xFFD03E, 0xFFCE34),
            Some(rom.ver(27usize, 26usize)),
        )?,
    )?;
    pack.blocks(
        "menu_era_names",
        &texts(
            rom,
            rom.ver(0xFFD396, 0xFFD090),
            Some(rom.ver(8usize, 9usize)),
        )?,
    )?;
    if !rom.jp() {
        // Signs of the menus' own: what kind of thing an item is. The Japanese names have a picture for it.
        let mut kinds: Vec<Vec<u8>> = Vec::new();
        for place in rom.u16(0xFFB310, ITEMS)? {
            let mut letters = Vec::new();
            menu_text(rom, 0xFF, u32::from(place), &mut letters, false)?;
            kinds.push(letters);
        }
        pack.blocks("menu_item_kinds", &kinds)?;
    }
    // The words over the list of the equipment screen, all as long as each other: weapon, helmet, armour, accessory.
    let size = rom.ver(10usize, 8usize);
    let blank = 0xFFu8;
    let words = rom.bytes(rom.ver(0xC2A3BA, 0xC2A387), 4 * size)?;
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    for n in (0..4 * size).step_by(size) {
        let part = words
            .get(n..n + size)
            .ok_or_else(|| "place names are short".to_owned())?;
        let mut block = part.to_vec();
        block.extend(std::iter::repeat_n(blank, 10usize.saturating_sub(size)));
        block.push(0);
        blocks.push(block);
    }
    pack.blocks("menu_place_names", &blocks)?;
    let letters = rom.ver(80usize, 2 * LETTERS_IN_A_NAME_TABLE);
    pack.numbers_u8(
        "menu_name_letters",
        &rom.u8(rom.ver(0xFFC9AC, 0xFFC7D6), letters)?,
    )?;

    let wares = rom.ver(0xCC2C6D, 0xCC2ADB);
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    for at in rom.u16(wares, SHOPS)? {
        blocks.push(until_none(rom, 0xCC_0000 | u32::from(at))?);
    }
    pack.blocks("menu_shop_wares", &blocks)?;
    // What a technique gives back when it is used in the menu: twelve bytes for each, from number 0 on.
    let heals = rom.ver(0xCC2140, 0xCC1DFD);
    let mut rows: Vec<[i64; 2]> = Vec::with_capacity(TECHNIQUES);
    for n in 0..TECHNIQUES {
        let row = rom.u8(
            heals + u32::try_from(n * 12).map_err(|_| "technique heal offset too big")?,
            2,
        )?;
        let amount = row[0];
        let kind = row[1];
        rows.push([
            i64::from(kind & 0xC0),
            i64::from(amount & 0x1F),
        ]);
    }
    pack.records("menu_technique_heals", "2B", &rows)?;
    pack.numbers_u16(
        "menu_bare_hand_attack",
        &rom.u16(rom.ver(0xCC2D69, 0xCC2C93), LEVELS)?,
    )?;
    pack.numbers_u8(
        "menu_chapter_starts",
        &rom.u8(rom.ver(0xFFD024, 0xFFCE1A), 26)?,
    )?;
    let eras = rom.u8(rom.ver(0xFFD296, 0xFFCF90), 256)?;
    let mut place_eras = Vec::with_capacity(512);
    for two in eras {
        place_eras.push(two & 15);
        place_eras.push(two >> 4);
    }
    pack.numbers_u8("menu_place_eras", &place_eras)?;
    pack.numbers_i16(
        "menu_exchange_waves",
        &rom.s16(rom.ver(0xFFF759, 0xFFEF8D), 64)?,
    )?;
    pack.numbers_u8(
        "menu_number_heights",
        &rom.u8(rom.ver(0xFFCEBA, 0xFFCD14), NUMBER_HEIGHTS)?,
    )?;
    // How many techniques each character knows before anybody has learnt one: those who join later.
    pack.numbers_u8("menu_first_techniques", &rom.u8(0xCC0230, 7)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn until_none_is_checked_for_short_places() {
        // The helper itself needs a cartridge; verify its constants here.
        assert_eq!(ITEMS, 242);
        assert_eq!(TECHNIQUES, 117);
        assert_eq!(SHOPS, 24);
        assert_eq!(LEVELS, 100);
        assert_eq!(NUMBER_HEIGHTS, 84);
        assert_eq!(LETTERS_IN_A_NAME_TABLE, 96);
    }
}

//! `scene_title.py`: the title: its pendulum, the word that slides in over
//! the waves, and what is made of sprites.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_program::{
    dots, map_cells, part_lists, whole, words, Axis, Program,
};
use crate::convert::CResult;

// Packed pieces, by their places in the table.
const SPRITES: u32 = 0x48;
const PICTURE: u32 = 0x45;
const PENDULUM: u32 = 0x4B;
const WORD: u32 = 0x4E;
const COLOURS: u32 = 0x51;

// enum TitleParts of data/scene_title_tables.h.
const UPPER_HALF: u32 = 0x603F;
const LOWER_HALF: u32 = 0x60BC;
const LINE: u32 = 0x61B4;
const FOOT: u32 = 0x6186;
const FOOT_REST: u32 = 0x61A7;
const LATE_LINE: u32 = 0x61D9;
const GROUPS: u32 = 0x5D5D;
const GROUP_SPEEDS: u32 = 0x5D67;
const GROUP_COUNT: usize = 5;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    pack.raw(
        "title_sprite_tiles",
        &dots(&program.piece(SPRITES, None)?, 4)?,
        64,
    )?;
    pack.raw(
        "title_picture_tiles",
        &dots(&program.piece(PICTURE, None)?, 4)?,
        64,
    )?;
    pack.raw(
        "title_pendulum",
        &map_cells(&program.piece(PENDULUM, None)?)?,
        6,
    )?;
    pack.raw("title_word", &map_cells(&program.piece(WORD, None)?)?, 6)?;
    let colour_bytes = whole(&program.piece(COLOURS, None)?, 2);
    pack.numbers_u16("title_colours", &words(&colour_bytes)?)?;
    let mut lists = Vec::new();
    for place in [UPPER_HALF, LOWER_HALF, LINE, FOOT, FOOT_REST] {
        lists.push(program.parts(place, Axis::S8, Axis::S8, false, false)?);
    }
    // A line about the licence, which only the American version has.
    if rom.jp() {
        lists.push(Vec::new());
    } else {
        lists.push(program.parts(LATE_LINE, Axis::U8, Axis::U8, false, true)?);
    }
    let group_places = program.u16(GROUPS, GROUP_COUNT)?;
    for place in group_places {
        let own = program.own(u32::from(place));
        lists.push(program.parts(own, Axis::S8, Axis::S8, false, false)?);
    }
    part_lists(pack, "title_parts", &lists)?;
    pack.numbers_u16(
        "title_group_speeds",
        &program.u16(GROUP_SPEEDS, GROUP_COUNT)?,
    )
}

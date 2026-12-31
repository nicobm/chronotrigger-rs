//! `scene_whirl.py`: how the figures of the whirl move.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_program::Program;
use crate::convert::CResult;

const MOTIONS: u32 = 0x7642;
const LOOKS: u32 = 0x771D;
const CHARACTERS: usize = 7;
const QUARTERS: usize = 4;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    pack.numbers_u8("whirl_motions", &program.u8(MOTIONS, CHARACTERS)?)?;
    pack.numbers_u8("whirl_looks", &program.u8(LOOKS, QUARTERS)?)
}

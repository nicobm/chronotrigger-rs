//! `field_screen.py`: what the field draws over a place
//! (`src/data/field_screen_tables.h`): the dialogue window's frames and
//! colours, the hand at its answers, two small sprites, the letters of the
//! credits over a map with their text, and the flight through the tunnel.

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::tiles;
use crate::convert::CResult;

const DESIGNS: usize = 8;
const FRAME_BYTES: usize = 640;
const CREDITS_SENT: usize = 1024;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "window_frame_tiles",
        "window_design_colours",
        "window_pointer_tiles",
        "small_sprite_tiles",
        "credits_tiles",
        "tunnel_window_sizes",
        "tunnel_flicker_levels",
        "tunnel_ground_reds",
        "tunnel_ground_blues",
        "tunnel_star_blues",
        "tunnel_tint_shades",
    ]);

    let places = rom.u16(0xC0_6EA0, DESIGNS)?;
    let mut frames = Vec::with_capacity(DESIGNS * FRAME_BYTES * 2);
    for place in places {
        let data = rom.bytes(0xFF_0000 | u32::from(place), FRAME_BYTES)?;
        frames.extend_from_slice(&tiles(data, 4)?);
    }
    pack.raw("window_frame_tiles", &frames, FRAME_BYTES * 2)?;
    pack.raw(
        "window_design_colours",
        rom.bytes(0xFF_B212, DESIGNS * 16)?,
        16,
    )?;
    pack.raw(
        "window_pointer_tiles",
        &tiles(rom.bytes(0xFF_9260, 64)?, 2)?,
        64,
    )?;
    pack.raw(
        "small_sprite_tiles",
        &tiles(rom.bytes(0xFF_9CF0, 256)?, 4)?,
        64,
    )?;
    let credits = rom.unpack(0xFD_0000)?;
    let credits_data = credits
        .get(..CREDITS_SENT)
        .ok_or_else(|| format!("credits art has only {} bytes", credits.len()))?;
    pack.raw("credits_tiles", &tiles(credits_data, 2)?, 64)?;

    // Texts end with 0x80, and the last of them with 0xFF. A slash ends a line.
    let mut at = 0xFD_A000u32;
    let texts = parse_credits(|| {
        let letter = rom
            .bytes(at, 1)?
            .first()
            .copied()
            .ok_or_else(|| format!("credits text read failed at {at:06X}"))?;
        at = at
            .checked_add(1)
            .ok_or_else(|| "credits text address overflow".to_owned())?;
        Ok(letter)
    })?;
    pack.blocks("credits_texts", &texts)?;

    pack.numbers_u8("tunnel_window_sizes", &rom.u8(0xFD_DD96, 31)?)?;
    pack.numbers_u8("tunnel_flicker_levels", &rom.u8(0xFD_DDF5, 32)?)?;
    for (name, place, count) in [
        ("tunnel_ground_reds", 0xFD_F001u32, 64usize),
        ("tunnel_ground_blues", 0xFD_F081, 64),
        ("tunnel_star_blues", 0xFD_F101, 16),
        ("tunnel_tint_shades", 0xFD_F181, 32),
    ] {
        pack.numbers_u16(name, &rom.u16(place, count)?)?;
    }
    Ok(())
}

fn parse_credits<F>(mut next: F) -> CResult<Vec<Vec<u8>>>
where
    F: FnMut() -> CResult<u8>,
{
    let mut texts = Vec::new();
    let mut text = Vec::new();
    loop {
        let letter = next()?;
        if letter & 0x80 != 0 {
            texts.push(std::mem::take(&mut text));
            if letter == 0xFF {
                break;
            }
        } else {
            text.push(letter);
        }
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_split_at_high_bits() {
        let data = [b'A', b'B', 0x80, b'C', b'/', b'D', 0xFF];
        let mut at = 0usize;
        let texts = parse_credits(|| {
            let value = *data
                .get(at)
                .ok_or_else(|| "credit test data ended".to_owned())?;
            at += 1;
            Ok(value)
        })
        .expect("credits");
        assert_eq!(texts, vec![b"AB".to_vec(), b"C/D".to_vec()]);
    }
}

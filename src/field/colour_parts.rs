//! `colour_parts.c`: a colour darkened or lightened in some of its three
//! parts: the sums behind the fades.

pub const PART_RED: u8 = 1;
pub const PART_GREEN: u8 = 2;
pub const PART_BLUE: u8 = 4;
pub const PARTS_ALL: u8 = 7;

const PART_BITS: u32 = 5;
const PART_FULL: u32 = 31;
const COLOUR_PARTS: usize = 3;

/// `colour_parts_dark`: the parts by the number a script gives, for a fade
/// toward black.
#[must_use]
pub fn colour_parts_dark(parts: u8) -> u8 {
    const BY_NUMBER: [u8; 7] = [
        PARTS_ALL,
        PART_GREEN | PART_BLUE,
        PART_RED | PART_BLUE,
        PART_BLUE,
        PART_RED | PART_GREEN,
        PART_GREEN,
        PART_RED,
    ];
    let index = usize::from(parts);
    BY_NUMBER
        .get(index)
        .copied()
        .unwrap_or(BY_NUMBER[BY_NUMBER.len() - 1])
}

/// `colour_parts_light`: the parts, in the order of a fade toward white.
#[must_use]
pub fn colour_parts_light(parts: u8) -> u8 {
    const BY_NUMBER: [u8; 7] = [
        PARTS_ALL,
        PART_RED,
        PART_GREEN,
        PART_RED | PART_GREEN,
        PART_BLUE,
        PART_RED | PART_BLUE,
        PART_GREEN | PART_BLUE,
    ];
    let index = usize::from(parts);
    BY_NUMBER
        .get(index)
        .copied()
        .unwrap_or(BY_NUMBER[BY_NUMBER.len() - 1])
}

/// `colour_darken`: each chosen part is multiplied by the level, in 256ths.
#[must_use]
pub fn colour_darken(colour: u16, parts: u8, level: u8) -> u16 {
    let mut result = 0u32;
    for n in 0..COLOUR_PARTS {
        let mut part = (u32::from(colour) >> (PART_BITS as usize * n)) & PART_FULL;
        if (parts >> n) & 1 != 0 {
            part = (part * u32::from(level)) >> 8;
        }
        result |= part << (PART_BITS as usize * n);
    }
    result as u16
}

/// `colour_lighten`: what each chosen part lacks of full strength is
/// multiplied by the level and added.
#[must_use]
pub fn colour_lighten(colour: u16, parts: u8, level: u8) -> u16 {
    let mut result = 0u32;
    for n in 0..COLOUR_PARTS {
        let mut part = (u32::from(colour) >> (PART_BITS as usize * n)) & PART_FULL;
        if (parts >> n) & 1 != 0 {
            part += ((PART_FULL - part) * u32::from(level)) >> 8;
        }
        result |= part << (PART_BITS as usize * n);
    }
    // The original's FieldLightenGreenBlue never puts red back, and
    // FieldLightenRedGreen never puts blue back.
    if parts == PART_GREEN | PART_BLUE {
        result &= !PART_FULL;
    } else if parts == PART_RED | PART_GREEN {
        result &= !(PART_FULL << (PART_BITS * 2));
    }
    result as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_and_colour_sums_work() {
        assert_eq!(colour_parts_dark(0), PARTS_ALL);
        assert_eq!(colour_parts_dark(1), PART_GREEN | PART_BLUE);
        assert_eq!(colour_parts_light(0), PARTS_ALL);
        assert_eq!(colour_parts_light(1), PART_RED);
        assert_eq!(colour_parts_dark(99), PART_RED);
        assert_eq!(colour_parts_light(99), PART_GREEN | PART_BLUE);
        let colour = 0x7FFF;
        assert_eq!(colour_darken(colour, PARTS_ALL, 0), 0);
        assert_eq!(colour_darken(colour, PARTS_ALL, 128), 0x3DEF);
        assert_eq!(colour_darken(colour, 0, 128), colour);
        assert_eq!(colour_lighten(0, PARTS_ALL, 255), 0x7BDE);
        assert_eq!(colour_lighten(0, PART_RED, 255), 0x001E);
        assert_eq!(colour_lighten(0x7FFF, PARTS_ALL, 255), 0x7FFF);
        // Lightening green and blue drops red; red and green drops blue.
        assert_eq!(colour_lighten(0x001F, PART_GREEN | PART_BLUE, 0), 0);
        assert_eq!(colour_lighten(0x7C00, PART_RED | PART_GREEN, 0), 0);
    }
}

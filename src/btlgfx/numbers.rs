//! `battle_numbers.c`: numbers as letters, sine and angles, and names split
//! into letters and marks.

use crate::btlgfx::ways::{Facing, HALF_TURN, Point, QUARTER_TURN};
use crate::data::tables::field::QUARTER_STEPS;

pub const LETTER_BLANK: u8 = 0xFF;
pub const LETTER_ZERO: u8 = 0x73;
pub const LETTER_HAND: u8 = 0x60;
pub const LETTER_ARROW: u8 = 0x7F;
pub const TEXT_WHITE: u8 = 2;
pub const TEXT_YELLOW: u8 = 3;
pub const TEXT_GREY: u8 = 3;
pub const NAME_LETTERS_MOST: usize = 16;
pub const MEMBER_NAME_LETTERS: usize = 5;
pub const KIND_NAME_LETTERS: usize = 11;
pub const LISTED_KINDS: usize = 3;

/// `NameRows`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameRows {
    pub letters: [u8; NAME_LETTERS_MOST],
    pub marks: [u8; NAME_LETTERS_MOST],
}

impl Default for NameRows {
    fn default() -> Self {
        Self {
            letters: [LETTER_BLANK; NAME_LETTERS_MOST],
            marks: [LETTER_BLANK; NAME_LETTERS_MOST],
        }
    }
}

/// `NumberLetters`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NumberLetters {
    pub digits: [u8; 4],
}

fn digit_letter(number: u16) -> u8 {
    LETTER_ZERO + (number % 10) as u8
}

/// `BattleGfxThreeDigits`: three digits with a blank before the hundreds.
#[must_use]
pub fn battle_gfx_three_digits(number: u16) -> NumberLetters {
    NumberLetters {
        digits: [
            LETTER_BLANK,
            digit_letter(number / 100),
            digit_letter(number / 10),
            digit_letter(number),
        ],
    }
}

/// `BattleGfxTwoDigits`: two digits with two blanks before them.
#[must_use]
pub fn battle_gfx_two_digits(number: u16) -> NumberLetters {
    NumberLetters {
        digits: [
            LETTER_BLANK,
            LETTER_BLANK,
            digit_letter(number / 10),
            digit_letter(number),
        ],
    }
}

/// `BattleGfxBlankZeros`: makes the zeros at the front of a number blank.
pub fn battle_gfx_blank_zeros(number: &mut NumberLetters) {
    if number.digits[1] == LETTER_ZERO {
        number.digits[1] = LETTER_BLANK;
    }
    if number.digits[2] == LETTER_ZERO && number.digits[1] == LETTER_BLANK {
        number.digits[2] = LETTER_BLANK;
    }
}

/// `BattleGfxSplitMarks`: splits a name into letters and the marks above
/// them.
#[must_use]
pub fn battle_gfx_split_marks(name: &[u8], count: usize) -> NameRows {
    const WITH_STROKES: u8 = 0x40;
    const WITH_RING: u8 = 0x69;
    const PLAIN: u8 = 0x73;
    const STROKES: u8 = 0x71;
    const RING: u8 = 0x72;
    const FROM_STROKES: u8 = 0x40;
    const FROM_RING: u8 = 0x17;
    let mut rows = NameRows::default();
    for (index, &letter) in name
        .iter()
        .take(count.min(NAME_LETTERS_MOST))
        .enumerate()
    {
        if letter == 0 {
            break;
        }
        if (WITH_STROKES..WITH_RING).contains(&letter) {
            rows.letters[index] = letter.wrapping_add(FROM_STROKES);
            rows.marks[index] = STROKES;
        } else if (WITH_RING..PLAIN).contains(&letter) {
            rows.letters[index] = letter.wrapping_add(FROM_RING);
            rows.marks[index] = RING;
        } else {
            rows.letters[index] = letter;
        }
    }
    rows
}

/// `BattleGfxSineTimes`: a sine times a size, with the table of fine sines.
#[must_use]
pub fn battle_gfx_sine_times(angle: u8, size: i32, fine_sine_table: &[u8]) -> i16 {
    const STEPS_AN_ANGLE: usize = 4;
    let mut sine = i32::from(
        fine_sine_table
            .get(usize::from(angle) * STEPS_AN_ANGLE)
            .copied()
            .unwrap_or(0),
    );
    if angle >= HALF_TURN {
        sine = -sine;
    }
    ((sine * size) >> 8) as i16
}

/// `BattleGfxAngleBetween`: the angle of the way from one point to another.
#[must_use]
pub fn battle_gfx_angle_between(
    from: Point,
    to: Point,
    quarter_directions: &[[u8; QUARTER_STEPS]],
) -> u8 {
    const DOTS_A_STEP: i32 = 8;
    let mut across = i32::from(to.x) - i32::from(from.x);
    let mut down = i32::from(to.y) - i32::from(from.y);
    if across < 0 {
        across = -across;
    }
    if down < 0 {
        down = -down;
    }
    while across >= (QUARTER_STEPS as i32) * DOTS_A_STEP
        || down >= (QUARTER_STEPS as i32) * DOTS_A_STEP
    {
        across /= 2;
        down /= 2;
    }
    let column = usize::try_from(across / DOTS_A_STEP).unwrap_or(0);
    let row = usize::try_from(down / DOTS_A_STEP).unwrap_or(0);
    let angle = quarter_directions
        .get(row)
        .and_then(|line| line.get(column))
        .copied()
        .unwrap_or(0);
    if to.x > from.x {
        if to.y > from.y {
            angle
        } else {
            0u8.wrapping_sub(angle)
        }
    } else if to.y > from.y {
        HALF_TURN.wrapping_sub(angle)
    } else {
        HALF_TURN.wrapping_add(angle)
    }
}

/// `BattleGfxFacingOf`: the facing for an angle.
#[must_use]
pub fn battle_gfx_facing_of(angle: u8, facing_of_angle: &[u8]) -> Option<Facing> {
    Facing::from_u8(*facing_of_angle.get(usize::from(angle))?)
}

/// `shape_sine` (`effect_arithmetic.c`): a true sine, angle 256 to a turn.
#[must_use]
pub fn shape_sine(angle: u8) -> f32 {
    (f32::from(angle) * std::f32::consts::PI / f32::from(HALF_TURN)).sin()
}

/// `shape_cosine`: a true cosine.
#[must_use]
pub fn shape_cosine(angle: u8) -> f32 {
    shape_sine(angle.wrapping_add(QUARTER_TURN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_names_and_zeros_match_the_reference() {
        assert_eq!(battle_gfx_three_digits(5).digits, [0xFF, 0x73, 0x73, 0x78]);
        assert_eq!(battle_gfx_two_digits(42).digits, [0xFF, 0xFF, 0x77, 0x75]);
        let mut number = battle_gfx_three_digits(7);
        battle_gfx_blank_zeros(&mut number);
        assert_eq!(number.digits, [0xFF, 0xFF, 0xFF, 0x7A]);
        let mut number = battle_gfx_three_digits(70);
        battle_gfx_blank_zeros(&mut number);
        assert_eq!(number.digits[1], 0xFF);
        assert_eq!(number.digits[2], 0x7A);
        let rows = battle_gfx_split_marks(&[0x20, 0x40, 0x69, 0], 3);
        assert_eq!(rows.letters[0], 0x20);
        assert_eq!(rows.letters[1], 0x80);
        assert_eq!(rows.marks[1], 0x71);
        assert_eq!(rows.letters[2], 0x80);
        assert_eq!(rows.marks[2], 0x72);
        assert_eq!(rows.letters[3], LETTER_BLANK);
    }

    #[test]
    fn sine_angle_and_facing_use_their_tables() {
        let mut fine = vec![0u8; 1024];
        for (index, slot) in fine.iter_mut().enumerate() {
            *slot = ((index / 4) as u8).wrapping_mul(2);
        }
        assert_eq!(battle_gfx_sine_times(0, 256, &fine), 0);
        assert_eq!(battle_gfx_sine_times(10, 256, &fine), 20);
        assert_eq!(battle_gfx_sine_times(128 + 10, 256, &fine), -20);
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        quarter[0][1] = 64;
        quarter[1][1] = 64;
        let from = Point { x: 0, y: 0 };
        assert_eq!(
            battle_gfx_angle_between(from, Point { x: 8, y: 0 }, &quarter),
            192
        );
        assert_eq!(
            battle_gfx_angle_between(from, Point { x: 8, y: 8 }, &quarter),
            64
        );
        assert_eq!(
            battle_gfx_angle_between(Point { x: 0, y: 0 }, Point { x: 0, y: 8 }, &quarter),
            128
        );
        let facing = vec![
            Facing::Up as u8,
            Facing::Down as u8,
            Facing::Left as u8,
            Facing::Right as u8,
        ];
        assert_eq!(battle_gfx_facing_of(2, &facing), Some(Facing::Left));
        assert_eq!(battle_gfx_facing_of(9, &facing), None);
        assert!((shape_sine(0)).abs() < 1e-6);
        assert!((shape_sine(64) - 1.0).abs() < 1e-5);
        assert!((shape_sine(128)).abs() < 1e-5);
        assert!((shape_cosine(0) - 1.0).abs() < 1e-5);
    }
}

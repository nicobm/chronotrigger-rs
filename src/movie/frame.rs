//! `movie_frame.c`: a frame of a movie unpacked.

#![allow(clippy::needless_range_loop)]

use std::sync::OnceLock;

use crate::movie::{MOVIE_HEIGHT, MOVIE_WIDTH};

const SQUARE: usize = 16;
const BLOCK: usize = 8;
const VALUES: usize = BLOCK * BLOCK;
const BLOCKS: usize = 6;
const HEAD_BYTES: usize = 8;
const FORM: u8 = 2;
const RUNS: usize = 32;
const CODE_BITS: u32 = 16;
const CODES: usize = 1 << CODE_BITS;
const RUN_END: u8 = 0xFF;
const RUN_WRITTEN_OUT: u8 = 0xFE;
const RUN_BITS: u32 = 6;
const STRENGTH_BITS: u32 = 10;

const STRENGTHS_OF: [u8; RUNS] = [
    40, 18, 5, 4, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
];

const PAIR_CODES: &[(u8, u8)] = &[
    (2, 0x03), (4, 0x04), (5, 0x05), (7, 0x06), (8, 0x26), (8, 0x21), (10, 0x0A), (12, 0x1D),
    (12, 0x18), (12, 0x13), (12, 0x10), (13, 0x1A), (13, 0x19), (13, 0x18), (13, 0x17), (14, 0x1F),
    (14, 0x1E), (14, 0x1D), (14, 0x1C), (14, 0x1B), (14, 0x1A), (14, 0x19), (14, 0x18), (14, 0x17),
    (14, 0x16), (14, 0x15), (14, 0x14), (14, 0x13), (14, 0x12), (14, 0x11), (14, 0x10), (15, 0x18),
    (15, 0x17), (15, 0x16), (15, 0x15), (15, 0x14), (15, 0x13), (15, 0x12), (15, 0x11), (15, 0x10),
    (3, 0x03), (6, 0x06), (8, 0x25), (10, 0x0C), (12, 0x1B), (13, 0x16), (13, 0x15), (15, 0x1F),
    (15, 0x1E), (15, 0x1D), (15, 0x1C), (15, 0x1B), (15, 0x1A), (15, 0x19), (16, 0x13), (16, 0x12),
    (16, 0x11), (16, 0x10), (4, 0x05), (7, 0x04), (10, 0x0B), (12, 0x14), (13, 0x14), (5, 0x07),
    (8, 0x24), (12, 0x1C), (13, 0x13), (5, 0x06), (10, 0x0F), (12, 0x12), (6, 0x07), (10, 0x09),
    (13, 0x12), (6, 0x05), (12, 0x1E), (16, 0x14), (6, 0x04), (12, 0x15), (7, 0x07), (12, 0x11),
    (7, 0x05), (13, 0x11), (8, 0x27), (13, 0x10), (8, 0x23), (16, 0x1A), (8, 0x22), (16, 0x19),
    (8, 0x20), (16, 0x18), (10, 0x0E), (16, 0x17), (10, 0x0D), (16, 0x16), (10, 0x08), (16, 0x15),
    (12, 0x1F), (12, 0x1A), (12, 0x19), (12, 0x17), (12, 0x16), (13, 0x1F), (13, 0x1E), (13, 0x1D),
    (13, 0x1C), (13, 0x1B), (16, 0x1F), (16, 0x1E), (16, 0x1D), (16, 0x1C), (16, 0x1B),
];

const END_CODE: (u8, u8) = (2, 0x02);
const WRITTEN_OUT_CODE: (u8, u8) = (6, 0x01);

const PLACE_OF: [u8; VALUES] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// How coarse each strength is stored, by its place.
pub const MOVIE_COARSENESS: [u8; VALUES] = [
    2, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37,
    19, 22, 26, 27, 29, 34, 34, 38, 22, 22, 26, 27, 29, 34, 37, 40,
    22, 26, 27, 29, 32, 35, 40, 48, 26, 27, 29, 32, 35, 40, 48, 58,
    26, 27, 29, 34, 38, 46, 56, 69, 27, 29, 35, 38, 46, 56, 69, 83,
];

#[derive(Clone, Copy, Debug, Default)]
struct Pair {
    run: u8,
    strength: u8,
    bits: u8,
}

struct Tables {
    pairs: Vec<Pair>,
    waves: [[f32; BLOCK]; BLOCK],
}

fn put_code(pairs: &mut [Pair], code: (u8, u8), run: u8, strength: u8) {
    let (bits, value) = code;
    let rest = CODE_BITS - u32::from(bits);
    let base = usize::from(value) << rest;
    let count = 1usize << rest;
    for slot in pairs.iter_mut().skip(base).take(count) {
        *slot = Pair {
            run,
            strength,
            bits,
        };
    }
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut pairs = vec![Pair::default(); CODES];
        let mut code = 0usize;
        for (run, most) in STRENGTHS_OF.iter().enumerate() {
            for strength in 1..=usize::from(*most) {
                if let Some(&entry) = PAIR_CODES.get(code) {
                    put_code(&mut pairs, entry, run as u8, strength as u8);
                }
                code += 1;
            }
        }
        put_code(&mut pairs, END_CODE, RUN_END, 0);
        put_code(&mut pairs, WRITTEN_OUT_CODE, RUN_WRITTEN_OUT, 0);
        let mut waves = [[0.0f32; BLOCK]; BLOCK];
        for (n, row) in waves.iter_mut().enumerate() {
            for (at, value) in row.iter_mut().enumerate() {
                let scale = if n == 0 { 0.125f32.sqrt() } else { 0.5f32 };
                let angle = ((2 * at + 1) * n) as f32 * std::f32::consts::PI / 16.0f32;
                *value = scale * angle.cos();
            }
        }
        Tables { pairs, waves }
    })
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    end: usize,
    held: u32,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            at: HEAD_BYTES,
            end: data.len(),
            held: 0,
            count: 0,
        }
    }

    fn look(&mut self, take: u32) -> u32 {
        while self.count < take {
            let remaining = self.end as isize - self.at as isize;
            let next = if remaining >= 2 {
                u32::from(self.data[self.at]) | (u32::from(self.data[self.at + 1]) << 8)
            } else {
                0
            };
            self.at = self.at.saturating_add(2);
            self.held = (self.held << 16) | next;
            self.count += 16;
        }
        let mask = (1u32 << take) - 1;
        (self.held >> (self.count - take)) & mask
    }

    fn take(&mut self, take: u32) -> u32 {
        let value = self.look(take);
        self.count -= take;
        value
    }

    fn take_signed(&mut self, take: u32) -> i32 {
        let value = self.take(take) as i32;
        let limit = 1i32 << (take - 1);
        if value >= limit {
            value - (1i32 << take)
        } else {
            value
        }
    }
}

fn read_block(bits: &mut Bits<'_>, coarse: i32, strengths: &mut [f32; VALUES]) -> bool {
    let tables = tables();
    strengths.fill(0.0);
    strengths[0] =
        (bits.take_signed(STRENGTH_BITS) * i32::from(MOVIE_COARSENESS[0])) as f32;
    let mut at = 0usize;
    loop {
        let pair = tables.pairs[(bits.look(CODE_BITS) as usize) & (CODES - 1)];
        if pair.bits == 0 {
            return false;
        }
        bits.count -= u32::from(pair.bits);
        if pair.run == RUN_END {
            return true;
        }
        let mut strength = i32::from(pair.strength);
        if pair.run == RUN_WRITTEN_OUT {
            at += bits.take(RUN_BITS) as usize;
            strength = bits.take_signed(STRENGTH_BITS);
        } else {
            at += usize::from(pair.run);
            strength = if bits.take(1) != 0 {
                -strength
            } else {
                strength
            };
        }
        at += 1;
        if at >= VALUES {
            return false;
        }
        let place = usize::from(PLACE_OF[at]);
        strengths[place] = (strength * i32::from(MOVIE_COARSENESS[place]) * coarse) as f32
            / 8.0f32;
    }
}

fn add_waves(strengths: &[f32; VALUES], values: &mut [f32; VALUES], waves: &[[f32; BLOCK]; BLOCK]) {
    let mut rows = [0.0f32; VALUES];
    values.fill(0.0);
    for y in 0..BLOCK {
        for n in 0..BLOCK {
            let strength = strengths[y * BLOCK + n];
            if strength != 0.0f32 {
                for x in 0..BLOCK {
                    rows[y * BLOCK + x] += strength * waves[n][x];
                }
            }
        }
    }
    for n in 0..BLOCK {
        for y in 0..BLOCK {
            for x in 0..BLOCK {
                values[y * BLOCK + x] += rows[n * BLOCK + x] * waves[n][y];
            }
        }
    }
}

fn level(value: f32) -> u32 {
    if value <= 0.0f32 {
        0
    } else if value >= 255.0f32 {
        255
    } else {
        (value + 0.5f32) as u32
    }
}

const RED: usize = 0;
const BLUE: usize = 1;
const BRIGHT: usize = 2;

fn put_square(values: &[[f32; VALUES]; BLOCKS], texels: &mut [u32], x0: usize, y0: usize) {
    for y in 0..SQUARE {
        for x in 0..SQUARE {
            let colour = y / 2 * BLOCK + x / 2;
            let red = values[RED][colour];
            let blue = values[BLUE][colour];
            let bright = values[BRIGHT + y / BLOCK * 2 + x / BLOCK]
                [y % BLOCK * BLOCK + x % BLOCK]
                + 128.0f32;
            let texel = 0xFF00_0000
                | (level(bright + 1.402f32 * red) << 16)
                | (level(bright - 0.3437f32 * blue - 0.7143f32 * red) << 8)
                | level(bright + 1.772f32 * blue);
            if let Some(slot) = texels.get_mut((y0 + y) * MOVIE_WIDTH + x0 + x) {
                *slot = texel;
            }
        }
    }
}

/// `movie_frame_coarse`: how coarse the steps are that the frame's waves were
/// rounded to.
#[must_use]
pub fn movie_frame_coarse(data: &[u8]) -> u32 {
    if data.len() < HEAD_BYTES {
        0
    } else {
        u32::from(data[4])
    }
}

/// `movie_frame_unpack`: unpacks a frame into 320 by 240 RGBA texels.
/// What is missing of a frame stays as it was.
pub fn movie_frame_unpack(data: &[u8], texels: &mut [u32]) {
    if data.len() < HEAD_BYTES || data[6] != FORM {
        return;
    }
    let tables = tables();
    let mut bits = Bits::new(data);
    let coarse = movie_frame_coarse(data) as i32;
    for x in (0..MOVIE_WIDTH).step_by(SQUARE) {
        for y in (0..MOVIE_HEIGHT).step_by(SQUARE) {
            let mut strengths = [0.0f32; VALUES];
            let mut values = [[0.0f32; VALUES]; BLOCKS];
            for block in 0..BLOCKS {
                if !read_block(&mut bits, coarse, &mut strengths) {
                    return;
                }
                add_waves(&strengths, &mut values[block], &tables.waves);
            }
            put_square(&values, texels, x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_bit(bit: u8, words: &mut Vec<u16>, word: &mut u16, held: &mut u32) {
        if bit != 0 {
            *word |= 1 << (15 - *held);
        }
        *held += 1;
        if *held == 16 {
            words.push(*word);
            *word = 0;
            *held = 0;
        }
    }

    fn encode_zero_frame() -> Vec<u8> {
        // Every block has DC 0 and the two-bit end code 0b10.
        let mut words = Vec::new();
        let mut word = 0u16;
        let mut held = 0u32;
        for _ in 0..(20 * 15 * 6) {
            for _ in 0..10 {
                push_bit(0, &mut words, &mut word, &mut held);
            }
            push_bit(1, &mut words, &mut word, &mut held);
            push_bit(0, &mut words, &mut word, &mut held);
        }
        if held != 0 {
            words.push(word);
        }
        let mut bits = Vec::new();
        for word in words {
            bits.extend_from_slice(&word.to_le_bytes());
        }
        let mut frame = vec![0u8; HEAD_BYTES];
        frame[4] = 0;
        frame[6] = FORM;
        frame.extend_from_slice(&bits);
        frame
    }

    #[test]
    fn tables_match_the_strength_counts() {
        let total: usize = STRENGTHS_OF.iter().map(|n| usize::from(*n)).sum();
        assert_eq!(total, PAIR_CODES.len());
        let tables = tables();
        assert_eq!(tables.pairs[0x03 << 14].bits, 2);
        assert_eq!(tables.pairs[0x03 << 14].run, 0);
        assert_eq!(tables.pairs[0x03 << 14].strength, 1);
        assert_eq!(tables.pairs[0x02 << 14].run, RUN_END);
    }

    #[test]
    fn a_zero_frame_unpacks_to_mid_grey() {
        let frame = encode_zero_frame();
        let mut texels = vec![0u32; MOVIE_WIDTH * MOVIE_HEIGHT];
        movie_frame_unpack(&frame, &mut texels);
        assert!(texels.iter().all(|texel| *texel == 0xFF80_8080));
        assert_eq!(movie_frame_coarse(&frame), 0);
        assert_eq!(movie_frame_coarse(&[]), 0);
    }
}

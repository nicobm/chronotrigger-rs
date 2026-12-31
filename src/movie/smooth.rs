//! `movie_smooth.c`: what the packing left in a frame, softened.

#![allow(clippy::needless_range_loop)]

use std::sync::OnceLock;

use crate::movie::frame::MOVIE_COARSENESS;
use crate::movie::{
    COLOUR_HEIGHT, COLOUR_WIDTH, MOVIE_WIDTH, MovieParts, PICTURE_HEIGHT,
};

const BLOCK: usize = 8;
const VALUES: usize = BLOCK * BLOCK;
const HALF: usize = BLOCK / 2;
const STEP: usize = 2;
const ROUND: usize = BLOCK;
const WEAK_PART: f32 = 0.6;

fn half_waves() -> &'static [[[f32; HALF]; HALF]; 2] {
    static WAVES: OnceLock<[[[f32; HALF]; HALF]; 2]> = OnceLock::new();
    WAVES.get_or_init(|| {
        let mut waves = [[[0.0f32; HALF]; HALF]; 2];
        for n in 0..BLOCK {
            for at in 0..HALF {
                let scale = if n == 0 { 0.125f32.sqrt() } else { 0.5f32 };
                let angle = ((2 * at + 1) * n) as f32 * std::f32::consts::PI / 16.0f32;
                waves[n % 2][n / 2][at] = scale * angle.cos();
            }
        }
        waves
    })
}

fn to_waves(rows: &mut [[f32; BLOCK]; BLOCK]) {
    let waves = half_waves();
    let mut made = [[0.0f32; BLOCK]; BLOCK];
    for column in 0..BLOCK {
        for n in 0..HALF {
            let mut even = 0.0f32;
            let mut odd = 0.0f32;
            for y in 0..HALF {
                even += (rows[y][column] + rows[BLOCK - 1 - y][column]) * waves[0][n][y];
                odd += (rows[y][column] - rows[BLOCK - 1 - y][column]) * waves[1][n][y];
            }
            made[2 * n][column] = even;
            made[2 * n + 1][column] = odd;
        }
    }
    *rows = made;
}

fn from_waves(rows: &mut [[f32; BLOCK]; BLOCK]) {
    let waves = half_waves();
    let mut made = [[0.0f32; BLOCK]; BLOCK];
    for column in 0..BLOCK {
        for y in 0..HALF {
            let mut even = 0.0f32;
            let mut odd = 0.0f32;
            for n in 0..HALF {
                even += rows[2 * n][column] * waves[0][n][y];
                odd += rows[2 * n + 1][column] * waves[1][n][y];
            }
            made[y][column] = even + odd;
            made[BLOCK - 1 - y][column] = even - odd;
        }
    }
    *rows = made;
}

fn turn(rows: &mut [[f32; BLOCK]; BLOCK]) {
    let mut to = [[0.0f32; BLOCK]; BLOCK];
    for y in 0..BLOCK {
        for x in 0..BLOCK {
            to[x][y] = rows[y][x];
        }
    }
    *rows = to;
}

fn leave_out_weak(rows: &mut [[f32; BLOCK]; BLOCK], weakest: &[f32; VALUES]) -> f32 {
    to_waves(rows);
    turn(rows);
    to_waves(rows);
    let mut strengths = [0.0f32; VALUES];
    for (y, line) in rows.iter().enumerate() {
        for (x, value) in line.iter().enumerate() {
            strengths[y * BLOCK + x] = *value;
        }
    }
    let mut left = 0usize;
    for n in 0..VALUES {
        let stays = strengths[n].abs() >= weakest[n];
        if !stays {
            strengths[n] = 0.0f32;
        } else {
            left += 1;
        }
    }
    for (y, line) in rows.iter_mut().enumerate() {
        for (x, value) in line.iter_mut().enumerate() {
            *value = strengths[y * BLOCK + x];
        }
    }
    from_waves(rows);
    turn(rows);
    from_waves(rows);
    if left == 0 {
        0.0
    } else {
        1.0f32 / left as f32
    }
}

fn mirrored(at: i32, size: usize) -> usize {
    if at < 0 {
        (-at - 1) as usize
    } else if at >= size as i32 {
        (2 * size as i32 - 1 - at) as usize
    } else {
        at as usize
    }
}

fn clean(values: &mut [f32], width: usize, height: usize, coarse: u32) {
    let line = width + 2 * ROUND;
    let lines = height + 2 * ROUND;
    let mut from = vec![0.0f32; lines * line];
    let mut sums = vec![0.0f32; lines * line];
    let mut weights = vec![0.0f32; lines * line];
    let mut weakest = [0.0f32; VALUES];
    for n in 0..VALUES {
        weakest[n] = if n == 0 {
            0.0
        } else {
            WEAK_PART
                * ((coarse * u32::from(MOVIE_COARSENESS[n % BLOCK * BLOCK + n / BLOCK])) as f32)
                / 8.0f32
        };
    }
    for y in 0..lines {
        for x in 0..line {
            let sy = mirrored(y as i32 - ROUND as i32, height);
            let sx = mirrored(x as i32 - ROUND as i32, width);
            from[y * line + x] = values[sy * width + sx];
        }
    }
    let mut rows = [[0.0f32; BLOCK]; BLOCK];
    for y in (STEP..height + ROUND).step_by(STEP) {
        for x in (STEP..width + ROUND).step_by(STEP) {
            for (row, slot) in rows.iter_mut().enumerate() {
                let start = (y + row) * line + x;
                slot.copy_from_slice(&from[start..start + BLOCK]);
            }
            let weight = leave_out_weak(&mut rows, &weakest);
            for (row, values_row) in rows.iter().enumerate() {
                for (column, value) in values_row.iter().enumerate() {
                    let at = (y + row) * line + x + column;
                    sums[at] += value * weight;
                    weights[at] += weight;
                }
            }
        }
    }
    for y in 0..height {
        for x in 0..width {
            let at = (y + ROUND) * line + x + ROUND;
            values[y * width + x] = sums[at] / weights[at];
        }
    }
}

fn take_apart(texels: &[u32], parts: &mut MovieParts) {
    for y in 0..PICTURE_HEIGHT {
        for x in 0..MOVIE_WIDTH {
            let texel = texels.get(y * MOVIE_WIDTH + x).copied().unwrap_or(0);
            let r = ((texel >> 16) & 0xFF) as f32;
            let g = ((texel >> 8) & 0xFF) as f32;
            let b = (texel & 0xFF) as f32;
            let bright = 0.299f32 * r + 0.587f32 * g + 0.114f32 * b;
            parts.rough[y * MOVIE_WIDTH + x] = bright;
            parts.bright[y * MOVIE_WIDTH + x] = bright;
            let colour = y / 2 * COLOUR_WIDTH + x / 2;
            if y % 2 == 0 && x % 2 == 0 {
                parts.red[colour] = 0.0;
                parts.blue[colour] = 0.0;
            }
            parts.red[colour] += (r - bright) / (4.0f32 * 1.402f32);
            parts.blue[colour] += (b - bright) / (4.0f32 * 1.772f32);
        }
    }
}

/// `movie_smooth`: takes the picture's rows apart and removes the packing's
/// rounding.
pub fn movie_smooth(texels: &[u32], coarse: u32, parts: &mut MovieParts) {
    take_apart(texels, parts);
    if coarse == 0 {
        return;
    }
    clean(&mut parts.bright, MOVIE_WIDTH, PICTURE_HEIGHT, coarse);
    clean(&mut parts.red, COLOUR_WIDTH, COLOUR_HEIGHT, coarse);
    clean(&mut parts.blue, COLOUR_WIDTH, COLOUR_HEIGHT, coarse);
}

/// `movie_between`: the row between two enlarged rows, and how far along.
#[must_use]
pub fn movie_between(row: u32, times: u32, height: u32) -> (f32, u32, u32) {
    let place = (row as f32 + 0.5f32) / times as f32 - 0.5f32;
    if place <= 0.0 {
        return (0.0, 0, 0);
    }
    let first = place as u32;
    let second = if first + 1 < height { first + 1 } else { first };
    (place - first as f32, first, second)
}

/// `movie_enlarge_row`: `width` times `times` values evenly between two rows.
pub fn movie_enlarge_row(
    first: &[f32],
    second: &[f32],
    part: f32,
    width: usize,
    times: usize,
    to: &mut [f32],
) {
    let mut row = vec![0.0f32; width + 2];
    for x in 0..width {
        let a = first.get(x).copied().unwrap_or(0.0);
        let b = second.get(x).copied().unwrap_or(0.0);
        row[x + 1] = a + part * (b - a);
    }
    if width > 0 {
        row[0] = row[1];
        row[width + 1] = row[width];
    }
    for n in 0..times {
        let from_middle = (n as f32 + 0.5f32) / times as f32 - 0.5f32;
        let (left, way) = if from_middle < 0.0 {
            (0usize, from_middle + 1.0f32)
        } else {
            (1usize, from_middle)
        };
        for x in 0..width {
            let value = row[left + x] + way * (row[left + x + 1] - row[left + x]);
            if let Some(slot) = to.get_mut(x * times + n) {
                *slot = value;
            }
        }
    }
}

fn level(value: f32) -> u32 {
    let value = value.clamp(0.0f32, 255.0f32);
    (value + 0.5f32) as u32
}

/// `movie_join_row`: a row of texels from brightness and colour.
pub fn movie_join_row(
    bright: &[f32],
    red: &[f32],
    blue: &[f32],
    width: usize,
    texels: &mut [u32],
) {
    for x in 0..width {
        let b = bright.get(x).copied().unwrap_or(0.0);
        let r = red.get(x).copied().unwrap_or(0.0);
        let bl = blue.get(x).copied().unwrap_or(0.0);
        if let Some(slot) = texels.get_mut(x) {
            *slot = 0xFF00_0000
                | (level(b + 1.402f32 * r) << 16)
                | (level(b - 0.3437f32 * bl - 0.7143f32 * r) << 8)
                | level(b + 1.772f32 * bl);
        }
    }
}

/// `movie_join`: the picture as it is, without the net.
pub fn movie_join(parts: &MovieParts, texels: &mut [u32]) {
    let mut red = vec![0.0f32; MOVIE_WIDTH];
    let mut blue = vec![0.0f32; MOVIE_WIDTH];
    for row in 0..PICTURE_HEIGHT {
        let (part, first, second) = movie_between(row as u32, 2, COLOUR_HEIGHT as u32);
        let first = first as usize;
        let second = second as usize;
        let red_first = &parts.red[first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH];
        let red_second = &parts.red[second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH];
        movie_enlarge_row(
            red_first,
            red_second,
            part,
            COLOUR_WIDTH,
            2,
            &mut red,
        );
        let blue_first = &parts.blue[first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH];
        let blue_second = &parts.blue[second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH];
        movie_enlarge_row(
            blue_first,
            blue_second,
            part,
            COLOUR_WIDTH,
            2,
            &mut blue,
        );
        let bright = &parts.bright[row * MOVIE_WIDTH..(row + 1) * MOVIE_WIDTH];
        let out = &mut texels[row * MOVIE_WIDTH..(row + 1) * MOVIE_WIDTH];
        movie_join_row(bright, &red, &blue, MOVIE_WIDTH, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movie::{MOVIE_HEIGHT, MovieParts};

    #[test]
    fn between_rows_handles_the_edges() {
        assert_eq!(movie_between(0, 2, 89), (0.0, 0, 0));
        let (part, first, second) = movie_between(1, 2, 89);
        assert_eq!((first, second), (0, 1));
        assert!((part - 0.25).abs() < 1e-6);
        let (part, first, second) = movie_between(177, 2, 89);
        assert_eq!((first, second), (88, 88));
        assert!((part - 0.25).abs() < 1e-6);
    }

    #[test]
    fn enlarge_row_doubles_linear_values() {
        let first = [0.0f32, 10.0];
        let second = [0.0f32, 10.0];
        let mut to = [0.0f32; 4];
        movie_enlarge_row(&first, &second, 0.0, 2, 2, &mut to);
        assert_eq!(to, [0.0, 2.5, 7.5, 10.0]);
    }

    #[test]
    fn smooth_then_join_keeps_mid_grey() {
        let texels = vec![0xFF80_8080u32; MOVIE_WIDTH * MOVIE_HEIGHT];
        let mut parts = MovieParts::new();
        movie_smooth(&texels, 0, &mut parts);
        let mut out = vec![0xFF80_8080u32; MOVIE_WIDTH * MOVIE_HEIGHT];
        movie_join(&parts, &mut out);
        assert!(out.iter().all(|texel| *texel == 0xFF80_8080));
        movie_smooth(&texels, 150, &mut parts);
        movie_join(&parts, &mut out);
        assert!(out.iter().all(|texel| *texel == 0xFF80_8080));
    }
}

//! `field_side_gate.py`: the dead trees before the gate of Magus' castle.

use crate::convert::field_side_noise::rough;

const DARK: i32 = 19;
const RIM: i32 = 18;
const TREE: i32 = 128;
const TOP: i32 = 416;
const WIDE: i32 = 128;
const HIGH: i32 = 208;
const FULL: i32 = 64;

type TreeSpec = (i32, i32, bool, i32, i32);
type LimbSpec = (i32, i32, i32, i32, i32, i32);

const LEFT: ([TreeSpec; 2], [LimbSpec; 2]) = (
    [(44, 70, true, 58, 14), (184, 34, false, 60, -10)],
    [(0, 74, 585, 640, 598, 640), (0, 9, 519, 527, 524, 525)],
);
const RIGHT: ([TreeSpec; 2], [LimbSpec; 3]) = (
    [(46, 38, true, 70, -8), (190, 84, false, 54, 10)],
    [
        (0, 62, 537, 577, 588, 628),
        (0, 22, 613, 640, 634, 640),
        (0, 7, 471, 479, 473, 474),
    ],
);

#[allow(clippy::too_many_arguments)]
fn tree(
    shape: &mut [Vec<bool>],
    dark: &[Vec<bool>],
    at: i32,
    lower: i32,
    limbs_far: bool,
    size: i32,
    lean: i32,
) {
    for y in (TOP + lower).max(0)..shape.len() as i32 {
        let from_y = (y - TOP - lower) * FULL / size;
        let shift = at + ((HIGH - from_y) * lean).div_euclid(64);
        for out in 0..WIDE * size / FULL {
            let n = shift + out;
            let from_x = out * FULL / size;
            let column = if limbs_far {
                WIDE - 1 - from_x
            } else {
                from_x
            };
            if n >= 0
                && n < shape[y as usize].len() as i32
                && (0..WIDE).contains(&column)
                && dark[from_y.clamp(0, HIGH - 1) as usize][column as usize]
            {
                shape[y as usize][n as usize] = true;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn limb(
    shape: &mut [Vec<bool>],
    seed: i64,
    start: i32,
    end: i32,
    top: i32,
    foot: i32,
    last_top: i32,
    last_foot: i32,
) {
    for n in start..end {
        let mut part = (n - start) * 64 / (end - start);
        part = part * part * (192 - 2 * part);
        let full = 262_144i64;
        let interpolate = |one: i32, other: i32| -> i32 {
            ((i64::from(one) * (full - i64::from(part)) + i64::from(other) * i64::from(part))
                .div_euclid(full)) as i32
        };
        let mut upper = interpolate(top, last_top);
        let mut lower = interpolate(foot, last_foot);
        let much = (n - start).min(end - n).min(8);
        upper += (f64::from(much) * rough(seed, f64::from(n) / 15.0, 0.0, 3, 0.55)).trunc()
            as i32;
        lower += (f64::from(much) * rough(seed + 9, f64::from(n) / 15.0, 0.0, 3, 0.55)).trunc()
            as i32;
        for y in upper..lower.min(shape.len() as i32) {
            if y >= 0
                && y < shape.len() as i32
                && n >= 0
                && n < shape[y as usize].len() as i32
            {
                shape[y as usize][n as usize] = true;
            }
        }
    }
}

pub fn trees(picture: &[Vec<i32>], on_left: bool, wide: i32) -> Vec<Vec<i32>> {
    let dark: Vec<Vec<bool>> = picture
        .iter()
        .skip(TOP as usize)
        .take(HIGH as usize)
        .map(|row| {
            row.iter()
                .skip(TREE as usize)
                .take(WIDE as usize)
                .map(|dot| *dot != 0)
                .collect()
        })
        .collect();
    let mut shape = vec![vec![false; wide as usize]; picture.len()];
    let (more, limbs): (&[TreeSpec], &[LimbSpec]) = if on_left {
        (&LEFT.0, &LEFT.1)
    } else {
        (&RIGHT.0, &RIGHT.1)
    };
    for (at, lower, limbs_far, size, lean) in more {
        tree(&mut shape, &dark, *at, *lower, *limbs_far, *size, *lean);
    }
    let flag = i32::from(on_left);
    for (n, one) in limbs.iter().enumerate() {
        let seed = 1100 + 20 * n as i64 + i64::from(flag);
        limb(
            &mut shape, seed, one.0, one.1, one.2, one.3, one.4, one.5,
        );
    }
    let mut rows = vec![vec![0i32; wide as usize]; picture.len()];
    for (y, row) in shape.iter().enumerate() {
        for n in 0..wide as usize {
            if row[n] {
                let inside = (n == 0 || row[n - 1])
                    && (n == wide as usize - 1 || row[n + 1])
                    && (y == 0 || shape[y - 1][n])
                    && (y == shape.len() - 1 || shape[y + 1][n]);
                let index = if on_left {
                    wide as usize - 1 - n
                } else {
                    n
                };
                rows[y][index] = if inside { DARK } else { RIM };
            }
        }
    }
    rows
}

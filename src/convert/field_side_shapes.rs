//! `field_side_shapes.py`: tips, rays, the Earth's rim and tower shade.

use std::f64::consts::PI;

use crate::convert::field_side_noise::{dot_number, rough};
use crate::convert::pymath::{clamp, pyround_i32};

pub fn runs(column: &[i32], joined: i32) -> Vec<(i32, i32)> {
    let mut found: Vec<(i32, i32)> = Vec::new();
    for (y, dot) in column.iter().enumerate() {
        let y = y as i32;
        if *dot != 0 {
            if let Some(last) = found.last_mut()
                && y - last.1 <= joined
            {
                last.1 = y + 1;
            } else {
                found.push((y, y + 1));
            }
        }
    }
    found
}

pub fn tips(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    first: i32,
    longest: f64,
    inside: i32,
) -> Vec<Vec<i32>> {
    let high_rows = picture.len() as i32;
    let there = picture.first().map_or(0, Vec::len) as i32;
    let edge = if on_left { 0 } else { there - 1 };
    let inner = if on_left { inside } else { there - 1 - inside };
    let mut rows = vec![vec![0i32; wide as usize]; picture.len()];
    let inner_column: Vec<i32> = picture
        .iter()
        .map(|row| row.get(inner as usize).copied().unwrap_or(0))
        .collect();
    let before = runs(&inner_column, 1);
    let edge_column: Vec<i32> = picture
        .iter()
        .map(|row| row.get(edge as usize).copied().unwrap_or(0))
        .collect();
    for (top, foot) in runs(&edge_column, 1) {
        if top < first {
            continue;
        }
        let high = foot - top;
        let middle = (top + foot) as f64 / 2.0;
        let mut lean = 0.0;
        let mut grows = -0.5;
        let mut was_best: Option<(i32, i32)> = None;
        for run in &before {
            if run.0 < foot + 6 && run.1 > top - 6 {
                let distance = ((run.0 + run.1) as f64 / 2.0 - middle).abs();
                if was_best.is_none_or(|best| {
                    distance < (((best.0 + best.1) as f64 / 2.0 - middle).abs())
                }) {
                    was_best = Some(*run);
                }
            }
        }
        if let Some(was) = was_best {
            lean = ((middle - (was.0 + was.1) as f64 / 2.0) / inside as f64).clamp(-0.7, 0.7);
            grows = (high - (was.1 - was.0)) as f64 / inside as f64;
        }
        let high_f = high as f64;
        let far_most = f64::from(wide - 1).min(f64::max(
            high_f * 0.8 + 3.0,
            (high_f * longest).min(high_f / (-grows).max(0.05)),
        ));
        let far_limit = far_most as i32;
        for far in 1..=far_limit {
            let part = far as f64 / far_most;
            let half = high_f / 2.0 * (1.0 - part).powf(0.8);
            let at = middle + lean * far as f64 * (1.0 - part / 3.0);
            let top_y = (at - half).round_ties_even() as i32;
            let bottom_y = ((at + half).round_ties_even() as i32)
                .max(top_y + 1);
            let start = top_y.max(0);
            let end = bottom_y.min(high_rows);
            for y in start..end {
                let source = top as f64
                    + (y as f64 + 0.5 - at + half) / (half * 2.0).max(1.0) * high_f;
                let source = source.trunc() as i32;
                let source = clamp(source, top, foot - 1) as usize;
                let dot = picture
                    .get(source)
                    .and_then(|row| row.get(edge as usize))
                    .copied()
                    .unwrap_or(0);
                let x = if on_left { wide - far } else { far - 1 };
                if let Some(row) = rows.get_mut(y as usize)
                    && let Some(slot) = row.get_mut(x as usize)
                {
                    *slot = dot;
                }
            }
        }
    }
    rows
}

pub fn rays<F: Fn(i32) -> i64>(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    middle: (i32, i32),
    bright: F,
) -> Vec<Vec<i32>> {
    let middle_x = middle.0 as f64;
    let middle_y = middle.1 as f64;
    let there = picture.first().map_or(0, Vec::len) as i32;
    let mut dots_set = std::collections::BTreeSet::new();
    for row in picture {
        for dot in row {
            if *dot != 0 {
                dots_set.insert(*dot);
            }
        }
    }
    let mut dots: Vec<i32> = dots_set.into_iter().collect();
    dots.sort_by_key(|dot| bright(*dot));
    let mut filled = Vec::new();
    for (y, row) in picture.iter().enumerate() {
        if row.first().copied().unwrap_or(0) != 0 {
            filled.push(y as i32);
        }
    }
    if filled.is_empty() || dots.is_empty() {
        return vec![vec![0i32; wide as usize]; picture.len()];
    }
    let first = filled[0];
    let last = *filled.last().unwrap_or(&first);
    let mut shards = Vec::new();
    let start_n = if on_left { 150 } else { 151 };
    let mut n = start_n;
    while n < 1200 {
        let n_i = i64::from(n);
        let turn = (dot_number(7, n_i, 0) * 0.5) * PI;
        let from_far = 150.0 + 330.0 * dot_number(8, n_i, 0).abs().powf(0.8);
        let long = 60.0 + 90.0 * dot_number(9, n_i, 0).abs();
        let half = 0.006 + 0.018 * dot_number(10, n_i, 0).abs();
        let pick = ((dot_number(11, n_i, 0).abs() * (dots.len() as f64 - 0.01)) as usize)
            .min(dots.len() - 1);
        shards.push((turn, from_far, long, half, dots[pick]));
        n += 2;
    }
    let mut rows = vec![vec![0i32; wide as usize]; picture.len()];
    for y in first..=last {
        for n in 0..wide {
            let x = if on_left { n - wide } else { there + n };
            let across = x as f64 + 0.5 - middle_x;
            let down = y as f64 + 0.5 - middle_y;
            let edge = if on_left { 0.0 } else { (there - 1) as f64 } + 0.5 - middle_x;
            let row = (middle_y + down * edge / across).trunc() as i32;
            let dot = picture[clamp(row, first, last) as usize]
                [if on_left { 0 } else { (there - 1) as usize }];
            let turn = down.atan2(across.abs());
            let far = across.hypot(down);
            let mut chosen = dot;
            for (angle, start, long, half, of) in &shards {
                let part = (far - start) / long;
                if part >= 0.0 && (turn - angle).abs() < half * part.mul_add(1.5, 0.0).min(1.0) {
                    chosen = *of;
                }
            }
            rows[y as usize][n as usize] = chosen;
        }
    }
    rows
}

pub fn earth_rim(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    last: i32,
    flat: i32,
) -> Vec<Vec<i32>> {
    let there = picture.first().map_or(0, Vec::len) as i32;
    let edge = if on_left { 0 } else { there - 1 };
    let line = |x: i32| -> i32 {
        let mut result = 0;
        for y in 0..last {
            if picture
                .get(y as usize)
                .and_then(|row| row.get(x as usize))
                .copied()
                .unwrap_or(0)
                != 0
            {
                result = y;
            }
        }
        result
    };
    let bend = f64::from(line(edge) - line(flat)) / f64::from(flat * flat);
    let mut rows = vec![vec![0i32; wide as usize]; picture.len()];
    for n in 0..wide {
        let far = if on_left { wide - n } else { n + 1 };
        let lower = pyround_i32(bend * (f64::from((flat + far).pow(2) - flat * flat)));
        let until = last + lower;
        for y in 0..until {
            if y < picture.len() as i32 {
                let source = (y - lower).max(0) as usize;
                let dot = picture
                    .get(source)
                    .and_then(|row| row.get(edge as usize))
                    .copied()
                    .unwrap_or(0);
                rows[y as usize][n as usize] = dot;
            }
        }
    }
    rows
}

pub const TOWER_SHADE: [(i32, i32); 14] = [
    (0, 118),
    (24, 110),
    (56, 108),
    (62, 112),
    (76, 111),
    (80, 103),
    (100, 100),
    (106, 93),
    (180, 90),
    (186, 80),
    (192, 72),
    (198, 69),
    (216, 67),
    (256, 66),
];

pub fn tower_shade(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    top: i32,
    storey: i32,
    dark: i32,
    rims: (i32, i32),
) -> Vec<Vec<i32>> {
    let mut rows = vec![vec![0i32; wide as usize]; picture.len()];
    let left_flag = i32::from(on_left);
    for y in top..picture.len() as i32 {
        let at = (y - top) % storey;
        let mut of = 0usize;
        for (index, (row, _)) in TOWER_SHADE.iter().enumerate() {
            if *row <= at {
                of = index;
            }
        }
        if of + 1 >= TOWER_SHADE.len() {
            of = TOWER_SHADE.len() - 2;
        }
        let (row, far) = TOWER_SHADE[of];
        let (below, then) = TOWER_SHADE[of + 1];
        let uneven = pyround_i32(dot_number(51 + i64::from(left_flag), i64::from(y / 9), 0) + 1.0);
        let end = pyround_i32(
            f64::from(far)
                + f64::from(then - far) * f64::from(at - row) / f64::from(below - row),
        ) - uneven;
        let limit = end.min(wide);
        for x in 0..limit {
            let index = if on_left { wide - 1 - x } else { x };
            if index >= 0 && index < wide {
                rows[y as usize][index as usize] = dark;
            }
        }
        let lit = rough(61 + 7 * i64::from(left_flag), f64::from(y) / 13.0, 0.0, 4, 0.55);
        if lit > 0.15 && y % 9 != 0 {
            let count = 1 + usize::from(lit > 0.4);
            let rim_values = [rims.0, rims.1];
            for depth in 0..count {
                let index = if on_left {
                    wide - end + depth as i32
                } else {
                    end - 1 - depth as i32
                };
                if index >= 0 && index < wide {
                    rows[y as usize][index as usize] =
                        rim_values.get(depth).copied().unwrap_or(dark);
                }
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_and_tips_extend_a_synthetic_edge_blob() {
        assert_eq!(runs(&[0, 1, 1, 0, 1], 0), vec![(1, 3), (4, 5)]);
        assert_eq!(runs(&[0, 1, 1, 0, 1], 1), vec![(1, 5)]);
        let mut picture = vec![vec![0i32; 32]; 32];
        for y in 10..16 {
            picture[y][31] = 7;
            picture[y][29] = 7;
        }
        let out = tips(&picture, false, 8, 0, 3.0, 10);
        assert_eq!(out.len(), 32);
        assert_eq!(out[0].len(), 8);
        assert!(out[10..16]
            .iter()
            .any(|row| row.contains(&7)));
    }
}

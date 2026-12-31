//! `field_side_halls.py`: the court, the hall of the machine, and the long arms.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::convert::cpython_random::PyRandom;
use crate::convert::field_sides::{LastSpec, PaintFn, PaintedSpec, RowsSpec, Side};
use crate::convert::pymath::{pymod, pyround_i32};

const DARK: i32 = 106;
const GLOOM: i32 = 90;
const IN_FRONT: i32 = 192;
const LEVELS: [i32; 16] = [
    0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5,
];

fn parts(colour: i32) -> [i32; 3] {
    [colour & 31, (colour >> 5) & 31, (colour >> 10) & 31]
}

struct Dimmer {
    colours: Vec<[i32; 3]>,
    known: RefCell<HashMap<(i32, i32), i32>>,
}

impl Dimmer {
    fn new(colours: &[i32]) -> Self {
        Self {
            colours: colours.iter().map(|colour| parts(*colour)).collect(),
            known: RefCell::new(HashMap::new()),
        }
    }

    fn dim(&self, dot: i32, light: f64, x: i32, y: i32) -> i32 {
        let level = LEVELS[(pymod(y, 4) * 4 + pymod(x, 4)) as usize] as f64;
        let raw = light * 32.0 + (level - 7.5) / 5.0 + 0.5;
        let step = (raw.trunc() as i32).clamp(0, 32);
        if let Some(found) = self.known.borrow().get(&(dot, step)) {
            return *found;
        }
        let palette = dot / 16 * 16;
        let wanted: Vec<f64> = self
            .colours
            .get(dot as usize)
            .copied()
            .unwrap_or([0; 3])
            .iter()
            .map(|part| f64::from(*part) * f64::from(step) / 32.0)
            .collect();
        let mut chosen = palette + 1;
        let mut best = f64::MAX;
        for n in palette + 1..palette + 16 {
            let colour = self
                .colours
                .get(n as usize)
                .copied()
                .unwrap_or([0; 3]);
            let cost: f64 = (0..3)
                .map(|c| {
                    let diff = f64::from(colour[c]) - wanted[c];
                    diff * diff
                })
                .sum();
            if cost < best {
                best = cost;
                chosen = n;
            }
        }
        self.known.borrow_mut().insert((dot, step), chosen);
        chosen
    }
}

const CROWD_TOP: i32 = 272;
const CROWD_WIDE: i32 = 90;
const RISE: f64 = 0.47;
const RANKS: [(f64, f64); 6] = [
    (0.0, 1.0),
    (34.0, 0.97),
    (70.0, 0.92),
    (108.0, 0.87),
    (148.0, 0.82),
    (190.0, 0.77),
];

fn court(
    one_in: &[Vec<i32>],
    two_in: &[Vec<i32>],
    colours: &[i32],
    wide: i32,
    high: i32,
    on_left: bool,
) -> (Vec<Vec<i32>>, Vec<Vec<i32>>) {
    let one: Vec<Vec<i32>> = if on_left {
        one_in.to_vec()
    } else {
        one_in
            .iter()
            .map(|row| row.iter().rev().copied().collect())
            .collect()
    };
    let _two: Vec<Vec<i32>> = if on_left {
        two_in.to_vec()
    } else {
        two_in
            .iter()
            .map(|row| row.iter().rev().copied().collect())
            .collect()
    };
    let dim = Dimmer::new(colours);
    let mut front = vec![vec![0i32; wide as usize]; high as usize];
    let mut behind = vec![vec![0i32; wide as usize]; high as usize];
    for y in 0..high {
        for at in 0..wide {
            let level = LEVELS[(pymod(y, 4) * 4 + pymod(at, 4)) as usize] as f64;
            let spread = (f64::from(at) / 40.0).min(1.0);
            let top = 32.0 + f64::from(at) * 0.3 + level * spread;
            let bottom = 116.0 - f64::from(at) * 0.16 - level * spread;
            behind[y as usize][at as usize] =
                if top <= f64::from(y) && f64::from(y) < bottom {
                    DARK
                } else {
                    GLOOM
                };
        }
    }
    ranks(
        &one,
        &mut front,
        &dim,
        wide,
        high,
        if on_left { 1 } else { 2 },
    );
    for y in 0..IN_FRONT.min(high) as usize {
        for x in 0..wide as usize {
            if front[y][x] != 0 {
                behind[y][x] = front[y][x];
            }
            front[y][x] = 0;
        }
    }
    for top in (0..high).step_by(8) {
        for left in (0..wide).step_by(8) {
            let mut seen_dark = false;
            let mut seen_gloom = false;
            let mut only = true;
            for y in top..top + 8 {
                for x in left..left + 8 {
                    let dot = behind[y as usize][x as usize];
                    if dot == DARK {
                        seen_dark = true;
                    } else if dot == GLOOM {
                        seen_gloom = true;
                    } else {
                        only = false;
                    }
                }
            }
            if only && seen_dark && seen_gloom {
                for y in top..top + 8 {
                    for x in left..left + 8 {
                        let dot = behind[y as usize][x as usize];
                        behind[y as usize][x as usize] = if dot == DARK { 73 } else { 74 };
                    }
                }
            }
        }
    }
    if !on_left {
        return (front, behind);
    }
    let flip = |rows: Vec<Vec<i32>>| -> Vec<Vec<i32>> {
        rows.into_iter()
            .map(|row| row.into_iter().rev().collect())
            .collect()
    };
    (flip(front), flip(behind))
}

fn self_apart(
    dim: &Dimmer,
    crowd: &[Vec<i32>],
    one_x: i32,
    one_y: i32,
    other_x: i32,
    other_y: i32,
) -> i64 {
    let dot = |x: i32, y: i32| -> i32 {
        if (0..CROWD_WIDE).contains(&x)
            && y >= 0
            && (y as usize) < crowd.len()
        {
            crowd[y as usize][x as usize]
        } else {
            0
        }
    };
    let one = dot(one_x, one_y);
    let other = dot(other_x, other_y);
    if one == 0 || other == 0 {
        return if one == other { 0 } else { 60 };
    }
    let a = dim.colours.get(one as usize).copied().unwrap_or([0; 3]);
    let b = dim.colours.get(other as usize).copied().unwrap_or([0; 3]);
    (0..3).map(|c| i64::from((a[c] - b[c]).abs())).sum()
}

fn ranks(
    one: &[Vec<i32>],
    front: &mut [Vec<i32>],
    dim: &Dimmer,
    wide: i32,
    high: i32,
    chance_seed: i64,
) {
    let mut line = Vec::with_capacity(CROWD_WIDE as usize);
    for x in 0..CROWD_WIDE {
        let start = pyround_i32(8.0 + f64::from(x) * 0.45);
        let mut found = high - CROWD_TOP;
        for y in start..high - CROWD_TOP {
            let dot = one
                .get((CROWD_TOP + y) as usize)
                .and_then(|row| row.get(x as usize))
                .copied()
                .unwrap_or(0);
            if dot != 0 && dot != DARK && dot != GLOOM {
                found = y;
                break;
            }
        }
        line.push(found);
    }
    let mut crowd: Vec<Vec<i32>> = Vec::new();
    let crowd_end = (high as usize).min(one.len());
    let start_row = CROWD_TOP as usize;
    if start_row <= crowd_end {
        for (y, row) in one[start_row..crowd_end].iter().enumerate() {
            let mut out = Vec::with_capacity(CROWD_WIDE as usize);
            for (x, dot) in row.iter().take(CROWD_WIDE as usize).enumerate() {
                out.push(if y as i32 >= line[x] { *dot } else { 0 });
            }
            crowd.push(out);
        }
    }
    let mut chance = PyRandom::new(chance_seed);
    for (rank, &(lower, light)) in RANKS.iter().enumerate() {
        let mut at = 0i32;
        let mut before = (0i32, 0i32);
        let mut used: Vec<i32> = Vec::new();
        while at < wide {
            let piece = if at != 0 {
                chance.choice(&[18i32, 22, 26, 30])
            } else {
                12
            };
            let goal = 281.0 - f64::from(CROWD_TOP) - RISE * f64::from(at) + lower;
            let mut choices: Vec<(f64, i32, i32)> = Vec::new();
            let stop = CROWD_WIDE - 26 - piece;
            for x in 0..stop {
                let down = pyround_i32(goal - f64::from(line[(x + piece) as usize]));
                let near = used
                    .iter()
                    .rev()
                    .take(3)
                    .filter(|other| (**other - x).abs() < 16)
                    .count();
                let (was, was_down) = before;
                let weight = if at != 0 { 1 } else { 4 };
                let mut sum = 0i64;
                for step in -3..=3 {
                    let mut y = down.max(0);
                    while y < down.max(0) + 40 {
                        sum += self_apart(
                            dim,
                            &crowd,
                            was + step,
                            y - was_down,
                            x + piece + step,
                            y - down,
                        );
                        y += 2;
                    }
                }
                let apart = f64::from(weight) * sum as f64
                    + (near * 4000) as f64
                    + chance.random() * 300.0 * f64::from(i32::from(at != 0));
                choices.push((apart, x, down));
            }
            if choices.is_empty() {
                break;
            }
            let mut best = choices[0];
            for choice in &choices[1..] {
                if choice.0 < best.0
                    || (choice.0 == best.0
                        && (choice.1 < best.1
                            || (choice.1 == best.1 && choice.2 < best.2)))
                {
                    best = *choice;
                }
            }
            let (_, x, down) = best;
            for step in -3..piece {
                let to_x = at + step;
                if !(0..wide).contains(&to_x) {
                    continue;
                }
                let from_x = x + piece - 1 - step;
                if !(0..CROWD_WIDE).contains(&from_x) {
                    continue;
                }
                let fade = (1.0 - f64::from(to_x) / 230.0).max(0.0);
                if rank == 0 {
                    let start = (line[from_x as usize] + down + CROWD_TOP).max(0);
                    for to in start..high {
                        front[to as usize][to_x as usize] = DARK;
                    }
                }
                for y in line[from_x as usize]..crowd.len() as i32 {
                    let to = y + down + CROWD_TOP;
                    let dot = crowd[y as usize][from_x as usize];
                    if to >= 0 && to < high && dot != 0 {
                        let deep = (1.0
                            - f64::from((y - line[from_x as usize] - 20).max(0)) / 120.0)
                            .max(0.75);
                        let dot = dim.dim(dot, light * fade * deep, to_x, to);
                        let brightness: i32 = dim
                            .colours
                            .get(dot as usize)
                            .copied()
                            .unwrap_or([0; 3])
                            .iter()
                            .sum();
                        front[to as usize][to_x as usize] =
                            if f64::from(brightness) > 13.0 * (1.6 - 1.6 * fade) {
                                dot
                            } else {
                                DARK
                            };
                    }
                }
            }
            used.push(x);
            before = (x, down);
            at += piece;
        }
    }
}

const SHAFT: i32 = 60;
const ARCHES: i32 = 50;
const FOOT: i32 = 162;
const FLOOR: i32 = 158;
const FLOOR_END: i32 = 189;
const SLATE: i32 = 166;
const RED: i32 = 2;
const VOID: [(i32, i32, i32, i32); 5] = [
    (0, 32, 16, 110),
    (208, 256, 200, 288),
    (256, 304, 200, 288),
    (208, 240, 40, 112),
    (272, 304, 40, 112),
];
const PIECE: i32 = 24;
const OVER: i32 = 8;

fn pillar(
    one: &[Vec<i32>],
    two: &[Vec<i32>],
    wide: i32,
    high: i32,
    on_left: bool,
) -> Vec<Vec<i32>> {
    let mut out = vec![vec![0i32; wide as usize]; high as usize];
    for y in 0..high {
        for at in 0..wide.min(20) {
            let x = if on_left { 255 - at } else { 256 + at };
            let outer = at >= 11;
            if y < FOOT {
                let sy = if outer && y < ARCHES { SHAFT } else { y };
                let dot = one
                    .get(sy as usize)
                    .and_then(|row| row.get(x as usize))
                    .copied()
                    .unwrap_or(0);
                out[y as usize][at as usize] = if at >= 16 && y < 140 { 0 } else { dot };
            }
            if y >= FLOOR
                && f64::from(y) < f64::from(FLOOR_END) - 2.1 * f64::from(at)
                && out[y as usize][at as usize] == 0
            {
                let (from_y, from_x) = if on_left {
                    (y + 34, 16 - at)
                } else {
                    (y + 34, 239 + at)
                };
                let rim = f64::from(y) + 6.0
                    >= f64::from(FLOOR_END) - 2.1 * f64::from(at);
                let source = one
                    .get(from_y as usize)
                    .map(|row| {
                        let index = if from_x < 0 {
                            row.len() as i32 + from_x
                        } else {
                            from_x
                        };
                        if index >= 0 {
                            row.get(index as usize).copied().unwrap_or(0)
                        } else {
                            0
                        }
                    })
                    .unwrap_or(0);
                let slate = two
                    .get(SLATE as usize)
                    .and_then(|row| row.first())
                    .copied()
                    .unwrap_or(0);
                out[y as usize][at as usize] = if rim && source != 0 { source } else { slate };
            }
        }
    }
    if on_left {
        out.into_iter()
            .map(|row| row.into_iter().rev().collect())
            .collect()
    } else {
        out
    }
}

fn apart_at(
    dim: &Dimmer,
    out: &[Vec<i32>],
    two: &[Vec<i32>],
    to_x: i32,
    to_y: i32,
    x: i32,
    y: i32,
) -> i64 {
    let was = out[to_y as usize][to_x as usize];
    if was == 0 {
        return 0;
    }
    let other = two
        .get(y as usize)
        .and_then(|row| row.get(x as usize))
        .copied()
        .unwrap_or(0);
    let a = dim.colours.get(was as usize).copied().unwrap_or([0; 3]);
    let b = dim
        .colours
        .get(other as usize)
        .copied()
        .unwrap_or([0; 3]);
    (0..3)
        .map(|c| {
            let diff = i64::from(a[c] - b[c]);
            diff * diff
        })
        .sum()
}

fn seam(cost: &[Vec<i64>]) -> Vec<i32> {
    if cost.is_empty() {
        return Vec::new();
    }
    let mut best: Vec<Vec<i64>> = vec![cost[0].clone()];
    for row in &cost[1..] {
        let last = best.last().cloned().unwrap_or_default();
        let mut next = Vec::with_capacity(row.len());
        for (n, cost_at) in row.iter().enumerate() {
            let start = n.saturating_sub(1);
            let end = (n + 2).min(last.len());
            let min = last[start..end].iter().copied().min().unwrap_or(0);
            next.push(cost_at + min);
        }
        best.push(next);
    }
    let last = best.last().cloned().unwrap_or_default();
    let mut at = 0usize;
    let mut value = i64::MAX;
    for (index, one) in last.iter().enumerate() {
        if *one < value {
            value = *one;
            at = index;
        }
    }
    let mut way = vec![at as i32];
    for line in best[..best.len() - 1].iter().rev() {
        let current = *way.last().unwrap_or(&0);
        let start = (current - 1).max(0) as usize;
        let end = ((current + 2) as usize).min(line.len());
        let mut choice = start;
        let mut min = i64::MAX;
        for n in start..end {
            if line[n] < min {
                min = line[n];
                choice = n;
            }
        }
        way.push(choice as i32);
    }
    way.reverse();
    way
}

#[allow(clippy::too_many_arguments)]
fn void(
    two: &[Vec<i32>],
    colours: &[i32],
    first: i32,
    wide_in: i32,
    high: i32,
    on_left: bool,
    of: (i32, i32, i32),
    parts_of: &[(i32, i32, i32, i32)],
    fades: (i32, i32),
) -> Vec<Vec<i32>> {
    let mut chance = PyRandom::new(i64::from(first) + i64::from(on_left));
    let dim = Dimmer::new(colours);
    let quiet = |x: i32, y: i32| -> bool {
        if x < 0
            || y < 0
            || y as usize >= two.len()
            || x as usize >= two[0].len()
        {
            return false;
        }
        let dot = two[y as usize][x as usize];
        if dot == 0 {
            return false;
        }
        let colour = dim.colours.get(dot as usize).copied().unwrap_or([0; 3]);
        dot / 16 == of.0 && colour[0] <= of.1 && colour[1] <= of.2
    };
    let mut fits: Vec<(i32, i32)> = Vec::new();
    for &(left, right, top, bottom) in parts_of {
        let mut x = left;
        while x <= right - PIECE {
            let mut y = top;
            while y <= bottom.min(two.len() as i32) - PIECE {
                let mut ok = true;
                'checks: for a in (0..PIECE).step_by(3) {
                    for b in (0..PIECE).step_by(3) {
                        if !quiet(x + a, y + b) {
                            ok = false;
                            break 'checks;
                        }
                    }
                }
                if ok {
                    fits.push((x, y));
                }
                y += 2;
            }
            x += 2;
        }
    }
    fits.retain(|(x, y)| {
            (0..PIECE).all(|a| (0..PIECE).all(|b| quiet(x + a, y + b)))
        });
    let wide = wide_in + OVER;
    let step = PIECE - OVER;
    let mut used: Vec<(i32, i32)> = Vec::new();
    let mut out = vec![vec![0i32; (wide + PIECE) as usize]; (high + PIECE) as usize];
    for y in 0..high {
        for at in 0..OVER {
            let x = if on_left {
                first + OVER - 1 - at
            } else {
                first + 256 - OVER + at
            };
            out[y as usize][at as usize] = if quiet(x, y) {
                two[y as usize][x as usize]
            } else {
                0
            };
        }
    }
    let mut top = 0i32;
    while top < high {
        let mut left = 0i32;
        while left < wide {
            let candidates: Vec<(i32, i32)> = if left != 0 {
                let count = fits.len().min(160);
                chance.sample(&fits, count)
            } else {
                fits.clone()
            };
            let mut picks: Vec<(i64, i32, i32)> = Vec::new();
            for (x, y) in candidates {
                let mut apart = 0i64;
                for b in (0..PIECE).step_by(2) {
                    for a in (0..PIECE).step_by(2) {
                        let was = out[(top + b) as usize][(left + a) as usize];
                        if was != 0 {
                            let one = dim
                                .colours
                                .get(was as usize)
                                .copied()
                                .unwrap_or([0; 3]);
                            let other_dot = two
                                .get((y + b) as usize)
                                .and_then(|row| row.get((x + a) as usize))
                                .copied()
                                .unwrap_or(0);
                            let other = dim
                                .colours
                                .get(other_dot as usize)
                                .copied()
                                .unwrap_or([0; 3]);
                            apart += (0..3)
                                .map(|c| i64::from((one[c] - other[c]).abs()))
                                .sum::<i64>();
                        }
                    }
                }
                let near = used
                    .iter()
                    .rev()
                    .take(24)
                    .filter(|(u, v)| (*u - x).abs() + (*v - y).abs() < 12)
                    .count() as i64;
                picks.push((apart + near * 60, x, y));
            }
            if picks.is_empty() {
                left += step;
                continue;
            }
            let mut best = picks[0];
            for pick in &picks[1..] {
                if pick.0 < best.0
                    || (pick.0 == best.0
                        && (pick.1 < best.1 || (pick.1 == best.1 && pick.2 < best.2)))
                {
                    best = *pick;
                }
            }
            let (_, x, y) = best;
            used.push((x, y));
            let down_matrix: Vec<Vec<i64>> = (0..PIECE)
                .map(|b| {
                    (0..OVER)
                        .map(|a| {
                            apart_at(
                                &dim,
                                &out,
                                two,
                                left + a,
                                top + b,
                                x + a,
                                y + b,
                            )
                        })
                        .collect()
                })
                .collect();
            let down = seam(&down_matrix);
            let across = if top != 0 {
                let matrix: Vec<Vec<i64>> = (0..PIECE)
                    .map(|a| {
                        (0..OVER)
                            .map(|b| {
                                apart_at(
                                    &dim,
                                    &out,
                                    two,
                                    left + a,
                                    top + b,
                                    x + a,
                                    y + b,
                                )
                            })
                            .collect()
                    })
                    .collect();
                seam(&matrix)
            } else {
                vec![-1; PIECE as usize]
            };
            for b in 0..PIECE {
                for a in 0..PIECE {
                    let cell = &mut out[(top + b) as usize][(left + a) as usize];
                    if *cell == 0
                        || (a > down[b as usize] && b > across[a as usize])
                    {
                        *cell = two
                            .get((y + b) as usize)
                            .and_then(|row| row.get((x + a) as usize))
                            .copied()
                            .unwrap_or(0);
                    }
                }
            }
            left += step;
        }
        top += step;
    }
    let mut rows = Vec::with_capacity(high as usize);
    for y in 0..high {
        let mut line = Vec::with_capacity(wide_in as usize);
        for at in 0..wide_in {
            let dot = out[y as usize][(OVER + at) as usize];
            let light = (1.0
                - f64::from((at - fades.0).max(0)) / f64::from(fades.1))
                .max(0.0);
            line.push(dim.dim(dot, light, at, y));
        }
        rows.push(line);
    }
    if on_left {
        rows.into_iter()
            .map(|row| row.into_iter().rev().collect())
            .collect()
    } else {
        rows
    }
}

const ROCK: (i32, i32, i32) = (3, 12, 14);
const ROCK_PARTS: [(i32, i32, i32, i32); 4] = [
    (0, 104, 0, 60),
    (152, 256, 0, 60),
    (0, 56, 60, 84),
    (200, 256, 60, 84),
];
const UPPER: (i32, i32, i32) = (25, 38, 13);
const LOWER: (i32, i32, i32) = (68, 85, 12);

const UPPER_L: [(f64, f64); 10] = [
    (-16.0, 32.0), (-8.0, 31.0), (0.0, 31.0), (40.0, 41.0), (84.0, 72.0),
    (136.0, 92.0), (190.0, 80.0), (226.0, 48.0), (226.0, 18.0), (206.0, 12.0),
];
const LOWER_L: [(f64, f64); 7] = [
    (-16.0, 90.0), (-8.0, 84.0), (0.0, 76.5), (26.0, 46.0), (46.0, 12.0),
    (54.0, -30.0), (56.0, -60.0),
];
const UPPER_R: [(f64, f64); 10] = [
    (-16.0, 32.0), (-8.0, 31.0), (0.0, 31.0), (36.0, 40.0), (68.0, 72.0),
    (86.0, 116.0), (124.0, 150.0), (176.0, 152.0), (204.0, 126.0), (196.0, 104.0),
];
const LOWER_R: [(f64, f64); 10] = [
    (-16.0, 90.0), (-8.0, 84.0), (0.0, 76.5), (30.0, 44.0), (70.0, 20.0),
    (120.0, 22.0), (164.0, 46.0), (196.0, 44.0), (222.0, 20.0), (238.0, 14.0),
];

fn curve(points: &[(f64, f64)]) -> Vec<(f64, f64, f64, f64)> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut ext = points.to_vec();
    if let Some(&last) = ext.last() {
        ext.push(last);
    }
    let mut out = Vec::new();
    for index in 0..ext.len().saturating_sub(3) {
        let before = ext[index];
        let one = ext[index + 1];
        let other = ext[index + 2];
        let after = ext[index + 3];
        let steps = ((2.5 * ((one.0 - other.0).abs() + (one.1 - other.1).abs())).trunc()
            as i32)
            + 1;
        for step in 0..steps {
            let t = f64::from(step) / f64::from(steps);
            let mut place = [0.0f64; 2];
            let mut way = [0.0f64; 2];
            let axes = [
                (before.0, one.0, other.0, after.0),
                (before.1, one.1, other.1, after.1),
            ];
            for axis in 0..2 {
                let (a, b, c, d) = axes[axis];
                place[axis] = b
                    + t * (c - a
                        + t * (2.0 * a - 5.0 * b + 4.0 * c - d
                            + t * (3.0 * (b - c) + d - a)))
                        / 2.0;
                way[axis] = (c - a
                    + t * (2.0 * (2.0 * a - 5.0 * b + 4.0 * c - d)
                        + t * 3.0 * (3.0 * (b - c) + d - a)))
                    / 2.0;
            }
            let mut size = (way[0] * way[0] + way[1] * way[1]).sqrt();
            if size == 0.0 {
                size = 1.0;
            }
            out.push((place[0], place[1], way[0] / size, way[1] / size));
        }
    }
    out
}

fn arms(
    picture: &[Vec<i32>],
    wide: i32,
    high: i32,
    on_left: bool,
) -> Vec<Vec<i32>> {
    let mut out = vec![vec![0i32; wide as usize]; high as usize];
    let edge = if on_left { 0 } else { 255 };
    let specs: [((i32, i32, i32), &[(f64, f64)]); 2] = if on_left {
        [(UPPER, &UPPER_L), (LOWER, &LOWER_L)]
    } else {
        [(UPPER, &UPPER_R), (LOWER, &LOWER_R)]
    };
    for ((top, end, across), points) in specs {
        let dots: Vec<i32> = (top..end)
            .map(|y| {
                picture
                    .get(y as usize)
                    .and_then(|row| row.get(edge as usize))
                    .copied()
                    .unwrap_or(0)
            })
            .collect();
        if dots.is_empty() {
            continue;
        }
        let way = curve(points);
        let mut nearest: HashMap<(i32, i32), (f64, i32)> = HashMap::new();
        for (n, &(x, y, along_x, along_y)) in way.iter().enumerate() {
            let left = 1.0 - n as f64 / (way.len() as f64 - 1.0).max(1.0);
            let half = f64::from(across) / 2.0
                * (0.3 + 1.1 * left).min(1.0)
                * ((left * 14.0).sqrt()).min(1.0);
            let y_start = (y - half - 1.0).trunc() as i32;
            let y_end = (y + half + 3.0).trunc() as i32;
            let x_start = (x - half - 1.0).trunc() as i32;
            let x_end = (x + half + 3.0).trunc() as i32;
            for to_y in y_start.max(0)..y_end.min(high) {
                for to_x in x_start.max(0)..x_end.min(wide) {
                    let away_x = to_x as f64 + 0.5 - x;
                    let away_y = to_y as f64 + 0.5 - y;
                    let apart = away_x * away_x + away_y * away_y;
                    if (away_x * along_x + away_y * along_y).abs() > 1.2 || half <= 0.0 {
                        continue;
                    }
                    let side = (along_x * away_y - along_y * away_x) / half;
                    if side.abs() <= 1.0
                        && apart
                            < nearest
                                .get(&(to_x, to_y))
                                .map_or(1e9, |value| value.0)
                    {
                        let index = (((side + 1.0) / 2.0 * dots.len() as f64).trunc()
                            as i32)
                            .clamp(0, dots.len() as i32 - 1);
                        nearest.insert((to_x, to_y), (apart, dots[index as usize]));
                    }
                }
            }
        }
        for ((x, y), (_, dot)) in nearest {
            if x >= 0 && x < wide && y >= 0 && y < high {
                out[y as usize][x as usize] = dot;
            }
        }
    }
    if on_left {
        out.into_iter()
            .map(|row| row.into_iter().rev().collect())
            .collect()
    } else {
        out
    }
}

fn whole(side: &Side, layer: i32) -> Vec<Vec<i32>> {
    let (columns, rows) = side.maps.size(side.layout, layer);
    let looks: Vec<Vec<Vec<Vec<i32>>>> = (0..rows)
        .map(|row| {
            (0..columns)
                .map(|column| {
                    side.look_of(layer, (i32::from(side.layout), column, row))
                        .dots
                        .clone()
                })
                .collect()
        })
        .collect();
    let mut out = Vec::with_capacity((rows * 16) as usize);
    for y in 0..rows * 16 {
        let mut line = Vec::new();
        let row_looks = &looks[(y / 16) as usize];
        for look in row_looks {
            line.extend_from_slice(look[(y % 16) as usize].as_slice());
        }
        out.push(line);
    }
    out
}

fn court_layer(layer: usize) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let one = whole(side, 0);
        let two = whole(side, 1);
        let one: Vec<Vec<i32>> = one
            .into_iter()
            .map(|row| row.into_iter().take(256).collect())
            .collect();
        let two: Vec<Vec<i32>> = two
            .into_iter()
            .map(|row| row.into_iter().take(256).collect())
            .collect();
        let wide = side.columns * 16;
        let high = picture.len() as i32;
        let mut out = Vec::new();
        for on_left in [true, false] {
            let (front, behind) = court(
                &one,
                &two,
                &side.colours,
                wide,
                high,
                on_left,
            );
            out.push(if layer == 0 { front } else { behind });
        }
        out
    })
}

fn machine_layer(layer: usize) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let one = whole(side, 0);
        let two = whole(side, 1);
        let wide = side.columns * 16;
        let high = picture.len() as i32;
        let mut out = Vec::new();
        for on_left in [true, false] {
            out.push(if layer == 0 {
                pillar(&one, &two, wide, high, on_left)
            } else {
                void(
                    &two,
                    &side.colours,
                    side.first * 16,
                    wide,
                    high,
                    on_left,
                    (RED, 11, 4),
                    &VOID,
                    (40, 260),
                )
            });
        }
        out
    })
}

fn arms_layer(layer: i32) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let wide = side.columns * 16;
        let high = picture.len() as i32;
        let mut out = Vec::new();
        for on_left in [true, false] {
            if layer == 0 {
                out.push(arms(picture, wide, high, on_left));
            } else {
                let rows = void(
                    picture,
                    &side.colours,
                    0,
                    wide,
                    high,
                    on_left,
                    ROCK,
                    &ROCK_PARTS,
                    (0, 210),
                );
                let filtered: Vec<Vec<i32>> = rows
                    .into_iter()
                    .enumerate()
                    .map(|(y, line)| {
                        if picture
                            .get(y)
                            .is_some_and(|own| own.iter().any(|dot| *dot != 0))
                        {
                            line
                        } else {
                            vec![0; wide as usize]
                        }
                    })
                    .collect();
                out.push(filtered);
            }
        }
        out
    })
}

pub fn painted() -> Vec<PaintedSpec> {
    let spec = |places: Vec<u16>, layer: i32, first: i32, last: i32, rows: i32, paint: PaintFn| {
        PaintedSpec {
            places,
            layer,
            first: Some(first),
            last: LastSpec::One(last),
            rows: RowsSpec::One(rows),
            paint,
        }
    };
    vec![
        spec(vec![0x1DB], 0, 0, 15, 15, arms_layer(0)),
        spec(vec![0x1DB], 1, 0, 15, 15, arms_layer(1)),
        spec(vec![0x01B, 0x1B6], 0, 0, 15, 21, court_layer(0)),
        spec(vec![0x01B, 0x1B6], 1, 0, 15, 21, court_layer(1)),
        spec(vec![0x14B, 0x14D], 0, 0, 15, 18, machine_layer(0)),
        spec(vec![0x14B, 0x14D], 1, 0, 15, 18, machine_layer(1)),
        spec(vec![0x14C, 0x14E], 0, 16, 31, 18, machine_layer(0)),
        spec(vec![0x14C, 0x14E], 1, 16, 31, 18, machine_layer(1)),
    ]
}

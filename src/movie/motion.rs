//! `movie_motion.c`: where each cell of a picture lies in another picture.

#![allow(clippy::needless_range_loop)]

use crate::movie::{MOVIE_CELL, MOVIE_DESKS, MOVIE_DOT_PARTS, MOVIE_NOWHERE, MOVIE_WIDTH, PICTURE_HEIGHT};

const LEVELS: usize = 3;
const WINDOW: i32 = 8;
const ROUND: i32 = 2;
const FAR: i32 = 8;
const STILL_PART: f32 = 1.12;
const STILL_MORE: f32 = 0.35;
const APART: f32 = 0.10;
const DIFFERS_MOST: f32 = 13.0;
const ACROSS: i32 = (MOVIE_WIDTH as i32) / MOVIE_CELL;
const DOWN: i32 = (PICTURE_HEIGHT as i32 + MOVIE_CELL - 1) / MOVIE_CELL;

/// `MovieDot`: the colour parts of a dot used by the net and the overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MovieDot {
    pub part: [f32; MOVIE_DOT_PARTS],
}

/// `MovieWay`: where a cell of `now` lies in the other picture, in quarters
/// of a dot, or `MOVIE_NOWHERE`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MovieWay {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Debug, Default)]
struct Level {
    width: i32,
    height: i32,
    dots: Vec<f32>,
}

impl Level {
    fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            dots: vec![0.0; PICTURE_HEIGHT * MOVIE_WIDTH],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Place {
    x: i32,
    y: i32,
    cost: f32,
}

/// One of the `MOVIE_DESKS` scratch buffers for `movie_motion`.
#[derive(Clone, Debug)]
pub struct MotionDesk {
    here: [Level; LEVELS],
    there: [Level; LEVELS],
    cells: [Vec<Place>; LEVELS],
}

impl Default for MotionDesk {
    fn default() -> Self {
        Self::new()
    }
}

impl MotionDesk {
    #[must_use]
    pub fn new() -> Self {
        Self {
            here: [Level::new(), Level::new(), Level::new()],
            there: [Level::new(), Level::new(), Level::new()],
            cells: [
                Vec::with_capacity((DOWN * ACROSS) as usize),
                Vec::with_capacity((DOWN * ACROSS) as usize),
                Vec::with_capacity((DOWN * ACROSS) as usize),
            ],
        }
    }
}

/// A desk set sized for all four movie desks.
#[must_use]
pub fn desks() -> [MotionDesk; MOVIE_DESKS] {
    [
        MotionDesk::new(),
        MotionDesk::new(),
        MotionDesk::new(),
        MotionDesk::new(),
    ]
}

fn within(at: i32, most: i32) -> i32 {
    if at < 0 {
        0
    } else if at > most {
        most
    } else {
        at
    }
}

fn halve(from: &Level, to: &mut Level) {
    to.width = from.width / 2;
    to.height = from.height / 2;
    for y in 0..to.height {
        let a = 2 * y * from.width;
        let b = a + from.width;
        for x in 0..to.width {
            let ai = (a + 2 * x) as usize;
            let bi = (b + 2 * x) as usize;
            let value = 0.25f32
                * (from.dots.get(ai).copied().unwrap_or(0.0)
                    + from.dots.get(ai + 1).copied().unwrap_or(0.0)
                    + from.dots.get(bi).copied().unwrap_or(0.0)
                    + from.dots.get(bi + 1).copied().unwrap_or(0.0));
            if let Some(slot) = to.dots.get_mut((y * to.width + x) as usize) {
                *slot = value;
            }
        }
    }
}

fn make_levels(dots: &[f32], width: i32, height: i32, levels: &mut [Level; LEVELS]) {
    levels[0].width = width;
    levels[0].height = height;
    let count = (width * height).max(0) as usize;
    levels[0].dots.fill(0.0);
    for (slot, value) in levels[0].dots.iter_mut().zip(dots.iter()).take(count) {
        *slot = *value;
    }
    for n in 1..LEVELS {
        let (before, after) = levels.split_at_mut(n);
        if let (Some(from), Some(to)) = (before.last(), after.first_mut()) {
            halve(from, to);
        }
    }
}

fn differs(now: &Level, other: &Level, x: i32, y: i32, to_x: i32, to_y: i32) -> f32 {
    if x + to_x < 0
        || y + to_y < 0
        || x + to_x + WINDOW > now.width
        || y + to_y + WINDOW > now.height
    {
        return 1e6f32;
    }
    let mut sum = [0.0f32; 4];
    for row in 0..WINDOW {
        let a = (y + row) * now.width + x;
        let b = (y + to_y + row) * now.width + x + to_x;
        for k in 0..4usize {
            let ai = (a + k as i32) as usize;
            let bi = (b + k as i32) as usize;
            let a0 = now.dots.get(ai).copied().unwrap_or(0.0);
            let b0 = other.dots.get(bi).copied().unwrap_or(0.0);
            let a1 = now.dots.get(ai + 4).copied().unwrap_or(0.0);
            let b1 = other.dots.get(bi + 4).copied().unwrap_or(0.0);
            sum[k] += (a0 - b0).abs() + (a1 - b1).abs();
        }
    }
    (sum[0] + sum[1] + sum[2] + sum[3]) / (WINDOW * WINDOW) as f32
}

fn differs_between(
    now: &Level,
    other: &Level,
    x: i32,
    y: i32,
    to_x: i32,
    to_y: i32,
) -> f32 {
    let left = x * 4 + to_x;
    let top = y * 4 + to_y;
    let at_x = left >> 2;
    let at_y = top >> 2;
    let part_x = (left & 3) as f32 * 0.25f32;
    let part_y = (top & 3) as f32 * 0.25f32;
    if left < 0 || top < 0 || at_x + WINDOW >= now.width || at_y + WINDOW >= now.height {
        return 1e6f32;
    }
    let mut sum = [0.0f32; 4];
    for row in 0..WINDOW {
        let a = (y + row) * now.width + x;
        let b = (at_y + row) * now.width + at_x;
        let c = b + now.width;
        for n in (0..WINDOW).step_by(4) {
            for k in 0..4usize {
                let ai = (a + n + k as i32) as usize;
                let b0i = (b + n + k as i32) as usize;
                let b1i = (b + n + k as i32 + 1) as usize;
                let c0i = (c + n + k as i32) as usize;
                let c1i = (c + n + k as i32 + 1) as usize;
                let av = now.dots.get(ai).copied().unwrap_or(0.0);
                let b0 = other.dots.get(b0i).copied().unwrap_or(0.0);
                let b1 = other.dots.get(b1i).copied().unwrap_or(0.0);
                let c0 = other.dots.get(c0i).copied().unwrap_or(0.0);
                let c1 = other.dots.get(c1i).copied().unwrap_or(0.0);
                let upper = b0 + part_x * (b1 - b0);
                let lower = c0 + part_x * (c1 - c0);
                let diff = (av - upper) - part_y * (lower - upper);
                sum[k] += diff.abs();
            }
        }
    }
    (sum[0] + sum[1] + sum[2] + sum[3]) / (WINDOW * WINDOW) as f32
}

#[allow(clippy::too_many_arguments)]
fn take(
    best: &mut Place,
    now: &Level,
    other: &Level,
    x: i32,
    y: i32,
    to_x: i32,
    to_y: i32,
    near: Place,
    fine: bool,
) {
    if to_x == best.x && to_y == best.y {
        return;
    }
    let mut cost = if fine {
        differs_between(now, other, x, y, to_x, to_y)
    } else {
        differs(now, other, x, y, to_x, to_y)
    };
    cost += (if fine { 0.25f32 } else { 1.0f32 })
        * APART
        * ((to_x - near.x).abs() + (to_y - near.y).abs()) as f32;
    if cost < best.cost {
        *best = Place {
            x: to_x,
            y: to_y,
            cost,
        };
    }
}

#[allow(clippy::too_many_arguments)]
fn search(
    now: &Level,
    other: &Level,
    before: Option<&[Place]>,
    before_across: i32,
    before_down: i32,
    found: &mut [Place],
    across: i32,
    down: i32,
) {
    let none = Place::default();
    for row in 0..down {
        for column in 0..across {
            let x = within(column * MOVIE_CELL - ROUND, now.width - WINDOW);
            let y = within(row * MOVIE_CELL - ROUND, now.height - WINDOW);
            let still = differs(now, other, x, y, 0, 0);
            let mut best = Place {
                x: 0,
                y: 0,
                cost: still,
            };
            let mut near = none;
            let index = (row * across + column) as usize;
            if let Some(before) = before {
                let base = within(row / 2, before_down - 1) * before_across;
                if let Some(place) =
                    before.get((base + within(column / 2, before_across - 1)) as usize)
                {
                    near = *place;
                }
                near.x *= 2;
                near.y *= 2;
                for j in -1..=1 {
                    for i in -1..=1 {
                        let row_at = within(row / 2 + j, before_down - 1) * before_across;
                        let col_at = within(column / 2 + i, before_across - 1);
                        if let Some(there) = before.get((row_at + col_at) as usize) {
                            take(
                                &mut best,
                                now,
                                other,
                                x,
                                y,
                                2 * there.x,
                                2 * there.y,
                                near,
                                false,
                            );
                        }
                    }
                }
                if column > 0
                    && let Some(place) = found.get(index.wrapping_sub(1))
                {
                    take(
                        &mut best,
                        now,
                        other,
                        x,
                        y,
                        place.x,
                        place.y,
                        near,
                        false,
                    );
                }
                if row > 0
                    && let Some(place) = found.get(index.wrapping_sub(across as usize))
                {
                    take(
                        &mut best,
                        now,
                        other,
                        x,
                        y,
                        place.x,
                        place.y,
                        near,
                        false,
                    );
                }
                let start = best;
                for j in -1..=1 {
                    for i in -1..=1 {
                        take(
                            &mut best,
                            now,
                            other,
                            x,
                            y,
                            start.x + i,
                            start.y + j,
                            near,
                            false,
                        );
                    }
                }
            } else {
                for to_y in -FAR..=FAR {
                    for to_x in -FAR..=FAR {
                        take(
                            &mut best, now, other, x, y, to_x, to_y, none, false,
                        );
                    }
                }
            }
            if still <= best.cost * STILL_PART + STILL_MORE {
                best = Place {
                    x: 0,
                    y: 0,
                    cost: still,
                };
            }
            if let Some(slot) = found.get_mut(index) {
                *slot = best;
            }
        }
    }
}

fn refine(now: &Level, other: &Level, cells: &mut [Place], across: i32, down: i32) {
    for row in 0..down {
        for column in 0..across {
            let x = within(column * MOVIE_CELL - ROUND, now.width - WINDOW);
            let y = within(row * MOVIE_CELL - ROUND, now.height - WINDOW);
            let still = differs(now, other, x, y, 0, 0);
            let index = (row * across + column) as usize;
            let Some(cell) = cells.get(index).copied() else {
                continue;
            };
            if cell.x == 0 && cell.y == 0 && still < 1.0f32 {
                continue;
            }
            let near = Place {
                x: 4 * cell.x,
                y: 4 * cell.y,
                cost: cell.cost,
            };
            let mut best = near;
            for step in [2, 1] {
                let start = best;
                let mut j = -step;
                while j <= step {
                    let mut i = -step;
                    while i <= step {
                        take(
                            &mut best,
                            now,
                            other,
                            x,
                            y,
                            start.x + i,
                            start.y + j,
                            near,
                            true,
                        );
                        i += step;
                    }
                    j += step;
                }
            }
            if still <= best.cost * STILL_PART + STILL_MORE {
                best = Place {
                    x: 0,
                    y: 0,
                    cost: still,
                };
            }
            if let Some(slot) = cells.get_mut(index) {
                *slot = best;
            }
        }
    }
}

/// `movie_motion`: finds for each cell of `now` where it lies in `other`.
pub fn movie_motion(
    desk: &mut MotionDesk,
    now: &[f32],
    other: &[f32],
    width: i32,
    height: i32,
    ways: &mut [MovieWay],
) {
    let MotionDesk { here, there, cells } = desk;
    make_levels(now, width, height, here);
    make_levels(other, width, height, there);
    let mut across = [0i32; LEVELS];
    let mut down = [0i32; LEVELS];
    for n in 0..LEVELS {
        across[n] = (here[n].width + MOVIE_CELL - 1) / MOVIE_CELL;
        down[n] = (here[n].height + MOVIE_CELL - 1) / MOVIE_CELL;
    }
    for n in (0..LEVELS).rev() {
        let count = (across[n] * down[n]).max(0) as usize;
        if cells[n].len() < count {
            cells[n].resize(count, Place::default());
        }
        if n + 1 == LEVELS {
            let (lower, _upper) = cells.split_at_mut(n + 1);
            search(
                &here[n],
                &there[n],
                None,
                0,
                0,
                &mut lower[n],
                across[n],
                down[n],
            );
        } else {
            let (lower, upper) = cells.split_at_mut(n + 1);
            let higher = &upper[0];
            search(
                &here[n],
                &there[n],
                Some(higher),
                across[n + 1],
                down[n + 1],
                &mut lower[n],
                across[n],
                down[n],
            );
        }
    }
    refine(&here[0], &there[0], &mut cells[0], across[0], down[0]);
    let count = (across[0] * down[0]).max(0) as usize;
    for n in 0..count {
        let Some(cell) = cells[0].get(n).copied() else {
            continue;
        };
        let way = if cell.cost > DIFFERS_MOST {
            MovieWay {
                x: MOVIE_NOWHERE,
                y: MOVIE_NOWHERE,
            }
        } else {
            MovieWay {
                x: cell.x as i16,
                y: cell.y as i16,
            }
        };
        if let Some(slot) = ways.get_mut(n) {
            *slot = way;
        }
    }
}

fn weigh(quarter: i32, weights: &mut [f32; 4]) {
    let t = quarter as f32 * 0.25f32;
    weights[0] = t * (t * (1.0f32 - 0.5f32 * t) - 0.5f32);
    weights[1] = t * t * (1.5f32 * t - 2.5f32) + 1.0f32;
    weights[2] = t * (t * (2.0f32 - 1.5f32 * t) + 0.5f32);
    weights[3] = t * t * (0.5f32 * t - 0.5f32);
}

/// `movie_lay_over`: the other picture laid over this one by `ways`, this
/// one's own dots where it is nowhere.
#[allow(clippy::too_many_arguments)]
pub fn movie_lay_over(
    now: &[MovieDot],
    other: &[MovieDot],
    ways: &[MovieWay],
    width: i32,
    height: i32,
    to: &mut [f32],
    stride: usize,
) {
    let across = (width + MOVIE_CELL - 1) / MOVIE_CELL;
    let mut weights = [[0.0f32; 4]; 4];
    for n in 0..4 {
        weigh(n as i32, &mut weights[n]);
    }
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            let way = ways
                .get(((y / MOVIE_CELL) * across + x / MOVIE_CELL) as usize)
                .copied()
                .unwrap_or_default();
            let left = x * 4 + i32::from(way.x);
            let top = y * 4 + i32::from(way.y);
            let at_x = left >> 2;
            let at_y = top >> 2;
            let across_by = weights[(left & 3) as usize];
            let down_by = weights[(top & 3) as usize];
            let mut sum = MovieDot::default();
            let out = index * stride;
            if way.x == MOVIE_NOWHERE {
                if let Some(dot) = now.get(index)
                    && let Some(slice) = to.get_mut(out..out + MOVIE_DOT_PARTS)
                {
                    slice.copy_from_slice(&dot.part);
                }
                continue;
            }
            if ((left | top) & 3) == 0 {
                let other_index =
                    (within(at_y, height - 1) * width + within(at_x, width - 1)) as usize;
                if let Some(dot) = other.get(other_index)
                    && let Some(slice) = to.get_mut(out..out + MOVIE_DOT_PARTS)
                {
                    slice.copy_from_slice(&dot.part);
                }
                continue;
            }
            for j in 0..4 {
                let line_y = within(at_y + j as i32 - 1, height - 1);
                for i in 0..4 {
                    let dot_x = within(at_x + i as i32 - 1, width - 1);
                    let dot_index = (line_y * width + dot_x) as usize;
                    let Some(dot) = other.get(dot_index) else {
                        continue;
                    };
                    let weight = down_by[j] * across_by[i];
                    for n in 0..MOVIE_DOT_PARTS {
                        sum.part[n] += weight * dot.part[n];
                    }
                }
            }
            if let Some(slice) = to.get_mut(out..out + MOVIE_DOT_PARTS) {
                slice.copy_from_slice(&sum.part);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_pictures_have_no_motion() {
        let width = 32i32;
        let height = 32i32;
        let picture: Vec<f32> = (0..width * height)
            .map(|n| ((n * 37) % 200) as f32)
            .collect();
        let mut desk = MotionDesk::new();
        let mut ways = vec![MovieWay::default(); (width / 4 * (height / 4)) as usize];
        movie_motion(&mut desk, &picture, &picture, width, height, &mut ways);
        assert!(ways.iter().all(|way| way.x == 0 && way.y == 0));
    }

    #[test]
    fn lay_over_copies_other_and_keeps_now_where_nowhere() {
        let width = 8;
        let height = 8;
        let now = vec![MovieDot { part: [1.0; 4] }; 64];
        let other = vec![MovieDot { part: [2.0; 4] }; 64];
        let ways = vec![
            MovieWay { x: 0, y: 0 },
            MovieWay {
                x: MOVIE_NOWHERE,
                y: MOVIE_NOWHERE,
            },
            MovieWay { x: 0, y: 0 },
            MovieWay { x: 0, y: 0 },
        ];
        let mut to = vec![0.0f32; 64 * 4];
        movie_lay_over(&now, &other, &ways, width, height, &mut to, 4);
        assert_eq!(&to[0..4], &[2.0, 2.0, 2.0, 2.0]);
        assert_eq!(&to[16..20], &[1.0, 1.0, 1.0, 1.0]);
    }
}

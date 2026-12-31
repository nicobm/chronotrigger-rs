//! `field_side_scatter.py`: copying things of a picture into a new part.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::convert::cpython_random::PyRandom;
use crate::convert::pymath::{clamp, pydiv, pymod, pyround};

pub fn things_of(picture: &[Vec<i32>], apart: i32) -> (i32, Vec<Vec<(i32, i32, i32)>>) {
    let high = picture.len() as i32;
    let wide = picture.first().map_or(0, Vec::len) as i32;
    let mut many: BTreeMap<i32, usize> = BTreeMap::new();
    for row in picture {
        for dot in row {
            *many.entry(*dot).or_insert(0) += 1;
        }
    }
    let mut sky = 0;
    let mut best = 0usize;
    for (dot, count) in &many {
        if *count > best {
            best = *count;
            sky = *dot;
        }
    }
    let mut left: HashSet<(i32, i32)> = HashSet::new();
    for y in 0..high {
        for x in 0..wide {
            if picture[y as usize][x as usize] != sky {
                left.insert((x, y));
            }
        }
    }
    let mut starts: Vec<(i32, i32)> = left.iter().copied().collect();
    starts.sort_unstable();
    let mut things = Vec::new();
    let near: Vec<(i32, i32)> = (0..=2 * apart)
        .map(|y| y - apart)
        .flat_map(|down| {
            (0..=2 * apart)
                .map(move |x| (x - apart, down))
        })
        .collect();
    for start in starts {
        if !left.contains(&start) {
            continue;
        }
        left.remove(&start);
        let mut found = vec![start];
        let mut reach = vec![start];
        while let Some((x, y)) = reach.pop() {
            for (right, down) in &near {
                let nx = x + right;
                let ny = y + down;
                let key = (pymod(nx, wide), pymod(ny, high));
                if left.remove(&key) {
                    reach.push((nx, ny));
                    found.push((nx, ny));
                }
            }
        }
        let middle_x = pydiv(
            found.iter().map(|p| p.0).min().unwrap_or(0)
                + found.iter().map(|p| p.0).max().unwrap_or(0),
            2,
        );
        let middle_y = pydiv(
            found.iter().map(|p| p.1).min().unwrap_or(0)
                + found.iter().map(|p| p.1).max().unwrap_or(0),
            2,
        );
        let thing: Vec<(i32, i32, i32)> = found
            .iter()
            .map(|(x, y)| {
                (
                    x - middle_x,
                    y - middle_y,
                    picture[pymod(*y, high) as usize][pymod(*x, wide) as usize],
                )
            })
            .collect();
        things.push(thing);
    }
    let _ = pydiv(0, 1);
    (sky, things)
}

pub fn reaching_over(
    picture: &[Vec<i32>],
    sky: i32,
    apart: i32,
    wide: i32,
) -> Vec<(i32, i32, i32)> {
    let high = picture.len() as i32;
    let there = picture.first().map_or(0, Vec::len) as i32;
    let mut out = Vec::new();
    for on_left in [true, false] {
        let mut reach: Vec<(i32, i32)> = (0..high)
            .map(|y| (if on_left { there - 1 } else { 0 }, y))
            .filter(|at| picture[at.1 as usize][at.0 as usize] != sky)
            .collect();
        let mut seen: HashSet<(i32, i32)> = HashSet::new();
        while let Some((x, y)) = reach.pop() {
            for right in -apart..=apart {
                for down in -apart..=apart {
                    let atx = x + right;
                    let aty = pymod(y + down, high);
                    let far = if on_left { atx - there } else { -1 - atx };
                    if !seen.contains(&(atx, aty))
                        && far >= 0
                        && far < there / 2
                        && picture[aty as usize][pymod(atx, there) as usize] != sky
                    {
                        seen.insert((atx, aty));
                        reach.push((atx, aty));
                    }
                }
            }
        }
        let mut sorted: Vec<(i32, i32)> = seen.into_iter().collect();
        sorted.sort_unstable();
        for (x, y) in sorted {
            let out_x = if on_left { x - there } else { wide + x };
            out.push((
                out_x,
                y,
                picture[y as usize][pymod(x, there) as usize],
            ));
        }
    }
    out
}

pub fn clustered<F: Fn(i32) -> i64>(
    picture: &[Vec<i32>],
    wide: i32,
    bright: F,
    step: i32,
    most: i32,
    chance_seed: i64,
) -> Vec<Vec<i32>> {
    let high = picture.len() as i32;
    let there = picture.first().map_or(0, Vec::len) as i32;
    let (sky, things) = things_of(picture, 1);
    let mut disc: Option<Vec<(i32, i32, i32)>> = None;
    for thing in &things {
        if thing.len() > (step * step) as usize
            && disc.as_ref().is_none_or(|best| thing.len() < best.len())
        {
            disc = Some(thing.clone());
        }
    }
    let disc = disc.unwrap_or_default();
    let mut chance = PyRandom::new(chance_seed);
    let mut rows = vec![vec![sky; wide as usize]; high as usize];
    let mut covered = 0usize;
    for (x, y, dot) in reaching_over(picture, sky, 1, wide) {
        if y >= 0
            && y < high
            && x >= 0
            && x < wide
        {
            rows[y as usize][x as usize] = dot;
            covered += 1;
        }
    }
    let non_sky = picture
        .iter()
        .flatten()
        .filter(|dot| **dot != sky)
        .count() as f64;
    let enough = non_sky * f64::from(wide) / f64::from(there);
    let mut guard = 0usize;
    while (covered as f64) < enough && guard < 10_000_000 {
        guard += 1;
        let x = chance.randrange(i64::from(step), i64::from(wide - step)) as i32;
        let y = chance.randrange(0, i64::from(high)) as i32;
        let mut near = Vec::with_capacity(121);
        for right in (-40..=40).step_by(8) {
            for down in (-40..=40).step_by(8) {
                near.push(rows[pymod(y + down, high) as usize]
                    [clamp(x + right, 0, wide - 1) as usize]);
            }
        }
        let count_non_sky = near.iter().filter(|dot| **dot != sky).count();
        if count_non_sky > near.len() / 6 {
            covered += 1;
            continue;
        }
        let mut cluster = vec![(x, y)];
        let extra = chance.choice(&[0i64, 0, 2, 2, 3, 4, 5, i64::from(most)]);
        for _ in 0..extra {
            let (cx, cy) = chance.choice(&cluster);
            let dx = chance.choice(&[-step, 0, step]);
            let dy = chance.choice(&[-step, step]);
            cluster.push((cx + dx, cy + dy));
        }
        for (x, y) in cluster {
            if step <= x && x < wide - step {
                for (right, down, dot) in &disc {
                    let row_index = pymod(y + down, high) as usize;
                    let col = pymod(x + right, wide) as usize;
                    if rows[row_index][col] == sky {
                        covered += 1;
                    }
                    if bright(*dot) > bright(rows[row_index][col]) {
                        rows[row_index][col] = *dot;
                    }
                }
            }
        }
    }
    rows
}

#[allow(clippy::too_many_arguments)]
fn put_thing<F: Fn(i32) -> i64>(
    thing: &[(i32, i32, i32)],
    thing_id: usize,
    tries: usize,
    over: bool,
    chance: &mut PyRandom,
    rows: &mut [Vec<i32>],
    taken: &mut [Vec<u8>],
    last: &mut HashMap<usize, i32>,
    wide: i32,
    high: i32,
    room: i32,
    bright: &F,
) {
    for _ in 0..tries {
        let x = chance.randrange(0, i64::from(wide)) as i32;
        let y = chance.randrange(0, i64::from(high)) as i32;
        if let Some(before) = last.get(&thing_id)
            && (before - x).abs() < wide / 3
        {
            continue;
        }
        if !thing
            .iter()
            .all(|(right, _, _)| room <= x + right && x + right < wide - room)
        {
            continue;
        }
        let hits: usize = thing
            .iter()
            .map(|(right, down, _)| {
                usize::from(taken[pymod(y + down, high) as usize][(x + right) as usize])
            })
            .sum();
        let len = thing.len();
        if (hits != 0 && !over) || (over && !(len / 8 < hits && hits < len / 2)) {
            continue;
        }
        for (right, down, dot) in thing {
            let row_index = pymod(y + down, high) as usize;
            let col = (x + right) as usize;
            if bright(*dot) > bright(rows[row_index][col]) {
                rows[row_index][col] = *dot;
            }
            for far in -room..=room {
                let near_col = clamp(x + right + far, 0, wide - 1) as usize;
                taken[row_index][near_col] = 1;
                let near_row = pymod(row_index as i32 + far, high) as usize;
                taken[near_row][col] = 1;
            }
        }
        last.insert(thing_id, x);
        return;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn scattered<F: Fn(i32) -> i64>(
    picture: &[Vec<i32>],
    wide: i32,
    bright: F,
    apart: i32,
    room: i32,
    joined: f64,
    small: usize,
    chance_seed: i64,
) -> Vec<Vec<i32>> {
    let high = picture.len() as i32;
    let there = picture.first().map_or(0, Vec::len) as i32;
    let (sky, things) = things_of(picture, apart);
    let mut chance = PyRandom::new(chance_seed);
    let mut rows = vec![vec![sky; wide as usize]; high as usize];
    let mut taken = vec![vec![0u8; wide as usize]; high as usize];
    for (x, y, dot) in reaching_over(picture, sky, apart, wide) {
        if y >= 0 && y < high && x >= 0 && x < wide {
            rows[y as usize][x as usize] = dot;
            for far in (x - room).max(0)..(x + room + 1).min(wide) {
                taken[y as usize][far as usize] = 1;
            }
        }
    }
    let big: Vec<usize> = things
        .iter()
        .enumerate()
        .filter(|(_, thing)| thing.len() >= small)
        .map(|(index, _)| index)
        .collect();
    let little: Vec<usize> = things
        .iter()
        .enumerate()
        .filter(|(_, thing)| thing.len() < small)
        .map(|(index, _)| index)
        .collect();
    let turns = pyround(f64::from(wide) / f64::from(there) * big.len() as f64).max(1) as usize;
    let mut order: Vec<usize> = Vec::new();
    while order.len() < turns {
        if big.is_empty() {
            break;
        }
        order.extend(chance.sample(&big, big.len()));
    }
    let mut last = HashMap::new();
    for index in order.iter().take(turns) {
        let over = chance.random() < joined;
        put_thing(
            &things[*index],
            *index,
            400,
            over,
            &mut chance,
            &mut rows,
            &mut taken,
            &mut last,
            wide,
            high,
            room,
            &bright,
        );
    }
    let little_turns =
        pyround(f64::from(wide) / f64::from(there) * little.len() as f64).max(0) as usize;
    for _ in 0..little_turns {
        if !little.is_empty() {
            let index = chance.choice(&little);
            put_thing(
                &things[index],
                index,
                60,
                false,
                &mut chance,
                &mut rows,
                &mut taken,
                &mut last,
                wide,
                high,
                room,
                &bright,
            );
        }
    }
    rows
}


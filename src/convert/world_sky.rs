//! `world_sky.py`: layer 3 of the worlds for a wide window. The console's
//! clouds, mist and snow come round after 512 dots; here they are laid out
//! anew, four times as long. Chance is the same each time.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::convert::py_random::Random;
use crate::convert::scene_planes::{Ground, apart};
use crate::convert::CResult;

pub const WIDE: usize = 64;
pub const HIGH: usize = 32;
const SQUARE: usize = 32;
pub const LONG: usize = 256;
pub const CLOUDS: usize = 0;
pub const MIST: usize = 1;
pub const FLAKES: usize = 3;
pub const SNOW: usize = 4;
const CLOUD_TRIES: usize = 6;
const GAP: i32 = 2;
const WOVEN_TRIES: usize = 500;
const PATTERN_SIDE: usize = 2;
const BANDS: [usize; 10] = [0, 6, 8, 14, 16, 17, 23, 25, 31, 32];
const STRETCH: (usize, usize) = (9, 25);
const CHOICE: usize = 5;
const TORN: std::ops::Range<usize> = 59..64;

/// The two squares side by side, row by row.
pub fn rows_of(cells: &[u16]) -> CResult<Vec<u16>> {
    let mut out = Vec::with_capacity(WIDE * HIGH);
    for y in 0..HIGH {
        for x in 0..WIDE {
            let at = SQUARE * SQUARE * (x / SQUARE) + SQUARE * y + x % SQUARE;
            out.push(
                *cells
                    .get(at)
                    .ok_or_else(|| "world_sky: map cell out of range".to_owned())?,
            );
        }
    }
    Ok(out)
}

type Cloud = Vec<(i32, i32, u16)>;

/// Every cloud once for each time it is there.
fn clouds_of(cells: &[u16], empty: u16) -> CResult<Vec<Cloud>> {
    let mut left: BTreeSet<(i32, i32)> = BTreeSet::new();
    for (n, cell) in cells.iter().enumerate() {
        if *cell != empty {
            left.insert(((n % WIDE) as i32, (n / WIDE) as i32));
        }
    }
    let mut out = Vec::new();
    while let Some(&first) = left.iter().next() {
        let mut cloud = Cloud::new();
        let mut edge: Vec<((i32, i32), (i32, i32))> = vec![((0, 0), first)];
        left.remove(&first);
        while let Some(((across, down), (x, y))) = edge.pop() {
            let index = (y as usize)
                .checked_mul(WIDE)
                .and_then(|base| base.checked_add(x as usize))
                .ok_or_else(|| "world_sky: cloud cell out of range".to_owned())?;
            let cell = *cells
                .get(index)
                .ok_or_else(|| "world_sky: cloud cell out of range".to_owned())?;
            cloud.push((across, down, cell));
            for right in -1..=1 {
                for lower in -1..=1 {
                    let near = (
                        (x + right).rem_euclid(WIDE as i32),
                        (y + lower).rem_euclid(HIGH as i32),
                    );
                    if left.remove(&near) {
                        edge.push(((across + right, down + lower), near));
                    }
                }
            }
        }
        out.push(cloud);
    }
    Ok(out)
}

fn most_common_cell(cells: &[u16]) -> u16 {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for cell in cells {
        *counts.entry(*cell).or_insert(0) += 1;
    }
    let mut best = 0u16;
    let mut best_count = 0usize;
    for (value, count) in counts {
        if count > best_count {
            best_count = count;
            best = value;
        }
    }
    best
}

fn scattered(cells: &[u16]) -> CResult<Vec<u16>> {
    let mut chance = Random::new(4);
    let empty = most_common_cell(cells);
    let base = clouds_of(cells, empty)?;
    let mut clouds: Vec<Cloud> = Vec::with_capacity(base.len() * (LONG / WIDE));
    for _ in 0..(LONG / WIDE) {
        clouds.extend(base.iter().cloned());
    }
    chance.shuffle(&mut clouds);
    let mut out = vec![empty; LONG * HIGH];
    let mut taken: HashSet<(i32, i32)> = HashSet::new();
    let mut middles: Vec<(i32, i32)> = Vec::new();
    let far = |x: i32, y: i32, middles: &[(i32, i32)]| -> i64 {
        let mut best: Option<i64> = None;
        for (a, b) in middles {
            let dx = (x - *a)
                .rem_euclid(LONG as i32)
                .min((*a - x).rem_euclid(LONG as i32));
            let dy = (y - *b)
                .rem_euclid(HIGH as i32)
                .min((*b - y).rem_euclid(HIGH as i32));
            let value = i64::from(dx) * i64::from(dx) + 4 * i64::from(dy) * i64::from(dy);
            if best.is_none_or(|old| value < old) {
                best = Some(value);
            }
        }
        best.unwrap_or(0)
    };
    for cloud in &clouds {
        let mut places: Vec<(i64, i32, i32)> = Vec::new();
        while places.len() < CLOUD_TRIES {
            let x = chance.randrange(LONG as u32) as i32;
            let y = chance.randrange(HIGH as u32) as i32;
            let blocked = cloud.iter().any(|(a, b, _)| {
                let at = (
                    (x + *a).rem_euclid(LONG as i32),
                    (y + *b).rem_euclid(HIGH as i32),
                );
                taken.contains(&at)
            });
            if !blocked {
                places.push((far(x, y, &middles), x, y));
            }
        }
        let (_, x, y) = places
            .into_iter()
            .max()
            .ok_or_else(|| "world_sky: no place for a cloud".to_owned())?;
        middles.push((x, y));
        for (a, b, cell) in cloud {
            let at_x = (x + *a).rem_euclid(LONG as i32);
            let at_y = (y + *b).rem_euclid(HIGH as i32);
            out[(at_y as usize) * LONG + at_x as usize] = *cell;
            for right in -GAP..=GAP {
                for lower in -GAP..=GAP {
                    taken.insert((
                        (x + *a + right).rem_euclid(LONG as i32),
                        (y + *b + lower).rem_euclid(HIGH as i32),
                    ));
                }
            }
        }
    }
    Ok(out)
}

fn strewn(cells: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(cells.len() * (LONG / WIDE));
    for _ in 0..(LONG / WIDE) {
        out.extend_from_slice(cells);
    }
    let mut chance = Random::new(4);
    chance.shuffle(&mut out);
    out
}

/// A cell's rows of dots.
fn seen(cell: u16, tiles: &[u8]) -> CResult<Vec<Vec<u16>>> {
    let at = 64 * usize::from(cell & 0x3FF);
    let slice = tiles
        .get(at..at + 64)
        .ok_or_else(|| "world_sky: layer-3 tile out of range".to_owned())?;
    let mut rows: Vec<Vec<u16>> = slice
        .as_chunks::<8>()
        .0
        .iter()
        .map(|row| row.iter().map(|dot| u16::from(*dot)).collect())
        .collect();
    if cell & 0x8000 != 0 {
        rows.reverse();
    }
    if cell & 0x4000 != 0 {
        for row in &mut rows {
            row.reverse();
        }
    }
    Ok(rows)
}

type EdgePair = (Vec<Option<u16>>, Vec<Option<u16>>);

fn stretches(edges: &[EdgePair], chance: &mut Random) -> CResult<Vec<usize>> {
    let early_max = TORN.start - STRETCH.0;
    let mut best: HashMap<usize, Vec<usize>> = HashMap::new();
    for x in 0..TORN.start {
        let mut options: Vec<(i64, usize)> = Vec::new();
        for other in 0..early_max {
            if other == x + 1 {
                continue;
            }
            let cost = apart(&edges[x].1, &edges[other].0);
            options.push((cost, other));
        }
        options.sort_by_key(|(cost, _)| *cost);
        let chosen = options
            .into_iter()
            .take(CHOICE)
            .map(|(_, other)| other)
            .collect();
        best.insert(x, chosen);
    }
    let early: Vec<usize> = (0..early_max).collect();
    let mut out: Vec<usize> = vec![chance.choice(&early)?];
    while out.len() < LONG {
        let stop = chance.randrange_between(STRETCH.0 as u32, STRETCH.1 as u32) as usize;
        for _ in 0..stop {
            let last = *out
                .last()
                .ok_or_else(|| "world_sky: empty column strip".to_owned())?;
            if TORN.contains(&(last + 1)) {
                break;
            }
            out.push(last + 1);
        }
        let last = *out
            .last()
            .ok_or_else(|| "world_sky: empty column strip".to_owned())?;
        let options = best
            .get(&last)
            .ok_or_else(|| "world_sky: no following columns".to_owned())?;
        let filtered: Vec<usize> = options
            .iter()
            .copied()
            .filter(|other| {
                !out
                    .iter()
                    .rev()
                    .take(4 * STRETCH.0)
                    .any(|seen| seen == other)
            })
            .collect();
        let pick = if filtered.is_empty() {
            chance.choice(options)?
        } else {
            chance.choice(&filtered)?
        };
        out.push(pick);
    }
    out.truncate(LONG);
    Ok(out)
}

fn banded(cells: &[u16], tiles: &[u8]) -> CResult<Vec<u16>> {
    let mut chance = Random::new(4);
    let mut out = Vec::new();
    for pair in BANDS.windows(2) {
        let first = pair[0];
        let end = pair[1];
        let mut edges: Vec<EdgePair> = Vec::with_capacity(WIDE);
        for x in 0..WIDE {
            let mut first_dot = Vec::with_capacity((end - first) * 8);
            let mut last_dot = Vec::with_capacity((end - first) * 8);
            for y in first..end {
                let cell = *cells
                    .get(WIDE * y + x)
                    .ok_or_else(|| "world_sky: band cell out of range".to_owned())?;
                let rows = seen(cell, tiles)?;
                for row in rows {
                    let one = row.first().copied().unwrap_or(0);
                    let seven = row.last().copied().unwrap_or(0);
                    first_dot.push(if one == 0 { None } else { Some(one) });
                    last_dot.push(if seven == 0 { None } else { Some(seven) });
                }
            }
            edges.push((first_dot, last_dot));
        }
        let order = stretches(&edges, &mut chance)?;
        for y in first..end {
            for column in &order {
                out.push(
                    *cells
                        .get(WIDE * y + *column)
                        .ok_or_else(|| "world_sky: band column out of range".to_owned())?,
                );
            }
        }
    }
    Ok(out)
}

fn woven(cells: &[u16]) -> CResult<Vec<u16>> {
    let kinds: Vec<u16> = cells
        .iter()
        .copied()
        .collect::<BTreeSet<u16>>()
        .into_iter()
        .collect();
    let mut art = Vec::with_capacity(cells.len());
    for cell in cells {
        let index = kinds
            .binary_search(cell)
            .map_err(|_| "world_sky: cell kind missing".to_owned())?;
        art.push(u8::try_from(index).map_err(|_| "world_sky: too many cell kinds".to_owned())?);
    }
    let mut out = Vec::with_capacity(LONG * HIGH);
    for y in 0..HIGH {
        for x in 0..LONG {
            out.push(
                *art.get(y * WIDE + x % WIDE)
                    .ok_or_else(|| "world_sky: woven pattern out of range".to_owned())?,
            );
        }
    }
    let ground = Ground::new(&art, WIDE, HIGH, out, LONG, HIGH, (0, 0))?;
    let changed = ground.change(PATTERN_SIDE, 0, WOVEN_TRIES, 0)?;
    let mut result = Vec::with_capacity(changed.len());
    for index in changed {
        result.push(
            *kinds
                .get(usize::from(index))
                .ok_or_else(|| "world_sky: woven kind out of range".to_owned())?,
        );
    }
    Ok(result)
}

/// `cells`: a map of the console, as numbers; `tiles`: the mist's, a byte a
/// dot. The long one row by row, none where the map's pattern is even.
pub fn long_map(number: usize, cells: &[u16], tiles: &[u8]) -> CResult<Vec<u16>> {
    match number {
        CLOUDS => scattered(&rows_of(cells)?),
        MIST => banded(&rows_of(cells)?, tiles),
        FLAKES => Ok(strewn(cells)),
        SNOW => woven(&rows_of(cells)?),
        _ => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_takes_the_two_squares_side_by_side() {
        let mut cells = vec![0u16; 2048];
        cells[0] = 11;
        cells[1024] = 22;
        cells[32] = 33;
        let rows = rows_of(&cells).expect("rows");
        assert_eq!(rows.len(), 2048);
        assert_eq!(rows[0], 11);
        assert_eq!(rows[32], 22);
        assert_eq!(rows[64], 33);
    }

    #[test]
    fn strewn_repeats_and_shuffles_deterministically() {
        let cells: Vec<u16> = (0..2048).map(|n| (n % 7) as u16).collect();
        let first = strewn(&cells);
        let second = strewn(&cells);
        assert_eq!(first, second);
        assert_eq!(first.len(), 8192);
    }

    #[test]
    fn seen_flips_the_tile_rows() {
        let mut tiles = vec![0u8; 64];
        for (n, slot) in tiles.iter_mut().enumerate() {
            *slot = n as u8;
        }
        let plain = seen(0, &tiles).expect("seen");
        assert_eq!(plain[0], vec![0, 1, 2, 3, 4, 5, 6, 7]);
        let flipped = seen(0x4000, &tiles).expect("flipped");
        assert_eq!(flipped[0], vec![7, 6, 5, 4, 3, 2, 1, 0]);
        let turned = seen(0x8000, &tiles).expect("turned");
        assert_eq!(turned[0], vec![56, 57, 58, 59, 60, 61, 62, 63]);
    }
}

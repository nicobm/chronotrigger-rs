//! `cloud_field.py`: a wide sheet of clouds out of the small square that the
//! cartridge has.

use std::collections::{BTreeSet, HashMap};

use crate::convert::py_random::Random;
use crate::convert::CResult;

pub const SIDE: i32 = 64;
const SIDE_USIZE: usize = 64;
const TURN: usize = 96;
const LEAST: usize = 10;
const STEP: usize = 2;
const OFFERS: usize = 18;
const ALIKE: i32 = 12;
const NEAR: i64 = 130;
const STRETCH: f64 = 5.0;
const INF: i64 = 1_000_000_000;

fn ways() -> Vec<(f64, f64)> {
    let pi = std::f64::consts::PI;
    (0..TURN)
        .map(|n| {
            let angle = 2.0 * pi * (n as f64) / (TURN as f64);
            (angle.cos(), angle.sin())
        })
        .collect()
}

fn way_of(costs: &[Vec<i64>], start: Option<usize>) -> CResult<(Vec<i64>, Vec<Vec<i32>>)> {
    let count = costs
        .first()
        .ok_or_else(|| "cloud_field: no cut rows".to_owned())?
        .len();
    if count == 0 {
        return Err("cloud_field: no cut distances".to_owned());
    }
    let mut sums: Vec<i64> = (0..count)
        .map(|n| {
            if start.is_none() || start == Some(n) {
                0
            } else {
                INF
            }
        })
        .collect();
    let mut back: Vec<Vec<i32>> = Vec::with_capacity(costs.len());
    for row in costs {
        if row.len() != count {
            return Err("cloud_field: uneven cut rows".to_owned());
        }
        let mut wide = Vec::with_capacity(count + 2);
        wide.push(INF);
        wide.extend_from_slice(&sums);
        wide.push(INF);
        let mut next = Vec::with_capacity(count);
        let mut froms = Vec::with_capacity(count);
        for n in 0..count {
            let mut best_value = wide[n];
            let mut best_from = n as i32 - 1;
            if wide[n + 1] < best_value {
                best_value = wide[n + 1];
                best_from = n as i32;
            }
            if wide[n + 2] < best_value {
                best_value = wide[n + 2];
                best_from = n as i32 + 1;
            }
            next.push(row[n] + best_value);
            froms.push(best_from);
        }
        sums = next;
        back.push(froms);
    }
    Ok((sums, back))
}

/// For each direction the number of a distance, neighbours at most one apart,
/// for the least sum of `costs`; the end meets the beginning. And that sum.
pub fn closed_cut(costs: &[Vec<i64>]) -> CResult<(Vec<usize>, i64)> {
    if costs.len() != TURN {
        return Err(format!("cloud_field: {}/{} cut directions", costs.len(), TURN));
    }
    let (sums, back) = way_of(costs, None)?;
    let mut at = 0usize;
    let mut best = sums[0];
    for (index, value) in sums.iter().enumerate().skip(1) {
        if *value < best {
            best = *value;
            at = index;
        }
    }
    for froms in back[TURN / 2..].iter().rev() {
        let from = *froms
            .get(at)
            .ok_or_else(|| "cloud_field: cut predecessor out of range".to_owned())?;
        at = usize::try_from(from)
            .map_err(|_| "cloud_field: cut predecessor below zero".to_owned())?;
    }
    let mut rotated = costs[TURN / 2..].to_vec();
    rotated.extend_from_slice(&costs[..TURN / 2]);
    let (sums, back) = way_of(&rotated, Some(at))?;
    let total = *sums
        .get(at)
        .ok_or_else(|| "cloud_field: cut total out of range".to_owned())?;
    let mut out = Vec::with_capacity(TURN);
    for froms in back.iter().rev() {
        out.push(at);
        let from = *froms
            .get(at)
            .ok_or_else(|| "cloud_field: cut predecessor out of range".to_owned())?;
        at = usize::try_from(from)
            .map_err(|_| "cloud_field: cut predecessor below zero".to_owned())?;
    }
    out.reverse();
    let mut result = Vec::with_capacity(TURN);
    result.extend_from_slice(&out[TURN - TURN / 2..]);
    result.extend_from_slice(&out[..TURN - TURN / 2]);
    Ok((result, total))
}

fn far_apart(one: (i32, i32), other: (i32, i32), flat: bool) -> bool {
    let x = (one.0 - other.0).abs() % SIDE;
    let y = (one.1 - other.1).abs() % SIDE;
    let x = x.min(SIDE - x);
    let y = if flat { 0 } else { y.min(SIDE - y) };
    x * x + y * y >= ALIKE * ALIKE
}

/// `art`: rows of SIDE dots, which go round sideways; from the row `flat_from`
/// on they come again every SIDE rows. `colours`: a dot's 15-bit colour. The
/// sheet, as many rows, `wide` dots long, which goes round.
pub fn cloud_field(
    art: &[Vec<u16>],
    wide: usize,
    flat_from: usize,
    colours: &[u16],
    cover: f64,
    seed: u64,
) -> CResult<Vec<Vec<u16>>> {
    if art.is_empty() {
        return Err("cloud_field: empty art".to_owned());
    }
    for row in art {
        if row.len() != SIDE_USIZE {
            return Err("cloud_field: art is not 64 dots wide".to_owned());
        }
    }
    let high = art.len();
    let mut chance = Random::new(seed);
    let mut dot_set = BTreeSet::new();
    for row in art {
        for dot in row {
            dot_set.insert(*dot);
        }
    }
    let dots: Vec<u16> = dot_set.into_iter().collect();
    let colour_of = |dot: u16| -> CResult<u16> {
        colours
            .get(usize::from(dot))
            .copied()
            .ok_or_else(|| format!("cloud_field: no colour for dot {dot}"))
    };
    let mut differ: HashMap<(u16, u16), i64> = HashMap::new();
    for a in &dots {
        let ca = colour_of(*a)?;
        for b in &dots {
            let cb = colour_of(*b)?;
            let mut sum = 0i64;
            for at in [0u32, 5, 10] {
                let left = i64::from((ca >> at) & 31);
                let right = i64::from((cb >> at) & 31);
                sum += (left - right).abs();
            }
            differ.insert((*a, *b), sum);
        }
    }

    let pi = std::f64::consts::PI;
    let mut waves: Vec<(i32, f64, f64)> = Vec::with_capacity(6);
    for _ in 0..6 {
        let turns = chance.randrange_between(1, 9) as i32;
        let fall = chance.uniform(0.5, 1.5) * pi / 90.0;
        let start = chance.uniform(0.0, 6.3);
        waves.push((turns, fall, start));
    }
    let mut moves: Vec<Vec<(i32, i32)>> = Vec::with_capacity(high);
    for y in 0..high {
        let mut row = Vec::with_capacity(wide);
        for x in 0..wide {
            let mut across = 0.0;
            let mut down = 0.0;
            for (n, (turns, fall, start)) in waves.iter().enumerate() {
                let wave = (2.0 * pi * f64::from(*turns) * (x as f64) / (wide as f64)
                    + fall * (y as f64)
                    + start)
                    .sin();
                if n % 2 == 1 {
                    across += wave;
                } else {
                    down += wave;
                }
            }
            let move_x = (across * STRETCH / 3.0).round_ties_even() as i32;
            let depth = ((y as f64 - flat_from as f64).max(0.0) / f64::from(SIDE)).min(1.0);
            let move_y = (down * STRETCH / 3.0 * depth).round_ties_even() as i32;
            row.push((move_x, move_y));
        }
        moves.push(row);
    }

    let dot_of = |x: usize, y: usize, offset: (i32, i32)| -> CResult<u16> {
        let (a, b) = *moves
            .get(y)
            .and_then(|row| row.get(x))
            .ok_or_else(|| "cloud_field: move out of range".to_owned())?;
        let mut row = y as i64 + i64::from(b) + i64::from(offset.1);
        if y as i64 + i64::from(b) >= flat_from as i64 + 4 || offset.1 != 0 {
            row = flat_from as i64 + (row - flat_from as i64).rem_euclid(i64::from(SIDE));
        }
        if row < 0 {
            return Err("cloud_field: sampled row before the art".to_owned());
        }
        let row_index = (row as usize).min(high - 1);
        let col = (x as i64 + i64::from(a) + i64::from(offset.0))
            .rem_euclid(i64::from(SIDE)) as usize;
        art.get(row_index)
            .and_then(|line| line.get(col))
            .copied()
            .ok_or_else(|| "cloud_field: art sample out of range".to_owned())
    };

    let mut out: Vec<Vec<u16>> = Vec::with_capacity(high);
    for y in 0..high {
        let mut row = Vec::with_capacity(wide);
        for x in 0..wide {
            row.push(dot_of(x, y, (0, 0))?);
        }
        out.push(row);
    }
    let mut laid: Vec<Vec<(i32, i32)>> = vec![vec![(0, 0); wide]; high];
    let mut middles: Vec<(i32, i32, (i32, i32))> = Vec::new();
    let mut area: i64 = 0;
    let wide_i64 = i64::try_from(wide).map_err(|_| "cloud_field: width too large".to_owned())?;
    let ways = ways();
    while (area as f64) < cover * (wide as f64) * (high as f64) {
        let mut most = chance.randrange_between(26, 62) as i32;
        let x = chance.randrange(wide as u32) as i32;
        let y = chance.randrange((high + 30) as u32) as i32;
        let flat = y - most < flat_from as i32 + 8;
        if flat {
            most = most.min(30);
        }
        let mut near: Vec<(i32, i32)> = Vec::new();
        for (a, b, offset) in &middles {
            let dx = i64::from((a - x).abs());
            let distance_x = dx.min(wide_i64 - dx);
            let dy = i64::from(b - y);
            if distance_x * distance_x + dy * dy < NEAR * NEAR {
                near.push(*offset);
            }
        }
        let mut best: Option<(i64, Vec<usize>, (i32, i32))> = None;
        let radii: Vec<i32> = (LEAST..most as usize).step_by(STEP).map(|n| n as i32).collect();
        if radii.is_empty() {
            return Err("cloud_field: no cut radii".to_owned());
        }
        let mut places: Vec<Vec<(i32, i32)>> = Vec::with_capacity(ways.len());
        for (across, down) in &ways {
            let mut line = Vec::with_capacity(radii.len());
            for radius in &radii {
                let off_x = (f64::from(*radius) * across) as i32;
                let off_y = (f64::from(*radius) * down) as i32;
                let px = (x + off_x).rem_euclid(wide as i32);
                line.push((px, y + off_y));
            }
            places.push(line);
        }
        for _ in 0..OFFERS {
            let offset_x = chance.randrange(SIDE as u32) as i32;
            let offset_y = if flat {
                0
            } else {
                chance.randrange(SIDE as u32) as i32
            };
            let offset = (offset_x, offset_y);
            let laid_row = (y as usize).min(high - 1);
            let laid_col = x as usize;
            let here = *laid
                .get(laid_row)
                .and_then(|row| row.get(laid_col))
                .ok_or_else(|| "cloud_field: laid offset out of range".to_owned())?;
            if !far_apart(offset, here, flat)
                || near
                    .iter()
                    .rev()
                    .take(6)
                    .any(|one| !far_apart(offset, *one, flat))
            {
                continue;
            }
            let mut costs: Vec<Vec<i64>> = Vec::with_capacity(places.len());
            for line in &places {
                let mut row = Vec::with_capacity(line.len());
                for &(a, b) in line {
                    if (0..high as i32).contains(&b) {
                        let out_value = *out
                            .get(b as usize)
                            .and_then(|line| line.get(a as usize))
                            .ok_or_else(|| "cloud_field: out sample out of range".to_owned())?;
                        let dot_value = dot_of(a as usize, b as usize, offset)?;
                        let d = *differ
                            .get(&(out_value, dot_value))
                            .ok_or_else(|| "cloud_field: unknown dot pair".to_owned())?;
                        row.push(d + 1);
                    } else {
                        row.push(0);
                    }
                }
                costs.push(row);
            }
            let (cut, total) = closed_cut(&costs)?;
            if best.as_ref().is_none_or(|found| total < found.0) {
                best = Some((total, cut, offset));
            }
        }
        let Some((_, cut, offset)) = best else {
            area += 200;
            continue;
        };
        let limits: Vec<i32> = cut
            .iter()
            .map(|n| LEAST as i32 + STEP as i32 * (*n as i32))
            .collect();
        let start_y = (y - most).max(0) as usize;
        let end_y = ((y + most + 1) as usize).min(high);
        for b in start_y..end_y {
            for a in (x - most)..=(x + most) {
                let dx = f64::from(a - x);
                let dy = f64::from(b as i32 - y);
                let distance = dx.hypot(dy);
                if distance >= f64::from(most) {
                    continue;
                }
                let mut turn = dy.atan2(dx) * (TURN as f64) / (2.0 * pi);
                turn = turn.rem_euclid(TURN as f64);
                let low = turn.trunc() as i32;
                let part = turn % 1.0;
                let low_index = low.rem_euclid(TURN as i32) as usize;
                let next_index = (low + 1).rem_euclid(TURN as i32) as usize;
                let threshold = f64::from(limits[low_index]) * (1.0 - part)
                    + f64::from(limits[next_index]) * part;
                if distance < threshold {
                    let col = a.rem_euclid(wide as i32) as usize;
                    let value = dot_of(col, b, offset)?;
                    out[b][col] = value;
                    laid[b][col] = offset;
                    area += 1;
                }
            }
        }
        middles.push((x, y, offset));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_cut_prefers_the_cheapest_ring() {
        let costs = vec![vec![1i64, 5, 9]; TURN];
        let (cut, total) = closed_cut(&costs).expect("cut");
        assert_eq!(cut.len(), TURN);
        assert_eq!(total, TURN as i64);
        assert!(cut.iter().all(|value| *value == 0));
    }

    #[test]
    fn far_apart_wraps_and_ignores_rows_when_flat() {
        assert!(far_apart((0, 0), (12, 0), false));
        assert!(!far_apart((0, 4), (0, 0), false));
        assert!(far_apart((0, 50), (0, 0), false));
        assert!(!far_apart((0, 50), (0, 0), true));
    }
}

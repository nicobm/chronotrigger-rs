//! `scene_planes.py`: larger grounds and longer horizons from the small
//! ones of the cartridge.

use std::collections::HashMap;

use crate::convert::scene_random::PyRandom;
use crate::convert::CResult;

const STEP: usize = 4;
const SEED: usize = 3;
const LEAST: usize = 16;
const MOST: usize = 2400;
const PLAIN_MOST: usize = 4500;
const TRIES: usize = 600;
const WORLD_TRIES: usize = 300;
const SQUARE: usize = 64 * 64;

type Column = (Vec<Option<u16>>, Vec<Option<u16>>);

pub struct Ground {
    wide: usize,
    high: usize,
    full_wide: usize,
    full_high: usize,
    kept: (usize, usize),
    art: Vec<u8>,
    out: Vec<u8>,
    beside: Vec<u8>,
    below: Vec<u8>,
}

impl Ground {
    pub fn new(
        art: &[u8],
        wide: usize,
        high: usize,
        out: Vec<u8>,
        full_wide: usize,
        full_high: usize,
        kept: (usize, usize),
    ) -> CResult<Self> {
        if wide == 0 || high == 0 {
            return Err("ground has no size".to_owned());
        }
        if art.len() < wide * high {
            return Err("ground art is smaller than its shape".to_owned());
        }
        if out.len() != full_wide * full_high {
            return Err("ground result has the wrong size".to_owned());
        }
        let mut beside = vec![0u8; 0x10000];
        let mut below = vec![0u8; 0x10000];
        for y in 0..high {
            for x in 0..wide {
                let tile = usize::from(art[y * wide + x]) << 8;
                let right = usize::from(art[y * wide + (x + 1) % wide]);
                let under = usize::from(art[(y + 1) % high * wide + x]);
                beside[tile | right] = 1;
                below[tile | under] = 1;
            }
        }
        Ok(Self {
            wide,
            high,
            full_wide,
            full_high,
            kept,
            art: art[..wide * high].to_vec(),
            out,
            beside,
            below,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn take(
        &self,
        from: &[u8],
        from_wide: usize,
        from_high: usize,
        across: i64,
        down: i64,
        at: usize,
        patch: &mut HashMap<usize, u8>,
        edge: &mut Vec<usize>,
    ) -> CResult<bool> {
        let row = at / self.full_wide;
        let column = at % self.full_wide;
        if row < self.kept.1 && column < self.kept.0 {
            return Ok(false);
        }
        if from_wide == 0 || from_high == 0 {
            return Err("empty ground art".to_owned());
        }
        let from_row = (row as i64 + down).rem_euclid(from_high as i64) as usize;
        let from_column = (column as i64 + across).rem_euclid(from_wide as i64) as usize;
        let value = *from
            .get(from_row * from_wide + from_column)
            .ok_or_else(|| "ground art index out of range".to_owned())?;
        patch.insert(at, value);
        edge.push(at);
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    fn grow(
        &self,
        from: &[u8],
        from_wide: usize,
        across: i64,
        down: i64,
        from_high: usize,
        most: usize,
        x: usize,
        y: usize,
    ) -> CResult<Option<HashMap<usize, u8>>> {
        let wide = self.full_wide;
        let size = wide * self.full_high;
        let mut patch: HashMap<usize, u8> = HashMap::new();
        let mut edge: Vec<usize> = Vec::new();
        for row in 0..SEED {
            for column in 0..SEED {
                let at = (y + row) % self.full_high * wide + (x + column) % wide;
                if !self.take(
                    from, from_wide, from_high, across, down, at, &mut patch, &mut edge,
                )? {
                    return Ok(None);
                }
            }
        }
        while let Some(at) = edge.pop() {
            let tile = *patch
                .get(&at)
                .ok_or_else(|| "ground patch tile missing".to_owned())?;
            let tile_index = usize::from(tile);
            let right = if (at + 1) % wide != 0 {
                at + 1
            } else {
                at + 1 - wide
            };
            let left = if at % wide != 0 {
                at - 1
            } else {
                at + wide - 1
            };
            let under = (at + wide) % size;
            let over = if at >= wide {
                at - wide
            } else {
                at + size - wide
            };
            let out_at = |index: usize| -> CResult<u8> {
                self.out
                    .get(index)
                    .copied()
                    .ok_or_else(|| "ground result index out of range".to_owned())
            };
            let out_right = usize::from(out_at(right)?);
            let out_left = usize::from(out_at(left)?);
            let out_under = usize::from(out_at(under)?);
            let out_over = usize::from(out_at(over)?);
            let neighbours = [
                (right, self.beside[(tile_index << 8) | out_right] != 0),
                (left, self.beside[(out_left << 8) | tile_index] != 0),
                (under, self.below[(tile_index << 8) | out_under] != 0),
                (over, self.below[(out_over << 8) | tile_index] != 0),
            ];
            for (near, fits) in neighbours {
                if !fits && !patch.contains_key(&near) {
                    if patch.len() >= most {
                        return Ok(None);
                    }
                    if !self.take(
                        from, from_wide, from_high, across, down, near, &mut patch, &mut edge,
                    )? {
                        return Ok(None);
                    }
                }
            }
        }
        Ok(Some(patch))
    }

    pub fn change(
        mut self,
        pattern_side: usize,
        plain: usize,
        tries: usize,
        level: usize,
    ) -> CResult<Vec<u8>> {
        if pattern_side == 0 || !self.wide.is_multiple_of(pattern_side) || !self.high.is_multiple_of(pattern_side) {
            return Err("ground pattern does not divide its shape".to_owned());
        }
        let mut patterns: Vec<(Vec<u8>, usize)> = Vec::new();
        let mut y = 0usize;
        while y < self.high {
            let mut x = 0usize;
            while x < self.wide {
                let mut block = Vec::with_capacity(pattern_side * pattern_side);
                for n in 0..pattern_side {
                    for k in 0..pattern_side {
                        let index = (y + n) * self.wide + x + k;
                        block.push(
                            *self
                                .art
                                .get(index)
                                .ok_or_else(|| "ground pattern index out of range".to_owned())?,
                        );
                    }
                }
                if let Some((_, count)) = patterns.iter_mut().find(|(pattern, _)| *pattern == block) {
                    *count += 1;
                } else {
                    patterns.push((block, 1));
                }
                x += pattern_side;
            }
            y += pattern_side;
        }
        let mut most_pattern: Option<Vec<u8>> = None;
        let mut most_count = 0usize;
        for (pattern, count) in &patterns {
            if *count > most_count {
                most_count = *count;
                most_pattern = Some(pattern.clone());
            }
        }
        let pattern = most_pattern.ok_or_else(|| "ground has no pattern".to_owned())?;
        let bare: Vec<bool> = (0..=255u8).map(|tile| pattern.contains(&tile)).collect();
        let squares = self.full_wide * self.full_high / SQUARE;
        let mut chance = PyRandom::new(1);
        for number in 0..tries * squares {
            let across = STEP * chance.randrange_one(self.wide / STEP)?;
            let down = STEP * chance.randrange_one(self.high / STEP)?;
            let x = chance.randrange_one(self.full_wide)?;
            let y = chance.randrange_one(self.full_high)?;
            let patch = if number < plain * squares {
                self.grow(&pattern, pattern_side, 0, 0, pattern_side, PLAIN_MOST, x, y)?
            } else {
                let down_used = if y < level { 0 } else { down };
                let patch = self.grow(
                    &self.art,
                    self.wide,
                    across as i64,
                    down_used as i64,
                    self.high,
                    MOST,
                    x,
                    y,
                )?;
                if let Some(patch) = &patch {
                    let mut difference = 0i64;
                    for (at, tile) in patch {
                        let old = *self
                            .out
                            .get(*at)
                            .ok_or_else(|| "ground result index out of range".to_owned())?;
                        difference += i64::from(bare[usize::from(*tile)])
                            - i64::from(bare[usize::from(old)]);
                    }
                    if difference > 0 {
                        continue;
                    }
                }
                patch
            };
            if let Some(patch) = patch
                && patch.len() >= LEAST
            {
                for (at, tile) in patch {
                    if let Some(slot) = self.out.get_mut(at) {
                        *slot = tile;
                    } else {
                        return Err("ground result index out of range".to_owned());
                    }
                }
            }
        }
        Ok(self.out)
    }
}

/// `wider(square, side, copies, pattern_side, plain)`.
pub fn wider(
    square: &[u8],
    side: usize,
    copies: usize,
    pattern_side: usize,
    plain: usize,
) -> CResult<Vec<u8>> {
    if square.len() < side * side {
        return Err("ground square is smaller than its side".to_owned());
    }
    let full = side
        .checked_mul(copies)
        .ok_or_else(|| "ground is too large".to_owned())?;
    let mut out = Vec::with_capacity(full * full);
    for y in 0..full {
        for x in 0..full {
            out.push(square[y % side * side + x % side]);
        }
    }
    Ground::new(square, side, side, out, full, full, (side, side))?
        .change(pattern_side, plain, TRIES, 0)
}

/// `world(art, wide, high, rest, full_wide, full_high, pattern_side, plain)`.
#[allow(clippy::too_many_arguments)]
pub fn world(
    art: &[u8],
    wide: usize,
    high: usize,
    rest: usize,
    full_wide: usize,
    full_high: usize,
    pattern_side: usize,
    plain: usize,
) -> CResult<Vec<u8>> {
    if wide == 0 || high == 0 || rest >= high {
        return Err("invalid world art shape".to_owned());
    }
    if full_high < high {
        return Err("world is shorter than its art".to_owned());
    }
    if art.len() < wide * high {
        return Err("world art is smaller than its shape".to_owned());
    }
    let mut rows: Vec<usize> = (0..high).collect();
    for n in 0..full_high - high {
        rows.push(rest + n % (high - rest));
    }
    let mut out = Vec::with_capacity(full_wide * full_high);
    for row in rows {
        for x in 0..full_wide {
            out.push(art[row * wide + x % wide]);
        }
    }
    Ground::new(art, wide, high, out, full_wide, full_high, (wide, high))?
        .change(pattern_side, plain, WORLD_TRIES, high)
}

/// `apart(one, other)`.
#[must_use]
pub fn apart(one: &[Option<u16>], other: &[Option<u16>]) -> i64 {
    let mut out = 0i64;
    for (a, b) in one.iter().zip(other.iter()) {
        match (a, b) {
            (Some(a), Some(b)) => {
                for at in [0u32, 5, 10] {
                    let left = i64::from((u32::from(*a) >> at) & 31);
                    let right = i64::from((u32::from(*b) >> at) & 31);
                    out += (left - right).abs();
                }
            }
            (None, None) => {}
            _ => out += 60,
        }
    }
    out
}

/// `panorama(columns, length, most)`.
pub fn panorama(
    columns: &[Column],
    length: usize,
    most: i64,
) -> CResult<Vec<usize>> {
    let count = columns.len();
    if count == 0 {
        return Err("panorama has no columns".to_owned());
    }
    let mut after: Vec<Vec<usize>> = Vec::with_capacity(count);
    for one in 0..count {
        let mut choices = Vec::new();
        for other in 0..count {
            if other == (one + 1) % count || apart(&columns[one].1, &columns[other].0) <= most {
                choices.push(other);
            }
        }
        after.push(choices);
    }
    let mut chance = PyRandom::new(1);
    let mut out: Vec<usize> = (0..count).collect();
    while out.len() < length || !after[out[out.len() - 1]].contains(&0) {
        let last = out[out.len() - 1];
        let recent_start = out.len().saturating_sub(3);
        let recent = &out[recent_start..];
        let mut choice: Vec<usize> = after[last]
            .iter()
            .copied()
            .filter(|other| !recent.contains(other))
            .collect();
        if choice.is_empty() {
            choice = after[last].clone();
        }
        let index = chance.choice_index(choice.len())?;
        out.push(choice[index]);
        if out.len() > length {
            let keep = count.max(length.saturating_sub(4 * count));
            out.truncate(keep);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apart_checks_colours_and_none() {
        assert_eq!(apart(&[None, Some(0x001F)], &[None, Some(0x041F)]), 1);
        assert_eq!(apart(&[None], &[Some(1)]), 60);
        assert_eq!(apart(&[None], &[None]), 0);
    }

    #[test]
    fn wider_keeps_the_kept_corner() {
        let square: Vec<u8> = (0..16).map(|value| value as u8 % 4).collect();
        let out = wider(&square, 4, 2, 2, 0).expect("wider");
        assert_eq!(out.len(), 64);
        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(out[y * 8 + x], square[y * 4 + x]);
            }
        }
    }
}

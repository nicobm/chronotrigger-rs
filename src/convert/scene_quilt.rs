//! `scene_quilt.py`: long strips of clouds, hills and houses from the short
//! ones of the cartridge, for a wide window.

use crate::convert::pack::Pack;
use crate::convert::scene_random::PyRandom;
use crate::convert::CResult;

const BARE: i64 = 60;
const DRAWS: usize = 100;

type Seldom = (i64, i64, i64);

fn differ(one: Option<u16>, other: Option<u16>) -> i64 {
    match (one, other) {
        (None, None) => 0,
        (Some(a), Some(b)) => {
            let mut out = 0i64;
            for at in [0u32, 5, 10] {
                let left = i64::from((u32::from(a) >> at) & 31);
                let right = i64::from((u32::from(b) >> at) & 31);
                out += (left - right).abs();
            }
            out
        }
        _ => BARE,
    }
}

fn seam(cost: &[Vec<i64>]) -> CResult<(i64, Vec<usize>)> {
    if cost.is_empty() || cost[0].is_empty() {
        return Err("empty seam".to_owned());
    }
    let wide = cost[0].len();
    let mut sums = cost[0].clone();
    let mut ways: Vec<Vec<usize>> = Vec::new();
    for row in &cost[1..] {
        if row.len() != wide {
            return Err("seam rows have different widths".to_owned());
        }
        let mut way = Vec::with_capacity(wide);
        for x in 0..wide {
            let start = x.saturating_sub(1);
            let end = (x + 2).min(wide);
            let mut best: Option<(i64, usize, usize)> = None;
            for to in start..end {
                let sum = *sums.get(to).ok_or_else(|| "seam index out of range".to_owned())?;
                let candidate = (sum, to.abs_diff(x), to);
                if best.is_none_or(|current| candidate < current) {
                    best = Some(candidate);
                }
            }
            way.push(best.ok_or_else(|| "seam has no way".to_owned())?.2);
        }
        let mut next = Vec::with_capacity(wide);
        for x in 0..wide {
            let to = *way.get(x).ok_or_else(|| "seam way missing".to_owned())?;
            let left = *sums.get(to).ok_or_else(|| "seam sum missing".to_owned())?;
            let own = *row.get(x).ok_or_else(|| "seam cost missing".to_owned())?;
            next.push(left.checked_add(own).ok_or_else(|| "seam sum overflow".to_owned())?);
        }
        sums = next;
        ways.push(way);
    }
    let mut at = 0usize;
    for index in 1..sums.len() {
        if *sums.get(index).ok_or_else(|| "seam sum missing".to_owned())? < sums[at] {
            at = index;
        }
    }
    let price = *sums.get(at).ok_or_else(|| "seam sum missing".to_owned())?;
    let mut out = vec![at];
    for way in ways.iter().rev() {
        at = *way.get(at).ok_or_else(|| "seam way index out of range".to_owned())?;
        out.push(at);
    }
    out.reverse();
    Ok((price, out))
}

fn cost_of<C>(
    left: &[Vec<u16>],
    right: &[Vec<u16>],
    colour_of: &C,
) -> CResult<Vec<Vec<i64>>>
where
    C: Fn(u16) -> CResult<Option<u16>>,
{
    let width = left.len();
    let rows = left.first().map_or(0, Vec::len);
    let mut cost = vec![vec![0i64; width]; rows];
    for (x, (one, other)) in left.iter().zip(right.iter()).enumerate() {
        for (row, (a, b)) in one.iter().zip(other.iter()).enumerate() {
            let colour_a = colour_of(*a)?;
            let colour_b = colour_of(*b)?;
            let slot = cost
                .get_mut(row)
                .and_then(|line| line.get_mut(x))
                .ok_or_else(|| "quilt cost shape mismatch".to_owned())?;
            *slot = differ(colour_a, colour_b);
        }
    }
    Ok(cost)
}

fn joined(
    left: &[Vec<u16>],
    right: &[Vec<u16>],
    cuts: &[usize],
) -> CResult<Vec<Vec<u16>>> {
    if left.len() != right.len() {
        return Err("quilt join widths differ".to_owned());
    }
    let mut out = Vec::with_capacity(left.len());
    for x in 0..left.len() {
        let use_right = |row: usize| -> bool {
            cuts.get(row).is_some_and(|cut| x >= *cut)
        };
        let mut column = Vec::with_capacity(cuts.len());
        for row in 0..cuts.len() {
            let source = if use_right(row) { right } else { left };
            let value = source
                .get(x)
                .and_then(|one| one.get(row))
                .copied()
                .ok_or_else(|| "quilt join index out of range".to_owned())?;
            column.push(value);
        }
        out.push(column);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn comes_too_soon(
    x: i64,
    wide: i64,
    at: i64,
    seldom: &[Seldom],
    last_at: &[(Seldom, i64)],
    began: &[(Seldom, i64)],
    art_wide: usize,
    length: usize,
) -> Option<Vec<(Seldom, i64)>> {
    let mut found: Vec<(Seldom, i64)> = Vec::new();
    for &one in seldom {
        let (first, end, apart) = one;
        for turn in [0i64, art_wide as i64] {
            if x < end + turn && x + wide > first + turn {
                if x > first + turn || x + wide < end + turn {
                    return None;
                }
                let here = at + first + turn - x;
                if let Some((_, before)) = last_at.iter().find(|(key, _)| *key == one)
                    && here - *before < apart
                {
                    return None;
                }
                if let Some((_, before)) = began.iter().find(|(key, _)| *key == one)
                    && here + apart > length as i64 + *before
                {
                    return None;
                }
                if let Some(slot) = found.iter_mut().find(|(key, _)| *key == one) {
                    slot.1 = here;
                } else {
                    found.push((one, here));
                }
            }
        }
    }
    Some(found)
}

struct Best {
    price: f64,
    cuts: Option<Vec<usize>>,
    new: Vec<Vec<u16>>,
    x: usize,
    wide: usize,
    found: Vec<(Seldom, i64)>,
}

/// `quilt(piece, art_wide, colour_of, length, overlap, pieces, heights, ...)`.
#[allow(clippy::too_many_arguments)]
pub fn quilt<P, C>(
    piece: P,
    art_wide: usize,
    colour_of: &C,
    length: usize,
    overlap: usize,
    pieces: (usize, usize),
    heights: &[i64],
    seldom: &[Seldom],
    tries: usize,
    number: u32,
    plainly: i64,
) -> CResult<Vec<Vec<u16>>>
where
    P: Fn(usize, i64) -> CResult<Vec<u16>>,
    C: Fn(u16) -> CResult<Option<u16>>,
{
    if art_wide == 0 || heights.is_empty() {
        return Err("quilt needs art and heights".to_owned());
    }
    if pieces.1 <= pieces.0 {
        return Err("quilt needs a pieces range".to_owned());
    }
    let mut chance = PyRandom::new(number);
    let mut taken = vec![0i64; art_wide];
    let mut last_at: Vec<(Seldom, i64)> = Vec::new();
    let mut began: Vec<(Seldom, i64)> = Vec::new();
    let mut out: Option<Vec<Vec<u16>>> = None;
    loop {
        if let Some(columns) = &out
            && columns.len() >= length + overlap
        {
            break;
        }
        let mut best: Option<Best> = None;
        let mut tried = 0usize;
        for _ in 0..DRAWS * tries {
            if tried == tries {
                break;
            }
            let base = chance.randrange_between(pieces.0 as i64, pieces.1 as i64)?;
            let wide = usize::try_from(base).map_err(|_| "bad quilt piece width")? + 2 * overlap;
            let x = chance.randrange_one(art_wide)?;
            let height_index = chance.choice_index(heights.len())?;
            let height = heights[height_index];
            let at = match &out {
                Some(columns) => columns
                    .len()
                    .checked_sub(overlap)
                    .ok_or_else(|| "quilt output shorter than overlap".to_owned())?,
                None => 0,
            };
            let Some(found) = comes_too_soon(
                x as i64,
                wide as i64,
                at as i64,
                seldom,
                &last_at,
                &began,
                art_wide,
                length,
            ) else {
                continue;
            };
            tried += 1;
            let mut new: Vec<Vec<u16>> = Vec::with_capacity(wide);
            for n in 0..wide {
                let column_x = (x + n) % art_wide;
                new.push(piece(column_x, height)?);
            }
            let (mut price, cuts) = match &out {
                None => (0.0, None),
                Some(columns) => {
                    let left = columns
                        .get(columns.len() - overlap..)
                        .ok_or_else(|| "quilt overlap out of range".to_owned())?;
                    let right = new
                        .get(..overlap)
                        .ok_or_else(|| "quilt new piece shorter than overlap".to_owned())?;
                    let cost = cost_of(left, right, colour_of)?;
                    let (seam_price, cuts) = seam(&cost)?;
                    (seam_price as f64, Some(cuts))
                }
            };
            if at + wide >= length + overlap {
                let columns = out
                    .as_ref()
                    .ok_or_else(|| "quilt tail has no output yet".to_owned())?;
                let tail_start = length
                    .checked_sub(at)
                    .ok_or_else(|| "quilt tail starts before output".to_owned())?;
                let tail_end = tail_start + overlap;
                let left = new
                    .get(tail_start..tail_end)
                    .ok_or_else(|| "quilt new piece has no tail".to_owned())?;
                let right = columns
                    .get(..overlap)
                    .ok_or_else(|| "quilt output shorter than overlap".to_owned())?;
                let tail_price = seam(&cost_of(left, right, colour_of)?)?.0;
                price += tail_price as f64;
            }
            let mut taken_sum = 0i64;
            for n in 0..wide {
                taken_sum = taken_sum
                    .checked_add(taken[(x + n) % art_wide])
                    .ok_or_else(|| "quilt use count overflow".to_owned())?;
            }
            price += (plainly as f64) * (taken_sum as f64) / (wide as f64);
            if best.as_ref().is_none_or(|current| price < current.price) {
                best = Some(Best {
                    price,
                    cuts,
                    new,
                    x,
                    wide,
                    found,
                });
            }
        }
        let Best {
            mut cuts,
            new,
            x,
            wide,
            found,
            ..
        } = best.ok_or_else(|| "nothing of the art may come here".to_owned())?;
        out = match out {
            None => Some(new),
            Some(old) => {
                let old_start = old
                    .len()
                    .checked_sub(overlap)
                    .ok_or_else(|| "quilt output shorter than overlap".to_owned())?;
                let left = old
                    .get(old_start..)
                    .ok_or_else(|| "quilt overlap out of range".to_owned())?;
                let right = new
                    .get(..overlap)
                    .ok_or_else(|| "quilt piece shorter than overlap".to_owned())?;
                let seam_cuts = cuts.take().ok_or_else(|| "quilt seam missing".to_owned())?;
                let join = joined(left, right, &seam_cuts)?;
                let mut combined = Vec::with_capacity(old.len() + new.len() - overlap);
                combined.extend_from_slice(old.get(..old_start).ok_or("quilt prefix missing")?);
                combined.extend(join);
                combined.extend_from_slice(
                    new.get(overlap..)
                        .ok_or_else(|| "quilt piece shorter than overlap".to_owned())?,
                );
                Some(combined)
            }
        };
        for (one, here) in found {
            if let Some(slot) = last_at.iter_mut().find(|(key, _)| *key == one) {
                slot.1 = here;
            } else {
                last_at.push((one, here));
            }
            if !began.iter().any(|(key, _)| *key == one) {
                began.push((one, here));
            }
        }
        for n in 0..wide {
            let slot = &mut taken[(x + n) % art_wide];
            *slot = slot.checked_add(1).ok_or("quilt use count overflow")?;
        }
    }
    let columns = out.ok_or_else(|| "quilt produced nothing".to_owned())?;
    let tail = columns
        .get(length..length + overlap)
        .ok_or_else(|| "quilt has no tail".to_owned())?;
    let head = columns
        .get(..overlap)
        .ok_or_else(|| "quilt has no head".to_owned())?;
    let tail_cuts = seam(&cost_of(tail, head, colour_of)?)?.1;
    let tail_joined = joined(tail, head, &tail_cuts)?;
    let mut final_columns = Vec::with_capacity(length);
    final_columns.extend(tail_joined);
    final_columns.extend_from_slice(
        columns
            .get(overlap..length)
            .ok_or_else(|| "quilt output shorter than its length".to_owned())?,
    );
    let rows = final_columns.first().map_or(0, Vec::len);
    let mut out_rows = vec![Vec::with_capacity(final_columns.len()); rows];
    for (row, out_row) in out_rows.iter_mut().enumerate() {
        for column in &final_columns {
            let value = *column
                .get(row)
                .ok_or_else(|| "quilt column height mismatch".to_owned())?;
            out_row.push(value);
        }
    }
    Ok(out_rows)
}

/// For `quilt`: a strip over nothing that lies lower by its height, its foot
/// cut off.
pub fn lowered(rows: &[Vec<u16>]) -> impl Fn(usize, i64) -> CResult<Vec<u16>> + '_ {
    move |x, height| {
        let height = usize::try_from(height).map_err(|_| "negative quilt height".to_owned())?;
        let mut column = vec![0u16; height];
        let remaining = rows.len().saturating_sub(height);
        for y in 0..remaining {
            let row = rows.get(y).ok_or_else(|| "lowered row missing".to_owned())?;
            let value = *row
                .get(x)
                .ok_or_else(|| format!("lowered column {x} out of range"))?;
            column.push(value);
        }
        Ok(column)
    }
}

/// A strip of dots, numbers among all colours, as tiles, each once, the
/// first empty, and its map row by row.
pub fn pack_strip(
    pack: &mut Pack,
    name: &str,
    rows: &[Vec<u16>],
    palette: u8,
    colours: u16,
) -> CResult<()> {
    if rows.is_empty() || colours == 0 {
        return Err(format!("{name}: empty strip"));
    }
    let height = rows.len();
    let width = rows[0].len();
    if !height.is_multiple_of(8) || !width.is_multiple_of(8) {
        return Err(format!("{name}: strip is not whole tiles"));
    }
    if rows.iter().any(|row| row.len() != width) {
        return Err(format!("{name}: strip rows differ in length"));
    }
    let mut numbers: Vec<(Vec<u8>, u16)> = vec![(vec![0u8; 64], 0)];
    let mut cells: Vec<u8> = Vec::new();
    for top in (0..height).step_by(8) {
        for left in (0..width).step_by(8) {
            let mut tile = Vec::with_capacity(64);
            for row_index in top..top + 8 {
                let row = rows
                    .get(row_index)
                    .ok_or_else(|| format!("{name}: strip row out of range"))?;
                for column_index in left..left + 8 {
                    let dot = *row
                        .get(column_index)
                        .ok_or_else(|| format!("{name}: strip column out of range"))?;
                    tile.push(
                        u8::try_from(dot % colours)
                            .map_err(|_| format!("{name}: strip colour out of range"))?,
                    );
                }
            }
            let index = if let Some((_, index)) = numbers.iter().find(|(known, _)| *known == tile) {
                *index
            } else {
                let index = u16::try_from(numbers.len())
                    .map_err(|_| format!("{name}: too many strip tiles"))?;
                numbers.push((tile, index));
                index
            };
            cells.extend_from_slice(&index.to_le_bytes());
            cells.push(palette);
            cells.push(0);
            cells.push(0);
            cells.push(0);
        }
    }
    let mut tiles = Vec::with_capacity(numbers.len() * 64);
    for (tile, _) in &numbers {
        tiles.extend_from_slice(tile);
    }
    let tiles_name = format!("{name}_tiles");
    pack.raw(&tiles_name, &tiles, 64)?;
    pack.raw(name, &cells, 6)
}

/// It is the same in both versions, and takes a while.
pub fn share_strip(pack: &mut Pack, name: &str) -> CResult<()> {
    let tiles_name = format!("{name}_tiles");
    pack.share(&[&tiles_name, name]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seam_goes_around_the_cheapest_dots() {
        let cost = vec![vec![5, 1, 4], vec![2, 9, 3], vec![7, 2, 6]];
        let (price, cuts) = seam(&cost).expect("seam");
        assert_eq!(price, 5);
        assert_eq!(cuts, vec![1, 0, 1]);
    }

    #[test]
    fn quilt_builds_a_loop_of_synthetic_columns() {
        let piece = |x: usize, height: i64| -> CResult<Vec<u16>> {
            let height = usize::try_from(height).map_err(|_| "negative height")?;
            let mut column = vec![0u16; height];
            for row in height..3 {
                column.push(((x + row) as u16) % 5);
            }
            Ok(column)
        };
        let colour_of = |dot: u16| -> CResult<Option<u16>> {
            Ok(if dot == 0 { None } else { Some(dot) })
        };
        let out = quilt(piece, 4, &colour_of, 16, 4, (2, 4), &[0, 1], &[], 5, 1, 10)
            .expect("quilt");
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|row| row.len() == 16));
        assert!(out.iter().flatten().all(|dot| *dot < 5));
    }

    #[test]
    fn pack_strip_deduplicates_tiles_and_shares_names() {
        let mut pack = Pack::new();
        let rows = vec![vec![0u16; 8]; 8];
        pack_strip(&mut pack, "strip", &rows, 2, 16).expect("pack strip");
        assert_eq!(pack.shape("strip_tiles").expect("shape"), (64, 1));
        assert_eq!(pack.shape("strip").expect("shape"), (6, 1));
        assert_eq!(pack.data("strip").expect("data"), &[0, 0, 2, 0, 0, 0]);
        share_strip(&mut pack, "strip").expect("share strip");
        assert!(pack.shared.contains("strip"));
        assert!(pack.shared.contains("strip_tiles"));
    }
}

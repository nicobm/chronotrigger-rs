//! `field_side_growth.py`: what the edge of a map cuts off comes to its own end beside it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::convert::field_side_noise::{dot_number, rough};
use crate::convert::field_sides::{Look, Side, DOTS};
use crate::convert::pymath::{clamp, pymod, pydiv, pyround_i32};

const GRASS: i32 = 2;
const LEAVES: i32 = 3;
const ROCK: i32 = 6;
const PAST: i32 = 3;
const CROWN: (i32, i32, i32, i32, i32) = (106, 176, 304, 64, 48);
const ALONE: [(u16, i32); 1] = [(0x093, 9)];
const RUBBLE: [u16; 1] = [0x0DF];
const STRAIGHT: [(u16, &[(i32, i32)]); 1] = [(0x0DF, &[(52, -1)])];
const RAGGED: [(u16, i32, bool); 3] = [
    (0x090, 0, false),
    (0x093, 0, false),
    (0x0DF, 3, true),
];
const BARE: i32 = 106;
const GRASSES: [i32; 10] = [103, 104, 103, 104, 103, 102, 103, 104, 103, 104];
const BANKS: [i32; 5] = [259, 275, 290, 291, 306];

fn rocks_set() -> HashSet<i32> {
    [1, 2, 3, 4, 5, 9, 10, 14, 15]
        .into_iter()
        .map(|n| ROCK * 16 + n)
        .collect()
}

fn dry(dot_palette: i32) -> bool {
    dot_palette == GRASS || dot_palette == LEAVES || dot_palette == ROCK
}

fn dot_at(side: &Side, layer: i32, x: i32, y: i32) -> i32 {
    side.look(layer, pydiv(x, DOTS), pydiv(y, DOTS)).dots[pymod(y, DOTS) as usize]
        [pymod(x, DOTS) as usize]
}

pub fn crowns(side: &Side) -> Vec<Vec<Vec<i32>>> {
    let (layout, left, top, wide, high) = CROWN;
    let mut whole = vec![vec![0i32; wide as usize]; high as usize];
    for y in 0..high {
        for x in 0..wide {
            for layer in [0, 1] {
                let look = side.look_of(
                    layer,
                    (layout, pydiv(left + x, DOTS), pydiv(top + y, DOTS)),
                );
                let dot = look.dots[pymod(top + y, DOTS) as usize]
                    [pymod(left + x, DOTS) as usize];
                if dot / DOTS == LEAVES {
                    whole[y as usize][x as usize] = dot;
                }
            }
        }
    }
    let mut end: Vec<Vec<i32>> = whole[..16]
        .iter()
        .map(|row| row[32..48].to_vec())
        .collect();
    for y in 16..high {
        let mut under = Vec::with_capacity(16);
        for x in 0..16usize {
            let dot = whole[y as usize][32 + x];
            under.push(if y < 24 && end[(y - 8) as usize][x] != 0 {
                dot
            } else {
                0
            });
        }
        let mut row = Vec::with_capacity(16);
        for x in 0..16usize {
            let dot = whole[y as usize][48 + x];
            row.push(if dot != 0 { dot } else { under[x] });
        }
        end.push(row);
    }
    let one: Vec<Vec<i32>> = (0..high as usize)
        .map(|y| {
            let mut row = whole[y][..16].to_vec();
            row.extend_from_slice(
                &end[y][..16.min(end[y].len())],
            );
            row
        })
        .collect();
    let two: Vec<Vec<i32>> = (0..high as usize)
        .map(|y| {
            let mut row = whole[y][..32].to_vec();
            row.extend_from_slice(&end[y]);
            row
        })
        .collect();
    vec![one, two, whole]
}

pub fn edges(side: &Side, most: i32) -> Vec<(bool, i32, i32)> {
    let mut out = Vec::new();
    for past in 0..=most {
        out.push((true, (side.first - past) * DOTS, -1));
        out.push((false, (side.last + past) * DOTS + DOTS - 1, 1));
    }
    out
}

pub fn runs(marks: &[bool], joined: i32) -> Vec<(i32, i32)> {
    let mut found: Vec<(i32, i32)> = Vec::new();
    for (at, mark) in marks.iter().enumerate() {
        let at = at as i32;
        if *mark {
            if let Some(last) = found.last_mut()
                && at - last.1 <= joined
            {
                last.1 = at + 1;
            } else {
                found.push((at, at + 1));
            }
        }
    }
    found
}

pub fn seen(side: &Side, layers: &[i32], x: i32, y: i32) -> (i32, i32) {
    let quarter = (pymod(y, DOTS) / 8 * 2 + pymod(x, DOTS) / 8) as usize;
    let looks: Vec<(i32, Rc<Look>)> = layers
        .iter()
        .map(|layer| (*layer, side.look(*layer, pydiv(x, DOTS), pydiv(y, DOTS))))
        .collect();
    let there: Vec<(i32, i32, i32)> = looks
        .iter()
        .map(|(layer, look)| {
            (
                look.cells.get(quarter).map_or(0, |cell| cell.2),
                *layer,
                look.dots[pymod(y, DOTS) as usize][pymod(x, DOTS) as usize],
            )
        })
        .collect();
    for high in [true, false] {
        for (front, layer, dot) in &there {
            if *dot != 0 && (*front != 0) == high {
                return (*dot, *layer);
            }
        }
    }
    (0, layers.first().copied().unwrap_or(0))
}

fn nearest(side: &Side, dot: i32, palette: i32) -> i32 {
    let apart = |n: i32| -> i64 {
        let one = side.colours.get(n as usize).copied().unwrap_or(0);
        let target = side.colours.get(dot as usize).copied().unwrap_or(0);
        let mut total = 0i64;
        for part in [0i32, 5, 10] {
            total += i64::from(((one >> part) & 31) - ((target >> part) & 31)).abs();
        }
        total
    };
    let mut best = palette * DOTS + 1;
    let mut best_value = apart(best);
    for n in palette * DOTS + 1..palette * DOTS + DOTS {
        let value = apart(n);
        if value < best_value {
            best_value = value;
            best = n;
        }
    }
    best
}

pub fn put(
    side: &mut Side,
    layer: i32,
    new: &HashMap<(i32, i32), i32>,
    front: Option<i32>,
    palette: Option<i32>,
) {
    let mut tiles: HashMap<(i32, i32), HashMap<(i32, i32), i32>> = HashMap::new();
    for ((x, y), dot) in new {
        let column = pydiv(*x, DOTS);
        let row = pydiv(*y, DOTS);
        if !(side.first <= column && column <= side.last)
            && side.top <= row
            && row < side.top + side.rows
        {
            tiles
                .entry((column, row))
                .or_default()
                .insert((pymod(*x, DOTS), pymod(*y, DOTS)), *dot);
        }
    }
    let other = 1 - layer;
    let stays = if RUBBLE.contains(&side.place) {
        None
    } else {
        Some(LEAVES)
    };
    for ((column, row), dots) in tiles {
        if !side.cells.contains_key(&(column, row)) {
            continue;
        }
        let looks = [
            side.look(0, column, row),
            side.look(1, column, row),
        ];
        let mut rows = [
            looks[0].dots.clone(),
            looks[1].dots.clone(),
        ];
        let mut cells = [
            looks[0].cells.clone(),
            looks[1].cells.clone(),
        ];
        for quarter in 0..4i32 {
            let top = quarter / 2 * 8;
            let left = quarter % 2 * 8;
            let places: Vec<(i32, i32)> = (top..top + 8)
                .flat_map(|y| (left..left + 8).map(move |x| (x, y)))
                .collect();
            if !places.iter().any(|place| dots.contains_key(place)) {
                continue;
            }
            if let Some(front_value) = front {
                let layer_index = layer as usize;
                let has_other = places.iter().any(|(x, y)| {
                    let value = rows[layer_index][*y as usize][*x as usize];
                    if value == 0 {
                        false
                    } else {
                        match stays {
                            Some(stay) => value / DOTS != stay,
                            None => true,
                        }
                    }
                });
                if has_other {
                    for (x, y) in &places {
                        rows[other as usize][*y as usize][*x as usize] = seen(
                            side,
                            &[0, 1],
                            column * DOTS + *x,
                            row * DOTS + *y,
                        )
                        .0;
                        rows[layer_index][*y as usize][*x as usize] = 0;
                    }
                    side.one_palette(&mut rows[other as usize], &places, 16);
                }
                cells[other as usize][quarter as usize] = (None, 0, 0, 0, 0);
                cells[layer_index][quarter as usize] = (None, 0, front_value, 0, 0);
            } else {
                for (x, y) in &places {
                    rows[layer as usize][*y as usize][*x as usize] = seen(
                        side,
                        &[0, 1],
                        column * DOTS + *x,
                        row * DOTS + *y,
                    )
                    .0;
                    rows[other as usize][*y as usize][*x as usize] = 0;
                }
                cells[layer as usize][quarter as usize] = (None, 0, 0, 0, 0);
                cells[other as usize][quarter as usize] = (None, 0, 0, 0, 0);
            }
            for (x, y) in &places {
                if let Some(dot) = dots.get(&(*x, *y)).copied().filter(|dot| *dot != 0) {
                    rows[layer as usize][*y as usize][*x as usize] = dot;
                }
            }
            if let Some(palette_value) = palette {
                for (x, y) in &places {
                    let dot = rows[layer as usize][*y as usize][*x as usize];
                    if dot != 0 && dot / DOTS != palette_value {
                        rows[layer as usize][*y as usize][*x as usize] =
                            nearest(side, dot, palette_value);
                    }
                }
            }
            side.one_palette(&mut rows[layer as usize], &places, 16);
        }
        for n in 0..2usize {
            side.mended.insert(
                (n as i32, column, row),
                Rc::new(Look {
                    dots: rows[n].clone(),
                    cells: cells[n].clone(),
                }),
            );
        }
    }
}

fn nothing_shines_through(side: &mut Side) {
    let keys: Vec<(i32, i32)> = side.cells.keys().copied().collect();
    for (column, row) in keys {
        let looks = [
            side.look(0, column, row),
            side.look(1, column, row),
        ];
        let mut rows = looks[1].dots.clone();
        for y in 0..DOTS as usize {
            for x in 0..DOTS as usize {
                let quarter = y / 8 * 2 + x / 8;
                if dry(looks[0].dots[y][x] / DOTS)
                    && looks[1].cells[quarter].2 == 0
                {
                    rows[y][x] = 0;
                }
            }
        }
        if rows != looks[1].dots {
            let cells = looks[1]
                .cells
                .iter()
                .map(|cell| (None, 0, cell.2, 0, 0))
                .collect();
            side.mended
                .insert((1, column, row), Rc::new(Look { dots: rows, cells }));
        }
    }
}

fn worn(side: &mut Side) {
    let top = side.top * DOTS;
    let foot = (side.top + side.rows) * DOTS;
    let columns: Vec<i32> = side
        .cells
        .keys()
        .map(|(column, _)| *column)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    let ground = |x: i32, y: i32| -> Option<bool> {
        let dot = seen(side, &[0, 1], x, y).0;
        if dot / DOTS != GRASS && dot / DOTS != ROCK {
            return None;
        }
        let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
        let green = (colour >> 5) & 31;
        let blue = (colour >> 10) & 31;
        Some(f64::from(blue) * 2.4 < f64::from(green))
    };
    for column in &columns {
        if !columns.contains(&(column - 1)) {
            continue;
        }
        let mut x = column * DOTS;
        while x < column * DOTS + DOTS {
            let mut grass: Vec<i32> = Vec::new();
            let pairs: Vec<[Option<bool>; 2]> = (top..foot)
                .map(|y| [ground(x - 1, y), ground(x, y)])
                .collect();
            for (out, rock) in [(-1i32, 1usize), (1, 0)] {
                let marks: Vec<bool> = pairs
                    .iter()
                    .map(|pair| {
                        pair[rock] == Some(false) && pair[1 - rock] == Some(true)
                    })
                    .collect();
                for (start, end) in runs(&marks, 2) {
                    if end - start < 14 {
                        continue;
                    }
                    let beside: Vec<i32> = (start..end)
                        .map(|y| seen(side, &[0, 1], x - rock as i32, top + y).0)
                        .collect();
                    let dark = beside
                        .iter()
                        .filter(|dot| {
                            let colour = side
                                .colours
                                .get(**dot as usize)
                                .copied()
                                .unwrap_or(0);
                            ((colour >> 10) & 31) == 0
                        })
                        .count() as i32;
                    if dark * 6 > end - start {
                        continue;
                    }
                    for y in start..end {
                        let along = (((f64::from(y - start) + 0.5)
                            / f64::from(end - start))
                            * 2.0
                            - 1.0)
                            .abs();
                        let deep = 1.0
                            + 9.0 * along.powi(3)
                            + 5.0
                                * (0.5
                                    + rough(
                                        91,
                                        f64::from(y) / 6.0,
                                        f64::from(x),
                                        2,
                                        0.55,
                                    ));
                        let near: Vec<i32> = (0..7)
                            .map(|far| {
                                if out > 0 {
                                    x + far
                                } else {
                                    x - 1 - far
                                }
                            })
                            .collect();
                        let fresh: Vec<i32> = near
                            .iter()
                            .filter(|of| ground(**of, top + y) == Some(true))
                            .map(|of| seen(side, &[0, 1], *of, top + y).0)
                            .collect();
                        if !fresh.is_empty() {
                            grass = fresh;
                        }
                        let count = if grass.is_empty() {
                            0
                        } else {
                            pyround_i32(deep)
                        };
                        for far in 0..count {
                            let to = if out > 0 { x - 1 - far } else { x + far };
                            if columns.contains(&pydiv(to, DOTS))
                                && !grass.is_empty()
                            {
                                new.insert(
                                    (to, top + y),
                                    grass[(far as usize) % grass.len()],
                                );
                            }
                        }
                    }
                }
            }
            x += 8;
        }
    }
    put(side, 1, &new, Some(1), None);
}

fn bare(side: &mut Side) {
    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    let keys: Vec<(i32, i32)> = side.cells.keys().copied().collect();
    for (column, row) in keys {
        let has_bare = [0, 1].iter().any(|layer| {
            side.look(*layer, column, row)
                .dots
                .iter()
                .any(|line| line.contains(&BARE))
        });
        if !has_bare {
            continue;
        }
        for y in row * DOTS..row * DOTS + DOTS {
            for x in column * DOTS..column * DOTS + DOTS {
                if seen(side, &[0, 1], x, y).0 == BARE {
                    let value = (dot_number(113, i64::from(x), i64::from(y)) + 1.0) * 4.99;
                    let index = clamp(value.trunc() as i32, 0, 9) as usize;
                    new.insert((x, y), GRASSES[index]);
                }
            }
        }
    }
    put(side, 1, &new, Some(1), None);
}

fn trees(side: &mut Side) {
    let stamps = crowns(side);
    let layout = &side.maps.layouts[usize::from(side.layout)];
    let adds = layout[20] & 1;
    let shaded = layout[20] & 2;
    if adds != 0 {
        nothing_shines_through(side);
    }
    worn(side);
    let top = side.top * DOTS;
    let foot = (side.top + side.rows) * DOTS;
    for (on_left, edge, out) in edges(side, PAST) {
        let flag = i64::from(on_left);
        let dots: Vec<(i32, i32)> = (top..foot)
            .map(|y| seen(side, &[0, 1], edge, y))
            .collect();
        let leaves: Vec<bool> = dots
            .iter()
            .map(|(dot, _)| dot / DOTS == LEAVES)
            .collect();
        let beyond: Vec<bool> = (top..foot)
            .map(|y| seen(side, &[0, 1], edge + out, y).0 / DOTS == LEAVES)
            .collect();
        for (start, end) in runs(&leaves, 7) {
            let start_usize = start as usize;
            let end_usize = end as usize;
            if end - start < 7
                || beyond[start_usize..end_usize]
                    .iter()
                    .filter(|value| **value)
                    .count() as f64
                    > 0.8 * f64::from(end - start)
            {
                continue;
            }
            let of: Vec<i32> = dots[start_usize..end_usize]
                .iter()
                .zip(leaves[start_usize..end_usize].iter())
                .filter(|(_, leaf)| **leaf)
                .map(|((_, layer), _)| *layer)
                .collect();
            let layer = if adds != 0 {
                1
            } else if shaded != 0 {
                0
            } else {
                let count0 = of.iter().filter(|value| **value == 0).count();
                let count1 = of.iter().filter(|value| **value == 1).count();
                if count0 >= count1 { 0 } else { 1 }
            };
            let marks: Vec<i32> = (top + start..top + end)
                .map(|y| {
                    let look = side.look(layer, pydiv(edge, DOTS), pydiv(y, DOTS));
                    look.cells[(pymod(y, DOTS) / 8 * 2 + pymod(edge, DOTS) / 8) as usize].2
                })
                .collect();
            let mut new: HashMap<(i32, i32), i32> = HashMap::new();
            for y in start..end {
                let deep = 3 + pyround_i32(
                    3.0 * rough(
                        31 + flag,
                        f64::from(y) / 5.0,
                        0.0,
                        2,
                        0.55,
                    ),
                );
                for far in 1..=deep.max(2) {
                    if leaves[y as usize] {
                        let dot = seen(
                            side,
                            &[0, 1],
                            edge - out * (far + 7),
                            top + y,
                        )
                        .0;
                        new.insert(
                            (edge + out * far, top + y),
                            if dot / DOTS == LEAVES { dot } else { dots[y as usize].0 },
                        );
                    }
                }
            }
            let span = end - start;
            let mut at = start - 4;
            let mut number = 0i32;
            while at < end - 8 {
                let kind = if span > 40 {
                    pymod(number * 2 + start, 3)
                } else {
                    pymod(number + start, 2)
                } as usize;
                let stamp = &stamps[kind];
                let high = stamp.len() as i32;
                let wide = stamp.first().map_or(0, Vec::len) as i32;
                let y = if span > high - 10 {
                    at.min(end + 7 - high)
                } else {
                    (start + end - high).div_euclid(2)
                };
                let over = pyround_i32(
                    f64::from(wide) * 0.5
                        + (4.0 + f64::from(wide) * 0.2)
                            * rough(
                                47 + flag,
                                f64::from(top + at) / 23.0,
                                f64::from(number),
                                2,
                                0.55,
                            ),
                );
                for down in 0..high {
                    for across in 0..wide {
                        let dot = stamp[down as usize][across as usize];
                        if dot != 0 {
                            let x = if out > 0 {
                                edge - over + across
                            } else {
                                edge + over - wide + 1 + across
                            };
                            new.insert((x, top + y + down), dot);
                        }
                    }
                }
                at += 11 + pyround_i32(4.0 * dot_number(53 + flag, i64::from(number), i64::from(start)));
                number += 1;
            }
            let front = if layer != 0 {
                1
            } else {
                let unique: BTreeSet<i32> = marks.iter().copied().collect();
                let mut best = 0;
                let mut best_count = 0usize;
                for key in unique {
                    let count = marks.iter().filter(|value| **value == key).count();
                    if count > best_count {
                        best_count = count;
                        best = key;
                    }
                }
                best
            };
            put(side, layer, &new, Some(front), None);
        }
    }
}

fn cliffs(side: &mut Side) {
    let top = side.top * DOTS;
    let foot = (side.top + side.rows) * DOTS;
    let rock_set = rocks_set();
    for (_, edge, out) in edges(side, 0) {
        let rocks = |x: i32| -> Vec<bool> {
            (top..foot)
                .map(|y| rock_set.contains(&seen(side, &[0, 1], x, y).0))
                .collect()
        };
        let here = rocks(edge);
        let before = runs(&rocks(edge - out * 9), 3);
        let beyond = rocks(edge + out);
        for (start, end) in runs(&here, 3) {
            let high = end - start;
            if high < 12
                || beyond[start as usize..end as usize]
                    .iter()
                    .filter(|value| **value)
                    .count() as f64
                    > 0.75 * f64::from(high)
            {
                continue;
            }
            let near: Vec<(i32, i32)> = before
                .iter()
                .copied()
                .filter(|run| run.0 < end + 5 && run.1 > start - 5)
                .collect();
            let mut was = (start, end);
            if let Some(first) = near.first() {
                let mut best = *first;
                let mut best_distance = (first.0 + first.1 - start - end).abs();
                for run in &near[1..] {
                    let distance = (run.0 + run.1 - start - end).abs();
                    if distance < best_distance {
                        best_distance = distance;
                        best = *run;
                    }
                }
                was = best;
            }
            let lean = (f64::from(start - was.0) / 9.0).clamp(0.35, 1.4);
            let far_most = pyround_i32(
                9.0f64.max(30.0f64.min(f64::from(high) * 0.5)),
            );
            let mut new: HashMap<(i32, i32), i32> = HashMap::new();
            for far in 1..=far_most {
                let up = f64::from(start)
                    + lean * f64::from(far)
                    + (3.0
                        * rough(
                            73,
                            f64::from(far) / 2.3,
                            f64::from(start),
                            2,
                            0.55,
                        )
                        .abs()
                        + f64::from((far * 5 + start).rem_euclid(4)));
                let down = f64::from(end)
                    - 0.012 * f64::from(far * far) * f64::from(high) / 16.0
                    - 2.0
                        * rough(
                            79,
                            f64::from(far) / 5.0,
                            f64::from(start),
                            2,
                            0.55,
                        );
                let y_start = pyround_i32(up).max(0);
                let y_end = pyround_i32(down).min(foot - top);
                for y in y_start..y_end {
                    let back = far - 1 - (far - 1) % DOTS + DOTS;
                    let mut dot =
                        seen(side, &[0, 1], edge + out * (far - back), top + y).0;
                    let mut row = y;
                    let inward = if f64::from(y) < f64::from(start + end) / 2.0 {
                        1
                    } else {
                        -1
                    };
                    while !rock_set.contains(&dot) && start - 40 < row && row < end + 40 {
                        row += inward;
                        let shift = (far * 3 % 5) * inward;
                        dot = seen(
                            side,
                            &[0, 1],
                            edge + out * (far - back),
                            top + row + shift,
                        )
                        .0;
                    }
                    let dot = if rock_set.contains(&dot) {
                        dot
                    } else {
                        ROCK * DOTS + 5
                    };
                    new.insert((edge + out * far, top + y), dot);
                }
            }
            put(side, 0, &new, None, Some(ROCK));
        }
    }
}

fn banks(side: &mut Side) {
    let bright = |dot: i32| -> [i32; 3] {
        let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
        [
            colour & 31,
            (colour >> 5) & 31,
            (colour >> 10) & 31,
        ]
    };
    let grass = |dot: i32| -> bool {
        let [red, green, blue] = bright(dot);
        f64::from(green) >= f64::from(red) * 0.9
            && f64::from(blue) * 2.4 < f64::from(green)
            && red + green > 14
    };
    let quarter = |side: &Side, column: i32, row: i32| -> Vec<i32> {
        let look = side.look(1, pydiv(column, 2), pydiv(row, 2));
        let mut out = Vec::with_capacity(64);
        for y in 0..8i32 {
            for x in 0..8i32 {
                let qy = pymod(row, 2) * 8 + y;
                let qx = pymod(column, 2) * 8 + x;
                out.push(look.dots[qy as usize][qx as usize]);
            }
        }
        out
    };
    let mut found: Vec<((i32, i32), Vec<i32>)> = Vec::new();
    let mut beds: Vec<(i32, i32)> = Vec::new();
    let keys: Vec<(i32, i32)> = side
        .cells
        .keys()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    for (column, row) in keys {
        let corners = side.source(column, row).is_some_and(|source| {
            BANKS.contains(&side.number(1, source))
        });
        for n in 0..4 {
            let place = (column * 2 + n % 2, row * 2 + n / 2);
            let dots = quarter(side, place.0, place.1);
            let black = dots
                .iter()
                .filter(|dot| bright(**dot).iter().sum::<i32>() < 8)
                .count();
            let has_grass = dots.iter().any(|dot| grass(*dot));
            let has_zero = dots.contains(&0);
            let palettes: BTreeSet<i32> = dots.iter().map(|dot| dot / DOTS).collect();
            let max_bright = dots
                .iter()
                .map(|dot| bright(*dot).iter().sum::<i32>())
                .max()
                .unwrap_or(0);
            if corners && black > 0 && has_grass {
                found.push((place, dots));
            } else if !has_zero
                && black < 20
                && palettes.len() == 1
                && max_bright < 50
                && !has_grass
            {
                beds.push(place);
            }
        }
    }
    let mut new: HashMap<(i32, i32, i32), Vec<Vec<i32>>> = HashMap::new();
    for ((column, row), dots) in found {
        let mut near: Vec<(i32, i32)> = beds.clone();
        near.sort_by_key(|bed| {
            (bed.0 - column).pow(2) + 2 * (bed.1 - row).pow(2)
        });
        near.truncate(4);
        if near.is_empty()
            || (near[0].0 - column).abs() + (near[0].1 - row).abs() > 6
        {
            continue;
        }
        let pick = pymod(column * 7 + row * 5, near.len() as i32) as usize;
        let bed = quarter(side, near[pick].0, near[pick].1);
        let at = (pydiv(column, 2), pydiv(row, 2));
        for n in 0..2i32 {
            let key = (n, at.0, at.1);
            new.entry(key).or_insert_with(|| side.look(n, at.0, at.1).dots.clone());
        }
        for y in 0..8usize {
            for x in 0..8usize {
                let to_x = (pymod(column, 2) * 8 + x as i32) as usize;
                let to_y = (pymod(row, 2) * 8 + y as i32) as usize;
                let dot = dots[y * 8 + x];
                if grass(dot) {
                    let rows = new.get_mut(&(0, at.0, at.1));
                    if let Some(rows) = rows
                        && rows[to_y][to_x] == 0 {
                            rows[to_y][to_x] = dot;
                        }
                }
                if let Some(rows) = new.get_mut(&(1, at.0, at.1)) {
                    rows[to_y][to_x] = bed[y * 8 + x];
                }
            }
        }
        let places: Vec<(i32, i32)> = (0..8i32)
            .flat_map(|y| {
                (0..8i32).map(move |x| {
                    (
                        pymod(column, 2) * 8 + x,
                        pymod(row, 2) * 8 + y,
                    )
                })
            })
            .collect();
        for n in 0..2i32 {
            if let Some(rows) = new.get_mut(&(n, at.0, at.1)) {
                side.one_palette(rows, &places, 16);
            }
        }
    }
    for ((layer, column, row), rows) in new {
        let cells = side.look(layer, column, row).cells.clone();
        let cells = cells
            .into_iter()
            .map(|cell| (None, 0, cell.2, 0, 0))
            .collect();
        side.mended
            .insert((layer, column, row), Rc::new(Look { dots: rows, cells }));
    }
}

fn ragged(side: &mut Side) {
    let top = side.top * DOTS;
    let foot = (side.top + side.rows) * DOTS;
    let Some(&(_, past, by_hue)) = RAGGED.iter().find(|entry| entry.0 == side.place) else {
        return;
    };
    let mut list = edges(side, past);
    for &(place, columns) in &STRAIGHT {
        if place == side.place {
            for (column, out) in columns {
                list.push((*out < 0, *column * DOTS, *out));
            }
        }
    }
    for (on_left, edge, out) in list {
        let flag = i64::from(on_left);
        let mut jump = Vec::new();
        let mut near = Vec::new();
        let mut means: Vec<[[i32; 3]; 2]> = Vec::new();
        for y in top..foot {
            let row: Vec<[i32; 3]> = (-5..7)
                .map(|far| {
                    let dot = seen(side, &[0, 1], edge + out * far, y).0;
                    if dot != 0 {
                        let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
                        [
                            colour & 31,
                            (colour >> 5) & 31,
                            (colour >> 10) & 31,
                        ]
                    } else {
                        [0, 0, 0]
                    }
                })
                .collect();
            let sum_half = |slice: &[[i32; 3]]| -> [i32; 3] {
                let mut out = [0i32; 3];
                for one in slice {
                    for c in 0..3 {
                        out[c] += one[c];
                    }
                }
                out
            };
            means.push([sum_half(&row[..6]), sum_half(&row[6..])]);
            let apart: Vec<i32> = row
                .windows(3)
                .map(|pair| {
                    let mut total = 0i32;
                    for c in 0..3 {
                        total += (pair[0][c] - pair[2][c]).abs();
                    }
                    total
                })
                .collect();
            jump.push(f64::from(apart[4] + apart[5]) / 2.0);
            let left_sum: i32 = apart[..3].iter().sum();
            let right_sum: i32 = apart[7..].iter().sum();
            near.push(f64::from(left_sum + right_sum) / 6.0);
        }
        let count = (foot - top) as usize;
        let mut marks = vec![false; count];
        for y in 0..count {
            if ALONE
                .iter()
                .any(|(place, row)| *place == side.place && *row == pydiv(top + y as i32, DOTS))
            {
                marks[y] = false;
                continue;
            }
            let start = y.saturating_sub(3);
            let end = (y + 4).min(count);
            let mut sums = [[0i32; 3]; 2];
            for half in 0..2 {
                for n in start..end {
                    for c in 0..3 {
                        sums[half][c] += means[n][half][c];
                    }
                }
            }
            let rows = (end - start) as f64;
            let other = f64::from(
                (0..3)
                    .map(|c| (sums[0][c] - sums[1][c]).abs())
                    .sum::<i32>(),
            ) / rows
                / 6.0;
            let jumps: f64 = jump[start..end].iter().sum();
            let usual: f64 = near[start..end].iter().sum();
            if by_hue {
                let inner = f64::from(sums[0][0] - sums[0][2])
                    / f64::from(sums[0][0] + sums[0][1] + sums[0][2] + 1);
                let outer = f64::from(sums[1][0] - sums[1][2])
                    / f64::from(sums[1][0] + sums[1][1] + sums[1][2] + 1);
                marks[y] = (inner - outer).abs() > 0.15;
            } else {
                marks[y] = jumps > 1.5 * usual + 4.0 * rows
                    || (other > 11.0 && jumps > 0.9 * usual);
            }
        }
        let mut new: HashMap<(i32, i32), i32> = HashMap::new();
        for (start, end) in runs(&marks, 5) {
            let high = end - start;
            if high < 9 {
                continue;
            }
            let most = 13.0f64.min(4.0 + f64::from(high) * 0.3);
            for y in start..end {
                let along = (f64::from(y - start) + 0.5) / f64::from(high) * 2.0 - 1.0;
                let deep = most * (1.0 - along * along).sqrt()
                    + 5.0
                        * rough(
                            97 + flag,
                            f64::from(y) / 5.0,
                            f64::from(start),
                            3,
                            0.55,
                        );
                let limit = pyround_i32(deep);
                for far in 1..=limit {
                    let inner = pymod(-far, 14);
                    let dot = seen(side, &[0, 1], edge - out * inner, top + y).0;
                    if dot != 0 {
                        new.insert((edge + out * far, top + y), dot);
                    }
                }
            }
        }
        put(side, 1, &new, Some(1), None);
    }
}

fn shade(side: &mut Side) {
    let top = side.top * DOTS;
    let foot = (side.top + side.rows) * DOTS;
    let mut rows: HashMap<(i32, i32), Vec<Vec<i32>>> = HashMap::new();
    for (on_left, edge, out) in edges(side, 0) {
        let flag = i64::from(on_left);
        let inner: Vec<i32> = (top..foot)
            .map(|y| dot_at(side, 2, edge, y))
            .collect();
        let outer: Vec<i32> = (top..foot)
            .map(|y| dot_at(side, 2, edge + out, y))
            .collect();
        let marks: Vec<bool> = inner
            .iter()
            .zip(outer.iter())
            .map(|(one, other)| pymod(*one, 4) != pymod(*other, 4))
            .collect();
        for (start, end) in runs(&marks, 2) {
            let high = end - start;
            if high < 4 {
                continue;
            }
            let most = 44.0f64.min(5.0 + f64::from(high) * 0.45);
            for y in start..end {
                let along = (f64::from(y - start) + 0.5) / f64::from(high) * 2.0 - 1.0;
                let deep = most
                    * (1.0 - along * along).sqrt()
                    * (0.8
                        + 0.5
                            * rough(
                                103 + flag,
                                f64::from(y) / 13.0,
                                f64::from(start),
                                2,
                                0.55,
                            ));
                let count = pyround_i32(
                    deep + 2.0
                        * rough(
                            107,
                            f64::from(y) / 2.0,
                            f64::from(start),
                            1,
                            0.55,
                        ),
                );
                for far in 1..=count {
                    let x = edge + out * far;
                    let at = (pydiv(x, DOTS), pydiv(top + y, DOTS));
                    rows.entry(at)
                        .or_insert_with(|| side.look(2, at.0, at.1).dots.clone());
                    if let Some(tile) = rows.get_mut(&at) {
                        tile[pymod(top + y, DOTS) as usize][pymod(x, DOTS) as usize] =
                            inner[y as usize];
                    }
                }
            }
        }
    }
    for ((column, row), dots) in rows {
        let cells = side.look(2, column, row).cells.clone();
        let cells = cells
            .into_iter()
            .map(|cell| (None, 0, cell.2, 0, 0))
            .collect();
        side.mended
            .insert((2, column, row), Rc::new(Look { dots, cells }));
    }
}

pub const GROWN: &[(&[u16], i32, fn(&mut Side))] = &[
    (
        &[
            0x070, 0x092, 0x0A3, 0x150, 0x160, 0x161, 0x1B3,
        ],
        0,
        banks,
    ),
    (&[0x125, 0x126], 0, bare),
    (
        &[
            0x070, 0x08E, 0x08F, 0x090, 0x092, 0x093, 0x125, 0x126,
        ],
        0,
        trees,
    ),
    (&[0x0F4, 0x104], 0, cliffs),
    (
        &[0x090, 0x093, 0x0DF],
        0,
        ragged,
    ),
    (&[0x093, 0x125, 0x126], 2, shade),
];

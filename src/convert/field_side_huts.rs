//! `field_side_huts.py`: the rims of the huts under the thatch.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::convert::field_side_huts_data::RIMS;
use crate::convert::field_sides::{Look, Side, DOTS};
use crate::convert::pymath::{pymod, pydiv};

const WINDOW: i32 = 32;
const OVER: i32 = 16;
const EARTH: i32 = 2;
const DARK: i32 = EARTH * 16 + 5;
const FURTHEST: i64 = 1 << 30;

fn front_dot(looks: &[Rc<Look>], x: i32, y: i32) -> i32 {
    let quarter = (y / 8 * 2 + x / 8) as usize;
    let mut best: Option<(bool, usize, i32)> = None;
    for (n, look) in looks.iter().enumerate() {
        let dot = look.dots[y as usize][x as usize];
        if dot != 0 {
            let high = look.cells.get(quarter).map_or(0, |cell| cell.2);
            let key = (high == 0, n, dot);
            if best.is_none_or(|current| key < current) {
                best = Some(key);
            }
        }
    }
    best.map_or(0, |(_, _, dot)| dot)
}

struct Dots<'a> {
    side: &'a Side,
    tiles: HashMap<(i32, i32, i32), Vec<Vec<i32>>>,
    laid: HashMap<(i32, i32), i32>,
    colours: Vec<[i32; 3]>,
}

impl<'a> Dots<'a> {
    fn new(side: &'a Side) -> Self {
        let colours = side
            .colours
            .iter()
            .map(|colour| [colour & 31, (colour >> 5) & 31, (colour >> 10) & 31])
            .collect();
        Self {
            side,
            tiles: HashMap::new(),
            laid: HashMap::new(),
            colours,
        }
    }

    fn of_map(&mut self, layout: i32, x: i32, y: i32) -> i32 {
        let source = (layout, pydiv(x, DOTS), pydiv(y, DOTS));
        if !self.tiles.contains_key(&source) {
            let looks = [
                self.side.look_of(0, source),
                self.side.look_of(1, source),
            ];
            let tile: Vec<Vec<i32>> = (0..DOTS as usize)
                .map(|down| {
                    (0..DOTS as usize)
                        .map(|across| front_dot(&looks, across as i32, down as i32))
                        .collect()
                })
                .collect();
            self.tiles.insert(source, tile);
        }
        self.tiles
            .get(&source)
            .and_then(|tile| {
                tile.get(pymod(y, DOTS) as usize)
                    .and_then(|line| line.get(pymod(x, DOTS) as usize))
                    .copied()
            })
            .unwrap_or(0)
    }

    fn is_hut(&self, x: i32) -> bool {
        let column = pydiv(x, DOTS);
        self.side.first <= column && column <= self.side.last
    }

    fn there(&mut self, x: i32, y: i32) -> Option<i32> {
        let row = pydiv(y, DOTS);
        if !(self.side.top <= row && row < self.side.top + self.side.rows) {
            return None;
        }
        if self.is_hut(x) {
            Some(self.of_map(i32::from(self.side.layout), x, y))
        } else {
            self.laid.get(&(x, y)).copied()
        }
    }

    fn apart(&self, one: i32, other: i32) -> i64 {
        let a = self.colours.get(one as usize).copied().unwrap_or([0; 3]);
        let b = self.colours.get(other as usize).copied().unwrap_or([0; 3]);
        (0..3).map(|c| i64::from((a[c] - b[c]).abs())).sum()
    }
}

fn least_cuts(costs: &[Vec<i64>]) -> Vec<i32> {
    if costs.is_empty() {
        return Vec::new();
    }
    let mut sums: Vec<Vec<i64>> = vec![costs[0].clone()];
    for line in &costs[1..] {
        let last = sums.last().cloned().unwrap_or_default();
        let mut before = Vec::with_capacity(last.len() + 2);
        before.push(FURTHEST);
        before.extend_from_slice(&last);
        before.push(FURTHEST);
        let row: Vec<i64> = line
            .iter()
            .enumerate()
            .map(|(n, cost)| {
                let best = before[n..n + 3]
                    .iter()
                    .copied()
                    .min()
                    .unwrap_or(FURTHEST);
                cost + best
            })
            .collect();
        sums.push(row);
    }
    let last = sums.last().cloned().unwrap_or_default();
    let mut at = 0usize;
    let mut best = i64::MAX;
    for (index, value) in last.iter().enumerate() {
        if *value < best {
            best = *value;
            at = index;
        }
    }
    let mut cuts = vec![at as i32];
    for line in sums[..sums.len() - 1].iter().rev() {
        let current = *cuts.last().unwrap_or(&0);
        let start = (current - 1).max(0) as usize;
        let end = ((current + 2) as usize).min(line.len());
        let mut choice = start;
        let mut value = line.get(start).copied().unwrap_or(i64::MAX);
        for n in start..end {
            if line[n] < value {
                value = line[n];
                choice = n;
            }
        }
        cuts.push(choice as i32);
    }
    cuts.reverse();
    cuts
}

fn lay_window(dots: &mut Dots, window: [i32; 5], on_left: bool) {
    let [layout, from_x, from_y, to_x, to_y] = window;
    let mut new = vec![vec![0i32; WINDOW as usize]; WINDOW as usize];
    for y in 0..WINDOW {
        for x in 0..WINDOW {
            new[y as usize][x as usize] = dots.of_map(layout, from_x + x, from_y + y);
        }
    }
    let mut old = vec![vec![None::<i32>; WINDOW as usize]; WINDOW as usize];
    for y in 0..WINDOW {
        for x in 0..WINDOW {
            old[y as usize][x as usize] = dots.there(to_x + x, to_y + y);
        }
    }
    let mut costs = vec![vec![0i64; WINDOW as usize]; WINDOW as usize];
    for y in 0..WINDOW as usize {
        for x in 0..WINDOW as usize {
            costs[y][x] = old[y][x].map_or(0, |there| {
                dots.apart(there, new[y][x]) + 1
            });
        }
    }
    let mut kept: HashSet<(i32, i32)> = HashSet::new();
    let inwards: Vec<i32> = (0..OVER)
        .map(|n| if on_left { WINDOW - 1 - n } else { n })
        .collect();
    if (0..WINDOW as usize)
        .any(|y| old[y][inwards[0] as usize].is_some())
    {
        let matrix: Vec<Vec<i64>> = costs
            .iter()
            .map(|line| {
                inwards
                    .iter()
                    .map(|x| line[*x as usize])
                    .collect()
            })
            .collect();
        let cuts = least_cuts(&matrix);
        for y in 0..WINDOW {
            let limit = cuts[y as usize].clamp(0, OVER);
            for x in inwards.iter().take(limit as usize) {
                kept.insert((*x, y));
            }
        }
    }
    if (0..WINDOW as usize).any(|x| old[0][x].is_some()) {
        let matrix: Vec<Vec<i64>> = (0..WINDOW as usize)
            .map(|x| (0..OVER as usize).map(|y| costs[y][x]).collect())
            .collect();
        let cuts = least_cuts(&matrix);
        for x in 0..WINDOW {
            let limit = cuts[x as usize].clamp(0, OVER);
            for y in 0..limit {
                kept.insert((x, y));
            }
        }
    }
    for y in 0..WINDOW {
        for x in 0..WINDOW {
            if !dots.is_hut(to_x + x)
                && (old[y as usize][x as usize].is_none()
                    || !kept.contains(&(x, y)))
            {
                dots.laid
                    .insert((to_x + x, to_y + y), new[y as usize][x as usize]);
            }
        }
    }
}

fn numbers(text: &str) -> Vec<i32> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] != '-' && !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = start;
        if chars.get(j) == Some(&'-') {
            j += 1;
        }
        let digits = j;
        while chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
            j += 1;
        }
        if j > digits {
            let value: String = chars[start..j].iter().collect();
            if let Ok(number) = value.parse::<i32>() {
                out.push(number);
            }
            i = j;
        } else {
            i = j.max(i + 1);
        }
    }
    out
}

pub struct HutSide {
    pub places: &'static [u16],
    pub layers: &'static str,
    pub first: i32,
    pub last: i32,
    pub top: i32,
    pub rows: i32,
    pub columns: i32,
    pub fill: Option<(i32, i32, i32)>,
    pub patches: &'static str,
}

pub static SIDES: [HutSide; 7] = [
    HutSide { places: &[0x156], layers: "12", first: 0, last: 15, top: 0, rows: 14, columns: 18, fill: Some((27, 15, 8)), patches: "" },
    HutSide { places: &[0x17D], layers: "12", first: 16, last: 31, top: 0, rows: 14, columns: 18, fill: Some((189, 0, 7)), patches: "" },
    HutSide { places: &[0x17E], layers: "12", first: 0, last: 15, top: 0, rows: 14, columns: 18, fill: Some((189, 0, 7)), patches: "" },
    HutSide { places: &[0x17F], layers: "12", first: 0, last: 16, top: 16, rows: 14, columns: 18, fill: Some((189, 0, 7)), patches: "" },
    HutSide { places: &[0x180], layers: "12", first: 16, last: 31, top: 16, rows: 14, columns: 18, fill: Some((189, 0, 7)), patches: "" },
    HutSide { places: &[0x17C], layers: "12", first: 32, last: 47, top: 0, rows: 45, columns: 18, fill: Some((189, 0, 7)), patches: "" },
    HutSide { places: &[0x184], layers: "12", first: 0, last: 15, top: 0, rows: 64, columns: 18, fill: Some((190, 0, 14)), patches: "" },
];

pub static RIMS_PLACES: [u16; 7] = [0x156, 0x17D, 0x17E, 0x17F, 0x180, 0x17C, 0x184];

pub fn lay(side: &mut Side) {
    let windows = RIMS
        .iter()
        .find(|(place, _)| *place == side.place)
        .map(|(_, strings)| strings);
    let Some(windows) = windows else {
        return;
    };
    let laid = {
        let mut dots = Dots::new(side);
        for (index, on_left) in [true, false].into_iter().enumerate() {
            let all = numbers(windows[index]);
            for chunk in all.as_chunks::<5>().0 {
                lay_window(
                    &mut dots,
                    [chunk[0], chunk[1], chunk[2], chunk[3], chunk[4]],
                    on_left,
                );
            }
        }
        dots.laid
    };
    side.mended.clear();
    for row in side.top..side.top + side.rows {
        for column in side.beside() {
            let tile: Vec<Vec<i32>> = (0..DOTS as usize)
                .map(|y| {
                    (0..DOTS as usize)
                        .map(|x| {
                            laid.get(&(column * DOTS + x as i32, row * DOTS + y as i32))
                                .copied()
                                .unwrap_or(DARK)
                        })
                        .collect()
                })
                .collect();
            if tile.iter().all(|line| line.iter().all(|dot| *dot == DARK)) {
                continue;
            }
            let thatch: Vec<Vec<i32>> = tile
                .iter()
                .map(|line| {
                    line.iter()
                        .map(|dot| if dot / 16 == EARTH { 0 } else { *dot })
                        .collect()
                })
                .collect();
            let earth: Vec<Vec<i32>> = tile
                .iter()
                .map(|line| {
                    line.iter()
                        .map(|dot| if dot / 16 == EARTH { *dot } else { DARK })
                        .collect()
                })
                .collect();
            for (layer, rows) in [thatch, earth].into_iter().enumerate() {
                side.mended.insert(
                    (layer as i32, column, row),
                    Rc::new(Look {
                        dots: rows,
                        cells: vec![(None, 0, 0, 0, 0); 4],
                    }),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracted_window_tables_have_whole_five_number_windows() {
        assert_eq!(RIMS.len(), 7);
        for &(place, [left, right]) in RIMS {
            for text in [left, right] {
                let values = numbers(text);
                assert!(!values.is_empty(), "place {place:03X} has no windows");
                assert_eq!(values.len() % 5, 0, "place {place:03X} is not whole windows");
            }
        }
    }
}

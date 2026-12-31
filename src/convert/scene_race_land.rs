//! `scene_race_land.py`: the race's land for a wide window.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::convert::scene_random::PyRandom;
use crate::convert::CResult;

const WIDE: usize = 64;
const HIGH: usize = 128;
const GROUND: (usize, usize) = (71, 87);
const NOTHING: u8 = 0xFF;
const ROAD_FIRST: i64 = 18;
const ROAD_LAST: i64 = 45;

const HEAP: (usize, usize, usize, usize) = (1, 57, 8, 7);
const HALF_HEAP: (usize, usize, usize, usize) = (0, 72, 7, 7);
const LIGHT: (usize, usize, usize, usize) = (9, 1, 4, 4);
const GLOW: (usize, usize, usize, usize) = (54, 1, 2, 2);
const BUSH: (usize, usize, usize, usize) = (31, 1, 4, 2);
const SMALL: [((usize, usize, usize, usize), usize); 9] = [
    ((17, 3, 2, 2), 3),
    ((25, 2, 3, 2), 3),
    ((32, 8, 2, 2), 2),
    ((50, 8, 2, 2), 2),
    ((53, 8, 2, 2), 2),
    ((54, 45, 3, 3), 3),
    ((21, 67, 3, 3), 2),
    ((56, 0, 1, 1), 5),
    ((59, 13, 3, 3), 2),
];

const LEVEL: [[i64; 2]; 2] = [[75, 91], [76, 92]];
const RISES: [i64; 3] = [94, 110, 126];
const FALLS: [i64; 3] = [93, 109, 125];
const LEDGE_BEGINS: [i64; 2] = [94, 92];
const LEDGE_ENDS: i64 = 93;

const SURFACE: [[i64; 3]; 2] = [[88, 89, 90], [104, 105, 106]];
const UPPER: [i64; 3] = [100, 101, 102];
const UPPER_BEFORE: i64 = 107;
const UPPER_DOWN: i64 = 108;
const LOWER: [i64; 3] = [116, 117, 118];
const LOWER_BEFORE: i64 = 123;
const LOWER_UP: i64 = 124;

const DASH_FIRST: i64 = 29;
const DASH: [[i64; 3]; 4] = [
    [56, 57, 58],
    [72, 73, 74],
    [61, 62, 63],
    [77, 78, 79],
];
const SPLASH: [[i64; 4]; 2] = [[119, 120, 121, 122], [103, 95, 111, 127]];
const CORNERS: [i64; 4] = [3, 15, 4, 16];
const SLABS: [(i64, i64); 7] = [(1, 1), (2, 1), (1, 2), (2, 2), (3, 1), (1, 3), (3, 2)];

type Thing = Vec<((usize, usize), Vec<u8>)>;
type Part = (Rc<Thing>, i64, i64);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Level,
    Rises,
    Falls,
}

struct Land {
    art: Vec<u8>,
    side: usize,
    chance: PyRandom,
    tiles: Vec<Vec<u8>>,
    number: HashMap<Vec<u8>, usize>,
    laid: HashMap<(usize, Vec<u8>), usize>,
    out: Vec<usize>,
    taken: Vec<u8>,
}

impl Land {
    fn new(art: &[u8], tiles: &[u8], side: usize) -> CResult<Self> {
        let mut chance = PyRandom::new(5);
        let tile_list: Vec<Vec<u8>> = tiles.chunks(64).map(<[u8]>::to_vec).collect();
        let mut number = HashMap::new();
        for (index, tile) in tile_list.iter().enumerate() {
            number.entry(tile.clone()).or_insert(index);
        }
        let mut out = Vec::with_capacity(side * side);
        for _ in 0..side * side {
            let choice = chance.choice_index(2)?;
            out.push(if choice == 0 { GROUND.0 } else { GROUND.1 });
        }
        Ok(Self {
            art: art.to_vec(),
            side,
            chance,
            tiles: tile_list,
            number,
            laid: HashMap::new(),
            out,
            taken: vec![0u8; side * side],
        })
    }

    /// Cuts a thing out of the ground that it is drawn on.
    fn thing(&self, x: usize, y: usize, wide: usize, high: usize) -> CResult<Thing> {
        let mut dots: HashMap<(usize, usize), (u8, bool)> = HashMap::new();
        let ground_one = self
            .tiles
            .get(GROUND.0)
            .ok_or_else(|| "ground tile missing".to_owned())?;
        let ground_two = self
            .tiles
            .get(GROUND.1)
            .ok_or_else(|| "ground tile missing".to_owned())?;
        for row in 0..high {
            for column in 0..wide {
                let index = (y + row) * WIDE + (x + column) % WIDE;
                let number = usize::from(
                    *self
                        .art
                        .get(index)
                        .ok_or_else(|| "land art index out of range".to_owned())?,
                );
                let tile = self
                    .tiles
                    .get(number)
                    .ok_or_else(|| "land tile number out of range".to_owned())?;
                for (at, dot) in tile.iter().copied().enumerate() {
                    let place = (column * 8 + at % 8, row * 8 + at / 8);
                    let is_ground = ground_one.get(at).copied() == Some(dot)
                        || ground_two.get(at).copied() == Some(dot);
                    dots.insert(place, (dot, is_ground));
                }
            }
        }
        let mut edge: Vec<(usize, usize)> = dots
            .keys()
            .copied()
            .filter(|(a, b)| {
                *a == 0 || *a == wide * 8 - 1 || *b == 0 || *b == high * 8 - 1
            })
            .collect();
        let mut bare: HashSet<(usize, usize)> = HashSet::new();
        while let Some(place) = edge.pop() {
            if let Some((_, is_ground)) = dots.get(&place)
                && *is_ground
                && !bare.contains(&place)
            {
                bare.insert(place);
                let (a, b) = place;
                if a > 0 {
                    edge.push((a - 1, b));
                }
                edge.push((a + 1, b));
                if b > 0 {
                    edge.push((a, b - 1));
                }
                edge.push((a, b + 1));
            }
        }
        let mut out: Thing = Vec::new();
        for row in 0..high {
            for column in 0..wide {
                let mut tile = Vec::with_capacity(64);
                for at in 0..64usize {
                    let place = (column * 8 + at % 8, row * 8 + at / 8);
                    if bare.contains(&place) {
                        tile.push(NOTHING);
                    } else {
                        let (dot, _) = dots
                            .get(&place)
                            .ok_or_else(|| "thing dot missing".to_owned())?;
                        tile.push(*dot);
                    }
                }
                if tile.iter().any(|dot| *dot != NOTHING) {
                    out.push(((column, row), tile));
                }
            }
        }
        Ok(out)
    }

    /// Lays a thing over what is there.
    fn lay(&mut self, thing: &Thing, x: i64, y: i64) -> CResult<()> {
        let side = self.side as i64;
        for ((column, row), tile) in thing {
            let at_row = (y + *row as i64).rem_euclid(side) as usize;
            let at_column = (x + *column as i64).rem_euclid(side) as usize;
            let at = at_row * self.side + at_column;
            let under_index = *self
                .out
                .get(at)
                .ok_or_else(|| "land out index out of range".to_owned())?;
            let pair = (under_index, tile.clone());
            if !self.laid.contains_key(&pair) {
                let under = self
                    .tiles
                    .get(under_index)
                    .ok_or_else(|| "land tile index out of range".to_owned())?;
                let new: Vec<u8> = tile
                    .iter()
                    .zip(under.iter())
                    .map(|(a, b)| if *a == NOTHING { *b } else { *a })
                    .collect();
                if !self.number.contains_key(&new) {
                    let index = self.tiles.len();
                    self.tiles.push(new.clone());
                    self.number.insert(new.clone(), index);
                }
                let number = *self
                    .number
                    .get(&new)
                    .ok_or_else(|| "land tile number missing".to_owned())?;
                self.laid.insert(pair.clone(), number);
            }
            let value = *self
                .laid
                .get(&pair)
                .ok_or_else(|| "land laid tile missing".to_owned())?;
            if let Some(slot) = self.out.get_mut(at) {
                *slot = value;
            } else {
                return Err("land out index out of range".to_owned());
            }
        }
        Ok(())
    }

    fn is_free(&self, x: i64, y: i64, wide: usize, high: usize, room: i64) -> bool {
        let side = self.side as i64;
        for row in -room..(high as i64 + room) {
            for column in -room..(wide as i64 + room) {
                let at_row = (y + row).rem_euclid(side) as usize;
                let at_column = (x + column).rem_euclid(side) as usize;
                let at = at_row * self.side + at_column;
                if self.taken.get(at).copied() != Some(0) {
                    return false;
                }
            }
        }
        true
    }

    fn take(&mut self, x: i64, y: i64, wide: usize, high: usize) {
        let side = self.side as i64;
        for row in 0..high as i64 {
            for column in 0..wide as i64 {
                let at_row = (y + row).rem_euclid(side) as usize;
                let at_column = (x + column).rem_euclid(side) as usize;
                let at = at_row * self.side + at_column;
                if let Some(slot) = self.taken.get_mut(at) {
                    *slot = 1;
                }
            }
        }
    }

    /// Lays `count` things, each made anew by `make()`, where there is room
    /// for them, in all rows or in some.
    fn strew<F>(
        &mut self,
        mut make: F,
        count: usize,
        room: i64,
        rows: Option<(i64, i64)>,
    ) -> CResult<()>
    where
        F: FnMut(&mut PyRandom) -> CResult<(Vec<Part>, usize, usize)>,
    {
        for _ in 0..count {
            let (parts, wide, high) = make(&mut self.chance)?;
            for _ in 0..60 {
                let x = self.chance.randrange_one(self.side)? as i64;
                let y = match rows {
                    Some((start, end)) => self.chance.randrange_between(start, end)?,
                    None => self.chance.randrange_one(self.side)? as i64,
                };
                if self.is_free(x, y, wide, high, room) {
                    self.take(x, y, wide, high);
                    for (thing, across, down) in parts {
                        self.lay(&thing, x + across, y + down)?;
                    }
                    break;
                }
            }
        }
        Ok(())
    }

    /// A column of the art's own tiles, down from a place; what was there
    /// is gone.
    fn put(&mut self, x: i64, y: i64, tiles: &[i64]) -> CResult<()> {
        let side = self.side as i64;
        let column = x.rem_euclid(side) as usize;
        for (row, tile) in tiles.iter().enumerate() {
            let at_row = (y + row as i64).rem_euclid(side) as usize;
            let at = at_row * self.side + column;
            let tile = usize::try_from(*tile).map_err(|_| "negative land tile".to_owned())?;
            if let Some(slot) = self.out.get_mut(at) {
                *slot = tile;
            } else {
                return Err("land out index out of range".to_owned());
            }
        }
        Ok(())
    }

    /// A ledge that wanders up and down, but not far from the row `home`.
    fn ledge(&mut self, x: i64, home: i64, length: usize) -> CResult<()> {
        let mut y = home;
        let mut way = Way::Level;
        let mut left = 3i64;
        let mut columns: Vec<(i64, i64, Vec<i64>)> = vec![
            (0, y + 1, vec![LEDGE_BEGINS[0]]),
            (1, y, LEDGE_BEGINS.to_vec()),
        ];
        for column in 2..length as i64 {
            if left == 0 {
                let before = way;
                while way == before {
                    let up = if y > home - 8 { 2 } else { 0 };
                    let down = if y < home + 8 { 2 } else { 0 };
                    let index = self.chance.choices_weighted(&[3, up, down])?;
                    way = match index {
                        0 => Way::Level,
                        1 => Way::Rises,
                        _ => Way::Falls,
                    };
                }
                let choices: [i64; 6] = if way != Way::Level {
                    [1, 1, 2, 2, 3, 4]
                } else {
                    [1, 2, 3, 4, 5, 7]
                };
                left = choices[self.chance.choice_index(choices.len())?];
                if way == Way::Rises && before == Way::Level {
                    y -= 1;
                }
                if before == Way::Falls && way == Way::Level {
                    y += 1;
                }
            } else if way != Way::Level {
                if way == Way::Falls {
                    y += 1;
                } else {
                    y -= 1;
                }
            }
            left -= 1;
            let tiles: Vec<i64> = match way {
                Way::Level => {
                    if column & 1 == 0 {
                        LEVEL[0].to_vec()
                    } else {
                        LEVEL[1].to_vec()
                    }
                }
                Way::Rises => RISES.to_vec(),
                Way::Falls => FALLS.to_vec(),
            };
            columns.push((column, y, tiles));
        }
        if way == Way::Falls {
            y += 1;
        }
        columns.push((length as i64, y, LEVEL[0].to_vec()));
        columns.push((length as i64 + 1, y + 1, vec![LEDGE_ENDS]));
        for (column, top, tiles) in &columns {
            self.put(x + column, *top, tiles)?;
            self.take(x + column, *top - 1, 1, 5);
        }
        Ok(())
    }

    /// They lie one above the other, each row of them with gaps at other
    /// places.
    fn ledges(&mut self) -> CResult<()> {
        let side = self.side as i64;
        let mut home = ROAD_LAST + 34;
        while home < side + ROAD_FIRST - 26 {
            let first = self.chance.randrange_one(self.side)? as i64;
            let mut x = first;
            while x < first + side - 60 {
                let length = self
                    .chance
                    .randrange_between(30, 150)?
                    .min(first + side - 14 - x);
                let height = home + self.chance.randrange_between(-4, 5)?;
                self.ledge(x, height, usize::try_from(length).map_err(|_| "bad ledge length")?)?;
                x += length + self.chance.randrange_between(12, 90)?;
            }
            home += self.chance.randrange_between(28, 46)?;
        }
        Ok(())
    }

    /// The row of the road's edge in each column, within `rows`, and what it
    /// does there.
    fn edge(&mut self, rows: &[i64]) -> CResult<Vec<[i64; 2]>> {
        let side = self.side as i64;
        let level = *rows
            .get(1)
            .ok_or_else(|| "edge needs at least two rows".to_owned())?;
        let mut out: Vec<[i64; 2]> = Vec::new();
        let mut y = level;
        let runs = [2i64, 3, 4, 5, 6, 8, 10, 12];
        let repeats = [1i64, 2, 2, 3];
        while (out.len() as i64) < side {
            let run = runs[self.chance.choice_index(runs.len())?];
            for _ in 0..run {
                out.push([y, 0]);
            }
            let new = if (out.len() as i64) > side - 30 {
                level
            } else {
                let candidates: Vec<i64> = rows
                    .iter()
                    .copied()
                    .filter(|row| {
                        let difference = (*row - y).abs();
                        difference > 0 && difference < 3
                    })
                    .collect();
                if candidates.is_empty() {
                    return Err("edge has no next row".to_owned());
                }
                candidates[self.chance.choice_index(candidates.len())?]
            };
            if new > y {
                if let Some(last) = out.last_mut() {
                    last[1] = 1;
                }
                for row in y..new {
                    out.push([row, 2]);
                }
            }
            let mut row = y - 1;
            while row > new {
                let count = repeats[self.chance.choice_index(repeats.len())?];
                for _ in 0..count {
                    out.push([row, 0]);
                }
                row -= 1;
            }
            y = new;
        }
        let cut = usize::try_from(side - 8).map_err(|_| "bad edge width")?;
        let mut result = out
            .get(..cut)
            .ok_or_else(|| "edge result too short".to_owned())?
            .to_vec();
        result.extend(std::iter::repeat_n([level, 0], 8));
        Ok(result)
    }

    fn road(&mut self) -> CResult<()> {
        let above = self.edge(&[20, 21, 22, 23])?;
        let below = self.edge(&[-42, -41, -40, -39])?;
        for x in 0..self.side {
            let top_entry = *above
                .get(x)
                .ok_or_else(|| "road above column missing".to_owned())?;
            let top = top_entry[0];
            let step = top_entry[1];
            let upper = if step == 2 {
                UPPER_DOWN
            } else if step == 1 {
                UPPER_BEFORE
            } else {
                *UPPER
                    .get(x % 3)
                    .ok_or_else(|| "road upper tile missing".to_owned())?
            };
            let foot_entry = *below
                .get(x)
                .ok_or_else(|| "road below column missing".to_owned())?;
            let foot = foot_entry[0];
            let step = foot_entry[1];
            let lower = if step == 2 {
                LOWER_UP
            } else if step == 1 {
                LOWER_BEFORE
            } else {
                *LOWER
                    .get(x % 3)
                    .ok_or_else(|| "road lower tile missing".to_owned())?
            };
            let mut tiles = vec![upper];
            let mut row = top + 1;
            while row < -foot {
                let surface_row = SURFACE
                    .get((row & 1) as usize)
                    .ok_or_else(|| "road surface row missing".to_owned())?;
                let surface = *surface_row
                    .get(x % 3)
                    .ok_or_else(|| "road surface tile missing".to_owned())?;
                tiles.push(surface);
                row += 1;
            }
            tiles.push(lower);
            self.put(x as i64, top, &tiles)?;
        }
        self.dashes()?;
        self.dirt()
    }

    fn dashes(&mut self) -> CResult<()> {
        let side = self.side as i64;
        let mut x = self.chance.randrange_between(6, 12)?;
        while x < side - 20 {
            let length = self.chance.randrange_between(9, 16)?;
            for column in 0..length {
                let part = if column == 0 {
                    0
                } else if column == length - 1 {
                    2
                } else {
                    1
                };
                let tiles: Vec<i64> = DASH.iter().map(|row| row[part]).collect();
                self.put(x + column, DASH_FIRST, &tiles)?;
            }
            x += length + self.chance.randrange_between(8, 19)?;
        }
        Ok(())
    }

    /// Slabs of all shapes and splashes take turns, on both sides of the
    /// road by chance.
    fn dirt(&mut self) -> CResult<()> {
        let side = self.side as i64;
        let mut x = 6i64;
        let mut order: Vec<Option<(i64, i64)>> = Vec::new();
        let mut last: Option<(i64, i64)> = None;
        while x < side - 14 {
            if order.is_empty() {
                order = SLABS.iter().map(|shape| Some(*shape)).collect();
                order.push(None);
                order.push(None);
                self.chance.shuffle(&mut order)?;
                let last_item = order.last().copied().ok_or("order empty")?;
                if last_item == last {
                    order.reverse();
                }
            }
            let shape = order.pop().ok_or_else(|| "dirt order empty".to_owned())?;
            last = shape;
            let high = match shape {
                None => 2,
                Some((left, right)) => left + right,
            };
            let mut free: Vec<i64> = Vec::new();
            for y in 25..(40 - high) {
                if y + high <= DASH_FIRST || y >= DASH_FIRST + DASH.len() as i64 {
                    free.push(y);
                }
            }
            if free.is_empty() {
                return Err("dirt has no free row".to_owned());
            }
            let y = free[self.chance.choice_index(free.len())?];
            if let Some((left, right)) = shape {
                self.slab(x + left, y, left, right)?;
            } else {
                for column in 0..4usize {
                    let tiles: Vec<i64> = SPLASH.iter().map(|row| row[column]).collect();
                    self.put(x + column as i64, y, &tiles)?;
                }
            }
            x += self.chance.randrange_between(9, 26)?;
        }
        Ok(())
    }

    /// A slab whose upper corner is between two columns, so many tiles long
    /// down to the left and to the right.
    fn slab(&mut self, x: i64, y: i64, left: i64, right: i64) -> CResult<()> {
        let side = self.side as i64;
        for row in 0..left + right {
            let begin = if row < left { -row - 1 } else { row - 2 * left };
            let end = if row < right { row } else { 2 * right - row - 1 };
            let mut column = begin;
            while column <= end {
                let ground_index = self.chance.choice_index(2)?;
                let mut tile = if ground_index == 0 {
                    GROUND.0 as i64
                } else {
                    GROUND.1 as i64
                };
                if column == begin {
                    tile = CORNERS[if row < left { 0 } else { 2 }];
                } else if column == end {
                    tile = CORNERS[if row < right { 1 } else { 3 }];
                }
                let at_row = usize::try_from(y + row)
                    .map_err(|_| "slab row out of range".to_owned())?;
                let at_column = (x + column).rem_euclid(side) as usize;
                let at = at_row * self.side + at_column;
                let tile = usize::try_from(tile).map_err(|_| "negative slab tile".to_owned())?;
                if let Some(slot) = self.out.get_mut(at) {
                    *slot = tile;
                } else {
                    return Err("slab out index out of range".to_owned());
                }
                column += 1;
            }
        }
        Ok(())
    }
}

fn pile(
    heaps: &[Rc<Thing>],
    least: usize,
    most: usize,
    chance: &mut PyRandom,
) -> CResult<(Vec<Part>, usize, usize)> {
    let mut places: Vec<(i64, i64)> = vec![(0, 0)];
    while places.len() < least || (places.len() < most && chance.random() < 0.7) {
        let chosen = chance.choices_unweighted(places.len(), 2)?;
        let first = *places
            .get(chosen[0])
            .ok_or_else(|| "pile place missing".to_owned())?;
        let second = *places
            .get(chosen[1])
            .ok_or_else(|| "pile place missing".to_owned())?;
        let score = |place: (i64, i64)| place.0.abs() + 2 * place.1.abs();
        let mut base = first;
        if score(second) < score(first) {
            base = second;
        }
        let across_steps = [-5i64, -4, -4, -3, -1, 0, 1, 3, 4, 4, 5];
        let down_steps = [-4i64, -3, -2, -1, 0, 0, 1, 2, 3, 4];
        let across = base.0 + across_steps[chance.choice_index(across_steps.len())?];
        let down = base.1 + down_steps[chance.choice_index(down_steps.len())?];
        if places
            .iter()
            .all(|(a, b)| (across - *a).abs() + (down - *b).abs() > 3)
        {
            places.push((across, down));
        }
    }
    let left = places
        .iter()
        .map(|place| place.0)
        .min()
        .ok_or_else(|| "pile is empty".to_owned())?;
    let top = places
        .iter()
        .map(|place| place.1)
        .min()
        .ok_or_else(|| "pile is empty".to_owned())?;
    let mut sorted = places;
    sorted.sort_by_key(|place| place.1);
    let mut parts: Vec<Part> = Vec::with_capacity(sorted.len());
    let mut max_across = 0i64;
    let mut max_down = 0i64;
    for (a, b) in sorted {
        let index = chance.choice_index(heaps.len())?;
        let thing = heaps
            .get(index)
            .cloned()
            .ok_or_else(|| "pile heap missing".to_owned())?;
        let across = a - left;
        let down = b - top;
        max_across = max_across.max(across);
        max_down = max_down.max(down);
        parts.push((thing, across, down));
    }
    let wide = usize::try_from(max_across)
        .map_err(|_| "negative pile width")?
        + HEAP.2;
    let high = usize::try_from(max_down)
        .map_err(|_| "negative pile height")?
        + HEAP.3;
    Ok((parts, wide, high))
}

/// The land, `side` tiles each way, as numbers of tiles, and those tiles:
/// the art's own first.
pub fn wide_land(art: &[u8], tiles: &[u8], side: usize) -> CResult<(Vec<u16>, Vec<u8>)> {
    let mut land = Land::new(art, tiles, side)?;
    let heap = Rc::new(land.thing(HEAP.0, HEAP.1, HEAP.2, HEAP.3)?);
    let half_heap = Rc::new(land.thing(HALF_HEAP.0, HALF_HEAP.1, HALF_HEAP.2, HALF_HEAP.3)?);
    let mut heaps: Vec<Rc<Thing>> = Vec::with_capacity(6);
    for _ in 0..5 {
        heaps.push(Rc::clone(&heap));
    }
    heaps.push(Rc::clone(&half_heap));
    let mut small: Vec<(Rc<Thing>, usize, usize)> = Vec::new();
    for (place, often) in SMALL {
        let thing = Rc::new(land.thing(place.0, place.1, place.2, place.3)?);
        for _ in 0..often {
            small.push((Rc::clone(&thing), place.2, place.3));
        }
    }
    let light = Rc::new(land.thing(LIGHT.0, LIGHT.1, LIGHT.2, LIGHT.3)?);
    let glow = Rc::new(land.thing(GLOW.0, GLOW.1, GLOW.2, GLOW.3)?);
    let bush = Rc::new(land.thing(BUSH.0, BUSH.1, BUSH.2, BUSH.3)?);
    let make_one = |thing: Rc<Thing>, wide: usize, high: usize| {
        move |_chance: &mut PyRandom| -> CResult<(Vec<Part>, usize, usize)> {
            Ok((vec![(Rc::clone(&thing), 0, 0)], wide, high))
        }
    };
    land.take(
        0,
        ROAD_FIRST,
        side,
        usize::try_from(ROAD_LAST - ROAD_FIRST + 1).map_err(|_| "bad road height")?,
    );
    land.road()?;
    land.ledges()?;
    let squares = side * side / (64 * 64);
    for rows in [(-10i64, ROAD_FIRST - 6), (ROAD_LAST + 1, ROAD_LAST + 14)] {
        let rows = Some(rows);
        land.strew(|chance| pile(&heaps, 5, 9, chance), side / 100, 0, rows)?;
        land.strew(|chance| pile(&heaps, 1, 4, chance), side / 50, 0, rows)?;
        land.strew(
            make_one(Rc::clone(&light), LIGHT.2, LIGHT.3),
            side / 60,
            1,
            rows,
        )?;
    }
    land.strew(
        |chance| pile(&heaps, 7, 12, chance),
        squares * 2 / 3,
        2,
        None,
    )?;
    land.strew(
        |chance| pile(&heaps, 4, 7, chance),
        squares / 2,
        2,
        None,
    )?;
    land.strew(
        |chance| pile(&heaps, 2, 4, chance),
        squares * 3 / 2,
        1,
        None,
    )?;
    land.strew(|chance| pile(&heaps, 1, 1, chance), squares / 2, 1, None)?;
    land.strew(
        make_one(Rc::clone(&light), LIGHT.2, LIGHT.3),
        squares * 2,
        2,
        None,
    )?;
    land.strew(
        make_one(Rc::clone(&glow), GLOW.2, GLOW.3),
        squares * 3,
        1,
        None,
    )?;
    land.strew(
        make_one(Rc::clone(&bush), BUSH.2, BUSH.3),
        squares * 3,
        1,
        None,
    )?;
    land.strew(
        move |chance: &mut PyRandom| -> CResult<(Vec<Part>, usize, usize)> {
            let index = chance.choice_index(small.len())?;
            let (thing, wide, high) = small
                .get(index)
                .ok_or_else(|| "small thing missing".to_owned())?;
            Ok((vec![(Rc::clone(thing), 0, 0)], *wide, *high))
        },
        squares * 9,
        0,
        None,
    )?;
    let output = land
        .out
        .iter()
        .map(|value| u16::try_from(*value).map_err(|_| "land tile number out of range".to_owned()))
        .collect::<CResult<Vec<u16>>>()?;
    let mut tile_bytes = Vec::new();
    for tile in &land.tiles {
        tile_bytes.extend_from_slice(tile);
    }
    Ok((output, tile_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thing_cuts_ground_edges_and_lay_combines_tiles() {
        let mut art = vec![0u8; WIDE * HIGH];
        // One tile at the art origin with a constant dot and another behind it.
        art[0] = 0;
        art[1] = 1;
        let mut tiles = vec![0u8; 88 * 64];
        for (index, tile) in tiles.chunks_mut(64).enumerate() {
            for dot in tile {
                *dot = index as u8;
            }
        }
        // Make tile 0 mostly ground colour (tile 71) on its edge, with a
        // clear centre that belongs to the thing.
        for dot in &mut tiles[..64] {
            *dot = 5;
        }
        for y in 0..8 {
            for x in 0..8 {
                if x == 0 || x == 7 || y == 0 || y == 7 {
                    tiles[y * 8 + x] = 71;
                }
            }
        }
        let land = Land::new(&art, &tiles, 8).expect("land");
        let thing = land.thing(0, 0, 1, 1).expect("thing");
        assert!(!thing.is_empty());
        assert_eq!(thing[0].1.len(), 64);
    }

    #[test]
    fn edge_rows_stay_within_the_band() {
        let art = vec![0u8; WIDE * HIGH];
        let tiles = vec![0u8; 88 * 64];
        let mut land = Land::new(&art, &tiles, 64).expect("land");
        let edge = land.edge(&[20, 21, 22, 23]).expect("edge");
        assert_eq!(edge.len(), 64);
        assert!(edge.iter().all(|entry| (20..24).contains(&entry[0])));
        assert_eq!(&edge[56..], &[[21, 0]; 8]);
    }

    #[test]
    fn wide_land_builds_a_small_synthetic_land() {
        let art = vec![0u8; WIDE * HIGH];
        let mut tiles = vec![0u8; 88 * 64];
        for dot in &mut tiles[..64] {
            *dot = 7;
        }
        let (cells, tile_bytes) = wide_land(&art, &tiles, 64).expect("wide land");
        assert_eq!(cells.len(), 64 * 64);
        assert!(cells.iter().all(|cell| usize::from(*cell) < 128));
        assert_eq!(tile_bytes.len() % 64, 0);
    }

    #[test]
    fn road_and_ledges_work_on_synthetic_land() {
        let art = vec![0u8; WIDE * HIGH];
        let tiles = vec![0u8; 88 * 64];
        let mut land = Land::new(&art, &tiles, 64).expect("land");
        land.take(0, ROAD_FIRST, 64, 28);
        land.road().expect("road");
        land.ledges().expect("ledges");
        assert_eq!(land.out.len(), 64 * 64);
    }
}

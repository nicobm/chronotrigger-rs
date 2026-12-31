//! `effect_sides.py`: what the pictures of a screen effect have beside the
//! 256 dots that the original's screen showed
//! (`src/btlgfx/effect_tile_maps.c` lays them out).
//!
//! Each is put together anew from the effect's own art, so that nothing in a
//! wide window is seen twice: nets and bolts of lightning from the strands
//! that the effects' pictures are drawn with, and what leaves the picture goes
//! on; discs, lumps and bubbles as whole things, each with a time and a place
//! of its own.
//!
//! An effect gets for each of its pictures one picture for the quarter on the
//! left and one or more for those on the right.

#![allow(clippy::approx_constant)]

use std::collections::{BTreeMap, BTreeSet};

use crate::convert::CResult;

const SIDE: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub across: u8,
    pub down: u8,
}

const EMPTY: Cell = Cell {
    tile: 0xEE,
    palette: 0,
    priority: 0,
    across: 0,
    down: 0,
};

type Picture = Vec<Vec<Cell>>;
type Sheet = Vec<Vec<Option<u16>>>;
type Coord = (i32, i32);
type OrderedCells = Vec<(Coord, Cell)>;
type Way = (Coord, Vec<(i32, i32, Cell)>);
type StrandTile = (i32, i32, u16);
type Birth = (usize, i32);
type LumpBirth = (usize, i32, i32);
type RunningWay = (usize, Vec<Coord>, OrderedCells);

#[derive(Clone, Copy)]
struct Strand {
    end: (i32, i32),
    tiles: &'static [StrandTile],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PythonRandom {
    mt: [u32; 624],
    index: usize,
}

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_B0DF;
const UPPER_MASK: u32 = 0x8000_0000;
const LOWER_MASK: u32 = 0x7FFF_FFFF;
const TEMPERING_MASK_B: u32 = 0x9D2C_5680;
const TEMPERING_MASK_C: u32 = 0xEFC6_0000;

impl PythonRandom {
    fn new(seed: u32) -> Self {
        let mut rng = Self {
            mt: [0; N],
            index: N,
        };
        rng.init_by_array(&[seed]);
        rng
    }

    fn init_genrand(&mut self, seed: u32) {
        self.mt[0] = seed;
        for i in 1..N {
            let previous = self.mt[i - 1];
            self.mt[i] = (previous ^ (previous >> 30))
                .wrapping_mul(1_812_433_253)
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        self.init_genrand(19_650_218);
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = N.max(key.len());
        while k > 0 {
            self.mt[i] = (self.mt[i]
                ^ (self.mt[i - 1] ^ (self.mt[i - 1] >> 30)).wrapping_mul(1_664_525))
            .wrapping_add(key[j])
            .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        let mut k = N - 1;
        while k > 0 {
            self.mt[i] = (self.mt[i]
                ^ (self.mt[i - 1] ^ (self.mt[i - 1] >> 30)).wrapping_mul(1_566_083_941))
            .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        self.mt[0] = 0x8000_0000;
    }

    fn genrand_u32(&mut self) -> u32 {
        if self.index >= N {
            for kk in 0..N - M {
                let y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
                self.mt[kk] =
                    self.mt[kk + M] ^ (y >> 1) ^ if y & 1 != 0 { MATRIX_A } else { 0 };
            }
            for kk in N - M..N - 1 {
                let y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
                self.mt[kk] =
                    self.mt[kk - (N - M)] ^ (y >> 1) ^ if y & 1 != 0 { MATRIX_A } else { 0 };
            }
            let y = (self.mt[N - 1] & UPPER_MASK) | (self.mt[0] & LOWER_MASK);
            self.mt[N - 1] =
                self.mt[M - 1] ^ (y >> 1) ^ if y & 1 != 0 { MATRIX_A } else { 0 };
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & TEMPERING_MASK_B;
        y ^= (y << 15) & TEMPERING_MASK_C;
        y ^= y >> 18;
        y
    }

    fn random(&mut self) -> f64 {
        let a = u64::from(self.genrand_u32() >> 5);
        let b = u64::from(self.genrand_u32() >> 6);
        (a as f64 * 67_108_864.0 + b as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn getrandbits(&mut self, k: usize) -> u64 {
        if k == 0 {
            return 0;
        }
        if k < 32 {
            return u64::from(self.genrand_u32() >> (32 - k));
        }
        if k == 32 {
            return u64::from(self.genrand_u32());
        }
        let words = (k - 1) / 32 + 1;
        let mut value = 0u64;
        let mut remaining = k;
        for i in 0..words {
            let mut r = self.genrand_u32();
            if remaining < 32 {
                r >>= 32 - remaining;
            }
            value |= u64::from(r) << (32 * i);
            remaining = remaining.saturating_sub(32);
        }
        value
    }

    fn randbelow(&mut self, n: usize) -> CResult<usize> {
        if n == 0 {
            return Err("randrange: empty range".to_owned());
        }
        let k = usize::BITS as usize - n.leading_zeros() as usize;
        if k > 64 {
            return Err("randbelow range too large".to_owned());
        }
        loop {
            let r = self.getrandbits(k) as usize;
            if r < n {
                return Ok(r);
            }
        }
    }

    fn randrange(&mut self, start: i32, stop: i32) -> CResult<i32> {
        if stop <= start {
            return Err(format!("empty randrange({start}, {stop})"));
        }
        let width = i64::from(stop) - i64::from(start);
        let width = usize::try_from(width).map_err(|_| "randrange width".to_owned())?;
        let offset = self.randbelow(width)?;
        let value = i64::from(start)
            + i64::try_from(offset).map_err(|_| "randrange offset too large".to_owned())?;
        i32::try_from(value).map_err(|_| "randrange result out of range".to_owned())
    }

    fn randint(&mut self, low: i32, high: i32) -> CResult<i32> {
        let stop = high
            .checked_add(1)
            .ok_or_else(|| "randint bound overflow".to_owned())?;
        self.randrange(low, stop)
    }

    fn choice_index(&mut self, len: usize) -> CResult<usize> {
        if len == 0 {
            return Err("choice from empty sequence".to_owned());
        }
        self.randbelow(len)
    }

    fn choices_weighted(&mut self, weights: &[f64]) -> CResult<usize> {
        if weights.is_empty() {
            return Err("choices: no choices".to_owned());
        }
        let mut cumulative = Vec::with_capacity(weights.len());
        let mut running = 0.0f64;
        for weight in weights {
            running += *weight;
            cumulative.push(running);
        }
        let total = *cumulative
            .last()
            .ok_or_else(|| "choices: empty cumulative weights".to_owned())?
            + 0.0;
        if total <= 0.0 {
            return Err("choices: total weight must be positive".to_owned());
        }
        let x = self.random() * total;
        let n = cumulative.len();
        let mut lo = 0usize;
        let mut hi = n - 1;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if x < cumulative[mid] {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Ok(lo)
    }
}

/// The pictures of an effect, each a list of rows of cells.
pub fn unpacked(data: &[u8]) -> CResult<Vec<Picture>> {
    if !data.len().is_multiple_of(6) {
        return Err(format!("{} bytes are not whole cells of 6", data.len()));
    }
    let side = SIDE as usize;
    let picture_cells = side * side;
    if !data.len().is_multiple_of(picture_cells * 6) {
        return Err(format!(
            "{} bytes are not whole {side} by {side} pictures",
            data.len()
        ));
    }
    let mut cells = Vec::with_capacity(data.len() / 6);
    for chunk in data.as_chunks::<6>().0 {
        let tile = u16::from_le_bytes([chunk[0], chunk[1]]);
        if tile == EMPTY.tile {
            cells.push(EMPTY);
        } else {
            cells.push(Cell {
                tile,
                palette: chunk[2],
                priority: chunk[3],
                across: chunk[4],
                down: chunk[5],
            });
        }
    }
    let mut pictures = Vec::with_capacity(cells.len() / picture_cells);
    for picture in cells.chunks_exact(picture_cells) {
        let mut rows = Vec::with_capacity(side);
        for row in picture.chunks_exact(side) {
            rows.push(row.to_vec());
        }
        pictures.push(rows);
    }
    Ok(pictures)
}

pub fn packed(picture: &[Vec<Cell>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(picture.iter().map(Vec::len).sum::<usize>() * 6);
    for row in picture {
        for cell in row {
            out.extend_from_slice(&cell.tile.to_le_bytes());
            out.push(cell.palette);
            out.push(cell.priority);
            out.push(cell.across);
            out.push(cell.down);
        }
    }
    out
}

fn art(tile: u16, across: u8, down: u8) -> Cell {
    Cell {
        tile,
        palette: 6,
        priority: 1,
        across,
        down,
    }
}

struct Plane {
    first: i32,
    end: i32,
    cells: BTreeMap<Coord, Cell>,
}

impl Plane {
    fn new(picture: &[Vec<Cell>], first: i32, end: i32) -> Self {
        let mut cells = BTreeMap::new();
        for (y, row) in picture.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                if *cell != EMPTY {
                    cells.insert((x as i32, y as i32), *cell);
                }
            }
        }
        Self { first, end, cells }
    }

    fn beside(&self, x: i32) -> bool {
        (self.first <= x && x < 0) || (SIDE <= x && x < self.end)
    }

    /// The pictures of the quarters but the first, from the left.
    fn quarters(&self) -> Vec<Picture> {
        let mut out = Vec::new();
        let mut left = self.first;
        while left < self.end {
            if left != 0 {
                let mut picture = Vec::with_capacity(SIDE as usize);
                for y in 0..SIDE {
                    let mut row = Vec::with_capacity(SIDE as usize);
                    for x in 0..SIDE {
                        row.push(
                            self.cells
                                .get(&(left + x, y))
                                .copied()
                                .unwrap_or(EMPTY),
                        );
                    }
                    picture.push(row);
                }
                out.push(picture);
            }
            left += SIDE;
        }
        out
    }
}

type Thing = BTreeMap<(i32, i32), Cell>;

fn round_thing(quadrant: &[&[u16]]) -> Thing {
    let half = quadrant.len() as i32;
    let mut out = BTreeMap::new();
    for (y, row) in quadrant.iter().enumerate() {
        for (x, tile) in row.iter().enumerate() {
            if *tile == 0 {
                continue;
            }
            for across in 0..=1u8 {
                for down in 0..=1u8 {
                    let x = x as i32;
                    let y = y as i32;
                    let kx = if across == 0 { x - half } else { half - 1 - x };
                    let ky = if down == 0 { y - half } else { half - 1 - y };
                    out.insert((kx, ky), art(*tile, across, down));
                }
            }
        }
    }
    out
}

fn square(tiles: &[[(u16, u8, u8); 2]; 2]) -> Thing {
    let mut out = BTreeMap::new();
    for (y, row) in tiles.iter().enumerate() {
        for (x, &(tile, across, down)) in row.iter().enumerate() {
            out.insert((x as i32 - 1, y as i32 - 1), art(tile, across, down));
        }
    }
    out
}

fn discs_data() -> Vec<Thing> {
    vec![
        round_thing(&[
            &[0, 0, 0x0A, 0x0C, 0x0E],
            &[0, 0x28, 0x2A, 0x24, 0x24],
            &[0x46, 0x48, 0x24, 0x24, 0x24],
            &[0x66, 0x24, 0x24, 0x24, 0x24],
            &[0x68, 0x24, 0x24, 0x24, 0x24],
        ]),
        round_thing(&[
            &[0, 0x02, 0x04, 0x06],
            &[0x20, 0x22, 0x24, 0x24],
            &[0x40, 0x24, 0x24, 0x24],
            &[0x60, 0x24, 0x24, 0x24],
        ]),
        round_thing(&[
            &[0x4A, 0x2C, 0x2E],
            &[0x6A, 0x24, 0x24],
            &[0x6C, 0x24, 0x24],
        ]),
        round_thing(&[&[0x42, 0x44], &[0x62, 0x24]]),
        round_thing(&[&[0x64]]),
        round_thing(&[&[0x26]]),
        round_thing(&[&[0xAC]]),
    ]
}

fn lumps_data() -> Vec<Thing> {
    let mut out = Vec::new();
    out.push(round_thing(&[&[0xAA]]));
    out.push(square(&[
        [(0x60, 0, 0), (0x60, 1, 0)],
        [(0x80, 0, 0), (0x60, 1, 1)],
    ]));
    for tile in [0x62u16, 0x66, 0x6A, 0x6E, 0xA2, 0xA6] {
        let top_right = if tile != 0x6E { tile + 2 } else { 0xA0 };
        let bottom_right = if tile != 0x6E { tile + 0x22 } else { 0xC0 };
        out.push(square(&[
            [(tile, 0, 0), (top_right, 0, 0)],
            [(tile + 0x20, 0, 0), (bottom_right, 0, 0)],
        ]));
    }
    out
}

fn put(plane: &mut Plane, thing: &Thing, x: i32, y: i32) {
    for (&(dx, dy), cell) in thing {
        let px = x + dx;
        let py = y + dy;
        if plane.beside(px) && (0..SIDE).contains(&py) {
            plane.cells.insert((px, py), *cell);
        }
    }
}

fn size(thing: &Thing) -> i32 {
    thing
        .keys()
        .map(|(dx, _)| *dx)
        .max()
        .map_or(0, |max| max + 1)
}

fn apart(one: (i32, i32, i32), other: (i32, i32, i32), gap: f64) -> bool {
    let dx = f64::from(one.0 - other.0);
    let dy = f64::from(one.1 - other.1);
    let radius = f64::from(one.2 + other.2) + gap;
    dx * dx + dy * dy >= radius * radius
}

fn live(
    birth: usize,
    x: i32,
    y: i32,
    show: bool,
    stages: &[Thing],
    planes: &mut [Plane],
    there: &mut [Vec<(i32, i32, i32)>],
) -> CResult<()> {
    for (stage, thing) in stages.iter().enumerate() {
        let index = birth
            .checked_add(stage)
            .ok_or_else(|| "figure birth index overflow".to_owned())?;
        let extent = size(thing);
        there
            .get_mut(index)
            .ok_or_else(|| format!("figure birth index {index} out of range"))?
            .push((x, y, extent));
        if show
            && let Some(plane) = planes.get_mut(index)
        {
            put(plane, thing, x, y);
        }
    }
    Ok(())
}

fn changing(
    pictures: &[Picture],
    rng: &mut PythonRandom,
    stages: &[Thing],
    known: &[LumpBirth],
    births: (&[Birth], &[Birth]),
    gap: f64,
) -> CResult<Vec<Vec<Picture>>> {
    let mut planes: Vec<Plane> = pictures
        .iter()
        .map(|picture| Plane::new(picture, -SIDE, 2 * SIDE))
        .collect();
    let mut there: Vec<Vec<(i32, i32, i32)>> = vec![Vec::new(); pictures.len() + stages.len()];
    for &(birth, x, y) in known {
        live(birth, x, y, true, stages, &mut planes, &mut there)?;
    }
    let most = stages.iter().map(size).max().unwrap_or(0);
    for (side, own) in [births.0, births.1].iter().enumerate() {
        let first = if side == 0 {
            -SIDE + 2
        } else {
            SIDE + most
        };
        let span = SIDE - most - 1;
        for &(birth, height) in own.iter() {
            for attempt in 0..400i32 {
                let x = first + rng.randrange(0, span)?;
                let low = -1 - attempt / 60;
                let high = 1 + attempt / 60;
                let y = height + rng.randint(low, high)?;
                let mut clear = false;
                if (0..SIDE).contains(&y) {
                    clear = true;
                    'stages: for (stage, thing) in stages.iter().enumerate() {
                        let index = birth
                            .checked_add(stage)
                            .ok_or_else(|| "figure birth index overflow".to_owned())?;
                        let others = there
                            .get(index)
                            .ok_or_else(|| format!("figure birth index {index} out of range"))?;
                        for other in others {
                            if !apart((x, y, size(thing)), *other, gap) {
                                clear = false;
                                break 'stages;
                            }
                        }
                    }
                }
                if clear {
                    live(birth, x, y, true, stages, &mut planes, &mut there)?;
                    break;
                }
            }
        }
    }
    Ok(planes.iter().map(Plane::quarters).collect())
}

fn lump_births(
    pictures: &[Picture],
    lumps: &[Thing],
) -> CResult<(Vec<LumpBirth>, Vec<LumpBirth>)> {
    let base = lumps
        .first()
        .ok_or_else(|| "no lump stage".to_owned())?;
    let mut whole = Vec::new();
    let mut cut = Vec::new();
    for (n, picture) in pictures.iter().enumerate() {
        for y in 1..SIDE {
            for x in 0..=SIDE {
                let mut own: Vec<(i32, i32, Cell)> = Vec::new();
                for (&(dx, dy), cell) in base {
                    if (0..SIDE).contains(&(x + dx)) {
                        own.push((dx, dy, *cell));
                    }
                }
                let matches = own.iter().all(|&(dx, dy, cell)| {
                    picture
                        .get((y + dy) as usize)
                        .and_then(|row| row.get((x + dx) as usize))
                        .copied()
                        == Some(cell)
                });
                if matches {
                    if own.len() == 4 {
                        whole.push((n, x, y));
                    } else {
                        cut.push((n, x, y));
                    }
                }
            }
        }
    }
    Ok((whole, cut))
}

fn bubbles(pictures: &[Picture], rng: &mut PythonRandom, quarters: i32) -> CResult<Vec<Vec<Picture>>> {
    let first_picture = pictures
        .first()
        .ok_or_else(|| "bubbles: no picture".to_owned())?;
    let discs = discs_data();
    let small = discs
        .get(5)
        .ok_or_else(|| "bubbles: missing small disc".to_owned())?;
    let mut plane = Plane::new(first_picture, -SIDE, (quarters + 1) * SIDE);
    let mut there = vec![
        (0, 7, 1),
        (SIDE, 7, 1),
        (4, 3, 3),
        (3, 10, 2),
        (13, 11, 3),
        (14, 2, 1),
    ];
    put(&mut plane, small, 0, 7);
    put(&mut plane, small, SIDE, 7);
    let end = (quarters + 1) * SIDE;
    let mut left = -SIDE;
    while left < end {
        if left != 0 {
            for thing in [2usize, 2, 3, 3, 4, 4, 5, 5, 6, 6] {
                let stage = discs
                    .get(thing)
                    .ok_or_else(|| format!("bubbles: missing disc {thing}"))?;
                let half = size(stage);
                for _ in 0..600 {
                    let x = left + rng.randrange(0, SIDE)?;
                    let y = rng.randint(half, SIDE - 1 - half)?;
                    let own = (x, y, half);
                    let inside = x + half <= 0 || x - half >= SIDE;
                    if inside
                        && x - half >= plane.first
                        && x + half <= plane.end
                        && there.iter().all(|other| apart(own, *other, 0.4))
                    {
                        there.push(own);
                        put(&mut plane, stage, x, y);
                        break;
                    }
                }
            }
        }
        left += SIDE;
    }
    Ok(vec![plane.quarters()])
}

const THIN: &[Strand] = &[
    Strand {
        end: (0, -1),
        tiles: &[(-1, -1, 0x00), (0, -1, 0x02)],
    },
    Strand {
        end: (0, -1),
        tiles: &[(-1, -1, 0x04), (0, -1, 0x06)],
    },
    Strand {
        end: (1, -1),
        tiles: &[(0, -1, 0x0A)],
    },
    Strand {
        end: (1, -1),
        tiles: &[(0, -1, 0x28)],
    },
    Strand {
        end: (1, -1),
        tiles: &[(0, -1, 0x2A)],
    },
    Strand {
        end: (1, 0),
        tiles: &[(0, -1, 0x0C), (0, 0, 0x2C)],
    },
    Strand {
        end: (1, 0),
        tiles: &[(0, -1, 0x0E), (0, 0, 0x2E)],
    },
    Strand {
        end: (1, -2),
        tiles: &[(0, -2, 0x20), (0, -1, 0x40)],
    },
    Strand {
        end: (2, -1),
        tiles: &[(0, -1, 0x24), (1, -1, 0x26)],
    },
];

const THICK: &[Strand] = &[
    Strand {
        end: (1, -2),
        tiles: &[
            (-1, -2, 0x60),
            (0, -2, 0x62),
            (-1, -1, 0x80),
            (0, -1, 0x82),
        ],
    },
    Strand {
        end: (2, -2),
        tiles: &[(1, -2, 0x6A), (0, -1, 0x88), (1, -1, 0x8A)],
    },
    Strand {
        end: (2, -2),
        tiles: &[
            (0, -2, 0x6C),
            (1, -2, 0x6E),
            (0, -1, 0x8C),
            (1, -1, 0x8E),
        ],
    },
    Strand {
        end: (1, -2),
        tiles: &[(0, -2, 0xA0), (1, -2, 0xA2), (0, -1, 0xC0)],
    },
    Strand {
        end: (2, -2),
        tiles: &[
            (0, -2, 0xA4),
            (1, -2, 0xA6),
            (0, -1, 0xC4),
            (1, -1, 0xC6),
        ],
    },
    Strand {
        end: (2, -1),
        tiles: &[
            (0, -2, 0xA8),
            (1, -2, 0xAA),
            (0, -1, 0xC8),
            (1, -1, 0xCA),
        ],
    },
    Strand {
        end: (2, -1),
        tiles: &[(0, -1, 0xAC), (1, -1, 0xAE), (0, 0, 0xCC)],
    },
];

const SHORT: &[Strand] = &[
    Strand {
        end: (1, -1),
        tiles: &[(0, -1, 0x08)],
    },
    Strand {
        end: (1, -1),
        tiles: &[(0, -1, 0x22)],
    },
];

fn concatenate(parts: &[&[Strand]]) -> Vec<Strand> {
    let length = parts.iter().map(|part| part.len()).sum();
    let mut out = Vec::with_capacity(length);
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

fn thin_thick() -> Vec<Strand> {
    concatenate(&[THIN, THICK])
}

fn every_way(strands: &[Strand]) -> Vec<Way> {
    let mut out = Vec::with_capacity(strands.len() * 8);
    for strand in strands {
        for across in 0..=1u8 {
            for down in 0..=1u8 {
                let mut turned = Vec::with_capacity(strand.tiles.len());
                for &(x, y, tile) in strand.tiles {
                    let tx = if across != 0 { -1 - x } else { x };
                    let ty = if down != 0 { -1 - y } else { y };
                    turned.push((tx, ty, art(tile, across, down)));
                }
                let ex = if across != 0 {
                    -strand.end.0
                } else {
                    strand.end.0
                };
                let ey = if down != 0 {
                    -strand.end.1
                } else {
                    strand.end.1
                };
                out.push(((ex, ey), turned.clone()));
                let reverse = turned
                    .iter()
                    .map(|&(x, y, cell)| (x - ex, y - ey, cell))
                    .collect();
                out.push(((-ex, -ey), reverse));
            }
        }
    }
    out
}

fn cells_contains(cells: &[(Coord, Cell)], x: i32, y: i32) -> bool {
    cells.iter().any(|((cx, cy), _)| *cx == x && *cy == y)
}

fn cells_update(cells: &mut Vec<(Coord, Cell)>, x: i32, y: i32, cell: Cell) {
    if let Some((_, existing)) = cells.iter_mut().find(|((cx, cy), _)| *cx == x && *cy == y) {
        *existing = cell;
    } else {
        cells.push(((x, y), cell));
    }
}

struct Choice {
    step: (i32, i32),
    corner: (i32, i32),
    cells: Vec<(i32, i32, Cell)>,
}

struct WalkResult {
    corners: Vec<(i32, i32)>,
    cells: OrderedCells,
}

struct Bolts {
    plane: Plane,
    ways: Vec<Way>,
    round_down: bool,
    nodes: BTreeMap<Coord, i32>,
    open: Vec<(i32, i32, i32)>,
}

impl Bolts {
    fn new(
        picture: &[Vec<Cell>],
        strands: &[Strand],
        first: i32,
        end: i32,
        round_down: bool,
    ) -> Self {
        let plane = Plane::new(picture, first, end);
        let ways = every_way(strands);
        let all = concatenate(&[THIN, THICK, SHORT]);
        let whole = every_way(&all);
        let mut bolts = Self {
            plane,
            ways,
            round_down,
            nodes: BTreeMap::new(),
            open: Vec::new(),
        };
        let keys: Vec<(i32, i32)> = bolts.plane.cells.keys().copied().collect();
        for (x, y) in keys {
            if x != 0 && x != SIDE - 1 {
                continue;
            }
            let out = if x == 0 { -1 } else { 1 };
            let current = match bolts.plane.cells.get(&(x, y)) {
                Some(cell) => *cell,
                None => continue,
            };
            for ((ex, ey), tiles) in &whole {
                let ex = *ex;
                let ey = *ey;
                for &(tx, ty, cell) in tiles {
                    if cell != current {
                        continue;
                    }
                    let ox = x - tx;
                    let oy = y - ty;
                    let own: Vec<(i32, i32, Cell)> = tiles
                        .iter()
                        .map(|&(dx, dy, c)| (ox + dx, oy + dy, c))
                        .collect();
                    let matches = own.iter().all(|&(cx, cy, c)| {
                        if (0..SIDE).contains(&cx) && (0..SIDE).contains(&cy) {
                            bolts.plane.cells.get(&(cx, cy)).copied() == Some(c)
                        } else {
                            true
                        }
                    });
                    if !matches {
                        continue;
                    }
                    for &(cx, cy, c) in &own {
                        if bolts.plane.beside(cx) && (0..SIDE).contains(&cy) {
                            bolts.plane.cells.insert((cx, cy), c);
                        }
                    }
                    let edge = if out < 0 { 0 } else { SIDE };
                    if (ex + ox - edge) * out >= 0 {
                        bolts.start(ex + ox, ey + oy, out);
                    }
                }
            }
        }
        let unique: BTreeSet<(i32, i32, i32)> = bolts.open.drain(..).collect();
        bolts.open = unique.into_iter().collect();
        bolts
    }

    fn start(&mut self, x: i32, y: i32, out: i32) {
        self.nodes.entry((x, y)).or_insert(out);
        if (0 < y && y < SIDE) || self.round_down {
            self.open.push((x, y, out));
        }
    }

    fn free(&self, x: i32, y: i32) -> bool {
        let y = if self.round_down {
            y.rem_euclid(SIDE)
        } else {
            y
        };
        !self.plane.cells.contains_key(&(x, y))
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        start: (i32, i32),
        goal: (i32, i32),
        out: i32,
        most: usize,
        joins: bool,
        ends: bool,
        loose: f64,
        rng: &mut PythonRandom,
    ) -> CResult<Option<WalkResult>> {
        let mut x = start.0;
        let mut y = start.1;
        let mut cells: OrderedCells = Vec::new();
        let mut corners = vec![start];
        let mut last: Option<(i32, i32)> = None;
        let (left, right) = if out < 0 {
            (self.plane.first, 0)
        } else {
            (SIDE, self.plane.end)
        };
        for _ in 0..most {
            let mut choices: Vec<Choice> = Vec::new();
            let mut weights: Vec<f64> = Vec::new();
            for ((ex, ey), tiles) in &self.ways {
                let ex = *ex;
                let ey = *ey;
                let nx = x + ex;
                let ny = y + ey;
                if !(left <= nx && nx <= right) || corners.contains(&(nx, ny)) {
                    continue;
                }
                if !self.round_down && !(0..=SIDE).contains(&ny) {
                    continue;
                }
                let own: Vec<(i32, i32, Cell)> = tiles
                    .iter()
                    .map(|&(tx, ty, cell)| (x + tx, y + ty, cell))
                    .collect();
                let invalid = own.iter().any(|&(cx, cy, _)| {
                    !(left <= cx && cx < right)
                        || cells_contains(&cells, cx, cy)
                        || !self.free(cx, cy)
                        || (!self.round_down && !(0..SIDE).contains(&cy))
                });
                if invalid {
                    continue;
                }
                let length = (f64::from(ex * ex + ey * ey)).powf(0.5);
                let gx = goal.0 - x;
                let gy = goal.1 - y;
                let far = {
                    let value = (f64::from(gx * gx + gy * gy)).powf(0.5);
                    if value == 0.0 { 1.0 } else { value }
                };
                let toward = (f64::from(ex * gx + ey * gy) / length) / far;
                let along = match last {
                    None => 0.0,
                    Some((lx, ly)) => {
                        let last_len = (f64::from(lx * lx + ly * ly)).powf(0.5);
                        (f64::from(ex * lx + ey * ly) / length) / last_len
                    }
                };
                if along < -0.1 {
                    continue;
                }
                choices.push(Choice {
                    step: (ex, ey),
                    corner: (nx, ny),
                    cells: own,
                });
                let base = 2.718_f64.powf((toward * 2.2 + along) / loose);
                let factor = if ex == 0 || ey == 0 { 0.35 } else { 1.0 };
                weights.push(base * factor);
            }
            if choices.is_empty() {
                return Ok(None);
            }
            let index = rng.choices_weighted(&weights)?;
            let chosen = choices
                .into_iter()
                .nth(index)
                .ok_or_else(|| "choice index out of range".to_owned())?;
            last = Some(chosen.step);
            x = chosen.corner.0;
            y = chosen.corner.1;
            for (cx, cy, cell) in chosen.cells {
                cells_update(&mut cells, cx, cy, cell);
            }
            corners.push((x, y));
            let at_boundary_x = (x == left || x == right) && x != 0 && x != SIDE;
            if at_boundary_x || (!self.round_down && (y == 0 || y == SIDE)) {
                return Ok(Some(WalkResult { corners, cells }));
            }
            if joins {
                let ny = if self.round_down {
                    y.rem_euclid(SIDE)
                } else {
                    y
                };
                if self.nodes.get(&(x, ny)) == Some(&out) {
                    return Ok(Some(WalkResult { corners, cells }));
                }
            }
        }
        if ends {
            Ok(Some(WalkResult { corners, cells }))
        } else {
            Ok(None)
        }
    }

    fn crowded(&self, cells: &OrderedCells, ends: (Coord, Coord)) -> usize {
        let mut count = 0usize;
        for &((x, y), _) in cells {
            if [ends.0, ends.1]
                .iter()
                .any(|&(ex, ey)| (x - ex).abs() + (y - ey).abs() < 3)
            {
                continue;
            }
            let mut next_to = false;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let cx = x + dx;
                    let cy = y + dy;
                    if !self.free(cx, cy) && !cells_contains(cells, cx, cy) {
                        next_to = true;
                    }
                }
            }
            if next_to {
                count += 1;
            }
        }
        count
    }

    fn take(&mut self, corners: &[(i32, i32)], cells: &OrderedCells, out: i32) {
        for &((x, y), cell) in cells {
            let y = if self.round_down {
                y.rem_euclid(SIDE)
            } else {
                y
            };
            self.plane.cells.insert((x, y), cell);
        }
        for &(x, y) in corners {
            let y = if self.round_down {
                y.rem_euclid(SIDE)
            } else {
                y
            };
            self.nodes.insert((x, y), out);
        }
    }

    /// How much of a side is not empty.
    fn share(&self, out: i32) -> f64 {
        let (start, stop) = if out < 0 {
            (self.plane.first, 0)
        } else {
            (SIDE, self.plane.end)
        };
        if stop <= start {
            return 0.0;
        }
        let columns = (stop - start) as usize;
        let mut count = 0usize;
        let mut x = start;
        while x < stop {
            for y in 0..SIDE {
                if self.plane.cells.contains_key(&(x, y)) {
                    count += 1;
                }
            }
            x += 1;
        }
        count as f64 / (columns * SIDE as usize) as f64
    }

    /// What leaves the picture goes on: to the end of the side, or for a few
    /// strands.
    fn go_on(
        &mut self,
        rng: &mut PythonRandom,
        most: usize,
        ends: bool,
        reach: i32,
    ) -> CResult<()> {
        for (x, y, out) in self.open.clone() {
            for _ in 0..300 {
                let goal_y = y + rng.randint(-9, 9)?;
                let goal_y = if self.round_down {
                    goal_y
                } else {
                    goal_y.clamp(-2, SIDE + 2)
                };
                let goal = (x + out * reach, goal_y);
                let way = self.walk((x, y), goal, out, most, true, ends, 0.8, rng)?;
                if let Some(way) = way
                    && way.corners.len() > 2
                {
                    self.take(&way.corners, &way.cells, out);
                    break;
                }
            }
        }
        Ok(())
    }

    /// More bolts between those that are there, until so much of each side
    /// is filled.
    fn net(&mut self, share: f64, rng: &mut PythonRandom) -> CResult<()> {
        for out in [-1, 1] {
            let (left, right) = if out < 0 {
                (self.plane.first, 0)
            } else {
                (SIDE, self.plane.end)
            };
            let mut tries = 0usize;
            while self.share(out) < share && tries < 900 {
                tries += 1;
                let own: Vec<(i32, i32)> = self
                    .nodes
                    .iter()
                    .filter(|((cx, _), side)| **side == out && left < *cx && *cx < right)
                    .map(|(corner, _)| *corner)
                    .collect();
                let start = if !own.is_empty() && (!tries.is_multiple_of(3) || self.round_down) {
                    let index = rng.choice_index(own.len())?;
                    *own.get(index)
                        .ok_or_else(|| "bolt start index out of range".to_owned())?
                } else {
                    let x = rng.randrange(left + 1, right)?;
                    let y = if rng.choice_index(2)? == 0 { 0 } else { SIDE };
                    (x, y)
                };
                let goal = if !own.is_empty() && (!tries.is_multiple_of(2) || self.round_down) {
                    let index = rng.choice_index(own.len())?;
                    *own.get(index)
                        .ok_or_else(|| "bolt goal index out of range".to_owned())?
                } else {
                    let x = rng.randrange(left, right)?;
                    let y = if rng.choice_index(2)? == 0 { -1 } else { SIDE + 1 };
                    (x, y)
                };
                if (goal.0 - start.0).abs() + (goal.1 - start.1).abs() < 6 {
                    continue;
                }
                let Some(way) = self.walk(start, goal, out, 40, true, false, 0.8, rng)? else {
                    continue;
                };
                if way.corners.len() < 5 {
                    continue;
                }
                let first = *way
                    .corners
                    .first()
                    .ok_or_else(|| "empty bolt way".to_owned())?;
                let last = *way
                    .corners
                    .last()
                    .ok_or_else(|| "empty bolt way".to_owned())?;
                if self.crowded(&way.cells, (first, last)) > tries / 400 {
                    continue;
                }
                if (first.0 - last.0).abs() + (first.1 - last.1).abs() < 6 {
                    continue;
                }
                self.take(&way.corners, &way.cells, out);
            }
        }
        Ok(())
    }
}

fn filled(pictures: &[Picture]) -> f64 {
    let count = pictures
        .iter()
        .flat_map(|picture| picture.iter())
        .flat_map(|row| row.iter())
        .filter(|cell| **cell != EMPTY)
        .count();
    count as f64 / pictures.len() as f64 / f64::from(SIDE * SIDE)
}

#[allow(clippy::too_many_arguments)]
fn nets(
    pictures: &[Picture],
    rng: &mut PythonRandom,
    strands: &[Strand],
    quarters: i32,
    round_down: bool,
    share: Option<f64>,
) -> CResult<Vec<Vec<Picture>>> {
    let mut sides = Vec::with_capacity(pictures.len());
    for picture in pictures {
        let mut bolts = Bolts::new(picture, strands, -SIDE, (quarters + 1) * SIDE, round_down);
        bolts.go_on(rng, 60, false, SIDE)?;
        let want = share.unwrap_or_else(|| filled(std::slice::from_ref(picture)));
        bolts.net(want, rng)?;
        sides.push(bolts.plane.quarters());
    }
    Ok(sides)
}

fn strands_between(
    corners: &[(i32, i32)],
    cells: &OrderedCells,
    first: usize,
    end: usize,
) -> CResult<OrderedCells> {
    let strands = thin_thick();
    let ways = every_way(&strands);
    let mut out: OrderedCells = Vec::new();
    let mut at = 0usize;
    for (n, pair) in corners.windows(2).enumerate() {
        let one = pair[0];
        let other = pair[1];
        let step = (other.0 - one.0, other.1 - one.1);
        for (way_step, tiles) in &ways {
            let count = tiles.len();
            if *way_step == step {
                let expected: Vec<(Coord, Cell)> = tiles
                    .iter()
                    .map(|&(x, y, cell)| ((one.0 + x, one.1 + y), cell))
                    .collect();
                let slice = cells.get(at..at.saturating_add(count));
                if slice == Some(expected.as_slice()) {
                    if first <= n
                        && n < end
                        && let Some(selected) = cells.get(at..at + count)
                    {
                        for &(position, cell) in selected {
                            cells_update(&mut out, position.0, position.1, cell);
                        }
                    }
                    at += count;
                    break;
                }
            }
        }
    }
    Ok(out)
}

fn running(
    pictures: &[Picture],
    rng: &mut PythonRandom,
    turns: &[(usize, usize)],
) -> CResult<Vec<Vec<Picture>>> {
    let mut sides: Vec<Option<Vec<Picture>>> = (0..pictures.len()).map(|_| None).collect();
    for &(first, end) in turns {
        let mut ways: Vec<RunningWay> = Vec::new();
        for out in [-1, 1] {
            let empty = vec![vec![EMPTY; SIDE as usize]; SIDE as usize];
            let strands = thin_thick();
            let mut own = Bolts::new(&empty, &strands, -SIDE, 2 * SIDE, false);
            let left = if out < 0 {
                own.plane.first
            } else {
                SIDE
            };
            for start in [0usize, 2, 4, 6] {
                for _ in 0..300 {
                    let bx = left + rng.randrange(3, SIDE - 3)?;
                    let by = rng.randrange(2, SIDE - 2)?;
                    let begin = (bx, by);
                    let gx = left + rng.randrange(0, SIDE)?;
                    let gy = if rng.choice_index(2)? == 0 {
                        -3
                    } else {
                        SIDE + 3
                    };
                    let goal = (gx, gy);
                    let way = own.walk(begin, goal, out, 30, false, false, 1.0, rng)?;
                    if let Some(way) = way
                        && way.corners.len() >= 7
                    {
                        own.take(&way.corners, &way.cells, out);
                        ways.push((first + start, way.corners, way.cells));
                        break;
                    }
                }
            }
        }
        for n in first..end {
            let picture = pictures
                .get(n)
                .ok_or_else(|| format!("running: no picture {n}"))?;
            let strands = thin_thick();
            let mut bolts = Bolts::new(picture, &strands, -SIDE, 2 * SIDE, false);
            bolts.go_on(rng, 3, true, SIDE)?;
            for (start, corners, cells) in &ways {
                let steps = corners
                    .len()
                    .checked_sub(1)
                    .ok_or_else(|| "running: empty way".to_owned())?;
                let head = (n as i64 - *start as i64) * 2 + 1;
                let tail = head - 4;
                if head <= 0 || tail >= steps as i64 {
                    continue;
                }
                let first_index = usize::try_from(tail.max(0)).map_err(|_| "bad tail")?;
                let end_index = usize::try_from(head)
                    .map_err(|_| "bad head")?
                    .min(steps);
                let own = strands_between(corners, cells, first_index, end_index)?;
                if own
                    .iter()
                    .all(|&((x, y), _)| bolts.free(x, y))
                {
                    for &((x, y), cell) in &own {
                        bolts.plane.cells.insert((x, y), cell);
                    }
                }
            }
            let slot = sides
                .get_mut(n)
                .ok_or_else(|| format!("running: no side slot {n}"))?;
            *slot = Some(bolts.plane.quarters());
        }
    }
    sides
        .into_iter()
        .map(|side| side.ok_or_else(|| "running: side picture missing".to_owned()))
        .collect()
}

fn discs(pictures: &[Picture], rng: &mut PythonRandom) -> CResult<Vec<Vec<Picture>>> {
    let discs = discs_data();
    let known = [(2usize, 12, 12), (5, 2, 14), (6, 13, 0)];
    let births_first = [
        (1usize, 9),
        (2, 3),
        (4, 12),
        (5, 5),
        (7, 10),
        (9, 3),
    ];
    let births_second = [
        (0usize, 11),
        (3, 5),
        (4, 8),
        (6, 12),
        (8, 4),
        (10, 10),
    ];
    let sides = changing(
        pictures,
        rng,
        &discs,
        &known,
        (&births_first, &births_second),
        0.9,
    )?;
    let mut out = Vec::with_capacity(pictures.len());
    for (picture, own) in pictures.iter().zip(sides) {
        let uniform = !picture.is_empty()
            && picture.iter().all(|row| row == &picture[0])
            && picture
                .first()
                .and_then(|row| row.first())
                .is_some_and(|first| *first != EMPTY);
        if uniform {
            out.push(vec![picture.clone(), picture.clone()]);
        } else {
            out.push(own);
        }
    }
    Ok(out)
}

fn lumps(pictures: &[Picture], rng: &mut PythonRandom) -> CResult<Vec<Vec<Picture>>> {
    let lumps = lumps_data();
    let (whole, cut) = lump_births(pictures, &lumps)?;
    let mut births = Vec::with_capacity(whole.len() + cut.len());
    for &(birth, _, y) in whole.iter().chain(cut.iter()) {
        births.push((birth, y));
    }
    let births_second = births.clone();
    changing(
        pictures,
        rng,
        &lumps,
        &cut,
        (&births, &births_second),
        0.42,
    )
}

fn bolts_all_over(pictures: &[Picture], rng: &mut PythonRandom) -> CResult<Vec<Vec<Picture>>> {
    let first_part = pictures.get(..20).unwrap_or(pictures);
    let mut sides = running(first_part, rng, &[(0, 10), (10, 20)])?;
    let rest = pictures.get(20..).unwrap_or(&[]);
    sides.extend(nets(rest, rng, THIN, 1, false, None)?);
    Ok(sides)
}

/// The effect's side pictures, those of one picture after those of another,
/// from the left.
pub fn sides_of(effect: usize, data: &[u8], seed: Option<u32>) -> CResult<Vec<Vec<Picture>>> {
    let chosen = if effect == 0x66 { 2 } else { 1 };
    let seed = seed.filter(|value| *value != 0).unwrap_or(chosen);
    let mut rng = PythonRandom::new(seed);
    if !matches!(
        effect,
        0x00 | 0x66
            | 0x02
            | 0x3E
            | 0x23
            | 0x29
            | 0x3D
            | 0x22
            | 0x48
            | 0x1C
            | 0x3F
            | 0x77
            | 0x2B
            | 0x3A
            | 0x70
    ) {
        return Ok(Vec::new());
    }
    let pictures = unpacked(data)?;
    match effect {
        0x00 | 0x66 => discs(&pictures, &mut rng),
        0x02 | 0x3E => nets(&pictures, &mut rng, THIN, 1, false, None),
        0x23 => nets(&pictures, &mut rng, THICK, 1, false, Some(0.0)),
        0x29 => nets(&pictures, &mut rng, THIN, 1, true, None),
        0x3D => nets(&pictures, &mut rng, THIN, 4, false, None),
        0x22 | 0x48 => bolts_all_over(&pictures, &mut rng),
        0x1C | 0x3F | 0x77 => lumps(&pictures, &mut rng),
        0x2B | 0x3A | 0x70 => bubbles(&pictures, &mut rng, 3),
        _ => Ok(Vec::new()),
    }
}

pub fn side_blocks(maps: &[Vec<u8>]) -> CResult<Vec<Vec<u8>>> {
    let mut out = Vec::with_capacity(maps.len());
    for (effect, data) in maps.iter().enumerate() {
        let sides = sides_of(effect, data, None)?;
        let mut block = Vec::new();
        for own in sides {
            for picture in own {
                block.extend_from_slice(&packed(&picture));
            }
        }
        out.push(block);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_picture() -> Picture {
        let mut picture = vec![vec![EMPTY; SIDE as usize]; SIDE as usize];
        picture[4][3] = Cell {
            tile: 0x1234,
            palette: 5,
            priority: 1,
            across: 1,
            down: 0,
        };
        picture[0][0] = Cell {
            tile: 0xEE,
            palette: 9,
            priority: 9,
            across: 1,
            down: 1,
        };
        picture
    }

    #[test]
    fn python_random_matches_seed_one() {
        let mut rng = PythonRandom::new(1);
        let value = rng.random();
        assert!((value - 0.134_364_244_112_401_22).abs() < 1e-15);
    }

    #[test]
    fn packed_and_unpacked_round_trip_and_normalise_empty_tile() {
        let picture = sample_picture();
        let data = packed(&picture);
        assert_eq!(data.len(), 1536);
        let back = unpacked(&data).expect("unpacked");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0][4][3], picture[4][3]);
        assert_eq!(back[0][0][0], EMPTY);
        assert_eq!(back[0][4][4], EMPTY);
    }

    #[test]
    fn side_blocks_are_deterministic_for_synthetic_pictures() {
        let picture = sample_picture();
        let data = packed(&picture);
        let mut discs_map = Vec::with_capacity(10 * data.len());
        for _ in 0..10 {
            discs_map.extend_from_slice(&data);
        }
        let maps = vec![discs_map, Vec::new(), data.clone()];
        let one = side_blocks(&maps).expect("side blocks");
        let two = side_blocks(&maps).expect("side blocks again");
        assert_eq!(one, two);
        assert_eq!(one.len(), 3);
        assert_eq!(one[0].len(), 10 * 2 * 1536);
        assert!(one[1].is_empty());
        assert_eq!(one[2].len(), 2 * 1536);
    }
}

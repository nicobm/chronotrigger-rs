//! `field_side_sky.py`: the night sky beside Guardia's prison bridge and Magus' tower.

use std::collections::HashSet;

use crate::convert::cpython_random::PyRandom;
use crate::convert::field_side_noise::{dot_number, lead, rough};
use crate::convert::pymath::{clamp, pymod, pyround, pyround_i32};

const WIDE: i32 = 256;
const NIGHT: i32 = 47;
const FIRST_CLOUD: i32 = 33;
const BRIGHTEST: i32 = 45;
const STEPS: i32 = BRIGHTEST - FIRST_CLOUD + 1;
const CLOUDS_END: i32 = 92;
const HILLS: [(i32, f64, f64, f64, f64); 8] = [
    (43, 103.0, 5.0, 60.0, 0.45),
    (42, 111.0, 3.4, 30.0, 0.6),
    (40, 114.5, 2.2, 17.0, 0.6),
    (39, 116.0, 1.8, 14.0, 0.6),
    (37, 118.4, 1.0, 12.0, 0.5),
    (35, 119.4, 0.7, 30.0, 0.5),
    (34, 122.0, 2.5, 90.0, 0.3),
    (33, 131.0, 7.0, 120.0, 0.25),
];
const RIDGES: [(f64, f64, f64, f64); 2] = [
    (138.0, 17.0, 70.0, 70.0),
    (161.0, 15.0, 42.0, 55.0),
];
const GROUND: i32 = 70;
const CUT: i32 = 10;
const BLACK: i32 = 79;

pub struct NightSky<'a> {
    picture: &'a [Vec<i32>],
    colours: &'a [i32],
    least_line: fn(&[Vec<Option<i32>>]) -> Vec<i32>,
    apart: fn(i32, i32) -> i64,
    sky: HashSet<i32>,
    ridge: Vec<i32>,
    wide: i32,
    shape: i64,
    far: Vec<i32>,
    at: Vec<i32>,
    nearest: usize,
}

impl<'a> NightSky<'a> {
    pub fn new(
        picture: &'a [Vec<i32>],
        colours: &'a [i32],
        least_line: fn(&[Vec<Option<i32>>]) -> Vec<i32>,
        apart: fn(i32, i32) -> i64,
    ) -> Self {
        let mut sky = HashSet::new();
        for dot in (FIRST_CLOUD..=BRIGHTEST).chain([49, 50, 61, 62]) {
            if let Some(colour) = colours.get(dot as usize) {
                sky.insert(*colour);
            }
        }
        let mut result = Self {
            picture,
            colours,
            least_line,
            apart,
            sky,
            ridge: Vec::new(),
            wide: 0,
            shape: 0,
            far: Vec::new(),
            at: Vec::new(),
            nearest: 0,
        };
        result.ridge = (0..WIDE).map(|x| result.ridge_at(x)).collect();
        result
    }

    fn ridge_at(&self, x: i32) -> i32 {
        for y in CLOUDS_END..250 {
            let mut clear = true;
            for n in 0..3 {
                let dot = self.picture[(y + n) as usize][x as usize];
                let colour = self.colours.get(dot as usize).copied().unwrap_or(0);
                if self.sky.contains(&colour) {
                    clear = false;
                    break;
                }
            }
            if clear {
                return y;
            }
        }
        250
    }

    pub fn beside(&mut self, on_left: bool, wide: i32, shape: i64) -> Vec<Vec<i32>> {
        let edge = if on_left { 0 } else { WIDE - 1 };
        self.wide = wide;
        self.shape = shape;
        self.far = (0..wide)
            .map(|n| if on_left { wide - 1 - n } else { n })
            .collect();
        self.at = (0..wide)
            .map(|n| if on_left { n - wide } else { WIDE + n })
            .collect();
        self.nearest = if on_left { (wide - 1) as usize } else { 0 };
        let mut rows = self.clouds(edge);
        rows.extend(std::iter::repeat_n(
            vec![BRIGHTEST; wide as usize],
            (WIDE - CLOUDS_END) as usize,
        ));
        self.hills(&mut rows, edge);
        for (number, &(row, high, wide_ridge, over)) in RIDGES.iter().enumerate() {
            self.land(&mut rows, edge, number, row, high, wide_ridge, over);
        }
        rows
    }

    fn clouds(&self, edge: i32) -> Vec<Vec<i32>> {
        let shape = self.shape;
        let wide = self.wide;
        let mut bright = vec![vec![0.0f64; wide as usize]; CLOUDS_END as usize];
        for (n, x) in self.at.iter().enumerate() {
            let line = 79.0 + 13.0 * rough(shape, f64::from(*x) / 75.0, 0.0, 2, 0.55);
            for y in 0..CLOUDS_END {
                let high = (f64::from(y) - line) / 9.0
                    + 1.9
                        * rough(
                            shape + 10,
                            f64::from(*x) / 24.0,
                            f64::from(y) / 13.0,
                            5,
                            0.62,
                        )
                        * (0.25f64).max((1.4 - (f64::from(y) - line).abs() / 26.0).min(1.0));
                let mut value = (high + 1.1) * 7.0;
                let shade = rough(
                    shape + 30,
                    f64::from(*x) / 30.0,
                    f64::from(y) / 9.0,
                    4,
                    0.6,
                ) - 0.12;
                if high > 0.6 {
                    value = if shade > 0.0 {
                        f64::from(STEPS).min(
                            f64::from(STEPS)
                                - 11.0
                                    * shade
                                    * (0.0f64).max(((90.0 - f64::from(y)) / 9.0).min(1.0)),
                        )
                    } else {
                        f64::from(STEPS)
                    };
                }
                value = value.clamp(0.0, f64::from(STEPS));
                bright[y as usize][n] = value
                    + (f64::from(STEPS) - value)
                        * (0.0f64).max(((f64::from(y) - 78.0) / 12.0).min(1.0));
            }
        }
        let mut gaps = Vec::with_capacity(CLOUDS_END as usize);
        for y in 0..CLOUDS_END {
            let dot = self.picture[y as usize][edge as usize];
            let source = if dot == NIGHT {
                0.0
            } else {
                f64::from((dot - FIRST_CLOUD + 1).max(0))
            };
            gaps.push(source - bright[y as usize][self.nearest]);
        }
        let mut rows = Vec::with_capacity(CLOUDS_END as usize);
        for y in 0..CLOUDS_END {
            let mut row = Vec::with_capacity(wide as usize);
            for (n, far) in self.far.iter().enumerate() {
                let around = far / 5;
                let mut near = Vec::new();
                let mut k = -around;
                while k <= around {
                    let index = (y + k).clamp(0, CLOUDS_END - 1);
                    near.push(gaps[index as usize]);
                    k += 1;
                }
                let much = lead(
                    f64::from(*far)
                        + (9.0
                            * rough(
                                shape + 70,
                                n as f64 / 9.0,
                                f64::from(y) / 5.0,
                                3,
                                0.55,
                            )
                            + 3.0)
                            * (f64::from(*far) / 6.0).min(1.0),
                    40.0,
                );
                let value = pyround(
                    bright[y as usize][n]
                        + much * near.iter().sum::<f64>() / near.len() as f64,
                )
                .clamp(0, i64::from(STEPS)) as i32;
                row.push(if value != 0 {
                    FIRST_CLOUD - 1 + value
                } else {
                    NIGHT
                });
            }
            rows.push(row);
        }
        rows
    }

    fn hills(&self, rows: &mut [Vec<i32>], edge: i32) {
        for (number, &(colour, row, high, wide, much)) in HILLS.iter().enumerate() {
            let mut there = row;
            for y in CLOUDS_END + 2..150 {
                if self.picture[y as usize][edge as usize] <= colour {
                    there = f64::from(y);
                    break;
                }
            }
            let line: Vec<f64> = self
                .at
                .iter()
                .map(|x| {
                    row + high
                        * 1.6
                        * rough(
                            self.shape + 50 + number as i64 * 7,
                            f64::from(*x) / wide,
                            0.0,
                            5,
                            much,
                        )
                })
                .collect();
            let gap = there - line[self.nearest];
            for (n, far) in self.far.iter().enumerate() {
                let first = line[n] + gap * lead(f64::from(*far), 40.0);
                for y in CLOUDS_END + 2..WIDE {
                    let shift = if number == 0 && ((y as usize + n) & 1) != 0 {
                        0.5
                    } else {
                        0.0
                    };
                    if f64::from(y) >= first + shift {
                        rows[y as usize][n] = rows[y as usize][n].min(colour);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn land(
        &self,
        rows: &mut [Vec<i32>],
        edge: i32,
        number: usize,
        row: f64,
        high: f64,
        wide: f64,
        over: f64,
    ) {
        let shape = self.shape;
        let line: Vec<f64> = self
            .at
            .iter()
            .map(|x| {
                row + high
                    * 1.7
                    * rough(
                        shape + 90 + number as i64 * 9,
                        f64::from(*x) / wide,
                        0.0,
                        6,
                        0.5,
                    )
            })
            .collect();
        let gap = f64::from(self.ridge[edge as usize]) - line[self.nearest];
        let mut chance = PyRandom::new(shape * 7 + number as i64);
        let ground = self.ground(&mut chance);
        for (n, (x, far)) in self.at.iter().zip(self.far.iter()).enumerate() {
            let first = pyround_i32(
                line[n]
                    + if number == 0 {
                        gap * lead(f64::from(*far), over)
                    } else {
                        26.0 * lead(f64::from(*far), 40.0)
                    },
            );
            let mut deep = 24.0
                + 20.0
                    * rough(
                        shape + 110 + number as i64,
                        f64::from(*x) / 23.0,
                        0.0,
                        3,
                        0.6,
                    );
            deep = deep * (f64::from(*far) / 60.0).min(1.0) - 12.0 * lead(f64::from(*far), 50.0);
            for y in first.max(CLOUDS_END)..WIDE {
                let under = y - first;
                let dark = (f64::from(under) - deep) / 16.0
                    + 0.35
                        * rough(
                            shape + 120 + number as i64,
                            f64::from(*x) / 3.0,
                            f64::from(y) / 3.0,
                            2,
                            0.55,
                        );
                let seen = under < GROUND
                    && dark
                        < dot_number(shape + 130, f64::from(*x) as i64, i64::from(y)) * 0.25 + 0.25;
                rows[y as usize][n] = if seen {
                    ground[under as usize][n]
                } else {
                    BLACK
                };
            }
        }
    }

    fn ground(&self, chance: &mut PyRandom) -> Vec<Vec<i32>> {
        let dot = |x: i32, under: i32| -> i32 {
            if (0..WIDE).contains(&x) {
                let y = (self.ridge[x as usize] + under).min(250);
                self.picture[y as usize][x as usize]
            } else {
                BLACK
            }
        };
        let mut rows = vec![vec![BLACK; self.wide as usize]; GROUND as usize];
        let mut first = 0usize;
        let mut before: Option<usize> = None;
        while first < self.wide as usize {
            let many = chance.randrange(36, 64) as usize;
            let source = chance.randrange(130, 254 - many as i64) as usize;
            let end = (first + many).min(self.wide as usize);
            for n in first..end {
                for under in 0..GROUND as usize {
                    rows[under][n] = dot((source + n - first) as i32, under as i32);
                }
            }
            if let Some(previous) = before
                && first + CUT as usize <= self.wide as usize
            {
                let cut = CUT as usize;
                let mut old = vec![vec![0i32; cut]; GROUND as usize];
                for (under, old_row) in old.iter_mut().enumerate() {
                    for n in 0..cut {
                        old_row[n] = dot((previous + n) as i32, under as i32);
                    }
                }
                let mut matrix = Vec::with_capacity(GROUND as usize);
                for under in 0..GROUND as usize {
                    let mut line = Vec::with_capacity(cut);
                    for n in 0..cut {
                        let one = self.colours[old[under][n] as usize];
                        let other = self.colours[rows[under][first + n] as usize];
                        line.push(Some((self.apart)(one, other) as i32));
                    }
                    matrix.push(line);
                }
                let cuts = (self.least_line)(&matrix);
                for under in 0..GROUND as usize {
                    let take = clamp(cuts[under], 0, CUT);
                    for n in 0..take as usize {
                        rows[under][first + n] = old[under][n];
                    }
                }
            }
            first += many;
            before = Some(source + many);
        }
        let _ = pymod(0, 1);
        rows
    }
}

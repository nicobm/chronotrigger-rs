//! `field_side_quilt.py`: laying more of a picture of pieces of itself.

use crate::convert::cpython_random::PyRandom;
use crate::convert::field_side_noise::{dot_number, rough};
use crate::convert::pymath::pymod;

pub type ApartFn<'a> = &'a dyn Fn(i32, i32) -> i64;
pub type LineFn<'a> = &'a dyn Fn(&[Vec<Option<i32>>]) -> Vec<i32>;

#[derive(Clone)]
pub struct Source {
    pub rows: Vec<Vec<i32>>,
    pub first: i32,
    pub end: i32,
    pub lower: i32,
}

#[derive(Clone, Copy)]
pub struct QuiltOpt {
    pub piece: (i32, i32),
    pub cut: i32,
    pub moved: Option<i32>,
    pub tries: usize,
    pub again: i64,
    pub chance: i64,
    pub goes_round: bool,
    pub level: i32,
    pub soft: bool,
}

impl Default for QuiltOpt {
    fn default() -> Self {
        Self {
            piece: (48, 48),
            cut: 16,
            moved: None,
            tries: 70,
            again: 9000,
            chance: 1,
            goes_round: true,
            level: 0,
            soft: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Taken {
    source: Option<usize>,
    from_x: i32,
    from_y: i32,
    at_x: i32,
    at_y: i32,
}

#[derive(Clone, Copy, Default)]
struct Zones {
    left: bool,
    right: bool,
    top: bool,
    foot: bool,
}

impl Zones {
    fn get(&self, side: &str) -> bool {
        match side {
            "left" => self.left,
            "right" => self.right,
            "top" => self.top,
            _ => self.foot,
        }
    }
}

pub struct Quilt<'a> {
    picture: &'a [Vec<i32>],
    apart: ApartFn<'a>,
    line: LineFn<'a>,
    wide: i32,
    high: i32,
    piece: (i32, i32),
    moved: Option<i32>,
    tries: usize,
    again: i64,
    least_cut: i32,
    goes_round: bool,
    level: i32,
    chance: PyRandom,
    sources: Vec<Source>,
    soft: bool,
    pub cost: f64,
    taken: Vec<Taken>,
    first: i32,
    columns: i32,
    rows: Vec<Vec<Option<i32>>>,
    cut: (i32, i32),
}

impl<'a> Quilt<'a> {
    pub fn new(
        picture: &'a [Vec<i32>],
        apart: ApartFn<'a>,
        line: LineFn<'a>,
        sources: Vec<Source>,
        opt: QuiltOpt,
    ) -> Self {
        let wide = picture.first().map_or(0, Vec::len) as i32;
        let high = picture.len() as i32;
        Self {
            picture,
            apart,
            line,
            wide,
            high,
            piece: opt.piece,
            moved: opt.moved,
            tries: opt.tries,
            again: opt.again,
            least_cut: opt.cut,
            goes_round: opt.goes_round,
            level: opt.level,
            chance: PyRandom::new(opt.chance),
            sources,
            soft: opt.soft,
            cost: 0.0,
            taken: Vec::new(),
            first: 0,
            columns: 0,
            rows: Vec::new(),
            cut: (0, 0),
        }
    }

    fn dot(&self, x: i32, y: i32) -> i32 {
        self.picture[pymod(y, self.high) as usize][pymod(x, self.wide) as usize]
    }

    fn places(&self, size: i32, piece: i32, goes_round: bool) -> Vec<i32> {
        let step = piece - self.least_cut;
        if goes_round {
            let many = (size + step - 1).max(0) / step.max(1);
            let many = many.max(1);
            (0..many).map(|n| (size * n).div_euclid(many)).collect()
        } else {
            let many = ((size - self.least_cut + step - 1).max(0) / step.max(1)).max(1);
            (0..many)
                .map(|n| ((size - piece) * n).div_euclid((many - 1).max(1)))
                .collect()
        }
    }

    pub fn lay(
        &mut self,
        first: i32,
        wide: i32,
        joins_left: bool,
        joins_right: bool,
    ) -> Vec<Vec<Option<i32>>> {
        self.first = first;
        self.columns = wide;
        let high = self.high as usize;
        self.rows = vec![vec![None; wide as usize]; high];
        let across = self.places(wide, self.piece.0, false);
        let down = self.places(self.high, self.piece.1, self.goes_round);
        let cut_x = self.piece.0
            - across
                .windows(2)
                .map(|pair| pair[1] - pair[0])
                .min()
                .unwrap_or(self.piece.0 - 1);
        let cut_y = self.piece.1
            - down
                .windows(2)
                .map(|pair| pair[1] - pair[0])
                .min()
                .unwrap_or(self.piece.1 - 1);
        self.cut = (cut_x.max(0), cut_y.max(0));
        let cut = self.cut;
        if joins_left {
            for x in 0..cut.0.min(wide) {
                for y in 0..self.high {
                    self.rows[y as usize][x as usize] = Some(self.dot(first + x, y));
                }
            }
        }
        if joins_right {
            for x in (wide - cut.0).max(0)..wide {
                for y in 0..self.high {
                    self.rows[y as usize][x as usize] = Some(self.dot(first + x, y));
                }
            }
        }
        for y in down {
            if joins_right && !joins_left {
                for x in across.iter().rev() {
                    self.put(*x, y);
                }
            } else {
                for x in &across {
                    self.put(*x, y);
                }
            }
        }
        self.rows.clone()
    }

    fn there(&self, x: i32, y: i32) -> bool {
        if x < 0 || x >= self.columns || (!self.goes_round && (y < 0 || y >= self.high)) {
            return false;
        }
        self.rows[pymod(y, self.high) as usize][x as usize].is_some()
    }

    fn zones(&self, x: i32, y: i32) -> Zones {
        let (pw, ph) = self.piece;
        Zones {
            left: (y + self.cut.1..y + ph - self.cut.1 + 1)
                .step_by(4)
                .any(|at| self.there(x, at)),
            right: (y + self.cut.1..y + ph - self.cut.1 + 1)
                .step_by(4)
                .any(|at| self.there(x + pw - 1, at)),
            top: (x + 4..x + pw).step_by(8).any(|at| self.there(at, y)),
            foot: (x + 4..x + pw)
                .step_by(8)
                .any(|at| self.there(at, y + ph - 1)),
        }
    }

    fn put(&mut self, x: i32, y: i32) {
        let (pw, ph) = self.piece;
        let zones = self.zones(x, y);
        let (cut, foot) = self.cut;
        let mut lies: Vec<(i32, i32)> = Vec::new();
        for m in 0..ph {
            for n in 0..pw {
                if self.there(x + n, y + m)
                    && ((zones.left && n < cut)
                        || (zones.right && n >= pw - cut)
                        || (zones.top && m < foot)
                        || (zones.foot && m >= ph - foot))
                {
                    lies.push((n, m));
                }
            }
        }
        let stride = (lies.len() / 300).max(1);
        let seen: Vec<(i32, i32)> = lies.iter().step_by(stride).copied().collect();
        let mut best: Option<(f64, Option<usize>, i32, i32)> = None;
        let limit = 100 * self.tries;
        for n in 0..limit {
            if n >= self.tries && best.is_some() {
                break;
            }
            let source = if self.sources.is_empty() {
                None
            } else {
                Some(self.chance.below(self.sources.len() as u64) as usize)
            };
            let (first, end, lower, rows_len): (i32, i32, i32, usize) = match source {
                Some(index) => {
                    let src = &self.sources[index];
                    (src.first, src.end, src.lower, src.rows.len())
                }
                None => (0, 0, 0, self.picture.len()),
            };
            let from_x = if end != 0 {
                self.chance.randrange(
                    i64::from(first),
                    i64::from(end - pw + 1),
                ) as i32
            } else {
                self.chance.randrange(0, i64::from(self.wide)) as i32
            };
            let mut from_y = match self.moved {
                None => self.chance.randrange(0, rows_len as i64) as i32,
                Some(moved) => {
                    y + lower + self.chance.randint(-i64::from(moved), i64::from(moved)) as i32
                }
            };
            if y < self.level {
                from_y = y + lower;
            } else if !self.goes_round && self.moved.is_none() {
                from_y = (self.level + lower).max(
                    (rows_len as i32 - ph).min(from_y),
                );
            }
            if !self.goes_round && !(from_y >= 0 && from_y <= rows_len as i32 - ph) {
                continue;
            }
            let rows: &[Vec<i32>] = match source {
                Some(index) => &self.sources[index].rows,
                None => self.picture,
            };
            let mut cost = self.known(source, rows, from_x, from_y, x, y);
            for (n_off, m_off) in &seen {
                let one = self.rows[pymod(y + *m_off, self.high) as usize][(x + *n_off) as usize]
                    .unwrap_or(0);
                let other = rows[pymod(from_y + *m_off, rows.len() as i32) as usize]
                    [pymod(from_x + *n_off, rows[0].len() as i32) as usize];
                cost += 40.0 * (self.apart)(one, other) as f64;
                if let Some((best_cost, _, _, _)) = best
                    && cost >= best_cost
                {
                    break;
                }
            }
            if best.is_none_or(|(best_cost, _, _, _)| cost < best_cost) {
                best = Some((cost, source, from_x, from_y));
            }
        }
        if let Some((cost, source, from_x, from_y)) = best
            {
                self.cost += cost;
                self.taken.push(Taken {
                    source,
                    from_x,
                    from_y,
                    at_x: x + self.first,
                    at_y: y,
                });
                let new: Vec<Vec<i32>> = match source {
                    Some(index) => {
                        let rows = &self.sources[index].rows;
                        let height = rows.len() as i32;
                        let width = rows[0].len() as i32;
                        (0..ph)
                            .map(|m| {
                                (0..pw)
                                    .map(|n| {
                                        rows[pymod(from_y + m, height) as usize]
                                            [pymod(from_x + n, width) as usize]
                                    })
                                    .collect()
                            })
                            .collect()
                    }
                    None => (0..ph)
                        .map(|m| {
                            (0..pw)
                                .map(|n| self.dot(from_x + n, from_y + m))
                                .collect()
                        })
                        .collect(),
                };
                self.sew(x, y, &new, zones);
            }
    }

    #[allow(clippy::too_many_arguments)]
    fn known(
        &self,
        source: Option<usize>,
        rows: &[Vec<i32>],
        from_x: i32,
        from_y: i32,
        x: i32,
        _y: i32,
    ) -> f64 {
        fn round_way(far: i32, size: i32) -> i32 {
            if size == 0 {
                return 0;
            }
            let far = far.abs() % size;
            far.min(size - far)
        }
        let mut cost = 0.0;
        let cols_len = rows.first().map_or(0, Vec::len) as i32;
        let rows_len = rows.len() as i32;
        let itself: Vec<Taken> = if source.is_none() {
            vec![Taken {
                source,
                from_x,
                from_y,
                at_x: pymod(from_x, self.wide),
                at_y: from_y,
            }]
        } else {
            Vec::new()
        };
        for other in self.taken.iter().chain(itself.iter()) {
            if other.source != source {
                continue;
            }
            let near = round_way(from_x - other.from_x, cols_len)
                .max(round_way(from_y - other.from_y, rows_len));
            if near < self.piece.0 {
                let far = (other.at_x - x - self.first).abs().max(1);
                cost += self.again as f64 * (1.0 - f64::from(near) / f64::from(self.piece.0))
                    / (1.0 + f64::from(far) / 200.0);
            }
        }
        cost
    }

    fn sew(&mut self, x: i32, y: i32, new: &[Vec<i32>], mut zones: Zones) {
        let (pw, ph) = self.piece;
        let (cut, deep) = self.cut;
        let old: Vec<Vec<Option<i32>>> = (0..ph)
            .map(|m| {
                (0..pw)
                    .map(|n| {
                        if self.there(x + n, y + m) {
                            self.rows[pymod(y + m, self.high) as usize][(x + n) as usize]
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .collect();
        let keep: Vec<Vec<bool>> = old
            .iter()
            .map(|row| row.iter().map(Option::is_some).collect())
            .collect();
        let mut take = vec![vec![true; pw as usize]; ph as usize];
        if self.soft {
            self.fade(&mut take, x, y, zones);
            zones = Zones::default();
        }
        let line = self.line;
        let apart = self.apart;
        let lines = |cells: Vec<Vec<(i32, i32)>>| -> Vec<i32> {
            let matrix: Vec<Vec<Option<i32>>> = cells
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|(n, m)| {
                            Some(
                                old[*m as usize][*n as usize].map_or(0, |old_dot| {
                                    apart(old_dot, new[*m as usize][*n as usize]) as i32
                                }),
                            )
                        })
                        .collect()
                })
                .collect();
            line(&matrix)
        };
        if zones.left {
            let cuts = lines(
                (0..ph)
                    .map(|m| (0..cut).map(|n| (n, m)).collect())
                    .collect(),
            );
            for (m, at) in cuts.iter().enumerate() {
                for n in 0..(*at).max(0).min(pw) {
                    take[m][n as usize] = false;
                }
            }
        }
        if zones.right {
            let cuts = lines(
                (0..ph)
                    .map(|m| (0..cut).map(|n| (pw - cut + n, m)).collect())
                    .collect(),
            );
            for (m, at) in cuts.iter().enumerate() {
                let start = (pw - cut + *at).max(0).min(pw);
                for n in start..pw {
                    take[m][n as usize] = false;
                }
            }
        }
        if zones.top {
            let cuts = lines(
                (0..pw)
                    .map(|n| (0..deep).map(|m| (n, m)).collect())
                    .collect(),
            );
            for (n, at) in cuts.iter().enumerate() {
                for m in 0..(*at).max(0).min(ph) {
                    take[m as usize][n] = false;
                }
            }
        }
        if zones.foot {
            let cuts = lines(
                (0..pw)
                    .map(|n| (0..deep).map(|m| (n, ph - deep + m)).collect())
                    .collect(),
            );
            for (n, at) in cuts.iter().enumerate() {
                let start = ph - deep + *at;
                for m in start.max(0)..ph {
                    take[m as usize][n] = false;
                }
            }
        }
        for m in 0..ph {
            for n in 0..pw {
                let inside = x + n >= 0
                    && x + n < self.columns
                    && (self.goes_round || (y + m >= 0 && y + m < self.high));
                if inside && (take[m as usize][n as usize] || !keep[m as usize][n as usize]) {
                    self.rows[pymod(y + m, self.high) as usize][(x + n) as usize] =
                        Some(new[m as usize][n as usize]);
                }
            }
        }
    }

    fn fade(&self, take: &mut [Vec<bool>], x: i32, y: i32, zones: Zones) {
        let (pw, ph) = self.piece;
        let (cut_x, cut_y) = (self.cut.0.max(1), self.cut.1.max(1));
        for m in 0..ph {
            for n in 0..pw {
                let mut much = 1.0f64;
                let candidates = [
                    ("left", n, cut_x),
                    ("right", pw - 1 - n, cut_x),
                    ("top", m, cut_y),
                    ("foot", ph - 1 - m, cut_y),
                ];
                for (side, far, cut) in candidates {
                    if zones.get(side) {
                        much = much.min((f64::from(far) + 0.5) / f64::from(cut));
                    }
                }
                if much < 1.0 {
                    let at_x = self.first + x + n;
                    let at_y = pymod(y + m, self.high);
                    much = much * 1.5 - 0.25
                        + 0.45
                            * rough(
                                3,
                                f64::from(at_x) / 14.0,
                                f64::from(at_y) / 14.0,
                                3,
                                0.55,
                            );
                    take[m as usize][n as usize] =
                        much > 0.5 + 0.5 * dot_number(4, i64::from(at_x), i64::from(at_y));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::field_sides::least_line;

    #[test]
    fn quilt_lays_deterministic_pieces_into_a_synthetic_picture() {
        let picture: Vec<Vec<i32>> = (0..8)
            .map(|y| (0..8).map(|x| (x * 3 + y * 5) % 7).collect())
            .collect();
        let apart = |a: i32, b: i32| i64::from((a - b).abs());
        let run = || {
            let line_fn: fn(&[Vec<Option<i32>>]) -> Vec<i32> = least_line;
            let opt = QuiltOpt {
                piece: (4, 4),
                cut: 2,
                tries: 20,
                again: 10,
                chance: 3,
                goes_round: false,
                ..QuiltOpt::default()
            };
            let mut quilt = Quilt::new(&picture, &apart, &line_fn, Vec::new(), opt);
            let rows = quilt.lay(0, 4, false, false);
            let result: Vec<Vec<i32>> = rows
                .into_iter()
                .map(|row| row.into_iter().map(|v| v.unwrap_or(0)).collect())
                .collect();
            (result, quilt.cost)
        };
        let (first, first_cost) = run();
        let (second, second_cost) = run();
        assert_eq!(first, second);
        assert_eq!(first_cost, second_cost);
        assert_eq!(first.len(), 8);
        assert_eq!(first[0].len(), 4);
        assert!(first.iter().flatten().any(|value| *value != 0));
    }
}

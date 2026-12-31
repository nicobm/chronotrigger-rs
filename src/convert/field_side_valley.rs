//! `field_side_valley.py`: how the valley of the North Cape goes on.

use std::cell::Cell;
use std::collections::BTreeMap;

use crate::convert::field_side_noise::rough;
use crate::convert::field_side_quilt::{ApartFn, Quilt, QuiltOpt, Source};
use crate::convert::field_side_shapes::tips;
use crate::convert::pymath::{clamp, pymod, pyround_i32};

const CLOUDS_TO: i32 = 74;
const RIDGE_TO: i32 = 128;
const CRAGS_FROM: i32 = 104;
const WALLS: usize = 30;

#[must_use]
pub fn moved_wall(
    rows: &[Vec<i32>],
    shape: i64,
    moves: f64,
    foot: f64,
    above: Option<i32>,
) -> Vec<Vec<i32>> {
    let high = rows.len() as i32;
    let wide = rows.first().map_or(0, Vec::len) as i32;
    let mut walls = vec![vec![above.unwrap_or(0); wide as usize]; rows.len()];
    for x in 0..wide {
        let down = moves
            * 1.6
            * rough(
                shape,
                f64::from(x) / 44.0 + shape as f64 * 3.1,
                0.0,
                2,
                0.55,
            );
        for y in 0..high {
            let source = pyround_i32(
                f64::from(y)
                    - down
                        * (1.0
                            - (1.0 - foot) * f64::from(y) / f64::from(high)),
            );
            if (source >= 0 && source < high) || above.is_none() {
                walls[y as usize][x as usize] =
                    rows[clamp(source, 0, high - 1) as usize][x as usize];
            }
        }
    }
    walls
}

fn ragged(
    line: fn(&[Vec<Option<i32>>]) -> Vec<i32>,
    shape: i64,
) -> impl Fn(&[Vec<Option<i32>>]) -> Vec<i32> {
    let count = Cell::new(0usize);
    move |apart: &[Vec<Option<i32>>]| -> Vec<i32> {
        let c = count.get() + 1;
        count.set(c);
        let wide = apart.first().map_or(0, Vec::len) as i32;
        let uneven = 9.0f64;
        let base = line(apart);
        base.iter()
            .enumerate()
            .map(|(y, at)| {
                let adjusted = (uneven).max(
                    (f64::from(wide) - uneven).min(f64::from(*at)),
                ) + 1.8
                    * uneven
                    * rough(
                        shape,
                        y as f64 / 9.0,
                        c as f64 * 1.7,
                        4,
                        0.55,
                    );
                clamp(pyround_i32(adjusted), 0, wide)
            })
            .collect()
    }
}

#[allow(clippy::too_many_arguments)]
fn wall(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    apart: ApartFn<'_>,
    line: fn(&[Vec<Option<i32>>]) -> Vec<i32>,
    top: i32,
    shape: i64,
    high: i32,
    moves: f64,
    foot: f64,
    piece: (i32, i32),
    cut: i32,
    moved: i32,
    tries: usize,
    of: i32,
) -> Vec<Vec<i32>> {
    let base: Vec<Vec<i32>> = picture
        .iter()
        .skip(top as usize)
        .take(high as usize)
        .cloned()
        .collect();
    let first = if on_left {
        0
    } else {
        base.first().map_or(0, Vec::len) as i32 - of
    };
    let rows: Vec<Vec<i32>> = base
        .into_iter()
        .map(|row| {
            row.into_iter()
                .skip(first as usize)
                .take(of as usize)
                .collect()
        })
        .collect();
    let walls: Vec<Source> = (0..WALLS)
        .map(|n| Source {
            rows: moved_wall(&rows, shape + n as i64, moves, foot, None),
            first: 0,
            end: of,
            lower: 0,
        })
        .collect();
    let edge: Vec<Vec<i32>> = rows
        .iter()
        .map(|row| {
            let len = row.len() as i32;
            if on_left {
                (1..=cut)
                    .rev()
                    .map(|i| row[i as usize])
                    .collect()
            } else {
                (0..cut)
                    .map(|i| row[(len - 2 - i) as usize])
                    .collect()
            }
        })
        .collect();
    let mut best: Option<(f64, Vec<Vec<Option<i32>>>)> = None;
    for chance in 1..=5i64 {
        let mut around = vec![vec![0i32; wide as usize]; rows.len()];
        for (y, row) in edge.iter().enumerate() {
            if on_left {
                let start = (wide - cut) as usize;
                around[y][start..start + cut as usize].copy_from_slice(row);
            } else {
                around[y][..cut as usize].copy_from_slice(row);
            }
        }
        let cut_fn = ragged(line, shape + chance);
        let opt = QuiltOpt {
            piece,
            cut,
            moved: Some(moved),
            tries,
            again: 2600,
            chance,
            goes_round: false,
            ..QuiltOpt::default()
        };
        let mut quilt = Quilt::new(&around, apart, &cut_fn, walls.clone(), opt);
        let laid = quilt.lay(0, wide, !on_left, on_left);
        if best.as_ref().is_none_or(|(cost, _)| quilt.cost < *cost) {
            best = Some((quilt.cost, laid));
        }
    }
    best.map(|(_, laid)| {
        laid.into_iter()
            .map(|row| row.into_iter().map(|v| v.unwrap_or(0)).collect())
            .collect()
    })
    .unwrap_or_default()
}

fn clouds(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    apart: ApartFn<'_>,
    line: fn(&[Vec<Option<i32>>]) -> Vec<i32>,
) -> Vec<Vec<i32>> {
    let rows: Vec<Vec<i32>> = picture.iter().take(CLOUDS_TO as usize).cloned().collect();
    let mut counts: BTreeMap<i32, usize> = BTreeMap::new();
    let mut order: Vec<i32> = Vec::new();
    for row in &rows {
        for dot in row {
            if !counts.contains_key(dot) {
                order.push(*dot);
            }
            *counts.entry(*dot).or_insert(0) += 1;
        }
    }
    let mut sky = 0;
    let mut best_count = 0usize;
    for dot in order {
        let count = counts.get(&dot).copied().unwrap_or(0);
        if count > best_count {
            best_count = count;
            sky = dot;
        }
    }
    let flag = i32::from(on_left);
    let sources: Vec<Source> = (0..8)
        .map(|n| Source {
            rows: moved_wall(
                &rows,
                70 + n as i64,
                16.0,
                1.0,
                Some(sky),
            ),
            first: 14,
            end: 242,
            lower: 0,
        })
        .collect();
    let opt = QuiltOpt {
        piece: (58, 40),
        cut: 16,
        moved: Some(14),
        tries: 200,
        again: 9000,
        chance: 5 + i64::from(flag),
        goes_round: false,
        soft: true,
        ..QuiltOpt::default()
    };
    let mut quilt = Quilt::new(&rows, apart, &line, sources, opt);
    let mut laid: Vec<Vec<i32>> = quilt
        .lay(0, wide, false, false)
        .into_iter()
        .map(|row| row.into_iter().map(|v| v.unwrap_or(0)).collect())
        .collect();
    let plain: Vec<Vec<i32>> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|dot| if *dot == sky { 0 } else { *dot })
                .collect()
        })
        .collect();
    let ends = tips(&plain, on_left, wide, 0, 2.2, 8);
    let edge = if on_left {
        0
    } else {
        rows.first().map_or(0, Vec::len) as i32 - 1
    };
    for (y, row) in laid.iter_mut().enumerate() {
        for x in 0..wide {
            let far = if on_left { wide - x } else { x + 1 };
            let much = (f64::from(far)
                - 30.0
                - 22.0
                    * rough(
                        9,
                        y as f64 / 11.0,
                        f64::from(flag),
                        3,
                        0.55,
                    ))
                / 26.0;
            if much
                < 0.5 + 0.7
                    * rough(
                        4,
                        f64::from(x) / 5.0,
                        y as f64 / 5.0,
                        3,
                        0.55,
                    )
            {
                row[x as usize] = sky;
            }
            if ends[y][x as usize] != 0 {
                let inner = pymod(far * 5 + y as i32 * 3, 11);
                let index = if on_left {
                    edge + inner
                } else {
                    edge - inner
                };
                if index >= 0 && (index as usize) < rows[y].len() {
                    row[x as usize] = rows[y][index as usize];
                }
            }
        }
    }
    laid
}

pub fn beside(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    apart: ApartFn<'_>,
    line: fn(&[Vec<Option<i32>>]) -> Vec<i32>,
) -> Vec<Vec<i32>> {
    let flag = i64::from(on_left);
    let ridge = wall(
        picture,
        on_left,
        wide,
        apart,
        line,
        CLOUDS_TO,
        20 + 40 * flag,
        RIDGE_TO - CLOUDS_TO,
        9.0,
        0.3,
        (48, 54),
        26,
        0,
        260,
        78,
    );
    let dark = picture[(RIDGE_TO - 4) as usize]
        [picture.first().map_or(0, Vec::len) / 2];
    let alone: Vec<Vec<i32>> = picture
        .iter()
        .enumerate()
        .map(|(y, row)| {
            if (y as i32) < RIDGE_TO {
                vec![dark; row.len()]
            } else {
                row.clone()
            }
        })
        .collect();
    let mut crags = wall(
        &alone,
        on_left,
        wide,
        apart,
        line,
        CRAGS_FROM,
        120 + 40 * flag,
        152,
        24.0,
        0.7,
        (50, 152),
        28,
        0,
        260,
        80,
    );
    let behind_clouds = clouds(picture, on_left, wide, apart, line);
    let behind: Vec<Vec<i32>> = behind_clouds.into_iter().chain(ridge).collect();
    for (local, row) in crags
        .iter_mut()
        .take((RIDGE_TO - CRAGS_FROM) as usize)
        .enumerate()
    {
        let y = (CRAGS_FROM as usize) + local;
        for x in 0..row.len() {
            if row[x] == dark {
                row[x] = behind[y][x];
            }
        }
    }
    let mut out: Vec<Vec<i32>> = behind
        .into_iter()
        .take(CRAGS_FROM as usize)
        .collect();
    out.extend(crags);
    out
}

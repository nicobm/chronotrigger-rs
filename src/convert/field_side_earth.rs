//! `field_side_earth.py`: more of the Earth's clouds and seas under the Black Omen.

use crate::convert::field_side_noise::rough;
use crate::convert::field_side_quilt::{LineFn, Quilt, QuiltOpt, Source, ApartFn};
use crate::convert::pymath::{pymod, pyround_i32};

const PIECE: (i32, i32) = (96, 112);
const CUT: i32 = 38;
const SLOPE: f64 = 0.16;

pub fn moved(picture: &[Vec<i32>], shape: i64, most: i32) -> Vec<Vec<i32>> {
    let high = picture.len() as i32;
    let wide = picture.first().map_or(0, Vec::len) as i32;
    let down: Vec<i32> = (0..wide)
        .map(|x| {
            pyround_i32(
                f64::from(most)
                    * 1.7
                    * rough(
                        shape,
                        f64::from(x) / 85.0 + shape as f64 * 2.3,
                        0.0,
                        2,
                        0.55,
                    ),
            )
        })
        .collect();
    let mut rows = Vec::with_capacity(picture.len());
    for y in 0..high {
        let mut row = Vec::with_capacity(wide as usize);
        for x in 0..wide {
            row.push(picture[pymod(y - down[x as usize], high) as usize][x as usize]);
        }
        rows.push(row);
    }
    rows
}

pub fn beside(
    picture: &[Vec<i32>],
    on_left: bool,
    wide: i32,
    apart: ApartFn<'_>,
    line: LineFn<'_>,
) -> Vec<Vec<i32>> {
    let high = picture.len() as i32;
    let last = picture.first().map_or(0, Vec::len) as i32 - 1;
    let mut around = vec![vec![0i32; wide as usize]; picture.len()];
    let flag = i32::from(on_left);
    for y in 0..high {
        for far in 0..CUT + 40 {
            let (x, inner) = if on_left {
                (wide - 1 - far, far)
            } else {
                (far, last - far)
            };
            let slope = pyround_i32(
                SLOPE * 2.0 * f64::from(far)
                    + 5.0
                        * rough(5 + i64::from(flag), f64::from(far) / 17.0, 0.0, 2, 0.55)
                        * (1.0f64).min(f64::from(far) / 12.0),
            );
            let source_y = pymod(y + if on_left { slope } else { -slope }, high);
            around[y as usize][x as usize] = picture[source_y as usize][inner as usize];
        }
    }
    let sources: Vec<Source> = (0..12)
        .map(|n| {
            let rows = moved(picture, 3 + i64::from(n) + 20 * i64::from(flag), 26);
            Source {
                rows,
                first: 0,
                end: last + 1,
                lower: 0,
            }
        })
        .collect();
    let mut best: Option<(f64, Vec<Vec<Option<i32>>>)> = None;
    for chance in 1..=3i64 {
        let opt = QuiltOpt {
            piece: PIECE,
            cut: CUT,
            moved: Some(20),
            tries: 260,
            again: 5200,
            chance,
            soft: true,
            ..QuiltOpt::default()
        };
        let mut quilt = Quilt::new(&around, apart, line, sources.clone(), opt);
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

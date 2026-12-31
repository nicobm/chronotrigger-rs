//! `field_side_mist.py`: the mountains in the mist beside Death Peak.

use crate::convert::field_side_noise::{lead, rough};
use crate::convert::field_side_shapes::runs;
use crate::convert::pymath::pyround_i32;

const WIDE: i32 = 256;
const ROWS: i32 = 256;
const SKY: i32 = 81;
const JOIN: f64 = 64.0;

type Ridge = (f64, f64, f64, f64, f64, f64, (f64, f64), f64);
const RIDGES: [Ridge; 6] = [
    (92.0, 5.0, 60.0, 1.2, 0.3, 9.0, (0.0, 0.0), 40.0),
    (99.0, 5.0, 34.0, 4.2, 1.2, 9.0, (0.0, 6.0), 40.0),
    (106.0, 5.0, 70.0, 9.2, 4.2, 26.0, (3.0, 0.0), 40.0),
    (131.0, 7.0, 44.0, 6.5, 4.6, 12.0, (12.0, 22.0), 70.0),
    (146.0, 11.0, 52.0, 11.0, 6.4, 44.0, (-2.0, 90.0), 200.0),
    (178.0, 16.0, 80.0, 14.0, 14.0, 1.0, (-5.0, 140.0), 230.0),
];

pub fn beside(picture: &[Vec<i32>], on_left: bool, wide: i32) -> Vec<Vec<i32>> {
    let edge = if on_left { 0 } else { WIDE - 1 };
    let shape = if on_left { 400 } else { 700 };
    let far: Vec<i32> = (0..wide)
        .map(|n| if on_left { wide - 1 - n } else { n })
        .collect();
    let at: Vec<i32> = (0..wide)
        .map(|n| if on_left { n - wide } else { WIDE + n })
        .collect();
    let nearest = if on_left { wide - 1 } else { 0 };
    let mut shades = vec![vec![0.0f64; wide as usize]; ROWS as usize];
    for (number, ridge) in RIDGES.iter().enumerate() {
        let (row, high, waves, dark, mist, over, lower, up) = *ridge;
        let of = shape + number as i64 * 20;
        let line: Vec<f64> = at
            .iter()
            .map(|x| row + high * 1.7 * rough(of, f64::from(*x) / waves, 0.0, 6, 0.5))
            .collect();
        let side_lower = if on_left { lower.0 } else { lower.1 };
        let gap = row + side_lower - line[nearest as usize];
        for (n, x) in at.iter().enumerate() {
            let first = line[n] + gap * lead(f64::from(far[n]), up);
            let sides = over * (1.0 + 0.7 * rough(of + 7, f64::from(*x) / 40.0, 0.0, 3, 0.55));
            let start = pyround_i32(first).max(0);
            for y in start..ROWS {
                let down = (f64::from(y) - first) / sides;
                let streak = rough(
                    of + 9,
                    (f64::from(*x) + 2.0 * f64::from(y)) / 46.0,
                    f64::from(y) / 9.0,
                    4,
                    0.6,
                );
                let much = (down + 0.5 * streak * (down * 3.0).min(1.0)).clamp(0.0, 1.0);
                shades[y as usize][n] = if mist < dark {
                    dark + (mist + 1.6 * streak - dark) * much
                } else {
                    dark
                };
            }
        }
    }
    let gaps: Vec<f64> = (0..ROWS)
        .map(|y| {
            f64::from(picture[y as usize][edge as usize]) - f64::from(SKY) + 0.25
                - shades[y as usize][nearest as usize]
        })
        .collect();
    let mut rows = Vec::with_capacity(ROWS as usize);
    for y in 0..ROWS {
        let mut row = Vec::with_capacity(wide as usize);
        for n in 0..wide {
            let around = far[n as usize] / 5;
            let step = (around / 6).max(1);
            let mut near = Vec::new();
            let mut k = -around;
            while k <= around {
                let index = (y + k).clamp(0, ROWS - 1);
                near.push(gaps[index as usize]);
                k += step;
            }
            let much = lead(f64::from(far[n as usize]), JOIN);
            let mut shade = shades[y as usize][n as usize];
            if shade < 13.9 {
                shade += much * near.iter().sum::<f64>() / near.len() as f64;
            }
            let parity = (y + at[n as usize]) & 1;
            let value = (shade + 0.5 * f64::from(parity)).trunc() as i32;
            row.push(SKY + value.clamp(0, 14));
        }
        rows.push(row);
    }
    let _ = runs;
    rows
}

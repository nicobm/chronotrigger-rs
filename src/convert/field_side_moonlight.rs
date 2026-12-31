//! `field_side_moonlight.py`: the clouds about the moon beside Magus' castle.

use crate::convert::field_side_noise::{lead, rough};

const HAZE: i32 = 49;
const WISP: i32 = 50;
const NIGHT: i32 = 58;
const JOIN: f64 = 44.0;

pub fn beside(picture: &[Vec<i32>], on_left: bool, wide: i32) -> Vec<Vec<i32>> {
    let height = picture.len() as i32;
    let there = picture.first().map_or(0, Vec::len) as i32;
    let (edge, shape) = if on_left {
        (0i32, 900i64)
    } else {
        (there - 1, 1000)
    };
    let mut rows = vec![vec![NIGHT; wide as usize]; picture.len()];
    let hazy: Vec<i32> = (0..height)
        .filter(|y| picture[*y as usize][edge as usize] != NIGHT)
        .collect();
    let Some(first_hazy) = hazy.first().copied() else {
        return rows;
    };
    for y in 0..height {
        let top = if y >= first_hazy { first_hazy } else { 0 };
        for n in 0..wide {
            let far = if on_left { wide - 1 - n } else { n };
            let around = far / 4;
            let step = (around / 4).max(1);
            let mut near = Vec::new();
            let mut k = -around;
            while k <= around {
                let at = (y + k).clamp(top, height - 1);
                near.push(picture[at as usize][edge as usize]);
                k += step;
            }
            let there = near
                .iter()
                .map(|dot| if *dot == NIGHT { -0.5 } else { 0.5 })
                .sum::<f64>()
                / near.len() as f64;
            let x = if on_left { -far } else { far };
            let mut deep = 0.42
                - f64::from(far) / 520.0
                - f64::from((y - 120).max(0)) / 130.0
                + 1.5 * rough(shape, f64::from(x) / 66.0, f64::from(y) / 40.0, 5, 0.6);
            let much = lead(f64::from(far), JOIN);
            deep += (there - deep) * much;
            let streak = rough(
                shape + 9,
                (f64::from(x) * 0.85 - f64::from(y) * 0.5) / 34.0,
                (f64::from(y) * 0.85 + f64::from(x) * 0.5) / 6.0,
                4,
                0.6,
            );
            let rim = (1.0 - (deep + 0.08).abs() / 0.34).max(0.0) * (1.0 - much);
            let bright = (rim * (streak * 7.5 + 2.6)).trunc() as i32;
            rows[y as usize][n as usize] = if bright > 0 {
                (WISP + 4).min(WISP - 1 + bright)
            } else if deep > 0.0 {
                HAZE
            } else {
                NIGHT
            };
        }
    }
    rows
}

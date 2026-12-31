//! `field_side_water.py`: the water of Lavos beside its 256 dots.

use std::f64::consts::PI;
use std::sync::LazyLock;

use crate::convert::field_side_noise::rough;
use crate::convert::pymath::{pymod, pyround};

const DOTS: i32 = 256;
const WAVE: i32 = 14;
const MIDDLE_X: f64 = 128.0;
const MIDDLE_Y: f64 = 64.0;
const WIDER: f64 = 1.55;
const BENDS: f64 = 9.0;
const JOIN: f64 = 56.0;

type Ring = (f64, f64, f64, f64, f64);
const LEFT: [Ring; 4] = [
    (-100.0, 150.0, 1.15, 1.1, 0.0),
    (-46.0, 14.0, 0.9, 2.2, 5.0),
    (-222.0, 46.0, 1.0, 0.6, 9.0),
    (-268.0, 200.0, 0.9, 2.7, 3.0),
];
const RIGHT: [Ring; 4] = [
    (362.0, 36.0, 1.2, 2.0, 3.0),
    (326.0, 166.0, 0.9, 0.7, 8.0),
    (470.0, 150.0, 1.05, 2.6, 0.0),
    (556.0, 30.0, 0.95, 1.4, 6.0),
];

static ROUND: LazyLock<Vec<(f64, f64)>> = LazyLock::new(|| {
    (0..WAVE)
        .map(|n| {
            let angle = 2.0 * PI * f64::from(n) / f64::from(WAVE);
            (angle.cos(), angle.sin())
        })
        .collect()
});

fn wave_at(picture: &[Vec<i32>], x: f64, y: f64) -> f64 {
    let column = x.floor();
    let row = y.floor();
    let right = x - column;
    let below = y - row;
    let column = column as i32;
    let row = row as i32;
    let mut across = 0.0;
    let mut up = 0.0;
    for (down, much) in [(0, 1.0 - below), (1, below)] {
        for (on, part) in [(0, 1.0 - right), (1, right)] {
            let one = ROUND[pymod(picture[pymod(row + down, DOTS) as usize][pymod(column + on, DOTS) as usize], WAVE) as usize];
            across += one.0 * part * much;
            up += one.1 * part * much;
        }
    }
    up.atan2(across) * f64::from(WAVE) / 2.0 / PI
}

fn ring_wave(picture: &[Vec<i32>], x: f64, y: f64, rings: &[Ring]) -> f64 {
    let mut nearest: Option<(f64, f64, f64, f64)> = None;
    let around = 2.0 * PI * y / f64::from(DOTS);
    let mut bend = BENDS
        * rough(
            40,
            x / 60.0 + 1.5 * around.cos(),
            1.5 * around.sin(),
            4,
            0.55,
        );
    for (middle_x, middle_y, size, turn, time) in rings {
        let right = (x - middle_x) / WIDER / size;
        let down = ((y - middle_y + f64::from(DOTS) / 2.0).rem_euclid(f64::from(DOTS))
            - f64::from(DOTS) / 2.0)
            / size;
        let far = right.hypot(down);
        let meets = far + bend;
        bend = -bend;
        if nearest.is_none_or(|n| meets < n.3) {
            nearest = Some((far, down.atan2(right) + turn, *time, meets));
        }
    }
    let (far, angle, time, _) = nearest.unwrap_or((0.0, 0.0, 0.0, 0.0));
    wave_at(
        picture,
        MIDDLE_X + far * angle.cos() * WIDER,
        MIDDLE_Y + far * angle.sin(),
    ) + time
}

fn leads_over(gaps: &[f64]) -> Vec<f64> {
    let choices: Vec<Vec<f64>> = gaps
        .iter()
        .map(|gap| {
            (-2..=2)
                .map(|n| gap + f64::from(WAVE) * f64::from(n))
                .filter(|value| value.abs() <= f64::from(WAVE))
                .collect()
        })
        .collect();
    if choices.is_empty() {
        return Vec::new();
    }
    let mut costs: Vec<Vec<f64>> = vec![choices[0].iter().map(|one| one.abs() * 0.15).collect()];
    let mut came: Vec<Vec<usize>> = Vec::new();
    for row in 1..gaps.len() {
        let mut row_costs = Vec::new();
        let mut row_came = Vec::new();
        for one in &choices[row] {
            let ways: Vec<f64> = choices[row - 1]
                .iter()
                .zip(costs[row - 1].iter())
                .map(|(before, cost)| cost + (before - one).abs().min(6.0))
                .collect();
            let mut best = 0usize;
            let mut best_value = ways.first().copied().unwrap_or(f64::INFINITY);
            for (index, value) in ways.iter().enumerate() {
                if *value < best_value {
                    best_value = *value;
                    best = index;
                }
            }
            row_costs.push(ways.get(best).copied().unwrap_or(f64::INFINITY) + one.abs() * 0.15);
            row_came.push(best);
        }
        costs.push(row_costs);
        came.push(row_came);
    }
    let last = costs.len() - 1;
    let mut at = 0usize;
    let mut best_value = f64::INFINITY;
    for (index, value) in costs[last].iter().enumerate() {
        if *value < best_value {
            best_value = *value;
            at = index;
        }
    }
    let mut chosen = vec![choices[last].get(at).copied().unwrap_or(0.0)];
    for row in (0..last).rev() {
        at = came[row].get(at).copied().unwrap_or(0);
        chosen.push(choices[row].get(at).copied().unwrap_or(0.0));
    }
    chosen.reverse();
    chosen
}

pub fn beside(picture: &[Vec<i32>], on_left: bool, wide: i32) -> Vec<Vec<i32>> {
    let (rings, first, edge): (&[Ring], i32, i32) = if on_left {
        (&LEFT, -wide, 0)
    } else {
        (&RIGHT, DOTS, DOTS - 1)
    };
    let mut waves: Vec<Vec<f64>> = Vec::with_capacity(DOTS as usize);
    for y in 0..DOTS {
        let mut row = Vec::with_capacity(wide as usize);
        for x in 0..wide {
            row.push(ring_wave(
                picture,
                f64::from(first + x) + 0.5,
                f64::from(y) + 0.5,
                rings,
            ));
        }
        waves.push(row);
    }
    let gaps: Vec<f64> = (0..DOTS)
        .map(|y| {
            let column = (if on_left { wide - 1 } else { 0 }) as usize;
            f64::from(picture[y as usize][edge as usize])
                - waves[y as usize][column]
        })
        .collect();
    let more = leads_over(&gaps);
    let mut rows = Vec::with_capacity(DOTS as usize);
    for y in 0..DOTS {
        let mut row = Vec::with_capacity(wide as usize);
        for x in 0..wide {
            let far = if on_left { wide - 1 - x } else { x };
            let old_much = (1.0 - f64::from(far) / JOIN).max(0.0);
            let much = old_much * old_much * (3.0 - 2.0 * old_much);
            let around = far / 4;
            let step = (around / 6).max(1);
            let mut near = Vec::new();
            let mut n = -around;
            while n <= around {
                near.push(more[pymod(y + n, DOTS) as usize]);
                n += step;
            }
            let mean = near.iter().sum::<f64>() / near.len() as f64;
            let value = pyround(waves[y as usize][x as usize] + much * mean);
            row.push(pymod(value as i32, WAVE));
        }
        rows.push(row);
    }
    rows
}

//! `last_battle_sides.py`: what stands beside the last battle's place.

use crate::convert::cpython_random::PyRandom;
use crate::convert::pymath::pymod;

const WIDE: i32 = 256;
const HIGH: i32 = 224;
const SEEN: i32 = 224;
const RUNNING: i32 = 14;
const MIDDLE_X: f64 = 127.5;
const MIDDLE_Y: f64 = 111.5;
const PALETTES: [[i32; 2]; 2] = [[7, 5], [6, 7]];

fn first_of(palette: i32) -> i32 {
    match palette {
        5 => 0,
        6 => 4,
        7 => 10,
        _ => 0,
    }
}

fn step_of(dot: i32) -> i32 {
    pymod(pymod(dot, 16) - 1 + first_of(dot / 16), RUNNING)
}

fn dot_of(step: i32, palette: i32) -> i32 {
    palette * 16 + 1 + pymod(step - first_of(palette), RUNNING)
}

struct Ray {
    first: f64,
    pace: f64,
    middle: f64,
    slant: f64,
}

impl Ray {
    fn step(&self, far: f64, angle: f64) -> i32 {
        let value = self.first + self.pace * far.ln() + self.slant * (angle - self.middle);
        pymod(value.floor() as i32, RUNNING)
    }
}

#[derive(Clone, Copy)]
struct Line {
    angle: f64,
    step: i32,
    pace: Option<f64>,
    length: i32,
}

struct NewRay {
    tip: f64,
    whole: f64,
    middle: f64,
    before: f64,
    after: f64,
    ray: Ray,
}

struct Burst<'a> {
    dots: &'a [u8],
    hand: i32,
    chance: PyRandom,
    edges: Vec<f64>,
    rays: Vec<Ray>,
    paces: Vec<f64>,
    slants: Vec<f64>,
    new: Vec<NewRay>,
}

impl<'a> Burst<'a> {
    fn new(dots: &'a [u8], hand: i32, seed: i64) -> Self {
        let mut burst = Self {
            dots,
            hand,
            chance: PyRandom::new(seed),
            edges: Vec::new(),
            rays: Vec::new(),
            paces: Vec::new(),
            slants: Vec::new(),
            new: Vec::new(),
        };
        let (edges, rays) = burst.rays_at_edge();
        burst.edges = edges;
        burst.rays = rays;
        burst
    }

    fn seen(&self, angle: f64, across: f64) -> i32 {
        let x = (MIDDLE_X + f64::from(self.hand) * across + 0.5).floor() as i32;
        let y = (MIDDLE_Y + angle * across + 0.5).floor() as i32;
        let y = y.clamp(0, HIGH - 1) as usize;
        let x = x.clamp(0, WIDE - 1) as usize;
        let dot = self.dots[y * WIDE as usize + x];
        step_of(i32::from(dot))
    }

    fn pace_of(&self, angle: f64) -> (Option<f64>, i32) {
        let stretch = (1.0 + angle * angle).sqrt();
        let mut steps = 0i32;
        let mut before = self.seen(angle, 127.5);
        let mut marks: Vec<(f64, f64)> = Vec::new();
        let mut last_n = 1i32;
        for n in 1..100i32 {
            last_n = n;
            let across = 127.5 - f64::from(n);
            let now = self.seen(angle, across);
            if pymod(before - now, RUNNING) == 1 {
                steps += 1;
                marks.push((((across + 0.5) * stretch).ln(), f64::from(-steps)));
            } else if now != before {
                break;
            }
            before = now;
        }
        if marks.len() < 2 {
            return (None, last_n);
        }
        let (low, one) = *marks.last().unwrap_or(&(0.0, 0.0));
        let (high, other) = *marks.first().unwrap_or(&(0.0, 0.0));
        ((high - low != 0.0).then_some((other - one) / (high - low)), last_n)
    }

    fn rays_at_edge(&mut self) -> (Vec<f64>, Vec<Ray>) {
        let mut lines = Vec::with_capacity(HIGH as usize);
        for y in 0..HIGH {
            let angle = (f64::from(y) - MIDDLE_Y) / 127.5;
            let (pace, length) = self.pace_of(angle);
            lines.push(Line {
                angle,
                step: self.seen(angle, 127.5),
                pace,
                length,
            });
        }
        let mut groups: Vec<Vec<Line>> = vec![vec![lines[0]]];
        for pair in lines.windows(2) {
            let one = pair[0];
            let other = pair[1];
            let apart = pymod(other.step - one.step + 7, RUNNING) - 7;
            let differ = match (one.pace, other.pace) {
                (Some(a), Some(b)) => (a / b).ln().abs() > 0.35,
                _ => false,
            };
            if apart.abs() > 1 || differ {
                groups.push(Vec::new());
            }
            if let Some(last) = groups.last_mut() {
                last.push(other);
            }
        }
        self.paces = lines
            .iter()
            .filter_map(|line| line.pace)
            .collect();
        let mut edges = Vec::new();
        let mut rays = Vec::new();
        self.slants = Vec::new();
        let paces = self.paces.clone();
        for group in &groups {
            let mut known: Vec<f64> = group.iter().filter_map(|line| line.pace).collect();
            known.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let pace = if !known.is_empty() {
                known[known.len() / 2]
            } else {
                self.chance.choice(&paces)
            };
            let middle_line = group[group.len() / 2];
            let angle = middle_line.angle;
            let step = middle_line.step;
            let slant = self.slant_of(group, pace);
            let far = 127.5 * (1.0 + angle * angle).sqrt();
            let mut within = 0.5;
            for n in 1..60 {
                if self.seen(angle, 127.5 - f64::from(n)) != step {
                    within = (pace * (127.5 / (127.5 - f64::from(n) + 0.5)).ln()).min(0.95);
                    break;
                }
            }
            rays.push(Ray {
                first: f64::from(step) + within - pace * far.ln(),
                pace,
                middle: angle,
                slant,
            });
            edges.push(group[0].angle - 0.5 / 127.5);
        }
        (edges, rays)
    }

    fn slant_of(&mut self, group: &[Line], pace: f64) -> f64 {
        if group.len() < 4 {
            return 0.0;
        }
        let mut steps = Vec::new();
        let mut at = 0i32;
        for pair in group.windows(2) {
            steps.push(at);
            at += pymod(pair[1].step - pair[0].step + 7, RUNNING) - 7;
        }
        steps.push(at);
        let plain: Vec<f64> = steps
            .iter()
            .zip(group.iter())
            .map(|(step, line)| {
                f64::from(*step) - pace * (1.0 + line.angle * line.angle).sqrt().ln()
            })
            .collect();
        let middle: f64 = group.iter().map(|line| line.angle).sum::<f64>() / group.len() as f64;
        let mean: f64 = plain.iter().sum::<f64>() / plain.len() as f64;
        let numerator: f64 = group
            .iter()
            .zip(plain.iter())
            .map(|(line, step)| (line.angle - middle) * (step - mean))
            .sum();
        let denominator: f64 = group
            .iter()
            .map(|line| (line.angle - middle).powi(2))
            .sum();
        let slant = numerator / denominator;
        let width = group[group.len() - 1].angle - group[0].angle;
        self.slants.push(slant * width);
        slant
    }

    fn grow(&mut self, across_most: f64, widths: &[f64]) {
        let lowest = self.edges[0];
        let highest = -self.edges[0];
        let mean = widths.iter().sum::<f64>() / widths.len() as f64;
        let many = ((highest - lowest) / mean * 1.5) as usize;
        let mut places: Vec<f64> = (0..many)
            .map(|n| (self.chance.random() + n as f64) / many as f64)
            .collect();
        self.chance.shuffle(&mut places);
        for (n, place) in places.into_iter().enumerate() {
            let tip = 129.0
                * (across_most / 129.0)
                    .powf(0.9 * (n as f64 + self.chance.random()) / many as f64);
            let whole = tip * self.chance.uniform(1.15, 1.7);
            let width = (self.chance.choice(widths) * self.chance.uniform(0.5, 1.0)
                * (129.0 / tip).powf(0.5))
                .max(5.0 / whole);
            let pace = self.chance.choice(&self.paces) * self.chance.uniform(0.85, 1.15);
            let lean = self.chance.uniform(0.2, 0.8);
            let angle = lowest + (highest - lowest) * place;
            let slant = self.chance.choice(&[-1.0, 1.0]) * self.chance.uniform(1.0, 3.5) / width;
            let first = self.chance.uniform(0.0, f64::from(RUNNING));
            self.new.push(NewRay {
                tip,
                whole,
                middle: angle,
                before: width * lean,
                after: width * (1.0 - lean),
                ray: Ray {
                    first,
                    pace,
                    middle: angle,
                    slant,
                },
            });
        }
        self.new.sort_by(|a, b| {
            a.tip
                .partial_cmp(&b.tip)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    fn step(&self, across: f64, down: f64) -> i32 {
        let angle = down / across;
        let far = across.hypot(down);
        for one in self.new.iter().rev() {
            if across > one.tip {
                let share = ((across - one.tip) / (one.whole - one.tip)).min(1.0);
                if one.middle - one.before * share < angle
                    && angle <= one.middle + one.after * share
                {
                    return one.ray.step(far, angle);
                }
            }
        }
        let index = self
            .edges
            .partition_point(|edge| *edge <= angle)
            .saturating_sub(1)
            .min(self.rays.len().saturating_sub(1));
        self.rays
            .get(index)
            .map_or(0, |ray| ray.step(far, angle))
    }
}

fn without_specks(rows: &[Vec<i32>]) -> Vec<Vec<i32>> {
    let alike = |one: i32, other: i32| -> bool {
        pymod(step_of(one) - step_of(other) + 1, RUNNING) <= 2
    };
    let mut clean = rows.to_vec();
    if rows.len() < 3 || rows[0].len() < 3 {
        return clean;
    }
    for y in 1..(HIGH - 1) as usize {
        for x in 1..rows[0].len() - 1 {
            let beside = [
                rows[y - 1][x],
                rows[y + 1][x],
                rows[y][x - 1],
                rows[y][x + 1],
            ];
            if !beside.iter().any(|dot| alike(rows[y][x], *dot)) {
                clean[y][x] = dot_of(step_of(clean[y - 1][x]), rows[y][x] / 16);
            }
        }
    }
    clean
}

pub fn burst(dots: &[u8], columns: i32) -> Vec<Vec<Vec<i32>>> {
    let mut sides = Vec::new();
    for (hand, seed) in [(-1i32, 3i64), (1, 8)] {
        let mut side = Burst::new(dots, hand, seed);
        let widths: Vec<f64> = side
            .edges
            .iter()
            .enumerate()
            .map(|(index, before)| {
                let after = side
                    .edges
                    .get(index + 1)
                    .copied()
                    .unwrap_or(-side.edges[0]);
                after - before
            })
            .collect();
        side.grow(127.5 + f64::from(columns.min(SEEN)), &widths);
        let mut rows: Vec<Vec<i32>> = Vec::with_capacity(HIGH as usize);
        for y in 0..HIGH {
            let palette = PALETTES[usize::from(f64::from(y) > MIDDLE_Y)]
                [usize::from(hand > 0)];
            let mut row: Vec<i32> = (0..columns)
                .map(|n| {
                    dot_of(
                        side.step(128.5 + f64::from(n), f64::from(y) - MIDDLE_Y),
                        palette,
                    )
                })
                .collect();
            if hand < 0 {
                row.reverse();
            }
            rows.push(row);
        }
        sides.push(without_specks(&rows));
    }
    sides
}

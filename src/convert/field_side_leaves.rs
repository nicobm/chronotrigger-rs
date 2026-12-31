//! `field_side_leaves.py`: leaves that the original's screen cuts off.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::convert::field_side_growth::{crowns, edges, put, runs, seen};
use crate::convert::field_side_noise::{dot_number, rough};
use crate::convert::field_sides::{Side, DOTS};
use crate::convert::pymath::{pymod, pydiv, pyround_i32};

const RIMS: [[i32; 4]; 2] = [[186, 206, 68, 106], [56, 84, 78, 130]];
const RIM: i32 = 15;
const DARK: i32 = 113;
const OWN_ENDS: i32 = 72;
const CROWNS: [(i32, i32, i32, i32); 2] = [(2, 0, 112, 9), (3, 128, 168, 4)];
const LOOSE: [(i32, i32); 4] = [(2, 2), (2, 3), (3, 8), (3, 9)];
const CROWN: (i32, i32, i32, i32, i32) = (81, 192, 544, 112, 74);
const GRASS: [( (i32, i32), i32); 4] = [
    ((0, 0), 12),
    ((1, 0), 13),
    ((0, 1), 28),
    ((1, 1), 29),
];
const WHOLE: usize = 3500;

pub fn has_cuts(place: u16) -> bool {
    !cuts_for(place).is_empty()
}

pub fn has_groves(place: u16) -> bool {
    !groves_for(place).is_empty()
}

fn cuts_for(place: u16) -> &'static [(i32, i32)] {
    match place {
        0x02A => &[(-92, 190)],
        0x02B => &[(205, 570), (176, 614), (-95, 338), (-235, 268)],
        _ => &[],
    }
}

fn groves_for(place: u16) -> &'static [(i32, i32)] {
    match place {
        0x125 => &[
            (-112, 236),
            (-176, 500),
            (104, 566),
            (150, 690),
            (60, 770),
            (-96, 830),
        ],
        0x126 => &[
            (130, 118),
            (84, 330),
            (160, 420),
            (110, 560),
            (-150, 300),
            (-120, 640),
            (-60, 850),
            (150, 760),
        ],
        _ => &[],
    }
}

pub fn thicket(side: &mut Side) {
    let rows: BTreeSet<i32> = side
        .cells
        .keys()
        .filter(|(column, _)| *column == side.last + 1)
        .map(|(_, row)| *row)
        .collect();
    let Some(&first_row) = rows.iter().next() else {
        return;
    };
    let last_row = *rows.iter().next_back().unwrap_or(&first_row);
    let top = first_row * DOTS;
    let foot = (last_row + 1) * DOTS;
    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    let colour_parts = |dot: i32| -> [i32; 3] {
        let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
        [
            colour & 31,
            (colour >> 5) & 31,
            (colour >> 10) & 31,
        ]
    };
    let light = |x: i32, y: i32| -> i32 {
        let dot = seen(side, &[0, 1], x, y).0;
        if dot == 0 {
            return 0;
        }
        colour_parts(dot).iter().sum()
    };
    let leafy = |x: i32, y: i32| -> bool {
        let dot = seen(side, &[0, 1], x, y).0;
        let [red, green, blue] = colour_parts(dot);
        green > red && green >= blue && red + green + blue > 9
    };
    for (on_left, edge, out) in edges(side, 0) {
        let flag = i64::from(on_left);
        let [first, last, rim_top, rim_foot] = RIMS[usize::from(on_left)];
        let mut rims: Vec<Vec<i32>> = Vec::new();
        for y in rim_top..rim_foot {
            let across: Vec<i32> = if out > 0 {
                (first..last).collect()
            } else {
                ((first..last).rev()).collect()
            };
            if let Some(begins) = across.into_iter().find(|x| leafy(*x, y)) {
                rims.push(
                    (0..RIM)
                        .map(|far| seen(side, &[0, 1], begins + out * far, y).0)
                        .collect(),
                );
            }
        }
        let ground: Vec<bool> = (top..foot)
            .map(|y| {
                (0..4).any(|back| {
                    let x = edge - out * back;
                    light(x, y) > 6 && !leafy(x, y)
                })
            })
            .collect();
        for x in 1..=side.columns * DOTS {
            for y in OWN_ENDS..foot {
                new.insert((edge + out * x, y), DARK);
            }
        }
        if rims.is_empty() {
            continue;
        }
        for (start, end) in runs(&ground, 12) {
            if end - start < 24 {
                continue;
            }
            let mut y = start - 3;
            let mut arc = 0i32;
            while y < end + 3 {
                let high = 28
                    + pyround_i32(
                        11.0 * dot_number(61 + flag, i64::from(arc), 1),
                    );
                let deep = 10.0
                    + 4.0 * dot_number(67 + flag, i64::from(arc), 2);
                let begin = pyround_i32(
                    (rims.len() - 1) as f64
                        * dot_number(71 + flag, i64::from(arc), 3).abs(),
                );
                let limit = high.min(end + 3 - y);
                for row in 0..limit {
                    let along = (f64::from(row) + 0.5) / f64::from(high) * 2.0 - 1.0;
                    let to_end = (y + row - start + 3).min(end + 2 - y - row);
                    let inner = pyround_i32(
                        deep * along * along
                            + 2.0
                                * rough(
                                    73 + flag,
                                    f64::from(y + row) / 3.0,
                                    0.0,
                                    2,
                                    0.55,
                                ),
                    );
                    let far = 1 + pydiv(to_end, 2).min(2 + inner);
                    let rim = &rims[pymod(begin + row, rims.len() as i32) as usize];
                    let upper = RIM.min(4 + to_end * 2);
                    for more in 1..upper {
                        new.insert(
                            (
                                edge + out * (far + more - 1),
                                top + y + row,
                            ),
                            rim.get(more as usize).copied().unwrap_or(0),
                        );
                    }
                    for back in 1..far {
                        let dot = seen(
                            side,
                            &[0, 1],
                            edge - out * (back + 5),
                            top + y + row,
                        )
                        .0;
                        new.insert((edge + out * back, top + y + row), dot);
                    }
                }
                y += high;
                arc += 1;
            }
        }
    }
    put(side, 1, &new, Some(1), None);
}

pub fn hedge(side: &mut Side) {
    let leaves = 5;
    let Some(&(layout, x, y)) = side.cells.get(&(side.last + 2, 1)) else {
        return;
    };
    for (column, row) in LOOSE {
        side.cells.insert(
            (side.last + column, row),
            (layout, x, y + pymod(row, 2)),
        );
        for layer in side.layers.clone() {
            side.mended.remove(&(layer, side.last + column, row));
        }
    }
    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    let mut arc = 0i32;
    for (column, y0, foot, most) in CROWNS {
        let edge = (side.last + column) * DOTS;
        let mut y = y0;
        while y < foot {
            let high = (22 + pyround_i32(7.0 * dot_number(81, i64::from(arc), 1))).min(foot - y);
            let deep = f64::from(most) + 3.0 * dot_number(83, i64::from(arc), 2);
            let from_x = edge - 17 - pyround_i32(5.0 * dot_number(89, i64::from(arc), 1));
            for row in 0..high {
                let along = (f64::from(row) + 0.5) / f64::from(high) * 2.0 - 1.0;
                let far = 1 + pyround_i32(
                    deep * (1.0 - along * along).sqrt()
                        + 1.5
                            * rough(
                                87,
                                f64::from(y + row) / 2.0,
                                0.0,
                                2,
                                0.55,
                            ),
                );
                for out in 0..far {
                    let dot = seen(side, &[0, 1], from_x + out, y + row).0;
                    if dot / DOTS == leaves {
                        new.insert((edge + out, y + row), dot);
                    }
                }
            }
            y += high;
            arc += 1;
        }
    }
    put(side, 1, &new, Some(1), None);
}

pub fn boughs(side: &mut Side) {
    let (layout, left, top, wide, high) = CROWN;
    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    for (to_x, to_y) in cuts_for(side.place).iter().copied() {
        for y in 0..high {
            for x in 0..wide {
                let look = side.look_of(
                    0,
                    (
                        layout,
                        pydiv(left + x, DOTS),
                        pydiv(top + y, DOTS),
                    ),
                );
                let dot = look.dots[pymod(top + y, DOTS) as usize]
                    [pymod(left + x, DOTS) as usize];
                if dot != 0
                    && f64::from(y)
                        < f64::from(high) - 6.0
                            + 5.0
                                * rough(
                                    141,
                                    f64::from(x) / 5.0,
                                    0.0,
                                    2,
                                    0.55,
                                )
                {
                    new.insert((to_x + x, to_y + y), dot);
                }
            }
        }
    }
    put(side, 0, &new, Some(1), None);
}

pub fn meadows(side: &mut Side) {
    let mut tiles: HashMap<i32, (i32, i32, i32)> = HashMap::new();
    for source in side.cells.values() {
        if side.number(0, *source) == 0 {
            tiles.insert(side.number(1, *source), *source);
        }
    }
    let mut grass: HashMap<(i32, i32), Vec<Vec<i32>>> = HashMap::new();
    for (at, number) in GRASS {
        if let Some(source) = tiles.get(&number) {
            grass.insert(at, side.look_of(1, *source).dots.clone());
        }
    }
    let mut plain: HashSet<i32> = HashSet::new();
    for look in grass.values() {
        for line in look {
            for dot in line {
                plain.insert(*dot);
            }
        }
    }
    let plain_dot = |x: i32, y: i32| -> i32 {
        let key = (pydiv(x, DOTS).rem_euclid(2), pydiv(y, DOTS).rem_euclid(2));
        grass
            .get(&key)
            .and_then(|look| {
                look.get(pymod(y, DOTS) as usize)
                    .and_then(|line| line.get(pymod(x, DOTS) as usize))
                    .copied()
            })
            .unwrap_or(0)
    };
    let is_ground = |dot: i32| -> bool {
        let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
        let green = (colour >> 5) & 31;
        let blue = (colour >> 10) & 31;
        let palette = dot / DOTS;
        (palette == 2 || palette == 6)
            && f64::from(blue) * 2.4 < f64::from(green)
    };
    let mut things: HashMap<(i32, i32), bool> = HashMap::new();
    let inside_start = side.first * DOTS - 8;
    let inside_end = side.last * DOTS + DOTS + 8;
    let keys: Vec<(i32, i32)> = side.cells.keys().copied().collect();
    for (column, row) in keys {
        for y in row * DOTS..row * DOTS + DOTS {
            for x in column * DOTS..column * DOTS + DOTS {
                let dot = seen(side, &[0, 1], x, y).0;
                if !plain.contains(&dot) {
                    things.insert((x, y), is_ground(dot));
                }
            }
        }
    }
    let mut left: HashSet<(i32, i32)> = things.keys().copied().collect();
    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    let near: Vec<(i32, i32)> = (-3..=3)
        .flat_map(|x| (-3..=3).map(move |y| (x, y)))
        .collect();
    while let Some(start) = left.iter().next().copied() {
        left.remove(&start);
        let mut reach = vec![start];
        let mut thing = vec![start];
        while let Some((x, y)) = reach.pop() {
            for (right, down) in &near {
                let at = (x + right, y + down);
                if left.remove(&at) {
                    thing.push(at);
                    reach.push(at);
                }
            }
        }
        let rock = thing
            .iter()
            .filter(|at| !things.get(*at).copied().unwrap_or(false))
            .count();
        if rock > 0
            && rock < WHOLE
            && !thing
                .iter()
                .any(|(x, _)| *x >= inside_start && *x < inside_end)
        {
            for at in thing {
                new.insert(at, plain_dot(at.0, at.1));
            }
        }
    }
    put(side, 1, &new, Some(1), None);

    let mut new: HashMap<(i32, i32), i32> = HashMap::new();
    let stamps = crowns(side);
    for (number, (out, middle)) in groves_for(side.place).iter().copied().enumerate() {
        let trees = 2 + (number as i32) % 3;
        for tree in 0..trees {
            let stamp = &stamps[(number + tree as usize) % stamps.len()];
            let width = stamp.first().map_or(0, Vec::len) as i32;
            let base = if out < 0 {
                side.first * DOTS
            } else {
                side.last * DOTS + DOTS
            };
            let left_x = base + out - width / 2
                + pyround_i32(
                    26.0 * dot_number(131, number as i64, i64::from(tree)),
                );
            let top = middle
                + (tree * 2 - trees) * 12
                + pyround_i32(
                    5.0 * dot_number(137, number as i64, i64::from(tree)),
                );
            for (down, line) in stamp.iter().enumerate() {
                for (across, dot) in line.iter().enumerate() {
                    if *dot != 0 {
                        new.insert(
                            (left_x + across as i32, top + down as i32),
                            *dot,
                        );
                    }
                }
            }
        }
    }
    put(side, 1, &new, Some(1), None);
}

//! `field_side_more.py`: the Epoch's hangar, a cave of sand, the Blackbird's scaffold and mast, and the Black Omen's shafts.

use std::collections::HashMap;
use std::rc::Rc;

use crate::convert::cpython_random::PyRandom;
use crate::convert::field_sides::{Look, Side, DOTS};
use crate::convert::pymath::{pymod, pydiv, pyround_i32};

const HANGAR: i32 = 170;
const WIDE: i32 = 18;
const FLOOR: [(i32, i32); 25] = [
    (3, 6),
    (4, 6),
    (8, 6),
    (9, 6),
    (2, 8),
    (3, 8),
    (4, 8),
    (6, 8),
    (7, 8),
    (8, 8),
    (9, 8),
    (6, 5),
    (7, 5),
    (3, 9),
    (4, 9),
    (0, 13),
    (1, 13),
    (2, 13),
    (9, 13),
    (12, 13),
    (4, 7),
    (13, 7),
    (14, 7),
    (11, 8),
    (14, 13),
];

type Cells = HashMap<(i32, i32), (i32, i32, i32)>;

fn laid(cells: &Cells) -> String {
    let mut rows: Vec<((i32, i32), (i32, i32, i32))> = cells
        .iter()
        .map(|(at, of)| (*at, *of))
        .collect();
    rows.sort_by_key(|((column, row), _)| (*row, *column));
    let parts: Vec<String> = rows
        .iter()
        .map(|((column, row), (layout, of_column, of_row))| {
            format!(
                "{},{},{},{},{},1,1",
                layout, of_column, of_row, column, row
            )
        })
        .collect();
    parts.join("; ")
}

fn hangar() -> String {
    let mut cells: Cells = HashMap::new();
    for far in 1..=WIDE {
        for (column, wall) in [(-far, 0), (15 + far, 15)] {
            for row in 0..16 {
                let up = row - far;
                let of = if up < 1 {
                    (0, 0)
                } else if up < 6 {
                    (wall, up)
                } else {
                    let index = pymod(
                        column * 7 + row * 11 + column * row * 3 + row / 3,
                        FLOOR.len() as i32,
                    ) as usize;
                    FLOOR[index]
                };
                cells.insert((column, row), (HANGAR, of.0, of.1));
            }
        }
    }
    let extras: [(i32, i32, i32, i32); 13] = [
        (-1, 9, 15, 9),
        (-1, 10, 15, 10),
        (-1, 11, 15, 11),
        (-1, 12, 1, 6),
        (16, 9, 0, 9),
        (-5, 12, 5, 3),
        (-5, 13, 5, 6),
        (-5, 14, 5, 14),
        (-5, 15, 5, 15),
        (20, 11, 5, 3),
        (20, 12, 5, 6),
        (20, 13, 13, 9),
        (20, 14, 13, 8),
    ];
    let _ = extras;
    for (column, row, of_col, of_row) in extras {
        cells.insert((column, row), (HANGAR, of_col, of_row));
    }
    for row in 10..16 {
        cells.insert((16, row), (HANGAR, 0, 10));
    }
    cells.insert((20, 15), (HANGAR, 13, 12));
    laid(&cells)
}

const SCAFFOLD: i32 = 50;
const WING: i32 = 171;
const RIGHT_WING: [i32; 18] = [
    29, 30, 29, 30, 29, 30, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40,
];

fn scaffold() -> String {
    let mut cells: Cells = HashMap::new();
    for (n, column) in RIGHT_WING.iter().copied().enumerate() {
        for row in 0..5 {
            if row < 2 || n > 6 {
                cells.insert((16 + n as i32, row), (WING, column, 24 + row));
            }
        }
    }
    let entries: [(i32, i32, i32); 10] = [
        (16, 6, 2),
        (17, 5, 2),
        (18, 6, 2),
        (19, 5, 2),
        (20, 6, 2),
        (16, 9, 3),
        (17, 10, 3),
        (18, 6, 3),
        (19, 7, 3),
        (20, 8, 3),
    ];
    for (column, of0, of1) in entries {
        cells.insert((column, of1), (SCAFFOLD, of0, of1));
    }
    for row in 4..32 {
        let mut near = if row < 10 { row + 3 } else { row - 3 };
        let bays: &[Option<i32>];
        if row < 19 {
            bays = &[Some(9), Some(10), Some(6), Some(7), Some(8)];
        } else if row < 22 {
            bays = &[Some(11), Some(9), Some(10), Some(7), Some(8)];
        } else {
            cells.insert((16, row), (SCAFFOLD, 14, 4 + (row - 22) % 12));
            bays = &[None, Some(8), Some(9), Some(10)];
            near = if row > 24 { row - 3 } else { row + 3 };
        }
        for (n, column) in bays.iter().enumerate() {
            if let Some(column) = column {
                cells.insert((16 + n as i32, row), (SCAFFOLD, *column, near));
            }
        }
    }
    for row in 0..5 {
        for column in -1..4 {
            cells.insert((column - 4, row), (WING, column + 9, row + 24));
        }
    }
    laid(&cells)
}

fn turned(side: &mut Side, column: i32, row: i32, from_column: i32, from_row: i32) {
    let look = side.look(0, from_column, from_row);
    let dots: Vec<Vec<i32>> = look
        .dots
        .iter()
        .map(|line| line.iter().rev().copied().collect())
        .collect();
    let cells = [1usize, 0, 3, 2]
        .iter()
        .map(|n| {
            let cell = look.cells[*n];
            (cell.0, cell.1, cell.2, i32::from(cell.3 == 0), cell.4)
        })
        .collect();
    side.mended
        .insert((0, column, row), Rc::new(Look { dots, cells }));
}

fn beam_ends(side: &mut Side) {
    for (column, row, from_column, from_row) in [
        (21, 2, 4, 2),
        (22, 2, 3, 2),
        (21, 3, 5, 3),
        (22, 3, 4, 3),
    ] {
        turned(side, column, row, from_column, from_row);
    }
    for row in 4..13 {
        for far in 0..3 {
            turned(side, 21 + far, row, 5 - far, row);
        }
    }
    for row in 13..22 {
        turned(side, 21, row, 5, row);
    }
    for row in 22..32 {
        turned(side, 20, row, 7, row);
    }
}

const PIT: i32 = 112;
const CAVE: i32 = 43;
const NEXT_CAVE: i32 = 22;
const SAND: [i32; 8] = [295, 296, 297, 298, 311, 312, 313, 314];
const ROCK_TOP: i32 = 176;
const ROCK_FOOT: i32 = 240;
const ROCK_END: i32 = 27;
const ROCK_FROM: (i32, i32) = (117, 95);

fn sand(side: &mut Side) {
    let columns = side.beside();
    for column in columns {
        let mut there = CAVE;
        let mut from_column = column - side.first + 25;
        if column > side.last {
            there = NEXT_CAVE;
            from_column = column - side.last + 5;
        }
        for row in side.top..side.top + side.rows {
            let mut source = (there, from_column, row + 8);
            if side.number(0, source) != 0 || !SAND.contains(&side.number(1, source)) {
                source = (
                    PIT,
                    pymod(column, 16),
                    if pymod(row, 16) != 0 {
                        14 + pymod(row, 2)
                    } else {
                        0
                    },
                );
                if side.number(0, source) != 0 {
                    source = (PIT, pymod(column, 8) + 5, source.2);
                }
            }
            side.cells.insert((column, row), source);
        }
    }
}

fn rock(side: &mut Side) {
    let (from_x, lower) = ROCK_FROM;
    let mut dots: HashMap<(i32, i32), i32> = HashMap::new();
    for n in 0..ROCK_END {
        let like = 255 - pymod(n, 15);
        let mut ragged = ROCK_FOOT;
        for y in ROCK_TOP..ROCK_FOOT {
            let look = side.look_of(0, (PIT, pydiv(like, DOTS), pydiv(y, DOTS)));
            if look.dots[pymod(y, DOTS) as usize][pymod(like, DOTS) as usize] != 0 {
                ragged = y;
                break;
            }
        }
        let top = ragged
            + pyround_i32(
                20.0 * (f64::from(n) / f64::from(ROCK_END)).powi(3),
            );
        for y in top..ROCK_FOOT {
            let deep = y - top;
            let own_look = side.look_of(
                0,
                (CAVE, pydiv(from_x + n, DOTS), pydiv(y + lower, DOTS)),
            );
            let own = own_look.dots[pymod(y + lower, DOTS) as usize]
                [pymod(from_x + n, DOTS) as usize];
            let value = if own != 0 && deep < 5 {
                let look = side.look_of(
                    0,
                    (PIT, pydiv(like, DOTS), pydiv(ragged + deep, DOTS)),
                );
                look.dots[pymod(ragged + deep, DOTS) as usize]
                    [pymod(like, DOTS) as usize]
            } else {
                own
            };
            dots.insert((n, y), value);
        }
    }
    for column in 0..(ROCK_END + 15) / 16 {
        for row in ROCK_TOP / 16..ROCK_FOOT / 16 {
            let base = side.look_of(0, (PIT, 15, row));
            let grid: Vec<Vec<i32>> = (0..DOTS)
                .map(|y| {
                    (0..DOTS)
                        .map(|x| {
                            dots.get(&(column * 16 + x, row * 16 + y))
                                .copied()
                                .unwrap_or(0)
                        })
                        .collect()
                })
                .collect();
            let cells = base
                .cells
                .iter()
                .map(|cell| (None, 0, cell.2, 0, 0))
                .collect();
            side.mended.insert(
                (0, side.last + 1 + column, row),
                Rc::new(Look {
                    dots: grid,
                    cells,
                }),
            );
        }
    }
}

fn cave(side: &mut Side) {
    sand(side);
    rock(side);
}

const SHAFT: i32 = 180;
const TALL_SHAFT: i32 = 181;
const STOREY: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(clippy::enum_variant_names)]
enum Bay {
    Bay,
    Other,
    Turned,
    Pipe,
    Mask,
}

impl Bay {
    fn cells(self) -> [(i32, i32, i32); 4] {
        match self {
            Bay::Bay => [
                (SHAFT, 4, 19),
                (SHAFT, 4, 20),
                (SHAFT, 4, 21),
                (SHAFT, 4, 22),
            ],
            Bay::Other => [
                (SHAFT, 4, 23),
                (SHAFT, 4, 24),
                (SHAFT, 4, 25),
                (SHAFT, 4, 26),
            ],
            Bay::Turned => [
                (SHAFT, 9, 19),
                (SHAFT, 9, 20),
                (SHAFT, 9, 21),
                (SHAFT, 9, 22),
            ],
            Bay::Pipe => [
                (SHAFT, 8, 19),
                (SHAFT, 8, 20),
                (SHAFT, 8, 21),
                (SHAFT, 8, 22),
            ],
            Bay::Mask => [
                (TALL_SHAFT, 7, 9),
                (TALL_SHAFT, 7, 10),
                (SHAFT, 9, 20),
                (SHAFT, 6, 2),
            ],
        }
    }
    fn width(self) -> i32 {
        match self {
            Bay::Pipe => 1,
            _ => 2,
        }
    }
}

fn storey(chance: &mut PyRandom, above: &[(Bay, i32)], mask: Option<i32>) -> Vec<(Bay, i32)> {
    loop {
        let mut parts: Vec<(Bay, i32)> = Vec::new();
        let mut at = 0i32;
        while at < WIDE {
            let choices = [
                Bay::Bay,
                Bay::Bay,
                Bay::Other,
                Bay::Turned,
                Bay::Turned,
                Bay::Pipe,
                Bay::Pipe,
            ];
            let mut part = chance.choice(&choices);
            if let Some(mask) = mask
                && (at == mask || at == mask + 1)
                && !parts.iter().any(|(one, _)| *one == Bay::Mask)
            {
                part = Bay::Mask;
            }
            parts.push((part, at));
            at += part.width();
        }
        let same = parts
            .iter()
            .filter(|entry| above.contains(entry))
            .count();
        let names: Vec<Bay> = parts.iter().map(|(part, _)| *part).collect();
        let in_line = names
            .windows(3)
            .any(|window| window[0] == window[1] && window[1] == window[2]);
        let pipes = names.iter().filter(|one| **one == Bay::Pipe).count();
        if at == WIDE && same < 2 && !in_line && pipes > 2 && pipes < 7 {
            return parts;
        }
    }
}

fn shaft(rows: i32, first: i32, seed: i64) -> String {
    let mut cells: Cells = HashMap::new();
    for (edge, way) in [(-WIDE, 0i32), (16, 1)] {
        let mut chance = PyRandom::new(seed + i64::from(way));
        let mut above: Vec<(Bay, i32)> = Vec::new();
        for n in 0..rows / STOREY {
            let mask = if n % 3 == way {
                Some(chance.randrange(1, 13) as i32)
            } else {
                None
            };
            above = storey(&mut chance, &above, mask);
            for (part, at) in &above {
                let part_cells = part.cells();
                let width = part.width();
                for (down, (layout, column, row)) in part_cells.iter().enumerate() {
                    for across in 0..width {
                        cells.insert(
                            (edge + at + across, pymod(first + n * STOREY + down as i32, rows)),
                            (*layout, column + across, *row),
                        );
                    }
                }
            }
        }
    }
    laid(&cells)
}

pub struct MoreSide {
    pub places: &'static [u16],
    pub layers: &'static str,
    pub first: i32,
    pub last: i32,
    pub top: i32,
    pub rows: i32,
    pub columns: i32,
    pub fill: Option<(i32, i32, i32)>,
    pub patches: String,
}

pub const AS_LAID: [u16; 6] = [0x09F, 0x16A, 0x16D, 0x063, 0x064, 0x065];

pub fn sides() -> Vec<MoreSide> {
    vec![
        MoreSide { places: &[0x16F], layers: "2", first: 0, last: 15, top: 0, rows: 16, columns: WIDE, fill: None, patches: hangar() },
        MoreSide { places: &[0x16F], layers: "3", first: 0, last: 15, top: 0, rows: 16, columns: WIDE, fill: Some((HANGAR, 0, 0)), patches: String::new() },
        MoreSide { places: &[0x16F], layers: "3", first: 16, last: 31, top: 0, rows: 16, columns: WIDE, fill: Some((HANGAR, 16, 0)), patches: String::new() },
        MoreSide { places: &[0x09F], layers: "123", first: 16, last: 31, top: 1, rows: 14, columns: WIDE, fill: Some((PIT, 0, 0)), patches: String::new() },
        MoreSide { places: &[0x16A], layers: "1", first: 0, last: 15, top: 0, rows: 32, columns: WIDE, fill: Some((SCAFFOLD, 0, 3)), patches: scaffold() },
        MoreSide { places: &[0x16D], layers: "1", first: 0, last: 15, top: 32, rows: 16, columns: WIDE, fill: Some((WING, 3, 6)), patches: "171,16,32,16,32,6,16".to_owned() },
        MoreSide { places: &[0x063, 0x19B, 0x1A1, 0x1A2], layers: "12", first: 0, last: 15, top: 0, rows: 48, columns: WIDE, fill: None, patches: shaft(48, 1, 7) },
        MoreSide { places: &[0x064, 0x1A0], layers: "1", first: 0, last: 15, top: 0, rows: 32, columns: WIDE, fill: Some((SHAFT, 11, 25)), patches: String::new() },
        MoreSide { places: &[0x064, 0x1A0], layers: "2", first: 0, last: 15, top: 0, rows: 32, columns: WIDE, fill: None, patches: shaft(32, 3, 21) },
        MoreSide { places: &[0x065], layers: "1", first: 0, last: 15, top: 0, rows: 32, columns: WIDE, fill: Some((184, 11, 25)), patches: String::new() },
        MoreSide { places: &[0x065], layers: "2", first: 0, last: 15, top: 0, rows: 32, columns: WIDE, fill: None, patches: shaft(32, 3, 41) },
    ]
}

pub const FINISHED: &[(&[u16], fn(&mut Side))] = &[
    (&[0x09F], cave),
    (&[0x16A], beam_ends),
];

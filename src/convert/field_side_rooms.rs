//! `field_side_rooms.py`: maps with many rooms and their dark, and rooms whose walls run past the edge.

use std::collections::HashSet;
use std::rc::Rc;

use crate::convert::bytes::push_number;
use crate::convert::field_side_leaves;
use crate::convert::field_sides::{Look, Side, DOTS};
use crate::convert::pymath::{pymod};
use crate::convert::CResult;

type Part = (i32, i32, i32, i32);

struct RoomSpec {
    places: &'static [u16],
    dark: (i32, i32),
    rooms: &'static [&'static [Part]],
}

static ROOMS: &[RoomSpec] = &[
    RoomSpec {
        places: &[0x047],
        dark: (32, 0),
        rooms: &[
            &[(7, 29, 0, 22)],
            &[(37, 59, 0, 22)],
            &[(7, 29, 22, 22)],
            &[(37, 59, 22, 22)],
            &[(7, 35, 44, 20)],
            &[(43, 52, 44, 20)],
        ],
    },
    RoomSpec {
        places: &[0x048],
        dark: (52, 0),
        rooms: &[
            &[(8, 47, 0, 21)],
            &[(55, 63, 0, 21)],
            &[(8, 25, 21, 27)],
            &[(34, 51, 21, 27)],
        ],
    },
    RoomSpec {
        places: &[0x196],
        dark: (0, 0),
        rooms: &[
            &[(8, 24, 0, 21)],
            &[(30, 46, 0, 21)],
            &[(8, 24, 21, 21)],
            &[(30, 46, 21, 21)],
            &[(8, 24, 42, 22)],
            &[(30, 46, 42, 22)],
        ],
    },
    RoomSpec {
        places: &[0x197],
        dark: (24, 17),
        rooms: &[
            &[(2, 17, 0, 32)],
            &[(30, 45, 0, 32)],
            &[(0, 47, 32, 25), (0, 20, 57, 7), (27, 47, 57, 7)],
            &[(21, 26, 57, 7)],
        ],
    },
    RoomSpec {
        places: &[0x1E2, 0x1E3, 0x1E4, 0x1E5],
        dark: (0, 0),
        rooms: &[
            &[(3, 12, 0, 17)],
            &[(19, 28, 0, 17)],
            &[(33, 46, 0, 17)],
            &[(49, 62, 0, 17)],
            &[(1, 14, 17, 16)],
            &[(17, 30, 17, 16)],
            &[(37, 42, 17, 16)],
            &[(53, 58, 17, 16)],
            &[(2, 12, 33, 31)],
            &[(19, 30, 33, 31)],
        ],
    },
    RoomSpec {
        places: &[0x0F9],
        dark: (34, 63),
        rooms: &[&[(32, 47, 46, 18)]],
    },
    RoomSpec {
        places: &[0x00E],
        dark: (16, 14),
        rooms: &[&[(32, 47, 0, 16)]],
    },
    RoomSpec {
        places: &[0x044],
        dark: (30, 14),
        rooms: &[&[(32, 63, 0, 33)]],
    },
    RoomSpec {
        places: &[0x0B4],
        dark: (51, 10),
        rooms: &[&[(32, 50, 0, 25)]],
    },
    RoomSpec {
        places: &[0x114],
        dark: (0, 0),
        rooms: &[&[(17, 30, 0, 16)]],
    },
    RoomSpec {
        places: &[0x10C],
        dark: (24, 22),
        rooms: &[
            &[(0, 22, 0, 48), (22, 47, 35, 13), (35, 47, 27, 8), (25, 34, 25, 10)],
            &[(26, 47, 0, 16)],
        ],
    },
    RoomSpec {
        places: &[0x0EC],
        dark: (2, 40),
        rooms: &[&[(0, 47, 0, 44), (4, 47, 44, 4)]],
    },
    RoomSpec {
        places: &[0x015, 0x026, 0x04F, 0x078],
        dark: (2, 20),
        rooms: &[
            &[(21, 42, 0, 35)],
            &[(53, 63, 0, 13)],
            &[(7, 55, 35, 29), (7, 19, 28, 7), (43, 55, 28, 7)],
        ],
    },
    RoomSpec {
        places: &[0x06E, 0x12F],
        dark: (0, 0),
        rooms: &[
            &[(6, 16, 0, 29)],
            &[(25, 33, 0, 27)],
            &[(42, 56, 0, 28)],
            &[(47, 60, 28, 10)],
            &[(45, 62, 38, 24)],
            &[(10, 41, 34, 28)],
            &[(58, 63, 0, 24)],
            &[(0, 8, 40, 24)],
        ],
    },
    RoomSpec {
        places: &[0x06D, 0x12E],
        dark: (0, 0),
        rooms: &[
            &[(8, 36, 5, 13)],
            &[(45, 63, 5, 20)],
            &[(8, 37, 23, 23)],
            &[(48, 59, 31, 13)],
            &[(8, 18, 50, 12)],
            &[(27, 37, 51, 11)],
            &[(45, 63, 54, 10)],
        ],
    },
    RoomSpec {
        places: &[0x082],
        dark: (0, 0),
        rooms: &[&[(16, 63, 0, 48)], &[(48, 63, 56, 8)]],
    },
    RoomSpec {
        places: &[0x054],
        dark: (0, 0),
        rooms: &[
            &[(6, 63, 0, 64), (0, 5, 0, 31), (0, 5, 38, 26)],
            &[(0, 5, 31, 7)],
        ],
    },
    RoomSpec {
        places: &[0x12A],
        dark: (0, 0),
        rooms: &[
            &[(0, 59, 0, 19)],
            &[(0, 63, 19, 21)],
            &[(0, 47, 40, 24)],
        ],
    },
    RoomSpec {
        places: &[0x185],
        dark: (30, 40),
        rooms: &[
            &[(0, 21, 0, 28)],
            &[(22, 42, 0, 28)],
            &[(43, 63, 0, 28)],
            &[(0, 21, 28, 24)],
            &[(48, 63, 28, 30)],
        ],
    },
];

const BESIDE: [(u16, i32, i32, i32, i32, i32, i32, i32, i32, i32); 8] = [
    (0x12A, 0, 60, 63, 0, 19, 54, 0, 4, 19),
    (0x12A, 2, 48, 63, 40, 11, 43, 40, 1, 11),
    (0x12A, 2, 48, 63, 51, 13, 42, 51, 6, 13),
    (0x185, 0, 22, 63, 0, 28, 22, 24, 42, 4),
    (0x185, 1, 0, 21, 0, 28, 0, 24, 22, 4),
    (0x185, 1, 43, 63, 0, 28, 43, 24, 21, 4),
    (0x185, 2, 0, 42, 0, 28, 0, 24, 43, 4),
    (0x185, 3, 22, 63, 28, 24, 22, 24, 42, 4),
];

const KEEP_SIDES: [u16; 3] = [0x0EC, 0x10C, 0x197];

pub fn without_sides() -> HashSet<u16> {
    let mut out = HashSet::new();
    for spec in ROOMS {
        for place in spec.places {
            if !KEEP_SIDES.contains(place) {
                out.insert(*place);
            }
        }
    }
    out
}

fn column_of(layout: i32, column: i32, row: i32, at: i32, first: i32, rows: i32) -> String {
    let mut out = String::new();
    for n in 0..rows {
        out.push_str(&format!(
            "{},{},{},{},{},1,1; ",
            layout,
            column,
            row,
            at,
            first + n
        ));
    }
    out
}

pub struct RoomSide {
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

pub const AS_LAID: &[u16] = &[
    0x143, 0x13F, 0x194, 0x134, 0x133, 0x1C9, 0x19A, 0x10C, 0x0ED, 0x086,
];

pub fn sides() -> Vec<RoomSide> {
    let mut out = Vec::new();
    out.push(RoomSide {
        places: &[0x143],
        layers: "12",
        first: 32,
        last: 47,
        top: 16,
        rows: 32,
        columns: 18,
        fill: Some((9, 0, 28)),
        patches: format!(
            "{}{}9,0,31,30,23,2,12; 9,14,31,48,23,2,12",
            column_of(9, 1, 29, 31, 16, 7),
            column_of(9, 14, 29, 48, 16, 7)
        ),
    });
    out.push(RoomSide {
        places: &[0x13F],
        layers: "12",
        first: 48,
        last: 63,
        top: 15,
        rows: 49,
        columns: 18,
        fill: Some((9, 0, 28)),
        patches: format!(
            "{}{}9,0,31,46,21,2,12; 9,14,31,64,21,2,12",
            column_of(9, 1, 29, 47, 15, 6),
            column_of(9, 14, 29, 64, 15, 6)
        ),
    });
    out.push(RoomSide {
        places: &[0x194],
        layers: "12",
        first: 0,
        last: 15,
        top: 0,
        rows: 32,
        columns: 18,
        fill: Some((179, 0, 0)),
        patches: format!(
            "{}{}",
            column_of(179, 0, 22, -1, 8, 16),
            column_of(179, 15, 22, 16, 8, 16)
        ),
    });
    out.push(RoomSide {
        places: &[0x134],
        layers: "1",
        first: 0,
        last: 15,
        top: 0,
        rows: 48,
        columns: 18,
        fill: Some((3, 4, 46)),
        patches: "3,13,8,-1,0,1,38; 3,13,2,-1,38,1,10; 3,12,5,-2,0,1,1; 3,12,9,-2,1,1,37; 3,12,9,-2,38,1,10; 3,2,0,16,0,1,48; 3,3,0,17,0,1,48".to_owned(),
    });
    out.push(RoomSide {
        places: &[0x134],
        layers: "2",
        first: 0,
        last: 15,
        top: 0,
        rows: 32,
        columns: 18,
        fill: Some((3, 0, 0)),
        patches: String::new(),
    });
    out.push(RoomSide {
        places: &[0x133],
        layers: "12",
        first: 0,
        last: 15,
        top: 0,
        rows: 14,
        columns: 18,
        fill: Some((113, 5, 4)),
        patches: "39,22,14,16,0,1,1; 89,62,47,16,1,1,1; 89,62,48,16,2,1,1; 39,21,26,16,3,1,1; 116,45,20,16,4,1,1; 56,40,62,16,5,1,1; 89,36,11,16,6,1,1; 56,42,46,16,7,1,1; 39,58,33,16,8,1,1; 43,27,10,16,9,1,1; 151,15,10,16,10,1,1; 89,30,9,16,11,1,1; 116,20,6,16,12,1,1; 89,17,18,16,13,1,1; 39,26,9,-1,0,1,1; 89,46,28,-1,1,1,1; 150,34,54,-1,2,1,1; 89,7,10,-1,3,1,1; 89,7,11,-1,4,1,1; 39,28,27,-1,5,1,1; 89,10,16,-1,6,1,1; 116,27,12,-1,7,1,1; 138,3,0,-1,8,1,1; 150,51,19,-1,9,1,1; 56,3,57,-1,10,1,1; 56,38,61,-1,11,1,1; 39,12,28,-1,12,1,1; 89,47,56,-1,13,1,1".to_owned(),
    });
    let mut c9 = String::from("21,1,2,-2,3,2,10; 21,13,2,16,3,1,10; ");
    for n in 2..7 {
        c9.push_str(&format!(
            "21,1,2,{},{},3,10; 21,11,2,{},{},3,10",
            1 - 3 * n,
            2 + n,
            11 + 3 * n,
            2 + n
        ));
        if n < 6 {
            c9.push_str("; ");
        }
    }
    out.push(RoomSide {
        places: &[0x1C9],
        layers: "12",
        first: 0,
        last: 15,
        top: 0,
        rows: 48,
        columns: 18,
        fill: Some((21, 9, 24)),
        patches: c9,
    });
    out.push(RoomSide {
        places: &[0x19A],
        layers: "12",
        first: 0,
        last: 25,
        top: 0,
        rows: 16,
        columns: 13,
        fill: Some((173, 20, 11)),
        patches: "173,22,4,26,0,4,8".to_owned(),
    });
    out.push(RoomSide {
        places: &[0x10C],
        layers: "12",
        first: 0,
        last: 47,
        top: 0,
        rows: 48,
        columns: 3,
        fill: Some((134, 24, 22)),
        patches: format!(
            "{}134,0,24,-2,24,1,1; 134,0,24,-1,24,1,1",
            column_of(134, 0, 24, -3, 24, 1)
        ),
    });
    out.push(RoomSide {
        places: &[0x0ED],
        layers: "12",
        first: 0,
        last: 31,
        top: 0,
        rows: 32,
        columns: 10,
        fill: Some((129, 24, 9)),
        patches: "128,6,36,32,18,1,12; 128,6,39,32,30,1,2".to_owned(),
    });
    out.push(RoomSide {
        places: &[0x086],
        layers: "12",
        first: 46,
        last: 63,
        top: 0,
        rows: 16,
        columns: 17,
        fill: Some((0, 0, 0)),
        patches: "0,1,0,37,0,8,16; 0,13,0,45,0,1,16".to_owned(),
    });
    out
}

const OTHER_HALVES: [(&[u16], &[(i32, i32, i32, i32, i32, i32)]); 1] = [(
    &[0x10C],
    &[(0, 25, -2, 25, 2, 14)],
)];

fn corner(turned: bool) -> Vec<(i32, i32, i32, i32, i32)> {
    let mut out = Vec::new();
    let path = (4, 5);
    for n in 0..10i32 {
        let column = if turned { -1 - n } else { 32 + n };
        let arch = if turned { 1 - n % 2 } else { 30 + n % 2 };
        let down = n / 2 * 2 + 2;
        let edge = if turned { 2 } else { 30 };
        let below = n + 1;
        let first = if turned { 3 } else { 4 };
        for row in 0..18i32 {
            if row < down {
                out.push((0, 31, 0, column, row));
            } else if row - down < 7 {
                out.push((0, arch, row - down, column, row));
            } else {
                out.push((0, 28, 6, column, row));
            }
            let like = row - below;
            if like < first + 1 {
                out.push((1, 28, 4, column, row));
            } else if (n == path.0 || n == path.1) && like > first + 1 {
                let tile = if turned {
                    if n == path.0 { 28 } else { 27 }
                } else {
                    3 + n - path.0
                };
                out.push((1, tile, 16 + row % 8, column, row));
            } else {
                let deep = like.min(if turned { 7 } else { 8 });
                out.push((1, edge, deep, column, row));
            }
        }
    }
    out
}

const DRAIN: &str = "13,24,-1,25,1,3; 13,24,-1,36,1,8; 13,26,-1,44,1,4; \
46,8,48,8,1,1; 2,37,48,9,1,6; 2,37,48,15,1,3; 2,28,48,18,1,1; 1,29,48,19,1,6; \
25,42,49,8,1,6; 6,37,49,14,1,4; 6,28,49,18,1,5; 10,43,49,23,1,2";

const UNCUT: [(u16, i32, i32); 2] = [(0x090, 66, 42), (0x090, 67, 42)];

fn aloft(side: &mut Side) {
    let dry = [2, 6];
    let black = 106;
    let last = 19;
    let foot = 14;
    let corner = (-1, 0);
    let keys: Vec<(i32, i32)> = side.cells.keys().copied().collect();
    let layers = side.layers.clone();
    for (column, row) in keys {
        if side.first - side.columns <= column
            && column < side.first
            && row < foot
            && (column, row) != corner
        {
            continue;
        }
        for layer in &layers {
            let look = side.look(*layer, column, row);
            let there = column <= last && row < foot;
            let dots = look
                .dots
                .iter()
                .map(|line| {
                    line.iter()
                        .map(|dot| {
                            if there
                                && dry.contains(&(dot / DOTS))
                                && *dot != black
                            {
                                *dot
                            } else {
                                0
                            }
                        })
                        .collect()
                })
                .collect();
            let cells = look
                .cells
                .iter()
                .map(|cell| (None, 0, cell.2, 0, 0))
                .collect();
            side.mended
                .insert((*layer, column, row), Rc::new(Look { dots, cells }));
        }
    }
}

pub fn put(side: &mut Side, place: u16) {
    for &(of, column, row) in &UNCUT {
        if of == place {
            for layer in side.layers.clone() {
                side.mended.remove(&(layer, column, row));
            }
        }
    }
    if place == 0x1EE && side.layers.contains(&0) {
        aloft(side);
    }
    if place == 0x1B4 && side.layers.contains(&0) {
        field_side_leaves::thicket(side);
    }
    if place == 0x008 && side.layers.contains(&0) {
        field_side_leaves::hedge(side);
    }
    if field_side_leaves::has_cuts(place) && side.layers.contains(&0) {
        field_side_leaves::boughs(side);
    }
    if field_side_leaves::has_groves(place) && side.layers.contains(&0) {
        field_side_leaves::meadows(side);
    }
    let mut tiles: Vec<(i32, i32, i32, i32, i32)> = Vec::new();
    if place == 0x142 {
        for turned in [true, false] {
            for tile in corner(turned) {
                tiles.push(tile);
            }
        }
    }
    if place == 0x0EC {
        for patch in DRAIN.split(';') {
            let numbers: Vec<i32> = patch
                .split(',')
                .filter_map(|part| part.trim().parse::<i32>().ok())
                .collect();
            if numbers.len() != 6 {
                continue;
            }
            let (from_x, from_y, to_x, to_y, wide, high) = (
                numbers[0], numbers[1], numbers[2], numbers[3], numbers[4], numbers[5],
            );
            for layer in 0..2i32 {
                for y in 0..high {
                    for x in 0..wide {
                        tiles.push((
                            layer,
                            from_x + x,
                            from_y + y,
                            to_x + x,
                            to_y + y,
                        ));
                    }
                }
            }
        }
    }
    for (layer, from_x, from_y, column, row) in tiles {
        let look = side.look_of(layer, (i32::from(side.layout), from_x, from_y));
        side.mended
            .insert((layer, column, row), look);
    }
    for (places, patches) in OTHER_HALVES {
        if !places.contains(&place) {
            continue;
        }
        for &(from_x, from_y, to_x, to_y, wide, high) in patches {
            for layer in side.layers.clone() {
                for y in 0..high {
                    for x in 0..wide {
                        let look = side.look_of(
                            layer,
                            (
                                i32::from(side.layout),
                                from_x + x,
                                from_y + y,
                            ),
                        );
                        let dots: Vec<Vec<i32>> = look
                            .dots
                            .iter()
                            .map(|line| line.iter().rev().copied().collect())
                            .collect();
                        let cells = [1usize, 0, 3, 2]
                            .iter()
                            .map(|n| {
                                let cell = look.cells[*n];
                                (
                                    cell.0,
                                    cell.1,
                                    cell.2,
                                    i32::from(cell.3 == 0),
                                    cell.4,
                                )
                            })
                            .collect();
                        let there = (layer, to_x + wide - 1 - x, to_y + y);
                        side.mended
                            .insert(there, Rc::new(Look { dots, cells }));
                    }
                }
            }
        }
    }
    let _ = pymod(0, 1);
}

pub fn records(places: usize) -> CResult<Vec<Vec<u8>>> {
    let mut blocks = vec![Vec::new(); places];
    for spec in ROOMS {
        for place in spec.places {
            let mut block = Vec::new();
            for (room, parts) in spec.rooms.iter().enumerate() {
                for part in parts.iter() {
                    let values = [
                        i64::from(part.0),
                        i64::from(part.1),
                        i64::from(part.2),
                        i64::from(part.3),
                        room as i64,
                        0,
                        i64::from(spec.dark.0),
                        i64::from(spec.dark.1),
                        1,
                        1,
                    ];
                    for value in values {
                        push_number(&mut block, "u8", value)?;
                    }
                    push_number(&mut block, "u16", 0)?;
                }
            }
            blocks[usize::from(*place)] = block;
        }
    }
    for &(place, room, first, last, top, rows, m0, m1, m2, m3) in &BESIDE {
        let block = &mut blocks[usize::from(place)];
        let values = [
            i64::from(first),
            i64::from(last),
            i64::from(top),
            i64::from(rows),
            i64::from(room),
            1,
            i64::from(m0),
            i64::from(m1),
            i64::from(m2),
            i64::from(m3),
        ];
        for value in values {
            push_number(block, "u8", value)?;
        }
        push_number(block, "u16", 0)?;
    }
    Ok(blocks)
}

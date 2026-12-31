//! `last_battle_eras.py`: what stands beside the pictures of other times.

use std::collections::{BTreeSet, HashMap};

pub const BOTH: i32 = 0;
pub const CELLS: i32 = 32;
pub const DOTS: i32 = 8;
pub const AROUND: i32 = 28;
pub const WIDE: i32 = CELLS + 2 * AROUND;
const FIRST_PALETTE: i32 = 2;
const NEW_TILES: i32 = 1024 + 4096;

const SHADES: [f64; 5] = [1.0, 1.0, 1.0, 0.85, 0.75];
const FILLS: [Option<i32>; 5] = [None, Some(0x842), None, None, None];

type Corner = (f64, f64);

struct EraItem {
    place: Option<u16>,
    layer: i32,
    from_x: i32,
    from_y: i32,
    wide: i32,
    high: i32,
    to_x: i32,
    to_y: i32,
    corners: Option<&'static [Corner]>,
}

static ERAS: [&[EraItem]; 5] = [
    &[
        EraItem { place: Some(0x195), layer: 1, from_x: 96, from_y: 144, wide: 64, high: 74, to_x: -112, to_y: 8, corners: None },
        EraItem { place: Some(0x1C2), layer: 2, from_x: 32, from_y: 432, wide: 64, high: 80, to_x: -206, to_y: 14, corners: None },
        EraItem { place: Some(0x144), layer: 1, from_x: 108, from_y: 28, wide: 172, high: 68, to_x: -206, to_y: 120, corners: None },
        EraItem { place: Some(0x1C2), layer: 2, from_x: 142, from_y: 6, wide: 104, high: 140, to_x: 340, to_y: 6, corners: Some(&[(2.0,0.0),(26.0,0.0),(26.0,34.0),(38.0,26.0),(62.0,42.0),(62.0,56.0),(72.0,56.0),(104.0,70.0),(104.0,140.0),(64.0,119.0),(38.0,102.0),(26.0,84.0),(2.0,84.0)]) },
        EraItem { place: Some(0x199), layer: 1, from_x: 97, from_y: 176, wide: 64, high: 80, to_x: 300, to_y: 132, corners: None },
    ],
    &[
        EraItem { place: Some(0x0A9), layer: 2, from_x: 96, from_y: 240, wide: 32, high: 48, to_x: -58, to_y: 156, corners: None },
        EraItem { place: Some(0x0A9), layer: 1, from_x: 160, from_y: 48, wide: 48, high: 80, to_x: -132, to_y: 60, corners: None },
        EraItem { place: Some(0x0A9), layer: 2, from_x: 740, from_y: 672, wide: 32, high: 192, to_x: -196, to_y: -30, corners: None },
        EraItem { place: Some(0x0A9), layer: 2, from_x: 128, from_y: 96, wide: 16, high: 32, to_x: -176, to_y: 176, corners: None },
        EraItem { place: Some(0x0A9), layer: 1, from_x: 40, from_y: 170, wide: 64, high: 72, to_x: -46, to_y: 40, corners: None },
        EraItem { place: Some(0x0A9), layer: 1, from_x: 840, from_y: 736, wide: 32, high: 64, to_x: 322, to_y: 144, corners: None },
        EraItem { place: Some(0x0A9), layer: 2, from_x: 788, from_y: 672, wide: 36, high: 144, to_x: 290, to_y: -44, corners: None },
        EraItem { place: Some(0x0A9), layer: 1, from_x: 716, from_y: 670, wide: 84, high: 128, to_x: 378, to_y: 30, corners: None },
    ],
    &[
        EraItem { place: Some(0x0D4), layer: 1, from_x: 545, from_y: 872, wide: 72, high: 74, to_x: -96, to_y: 76, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 270, from_y: 778, wide: 106, high: 92, to_x: -206, to_y: 118, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 152, from_y: 572, wide: 56, high: 68, to_x: -200, to_y: 20, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 150, from_y: 0, wide: 88, high: 56, to_x: -120, to_y: -4, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 46, from_y: 875, wide: 68, high: 54, to_x: -62, to_y: 186, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 210, from_y: 120, wide: 28, high: 26, to_x: -28, to_y: 160, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 864, from_y: 112, wide: 96, high: 48, to_x: 316, to_y: 88, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 653, from_y: 782, wide: 182, high: 122, to_x: 262, to_y: 142, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 368, from_y: 6, wide: 96, high: 92, to_x: 346, to_y: -34, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 10, from_y: 188, wide: 40, high: 92, to_x: 436, to_y: 62, corners: None },
        EraItem { place: Some(0x0D4), layer: 1, from_x: 30, from_y: 360, wide: 20, high: 24, to_x: 276, to_y: 74, corners: None },
    ],
    &[
        EraItem { place: Some(0x005), layer: 1, from_x: 64, from_y: 384, wide: 98, high: 92, to_x: -122, to_y: 96, corners: Some(&[(0.0,0.0),(96.0,0.0),(96.0,62.0),(36.0,62.0),(36.0,92.0),(0.0,92.0)]) },
        EraItem { place: Some(0x005), layer: 1, from_x: 76, from_y: 496, wide: 36, high: 82, to_x: -198, to_y: 50, corners: None },
        EraItem { place: Some(0x005), layer: 1, from_x: 96, from_y: 334, wide: 26, high: 28, to_x: -90, to_y: 30, corners: None },
        EraItem { place: Some(0x005), layer: 1, from_x: 320, from_y: 352, wide: 48, high: 34, to_x: -188, to_y: 180, corners: None },
        EraItem { place: Some(0x005), layer: 1, from_x: 640, from_y: 512, wide: 58, high: 58, to_x: 376, to_y: 24, corners: None },
        EraItem { place: Some(0x005), layer: 1, from_x: 592, from_y: 328, wide: 24, high: 80, to_x: 290, to_y: 26, corners: None },
        EraItem { place: Some(0x005), layer: BOTH, from_x: 272, from_y: 424, wide: 64, high: 80, to_x: 320, to_y: 124, corners: Some(&[(33.0,6.0),(40.0,0.0),(52.0,4.0),(46.0,8.0),(54.0,18.0),(58.0,32.0),(60.0,56.0),(62.0,72.0),(56.0,79.0),(50.0,79.0),(46.0,60.0),(18.0,60.0),(14.0,79.0),(8.0,79.0),(2.0,72.0),(4.0,56.0),(6.0,32.0),(10.0,18.0),(20.0,8.0)]) },
        EraItem { place: Some(0x005), layer: 1, from_x: 433, from_y: 448, wide: 48, high: 50, to_x: 412, to_y: 146, corners: None },
    ],
    &[
        EraItem { place: Some(0x11A), layer: BOTH, from_x: 545, from_y: 284, wide: 208, high: 132, to_x: -213, to_y: 100, corners: Some(&[(2.0,99.0),(12.0,79.0),(48.0,66.0),(52.0,49.0),(115.0,33.0),(122.0,9.0),(162.0,0.0),(195.0,9.0),(206.0,49.0),(195.0,66.0),(168.0,73.0),(148.0,89.0),(148.0,109.0),(95.0,129.0),(78.0,116.0),(55.0,136.0),(8.0,129.0)]) },
        EraItem { place: None, layer: 1, from_x: 240, from_y: 120, wide: 16, high: 136, to_x: -16, to_y: 120, corners: None },
        EraItem { place: Some(0x123), layer: 1, from_x: 224, from_y: 0, wide: 92, high: 43, to_x: -222, to_y: -4, corners: None },
        EraItem { place: Some(0x123), layer: BOTH, from_x: 799, from_y: 610, wide: 188, high: 128, to_x: -172, to_y: -30, corners: Some(&[(0.0,0.0),(188.0,0.0),(188.0,96.0),(160.0,128.0),(52.0,128.0),(50.0,82.0),(30.0,45.0),(0.0,30.0)]) },
        EraItem { place: Some(0x119), layer: 1, from_x: 48, from_y: 176, wide: 100, high: 80, to_x: 284, to_y: 152, corners: Some(&[(14.0,0.0),(100.0,0.0),(100.0,80.0),(0.0,80.0),(0.0,16.0),(14.0,16.0)]) },
        EraItem { place: Some(0x153), layer: 1, from_x: 191, from_y: 176, wide: 65, high: 48, to_x: 404, to_y: 180, corners: None },
        EraItem { place: None, layer: 1, from_x: 0, from_y: 120, wide: 40, high: 136, to_x: 256, to_y: 120, corners: None },
        EraItem { place: Some(0x119), layer: 1, from_x: 110, from_y: 48, wide: 36, high: 72, to_x: 380, to_y: 104, corners: None },
        EraItem { place: Some(0x123), layer: BOTH, from_x: 346, from_y: 16, wide: 216, high: 156, to_x: 256, to_y: -34, corners: Some(&[(0.0,0.0),(120.0,0.0),(216.0,37.0),(216.0,80.0),(160.0,92.0),(136.0,56.0),(112.0,42.0),(94.0,50.0),(82.0,74.0),(88.0,100.0),(84.0,128.0),(54.0,151.0),(0.0,141.0)]) },
    ],
];

fn inside(x: f64, y: f64, corners: &[Corner]) -> bool {
    let mut within = false;
    for index in 0..corners.len() {
        let (x1, y1) = corners[index];
        let (x2, y2) = corners[(index + 1) % corners.len()];
        if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            within = !within;
        }
    }
    within
}

fn shaded(colour: i32, much: f64) -> i32 {
    let mut out = 0i32;
    for part in [0i32, 5, 10] {
        let channel = f64::from((colour >> part) & 31);
        out |= ((channel * much + 0.5).trunc() as i32) << part;
    }
    out
}

fn laid<F: FnMut(u16, i32) -> Vec<Vec<Option<i32>>>>(
    era: usize,
    own: &[Vec<Option<i32>>],
    layer_of: &mut F,
) -> Vec<Vec<Option<i32>>> {
    let fill = FILLS[era];
    let mut rows: Vec<Vec<Option<i32>>> =
        vec![vec![fill; (WIDE * DOTS) as usize]; (CELLS * DOTS) as usize];
    for item in ERAS[era].iter().rev() {
        let (sheets, much): (Vec<Vec<Vec<Option<i32>>>>, f64) = match item.place {
            None => (vec![own.to_vec()], 1.0),
            Some(place) => {
                let layers: Vec<i32> = if item.layer == BOTH {
                    vec![0, 1]
                } else {
                    vec![item.layer - 1]
                };
                (
                    layers
                        .into_iter()
                        .map(|layer| layer_of(place, layer))
                        .collect(),
                    SHADES[era],
                )
            }
        };
        let y_start = (-item.to_y).max(0);
        let y_end = item.high.min(CELLS * DOTS - item.to_y);
        let x_start = (-AROUND * DOTS - item.to_x).max(0);
        let x_end = item.wide.min((CELLS + AROUND) * DOTS - item.to_x);
        for y in y_start..y_end {
            for x in x_start..x_end {
                if let Some(corners) = item.corners
                    && !inside(f64::from(x) + 0.5, f64::from(y) + 0.5, corners)
                {
                    continue;
                }
                for sheet in &sheets {
                    let fy = item.from_y + y;
                    let fx = item.from_x + x;
                    if fy >= 0
                        && fy < sheet.len() as i32
                        && fx >= 0
                        && fx < sheet[fy as usize].len() as i32
                        && let Some(colour) = sheet[fy as usize][fx as usize] {
                            let ty = item.to_y + y;
                            let tx = item.to_x + x + AROUND * DOTS;
                            if ty >= 0 && ty < rows.len() as i32 && tx >= 0 && tx < rows[0].len() as i32
                            {
                                rows[ty as usize][tx as usize] = Some(shaded(colour, much));
                            }
                            break;
                        }
                }
            }
        }
    }
    rows
}

fn far(one: i32, other: i32) -> i64 {
    let red = i64::from((one & 31) - (other & 31));
    let green = i64::from(((one >> 5) & 31) - ((other >> 5) & 31));
    let blue = i64::from(((one >> 10) & 31) - ((other >> 10) & 31));
    3 * red * red + 5 * green * green + 2 * blue * blue
}

fn nearest_colour(
    colour: i32,
    palette: &[i32],
    cache: &mut HashMap<i32, (i64, i32)>,
) -> (i64, i32) {
    if let Some(found) = cache.get(&colour) {
        return *found;
    }
    let mut best: Option<(i64, i32)> = None;
    for (n, own) in palette.iter().enumerate().skip(1) {
        let candidate = (far(colour, *own), n as i32);
        if best.is_none_or(|current| candidate < current) {
            best = Some(candidate);
        }
    }
    let value = best.unwrap_or((0, 0));
    cache.insert(colour, value);
    value
}

fn tile_of(
    dots: &[Option<i32>],
    colours: &[Vec<i32>],
    caches: &mut [HashMap<i32, (i64, i32)>],
) -> (usize, Vec<u8>) {
    let mut best: Option<(i64, usize, Vec<u8>)> = None;
    for (palette, table) in colours.iter().enumerate() {
        let mut cost = 0i64;
        let mut bytes = Vec::with_capacity(dots.len());
        for colour in dots {
            match colour {
                None => bytes.push(0),
                Some(value) => {
                    let (distance, index) = nearest_colour(*value, table, &mut caches[palette]);
                    cost += distance;
                    bytes.push(index as u8);
                }
            }
        }
        if best.as_ref().is_none_or(|(best_cost, _, _)| cost < *best_cost) {
            best = Some((cost, palette, bytes));
        }
    }
    match best {
        Some((_, palette, bytes)) => (palette, bytes),
        None => (0, vec![0; dots.len()]),
    }
}

pub fn wide_picture<F: FnMut(u16, i32) -> Vec<Vec<Option<i32>>>>(
    era: usize,
    cells: &[[i32; 5]],
    art: &[u8],
    colours: &[Vec<i32>],
    layer_of: &mut F,
) -> (Vec<[i32; 5]>, Vec<u8>) {
    let own_dot = |x: i32, y: i32| -> Option<i32> {
        let cell = cells[(y / DOTS * CELLS + x / DOTS) as usize];
        let tile = cell[0];
        let palette = cell[1];
        let across = cell[3];
        let down = cell[4];
        let py = if down != 0 { 7 - y % DOTS } else { y % DOTS };
        let px = if across != 0 { 7 - x % DOTS } else { x % DOTS };
        let dot = art
            .get((tile * 64 + py * 8 + px) as usize)
            .copied()
            .unwrap_or(0);
        if dot == 0 {
            None
        } else {
            colours
                .get((palette - FIRST_PALETTE) as usize)
                .and_then(|table| table.get(dot as usize))
                .copied()
        }
    };
    let own: Vec<Vec<Option<i32>>> = (0..CELLS * DOTS)
        .map(|y| {
            (0..CELLS * DOTS)
                .map(|x| own_dot(x, y))
                .collect()
        })
        .collect();
    let rows = laid(era, &own, layer_of);
    let mut caches: Vec<HashMap<i32, (i64, i32)>> =
        vec![HashMap::new(); colours.len()];
    let priorities: BTreeSet<i32> = cells.iter().map(|cell| cell[2]).collect();
    let mut front = 0i32;
    let mut front_count = 0usize;
    for priority in priorities {
        let count = cells.iter().filter(|cell| cell[2] == priority).count();
        if count > front_count {
            front_count = count;
            front = priority;
        }
    }
    let mut tiles: Vec<Vec<u8>> = Vec::new();
    let mut tile_index: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut wide = Vec::new();
    for row in 0..CELLS {
        for column in -AROUND..CELLS + AROUND {
            let left = ((column + AROUND) * DOTS) as usize;
            let mut dots = Vec::with_capacity((DOTS * DOTS) as usize);
            let mut there = Vec::new();
            for line in (row * DOTS) as usize..(row * DOTS + DOTS) as usize {
                for x in left..left + DOTS as usize {
                    dots.push(rows[line].get(x).copied().flatten());
                }
            }
            if (0..CELLS).contains(&column) {
                for line in (row * DOTS) as usize..(row * DOTS + DOTS) as usize {
                    let start = (column * DOTS) as usize;
                    for x in start..start + DOTS as usize {
                        there.push(own[line].get(x).copied().flatten());
                    }
                }
            }
            let condition = there.iter().any(Option::is_some)
                || ((0..CELLS).contains(&column)
                    && !dots
                        .iter()
                        .any(|dot| dot.is_some_and(|value| value != 0)));
            if condition {
                if (0..CELLS).contains(&column) {
                    wide.push(cells[(row * CELLS + column) as usize]);
                }
                continue;
            }
            let (palette, tile) = tile_of(&dots, colours, &mut caches);
            let index = match tile_index.get(&tile) {
                Some(index) => *index,
                None => {
                    let index = tiles.len();
                    tile_index.insert(tile.clone(), index);
                    tiles.push(tile);
                    index
                }
            };
            wide.push([
                NEW_TILES + index as i32,
                FIRST_PALETTE + palette as i32,
                front,
                0,
                0,
            ]);
        }
    }
    let art_bytes: Vec<u8> = tiles.into_iter().flatten().collect();
    (wide, art_bytes)
}

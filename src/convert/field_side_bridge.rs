//! `field_side_bridge.py`: the sky over Zenan Bridge and its capes.

use crate::convert::pymath::{pymod, pyround_i32};

pub const DOTS: i32 = 16;
pub const PATTERN: (u32, i32) = (0x020, 1);
pub const SKY: i32 = 64;
pub const LIGHT: i32 = 97;
pub const DARK: i32 = 110;
pub const MIDDLE: i32 = 28;
pub const SEA: i32 = 476;
const SHADES: [i32; 14] = [110, 109, 108, 107, 106, 105, 104, 103, 102, 101, 100, 99, 98, 97];
const CLOUD_TOP: i32 = 51;
const CLOUD_ROWS: i32 = 13;

fn cloud_shape(name: &str) -> Option<(i32, i32, i32, i32)> {
    match name {
        "dash" => Some((320, 368, 0, 0)),
        "long" => Some((160, 208, 0, 0)),
        "bank" => Some((48 - 5, 160, 0, 0)),
        "left" => Some((43, 92, 0, 16)),
        "right" => Some((74, 160, 14, 0)),
        _ => None,
    }
}
// The reference's bank tuple is (43, 160, 0, 0); corrected below.
fn cloud_shape_named(name: &str) -> (i32, i32, i32, i32) {
    match name {
        "dash" => (320, 368, 0, 0),
        "long" => (160, 208, 0, 0),
        "bank" => (43, 160, 0, 0),
        "left" => (43, 92, 0, 16),
        "right" => (74, 160, 14, 0),
        _ => (0, 0, 0, 0),
    }
}

#[derive(Clone, Copy)]
pub struct SideSpec {
    pub above: &'static [(i32, i32, i32)],
    pub below: &'static [(i32, i32, i32)],
    pub clouds: &'static [(&'static str, i32, i32)],
}

const BRIDGE_ABOVE: [(i32, i32, i32); 22] = [
    (307, 21, 0),
    (422, 17, 0),
    (535, 44, 0),
    (256, 31, 0),
    (383, 33, 0),
    (344, 24, -1),
    (496, 24, -1),
    (449, 35, -2),
    (300, 33, -2),
    (415, 23, -3),
    (533, 14, -3),
    (551, 28, -3),
    (256, 18, -3),
    (367, 18, -3),
    (385, 21, -3),
    (454, 25, -3),
    (351, 21, -3),
    (275, 30, -3),
    (479, 36, -3),
    (307, 40, -3),
    (418, 20, -1),
    (438, 20, -1),
];
const BRIDGE_BELOW: [(i32, i32, i32); 23] = [
    (563, 36, 0),
    (491, 27, 0),
    (333, 13, 0),
    (9, 36, 0),
    (48, 17, 0),
    (440, 35, 0),
    (537, 13, 0),
    (394, 36, 0),
    (542, 15, 0),
    (557, 26, 0),
    (343, 14, 0),
    (13, 33, 0),
    (46, 32, 0),
    (80, 14, 0),
    (488, 23, 0),
    (404, 22, 0),
    (428, 31, 0),
    (459, 25, 0),
    (348, 26, 0),
    (573, 14, 0),
    (536, 25, 0),
    (54, 43, 0),
    (492, 20, 0),
];
const BRIDGE_CLOUDS: [(&str, i32, i32); 7] = [
    ("bank", -5, 51),
    ("dash", 150, 49),
    ("left", 226, 51),
    ("long", 296, 47),
    ("right", 362, 51),
    ("dash", 455, 50),
    ("dash", 560, 51),
];

pub const KEPT: i32 = 28;
pub const PLAIN: i32 = 40;
const SEA_ROWS: [i32; 3] = [4, 5, 6];

const CAPE_LEFT_ABOVE_RUNS: [(i32, i32, i32); 6] = [
    (315, 14, 0),
    (329, 34, 0),
    (279, 26, 0),
    (498, 36, 0),
    (413, 43, 0),
    (537, 39, 0),
];
const CAPE_LEFT_BELOW_RUNS: [(i32, i32, i32); 9] = [
    (417, 38, 0),
    (567, 33, 0),
    (75, 19, 0),
    (503, 19, 0),
    (41, 19, 0),
    (60, 19, 0),
    (15, 12, 0),
    (538, 20, 0),
    (382, 13, 0),
];
const CAPE_RIGHT_ABOVE_RUNS: [(i32, i32, i32); 9] = [
    (243, 45, 0),
    (288, 38, 0),
    (326, 38, 0),
    (553, 27, 0),
    (436, 21, -1),
    (409, 28, -1),
    (461, 44, -1),
    (376, 30, -1),
    (541, 17, -1),
];
const CAPE_RIGHT_BELOW_RUNS: [(i32, i32, i32); 11] = [
    (351, 41, 0),
    (443, 21, 0),
    (64, 26, 0),
    (10, 19, 0),
    (469, 44, 0),
    (542, 27, 0),
    (42, 15, 0),
    (570, 30, 0),
    (25, 12, 0),
    (334, 32, 0),
    (67, 21, 0),
];
const DUSK_LEFT_ABOVE_RUNS: [(i32, i32, i32); 11] = [
    (410, 23, 0),
    (433, 35, 0),
    (575, 12, 0),
    (523, 21, -1),
    (480, 20, -1),
    (560, 12, -1),
    (344, 28, -1),
    (276, 18, -1),
    (389, 45, -1),
    (322, 15, -1),
    (433, 27, -1),
];
const DUSK_LEFT_BELOW_RUNS: [(i32, i32, i32); 10] = [
    (417, 38, 0),
    (567, 33, 0),
    (75, 19, 0),
    (503, 19, 0),
    (41, 19, 0),
    (60, 19, 0),
    (15, 12, 0),
    (538, 20, 0),
    (296, 26, 0),
    (323, 51, 0),
];
const DUSK_RIGHT_ABOVE_RUNS: [(i32, i32, i32); 11] = [
    (352, 44, 0),
    (507, 39, 0),
    (300, 12, 0),
    (443, 21, 0),
    (411, 14, -1),
    (425, 12, -1),
    (469, 37, -1),
    (283, 20, -1),
    (371, 24, -1),
    (506, 23, -1),
    (530, 42, -1),
];
const DUSK_RIGHT_BELOW_RUNS: [(i32, i32, i32); 11] = [
    (351, 41, 0),
    (443, 21, 0),
    (64, 26, 0),
    (10, 19, 0),
    (469, 44, 0),
    (542, 27, 0),
    (42, 15, 0),
    (570, 30, 0),
    (25, 12, 0),
    (334, 32, 0),
    (67, 21, 0),
];

const CAPE_LEFT_ABOVE: [(i32, i32, i32); 7] = [
    (315, 14, 0),
    (329, 34, 0),
    (279, 26, 0),
    (498, 36, 0),
    (413, 43, 0),
    (537, 39, 0),
    (64, 96, 0),
];
const CAPE_LEFT_BELOW: [(i32, i32, i32); 10] = [
    (417, 38, 0),
    (567, 33, 0),
    (75, 19, 0),
    (503, 19, 0),
    (41, 19, 0),
    (60, 19, 0),
    (15, 12, 0),
    (538, 20, 0),
    (382, 13, 0),
    (64, 96, 0),
];
const CAPE_LEFT_CLOUDS: [(&str, i32, i32); 3] = [
    ("long", 12, 49),
    ("left", 84, 51),
    ("bank", 171, 51),
];
const CAPE_RIGHT_CLOUDS: [(&str, i32, i32); 3] = [
    ("bank", -37, 51),
    ("dash", 113, 48),
    ("right", 186, 50),
];
const DUSK_LEFT_ABOVE: [(i32, i32, i32); 12] = [
    (410, 23, 0),
    (433, 35, 0),
    (575, 12, 0),
    (523, 21, -1),
    (480, 20, -1),
    (560, 12, -1),
    (344, 28, -1),
    (276, 18, -1),
    (389, 45, -1),
    (322, 15, -1),
    (433, 27, -1),
    (64, 32, 0),
];
const DUSK_LEFT_BELOW: [(i32, i32, i32); 11] = [
    (417, 38, 0),
    (567, 33, 0),
    (75, 19, 0),
    (503, 19, 0),
    (41, 19, 0),
    (60, 19, 0),
    (15, 12, 0),
    (538, 20, 0),
    (296, 26, 0),
    (323, 51, 0),
    (64, 32, 0),
];
const DUSK_LEFT_CLOUDS: [(&str, i32, i32); 6] = [
    ("long", -9, 52),
    ("bank", 235, 51),
    ("dash", 58, 83),
    ("right", 118, 66),
    ("dash", 226, 96),
    ("left", 5, 100),
];
const DUSK_RIGHT_CLOUDS: [(&str, i32, i32); 6] = [
    ("dash", -32, 51),
    ("long", 30, 71),
    ("left", 96, 99),
    ("bank", 121, 55),
    ("dash", 214, 84),
    ("long", 262, 63),
];

pub static CAPE: [SideSpec; 2] = [
    SideSpec {
        above: &CAPE_LEFT_ABOVE,
        below: &CAPE_LEFT_BELOW,
        clouds: &CAPE_LEFT_CLOUDS,
    },
    SideSpec {
        above: &CAPE_RIGHT_ABOVE_RUNS,
        below: &CAPE_RIGHT_BELOW_RUNS,
        clouds: &CAPE_RIGHT_CLOUDS,
    },
];
pub static DUSK: [SideSpec; 2] = [
    SideSpec {
        above: &DUSK_LEFT_ABOVE,
        below: &DUSK_LEFT_BELOW,
        clouds: &DUSK_LEFT_CLOUDS,
    },
    SideSpec {
        above: &DUSK_RIGHT_ABOVE_RUNS,
        below: &DUSK_RIGHT_BELOW_RUNS,
        clouds: &DUSK_RIGHT_CLOUDS,
    },
];

pub fn beside(
    sky: &[Vec<i32>],
    wide: i32,
    rows: i32,
    above: &[(i32, i32, i32)],
    below: &[(i32, i32, i32)],
    clouds: &[(&str, i32, i32)],
) -> Vec<Vec<i32>> {
    fn edge(sky: &[Vec<i32>], runs: &[(i32, i32, i32)], wide: i32, upper: bool) -> Vec<Vec<i32>> {
        let count = if upper { MIDDLE } else { SKY - MIDDLE };
        let mut rows: Vec<Vec<i32>> = vec![Vec::new(); count as usize];
        for (from_x, many, down) in runs {
            for x in *from_x..*from_x + *many {
                for (y, row) in rows.iter_mut().enumerate() {
                    let y = y as i32;
                    if upper {
                        let at = y - *down;
                        if at < MIDDLE {
                            let source = at.max(0) as usize;
                            row.push(
                                sky.get(source)
                                    .and_then(|line| line.get(x as usize))
                                    .copied()
                                    .unwrap_or(LIGHT),
                            );
                        } else {
                            row.push(LIGHT);
                        }
                    } else {
                        let at = y + MIDDLE - *down;
                        if at < CLOUD_TOP - 1 {
                            row.push(
                                sky.get(at.max(0) as usize)
                                    .and_then(|line| line.get(x as usize))
                                    .copied()
                                    .unwrap_or(DARK),
                            );
                        } else {
                            row.push(DARK);
                        }
                    }
                }
            }
        }
        let _ = wide;
        rows
    }
    let mut picture = edge(sky, above, wide, true);
    picture.extend(edge(sky, below, wide, false));
    let extra = rows - SKY;
    if extra > 0 {
        picture.extend(std::iter::repeat_n(vec![DARK; wide as usize], extra as usize));
    }
    for (name, at, top) in clouds {
        let (from_x, end_x, fades_in, fades_out) = cloud_shape_named(name);
        for y in 0..CLOUD_ROWS {
            for x in from_x..end_x {
                let bright = 1.0f64
                    .min(f64::from(x - from_x + 1) / f64::from(fades_in + 1))
                    .min(f64::from(end_x - x) / f64::from(fades_out + 1));
                let source = sky
                    .get((CLOUD_TOP + y) as usize)
                    .and_then(|line| line.get(x as usize))
                    .copied()
                    .unwrap_or(DARK);
                let base = SHADES
                    .iter()
                    .position(|shade| *shade == source)
                    .unwrap_or(0);
                let index = pyround_i32(base as f64 * bright).clamp(0, 13) as usize;
                let dot = SHADES[index];
                let target_x = at + x - from_x;
                let target_y = top + y;
                if dot != DARK
                    && target_x >= 0
                    && target_x < wide
                    && target_y < rows
                    && target_y >= 0
                {
                    picture[target_y as usize][target_x as usize] = dot;
                }
            }
        }
    }
    picture
}

fn in_shine(column: i32) -> bool {
    (29..=34).contains(&column) || (44..=53).contains(&column)
}

pub fn bridge(sky: &[Vec<i32>]) -> (Vec<Vec<i32>>, Vec<Vec<i32>>) {
    let from_x = KEPT * DOTS;
    let sky_wide = sky.first().map_or(0, Vec::len) as i32;
    let wide = sky_wide - KEPT * DOTS;
    let mut rows = beside(
        sky,
        wide,
        SKY,
        &BRIDGE_ABOVE,
        &BRIDGE_BELOW,
        &BRIDGE_CLOUDS,
    );
    for y in SEA_ROWS[0] * DOTS..SEA_ROWS[2] * DOTS + DOTS {
        let mut row = Vec::with_capacity(wide as usize);
        for x in from_x..from_x + wide {
            let column = x / DOTS;
            let index = if in_shine(column) {
                PLAIN * DOTS + x % DOTS
            } else {
                x
            };
            row.push(
                sky.get(y as usize)
                    .and_then(|line| line.get(index as usize))
                    .copied()
                    .unwrap_or(DARK),
            );
        }
        rows.push(row);
    }
    let half = wide / 2;
    let first: Vec<Vec<i32>> = rows
        .iter()
        .map(|row| row.get(half as usize..).unwrap_or(&[]).to_vec())
        .collect();
    let second: Vec<Vec<i32>> = rows
        .iter()
        .map(|row| row.get(..half as usize).unwrap_or(&[]).to_vec())
        .collect();
    (first, second)
}

pub fn cape(sky: &[Vec<i32>], sides: &[SideSpec], rows: i32) -> Vec<Vec<Vec<i32>>> {
    sides
        .iter()
        .map(|side| {
            beside(
                sky,
                BESIDE_CONST,
                rows,
                side.above,
                side.below,
                side.clouds,
            )
        })
        .collect()
}
const BESIDE_CONST: i32 = 18 * DOTS;

pub const BROKEN: (i32, i32) = (46, 55);
pub const SHORE: (i32, i32) = (64, 66);
const SHORE_TOP: i32 = 7;
const BEAM: (i32, i32, i32, i32, i32, i32) = (3, 5, 20, 25, 44, 4);

pub fn broken(
    sky: &[Vec<i32>],
    sea: &[Vec<i32>],
    shore: &[Vec<i32>],
) -> Vec<Vec<Vec<i32>>> {
    let (left, right) = bridge(sky);
    let sky_wide = sky.first().map_or(0, Vec::len) as i32;
    let turn = sky_wide / 2;
    let mut band = Vec::new();
    for index in 0..SKY.min(sky.len() as i32).min(left.len() as i32) {
        let mut row = Vec::with_capacity(sky_wide as usize);
        row.extend_from_slice(
            sky[index as usize]
                .get(..(KEPT * DOTS) as usize)
                .unwrap_or(&[]),
        );
        if let Some(line) = right.get(index as usize) {
            row.extend_from_slice(line);
        }
        if let Some(line) = left.get(index as usize) {
            row.extend_from_slice(line);
        }
        band.push(row);
    }
    let (first, last) = BROKEN;
    let beside_it = (sky_wide / DOTS - (last - first + 1)) / 2;
    let dots = |column: i32, y: i32| -> Vec<i32> {
        let row = y / DOTS;
        let line = y % DOTS;
        if y < SKY {
            let at = pymod(column * DOTS - turn, sky_wide) as usize;
            return band
                .get(y as usize)
                .and_then(|band_row| band_row.get(at..at + DOTS as usize))
                .map(<[i32]>::to_vec)
                .unwrap_or_else(|| vec![DARK; DOTS as usize]);
        }
        let (from_x, _end_x, from_y, end_y, to_x, to_y) = BEAM;
        if to_x <= column && column < first && row < to_y + end_y - from_y {
            let at = ((column - to_x + from_x) * DOTS) as usize;
            let source_y = ((row - to_y + from_y) * DOTS + line) as usize;
            return sky
                .get(source_y)
                .and_then(|sky_row| sky_row.get(at..at + DOTS as usize))
                .map(<[i32]>::to_vec)
                .unwrap_or_else(|| vec![DARK; DOTS as usize]);
        }
        if last < column && column < SHORE.0 {
            let at = (column * DOTS) as usize;
            return sky
                .get(y as usize)
                .and_then(|sky_row| sky_row.get(at..at + DOTS as usize))
                .map(<[i32]>::to_vec)
                .unwrap_or_else(|| vec![DARK; DOTS as usize]);
        }
        if SHORE.0 <= column && column < SHORE.1 && row >= SHORE_TOP {
            let at = ((column - SHORE.0) * DOTS) as usize;
            return shore
                .get(y as usize)
                .and_then(|row| row.get(at..at + DOTS as usize))
                .map(<[i32]>::to_vec)
                .unwrap_or_else(|| vec![DARK; DOTS as usize]);
        }
        sea.get(line as usize)
            .cloned()
            .unwrap_or_else(|| vec![DARK; DOTS as usize])
    };
    [first - beside_it, last + 1]
        .into_iter()
        .map(|at| {
            (0..16 * DOTS)
                .map(|y| {
                    let mut row = Vec::with_capacity((beside_it * DOTS) as usize);
                    for column in at..at + beside_it {
                        row.extend(dots(column, y));
                    }
                    row
                })
                .collect()
        })
        .collect()
}

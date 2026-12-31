//! `scene_turning.py`: the picture that turns before the stars, and the edge
//! of the planet it falls to.

use std::collections::{HashMap, HashSet};

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::scene_program::{
    dots, map_cells, words, Axis, Program, PART,
};
use crate::convert::CResult;

const TILES: u32 = 0x2D;
const TILE_LIST: u32 = 0x3F;
const LISTED_TILES: u32 = 0x42;
const STAR_TILES: u32 = 0x33;
const MAP: u32 = 0x30;
const COLOURS: u32 = 0x3C;
const SPRITE_COLOURS: u32 = 0x36;
const MAP_COLUMNS: usize = 64;
const MAP_ROWS: usize = 7;
const LISTED: usize = 0x60;
const EDGE_PARTS: u32 = 0x56FD;
const EDGE_WIDE: i32 = 96;
const EDGE_HIGH: i32 = 112;
const EDGE_TOP: i32 = 112;
const DARK_TILE: i64 = 36;
const DARK: u8 = 2;

const CENTRE_X: f64 = -230.59;
const CENTRE_Y: f64 = 301.40;
const RADIUS: f64 = 374.56;
const DRAWN_FIRST: f64 = 33.0;
const DRAWN_LAST: f64 = 51.5;
const LAP: f64 = 5.0;

const ON: [(f64, i32); 7] = [
    (2.0, 99),
    (7.0, 20),
    (0.0, 99),
    (5.0, 16),
    (1.0, 20),
    (6.5, 99),
    (3.0, 16),
];
const BACK: [(f64, i32); 3] = [(4.0, 16), (0.5, 99), (6.0, 20)];
const LEFT: i32 = -272;
const RIGHT: i32 = 176;
const TOP: i32 = -112;
const FOOT: i32 = 160;

#[derive(Clone, Copy, Debug)]
struct Piece {
    at: f64,
    way: i32,
    begin: f64,
    size: f64,
    depth: i32,
}

fn nearest(number: f64) -> i32 {
    (number + 0.5).floor() as i32
}

fn ragged(depth: f64, piece: usize) -> f64 {
    let piece = piece as f64;
    2.5 + 1.6 * (depth * 0.21 + piece * 2.1).sin() + 0.7 * (depth * 0.73 + piece).sin()
}

/// `(angle, way, first angle in the drawn arc, size, depth)`.
fn pieces() -> Vec<Piece> {
    let span = DRAWN_LAST - DRAWN_FIRST;
    let mut found = Vec::new();
    let mut at = DRAWN_LAST - LAP;
    let mut n = 0usize;
    while at < 150.0 {
        let (later, depth) = ON[n % ON.len()];
        found.push(Piece {
            at,
            way: 1,
            begin: DRAWN_FIRST + later,
            size: span - later,
            depth,
        });
        at = at + span - later - LAP;
        n += 1;
    }
    at = DRAWN_FIRST + LAP;
    n = 0;
    while at > -10.0 {
        let (later, depth) = BACK[n % BACK.len()];
        found.push(Piece {
            at,
            way: -1,
            begin: DRAWN_LAST - later,
            size: span - later,
            depth,
        });
        at -= span - later - LAP;
        n += 1;
    }
    found
}

/// The dots round the drawn piece, by their places.
fn edge_beyond(art: &HashMap<(i32, i32), u8>) -> HashMap<(i32, i32), u8> {
    let laid = pieces();
    let drawn = |angle: f64, depth: f64| -> u8 {
        let angle = angle.to_radians();
        let r = RADIUS - depth;
        let x = nearest(CENTRE_X + r * angle.cos());
        let y = nearest(CENTRE_Y - r * angle.sin());
        if (0..EDGE_WIDE).contains(&x) && y < EDGE_HIGH {
            art.get(&(x, y)).copied().unwrap_or(0)
        } else {
            DARK
        }
    };
    let beyond = |x: i32, y: i32| -> u8 {
        let across = f64::from(x) - CENTRE_X;
        let up = CENTRE_Y - f64::from(y);
        let r = across.hypot(up);
        let depth = RADIUS - r;
        let angle = up.atan2(across).to_degrees();
        let mut dot: Option<u8> = None;
        if depth < -1.5 {
            return 0;
        }
        for (n, piece) in laid.iter().enumerate() {
            let on = (angle - piece.at) * f64::from(piece.way);
            if ragged(depth, n) <= on
                && on < piece.size
                && (piece.way > 0) == (x < 0)
            {
                dot = Some(if depth < f64::from(piece.depth) {
                    drawn(piece.begin + on * f64::from(piece.way), depth)
                } else {
                    DARK
                });
            }
        }
        let run = 1.0 + 1.6 * ragged(depth, 5);
        if -run < f64::from(x) && f64::from(x) < 0.0 {
            let line = nearest(CENTRE_Y - (r * r - CENTRE_X * CENTRE_X).max(0.0).sqrt());
            if (0..EDGE_HIGH).contains(&line) {
                let column = if x > -3 { -1 - x } else { 1 };
                dot = Some(art.get(&(column, line)).copied().unwrap_or(0));
            }
        } else if y >= EDGE_HIGH && f64::from(y) < f64::from(EDGE_HIGH) + run && x >= 0 {
            let column = nearest(
                CENTRE_X
                    + (r * r - (CENTRE_Y - f64::from(EDGE_HIGH) + 1.0).powi(2)).sqrt(),
            );
            if (0..EDGE_WIDE).contains(&column) {
                dot = Some(art.get(&(column, EDGE_HIGH - 1)).copied().unwrap_or(0));
            }
        }
        match dot {
            None => DARK,
            Some(value) if value == 0 && depth > 3.0 => DARK,
            Some(value) => value,
        }
    };
    let mut field = HashMap::new();
    for y in TOP..FOOT {
        for x in LEFT..RIGHT {
            if !((0..EDGE_WIDE).contains(&x) && (0..EDGE_HIGH).contains(&y)) {
                field.insert((x, y), beyond(x, y));
            }
        }
    }
    field
}

/// Of a large sprite.
fn dot_of(tiles: &[u8], tile: i64, x: usize, y: usize) -> CResult<u8> {
    let tile = usize::try_from(tile).map_err(|_| "negative turning tile".to_owned())?;
    let index = (tile + (x >> 3) + (y >> 3) * 16) * 64 + (y & 7) * 8 + (x & 7);
    tiles
        .get(index)
        .copied()
        .ok_or_else(|| "turning tile index out of range".to_owned())
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let program = Program::new(rom)?;
    let mut turn_tiles = Vec::new();
    for byte in program.piece(TILES, None)? {
        turn_tiles.push(byte & 15);
        turn_tiles.push(byte >> 4);
    }
    pack.raw("turning_tiles", &turn_tiles, 64)?;
    let map_piece = program.piece(MAP, None)?;
    let take = (MAP_COLUMNS * MAP_ROWS).min(map_piece.len());
    let mut map_bytes = Vec::with_capacity(take * 2);
    for tile in &map_piece[..take] {
        map_bytes.push(*tile);
        map_bytes.push(0);
    }
    pack.raw("turning_map", &map_cells(&map_bytes)?, 6)?;
    pack.numbers_u16(
        "turning_colours",
        &words(&program.plain(0x20, COLOURS, None)?)?,
    )?;
    pack.numbers_u16(
        "turning_sprite_colours",
        &words(&program.plain(0x40, SPRITE_COLOURS, None)?)?,
    )?;

    let listed = program.piece(LISTED_TILES, None)?;
    let tile_list = program.plain(LISTED, TILE_LIST, None)?;
    let mut source = Vec::new();
    for tile in tile_list {
        let start = usize::from(tile) * 32;
        if start < listed.len() {
            let end = (start + 32).min(listed.len());
            source.extend_from_slice(&listed[start..end]);
        }
    }
    source.extend_from_slice(&program.piece(STAR_TILES, None)?);
    let mut tiles = dots(&source, 4)?;
    let edge = program.parts(EDGE_PARTS, Axis::U8, Axis::U8, false, true)?;
    pack.records("turning_edge", PART, &edge)?;

    let mut art: HashMap<(i32, i32), u8> = HashMap::new();
    for part in &edge {
        let px = i32::try_from(part[0]).map_err(|_| "turning part x out of range")?;
        let py = i32::try_from(part[1]).map_err(|_| "turning part y out of range")?;
        for y in 0..16usize {
            for x in 0..16usize {
                let dot = dot_of(&tiles, part[2], x, y)?;
                art.insert((px + x as i32, py + y as i32), dot);
            }
        }
    }
    let field = edge_beyond(&art);
    let rows = tiles.len() / (16 * 64);
    let mut more = 0usize;
    let mut beyond: Vec<[i64; 9]> = Vec::new();
    for top in (TOP..FOOT).step_by(16) {
        for left in (LEFT..RIGHT).step_by(16) {
            if !field.contains_key(&(left, top)) {
                continue;
            }
            let mut block = vec![vec![0u8; 16]; 16];
            let mut seen: HashSet<u8> = HashSet::new();
            for (y, row) in block.iter_mut().enumerate() {
                for (x, cell) in row.iter_mut().enumerate() {
                    let value = *field
                        .get(&(left + x as i32, top + y as i32))
                        .ok_or_else(|| "turning field block missing".to_owned())?;
                    seen.insert(value);
                    *cell = value;
                }
            }
            if seen.len() == 1 && seen.contains(&0) {
                continue;
            }
            let mut tile = DARK_TILE;
            if !(seen.len() == 1 && seen.contains(&DARK)) {
                tile = ((rows.div_ceil(2) * 2 + more / 8 * 2) * 16 + more % 8 * 2) as i64;
                more += 1;
                let tile_usize = usize::try_from(tile).map_err(|_| "bad turning tile")?;
                let needed = (tile_usize / 16 + 2) * 16 * 64;
                if needed > tiles.len() {
                    tiles.resize(needed, 0);
                }
                for (y, row) in block.iter().enumerate() {
                    for (x, value) in row.iter().enumerate() {
                        let index = (tile_usize + (x >> 3) + (y >> 3) * 16) * 64
                            + (y & 7) * 8
                            + (x & 7);
                        let slot = tiles
                            .get_mut(index)
                            .ok_or_else(|| "turning sprite tile index out of range".to_owned())?;
                        *slot = *value;
                    }
                }
            }
            beyond.push([i64::from(left), i64::from(top), tile, 0, 0, 0, 0, 1, 0]);
        }
    }
    pack.raw("turning_sprite_tiles", &tiles, 64)?;
    pack.records("turning_edge_beyond", PART, &beyond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_cover_the_arc_with_both_ways() {
        let laid = pieces();
        assert!(!laid.is_empty());
        assert!(laid.iter().any(|piece| piece.way > 0));
        assert!(laid.iter().any(|piece| piece.way < 0));
        assert_eq!(nearest(2.5), 3);
        assert_eq!(nearest(-2.5), -2);
    }
}

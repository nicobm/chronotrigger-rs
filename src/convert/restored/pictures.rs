//! `convert/restored/pictures.py`: what the restored script needs that no
//! cartridge has: two letters of the large font, and the sign for the element
//! Heaven.

use crate::convert::CResult;

pub const DASH: &str = "\
............
............
............
............
########o...
oooooooo+...
............
............
............
............
............
............";

pub const WAVE: &str = "\
............
............
............
............
.##o..#o....
#oo#o.#o....
#o..##o+....
o+...oo+....
............
............
............
............";

pub const LETTER_DOTS: &[(char, u8)] = &[('.', 0), ('o', 1), ('+', 2), ('#', 3)];
pub const COLUMNS: usize = 6;
pub const HIGH: usize = 16;
pub const TILE: usize = 8;
pub const TILE_DOTS: usize = 64;
pub const WIDE: usize = COLUMNS * TILE;
pub const FREE_ROWS: &[usize] = &[0, 13, 14, 15];
pub const STREAK: usize = 5;
pub const HEAVEN: &str = "\
.lx...lx........................................
.lx...lx........................................
.lx...lx........................................
.lx...lx..lxxx....lxxx..lx..lx..lxxx..lx.xx.....
.lx...lx.lx..lx......lx.lx..lx.lx..lx.lxx.lx....
.lxxxxxx.lxxxxx...lxxxx.lx..lx.lxxxxx.lx..lx....
.lx...lx.lx......lx..lx.lx..lx.lx.....lx..lx....
.lx...lx.lx......lx..lx..lxxx..lx.....lx..lx....
.lx...lx.lx..lx..lx..lx..lxxx..lx..lx.lx..lx....
.lx...lx..lxxx....lxxxx...lx....lxxx..lx..lx....";
pub const BODY: u8 = 15;
pub const EDGE: u8 = 1;
pub const RIM: u8 = 11;
pub const DARK: &[u8] = &[0, 1, 2, 3, 5, 6, 8, 15];
pub const FIRST_ROW: usize = 3;

#[must_use]
pub fn rows(drawing: &str) -> Vec<&str> {
    drawing.trim().split('\n').collect()
}

pub fn glyph(drawing: &str) -> CResult<Vec<u8>> {
    let mut out = Vec::new();
    for row in rows(drawing) {
        for dot in row.chars() {
            let value = LETTER_DOTS
                .iter()
                .find(|(letter, _)| *letter == dot)
                .map(|(_, value)| *value)
                .ok_or_else(|| format!("unknown drawing dot {dot:?}"))?;
            out.push(value);
        }
    }
    Ok(out)
}

fn dots(tiles: &[u8]) -> CResult<Vec<Vec<u8>>> {
    let mut out = vec![vec![0u8; WIDE]; HIGH];
    for y in 0..HIGH {
        for x in 0..WIDE {
            let index = (y / TILE * COLUMNS + x / TILE) * TILE_DOTS + y % TILE * TILE + x % TILE;
            out[y][x] = *tiles
                .get(index)
                .ok_or_else(|| format!("sign tiles too short at {index}"))?;
        }
    }
    Ok(out)
}

/// The twelve tiles of the sign, from those of the American version's.
pub fn heaven(tiles: &[u8]) -> CResult<Vec<u8>> {
    let before = dots(tiles)?;
    let mut picture = before.clone();
    for y in 0..HIGH {
        if FREE_ROWS.contains(&y) {
            continue;
        }
        let step = (y + 5) % 6;
        let row = FREE_ROWS[step.min(6 - step)];
        for (x, slot) in picture[y].iter_mut().enumerate() {
            *slot = *before[row]
                .get((x + STREAK * y) % WIDE)
                .ok_or_else(|| "wrapped sign row out of range".to_owned())?;
        }
    }
    let mut letters = Vec::new();
    for (row_index, row) in rows(HEAVEN).into_iter().enumerate() {
        let y = FIRST_ROW + row_index;
        for (column, dot) in row.chars().enumerate() {
            let x = 1 + column;
            if dot != '.' {
                let value = if dot == 'l' { EDGE } else { BODY };
                letters.push((x, y, value));
            }
        }
    }
    for &(x, y, _) in &letters {
        let neighbours = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        for (nx, ny) in neighbours {
            if nx < WIDE
                && ny < HIGH
                && !letters.iter().any(|&(lx, ly, _)| lx == nx && ly == ny)
                && DARK.contains(&picture[ny][nx])
            {
                picture[ny][nx] = RIM;
            }
        }
    }
    for &(x, y, value) in &letters {
        if x < WIDE && y < HIGH {
            picture[y][x] = value;
        }
    }
    let mut out = Vec::with_capacity(2 * COLUMNS * TILE_DOTS);
    for tile in 0..2 * COLUMNS {
        let base_y = tile / COLUMNS * TILE;
        let base_x = tile % COLUMNS * TILE;
        for y in base_y..base_y + TILE {
            for x in base_x..base_x + TILE {
                out.push(picture[y][x]);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_make_glyphs_and_heaven_tiles() {
        let dash = glyph(DASH).expect("dash");
        let wave = glyph(WAVE).expect("wave");
        assert_eq!(dash.len(), 12 * 12);
        assert_eq!(wave.len(), 12 * 12);
        assert!(dash.contains(&3));
        assert_eq!(rows(HEAVEN).len(), 10);
        let sample: Vec<u8> = (0..COLUMNS * 2 * TILE_DOTS)
            .map(|n| if n % 6 == 0 { 4 } else { 12 })
            .collect();
        let sign = heaven(&sample).expect("heaven");
        assert_eq!(sign.len(), 2 * COLUMNS * TILE_DOTS);
        assert!(sign.contains(&BODY));
    }
}

//! `field_side_noise.py`: deterministic smooth pseudo-random surfaces.

/// From -1 to 1.
#[must_use]
pub fn dot_number(shape: i64, x: i64, y: i64) -> f64 {
    let seed = (x as i128) * 374_761_393
        + (y as i128) * 668_265_263
        + (shape as i128) * 2_147_483_647
        + 12_345;
    let mut value = (seed & 0xFFFF_FFFF) as u64;
    value = ((value ^ (value >> 13)).wrapping_mul(1_274_126_177)) & 0xFFFF_FFFF;
    let top = ((value ^ (value >> 16)) & 0xFFFF) as f64;
    top / 32768.0 - 1.0
}

/// A surface through such numbers, one for each whole x and y.
#[must_use]
pub fn smooth(shape: i64, x: f64, y: f64) -> f64 {
    let column = x.floor();
    let row = y.floor();
    let mut right = x - column;
    let mut down = y - row;
    let column = column as i64;
    let row = row as i64;
    let old_right = right;
    right = old_right * old_right * (3.0 - 2.0 * old_right);
    let old_down = down;
    down = old_down * old_down * (3.0 - 2.0 * old_down);
    let above = dot_number(shape, column, row) * (1.0 - right)
        + dot_number(shape, column + 1, row) * right;
    if down == 0.0 {
        return above;
    }
    let below = dot_number(shape, column, row + 1) * (1.0 - right)
        + dot_number(shape, column + 1, row + 1) * right;
    above * (1.0 - down) + below * down
}

/// The surface with ever finer ones on it.
#[must_use]
pub fn rough(shape: i64, x: f64, y: f64, finer: usize, much: f64) -> f64 {
    let mut total = 0.0;
    let mut high = 1.0;
    let mut most = 0.0;
    let mut x = x;
    let mut y = y;
    for n in 0..finer {
        total += high * smooth(shape + n as i64, x, y);
        most += high;
        high *= much;
        x = x * 2.0 + 3.7;
        y = y * 2.0 + 1.3;
    }
    total / most
}

/// How much of the original's edge there still is so far from it.
#[must_use]
pub fn lead(far: f64, over: f64) -> f64 {
    let left = (1.0 - far / over).max(0.0);
    left * left * (3.0 - 2.0 * left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_deterministic_and_bounded() {
        for n in 0..100 {
            let value = dot_number(7, n, -n);
            assert!((-1.0..1.0).contains(&value));
        }
        assert_eq!(rough(3, 0.5, 0.25, 4, 0.55), rough(3, 0.5, 0.25, 4, 0.55));
        assert_eq!(lead(0.0, 40.0), 1.0);
        assert_eq!(lead(50.0, 40.0), 0.0);
    }
}

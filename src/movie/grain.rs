//! `movie_grain.c`: the grain of film in three layers.

#![allow(clippy::approx_constant)]

pub const GRAIN_TILE: usize = 512;
const COUNT: usize = GRAIN_TILE * GRAIN_TILE;
const MIDDLING: [f32; 3] = [2.5, 2.3, 3.1];
const DEEP: f32 = 2.5;

struct Chance {
    state: u32,
}

impl Chance {
    fn new() -> Self {
        Self { state: 0x02F6_E2B1 }
    }

    fn next(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        (self.state >> 8) as f32 / 16_777_216.0
    }
}

fn lay_cloud(film: &mut [f32], x: f32, y: f32, radius: f32) {
    let left = (x - radius).floor() as i32;
    let right = (x + radius).ceil() as i32;
    let top = (y - radius).floor() as i32;
    let bottom = (y + radius).ceil() as i32;
    for row in top..=bottom {
        for column in left..=right {
            let dx = column as f32 - x;
            let dy = row as f32 - y;
            let inside = 1.0f32 - (dx * dx + dy * dy) / (radius * radius);
            if inside > 0.0f32 {
                let at = (row & (GRAIN_TILE as i32 - 1)) as usize * GRAIN_TILE
                    + (column & (GRAIN_TILE as i32 - 1)) as usize;
                if let Some(slot) = film.get_mut(at) {
                    *slot += inside * inside;
                }
            }
        }
    }
}

/// `movie_grain`: fills a `GRAIN_TILE` square of texels with film grain.
pub fn movie_grain(texels: &mut [u32]) {
    let count = COUNT;
    let mut film = vec![0.0f32; count];
    let mut chance = Chance::new();
    for texel in texels.iter_mut().take(count) {
        *texel = 0xFF00_0000;
    }
    for (layer, middling) in MIDDLING.iter().enumerate() {
        let clouds = (DEEP * count as f32 / (3.141_59f32 * middling * middling)) as u32;
        film.fill(0.0);
        for _ in 0..clouds {
            let x = chance.next() * GRAIN_TILE as f32;
            let y = chance.next() * GRAIN_TILE as f32;
            let size = chance.next() + chance.next() + chance.next() - 1.5f32;
            lay_cloud(&mut film, x, y, middling * (0.8f32 * size).exp());
        }
        let mut sum = 0.0f64;
        let mut squares = 0.0f64;
        for value in &film {
            sum += f64::from(*value);
            squares += f64::from(*value) * f64::from(*value);
        }
        let average = (sum / count as f64) as f32;
        let mean_square = (squares / count as f64) as f32;
        let spread = (mean_square - average * average).sqrt();
        let shift = 16 - 8 * layer;
        for (n, value) in film.iter().enumerate() {
            let bright = 128.5f32 + 40.0f32 * (*value - average) / spread;
            let clamped = bright.clamp(0.0, 255.0);
            if let Some(texel) = texels.get_mut(n) {
                *texel |= (clamped as u32) << shift;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_is_deterministic_and_fills_alpha() {
        let mut a = vec![0u32; COUNT];
        let mut b = vec![0u32; COUNT];
        movie_grain(&mut a);
        movie_grain(&mut b);
        assert_eq!(a, b);
        assert!(a.iter().all(|texel| texel >> 24 == 0xFF));
        let mut min = 255u32;
        let mut max = 0u32;
        for texel in &a {
            min = min.min(*texel & 0xFF);
            max = max.max((*texel >> 16) & 0xFF);
        }
        assert!(max > 128);
        assert!(min < 128);
    }
}

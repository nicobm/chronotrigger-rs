//! A small CPython-compatible `random.Random` (MT19937) for the converter's
//! deterministic layouts.
//!
//! Python 3 seeds `random.Random` from an integer with `init_by_array` over
//! the integer's little-endian 32-bit words, then exposes `random()`,
//! `randrange`, `choice`, `shuffle` and `uniform`. The converter's world
//! helpers use those exact sequences, so this module ports them faithfully.

use crate::convert::CResult;

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_B0DF;
const UPPER_MASK: u32 = 0x8000_0000;
const LOWER_MASK: u32 = 0x7FFF_FFFF;

#[derive(Clone)]
pub struct Random {
    mt: [u32; N],
    index: usize,
}

impl Random {
    /// Equivalent to `random.Random(seed)` for a non-negative integer seed.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut key = Vec::new();
        let mut value = seed;
        loop {
            key.push((value & 0xFFFF_FFFF) as u32);
            value >>= 32;
            if value == 0 {
                break;
            }
        }
        let mut rng = Self {
            mt: [0; N],
            index: N,
        };
        rng.init_by_array(&key);
        rng
    }

    fn init_genrand(&mut self, seed: u32) {
        self.mt[0] = seed;
        for i in 1..N {
            let prev = self.mt[i - 1];
            self.mt[i] = 1_812_433_253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        self.init_genrand(19_650_218);
        let mut i = 1usize;
        let mut j = 0usize;
        let k = N.max(key.len());
        for _ in 0..k {
            let prev = self.mt[i - 1];
            let mixed = (prev ^ (prev >> 30)).wrapping_mul(1_664_525);
            self.mt[i] = (self.mt[i] ^ mixed)
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
        }
        for _ in 0..(N - 1) {
            let prev = self.mt[i - 1];
            let mixed = (prev ^ (prev >> 30)).wrapping_mul(1_566_083_941);
            self.mt[i] = (self.mt[i] ^ mixed).wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
        }
        self.mt[0] = 0x8000_0000;
    }

    fn twist(&mut self) {
        let mag = [0u32, MATRIX_A];
        for kk in 0..N {
            let y = (self.mt[kk] & UPPER_MASK) | (self.mt[(kk + 1) % N] & LOWER_MASK);
            let next = (kk + M) % N;
            self.mt[kk] = self.mt[next] ^ (y >> 1) ^ mag[(y & 1) as usize];
        }
        self.index = 0;
    }

    /// One 32-bit output of the generator (`genrand_uint32`).
    pub fn uint32(&mut self) -> u32 {
        if self.index >= N {
            self.twist();
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9D2C_5680;
        y ^= (y << 15) & 0xEFC6_0000;
        y ^= y >> 18;
        y
    }

    /// CPython's `random()`: two words into a 53-bit double.
    pub fn random(&mut self) -> f64 {
        let a = self.uint32() >> 5;
        let b = self.uint32() >> 6;
        (f64::from(a) * 67_108_864.0 + f64::from(b)) / 9_007_199_254_740_992.0
    }

    /// CPython's `getrandbits(k)` for `0 <= k <= 64`.
    pub fn getrandbits(&mut self, k: u32) -> u64 {
        if k == 0 {
            return 0;
        }
        let words = usize::try_from((k - 1) / 32 + 1).unwrap_or(1);
        let mut result = 0u64;
        for i in 0..words {
            let mut word = self.uint32();
            let remaining = k.saturating_sub((i as u32) * 32);
            if remaining < 32 {
                word >>= 32 - remaining;
            }
            result |= u64::from(word) << (32 * i);
        }
        result
    }

    /// CPython's `_randbelow_with_getrandbits(n)`.
    pub fn randbelow(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        // Deliberately `n.bit_length()`, not `(n - 1).bit_length()`: CPython
        // still draws bits for n == 1.
        let k = 64 - n.leading_zeros();
        loop {
            let r = self.getrandbits(k);
            if r < n {
                return r;
            }
        }
    }

    pub fn randrange(&mut self, stop: u32) -> u32 {
        self.randbelow(u64::from(stop)) as u32
    }

    pub fn randrange_between(&mut self, start: u32, stop: u32) -> u32 {
        start + self.randbelow(u64::from(stop.saturating_sub(start))) as u32
    }

    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.random()
    }

    pub fn choice_index(&mut self, len: usize) -> CResult<usize> {
        if len == 0 {
            return Err("choice from an empty sequence".to_owned());
        }
        let index = self.randbelow(len as u64);
        usize::try_from(index).map_err(|_| "choice index out of range".to_owned())
    }

    pub fn choice<T: Copy>(&mut self, seq: &[T]) -> CResult<T> {
        let index = self.choice_index(seq.len())?;
        seq.get(index)
            .copied()
            .ok_or_else(|| "choice index out of range".to_owned())
    }

    /// CPython's `random.shuffle`.
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        if values.len() < 2 {
            return;
        }
        for i in (1..values.len()).rev() {
            let j = self.randbelow((i + 1) as u64) as usize;
            values.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_cpython_sequences() {
        let mut zero = Random::new(0);
        assert!((zero.random() - 0.844_421_851_525_048_1).abs() < 1e-15);
        assert!((zero.random() - 0.757_954_402_940_302_5).abs() < 1e-15);
        let mut one = Random::new(1);
        assert!((one.random() - 0.134_364_244_112_401_22).abs() < 1e-15);
        assert!((one.random() - 0.847_433_736_937_232_7).abs() < 1e-15);
        let mut bits = Random::new(1);
        assert_eq!(bits.getrandbits(32), 577_090_037);
        assert!(bits.getrandbits(16) < 65_536);
        assert_eq!(bits.getrandbits(0), 0);
        let mut sampled = Random::new(4);
        assert!(sampled.randrange(32) < 32);
        assert!(sampled.uniform(0.5, 1.5) < 1.5);
    }
}

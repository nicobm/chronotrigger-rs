//! Deterministic Python-compatible `random.Random` subset used by the
//! scene generators (`scene_planes.py`, `scene_quilt.py`,
//! `scene_race_land.py`).

use crate::convert::CResult;

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_B0DF;
const UPPER_MASK: u32 = 0x8000_0000;
const LOWER_MASK: u32 = 0x7FFF_FFFF;

#[derive(Clone)]
pub struct PyRandom {
    mt: [u32; N],
    index: usize,
}

impl PyRandom {
    /// Same as `random.Random(seed)` for a non-negative integer seed.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        let mut random = Self {
            mt: [0; N],
            index: N,
        };
        // CPython turns an int seed into little-endian 32-bit words.
        // Every seed used by the converter fits in one word (or zero).
        let key = [seed];
        random.init_genrand(19_650_218);
        random.init_by_array(&key);
        random
    }

    fn init_genrand(&mut self, seed: u32) {
        self.mt[0] = seed;
        for i in 1..N {
            let previous = self.mt[i - 1];
            self.mt[i] = 1_812_433_253u32
                .wrapping_mul(previous ^ (previous >> 30))
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = N.max(key.len());
        while k > 0 {
            let previous = self.mt[i - 1];
            self.mt[i] = (self.mt[i]
                ^ (previous ^ (previous >> 30)).wrapping_mul(1_664_525))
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
            k -= 1;
        }
        let mut k = N - 1;
        while k > 0 {
            let previous = self.mt[i - 1];
            self.mt[i] = (self.mt[i]
                ^ (previous ^ (previous >> 30)).wrapping_mul(1_566_083_941))
            .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        self.mt[0] = 0x8000_0000;
        self.index = N;
    }

    fn twist(&mut self) {
        let mag = |y: u32| if y & 1 != 0 { MATRIX_A } else { 0 };
        let mut kk = 0usize;
        while kk < N - M {
            let y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
            self.mt[kk] = self.mt[kk + M] ^ (y >> 1) ^ mag(y);
            kk += 1;
        }
        while kk < N - 1 {
            let y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
            self.mt[kk] = self.mt[kk + M - N] ^ (y >> 1) ^ mag(y);
            kk += 1;
        }
        let y = (self.mt[N - 1] & UPPER_MASK) | (self.mt[0] & LOWER_MASK);
        self.mt[N - 1] = self.mt[M - 1] ^ (y >> 1) ^ mag(y);
        self.index = 0;
    }

    fn next_u32(&mut self) -> u32 {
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

    /// `random.random()`: a double in `[0.0, 1.0)`.
    pub fn random(&mut self) -> f64 {
        let a = self.next_u32() >> 5;
        let b = self.next_u32() >> 6;
        (f64::from(a) * 67_108_864.0 + f64::from(b)) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn getrandbits(&mut self, k: u32) -> u128 {
        if k == 0 {
            return 0;
        }
        let words = k.div_ceil(32);
        let mut out = 0u128;
        for word_index in 0..words {
            let left = k - word_index * 32;
            let word = if left >= 32 {
                self.next_u32()
            } else {
                self.next_u32() >> (32 - left)
            };
            out |= u128::from(word) << (word_index * 32);
        }
        out
    }

    /// `random.Random._randbelow(n)`.
    pub fn randbelow(&mut self, n: usize) -> CResult<usize> {
        if n == 0 {
            return Err("randrange() arg 1 must be > 0".to_owned());
        }
        let k = usize::BITS - n.leading_zeros();
        let mut r = self.getrandbits(k);
        while r >= n as u128 {
            r = self.getrandbits(k);
        }
        usize::try_from(r).map_err(|_| "random value out of range".to_owned())
    }

    /// `random.Random.randrange(start, stop)`.
    pub fn randrange_between(&mut self, start: i64, stop: i64) -> CResult<i64> {
        if stop <= start {
            return Err(format!("empty range for randrange({start}, {stop})"));
        }
        let width = usize::try_from(stop - start).map_err(|_| "randrange too wide")?;
        Ok(start + self.randbelow(width)? as i64)
    }

    /// `random.Random.randrange(stop)` for a positive stop.
    pub fn randrange_one(&mut self, stop: usize) -> CResult<usize> {
        self.randbelow(stop)
    }

    /// `random.Random.choice(sequence)` as an index.
    pub fn choice_index(&mut self, len: usize) -> CResult<usize> {
        self.randbelow(len)
    }

    /// `random.Random.choices(population, k=k)` without weights.
    pub fn choices_unweighted(&mut self, len: usize, k: usize) -> CResult<Vec<usize>> {
        if len == 0 {
            return Err("cannot choose from an empty sequence".to_owned());
        }
        let mut out = Vec::with_capacity(k);
        for _ in 0..k {
            let value = (self.random() * len as f64).floor();
            out.push(value as usize);
        }
        Ok(out)
    }

    /// `random.Random.choices(population, weights)[0]`, returning the index.
    pub fn choices_weighted(&mut self, weights: &[i64]) -> CResult<usize> {
        if weights.is_empty() {
            return Err("cannot choose from an empty sequence".to_owned());
        }
        let mut cumulative = Vec::with_capacity(weights.len());
        let mut sum = 0i64;
        for weight in weights {
            if *weight < 0 {
                return Err("weights must be non-negative".to_owned());
            }
            sum = sum.checked_add(*weight).ok_or("weights overflow")?;
            cumulative.push(sum);
        }
        let total = *cumulative.last().ok_or("no weights")? as f64;
        if total <= 0.0 || !total.is_finite() {
            return Err("total of weights must be greater than zero".to_owned());
        }
        let x = self.random() * total;
        // Python uses bisect.bisect(cum_weights, x, 0, hi) with hi = n - 1.
        let mut lo = 0usize;
        let mut hi = cumulative.len() - 1;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if x < cumulative[mid] as f64 {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Ok(lo)
    }

    /// `random.Random.shuffle(items)` in place.
    pub fn shuffle<T>(&mut self, items: &mut [T]) -> CResult<()> {
        for i in (1..items.len()).rev() {
            let j = self.randbelow(i + 1)?;
            items.swap(i, j);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_is_deterministic_and_bounded() {
        let mut one = PyRandom::new(5);
        let mut two = PyRandom::new(5);
        let mut other = PyRandom::new(1);
        let mut saw_difference = false;
        for _ in 0..20 {
            let a = one.random();
            let b = two.random();
            let c = other.random();
            assert_eq!(a, b);
            assert!((0.0..1.0).contains(&a));
            assert!((0.0..1.0).contains(&c));
            if a != c {
                saw_difference = true;
            }
        }
        assert!(saw_difference);
        let mut rng = PyRandom::new(3);
        for _ in 0..50 {
            let value = rng.randrange_between(-4, 5).expect("randrange");
            assert!((-4..5).contains(&value));
        }
    }

    #[test]
    fn shuffle_is_a_permutation() {
        let mut rng = PyRandom::new(1);
        let mut values: Vec<u8> = (0..9).collect();
        rng.shuffle(&mut values).expect("shuffle");
        let mut sorted = values.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..9).collect::<Vec<u8>>());
    }
}

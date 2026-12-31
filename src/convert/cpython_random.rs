//! A local CPython-compatible MT19937 random generator.
//!
//! The upstream converter uses Python's `random.Random(seed)` for a few
//! deterministic choices. This reproduces CPython's seeding (`init_by_array`),
//! `random()`, `getrandbits`, `_randbelow`, `randrange`, `randint`, `choice`,
//! `shuffle`, `sample` and `uniform` for integer seeds.

const N: usize = 624;
const M: usize = 397;

pub struct PyRandom {
    mt: [u32; N],
    index: usize,
}

impl PyRandom {
    #[must_use]
    pub fn new(seed: i64) -> Self {
        let mut rng = Self {
            mt: [0; N],
            index: N,
        };
        let mut n = seed.unsigned_abs();
        let mut key = Vec::new();
        while n != 0 {
            key.push((n & 0xFFFF_FFFF) as u32);
            n >>= 32;
        }
        if key.is_empty() {
            key.push(0);
        }
        rng.init_by_array(&key);
        rng
    }

    fn init_genrand(&mut self, seed: u32) {
        self.mt[0] = seed;
        for i in 1..N {
            let prev = self.mt[i - 1];
            self.mt[i] = (1_812_433_253u32)
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        self.init_genrand(19_650_218);
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = N.max(key.len());
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ ((prev ^ (prev >> 30)).wrapping_mul(1_664_525)))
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
        k = N - 1;
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ ((prev ^ (prev >> 30)).wrapping_mul(1_566_083_941)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                self.mt[0] = self.mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        self.mt[0] = 0x8000_0000;
    }

    fn twist(&mut self) {
        for kk in 0..N {
            let y = (self.mt[kk] & 0x8000_0000) | (self.mt[(kk + 1) % N] & 0x7FFF_FFFF);
            let mag = if y & 1 != 0 { 0x9908_B0DF } else { 0 };
            self.mt[kk] = self.mt[(kk + M) % N] ^ (y >> 1) ^ mag;
        }
        self.index = 0;
    }

    pub fn next_u32(&mut self) -> u32 {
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

    #[must_use]
    pub fn random(&mut self) -> f64 {
        let a = (self.next_u32() >> 5) as f64;
        let b = (self.next_u32() >> 6) as f64;
        (a * 67_108_864.0 + b) / 9_007_199_254_740_992.0
    }

    pub fn getrandbits(&mut self, k: u32) -> u64 {
        if k == 0 {
            return 0;
        }
        if k <= 32 {
            return u64::from(self.next_u32() >> (32 - k));
        }
        let mut result = 0u64;
        let mut bits = k;
        let mut shift = 0u32;
        loop {
            let word = self.next_u32() as u64;
            let take = bits.min(32);
            let part = if take == 32 { word } else { word >> (32 - take) };
            result |= part << shift;
            shift += take;
            bits -= take;
            if bits == 0 {
                break;
            }
        }
        result
    }

    #[must_use]
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        let k = 64 - n.leading_zeros();
        loop {
            let r = self.getrandbits(k);
            if r < n {
                return r;
            }
        }
    }

    pub fn randrange(&mut self, start: i64, stop: i64) -> i64 {
        let width = (stop - start) as u64;
        start + self.below(width) as i64
    }

    pub fn randint(&mut self, a: i64, b: i64) -> i64 {
        self.randrange(a, b + 1)
    }

    pub fn choice<T: Copy>(&mut self, seq: &[T]) -> T {
        let index = self.below(seq.len() as u64) as usize;
        seq[index]
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        let len = items.len();
        if len <= 1 {
            return;
        }
        for i in (1..len).rev() {
            let j = self.below((i + 1) as u64) as usize;
            items.swap(i, j);
        }
    }

    #[must_use]
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.random()
    }

    pub fn sample<T: Copy>(&mut self, population: &[T], k: usize) -> Vec<T> {
        let n = population.len();
        let mut result = Vec::with_capacity(k);
        let mut setsize = 21usize;
        if k > 5 {
            let target = k * 3;
            let mut power = 1usize;
            while power < target {
                power *= 4;
            }
            setsize += power;
        }
        if n <= setsize {
            let mut pool = population.to_vec();
            for i in 0..k {
                let j = self.below((n - i) as u64) as usize;
                result.push(pool[j]);
                pool[j] = pool[n - i - 1];
            }
        } else {
            let mut selected = std::collections::HashSet::new();
            for _ in 0..k {
                let mut j = self.below(n as u64) as usize;
                while selected.contains(&j) {
                    j = self.below(n as u64) as usize;
                }
                selected.insert(j);
                result.push(population[j]);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_cpython_seed_vectors() {
        let mut rng = PyRandom::new(0);
        assert!((rng.random() - 0.8444218515250481).abs() < 1e-15);
        let mut rng = PyRandom::new(1);
        assert!((rng.random() - 0.13436424411240122).abs() < 1e-15);
        let mut rng = PyRandom::new(42);
        assert!((rng.random() - 0.6394267984578837).abs() < 1e-15);
        let mut rng = PyRandom::new(7);
        assert!((rng.random() - 0.32383276483316237).abs() < 1e-15);
    }

    #[test]
    fn sample_matches_cpython_without_replacement() {
        let mut rng = PyRandom::new(7);
        assert_eq!(rng.sample(&[2usize, 3, 5, 6, 7], 5), vec![5, 3, 6, 2, 7]);
    }

    #[test]
    fn choice_and_shuffle_are_deterministic() {
        let values = [10, 20, 30, 40, 50];
        let mut items = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut a = PyRandom::new(7);
        let mut b = PyRandom::new(7);
        assert_eq!(a.choice(&values), b.choice(&values));
        let mut left = items;
        let mut right = items;
        a.shuffle(&mut left);
        b.shuffle(&mut right);
        assert_eq!(left, right);
        items.sort_unstable();
        left.sort_unstable();
        assert_eq!(left, items);
        assert_eq!(a.sample(&values, 5), b.sample(&values, 5));
    }
}

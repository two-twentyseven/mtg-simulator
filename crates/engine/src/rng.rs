//! The game's random number generator (xoshiro256++ seeded by SplitMix64).
//!
//! In-tree because results must be reproducible for years, across dependency
//! upgrades, and because the state must be serialisable and hashable.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rng([u64; 4]);

impl Rng {
    /// Generators with different `stream`s are independent for the same seed.
    pub fn new(seed: u64, stream: u64) -> Self {
        // Mix the stream in through one SplitMix64 step so that nearby
        // (seed, stream) pairs do not land on overlapping sequences.
        let mut s = seed ^ splitmix(&mut stream.wrapping_add(0x6a09_e667_f3bc_c909));
        Rng(std::array::from_fn(|_| splitmix(&mut s)))
    }

    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.0;
        let out = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }

    /// One whose next numbers are these, each below another number.
    pub fn giving(numbers: &[(usize, usize)]) -> Self {
        let gives = |r: &Rng| {
            let mut r = r.clone();
            numbers.iter().all(|(number, below)| r.below(*below) == *number)
        };
        let mut all = (0..).map(|seed| Rng::new(seed, 0));
        all.find(gives).expect("there are more seeds than anyone could try")
    }

    /// Uniform in `0..n`, without modulo bias. Panics if `n` is 0.
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "below(0)");
        let n = n as u64;
        loop {
            let wide = u128::from(self.next_u64()) * u128::from(n);
            // Lemire's method: reject the few low products that are over-represented.
            if (wide as u64) >= n.wrapping_neg() % n {
                return (wide >> 64) as usize;
            }
        }
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence_and_streams_differ() {
        let take = |seed, stream| {
            let mut r = Rng::new(seed, stream);
            [r.next_u64(), r.next_u64(), r.next_u64()]
        };
        assert_eq!(take(1, 2), take(1, 2));
        assert_ne!(take(1, 2), take(1, 3));
        assert_ne!(take(1, 2), take(2, 2));
    }

    /// The published test vectors of the two algorithms, so that seeds keep their
    /// meaning whatever happens to this file.
    #[test]
    fn reference_vectors() {
        let mut s = 0;
        assert_eq!(splitmix(&mut s), 0xe220_a839_7b1d_cdaf);
        assert_eq!(splitmix(&mut s), 0x6e78_9e6a_a1b9_65f4);
        let mut r = Rng([1, 2, 3, 4]);
        let out: Vec<_> = (0..6).map(|_| r.next_u64()).collect();
        let expected = [
            41_943_041,
            58_720_359,
            3_588_806_011_781_223,
            3_591_011_842_654_386,
            9_228_616_714_210_784_205,
            9_973_669_472_204_895_162,
        ];
        assert_eq!(out, expected);
    }

    /// Without rejecting some products, multiples of 3 would come up half of the
    /// time with this bound.
    #[test]
    fn large_bounds_are_unbiased() {
        let mut r = Rng::new(3, 0);
        let hits = (0..9000).filter(|_| r.below(3 << 62).is_multiple_of(3)).count();
        // Expected 3000; the standard deviation is about 45.
        assert!((2800..=3200).contains(&hits), "{hits}");
    }

    /// Every permutation of four items should be equally likely.
    #[test]
    fn shuffle_is_uniform() {
        let mut r = Rng::new(7, 0);
        let mut counts = std::collections::BTreeMap::new();
        let n = 24_000;
        for _ in 0..n {
            let mut v = [0, 1, 2, 3];
            r.shuffle(&mut v);
            *counts.entry(v).or_insert(0) += 1;
        }
        assert_eq!(counts.len(), 24);
        let expected = f64::from(n) / 24.0;
        let chi2: f64 =
            counts.values().map(|&c| (f64::from(c) - expected).powi(2) / expected).sum();
        // 23 degrees of freedom: the 99.9th percentile is 49.7.
        assert!(chi2 < 49.7, "chi2 = {chi2}");
    }
}

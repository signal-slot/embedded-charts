//! The generator: integers only, so that every machine makes the same inputs.

use core::hint::black_box;

/// xorshift32.
pub struct Rng(u32);

impl Rng {
    /// The generator of one case. Every case has its own, so its input does not
    /// depend on how many numbers the cases before it took.
    #[must_use]
    pub fn new(seed: u32, family: u32, case: u32) -> Self {
        let mut s =
            black_box(seed) ^ family.wrapping_mul(0x9E37_79B9) ^ case.wrapping_mul(0x85EB_CA6B);
        // Neighbouring cases differ in few bits: mix them (MurmurHash3's finalizer).
        s = (s ^ (s >> 16)).wrapping_mul(0x85EB_CA6B);
        s = (s ^ (s >> 13)).wrapping_mul(0xC2B2_AE35);
        s ^= s >> 16;
        Self(if s == 0 { 1 } else { s })
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// `lo..=hi`
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1) as u32) as i32
    }

    /// `lo..=hi`
    pub fn uint(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.next() % (hi - lo + 1)
    }

    /// True in one of `n` cases.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.next().is_multiple_of(n)
    }

    /// One of `items`.
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[(self.next() % items.len() as u32) as usize]
    }

    /// `lo / div ..= hi / div` in steps of `1 / div`. The division of two
    /// integers is the only floating-point operation, and it never gives -0.0.
    pub fn real(&mut self, lo: i32, hi: i32, div: i32) -> f32 {
        self.int(lo, hi) as f32 / div as f32
    }

    /// A scale for the values of one chart.
    pub fn scale(&mut self) -> Scale {
        // Largest numerator, denominator: up to 1, 10, 100, 1000 and 30000. The
        // last one is near the largest number of the fixed-point backend.
        let (max, div) = self.pick(&[(1000, 1000), (640, 64), (1000, 10), (7000, 7), (30_000, 1)]);
        // Only positive, on both sides of zero, or only negative.
        let (lo, hi) = self.pick(&[(0, max), (0, max), (-max, max), (-max, -1), (max / 2, max)]);
        Scale { lo, hi, div }
    }

    /// A scale without negative values.
    pub fn positive_scale(&mut self) -> Scale {
        let s = self.scale();
        let hi = s.hi.max(-s.lo);
        Scale { lo: 0, hi, ..s }
    }
}

/// The range that the values of one chart come from.
#[derive(Clone, Copy)]
pub struct Scale {
    lo: i32,
    hi: i32,
    div: i32,
}

impl Scale {
    /// A value in the range.
    pub fn value(self, rng: &mut Rng) -> f32 {
        rng.real(self.lo, self.hi, self.div)
    }

    /// A positive length of at most a quarter of the range.
    pub fn length(self, rng: &mut Rng) -> f32 {
        rng.real(1, (self.hi - self.lo) / 4, self.div)
    }

    /// The range from `below` to `above` quarters of a range around the values.
    pub fn around(self, rng: &mut Rng) -> (f32, f32) {
        let quarter = (self.hi - self.lo) / 4;
        let lo = self.lo + rng.int(-quarter, quarter);
        let hi = self.hi + rng.int(-quarter, quarter);
        (lo as f32 / self.div as f32, hi as f32 / self.div as f32)
    }
}

//! Seeded inputs. Only integer operations and exact conversions are used here,
//! so that host and target start from the same bits.
//!
//! No input is NaN, infinite or -0.0, see README.md.

use embedded_charts::data::{Point2D, StaticDataSeries};

/// Longest generated series.
pub const MAX_LEN: usize = 64;
pub type Series = StaticDataSeries<Point2D, MAX_LEN>;

const SEED: u64 = 0x5EED_DA7A_2026_1224;

/// Range of the values of a series. The case number selects it in turn.
#[derive(Clone, Copy, Debug)]
pub enum Range {
    /// Multiples of 1/64 within +-1000
    Ordinary,
    /// Subnormals and the smallest normal numbers
    Subnormal,
    /// From about 1e36 to `f32::MAX`
    Huge,
    /// One number and its nearest neighbours
    NearlyEqual,
    /// Any finite bit pattern
    AnyFinite,
    /// Few different whole numbers, so that many are equal
    Repeated,
}

const RANGES: [Range; 6] = [
    Range::Ordinary,
    Range::Subnormal,
    Range::Huge,
    Range::NearlyEqual,
    Range::AnyFinite,
    Range::Repeated,
];

/// Random number generator of one case (SplitMix64).
pub struct Input {
    state: u64,
    pub range: Range,
    /// Centre of [`Range::NearlyEqual`]
    centre: f32,
}

impl Input {
    /// Every case has its own sequence, so that it can be looked at alone.
    pub fn new(family: &str, case: u32) -> Self {
        let mut state = SEED ^ (u64::from(case) << 32);
        for byte in family.bytes() {
            state = state.wrapping_mul(31).wrapping_add(u64::from(byte));
        }
        let mut input = Self {
            state,
            range: RANGES[case as usize % RANGES.len()],
            centre: 1.0,
        };
        // An exponent away from both ends, so that the neighbours are finite.
        let exponent = 20 + input.below(210);
        input.centre = f32::from_bits((exponent << 23) | input.below(1 << 23));
        if input.chance(2) {
            input.centre = -input.centre;
        }
        input
    }

    fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    /// A number below `n`.
    pub fn below(&mut self, n: u32) -> u32 {
        ((u64::from(self.next()) * u64::from(n)) >> 32) as u32
    }

    pub fn index(&mut self, n: usize) -> usize {
        self.below(n as u32) as usize
    }

    /// True once in `n` times.
    pub fn chance(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.index(from.len())]
    }

    fn sign(&mut self, bits: u32) -> f32 {
        f32::from_bits(bits | (self.below(2) << 31))
    }

    /// A finite value of the case's range, never -0.0.
    pub fn value(&mut self) -> f32 {
        let x = match self.range {
            Range::Ordinary => (self.below(128_001) as i32 - 64_000) as f32 / 64.0,
            Range::Subnormal => {
                let bits = self.below(3 << 23);
                self.sign(bits)
            }
            Range::Huge => {
                // Often in the top octave, where sums and spans overflow.
                let lowest = self.pick(&[0x7B80_0000, 0x7F00_0000]);
                let bits = lowest + self.below(0x7F80_0000 - lowest);
                self.sign(bits)
            }
            Range::NearlyEqual => f32::from_bits(self.centre.to_bits() + self.below(5)),
            Range::AnyFinite => {
                let bits = self.below(0x7F80_0000);
                self.sign(bits)
            }
            Range::Repeated => (self.below(7) as i32 - 3) as f32,
        };
        // Turns -0.0 into 0.0 without arithmetic.
        if x == 0.0 {
            0.0
        } else {
            x
        }
    }

    /// A value above zero, for logarithmic scales.
    pub fn positive(&mut self) -> f32 {
        let x = f32::from_bits(self.value().to_bits() & 0x7FFF_FFFF);
        if x == 0.0 {
            1.0
        } else {
            x
        }
    }

    /// `len` points. In half of the cases x counts up as in recorded data.
    pub fn points(&mut self, len: usize) -> impl Iterator<Item = Point2D> + '_ {
        let ramp = self.chance(2);
        (0..len).map(move |i| {
            let x = if ramp { i as f32 } else { self.value() };
            Point2D::new(x, self.value())
        })
    }

    /// A series of 0 to [`MAX_LEN`] points.
    pub fn series(&mut self) -> Series {
        let len = self.index(MAX_LEN + 1);
        let mut series = Series::new();
        for p in self.points(len) {
            // Cannot fail: `len` is within the capacity.
            let _ = series.push(p);
        }
        series
    }
}

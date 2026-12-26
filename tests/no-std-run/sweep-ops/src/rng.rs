//! Seeded inputs. Only integer operations and exact conversions are used, so
//! that host and target start from the same bits.

use embedded_charts::data::Point2D;

const SEED: u64 = 0x5EED_0095_2026_1226;

/// What the values of one sequence look like. The case number selects it in
/// turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Values {
    /// Multiples of 1/4 within +-100
    Quarters,
    /// -2, -1, -0.0, 0.0, 1 and 2, so that many are equal
    Few,
    /// One number and its nearest neighbours
    NearlyEqual,
    /// Any bit pattern: subnormals, very large numbers, infinities, NaN
    AnyBits,
    /// Limits of `f32`, infinities, NaN and a few ordinary numbers
    Special,
}

const VALUES: [Values; 5] = [
    Values::Quarters,
    Values::Few,
    Values::NearlyEqual,
    Values::AnyBits,
    Values::Special,
];

const SPECIAL: [f32; 14] = [
    0.0,
    -0.0,
    1.0,
    -2.5,
    100.0,
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::MAX,
    f32::MIN,
    f32::MIN_POSITIVE,
    1e-45,
    16_777_216.0,
    -1e30,
];

/// Random number generator of one sequence (SplitMix64).
pub struct Rng {
    state: u64,
    seed: u64,
    values: Values,
    /// Centre of [`Values::NearlyEqual`]
    centre: f32,
    /// The next x where x counts up as in recorded data
    next_x: Option<u16>,
}

impl Rng {
    /// The generator of one sequence. It depends on nothing but the name of the
    /// type and the number, so a sequence can be looked at alone.
    pub fn new(name: &str, number: u32) -> Self {
        let mut seed = SEED ^ (u64::from(number) << 32);
        for byte in name.bytes() {
            seed = seed.wrapping_mul(31).wrapping_add(u64::from(byte));
        }
        let mut rng = Self {
            state: seed,
            seed,
            values: VALUES[number as usize % VALUES.len()],
            centre: 1.0,
            next_x: None,
        };
        // An exponent away from both ends, so that the neighbours are finite.
        let exponent = 20 + rng.below(210);
        let sign = rng.below(2) << 31;
        rng.centre = f32::from_bits(sign | (exponent << 23) | rng.below(1 << 23));
        if rng.one_in(2) {
            rng.next_x = Some(0);
        }
        rng
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn values(&self) -> Values {
        self.values
    }

    pub fn bits(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    /// A number below `n`.
    pub fn below(&mut self, n: u32) -> u32 {
        ((u64::from(self.bits()) * u64::from(n)) >> 32) as u32
    }

    /// A number from `lo` to `hi`, both included.
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo) as u32 + 1) as i32
    }

    pub fn index(&mut self, n: usize) -> usize {
        self.below(n as u32) as usize
    }

    /// True once in `n` times.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.index(from.len())]
    }

    /// Number of operations of a sequence: 50 to 200.
    pub fn length(&mut self) -> u32 {
        50 + self.below(151)
    }

    pub fn value(&mut self) -> f32 {
        match self.values {
            Values::Quarters => self.int(-400, 400) as f32 / 4.0,
            Values::Few => self.pick(&[-2.0, -1.0, -0.0, 0.0, 1.0, 2.0]),
            Values::NearlyEqual => f32::from_bits(self.centre.to_bits() + self.below(5)),
            Values::AnyBits => f32::from_bits(self.bits()),
            Values::Special => self.pick(&SPECIAL),
        }
    }

    /// In half of the sequences x counts up, now and then it is any value.
    pub fn point(&mut self) -> Point2D {
        let y = self.value();
        let any = self.one_in(16);
        let x = match self.next_x {
            Some(x) if !any => {
                self.next_x = Some(x + 1);
                f32::from(x)
            }
            _ => self.value(),
        };
        Point2D::new(x, y)
    }
}

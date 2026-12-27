//! Seeded calls of the data code that the patches change, and the inputs of the
//! cost tables. No allocator, no `std`.
#![no_std]

pub mod aggregate;
pub mod cost;
pub mod size;
pub mod stream;

use embedded_charts::data::Point2D;

/// Xorshift generator: the same numbers on every machine.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        // Spread neighbouring seeds; the state must not be 0.
        Self(seed.wrapping_add(1).wrapping_mul(0x9e37_79b9) | 1)
    }

    pub fn bits(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub fn below(&mut self, limit: u32) -> u32 {
        (self.bits() >> 8) % limit
    }
}

/// Checksums over everything that a caller sees.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Sum {
    /// Every bit.
    pub exact: u32,
    /// Every NaN counts as the same value: the sign of a computed NaN differs
    /// between the host and the target, with and without the patches.
    pub any_nan: u32,
}

fn mix(sum: u32, value: u32) -> u32 {
    (sum.rotate_left(5) ^ value).wrapping_mul(0x0100_0193)
}

impl Sum {
    pub fn int(&mut self, value: u32) {
        self.exact = mix(self.exact, value);
        self.any_nan = mix(self.any_nan, value);
    }

    pub fn float(&mut self, value: f32) {
        self.exact = mix(self.exact, value.to_bits());
        let value = if value.is_nan() { f32::NAN } else { value };
        self.any_nan = mix(self.any_nan, value.to_bits());
    }

    pub fn point(&mut self, point: &Point2D) {
        self.float(point.x);
        self.float(point.y);
    }

    pub fn add(&mut self, other: Sum) {
        self.exact = mix(self.exact, other.exact);
        self.any_nan = mix(self.any_nan, other.any_nan);
    }
}

/// How one coordinate goes on.
#[derive(Clone, Copy)]
pub struct Walk {
    kind: u32,
    at: f32,
}

impl Walk {
    pub fn new(rng: &mut Rng) -> Self {
        Self {
            kind: rng.below(11),
            at: rng.below(9) as f32 - 4.0,
        }
    }

    /// A time axis: never falls, except for a glitch now and then.
    pub fn time(rng: &mut Rng) -> Self {
        Self {
            kind: [0, 9][rng.below(2) as usize],
            at: rng.below(9) as f32 - 4.0,
        }
    }

    pub fn next(&mut self, rng: &mut Rng) -> f32 {
        const SPECIAL: [f32; 8] = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -0.0,
            1.0,
            f32::MIN_POSITIVE / 8.0,
            f32::MAX,
        ];
        match self.kind {
            // Steps of 0 give repeated values.
            0 => self.at += rng.below(3) as f32 * 0.5,
            1 => self.at -= rng.below(3) as f32 * 0.5,
            2 => {}
            3 => self.at = rng.below(1 << 16) as f32 / 256.0 - 128.0,
            4 => self.at = rng.below(8) as f32 - 3.0,
            5 => return SPECIAL[rng.below(8) as usize],
            6 => return [0.0, -0.0][rng.below(2) as usize],
            // Any bit pattern, NaNs with a payload included.
            7 => return f32::from_bits(rng.bits()),
            // Mostly NaNs whose sign and payload differ.
            8 if rng.below(8) != 0 => {
                return f32::from_bits(0x7fc0_0000 | (rng.bits() & 0x8000_ffff))
            }
            8 => self.at = rng.below(8) as f32 - 3.0,
            // Rising, with a special value now and then.
            9 => {
                self.at += 1.0;
                if rng.below(60) == 0 {
                    return SPECIAL[rng.below(8) as usize];
                }
            }
            // Runs of missing values.
            _ => {
                self.at += rng.below(5) as f32 - 2.0;
                if self.at > 0.0 {
                    return f32::NAN;
                }
            }
        }
        self.at
    }
}

/// Cases of the emulated run; the host runs `HOST_FACTOR` times as many, and
/// the emulated ones are the first of them.
pub const HOST_FACTOR: u32 = 20;

/// Runs `1 / HOST_FACTOR` of all cases times `factor`, and hands the name, the
/// number and the checksums of each case to `see`.
pub fn run(factor: u32, see: &mut dyn FnMut(&str, u32, Sum)) {
    aggregate::run(factor, see);
    stream::run(factor, see);
}

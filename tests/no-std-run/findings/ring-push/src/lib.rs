//! Seeded operations on `RingBuffer` and the inputs of the cost tables.
#![no_std]

pub mod ops;
pub mod size;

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

/// Input kinds of the cost tables.
pub const INPUTS: [&str; 9] = [
    "rising x, random y",
    "rising x, y of 8 levels",
    "rising x, constant y",
    "rising x, rising y",
    "rising x, y NaN every 50th",
    "rising x, y -0.0 every 50th",
    "constant x, random y",
    "falling x, random y",
    "random x and y",
];

/// Point number `i` of input kind `kind`.
pub fn input(kind: usize, i: u32, rng: &mut Rng) -> Point2D {
    let up = i as f32 + 1.0;
    let random = rng.below(1 << 20) as f32 / 1024.0 + 1.0;
    let other = rng.below(1 << 20) as f32 / 1024.0 + 1.0;
    let (x, y) = match kind {
        0 => (up, random),
        1 => (up, (rng.below(8) + 1) as f32),
        2 => (up, 5.0),
        3 => (up, up),
        4 if i % 50 == 49 => (up, f32::NAN),
        4 => (up, random),
        5 if i % 50 == 49 => (up, -0.0),
        5 => (up, random),
        6 => (5.0, random),
        7 => (1.0e6 - up, random),
        _ => (other, random),
    };
    Point2D::new(x, y)
}

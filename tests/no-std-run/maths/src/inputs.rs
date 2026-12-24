//! The fixed inputs, as raw [`Number`] bits. No input is computed with floating
//! point, so host and target start from the same bits.

use crate::report::Word;
use embedded_charts::math::Number;

/// A named list of raw values: the listed ones, then `sweep(0..swept)`.
pub struct Group {
    pub name: &'static str,
    listed: &'static [u32],
    swept: u32,
    sweep: fn(u32) -> u32,
}

impl Group {
    const fn list(name: &'static str, listed: &'static [u32]) -> Self {
        Self {
            name,
            listed,
            swept: 0,
            sweep: |i| i,
        }
    }

    pub fn len(&self) -> u32 {
        self.listed.len() as u32 + self.swept
    }

    /// Raw value number `i`, counted from the start again after the last one.
    pub fn raw(&self, i: u32) -> u32 {
        let i = i % self.len();
        match self.listed.get(i as usize) {
            Some(&raw) => raw,
            None => (self.sweep)(i - self.listed.len() as u32),
        }
    }

    pub fn raws(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.len()).map(|i| self.raw(i))
    }
}

/// Spreads 0, 1, 2, ... over all 32-bit patterns.
const fn scatter_bits(i: u32) -> u32 {
    i.wrapping_mul(0x9e37_79b1)
}

const fn pos(x: i32) -> u32 {
    x as u32
}

const fn neg(x: i32) -> u32 {
    -x as u32
}

const fn f(x: f32) -> u32 {
    x.to_bits()
}

/// Groups of `f32` values: the `Number` of three backends, and the source of
/// the `f32` conversions of all five.
pub const F32_GROUPS: [Group; 7] = [
    Group {
        name: "ordinary",
        listed: &[
            f(0.1),
            f(-0.1),
            f(0.3),
            f(-0.7),
            f(1.0),
            f(-1.0),
            f(2.5),
            f(9.99),
            f(-23.4),
            f(72.6),
            f(99.9),
            f(1013.25),
            f(-273.15),
            f(10.0),
            f(100.0),
            f(1000.0),
            f(core::f32::consts::FRAC_PI_4),
            f(core::f32::consts::FRAC_PI_2),
            f(core::f32::consts::PI),
            f(core::f32::consts::TAU),
            f(-core::f32::consts::FRAC_PI_2),
            f(-core::f32::consts::PI),
            f(core::f32::consts::E),
        ],
        // -24 to 24 in steps of 1/8, exact in f32
        swept: 385,
        sweep: |i| ((i as i32 - 192) as f32 / 8.0).to_bits(),
    },
    Group::list(
        "small",
        &[
            f(1.0e-3),
            f(-1.0e-3),
            f(1.0e-4),
            f(1.6e-5),
            f(-1.5e-5),
            f(1.0e-6),
            f(-1.0e-6),
            f(f32::EPSILON),
            f(1.0e-10),
            f(-1.0e-20),
            f(1.0e-30),
            f(1.0e-37),
        ],
    ),
    Group::list(
        "large",
        &[
            f(1.0e4),
            f(-1.0e4),
            f(32_000.5),
            f(1.0e5),
            f(-1.0e6),
            f(1.0e7),
            f(1.0e9),
            f(-1.0e12),
            f(1.0e20),
            f(-1.0e30),
            f(1.0e38),
        ],
    ),
    Group::list("zeros", &[f(0.0), f(-0.0)]),
    Group::list(
        "limits",
        &[
            f(f32::MAX),
            f(f32::MIN),
            f(f32::MIN_POSITIVE),
            f(-f32::MIN_POSITIVE),
            // smallest and largest subnormal
            0x0000_0001,
            0x8000_0001,
            0x007f_ffff,
            0x807f_ffff,
            // next to 1
            0x3f7f_ffff,
            0x3f80_0001,
            0xbf7f_ffff,
            0xbf80_0001,
            // where every f32 becomes an integer
            f(8_388_607.5),
            f(-8_388_607.5),
            f(8_388_608.0),
            f(16_777_216.0),
            // ends of I16F16
            f(32_767.0),
            f(32_767.998),
            f(32_768.0),
            f(-32_768.0),
            f(-32_769.0),
            // ends of the scaled i32
            f(2_147_483.0),
            f(2_147_484.0),
            f(-2_147_484.0),
            // ends of i32 and i64
            0x4eff_ffff,
            f(2_147_483_648.0),
            f(-2_147_483_648.0),
            0xcf00_0001,
            f(9.223_372e18),
            f(-9.223_372e18),
        ],
    ),
    Group::list(
        "special",
        &[
            f(f32::INFINITY),
            f(f32::NEG_INFINITY),
            // quiet NaNs: positive, negative and with a payload
            0x7fc0_0000,
            0xffc0_0000,
            0x7fc1_2345,
        ],
    ),
    Group {
        name: "spread",
        listed: &[],
        swept: 512,
        // Finite values only: an exponent of all ones loses its top bit.
        sweep: |i| {
            let bits = scatter_bits(i);
            if bits & 0x7f80_0000 == 0x7f80_0000 {
                bits & !0x4000_0000
            } else {
                bits
            }
        },
    },
];

/// Groups of `i32` values: raw I16F16 or raw scaled integers, with `one` as the
/// number 1. Also the source of the `i32` conversions.
#[rustfmt::skip]
macro_rules! integer_groups {
    ($one:expr) => {
        [
            Group {
                name: "ordinary",
                listed: &integer_groups!(@both $one,
                    [$one / 10, $one / 3, $one, $one * 5 / 2, $one * 10, $one * 100, $one * 1000,
                     $one * 90, $one * 180, $one * 360]),
                // -24 to 24 in steps of 1/8, moved off the round values
                swept: 385,
                sweep: |i| ((i as i32 - 192) * ($one / 8) + (i % 5) as i32) as u32,
            },
            Group::list("small", &integer_groups!(@both $one, [1, 2, 3, 5, 7, 10, 33, 65, 66, 100])),
            Group::list("large", &integer_groups!(@both $one,
                [$one * 2000, $one * 10_000, $one * 16_383, $one * 20_000 + 1, $one * 32_000])),
            Group::list("zeros", &[0]),
            Group::list("limits", &[
                i32::MAX as u32, (i32::MAX - 1) as u32, i32::MIN as u32, (i32::MIN + 1) as u32,
                (i32::MAX / $one * $one) as u32, (i32::MAX / $one * $one + 1) as u32,
                (i32::MIN / $one * $one) as u32,
                ($one - 1) as u32, ($one + 1) as u32, (-$one - 1) as u32, (1 - $one) as u32,
                0x4000_0000, 0xc000_0000,
            ]),
            Group { name: "spread", listed: &[], swept: 512, sweep: scatter_bits },
        ]
    };
    (@both $one:expr, [$($value:expr),* $(,)?]) => {
        [$(pos($value), neg($value)),*]
    };
}

/// Plain `i32` values for the `i32` conversions.
pub const I32_GROUPS: [Group; 6] = integer_groups!(1000_i32);

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    all(feature = "cordic-math", not(feature = "fixed-point"))
))]
mod number {
    use super::*;

    pub const GROUPS: [Group; 7] = F32_GROUPS;
    /// Second arguments that every first argument is combined with.
    pub const PARTNERS: &[u32] = &[
        f(0.0),
        f(-0.0),
        f(1.0),
        f(-1.0),
        f(0.5),
        f(-2.0),
        f(3.0),
        f(10.0),
        f(-7.3),
        f(1.0e-6),
        f(1.0e9),
        f(f32::MAX),
        f(f32::NEG_INFINITY),
        0x7fc0_0000,
    ];

    pub fn from_raw(raw: u32) -> Number {
        Number::from_bits(raw)
    }

    pub fn word(x: Number) -> Word {
        Word::float(x)
    }
}

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    all(feature = "cordic-math", not(feature = "fixed-point"))
)))]
mod number {
    use super::*;

    #[cfg(feature = "fixed-point")]
    const ONE: i32 = 1 << 16;
    #[cfg(not(feature = "fixed-point"))]
    const ONE: i32 = 1000;

    pub const GROUPS: [Group; 6] = integer_groups!(ONE);
    /// Second arguments that every first argument is combined with.
    pub const PARTNERS: &[u32] = &[
        0,
        1,
        ONE as u32,
        -ONE as u32,
        (ONE / 2) as u32,
        (-2 * ONE) as u32,
        (3 * ONE) as u32,
        (10 * ONE) as u32,
        (-7 * ONE - ONE / 3) as u32,
        (1000 * ONE) as u32,
        i32::MAX as u32,
        i32::MIN as u32,
    ];

    #[cfg(feature = "fixed-point")]
    pub fn from_raw(raw: u32) -> Number {
        Number::from_bits(raw as i32)
    }

    #[cfg(feature = "fixed-point")]
    pub fn word(x: Number) -> Word {
        Word::integer(x.to_bits())
    }

    #[cfg(not(feature = "fixed-point"))]
    pub fn from_raw(raw: u32) -> Number {
        raw as Number
    }

    #[cfg(not(feature = "fixed-point"))]
    pub fn word(x: Number) -> Word {
        Word::integer(x)
    }
}

pub use number::{from_raw, word, GROUPS, PARTNERS};

//! The active backend: its `Number`, the inputs and what counts as ordinary error.

use embedded_charts::math::Number;

/// Error that the documentation or the number format of a backend implies.
/// These only sort results into classes. They promise nothing.
pub struct Limits {
    pub name: &'static str,
    /// Relative error of `sqrt`.
    pub sqrt: f64,
    /// Absolute error of `ln` and `log10`.
    pub log: f64,
    /// Absolute error of `sin` and `cos`.
    pub trig: f64,
    /// Absolute error of `atan2`.
    pub atan2: f64,
    /// Smallest step of the type; 0 for `f32`, whose step depends on the value.
    pub step: f64,
    /// `tan` is the quotient of `sin` and `cos`, cut to +-100 where the cosine
    /// is below this; 0 if it is computed directly.
    pub tan_band: f64,
    /// The cut of `tan` is documented.
    pub tan_band_documented: bool,
    /// Largest angle that `sin`, `cos` and `tan` are documented for.
    pub angle: f64,
}

#[cfg(feature = "floating-point")]
pub const LIMITS: Limits = Limits {
    name: "floating-point",
    sqrt: 0.07,
    log: 0.002,
    trig: 0.002,
    // micromath says both 0.002 and 0.1620 degrees, which is 0.00283.
    atan2: 0.00283,
    step: 0.0,
    tan_band: 0.0,
    tan_band_documented: false,
    angle: f64::MAX,
};

#[cfg(feature = "libm-math")]
pub const LIMITS: Limits = Limits {
    name: "libm-math",
    sqrt: 1.0e-6,
    log: 2.0e-6,
    trig: 1.0e-6,
    atan2: 1.0e-6,
    step: 0.0,
    tan_band: 0.0,
    tan_band_documented: false,
    angle: f64::MAX,
};

#[cfg(feature = "fixed-point")]
pub const LIMITS: Limits = Limits {
    name: "fixed-point",
    sqrt: 0.0,
    // ln(2) is off by up to half a step and is taken up to 16 times; the series
    // and the final quotient round about eight times more.
    log: 16.0 / 65_536.0,
    trig: 2.0e-5,
    atan2: 2.0 / 65_536.0,
    step: 1.0 / 65_536.0,
    tan_band: 0.001,
    tan_band_documented: false,
    angle: f64::MAX,
};

#[cfg(feature = "integer-math")]
pub const LIMITS: Limits = Limits {
    name: "integer-math",
    sqrt: 0.0,
    log: 0.001,
    trig: 0.001,
    atan2: 0.001,
    step: 0.001,
    tan_band: 0.01,
    tan_band_documented: false,
    angle: f64::MAX,
};

#[cfg(feature = "cordic-math")]
pub const LIMITS: Limits = Limits {
    name: "cordic-math",
    sqrt: 1.0e-6,
    log: 2.0e-6,
    trig: 4.0e-4,
    // Computed in I16F16, so its steps count.
    atan2: 2.0 / 65_536.0,
    step: 0.0,
    tan_band: 0.001,
    tan_band_documented: true,
    angle: 16_777_216.0,
};

/// Which kind of value an input is, mildest first. A pair has the later one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Data values, percentages, degrees, pixel distances.
    Chart,
    /// Multiples of pi/2 and the neighbouring numbers.
    QuarterTurn,
    Zero,
    /// Non-zero, up to 0.0001 in magnitude.
    NearZero,
    /// Above 1e6 (`f32`) or close to an end of the type.
    Limit,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Chart => "chart",
            Group::QuarterTurn => "quarter-turn",
            Group::Zero => "zero",
            Group::NearZero => "near-zero",
            Group::Limit => "limit",
        }
    }
}

const CHART: [f64; 44] = [
    0.001, 0.01, 0.02, 0.1, 0.25, 0.3, 0.5, 0.7, 0.9, 0.99, 1.0, 1.01, 1.5, 2.0, 2.5, 3.0, 3.3,
    5.0, 7.5, 9.99, 10.0, 12.0, 20.0, 23.4, 30.0, 45.0, 60.0, 72.6, 90.0, 99.9, 100.0, 150.0,
    180.0, 200.0, 270.0, 360.0, 400.0, 720.0, 999.0, 1000.0, 1013.25, 4096.0, 10_000.0, 32_000.5,
];

/// Every input with its group; both signs of each.
pub fn inputs() -> Vec<(Number, Group)> {
    let mut all = Vec::new();
    let mut both = |x: Number, group| all.extend([(x, group), (negate(x), group)]);
    for v in CHART {
        both(nearest(v), Group::Chart);
    }
    both(nearest(0.0), Group::Zero);
    // Up to the turns of a gauge or pie, then far beyond.
    for k in (1..=16).chain([100, 1000, 10_001]) {
        let x = nearest(f64::from(k) * core::f64::consts::FRAC_PI_2);
        for offset in -3..=3 {
            both(neighbour(x, offset), Group::QuarterTurn);
        }
    }
    for x in near_zero() {
        both(x, Group::NearZero);
    }
    for x in limits() {
        both(x, Group::Limit);
    }
    all
}

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "cordic-math"
))]
mod kind {
    use super::Number;

    pub fn exact(x: Number) -> f64 {
        f64::from(x)
    }
    pub fn nearest(v: f64) -> Number {
        v as f32
    }
    /// What a correctly rounded result would be: infinite beyond the type.
    pub fn held(v: f64) -> f64 {
        f64::from(v as f32)
    }
    pub fn negate(x: Number) -> Number {
        -x
    }
    pub fn neighbour(x: Number, offset: i32) -> Number {
        f32::from_bits(x.to_bits().wrapping_add_signed(offset))
    }
    pub fn near_zero() -> Vec<Number> {
        let mut all = vec![1, 2, 0x007f_ffff, 0x0080_0000]
            .into_iter()
            .map(f32::from_bits)
            .collect::<Vec<_>>();
        all.extend([
            1e-37, 1e-30, 1e-23, 1e-22, 1e-20, 1e-19, 1e-12, 1e-10, 1e-7, 1e-6, 1e-5, 1e-4,
        ]);
        all
    }
    pub fn limits() -> Vec<Number> {
        vec![
            1.0e6,
            1.6e7,
            16_777_216.0,
            1.0e9,
            2_147_483_648.0,
            1.0e12,
            1.0e18,
            1.0e19,
            1.9e19,
            1.0e20,
            1.0e30,
            1.0e38,
            f32::MAX,
        ]
    }
    pub fn show(x: Number) -> String {
        if x == 0.0 || (1e-4..1e7).contains(&x.abs()) {
            format!("{x:?}")
        } else {
            format!("{x:e}")
        }
    }
}

#[cfg(any(feature = "fixed-point", feature = "integer-math"))]
mod kind {
    use super::Number;

    #[cfg(feature = "fixed-point")]
    const ONE: f64 = 65_536.0;
    #[cfg(feature = "integer-math")]
    const ONE: f64 = 1000.0;

    #[cfg(feature = "fixed-point")]
    fn raw(x: Number) -> i32 {
        x.to_bits()
    }
    #[cfg(feature = "fixed-point")]
    fn number(raw: i32) -> Number {
        Number::from_bits(raw)
    }
    #[cfg(feature = "integer-math")]
    fn raw(x: Number) -> i32 {
        x
    }
    #[cfg(feature = "integer-math")]
    fn number(raw: i32) -> Number {
        raw
    }

    pub fn exact(x: Number) -> f64 {
        f64::from(raw(x)) / ONE
    }
    pub fn nearest(v: f64) -> Number {
        // The cast saturates.
        number((v * ONE).round() as i32)
    }
    /// The result limited to the range of the type, which is documented.
    pub fn held(v: f64) -> f64 {
        v.clamp(f64::from(i32::MIN) / ONE, f64::from(i32::MAX) / ONE)
    }
    /// The largest value's partner is the most negative one.
    pub fn negate(x: Number) -> Number {
        match raw(x) {
            i32::MAX => number(i32::MIN),
            raw => number(raw.saturating_neg()),
        }
    }
    pub fn neighbour(x: Number, offset: i32) -> Number {
        number(raw(x).saturating_add(offset))
    }
    pub fn near_zero() -> Vec<Number> {
        // Thousandths have no value below 0.0001: their smallest ones instead.
        [1, 2, 3, 5, 6].map(number).to_vec()
    }
    pub fn limits() -> Vec<Number> {
        let one = ONE as i32;
        let top = i32::MAX / one * one;
        let mut all = [
            i32::MAX,
            i32::MAX - 1,
            i32::MAX - one / 2,
            top,
            top - 1,
            top - one,
            1 << 30,
        ]
        .map(number)
        .to_vec();
        all.extend([1.0e5, 1.0e6, 2.0e6].map(nearest));
        all
    }
    pub fn show(x: Number) -> String {
        format!("{}", exact(x))
    }
}

pub use kind::{exact, held, nearest, negate, show};
use kind::{limits, near_zero, neighbour};

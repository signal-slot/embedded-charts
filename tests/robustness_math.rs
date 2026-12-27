//! Property tests: no `Math` function or number conversion panics, overflows or
//! hangs on any value the active backend can hold. Tests run in debug, so an
//! integer overflow counts as a panic. The file needs no chart feature and is
//! built for every backend.
//!
//! Only facts the docs or the older tests promise are asserted beyond that:
//! accuracy is the business of `math_backend_accuracy.rs`.

mod robustness_support;

use embedded_charts::math::{Math, Number, NumericConversion};
use proptest::prelude::*;
use robustness_support::adversarial_f32;

/// `f32`, `libm`, CORDIC and the fallback backend: `Number` is `f32`.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    not(any(feature = "fixed-point", feature = "integer-math")),
    all(feature = "cordic-math", not(feature = "fixed-point"))
))]
mod repr {
    use super::*;

    /// Any bit pattern, with the limits and the smallest steps around zero.
    pub fn number() -> impl Strategy<Value = Number> {
        prop_oneof![
            3 => any::<u32>().prop_map(f32::from_bits),
            3 => adversarial_f32(),
            2 => (-8i32..=8).prop_map(|k| {
                let step = f32::from_bits(k.unsigned_abs());
                if k < 0 { -step } else { step }
            }),
            1 => adversarial_f32().prop_map(|v| v.to_number()),
            1 => any::<i32>().prop_map(|v| v.to_number()),
        ]
    }

    pub const EDGES: &[Number] = &[
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        f32::MIN_POSITIVE,
        -f32::MIN_POSITIVE,
        f32::from_bits(1),
        -f32::from_bits(1),
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.0,
        -1.0,
        2.0,
        -2.0,
        90.0,
        180.0,
        8_388_608.0,
        16_777_216.0,
        2_147_483_648.0,
        -2_147_483_648.0,
    ];

    /// Far enough from the range limits for `floor` and `ceil` to be exact.
    pub fn can_round(x: Number) -> bool {
        x.abs() <= 1.0e9
    }

    /// `i32::from_number` rounds towards zero and saturates; NaN gives 0.
    pub fn truncated(x: Number) -> i32 {
        // The `as` cast of an `f64` does exactly this.
        f64::from(x) as i32
    }

    pub fn expected_from_i32(v: i32) -> i32 {
        (v as f32) as i32
    }

    pub fn check_from_f32(v: f32) {
        assert_eq!(v.to_number().to_bits(), v.to_bits());
    }
}

/// `I16F16`.
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
mod repr {
    use super::*;
    use fixed::types::I16F16;

    pub fn number() -> impl Strategy<Value = Number> {
        prop_oneof![
            4 => any::<i32>().prop_map(I16F16::from_bits),
            2 => (-8i32..=8).prop_map(I16F16::from_bits),
            1 => (0i32..1 << 17).prop_map(|d| I16F16::from_bits(i32::MIN + d)),
            1 => (0i32..1 << 17).prop_map(|d| I16F16::from_bits(i32::MAX - d)),
            2 => (-8i32 << 16..=8 << 16).prop_map(I16F16::from_bits),
            1 => Just(I16F16::MIN),
            1 => Just(I16F16::MAX),
            1 => Just(I16F16::ZERO),
            2 => adversarial_f32().prop_map(|v| v.to_number()),
            1 => any::<i32>().prop_map(|v| v.to_number()),
        ]
    }

    pub const EDGES: &[Number] = &[
        I16F16::MIN,
        I16F16::from_bits(i32::MIN + 1),
        I16F16::MAX,
        I16F16::from_bits(i32::MAX - 1),
        I16F16::ZERO,
        I16F16::DELTA,
        I16F16::from_bits(-1),
        I16F16::from_bits(2),
        I16F16::from_bits(-2),
        I16F16::from_bits(1 << 15),
        I16F16::from_bits(-(1 << 15)),
        I16F16::ONE,
        I16F16::NEG_ONE,
        I16F16::from_bits(2 << 16),
        I16F16::from_bits(-2 << 16),
        I16F16::from_bits(90 << 16),
        I16F16::from_bits(180 << 16),
        I16F16::PI,
        I16F16::FRAC_PI_2,
    ];

    pub fn can_round(x: Number) -> bool {
        x.to_bits().unsigned_abs() <= 30_000 << 16
    }

    pub fn truncated(x: Number) -> i32 {
        x.to_bits() / (1 << 16)
    }

    pub fn expected_from_i32(v: i32) -> i32 {
        v.clamp(-32768, 32767)
    }

    /// Out-of-range values saturate and NaN gives zero.
    pub fn check_from_f32(v: f32) {
        let n = v.to_number();
        if v.is_nan() {
            assert_eq!(n, I16F16::ZERO);
        } else if v >= 32768.0 {
            assert_eq!(n, I16F16::MAX);
        } else if v <= -32768.0 {
            assert_eq!(n, I16F16::MIN);
        }
    }
}

/// `i32` thousandths.
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
mod repr {
    use super::*;

    pub fn number() -> impl Strategy<Value = Number> {
        prop_oneof![
            4 => any::<i32>(),
            2 => -8i32..=8,
            1 => (0i32..2000).prop_map(|d| i32::MIN + d),
            1 => (0i32..2000).prop_map(|d| i32::MAX - d),
            2 => -10_000i32..=10_000,
            1 => (-400i32..=400, -1i32..=1).prop_map(|(k, d)| k * 1000 + d),
            1 => Just(i32::MIN),
            1 => Just(i32::MAX),
            1 => Just(0),
            2 => adversarial_f32().prop_map(|v| v.to_number()),
            1 => any::<i32>().prop_map(|v| v.to_number()),
        ]
    }

    pub const EDGES: &[Number] = &[
        i32::MIN,
        i32::MIN + 1,
        i32::MAX,
        i32::MAX - 1,
        0,
        1,
        -1,
        2,
        -2,
        500,
        -500,
        999,
        1000,
        -1000,
        1001,
        2000,
        -2000,
        1571,
        3142,
        90_000,
        180_000,
    ];

    pub fn can_round(x: Number) -> bool {
        x.unsigned_abs() <= 2_000_000_000
    }

    pub fn truncated(x: Number) -> i32 {
        x / 1000
    }

    pub fn expected_from_i32(v: i32) -> i32 {
        v.clamp(-2_147_483, 2_147_483)
    }

    /// Out-of-range values saturate and NaN gives zero.
    pub fn check_from_f32(v: f32) {
        let n = v.to_number();
        if v.is_nan() {
            assert_eq!(n, 0);
        } else if v >= 2_147_484.0 {
            assert_eq!(n, i32::MAX);
        } else if v <= -2_147_484.0 {
            assert_eq!(n, i32::MIN);
        }
    }
}

fn convert_back(n: Number) {
    let _ = f32::from_number(n);
    assert_eq!(
        i32::from_number(n),
        repr::truncated(n),
        "i32::from_number({n:?})"
    );
}

fn check_unary(x: Number) {
    convert_back(x);
    for result in [
        Math::sqrt(x),
        Math::abs(x),
        Math::floor(x),
        Math::ceil(x),
        Math::ln(x),
        Math::log10(x),
        Math::sin(x),
        Math::cos(x),
        Math::tan(x),
        Math::to_radians(x),
        Math::to_degrees(x),
    ] {
        convert_back(result);
    }
    if repr::can_round(x) {
        assert!(Math::floor(x) <= x, "floor({x:?}) = {:?}", Math::floor(x));
        assert!(Math::ceil(x) >= x, "ceil({x:?}) = {:?}", Math::ceil(x));
    }
}

fn check_pair(a: Number, b: Number) {
    for result in [
        Math::min(a, b),
        Math::max(a, b),
        Math::pow(a, b),
        Math::atan2(a, b),
    ] {
        convert_back(result);
    }
}

proptest! {
    #[test]
    fn unary_functions_take_any_number(x in repr::number()) {
        check_unary(x);
    }

    #[test]
    fn binary_functions_take_any_pair(a in repr::number(), b in repr::number()) {
        check_pair(a, b);
        check_pair(b, a);
        check_pair(a, a);
    }

    /// Exponents next to whole numbers take the other branches of `pow`.
    #[test]
    fn pow_takes_any_base_with_a_small_exponent(x in repr::number(), k in -40i32..=40) {
        check_pair(x, k.to_number());
        check_pair(x, (k as f32 + 0.5).to_number());
    }

    #[test]
    fn any_f32_converts(v in prop_oneof![adversarial_f32(), any::<u32>().prop_map(f32::from_bits)]) {
        repr::check_from_f32(v);
        check_unary(v.to_number());
    }

    #[test]
    fn any_i32_converts(v in any::<i32>()) {
        prop_assert_eq!(i32::from_number(v.to_number()), repr::expected_from_i32(v));
        check_unary(v.to_number());
    }
}

/// Every edge value, alone and paired with every other.
#[test]
fn edge_values_and_their_pairs() {
    for &a in repr::EDGES {
        check_unary(a);
        for &b in repr::EDGES {
            check_pair(a, b);
        }
    }
    for v in [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX] {
        assert_eq!(
            i32::from_number(v.to_number()),
            repr::expected_from_i32(v),
            "{v}"
        );
        check_unary(v.to_number());
    }
    for v in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
    ] {
        repr::check_from_f32(v);
        check_unary(v.to_number());
    }
}

/// With `cordic-math`, `Math` works on `f32`, but the backend is also public
/// for `I16F16`.
#[cfg(feature = "cordic-math")]
mod cordic_i16f16 {
    use embedded_charts::math::{backends::CordicBackend, traits::MathBackend};
    use fixed::types::I16F16;
    use proptest::prelude::*;

    fn number() -> impl Strategy<Value = I16F16> {
        prop_oneof![
            4 => any::<i32>().prop_map(I16F16::from_bits),
            2 => (-8i32..=8).prop_map(I16F16::from_bits),
            1 => Just(I16F16::MIN),
            1 => Just(I16F16::MAX),
        ]
    }

    fn check(a: I16F16, b: I16F16) {
        let m = &CordicBackend;
        let _ = (m.sqrt(a), m.abs(a), m.floor(a), m.ceil(a));
        let _ = (m.ln(a), m.log10(a), m.sin(a), m.cos(a), m.tan(a));
        let _ = (m.to_radians(a), m.to_degrees(a));
        let _ = (m.min(a, b), m.max(a, b), m.pow(a, b), m.atan2(a, b));
    }

    proptest! {
        #[test]
        fn i16f16_functions_take_any_number(a in number(), b in number()) {
            check(a, b);
            check(b, a);
        }
    }

    #[test]
    fn i16f16_edge_values_and_their_pairs() {
        let edges = [
            I16F16::MIN,
            I16F16::MAX,
            I16F16::ZERO,
            I16F16::DELTA,
            -I16F16::DELTA,
            I16F16::ONE,
            I16F16::NEG_ONE,
            I16F16::PI,
            -I16F16::PI,
            I16F16::FRAC_PI_2,
        ];
        for a in edges {
            for b in edges {
                check(a, b);
            }
        }
    }
}

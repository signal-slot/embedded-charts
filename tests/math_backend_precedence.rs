//! Pins which math backend wins when several are enabled together.
//!
//! Precedence: floating-point > libm-math > fixed-point > cordic-math > integer-math.
//! Each expectation is expressed with `cfg` so the file compiles and passes under
//! every single backend and every combination. Public API only; no allocation.

use core::any::TypeId;
use embedded_charts::config;
use embedded_charts::math::Number;

/// Name the precedence chain selects for the enabled feature set.
const fn expected_name() -> &'static str {
    #[cfg(feature = "floating-point")]
    return "floating-point";
    #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
    return "libm";
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    return "fixed-point";
    #[cfg(all(
        feature = "cordic-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        ))
    ))]
    return "cordic";
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    return "integer";
    #[cfg(not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )))]
    return "default-floating-point";
}

#[test]
fn backend_name_follows_precedence() {
    assert_eq!(config::math_backend(), expected_name());
}

#[test]
fn number_type_follows_precedence() {
    let n = TypeId::of::<Number>();
    let is_f32 = n == TypeId::of::<f32>();
    let is_i32 = n == TypeId::of::<i32>();

    // f32: floating-point, libm-math, or cordic-math / no backend (fallback to f32).
    #[cfg(any(feature = "floating-point", feature = "libm-math"))]
    assert!(is_f32, "floating-point/libm-math must use f32");

    // fixed-point wins over cordic-math and integer-math: neither f32 nor i32 (I16F16).
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    assert!(!is_f32 && !is_i32, "fixed-point must use I16F16");

    // cordic-math wins over integer-math; its Number is f32.
    #[cfg(all(
        feature = "cordic-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        ))
    ))]
    assert!(is_f32, "cordic-math must use f32, even with integer-math");

    // integer-math only when nothing else is enabled.
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    assert!(is_i32, "integer-math alone must use i32");

    // No backend: plain f32 fallback.
    #[cfg(not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )))]
    assert!(is_f32);

    let _ = (is_f32, is_i32);
}

//! Tick labels of very large and very small values are readable: never cut
//! off, or a number that stands for another value.

use embedded_charts::axes::{
    traits::{AxisValue, TickGenerator},
    LogTickGenerator,
};

/// The number a label shows; reads the `k` form too.
fn read(label: &str) -> f64 {
    let number = if let Some(thousands) = label.strip_suffix('k') {
        thousands.parse::<f64>().map(|value| value * 1000.0)
    } else {
        label.parse()
    };
    number.unwrap_or_else(|_| panic!("{label:?} is not a number"))
}

/// The label shows at least one digit of the value, rounded or cut: 1.5 and
/// 2.7 may both be "2", but 0.05 may not be "0.1".
#[track_caller]
fn assert_shows(label: &str, value: f32) {
    let (shown, value) = (read(label), f64::from(value));
    assert!(
        (shown - value).abs() <= value.abs() * 0.5,
        "{label:?} for {value:e}"
    );
}

#[test]
fn large_and_small_values_are_not_replaced_by_another_number() {
    assert_eq!(AxisValue::format(&1e12_f32), "1e12");
    assert_eq!(AxisValue::format(&0.02_f32), "0.02");
}

#[test]
fn labels_of_values_that_are_not_finite_say_so() {
    for (value, text) in [
        (f32::NAN, "NaN"),
        (f32::INFINITY, "inf"),
        (f32::NEG_INFINITY, "-inf"),
    ] {
        assert_eq!(AxisValue::format(&value), text);
    }
}

#[test]
fn a_mantissa_that_rounds_up_to_ten_moves_to_the_next_decade() {
    assert_eq!(AxisValue::format(&9.999_97e11_f32), "1e12");
    assert_eq!(AxisValue::format(&-9.999_97e-8_f32), "-1e-7");
}

/// Every power that the generator finds from `9e-39` to `f32::MAX`. The
/// fixed-point and integer backends reach only part of the range.
#[test]
fn log_tick_labels_show_every_power() {
    for base in [2.0, core::f32::consts::E, 10.0] {
        let generator = LogTickGenerator::with_base(base);
        let mut count = 0;
        for exponent in -38..=38 {
            let low: f32 = format!("0.9e{exponent}").parse().unwrap();
            for tick in generator.generate_ticks(low, (low * 10.0).min(f32::MAX), 32) {
                assert_shows(&tick.label.unwrap(), tick.value);
                count += 1;
            }
        }
        assert!(count >= 7, "only {count} ticks for base {base}");
    }
}

#[test]
fn log_tick_labels_below_one_and_from_1e11() {
    let label = |low: f32, value: f32| {
        let ticks = LogTickGenerator::new().generate_ticks(low, value * 1.5, 10);
        ticks.last().and_then(|tick| tick.label.clone()).unwrap()
    };
    assert_eq!(label(0.09, 0.1), "0.1");
    assert_eq!(label(0.009, 0.01), "0.01");
    assert_eq!(label(9.0, 10.0), "10");
    assert_eq!(label(900.0, 1000.0), "1k");
    // Fixed-point and integer numbers end below these, and without a backend
    // the powers are less exact
    if cfg!(any(
        feature = "floating-point",
        feature = "libm-math",
        all(feature = "cordic-math", not(feature = "fixed-point"))
    )) {
        assert_eq!(label(9e-8, 1e-7), "1e-7");
        assert_eq!(label(9e9, 1e10), "10000000k");
        assert_eq!(label(9e10, 1e11), "1e11");
        assert_eq!(label(9e11, 1e12), "1e12");
        assert_eq!(label(9e37, 1e38), "1e38");
    }
}

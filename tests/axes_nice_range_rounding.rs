//! `calculate_nice_range` neither rounds a limit to below the data nor lets an
//! inexact decimal step move it off its round value, on every math backend.

use embedded_charts::axes::range::{calculate_nice_range, presets, RangeCalculationConfig};

fn nice(min: f32, max: f32) -> (f32, f32) {
    calculate_nice_range(min, max, RangeCalculationConfig::default())
}

/// `digits * 10^exponent`, read as an `f32` literal is
fn literal(digits: i64, exponent: i32) -> f32 {
    format!("{digits}e{exponent}").parse().unwrap()
}

/// `0..b` for every `b` = 1 to 99 times 10^-4 to 10^4, as `(digits, exponent)`
fn ordinary() -> impl Iterator<Item = (i64, i32)> {
    (-4..=4).flat_map(|exponent| (1..=99).map(move |digits| (digits, exponent)))
}

/// The upper limit for `0..digits` in hundredths, calculated in integers:
/// the first multiple of the 1/2/5/10 step at or above it.
fn exact_limit(digits: i64) -> i64 {
    let rough = digits * 100 / 5;
    let mut decade = 1;
    while decade * 10 <= rough {
        decade *= 10;
    }
    let step = [1, 2, 5, 10]
        .into_iter()
        .map(|n| n * decade)
        .find(|&step| step >= rough)
        .unwrap();
    (digits * 100 + step - 1) / step * step
}

#[test]
fn limits_are_the_nearest_f32_to_their_decimal_value() {
    assert_eq!(nice(0.0, 0.05), (0.0, 0.05));
    assert_eq!(nice(0.0, 0.3), (0.0, 0.3));
    assert_eq!(nice(0.0, 0.31), (0.0, 0.4));
    assert_eq!(nice(0.0, 0.07), (0.0, 0.08));
    assert_eq!(nice(0.0, 0.0012), (0.0, 0.0015));
    // Not from zero
    assert_eq!(nice(0.5, 0.63), (0.4, 0.65));
}

#[test]
fn ordinary_ranges_from_zero_end_exactly_on_their_step() {
    for (digits, exponent) in ordinary() {
        let max = literal(digits, exponent);
        let (lo, hi) = nice(0.0, max);
        assert!(lo == 0.0 && hi >= max, "0..{max} gives {lo}..{hi}");
        let expected = literal(exact_limit(digits), exponent - 2);
        assert_eq!(hi, expected, "0..{max}");
    }
}

#[test]
fn negative_and_mirrored_ranges_contain_the_data() {
    let configs = [
        RangeCalculationConfig::default(),
        presets::tight(),
        presets::loose(),
        presets::time_series(),
        presets::percentage(),
    ];
    for (digits, exponent) in ordinary() {
        let b = literal(digits, exponent);
        for (min, max) in [
            (-b, 0.0),
            (-b, b),
            (-b, -b / 3.0),
            (-b / 7.0, b),
            (b / 2.0, b),
        ] {
            for config in configs {
                let (lo, hi) = calculate_nice_range(min, max, config);
                assert!(lo <= min && hi >= max, "{min}..{max} gives {lo}..{hi}");
            }
        }
    }
}

#[test]
fn margins_on_the_wrong_side_of_one_do_not_cut_the_data() {
    let config = RangeCalculationConfig::default()
        .with_negative_margin(0.5)
        .with_far_from_zero_margin(1.5);
    for (min, max) in [(-10.0, 5.0), (20.0, 30.0)] {
        let (lo, hi) = calculate_nice_range(min, max, config);
        assert!(lo <= min && hi >= max, "{min}..{max} gives {lo}..{hi}");
    }
}

/// The bits are fixed, so a backend that rounds differently fails.
#[test]
fn every_backend_gives_the_same_bits() {
    let mut hash = 0u32;
    for (digits, exponent) in ordinary() {
        let b = literal(digits, exponent);
        for (min, max) in [(0.0, b), (-b, b / 3.0), (b / 2.0, b)] {
            let (lo, hi) = nice(min, max);
            for bits in [lo.to_bits(), hi.to_bits()] {
                hash = (hash ^ bits).wrapping_mul(0x0100_0193).rotate_left(5);
            }
        }
    }
    assert_eq!(hash, 0xaa42_6884, "{hash:#010x}");
}

/// The widened limit is counted from whole units of the step's own decade, so
/// a range that already ends on a step stays as it is.
#[test]
fn a_range_that_ends_on_its_step_is_not_widened() {
    let got = calculate_nice_range(-345_269.0, -345_268.5, presets::percentage());
    assert_eq!(got, (-345_269.0, -345_268.5));
}

/// Zero as the lower limit is `0.0`, also for data that starts at `-0.0`.
#[test]
fn a_range_from_zero_has_no_negative_zero() {
    let (lo, hi) = nice(-0.0, 0.15);
    assert_eq!((lo.to_bits(), hi), (0.0f32.to_bits(), 0.15));
}

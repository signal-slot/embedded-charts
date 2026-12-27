//! Neighbouring ticks of a `LinearScale` get different labels, and labels that
//! were exact keep their text.
//!
//! The labels are made with `f32` and `core::fmt` arithmetic only, so they are
//! the same on every maths backend.

use embedded_charts::axes::scale::{LinearScale, ScaleConfig, ScaleTransform};

/// The number a label shows; reads the `k` form too.
fn read(label: &str) -> f64 {
    let number = match label.strip_suffix('k') {
        Some(thousands) => thousands.parse::<f64>().map(|value| value * 1000.0),
        None => label.parse(),
    };
    number.unwrap_or_else(|_| panic!("{label:?} is not a number"))
}

/// At least two ticks, no two neighbours with the same label, and every label
/// nearer to its own tick than to any other.
#[track_caller]
fn assert_labels_tell_ticks_apart(ticks: &[(f32, String)]) {
    assert!(ticks.len() >= 2, "{ticks:?}");
    for pair in ticks.windows(2) {
        assert_ne!(pair[0].1, pair[1].1, "{ticks:?}");
    }
    for (index, (value, label)) in ticks.iter().enumerate() {
        let shown = read(label);
        let own = (shown - f64::from(*value)).abs();
        for (other, (value, _)) in ticks.iter().enumerate() {
            assert!(
                other == index || own < (shown - f64::from(*value)).abs(),
                "{label:?} is nearer to {value:e}: {ticks:?}"
            );
        }
    }
}

fn scale_labels(min: f32, max: f32, count: usize) -> Vec<(f32, String)> {
    let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
    let ticks = scale.get_ticks(count).unwrap();
    ticks
        .iter()
        .map(|&tick| (tick, scale.format_value(tick).to_string()))
        .collect()
}

#[test]
fn linear_scale_labels_of_a_narrow_scale_differ() {
    let texts = |min, max, count| -> Vec<String> {
        scale_labels(min, max, count)
            .into_iter()
            .map(|tick| tick.1)
            .collect()
    };
    // 2.5 read "2", like 2
    assert_eq!(texts(2.0, 3.0, 3), ["2", "2.5", "3"]);
    assert_eq!(texts(0.0, 10.0, 5), ["0", "2.5", "5", "7.5", "10"]);
    assert_eq!(
        texts(1000.0, 1100.0, 5),
        ["1.0k", "1.025k", "1.05k", "1.075k", "1.1k"]
    );
    assert_eq!(
        texts(0.01, 0.02, 5),
        ["0.01", "0.0125", "0.015", "0.0175", "0.02"]
    );
    assert_eq!(texts(0.001, 0.0011, 3), ["1.0e-3", "1.05e-3", "1.1e-3"]);
    for (min, max) in [
        (2.0f32, 3.0f32),
        (0.0, 10.0),
        (-1.0, 1.0),
        (99.0, 101.0),
        (1000.0, 1100.0),
        (123_456.0, 123_460.0),
        (0.01, 0.02),
        (0.001, 0.0011),
        (-0.5, 0.25),
        (3.0e-7, 4.0e-7),
        (5.0e9, 5.001e9),
    ] {
        for count in 2..=16 {
            assert_labels_tell_ticks_apart(&scale_labels(min, max, count));
        }
    }
}

#[test]
fn linear_scale_labels_that_were_exact_keep_their_form() {
    let scale = |min, max| LinearScale::new(ScaleConfig::new(min, max)).unwrap();
    let wide = scale(0.0, 100.0);
    for (value, text) in [
        (0.0f32, "0"),
        (25.0, "25"),
        (100.0, "100"),
        // Not between the limits: the usual form
        (1234.0, "1.2k"),
        (0.123, "0.12"),
        (0.001, "1.0e-3"),
        (f32::INFINITY, "inf"),
        (f32::NAN, "NaN"),
    ] {
        assert_eq!(wide.format_value(value), text);
    }
    let unit = scale(0.0, 1.0);
    for (value, text) in [(0.25f32, "0.25"), (0.5, "0.50"), (0.1, "0.10"), (1.0, "1")] {
        assert_eq!(unit.format_value(value), text);
    }
    let thousands = scale(0.0, 10_000.0);
    for (value, text) in [(1234.0f32, "1.2k"), (2500.0, "2.5k"), (10_000.0, "10.0k")] {
        assert_eq!(thousands.format_value(value), text);
    }
    let small = scale(0.0, 0.004);
    assert_eq!(small.format_value(0.001), "1.0e-3");
    assert_eq!(small.format_value(0.004), "4.0e-3");
    // The longest plain form and the first value that needs the short one
    let huge = scale(0.0, f32::MAX);
    assert_eq!(
        huge.format_value(8_796_093_022_208_000.0),
        "8796093022208.0k"
    );
    assert_eq!(huge.format_value(3.0e38), "3.0e38");
}

#[test]
fn linear_scale_labels_in_thousands_show_the_digits_of_the_value() {
    let label = |min, max, value| {
        let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
        scale.format_value(value).to_string()
    };
    // `value / 1000.0` is rounded to an `f32`: these read 16384.199k,
    // 16384.301k, 16384.699k, 194801.59k and 10000.0039k
    for (value, text) in [
        (16_384_200.0f32, "16384.2k"),
        (16_384_300.0, "16384.3k"),
        (16_384_700.0, "16384.7k"),
        (194_801_600.0, "194801.6k"),
    ] {
        for half_width in [80.0, 800.0] {
            let (min, max) = (value - half_width, value + half_width);
            assert_eq!(label(min, max, value), text);
            assert_eq!(label(-max, -min, -value), format!("-{text}"));
        }
    }
    assert_eq!(
        label(10_000_000.0, 10_000_010.0, 10_000_004.0),
        "10000.004k"
    );
    // Rounding up to the next power of ten
    assert_eq!(label(0.0, 20_000.0, 9999.96), "10.0k");
    assert_eq!(label(-20_000.0, 0.0, -9999.96), "-10.0k");
    assert_eq!(label(9999.9, 10_000.0, 9999.999), "9.999999k");
}

/// Every integer up to 2^24 is an `f32`, so its label in thousands is known.
#[test]
fn linear_scale_labels_of_whole_hertz_are_exact() {
    for first in [1_000u32, 999_990, 8_388_000, 16_384_000, 16_777_000] {
        for value in first..first + 200 {
            let (min, max) = (value as f32 - 8.0, value as f32 + 8.0);
            let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
            let thousands = format!("{}.{:03}", value / 1000, value % 1000);
            let thousands = thousands.trim_end_matches('0');
            let text = if thousands.ends_with('.') {
                format!("{thousands}0k")
            } else {
                format!("{thousands}k")
            };
            assert_eq!(scale.format_value(value as f32), text.as_str());
        }
    }
}

fn linear(min: f32, max: f32) -> LinearScale {
    LinearScale::new(ScaleConfig::new(min, max)).unwrap()
}

/// The largest `f32` below a positive `value`
fn just_below(value: f32) -> f32 {
    f32::from_bits(value.to_bits() - 1)
}

/// The places follow from a sixteenth of the range: one more as soon as it is
/// below a power of ten.
#[test]
fn a_sixteenth_of_the_range_decides_the_places() {
    // A sixteenth is 10, and then a little less
    assert_eq!(linear(1200.0, 1360.0).format_value(1234.0), "1.23k");
    assert_eq!(linear(1200.0, 1359.0).format_value(1234.0), "1.234k");
    // A sixteenth is 1, and then a little less
    assert_eq!(linear(0.0, 16.0).format_value(2.7), "3");
    assert_eq!(linear(0.0, 15.9).format_value(2.7), "2.7");

    assert_eq!(linear(2.0, 3.0).format_value(2.3456), "2.35");
    assert_eq!(linear(0.0, 1.0).format_value(0.123_45), "0.12");
    assert_eq!(linear(0.0, 0.004).format_value(0.001_234), "1.2e-3");
}

/// `max` and values just beside the limits get the places of the range too,
/// other values do not.
#[test]
fn the_ends_of_a_narrow_scale_have_its_places() {
    let scale = linear(2.0, 2.5);
    for (value, text) in [
        (2.0f32, "2"),
        (2.5, "2.5"),
        (1.99, "1.99"),
        (2.51, "2.51"),
        (1.2345, "1"),
        (3.2345, "3"),
        (-2.2345, "-2"),
    ] {
        assert_eq!(scale.format_value(value), text);
    }
}

#[test]
fn the_form_of_a_label_changes_at_1000_and_1_and_a_hundredth() {
    let scale = linear(0.0, 100_000.0);
    for (value, at, below) in [
        (1000.0f32, "1.0k", "1000"),
        (1.0, "1", "1.00"),
        (0.01, "0.01", "1.0e-2"),
    ] {
        assert_eq!(scale.format_value(value), at);
        assert_eq!(scale.format_value(just_below(value)), below);
    }
}

/// Sixteen ticks have fifteen gaps: 0..14.2 needs one decimal.
#[test]
fn sixteen_ticks_and_tiny_or_very_narrow_ranges_have_different_labels() {
    assert_labels_tell_ticks_apart(&scale_labels(0.0, 14.2, 16));
    // Below the smallest normal `f32`
    assert_labels_tell_ticks_apart(&scale_labels(9.0e-40, 9.05e-40, 3));
    assert_labels_tell_ticks_apart(&scale_labels(1.0e-20, 1.0001e-20, 5));
    // Ticks 25 `f32` steps apart
    let max = f32::from_bits(0.01f32.to_bits() + 50);
    assert_labels_tell_ticks_apart(&scale_labels(0.01, max, 3));
}

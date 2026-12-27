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

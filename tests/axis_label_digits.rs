//! Neighbouring ticks never share a label: values from 2^31, and steps of seven
//! and more decimals.
//!
//! The labels are made with `f32` and integer arithmetic only, so they are the
//! same on every maths backend.

use embedded_charts::axes::{
    traits::{AxisValue, TickGenerator},
    LinearTickGenerator,
};

/// `(value, label)` of the major ticks
fn ticks(min: f32, max: f32, count: usize) -> Vec<(f32, String)> {
    LinearTickGenerator::new(count)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| (tick.value, tick.label.as_ref().unwrap().to_string()))
        .collect()
}

fn labels(min: f32, max: f32, count: usize) -> Vec<String> {
    ticks(min, max, count)
        .into_iter()
        .map(|tick| tick.1)
        .collect()
}

/// The number a label shows
fn read(label: &str) -> f64 {
    label
        .parse()
        .unwrap_or_else(|_| panic!("{label:?} is not a number"))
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

#[test]
fn labels_from_2_pow_31_have_the_digits_of_the_step() {
    // Six digits gave "3.45461e9" for two ticks 5000 apart
    assert_eq!(
        labels(3.4546e9, 3.45464e9, 10),
        [
            "3.4546e9",
            "3.454605e9",
            "3.45461e9",
            "3.454615e9",
            "3.45462e9",
            "3.454625e9",
            "3.45463e9",
            "3.454635e9",
            "3.45464e9"
        ]
    );
    for (min, max, count) in [
        (3.0e9f32, 3.00001e9f32, 3),
        (3.4546e9, 3.45464e9, 10),
        (-7.123e12, -7.122e12, 7),
        (1.0e20, 1.00001e20, 5),
        (2.99999e38, 3.0e38, 6),
        (2.0e9, 2.3e9, 20),
    ] {
        assert_labels_tell_ticks_apart(&ticks(min, max, count));
    }
}

#[test]
fn labels_with_seven_and_more_decimals_differ() {
    // The digits after the point were rounded in f32: "0.48508008" twice
    assert_eq!(
        labels(0.48508, 0.485_080_4, 9),
        [
            "0.48508000",
            "0.48508005",
            "0.48508010",
            "0.48508015",
            "0.48508020",
            "0.48508025",
            "0.48508030",
            "0.48508035",
            "0.48508040"
        ]
    );
    for (min, max, count) in [
        (0.48508f32, 0.485_080_4f32, 9),
        (0.758_405, 0.758_406, 11),
        (-0.031_250_1, -0.031_25, 6),
        (0.001, 0.001_000_1, 5),
    ] {
        assert_labels_tell_ticks_apart(&ticks(min, max, count));
    }
}

#[test]
fn labels_of_steps_below_1e_9_use_an_exponent() {
    // More than nine decimals: six digits gave "0.00057226" for every tick
    assert_eq!(
        labels(0.000_572_26, 0.000_572_262, 11),
        [
            "5.7226e-4",
            "5.722602e-4",
            "5.722604e-4",
            "5.722606e-4",
            "5.722608e-4",
            "5.72261e-4",
            "5.722612e-4",
            "5.722614e-4",
            "5.722616e-4",
            "5.722618e-4",
            "5.72262e-4"
        ]
    );
    for (min, max, count) in [
        (0.000_572_26f32, 0.000_572_262f32, 11),
        (1.0e-5, 1.000_01e-5, 6),
        (-3.0e-12, 3.0e-12, 7),
        (4.25e-30, 4.26e-30, 5),
    ] {
        assert_labels_tell_ticks_apart(&ticks(min, max, count));
    }
    // Zero stays "0"
    assert_eq!(
        labels(-1.0e-10, 1.0e-10, 5),
        ["-1e-10", "-5e-11", "0", "5e-11", "1e-10"]
    );
}

#[test]
fn format_rounds_the_decimal_digits_once() {
    // 0.43483049: the product with 10^6 was rounded up to ...830.5 first
    assert_eq!(AxisValue::format(&0.434_830_5_f32), "0.43483");
    assert_eq!(AxisValue::format(&0.125_f32), "0.125");
    assert_eq!(AxisValue::format(&-0.000_594_981_5_f32), "-0.000594981");
    assert_eq!(AxisValue::format(&16_777_215.5_f32), "16777216");
    assert_eq!(AxisValue::format(&0.999_999_94_f32), "1");
}

#[test]
fn ordinary_axes_keep_their_labels() {
    assert_eq!(
        labels(0.0, 1.0, 6),
        ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]
    );
    assert_eq!(labels(0.0, 100.0, 6), ["0", "20", "40", "60", "80", "100"]);
    assert_eq!(labels(-0.05, 0.05, 5), ["-0.05", "0.00", "0.05"]);
    assert_eq!(
        labels(1000.0, 1001.0, 6),
        ["1000.0", "1000.2", "1000.4", "1000.6", "1000.8", "1001.0"]
    );
    assert_eq!(
        labels(0.0, 4.0e9, 5),
        ["0", "1000000000", "2000000000", "3e9", "4e9"]
    );
    assert_eq!(
        labels(0.0, 1.0e-6, 3),
        ["0.0000000", "0.0000005", "0.0000010"]
    );
    let whole: Vec<String> = LinearTickGenerator::new(6)
        .generate_ticks(0, 2_000_000_000, 32)
        .iter()
        .map(|tick| tick.label.as_ref().unwrap().to_string())
        .collect();
    assert_eq!(
        whole,
        ["0", "500000000", "1000000000", "1500000000", "2000000000"]
    );
}

//! Labels of the axis scales are readable for very large and very small
//! values: never empty, cut off, or a zero that stands for another value.

use embedded_charts::axes::scale::{
    CustomScale, LinearScale, LogarithmicScale, ScaleConfig, ScaleTransform,
};

/// The number a label shows; reads the `k` and `10^` forms too.
fn read(label: &str) -> f64 {
    let number = if let Some(power) = label.strip_prefix("10^") {
        format!("1e{power}").parse()
    } else if let Some(thousands) = label.strip_suffix('k') {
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

fn scales() -> [(&'static str, Box<dyn ScaleTransform>); 4] {
    let config = ScaleConfig::new(1.0, 100.0);
    [
        ("linear", Box::new(LinearScale::new(config).unwrap())),
        ("log10", Box::new(LogarithmicScale::base10(config).unwrap())),
        (
            "log2",
            Box::new(LogarithmicScale::new(config, 2.0).unwrap()),
        ),
        ("custom", Box::new(CustomScale::new(config, Ok, Ok))),
    ]
}

#[test]
fn scale_labels_of_huge_values_use_an_exponent() {
    for (name, scale) in scales() {
        assert_eq!(scale.format_value(3e38), "3.0e38", "{name}");
        assert_eq!(scale.format_value(-3e38), "-3.0e38", "{name}");
        assert_shows(&scale.format_value(f32::MAX), f32::MAX);
        assert_shows(&scale.format_value(f32::MIN), f32::MIN);
    }
}

#[test]
fn scale_labels_of_small_values_are_not_zero() {
    let [_, (_, log10), (_, log2), (_, custom)] = scales();
    assert_eq!(log10.format_value(0.05), "0.05");
    assert_eq!(log10.format_value(0.002), "2.0e-3");
    assert_eq!(log10.format_value(-1e-7), "-1.0e-7");
    for scale in [log2, custom] {
        assert_eq!(scale.format_value(0.05), "0.05");
        assert_eq!(scale.format_value(0.001), "1.0e-3");
        assert_eq!(scale.format_value(-1e-7), "-1.0e-7");
    }
}

#[test]
fn scale_labels_show_every_magnitude() {
    for (_, scale) in scales() {
        for exponent in -45..=38 {
            for digit in 1..=9 {
                let value: f32 = format!("{digit}e{exponent}").parse().unwrap();
                // Skips values that are 0 or infinite in f32
                if value > 0.0 && value.is_finite() {
                    assert_shows(&scale.format_value(value), value);
                    assert_shows(&scale.format_value(-value), -value);
                }
            }
        }
    }
}

#[test]
fn scale_labels_that_fit_keep_their_form() {
    let [(_, linear), (_, log10), (_, log2), (_, custom)] = scales();
    // The longest plain forms
    assert_eq!(linear.format_value(1.7e9), "1700000.0k");
    assert_eq!(
        linear.format_value(8_796_093_022_208_000.0),
        "8796093022208.0k"
    );
    assert_eq!(linear.format_value(0.001), "1.0e-3");
    assert_eq!(log10.format_value(1.7e9), "1700000000");
    assert_eq!(log10.format_value(0.001), "10^-3");
    assert_eq!(log10.format_value(0.25), "0.2");
    assert_eq!(log10.format_value(0.0), "0.0");
    assert_eq!(log2.format_value(-5.0), "-5.00");
    assert_eq!(log2.format_value(0.0), "0.00");
    assert_eq!(log2.format_value(0.01), "0.01");
    assert_eq!(custom.format_value(1e10), "10000000000.00");
}

#[test]
fn scale_labels_of_values_that_are_not_finite_say_so() {
    for (value, text) in [
        (f32::NAN, "NaN"),
        (f32::INFINITY, "inf"),
        (f32::NEG_INFINITY, "-inf"),
    ] {
        for (name, scale) in scales() {
            assert_eq!(scale.format_value(value), text, "{name}");
        }
    }
}

/// The largest `f32` below a positive `value`
fn just_below(value: f32) -> f32 {
    f32::from_bits(value.to_bits() - 1)
}

#[test]
fn scale_labels_change_their_form_at_fixed_values() {
    let [_, (_, log10), (_, log2), (_, custom)] = scales();
    for (scale, value, at, below) in [
        (&log10, 0.0095f32, "0.01", "9.5e-3"),
        (&log10, 0.095, "0.1", "0.09"),
        (&log2, 0.0095, "0.01", "9.5e-3"),
        (&log2, 1.0, "1.0", "1.00"),
        (&log2, 1000.0, "1000", "1000.0"),
        (&custom, 0.0095, "0.01", "9.5e-3"),
    ] {
        assert_eq!(scale.format_value(value), at);
        assert_eq!(scale.format_value(just_below(value)), below);
    }
}

/// Every power of ten below 1000 is written as one, however exact the
/// logarithm of the maths backend is, and a value 3 % beside it is not.
#[test]
fn log10_labels_of_powers_of_ten() {
    let [_, (_, log10), ..] = scales();
    for exponent in -37..=2 {
        let power: f32 = format!("1e{exponent}").parse().unwrap();
        for value in [power, power * 0.9999, power * 1.0001] {
            let label = log10.format_value(value);
            // `10^-0` for a value just below 1
            let label = label.replace("^-0", "^0");
            assert_eq!(label, format!("10^{exponent}"), "{value:e}");
        }
    }
    for (value, text) in [(1.03f32, "1.0"), (97.0, "97.0"), (103.0, "103.0")] {
        assert_eq!(log10.format_value(value), text);
    }
}

#[test]
fn custom_scale_labels_of_zero_and_negative_values() {
    let [.., (_, custom)] = scales();
    assert_eq!(custom.format_value(0.0), "0.00");
    assert_eq!(custom.format_value(-5.0), "-5.00");
}

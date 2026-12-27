//! A log10 scale labels values just below 1 as `10^0`, not as `10^-0`.

use embedded_charts::axes::scale::{LogarithmicScale, ScaleConfig, ScaleTransform};

/// The logarithm of such a value rounds to -0.0.
#[test]
fn log10_labels_have_no_negative_zero() {
    let log10 = LogarithmicScale::base10(ScaleConfig::new(1.0, 100.0)).unwrap();
    for value in [0.98f32, 0.99, 0.999, 1.0, 1.01] {
        assert_eq!(log10.format_value(value), "10^0", "{value}");
    }
}

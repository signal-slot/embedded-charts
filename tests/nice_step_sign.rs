//! `f32::nice_step` takes its power of ten from the decade of `|value|`, so the
//! sign of the value does not change it.

use embedded_charts::axes::traits::AxisValue;

#[track_caller]
fn assert_same_step(text: &str) {
    let power: f32 = text.parse().unwrap();
    assert_eq!(f32::nice_step(power), power, "nice_step({text})");
    assert_eq!(f32::nice_step(-power), power, "nice_step(-{text})");
}

#[test]
fn every_power_of_ten_has_the_same_step_for_both_signs() {
    for exponent in -37..=38 {
        let power: f32 = format!("1e{exponent}").parse().unwrap();
        assert_eq!(
            f32::nice_step(-power).to_bits(),
            f32::nice_step(power).to_bits(),
            "nice_step(-1e{exponent})"
        );
    }
}

/// The value times the inverse of its power of ten is just below 1 in `f32`.
#[test]
fn negative_1e17_and_1e31_stay_in_their_decade() {
    assert_same_step("1e17");
    assert_same_step("1e31");
}

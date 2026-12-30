//! A case that a mutation check of the decimal tick label formatting found
//! unpinned.
//!
//! The labels are made with `f32` and integer arithmetic only, so they are the
//! same on every maths backend.

use core::fmt;

use embedded_charts::axes::{
    traits::{AxisValue, TickGenerator},
    LinearTickGenerator,
};

/// A user's axis value that reads like the plain number: it implements only
/// what [`AxisValue`] requires.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Metres(f32);

impl fmt::Display for Metres {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl AxisValue for Metres {
    fn to_f32(self) -> f32 {
        self.0
    }

    fn from_f32(value: f32) -> Self {
        Self(value)
    }

    fn nice_step(range: Self) -> Self {
        Self(f32::nice_step(range.0))
    }

    fn format(&self) -> heapless::String<16> {
        self.0.format()
    }
}

fn labels(min: f32, max: f32) -> Vec<String> {
    LinearTickGenerator::new(10)
        .generate_ticks(Metres(min), Metres(max), 32)
        .iter()
        .map(|tick| tick.label.as_ref().unwrap().to_string())
        .collect()
}

/// `metres` (from `10^9` to below `10^10`) as `3.454605e9`, without trailing
/// zeros.
fn exponent_form(metres: u64) -> String {
    let digits = format!("{}.{:09}", metres / 1_000_000_000, metres % 1_000_000_000);
    let digits = digits.trim_end_matches('0').trim_end_matches('.');
    format!("{digits}e9")
}

/// From 2^31 a label is in exponent form with the digits that the step needs,
/// also where the step has no decimals. Six digits would give two ticks 5000
/// apart the same label.
#[test]
fn large_labels_of_a_user_type_have_the_digits_of_the_step() {
    let expected: Vec<String> = (0..=8)
        .map(|tick| exponent_form(3_454_600_000 + 5_000 * tick))
        .collect();
    assert_eq!(labels(3.4546e9, 3.45464e9), expected);

    let negated: Vec<String> = expected
        .iter()
        .rev()
        .map(|label| format!("-{label}"))
        .collect();
    assert_eq!(labels(-3.45464e9, -3.4546e9), negated);
}

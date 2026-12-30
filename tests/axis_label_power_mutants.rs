//! Cases that a mutation check of the label formatting around the stepped
//! power of ten (`format_trimmed` and its helpers) found unpinned.

use core::fmt;

use embedded_charts::axes::{
    traits::{AxisValue, TickGenerator},
    LinearTickGenerator,
};

#[track_caller]
fn assert_formats(value: f32, expected: &str) {
    assert_eq!(value.format().as_str(), expected, "{value:e}");
}

#[track_caller]
fn assert_labels<T: AxisValue + fmt::Debug>(min: T, max: T, expected: &[&str]) {
    let ticks = LinearTickGenerator::new(3).generate_ticks(min, max, 32);
    let labels: Vec<&str> = ticks
        .iter()
        .filter_map(|tick| tick.label.as_deref())
        .collect();
    assert_eq!(labels, expected, "{min:?}..{max:?}");
}

/// An axis value that sorts and steps as `at`, but stands for `shown` where
/// `at` is the `f32` with the bits `AT`; `SHOWN` are the bits of that number.
///
/// The ticks of an `f32` axis are multiples of its step, so they never have the
/// digits that some cases below need. A type of the user can.
#[derive(Debug, Clone, Copy)]
struct Relabelled<const AT: u32, const SHOWN: u32> {
    at: f32,
    shown: f32,
}

impl<const AT: u32, const SHOWN: u32> PartialEq for Relabelled<AT, SHOWN> {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}

impl<const AT: u32, const SHOWN: u32> PartialOrd for Relabelled<AT, SHOWN> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        self.at.partial_cmp(&other.at)
    }
}

impl<const AT: u32, const SHOWN: u32> fmt::Display for Relabelled<AT, SHOWN> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.shown.fmt(f)
    }
}

impl<const AT: u32, const SHOWN: u32> AxisValue for Relabelled<AT, SHOWN> {
    fn to_f32(self) -> f32 {
        self.shown
    }

    fn from_f32(value: f32) -> Self {
        let shown = if value.to_bits() == AT {
            f32::from_bits(SHOWN)
        } else {
            value
        };
        Self { at: value, shown }
    }

    fn nice_step(range: Self) -> Self {
        Self::from_f32(f32::nice_step(range.shown))
    }

    fn format(&self) -> heapless::String<16> {
        self.shown.format()
    }
}

/// Labels of the axis `-end..end`, with the tick at `AT` standing for `SHOWN`.
#[track_caller]
fn assert_relabelled<const AT: u32, const SHOWN: u32>(end: f32, expected: &[&str]) {
    let limit = |value| Relabelled::<AT, SHOWN> {
        at: value,
        shown: value,
    };
    assert_labels(limit(-end), limit(end), expected);
}

/// The power of ten is stepped by exactly ten: a factor a little below it adds
/// a decimal to a value just under the limit of six digits.
#[test]
fn power_steps_by_no_less_than_ten() {
    assert_formats(0.999_995, "0.99999");
}

/// A factor a little above ten leaves a decimal out.
#[test]
fn power_steps_by_no_more_than_ten() {
    assert_formats(0.999_994_5, "0.999995");
}

/// The longest label takes 21 bytes before it is cut to 16: the sign must not
/// be lost.
#[test]
fn longest_label_keeps_its_sign() {
    assert_relabelled::<{ 0.0f32.to_bits() }, { (-2_147_483_520.0f32).to_bits() }>(
        1.0e-9,
        &["-0.000000001", "-2147483520.0000", "0.000000001"],
    );
}

/// A label that is cut loses its last decimals, not its first digits.
#[test]
fn long_label_keeps_its_first_digits() {
    assert_relabelled::<{ 0.0f32.to_bits() }, { 1.0e8f32.to_bits() }>(
        1.0e-9,
        &["-0.000000001", "100000000.000000", "0.000000001"],
    );
}

/// A negative value that rounds to zero has no sign.
#[test]
fn negative_value_that_rounds_to_zero_has_no_sign() {
    assert_relabelled::<{ (-0.5f32).to_bits() }, { (-0.004f32).to_bits() }>(
        0.5,
        &["0.0", "0.0", "0.5"],
    );
}

/// A negative value whose only digit is a last decimal of 1 keeps its sign.
#[test]
fn negative_value_of_one_last_decimal_keeps_its_sign() {
    assert_labels(-0.1f32, 0.1, &["-0.1", "0.0", "0.1"]);
}

/// 6e-10 has its ninth decimal rounded up: the lowest binary exponents that do
/// not give zero.
#[test]
fn ninth_decimal_of_values_below_1e_9_is_rounded_up() {
    assert_relabelled::<{ (-1.0e-9f32).to_bits() }, { (-6.0e-10f32).to_bits() }>(
        1.0e-9,
        &["-0.000000001", "0.000000000", "0.000000001"],
    );
}

//! Ticks are exact multiples of their step where `f32` is not exact any more:
//! labels of large `f32` values, and positions of `i32` ticks from 2^23 up to
//! both ends of the type.
//!
//! All of this is plain `f32` and integer arithmetic, so the results are the
//! same on every maths backend.

use embedded_charts::axes::{
    traits::{Axis, AxisValue, TickGenerator},
    AxisOrientation, AxisPosition, LinearAxis, LinearTickGenerator,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Values and labels of the major ticks
fn ticks<T: AxisValue>(min: T, max: T, count: usize) -> Vec<(T, String)> {
    LinearTickGenerator::new(count)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| (tick.value, tick.label.as_ref().unwrap().to_string()))
        .collect()
}

fn labels(min: f32, max: f32, count: usize) -> Vec<String> {
    ticks(min, max, count).into_iter().map(|t| t.1).collect()
}

fn values(min: i32, max: i32, count: usize) -> Vec<i32> {
    ticks(min, max, count).into_iter().map(|t| t.0).collect()
}

#[test]
fn labels_of_large_f32_ticks_are_multiples_of_the_step() {
    // One hour of time stamps in seconds. f32 has every 128th number here, and
    // the labels were 1700001024, 1700002048 and 1700002944
    assert_eq!(
        labels(1_700_000_000.0, 1_700_003_600.0, 5),
        ["1700000000", "1700001000", "1700002000", "1700003000"]
    );
    // Also on a wide axis: 1564999936 and 1575000064
    assert_eq!(
        labels(1.563e9, 1.59e9, 8),
        [
            "1565000000",
            "1570000000",
            "1575000000",
            "1580000000",
            "1585000000",
            "1590000000"
        ]
    );
    // A counter: 123456848, 123456896 and 123456952
    assert_eq!(
        labels(123_456_792.0, 123_456_992.0, 5),
        ["123456800", "123456850", "123456900", "123456950"]
    );
    assert_eq!(
        labels(-123_456_992.0, -123_456_792.0, 5),
        ["-123456950", "-123456900", "-123456850", "-123456800"]
    );
}

#[test]
fn labels_of_neighbouring_f32_values_differ() {
    // The number before the exponent was an f32 quotient, often equal for
    // neighbours: "8.1755123e9" twice
    for (min, steps, count) in [
        (8.175_512e9f32, 6, 8),
        (8.196_073_5e9, 3, 7),
        (4.257_189e9, 3, 3),
        (4.649_477e-5, 2, 5),
        (9.512_937_4e-4, 6, 6),
    ] {
        let max = f32::from_bits(min.to_bits() + steps);
        let labels = labels(min, max, count);
        assert!(labels.len() >= 2, "{min:e}..{max:e}: {labels:?}");
        for pair in labels.windows(2) {
            assert_ne!(pair[0], pair[1], "{min:e}..{max:e}: {labels:?}");
        }
    }
    assert_eq!(
        labels(4.257_189e9, 4.257_19e9, 3),
        ["4.257189e9", "4.2571895e9", "4.25719e9"]
    );
}

#[test]
fn integer_ticks_are_exact_multiples_of_the_step() {
    // From 2^23 on, odd values were rounded up
    assert_eq!(
        values(12_183_344, 12_183_346, 5),
        [12_183_344, 12_183_345, 12_183_346]
    );
    // 16777224 instead of 16777225
    assert_eq!(values(16_777_217, 16_777_227, 5), [16_777_220, 16_777_225]);
    // One tick only: both limits are the same f32
    assert_eq!(
        values(1_700_000_000, 1_700_000_060, 5),
        [1_700_000_000, 1_700_000_020, 1_700_000_040, 1_700_000_060]
    );
    assert_eq!(
        values(1_700_000_000, 1_700_003_600, 5),
        [1_700_000_000, 1_700_001_000, 1_700_002_000, 1_700_003_000]
    );
    let shown = ticks(1_700_000_000, 1_700_003_600, 5);
    for (value, label) in shown {
        assert_eq!(value.to_string(), label);
    }
}

#[test]
fn integer_ticks_at_the_ends_of_i32_are_not_saturated() {
    // The tick after the last one was cut to i32::MAX and drawn there
    assert_eq!(
        values(956_780_934, i32::MAX, 5),
        [1_000_000_000, 1_500_000_000, 2_000_000_000]
    );
    assert_eq!(
        values(i32::MIN, -956_780_934, 5),
        [-2_000_000_000, -1_500_000_000, -1_000_000_000]
    );
    // The step 5e9 is too large for i32
    for count in [2, 5] {
        assert_eq!(
            values(i32::MIN, i32::MAX, count),
            [-2_000_000_000, 0, 2_000_000_000]
        );
    }
    assert_eq!(
        values(i32::MAX - 7, i32::MAX, 8),
        [
            2_147_483_640,
            2_147_483_641,
            2_147_483_642,
            2_147_483_643,
            2_147_483_644,
            2_147_483_645,
            2_147_483_646,
            i32::MAX
        ]
    );
    assert_eq!(values(i32::MIN, i32::MIN + 1, 2), [i32::MIN, i32::MIN + 1]);
}

#[test]
fn minor_ticks_of_large_integers_are_exact() {
    let ticks = LinearTickGenerator::new(3)
        .with_minor_ticks(4)
        .generate_ticks(1_700_000_000, 1_700_000_020, 32);
    let shown: Vec<(i32, bool)> = ticks
        .iter()
        .map(|t| (t.value - 1_700_000_000, t.is_major))
        .collect();
    assert_eq!(
        shown,
        [
            (0, true),
            (2, false),
            (4, false),
            (6, false),
            (8, false),
            (10, true),
            (12, false),
            (14, false),
            (16, false),
            (18, false),
            (20, true)
        ]
    );
}

#[test]
fn large_integers_are_drawn_at_their_place() {
    let viewport = Rectangle::new(Point::zero(), Size::new(61, 61));
    let axis = |orientation, position| {
        LinearAxis::<i32, Rgb565>::new(1_700_000_000, 1_700_000_060, orientation, position)
    };
    // One pixel per second. All values were at pixel 30 before
    let x = axis(AxisOrientation::Horizontal, AxisPosition::Bottom);
    let y = axis(AxisOrientation::Vertical, AxisPosition::Left);
    for offset in [0, 1, 20, 40, 59, 60] {
        assert_eq!(x.transform_value(1_700_000_000 + offset, viewport), offset);
    }
    let height = y.transform_value(1_700_000_000, viewport);
    assert_eq!(y.transform_value(1_700_000_020, viewport), height - 20);
    // The whole range of i32
    let wide = LinearAxis::<i32, Rgb565>::new(
        i32::MIN,
        i32::MAX,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    assert_eq!(wide.transform_value(i32::MIN, viewport), 0);
    assert_eq!(wide.transform_value(i32::MAX, viewport), 60);
}

#[test]
fn ordinary_ticks_stay() {
    assert_eq!(
        labels(0.0, 1.0, 6),
        ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]
    );
    assert_eq!(labels(-0.05, 0.05, 5), ["-0.05", "0.00", "0.05"]);
    assert_eq!(
        labels(0.0, 2.0e4, 5),
        ["0", "5000", "10000", "15000", "20000"]
    );
    assert_eq!(
        labels(0.0, 4.0e9, 5),
        ["0", "1000000000", "2000000000", "3e9", "4e9"]
    );
    assert_eq!(
        labels(-1.0e-10, 1.0e-10, 5),
        ["-1e-10", "-5e-11", "0", "5e-11", "1e-10"]
    );
    assert_eq!(values(0, 100, 6), [0, 20, 40, 60, 80, 100]);
    assert_eq!(values(-3, 3, 4), [-2, 0, 2]);
}

/// An axis type outside the crate, which knows only the public methods.
macro_rules! outside_type {
    ($name:ident, $inner:ty, $scale:expr) => {
        #[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
        struct $name($inner);

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(self.format().as_str())
            }
        }

        impl AxisValue for $name {
            fn to_f32(self) -> f32 {
                self.0 as f32 / $scale
            }
            fn from_f32(value: f32) -> Self {
                Self((value * $scale + if value < 0.0 { -0.5 } else { 0.5 }) as $inner)
            }
            fn nice_step(range: Self) -> Self {
                Self::from_f32(f32::nice_step(range.to_f32()))
            }
            fn format(&self) -> heapless::String<16> {
                self.to_f32().format()
            }
        }
    };
}
outside_type!(Byte, u8, 1.0);
outside_type!(Count, i32, 1.0);
outside_type!(Quarters, i32, 4.0);

#[test]
fn labels_of_types_with_few_values_show_the_tick() {
    // Tick 3 of step 100 is cut to 255 by the type. Its label was "300"
    let shown = ticks(Byte(0), Byte(255), 4);
    let labels: Vec<&str> = shown.iter().map(|t| t.1.as_str()).collect();
    assert_eq!(labels, ["0", "100", "200", "255"]);
    // The step 0.2 is held as 0.25: the label of 1.0 was "1.2"
    for (value, label) in ticks(Quarters(0), Quarters(4), 6) {
        let shown: f32 = label.parse().unwrap();
        assert!((shown - value.to_f32()).abs() <= 0.051, "{value}: {label}");
    }
}

#[test]
fn limits_that_are_equal_in_f32_keep_the_middle_and_one_tick() {
    let viewport = Rectangle::new(Point::zero(), Size::new(61, 61));
    let (min, max) = (Count(1_700_000_000), Count(1_700_000_060));
    let axis = LinearAxis::<Count, Rgb565>::new(
        min,
        max,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    assert_eq!(axis.transform_value(min, viewport), 30);
    assert_eq!(axis.transform_value(max, viewport), 30);
    assert_eq!(ticks(min, max, 5).len(), 1);
    // The number of the tick does not fit into i32, or only just
    for value in [1.7e9, -1.7e9, 3.0e9, -3.0e9, 3.0e38] {
        assert_eq!(ticks(value, value, 5).len(), 1, "{value}");
    }
}

/// Values outside the limits keep their side and their distance.
#[test]
fn integers_outside_the_limits_are_placed_outside() {
    let viewport = Rectangle::new(Point::new(200, 200), Size::new(101, 101));
    let x =
        LinearAxis::<i32, Rgb565>::new(0, 100, AxisOrientation::Horizontal, AxisPosition::Bottom);
    let y = LinearAxis::<i32, Rgb565>::new(0, 100, AxisOrientation::Vertical, AxisPosition::Left);
    for value in [-150, -10, -1, 101, 130] {
        assert_eq!(x.transform_value(value, viewport), 200 + value);
        assert_eq!(y.transform_value(value, viewport), 300 - value);
    }
}

/// The label of an integer tick is its value, also where the number of the
/// tick is too large for `f32`.
#[test]
fn labels_of_integers_a_few_steps_apart_are_exact() {
    for (min, max) in [
        (i32::MAX - 7, i32::MAX),
        (i32::MIN, i32::MIN + 7),
        (307_787_665, 307_787_669),
    ] {
        let shown = ticks(min, max, 8);
        assert!(shown.len() >= 5, "{shown:?}");
        for (value, label) in shown {
            assert_eq!(label, value.to_string());
        }
    }
}

/// Labels of an outside type that writes the plain number line up like those
/// of `f32`, and are as exact.
#[test]
fn plain_numbers_of_types_outside_the_crate_are_labelled_like_f32() {
    let shown = |ticks: Vec<(Quarters, String)>| -> Vec<String> {
        ticks.into_iter().map(|t| t.1).collect()
    };
    assert_eq!(
        shown(ticks(Quarters(0), Quarters(4), 3)),
        ["0.0", "0.5", "1.0"]
    );
    let labels: Vec<String> = ticks(Count(1_700_000_000), Count(1_700_003_600), 5)
        .into_iter()
        .map(|t| t.1)
        .collect();
    assert_eq!(
        labels,
        ["1700000000", "1700001000", "1700002000", "1700003000"]
    );
}

/// `N` values per unit
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct Parts<const N: i32>(i32);

impl<const N: i32> core::fmt::Display for Parts<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.format().as_str())
    }
}

impl<const N: i32> AxisValue for Parts<N> {
    fn to_f32(self) -> f32 {
        self.0 as f32 / N as f32
    }
    fn from_f32(value: f32) -> Self {
        Self((value * N as f32 + if value < 0.0 { -0.5 } else { 0.5 }) as i32)
    }
    fn nice_step(range: Self) -> Self {
        Self::from_f32(f32::nice_step(range.to_f32()))
    }
    fn format(&self) -> heapless::String<16> {
        self.to_f32().format()
    }
}

/// Where a type holds the step only roughly, the label is the value of the
/// tick with the decimals of the step, not the number of the tick.
#[test]
fn labels_of_a_step_held_roughly_show_the_value() {
    fn check<const N: i32>(from: i32) {
        // The step is 0.2, which no power of two holds
        let shown = ticks(Parts::<N>(from * N), Parts::<N>(from * N + N), 6);
        assert!(shown.len() >= 4, "{N}: {shown:?}");
        for (value, label) in shown {
            assert_eq!(label.find('.'), Some(label.len() - 2), "{N}: {label}");
            let away = label.parse::<f32>().unwrap() - value.to_f32();
            assert!(away.abs() <= 0.051, "{N}: {value:?} {label}");
        }
    }
    check::<4>(3);
    check::<256>(100);
    check::<1024>(500);
}

/// A unit of `2 + 2^-K`: the step 2 is held as this value.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct Unit<const K: i32>(i32);

impl<const K: i32> Unit<K> {
    const SIZE: f32 = 2.0 + 1.0 / (1 << K) as f32;
}

impl<const K: i32> core::fmt::Display for Unit<K> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.format().as_str())
    }
}

impl<const K: i32> AxisValue for Unit<K> {
    fn to_f32(self) -> f32 {
        self.0 as f32 * Self::SIZE
    }
    fn from_f32(value: f32) -> Self {
        Self((value / Self::SIZE + 0.5) as i32)
    }
    fn nice_step(range: Self) -> Self {
        Self::from_f32(f32::nice_step(range.to_f32()))
    }
    fn format(&self) -> heapless::String<16> {
        self.to_f32().format()
    }
}

/// A step that is only close to 2 is not counted as 2: that would label the
/// tick at 20001.2 as 20000.
#[test]
fn a_step_close_to_a_nice_one_is_not_taken_for_it() {
    fn check<const K: i32>(from: i32) {
        let shown = ticks(Unit::<K>(from), Unit::<K>(from + 4), 6);
        assert_eq!(shown.len(), 5, "{K}: {shown:?}");
        for (value, label) in shown {
            let away = label.parse::<f32>().unwrap() - value.to_f32();
            assert!(away.abs() <= 0.5, "{K}: {} {label}", value.to_f32());
        }
    }
    check::<6>(100);
    check::<10>(1000);
    check::<13>(10_000);
}

/// A tick that the type cannot hold is labelled with its value, also in the
/// exponent form and where the two are close.
#[test]
fn ticks_the_type_does_not_hold_are_labelled_with_their_value() {
    for (min, max, label) in [
        (i32::MIN, i32::MIN + 118, "-2.14748e9"),
        (i32::MAX - 7, i32::MAX, "2.14748e9"),
    ] {
        let shown = ticks(Count(min), Count(max), 9);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert_eq!(shown[0].1, label);
    }
    // The step is 0.005 and the second tick 1/256
    let shown = ticks(Parts::<256>(0), Parts::<256>(2), 2);
    let labels: Vec<&str> = shown.iter().map(|t| t.1.as_str()).collect();
    assert_eq!(labels, ["0.000", "0.004"]);
}

/// The step is recognised although dividing it by its power of ten does not
/// give exactly 1, 2 or 5: the labels have all its digits.
#[test]
fn steps_beside_their_decimal_value_give_exact_labels() {
    assert_eq!(
        labels(2.321_907_8e-9, 2.321_908e-9, 14),
        ["2.32190764e-9", "2.32190786e-9"]
    );
    assert_eq!(
        labels(2.970_463_7e-34, 2.970_530_2e-34, 15)[..3],
        ["2.970465e-34", "2.97047e-34", "2.970475e-34"]
    );
    assert_eq!(
        labels(4.999_314e-35, 4.999_461e-35, 9)[..3],
        ["4.99932e-35", "4.99934e-35", "4.99936e-35"]
    );
}

/// Tick numbers from 2^24 on are calculated in two parts: the tick is still
/// the `f32` nearest to its multiple.
#[test]
fn ticks_with_numbers_from_2_pow_24_are_at_their_multiple() {
    for (min, max, count) in [
        (9.780_596e-3f32, 9.780_597e-3, 3),
        (4.758_522_4e9, 4.758_523e9, 7),
        (9.416_639e-6, 9.416_64e-6, 6),
        (5.348_226_8e-2, 5.348_227e-2, 18),
    ] {
        let shown = ticks(min, max, count);
        assert_eq!(shown.len(), 2, "{shown:?}");
        for (value, label) in shown {
            let next = f32::from_bits(value.to_bits() + 1);
            let half = (f64::from(next) - f64::from(value)) / 2.0;
            let away = label.parse::<f64>().unwrap() - f64::from(value);
            assert!(away.abs() <= half, "{value:e} {label}");
        }
    }
}

/// Such a tick below 2^31 is labelled with the `f32` it is at, also below
/// zero.
#[test]
fn plain_labels_with_numbers_from_2_pow_24_show_the_f32() {
    assert_eq!(labels(-16_777_580.0, -16_777_580.0, 5), ["-16777580"]);
    assert_eq!(labels(16_777_580.0, 16_777_580.0, 5), ["16777580"]);
    assert_eq!(labels(4_193_099.8, 4_193_099.8, 11), ["4193099.8"]);
}

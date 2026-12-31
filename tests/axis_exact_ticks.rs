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

//! Minor ticks stand on the whole axis: before the first and after the last
//! major tick, and however many there are.

use embedded_charts::axes::{
    traits::{AxisValue, TickGenerator},
    Axis, AxisOrientation, AxisPosition, LinearAxisBuilder, LinearTickGenerator,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

fn minor<T: AxisValue>(min: T, max: T, count: usize, ratio: usize) -> Vec<T> {
    let ticks = LinearTickGenerator::new(count)
        .with_minor_ticks(ratio)
        .generate_ticks(min, max, 32);
    let minor = ticks.iter().filter(|t| !t.is_major);
    minor.map(|t| t.value).collect()
}

#[test]
fn minor_ticks_reach_both_ends_of_the_range() {
    // Major ticks at 20, 40, 60 and 80
    assert_eq!(minor(1.0f32, 99.0, 6, 1), [10.0, 30.0, 50.0, 70.0, 90.0]);
    // Major ticks at 0 and 50, and at -50 and 0
    assert_eq!(minor(0.0f32, 90.0, 5, 1), [25.0, 75.0]);
    assert_eq!(minor(-90.0f32, 30.0, 5, 1), [-75.0, -25.0, 25.0]);
    assert_eq!(minor(1i32, 99, 6, 1), [10, 30, 50, 70, 90]);
}

#[test]
fn a_range_that_ends_on_major_ticks_is_unchanged() {
    assert_eq!(minor(0.0f32, 40.0, 5, 1), [5.0, 15.0, 25.0, 35.0]);
    assert_eq!(minor(0i32, 40, 5, 1), [5, 15, 25, 35]);
}

/// In `f32`, 0.8 + 0.1 is more than 0.9.
#[test]
fn a_minor_tick_on_a_decimal_limit_is_not_lost() {
    for tenths in 1..200 {
        // Steps of 0.2 with one minor tick each: every tenth has a tick
        let (min, max) = (tenths as f32 / 10.0, (tenths + 9) as f32 / 10.0);
        let ticks = LinearTickGenerator::new(6)
            .with_minor_ticks(1)
            .generate_ticks(min, max, 32);
        assert_eq!(ticks.len(), 10, "{min}..{max}");
        assert!((ticks[0].value - min).abs() < 1e-5, "{min}..{max}");
        assert!((ticks[9].value - max).abs() < 1e-5, "{min}..{max}");
    }
}

/// An axis type outside the crate that ends at 0 and 255.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct Byte(u8);

impl core::fmt::Display for Byte {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AxisValue for Byte {
    fn to_f32(self) -> f32 {
        self.0 as f32
    }
    fn from_f32(value: f32) -> Self {
        Self((value + 0.5) as u8)
    }
    fn nice_step(range: Self) -> Self {
        Self::from_f32(f32::nice_step(range.to_f32()))
    }
    fn format(&self) -> heapless::String<16> {
        self.to_f32().format()
    }
}

/// The next minor tick would be at 260, or beyond `i32`.
#[test]
fn the_ends_of_a_type_are_no_minor_ticks() {
    assert_eq!(
        minor(Byte(30), Byte(255), 6, 1),
        [75, 125, 175, 225].map(Byte)
    );
    let near = |got: Vec<i32>, expected: &[i32]| {
        assert_eq!(got.len(), expected.len(), "{got:?}");
        for (got, expected) in got.iter().zip(expected) {
            assert!(got.abs_diff(*expected) <= 64, "{got} {expected}");
        }
    };
    near(
        minor(956_780_934, i32::MAX, 5, 1),
        &[1_250_000_000, 1_750_000_000],
    );
    near(
        minor(i32::MIN, -956_780_934, 5, 1),
        &[-1_750_000_000, -1_250_000_000],
    );
}

#[test]
fn minor_ticks_ascend_inside_the_limits_and_between_the_major_ones() {
    let limits = [-3.0e38, -7.3e4, -45.0, -9.0, -0.37, 0.0, 0.013, 5.5, 90.0];
    for (i, &min) in limits.iter().enumerate() {
        for &max in &limits[i..] {
            for (count, ratio) in [(2, 1), (5, 4), (10, 10), (20, 3)] {
                let ticks = LinearTickGenerator::new(count)
                    .with_minor_ticks(ratio)
                    .generate_ticks(min, max, 32);
                let case = format!("{min}..{max}, {count}, {ratio}");
                assert!(ticks.iter().all(|t| t.value >= min && t.value <= max));
                assert!(
                    ticks.windows(2).all(|t| t[0].value < t[1].value),
                    "{case}: {ticks:?}"
                );
            }
        }
    }
}

struct Columns(BTreeSet<i32>);

impl OriginDimensions for Columns {
    fn size(&self) -> Size {
        Size::new(400, 100)
    }
}

impl DrawTarget for Columns {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0.extend(pixels.into_iter().map(|p| p.0.x));
        Ok(())
    }
}

fn columns(max: f32, count: usize) -> BTreeSet<i32> {
    let axis = LinearAxisBuilder::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
        .range(0.0f32, max)
        .tick_count(count)
        .with_minor_ticks(4)
        .show_line(false)
        .show_labels(false)
        .build()
        .unwrap();
    let mut columns = Columns(BTreeSet::new());
    let viewport = Rectangle::new(Point::new(20, 10), Size::new(361, 41));
    axis.draw(viewport, &mut columns).unwrap();
    columns.0
}

#[test]
fn minor_ticks_reach_the_end_of_an_axis_with_many_ticks() {
    // Step 10 and four minor ticks in each: a tick every 2 of 90, or 8 px.
    // More than 32 ticks: from 54 on there were no minor ones.
    assert_eq!(columns(90.0, 10), (0..=45).map(|i| 20 + 8 * i).collect());
}

#[test]
fn minor_ticks_are_drawn_after_the_last_major_one() {
    // Step 20 and four minor ticks in each: a tick every 4 of 72, or 20 px.
    // The last major tick is at 60, pixel 320.
    assert_eq!(columns(72.0, 5), (0..=18).map(|i| 20 + 20 * i).collect());
}

/// The list has room for 32 ticks: all major ones, then minor ones from below.
#[test]
fn a_list_of_ticks_keeps_every_major_one() {
    for max_ticks in [0, 3, 10, 32, 1000] {
        let ticks = LinearTickGenerator::new(10)
            .with_minor_ticks(10)
            .generate_ticks(0.0f32, 90.0, max_ticks);
        assert_eq!(ticks.len(), max_ticks.min(32));
        let major = ticks.iter().filter(|t| t.is_major).count();
        assert_eq!(major, max_ticks.min(10));
    }
}

/// The ticks before the first major one must not push others off the list,
/// which a grid along the axis draws.
#[test]
fn a_full_list_starts_at_the_first_major_tick() {
    // Major ticks at 0, 10, .. 90 leave room for 22 minor ones: 2 to 54
    let values = minor(-5.0f32, 95.0, 11, 4);
    let expected = (1..28).filter(|i| i % 5 != 0).map(|i| 2.0 * i as f32);
    assert_eq!(values, expected.collect::<Vec<_>>());

    // Exactly 32 ticks, from -4 to 27, all fit: major ones every 5
    let ticks = LinearTickGenerator::new(8)
        .with_minor_ticks(4)
        .generate_ticks(-4i32, 27, 32);
    let values: Vec<i32> = ticks.iter().map(|t| t.value).collect();
    assert_eq!(values, (-4..=27).collect::<Vec<_>>());
    // One more does not
    let values = minor(-4i32, 28, 8, 4);
    assert_eq!(values[0], 1);
}

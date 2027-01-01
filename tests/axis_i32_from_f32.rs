//! `<i32 as AxisValue>::from_f32` rounds to the nearest whole number, also
//! where adding 0.5 in `f32` rounds by itself.
//!
//! Plain `f32` and integer arithmetic: the same on every maths backend.

use embedded_charts::axes::{
    traits::{Axis, AxisValue},
    AxisOrientation, AxisPosition, LinearAxis,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

fn round(value: f32) -> i32 {
    <i32 as AxisValue>::from_f32(value)
}

#[test]
fn whole_numbers_keep_their_value() {
    // From 2^23 on, f32 holds whole numbers only. `value + 0.5` is halfway
    // between two of them and was rounded to the even one: odd values came
    // out one too high
    for value in [8_388_609, 8_388_611, 12_183_345, 16_777_213, 16_777_215] {
        assert_eq!(round(value as f32), value);
        assert_eq!(round(-value as f32), -value);
    }
    // Every 1001st value from 2^23 to 2^24, odd and even
    for value in (8_388_608..=16_777_216).step_by(1001) {
        assert_eq!(round(value as f32), value);
        assert_eq!(round(-value as f32), -value);
    }
    // Below 2^23 and above 2^24 nothing was wrong
    for value in [0, 1, -1, 8_388_607, 16_777_216, 16_777_218, 2_147_483_520] {
        assert_eq!(round(value as f32), value);
        assert_eq!(round(-value as f32), -value);
    }
}

#[test]
fn the_largest_value_below_a_half_is_rounded_down() {
    // 0.49999997 + 0.5 is 1.0 in f32
    assert_eq!(round(0.499_999_97), 0);
    assert_eq!(round(-0.500_000_06), -1);
    // 2^22 + 0.5 has neighbours 0.5 apart
    assert_eq!(round(4_194_304.5), 4_194_305);
    assert_eq!(round(4_194_303.5), 4_194_304);
}

#[test]
fn halves_are_rounded_up_and_ends_are_cut_as_before() {
    for (value, whole) in [
        (0.0, 0),
        (0.4, 0),
        (0.5, 1),
        (0.6, 1),
        (1.5, 2),
        (2.5, 3),
        (-0.4, 0),
        (-0.5, 0),
        (-0.6, -1),
        (-1.5, -1),
        (-2.5, -2),
        (1.0e10, i32::MAX),
        (-1.0e10, i32::MIN),
        (f32::INFINITY, i32::MAX),
        (f32::NEG_INFINITY, i32::MIN),
        (f32::NAN, 0),
    ] {
        assert_eq!(round(value), whole, "{value}");
    }
}

#[test]
fn a_pixel_gives_the_value_drawn_there() {
    // One pixel per unit, from an odd value above 2^23
    let viewport = Rectangle::new(Point::zero(), Size::new(11, 11));
    let axis = LinearAxis::<i32, Rgb565>::new(
        8_388_609,
        8_388_619,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    for offset in 0..=10 {
        let value = 8_388_609 + offset;
        assert_eq!(axis.transform_value(value, viewport), offset);
        assert_eq!(axis.inverse_transform(offset, viewport), value);
    }
}

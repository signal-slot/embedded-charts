//! Smoke test for the robustness harness itself (see `robustness_support`).
#![cfg(feature = "line")]

mod robustness_support;

use embedded_charts::prelude::*;
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use proptest::prelude::*;
use robustness_support::*;

#[test]
fn recording_target_survives_extreme_coordinates() {
    let allowed = Rectangle::new(Point::new(0, 0), Size::new(10, 10));
    let mut t = RecordingTarget::<Rgb565>::with_allowed(allowed);
    for p in [
        Point::new(i32::MIN, i32::MIN),
        Point::new(i32::MAX, i32::MAX),
        Point::new(5, 5),
        Point::new(i32::MIN, 5),
    ] {
        Pixel(p, Rgb565::RED).draw(&mut t).unwrap();
    }
    // Primitives anchored at extreme corners must not panic either.
    Rectangle::new(Point::new(i32::MAX - 3, i32::MAX - 3), Size::new(2, 2))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::BLUE))
        .draw(&mut t)
        .unwrap();
    assert_eq!(t.pixels(), 8);
    assert_eq!(t.outside(), 7);
    assert_eq!(t.first_outside(), Some(Point::new(i32::MIN, i32::MIN)));
    assert!(t.bounding_box().size.width > 1 << 30);
}

#[test]
#[should_panic(expected = "outside")]
fn assert_inside_panics_when_outside() {
    let mut t =
        RecordingTarget::<Rgb565>::with_allowed(Rectangle::new(Point::zero(), Size::new(1, 1)));
    Pixel(Point::new(3, 3), Rgb565::RED).draw(&mut t).unwrap();
    t.assert_inside();
}

#[test]
fn strategies_produce_every_special_value() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::deterministic();
    let s = adversarial_f32();
    let (mut nan, mut inf, mut ninf, mut max, mut min, mut zero, mut nzero, mut sub) =
        (false, false, false, false, false, false, false, false);
    for _ in 0..5000 {
        let v = s.new_tree(&mut runner).unwrap().current();
        nan |= v.is_nan();
        inf |= v == f32::INFINITY;
        ninf |= v == f32::NEG_INFINITY;
        max |= v == f32::MAX;
        min |= v == f32::MIN;
        zero |= v == 0.0 && v.is_sign_positive();
        nzero |= v == 0.0 && v.is_sign_negative();
        sub |= v != 0.0 && v.is_subnormal();
    }
    assert!(nan && inf && ninf && max && min && zero && nzero && sub);

    let vp = adversarial_viewport();
    let (mut w0, mut w1, mut big, mut lo, mut hi) = (false, false, false, false, false);
    for _ in 0..5000 {
        let r = vp.new_tree(&mut runner).unwrap().current();
        w0 |= r.size.width == 0;
        w1 |= r.size.height == 1;
        big |= r.size.width >= u32::MAX / 2;
        lo |= r.top_left.x < i32::MIN + 64;
        hi |= r.top_left.y > i32::MAX - 64;
    }
    assert!(w0 && w1 && big && lo && hi);
}

proptest! {
    #[test]
    fn finite_strategy_is_finite(v in finite_f32()) {
        prop_assert!(v.is_finite());
    }

    #[test]
    fn normal_viewport_is_sane(r in normal_viewport()) {
        prop_assert!(r.size.width >= 40 && r.size.height >= 40);
    }

    #[test]
    fn all_equal_series_is_all_equal(s in all_equal_series(1..8usize)) {
        let f = s[0];
        prop_assert!(s.iter().all(|p| p.x.to_bits() == f.x.to_bits() && p.y.to_bits() == f.y.to_bits()));
    }

    /// One default LineChart with adversarial data and viewport must not panic.
    #[test]
    fn line_chart_adversarial_does_not_panic(
        pts in series_of(0..20usize),
        viewport in adversarial_viewport(),
    ) {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for p in pts {
            let _ = data.push(p);
        }
        let chart = LineChart::builder().line_color(Rgb565::BLUE).build().unwrap();
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = chart.draw(&data, chart.config(), viewport, &mut t);
    }
}

/// embedded-graphics adds the size of a rectangle to its corner in `i32`, so a
/// driver that intersects cannot take a rectangle that ends past `i32::MAX`.
#[test]
#[should_panic(expected = "does not fit i32")]
fn clipping_target_rejects_a_rectangle_past_i32() {
    let mut t = ClippingTarget::<Rgb565>::new(Rectangle::new(Point::zero(), Size::new(240, 240)));
    let past = Rectangle::new(Point::new(i32::MAX - 5, 0), Size::new(10, 10));
    let _ = t.fill_solid(&past, Rgb565::RED);
}

/// A draw that does not end is stopped.
#[test]
#[should_panic(expected = "draw calls")]
fn clipping_target_limits_the_draw_calls() {
    let mut t = ClippingTarget::<Rgb565>::new(Rectangle::new(Point::zero(), Size::new(1, 1)));
    loop {
        let _ = Pixel(Point::zero(), Rgb565::RED).draw(&mut t);
    }
}

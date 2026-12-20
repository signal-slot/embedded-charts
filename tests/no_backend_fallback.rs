//! Pins the no-math-backend fallback: with none of `floating-point`,
//! `libm-math`, `fixed-point`, `integer-math` or `cordic-math` enabled,
//! `Number` is `f32`, charts still draw and basic math works.
//!
//! The whole file is empty when any backend is enabled.
//!
//! Run with
//! `cargo test --no-default-features --features line --test no_backend_fallback`.

#![cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
)))]

use embedded_charts::math::{Math, Number};

#[test]
fn number_is_f32() {
    // Compiles only if `Number` and `f32` are the same type.
    fn same(x: Number) -> f32 {
        x
    }
    assert_eq!(same(1.5), 1.5f32);
    assert_eq!(core::mem::size_of::<Number>(), core::mem::size_of::<f32>());
}

#[test]
fn sqrt_sanity() {
    let r: f32 = Math::sqrt(4.0);
    assert!((r - 2.0).abs() < 0.05, "sqrt(4.0) = {r}");
}

#[cfg(feature = "line")]
mod line {
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LineChart,
    };
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
    use embedded_graphics::{
        mock_display::MockDisplay,
        pixelcolor::{Rgb565, RgbColor},
        prelude::*,
        primitives::Rectangle,
    };

    #[test]
    fn line_chart_draws() {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in [(0.0, 10.0), (1.0, 20.0), (2.0, 15.0), (3.0, 25.0)] {
            s.push(Point2D::new(x, y)).unwrap();
        }
        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::BLUE)
            .build()
            .unwrap();
        let mut d = MockDisplay::<Rgb565>::new();
        d.set_allow_overdraw(true);
        d.set_allow_out_of_bounds_drawing(true);
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
        chart.draw(&s, chart.config(), viewport, &mut d).unwrap();
        let drawn = d
            .affected_area()
            .points()
            .filter(|p| d.get_pixel(*p).is_some())
            .count();
        assert!(drawn > 0);
    }
}

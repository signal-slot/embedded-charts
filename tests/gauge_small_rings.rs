//! On a small ring a zone about a pixel long is several segments, each shorter
//! than a pixel. It still lies across the ring.
#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{traits::Chart, GaugeChart, GaugeType, NeedleShape},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

/// Columns and rows a red zone from `from` to `to` degrees covers.
fn size_of_zone(radius: u32, from: f32, to: f32) -> Size {
    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(GaugeType::FullCircle)
        .value_range(0.0, 360.0)
        .radius(radius)
        .clear_threshold_zones()
        .add_threshold_zone(from, to, Rgb565::RED)
        .needle_style(NeedleShape::Line, Rgb565::BLUE, 0.0, 0)
        .build()
        .unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, 0.0)).unwrap();
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    chart
        .draw(&data, chart.config(), viewport, &mut display)
        .unwrap();
    let red = Rectangle::new(Point::zero(), Size::new(64, 64))
        .points()
        .filter(|&p| display.get_pixel(p) == Some(Rgb565::RED));
    let (min, max) = red.fold(
        (Point::new_equal(64), Point::new_equal(-1)),
        |(min, max), p| (min.component_min(p), max.component_max(p)),
    );
    Rectangle::with_corners(min, max).size
}

#[test]
fn a_zone_of_two_short_segments_lies_across_a_small_ring() {
    for radius in [10, 12, 14] {
        // Six to seven degrees are two segments and about a pixel of arc.
        for sweep in [6.2, 6.6, 7.0] {
            for (middle, sideways) in [(90.0, false), (180.0, true), (270.0, false)] {
                let size = size_of_zone(radius, middle - sweep / 2.0, middle + sweep / 2.0);
                let (across, along) = if sideways {
                    (size.width, size.height)
                } else {
                    (size.height, size.width)
                };
                assert!(
                    across >= 7 && along <= 3,
                    "radius {radius}, {sweep} degrees at {middle}: {across} px across the ring, {along} along"
                );
            }
        }
    }
}

//! Failing example: without a floating-point backend `calculate_nice_range`
//! returns an upper limit below the data, and a line chart using that range
//! draws above its plot area. See ../library-faults.md.
//!
//! Not part of any build. From the repository root, copy it next to the
//! library's tests, run it and remove the copy:
//!
//! ```sh
//! cp tests/no-std-run/findings/library-faults/nice_range_cuts_data.rs tests/
//! cargo test --no-default-features --features fixed-point,line --test nice_range_cuts_data
//! rm tests/nice_range_cuts_data.rs
//! ```
//!
//! Fails with `fixed-point`, `integer-math` and `cordic-math`; passes with
//! `floating-point` and `libm-math`.

use embedded_charts::axes::range::{calculate_nice_range, RangeCalculationConfig};
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxisBuilder};
use embedded_charts::prelude::*;
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

#[test]
fn range_contains_the_data() {
    for (min, max) in [(-5.0, 5.0), (8.0, 41.0), (0.008, 0.09)] {
        let (lo, hi) = calculate_nice_range(min, max, RangeCalculationConfig::default());
        assert!(
            lo <= min && hi >= max && lo < hi,
            "data {min}..{max} gives the range {lo}..{hi}"
        );
    }
}

#[test]
fn line_stays_inside_the_plot_area() {
    let (lo, hi) = calculate_nice_range(-5.0, 5.0, RangeCalculationConfig::default());
    let axis = LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Vertical, AxisPosition::Left)
        .range(lo, hi)
        .build()
        .unwrap();
    let chart = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::RED)
        .with_y_axis(axis)
        .build()
        .unwrap();
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    data.push(Point2D::new(0.0, -5.0)).unwrap();
    data.push(Point2D::new(1.0, 5.0)).unwrap();
    let mut config: ChartConfig<Rgb565> = ChartConfig::default();
    config.margins = Margins::new(10, 10, 10, 30);
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);

    chart.draw(&data, &config, viewport, &mut display).unwrap();

    let plot_top = config.margins.apply_to(viewport).top_left.y;
    let line_top = (0..64)
        .flat_map(|y| (0..64).map(move |x| Point::new(x, y)))
        .find(|&p| display.get_pixel(p) == Some(Rgb565::RED))
        .expect("no line drawn")
        .y;
    assert!(
        line_top >= plot_top,
        "line reaches row {line_top}, the plot area starts at row {plot_top}"
    );
}

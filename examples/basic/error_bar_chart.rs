//! Error bars overlaid on a line chart (SDL2 simulator window).
//!
//! Run with: cargo run --example error_bar_chart --features error-bars

#[cfg(all(feature = "std", feature = "line"))]
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
#[cfg(all(feature = "std", feature = "line"))]
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
#[cfg(all(feature = "std", feature = "line"))]
use embedded_charts::prelude::*;

#[cfg(all(feature = "std", feature = "line"))]
#[path = "../common/mod.rs"]
mod common;

#[cfg(all(feature = "std", feature = "line"))]
fn main() -> ChartResult<()> {
    use common::{window, WindowConfig};

    let samples = [
        (0.0, 20.0, 1.0, 1.0),
        (1.0, 22.0, 1.5, 0.5),
        (2.0, 25.0, 2.0, 2.0),
        (3.0, 28.0, 1.0, 3.0),
        (4.0, 30.0, 2.5, 1.0),
        (5.0, 27.0, 1.0, 1.0),
        (6.0, 24.0, 0.5, 2.0),
    ];

    let mut series = StaticDataSeries::<Point2D, 256>::new();
    let mut bars = ErrorBarData::<16>::new();
    for (x, y, lo, hi) in samples {
        series.push(Point2D::new(x, y)).map_err(ChartError::from)?;
        bars.push(ErrorPoint::new(
            Point2D::new(x, y),
            ErrorValue::asymmetric(lo, hi),
        ))?;
    }

    // One range for the line and the bars that includes the error extents,
    // so that no whisker or cap is cut off.
    let range = bars.bounds()?;
    // `LineChart` takes its range from its axes when it has them. These draw
    // nothing; they only set the range.
    let range_axis = |min, max, orientation, position| {
        LinearAxis::new(min, max, orientation, position)
            .show_line(false)
            .show_ticks(false)
            .show_labels(false)
    };

    let margins = Margins::all(20);
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .margins(margins)
        .background_color(Rgb565::WHITE)
        .with_x_axis(range_axis(
            range.min_x,
            range.max_x,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ))
        .with_y_axis(range_axis(
            range.min_y,
            range.max_y,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        ))
        .build()?;

    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::RED)
        .line_width(1)
        .cap_width(7)
        .margins(margins)
        .build();

    window::run(
        WindowConfig::new("Error Bar Chart")
            .theme(common::WindowTheme::Default)
            .background(Rgb565::WHITE),
        move |display, viewport, _elapsed| {
            chart.draw(&series, chart.config(), viewport, display)?;
            renderer.draw_with_bounds(&bars, viewport, &range, display)
        },
    )
}

#[cfg(not(all(feature = "std", feature = "line")))]
fn main() {
    println!("This example requires the 'std', 'line' and 'error-bars' features.");
}

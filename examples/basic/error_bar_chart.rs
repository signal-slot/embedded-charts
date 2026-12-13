//! Error bars overlaid on a line chart (SDL2 simulator window).
//!
//! Run with: cargo run --example error_bar_chart --features error-bars

#[cfg(all(feature = "std", feature = "line"))]
use embedded_charts::chart::error_bar::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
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

    let margins = Margins::all(20);
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .margins(margins)
        .background_color(Rgb565::WHITE)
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
            // The line chart derives bounds from its own data, so draw the
            // bars with those bounds to coincide with the line vertices.
            let line_bounds = series.bounds()?;
            chart.draw(&series, chart.config(), viewport, display)?;
            renderer.draw_with_bounds(&bars, viewport, &line_bounds, display)
        },
    )
}

#[cfg(not(all(feature = "std", feature = "line")))]
fn main() {
    println!("This example requires the 'std', 'line' and 'error-bars' features.");
}

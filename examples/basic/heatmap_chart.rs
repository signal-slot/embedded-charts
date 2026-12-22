//! Heatmap chart example: a temperature grid drawn through a blue-to-red ramp.
//!
//! Press 'ESC' to exit.

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::prelude::*;

#[path = "../common/mod.rs"]
mod common;

use common::{window, WindowConfig};

const COLS: usize = 12;
const ROWS: usize = 8;

#[cfg(feature = "std")]
fn main() -> ChartResult<()> {
    println!("Heatmap Chart Demo (press ESC to exit)");

    let ramp = ColorRamp::<Rgb565, 5>::from_colors(&[
        Rgb565::BLUE,
        Rgb565::CYAN,
        Rgb565::GREEN,
        Rgb565::YELLOW,
        Rgb565::RED,
    ])?;
    let chart = HeatmapChart::builder()
        .ramp(ramp)
        // The coldest and hottest cells of the field below, so that the whole
        // ramp is used. Without blending, only the maximum gets the last colour.
        .value_range(4.0, 36.0)
        .cell_gap(2)
        .margins(Margins::all(10))
        .background(Rgb565::BLACK)
        .build()?;

    // Temperature field: warm spot near the centre, cooler edges.
    let mut data = HeatmapData::<COLS, ROWS>::new();
    for r in 0..ROWS {
        for c in 0..COLS {
            let dx = (c as f32 - 5.5).abs();
            let dy = (r as f32 - 3.5).abs();
            data.set(c, r, 40.0 - 4.0 * (dx + dy))?;
        }
    }

    window::run(
        WindowConfig::new("Heatmap Chart - Temperature Grid").background(Rgb565::BLACK),
        move |display, viewport, _elapsed| chart.draw(&data, viewport, display),
    )
}

#[cfg(not(feature = "std"))]
fn main() {}

//! Box plot chart example: min/quartiles/median/max per category.
//!
//! Press 'ESC' to exit.

use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_charts::prelude::*;

#[path = "../common/mod.rs"]
mod common;

use common::{window, WindowConfig};

fn demo_data() -> ChartResult<BoxPlotData<8>> {
    let mut data = BoxPlotData::<8>::new();
    let mut groups: [[f32; 9]; 4] = [
        [12.0, 15.0, 14.0, 18.0, 20.0, 16.0, 13.0, 17.0, 19.0],
        [22.0, 30.0, 27.0, 25.0, 35.0, 28.0, 31.0, 24.0, 29.0],
        [8.0, 11.0, 9.0, 14.0, 10.0, 12.0, 7.0, 13.0, 15.0],
        [18.0, 26.0, 21.0, 33.0, 24.0, 29.0, 20.0, 27.0, 23.0],
    ];
    for g in groups.iter_mut() {
        data.push(BoxPlotStats::from_samples(g)?)?;
    }
    Ok(data)
}

fn main() -> ChartResult<()> {
    println!("Box Plot Chart Demo - press ESC to exit");
    let data = demo_data()?;
    let chart = BoxPlotChart::<Rgb565>::builder()
        .box_color(Rgb565::CSS_STEEL_BLUE)
        .median_color(Rgb565::WHITE)
        .whisker_color(Rgb565::BLACK)
        .box_width_fraction(0.5)
        .cap_width(10)
        .margins(Margins::symmetric(30, 25))
        .background_color(Rgb565::WHITE)
        .build()?;

    window::run(
        WindowConfig::new("Box Plot Chart").background(Rgb565::WHITE),
        move |display, viewport, _elapsed| chart.draw(&data, viewport, display),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_data_is_valid() {
        assert_eq!(demo_data().unwrap().len(), 4);
    }
}

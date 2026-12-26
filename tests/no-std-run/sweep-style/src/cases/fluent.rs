//! `fluent`: the line and bar builders, their presets and the `quick`
//! functions. Each case reads the built style and draws the chart.

use super::{add_color, area, chart_data, color};
use crate::{Frame, Rng, Sum};
use embedded_charts::chart::traits::Chart as _;
use embedded_charts::chart::{BarChart, BarWidth, LineChart};
use embedded_charts::error::ChartResult;
use embedded_charts::fluent::{quick, Chart, ChartPreset};
use embedded_graphics::pixelcolor::{IntoStorage, Rgb565, Rgb888};

const PRESETS: [ChartPreset; 5] = [
    ChartPreset::Professional,
    ChartPreset::Embedded,
    ChartPreset::Vibrant,
    ChartPreset::Pastel,
    ChartPreset::Dark,
];

fn draw_line(
    chart: ChartResult<LineChart<Rgb565>>,
    rng: &mut Rng,
    frame: &mut Frame,
    sum: &mut Sum,
) -> bool {
    let Ok(chart) = chart else {
        return false;
    };
    let style = chart.style();
    add_color(sum, style.line_color);
    sum.u32(style.line_width);
    sum.bool(style.fill_area);
    sum.bool(style.smooth);
    sum.bool(style.markers.is_some());
    if let Some(markers) = &style.markers {
        sum.u32(markers.shape as u32);
        sum.u32(markers.size);
        add_color(sum, markers.color);
        sum.bool(markers.visible);
    }
    let viewport = area(rng, 30, 20);
    chart
        .draw(&chart_data(rng), chart.config(), viewport, frame)
        .is_ok()
}

fn draw_bar(
    chart: ChartResult<BarChart<Rgb565>>,
    rng: &mut Rng,
    frame: &mut Frame,
    sum: &mut Sum,
) -> bool {
    let Ok(chart) = chart else {
        return false;
    };
    let style = chart.style();
    sum.usize(style.bar_colors.len());
    for &c in &style.bar_colors {
        add_color(sum, c);
    }
    match style.bar_width {
        BarWidth::Fixed(width) => sum.u32(width),
        BarWidth::Percentage(part) => sum.f32(part),
        BarWidth::Auto => sum.bool(true),
    }
    sum.u32(style.spacing);
    let viewport = area(rng, 30, 20);
    chart
        .draw(&chart_data(rng), chart.config(), viewport, frame)
        .is_ok()
}

/// The first four cases are the `quick` functions of line charts.
pub fn line(number: u32, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let chart = match number {
        0 => quick::line_chart(),
        1 => quick::professional_line_chart(),
        2 => quick::embedded_line_chart(),
        _ => {
            let mut builder = Chart::line::<Rgb565>();
            // For `Rgb888` only the style, which the frame cannot show.
            let mut wide = Chart::line::<Rgb888>();
            for _ in 0..rng.uint(0, 6) {
                match rng.uint(0, 4) {
                    0 => {
                        let c = color(rng);
                        builder = builder.color(c);
                        wide = wide.color(c.into());
                    }
                    1 => {
                        let preset = rng.pick(&PRESETS);
                        builder = builder.preset(preset);
                        wide = wide.preset(preset);
                    }
                    2 => {
                        let width = rng.pick(&[0, 1, 2, 3, 5, 10, 11, 1_000]);
                        builder = builder.line_width(width);
                        wide = wide.line_width(width);
                    }
                    3 => {
                        builder = builder.with_markers();
                        wide = wide.with_markers();
                    }
                    _ => {
                        let size = rng.uint(0, 12);
                        builder = builder.marker_size(size);
                        wide = wide.marker_size(size);
                    }
                }
            }
            if let Ok(wide) = wide.build() {
                sum.u32(wide.style().line_color.into_storage());
                if let Some(markers) = &wide.style().markers {
                    sum.u32(markers.color.into_storage());
                }
            }
            builder.build()
        }
    };
    draw_line(chart, rng, frame, sum)
}

/// The first case is `quick::bar_chart`.
pub fn bar(number: u32, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let chart = if number == 0 {
        quick::bar_chart()
    } else {
        let mut builder = Chart::bar::<Rgb565>();
        let mut wide = Chart::bar::<Rgb888>();
        for _ in 0..rng.uint(0, 4) {
            match rng.uint(0, 2) {
                0 => {
                    let c = color(rng);
                    builder = builder.color(c);
                    wide = wide.color(c.into());
                }
                1 => {
                    let preset = rng.pick(&PRESETS);
                    builder = builder.preset(preset);
                    wide = wide.preset(preset);
                }
                _ => {
                    let width = rng.uint(1, 20);
                    builder = builder.bar_width(width);
                    wide = wide.bar_width(width);
                }
            }
        }
        if let Ok(wide) = wide.build() {
            for c in &wide.style().bar_colors {
                sum.u32(c.into_storage());
            }
        }
        builder.build()
    };
    draw_bar(chart, rng, frame, sum)
}

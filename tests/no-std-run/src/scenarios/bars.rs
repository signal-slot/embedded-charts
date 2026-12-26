//! Bar, stacked bar, box plot, error bar and heatmap scenarios.

use crate::{FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::chart::{
    BoxPlotChart, BoxPlotData, BoxPlotStats, ColorRamp, ErrorBarData, ErrorBarRenderer, ErrorPoint,
    ErrorValue, HeatmapChart, HeatmapData, StackedBarWidth,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::Dimensions,
    pixelcolor::{Rgb565, RgbColor, WebColors},
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("bar_vertical_auto", bar_vertical_auto),
    Scenario::draw("bar_horizontal_auto", bar_horizontal_auto),
    Scenario::draw("bar_vertical_percent", bar_vertical_percent),
    Scenario::draw("bar_horizontal_percent", bar_horizontal_percent),
    Scenario::draw("bar_vertical_negative", bar_vertical_negative),
    Scenario::draw("bar_horizontal_negative", bar_horizontal_negative),
    Scenario::draw("stacked_bar_auto", stacked_bar_auto),
    Scenario::draw("stacked_bar_percent", stacked_bar_percent),
    Scenario::draw("box_plot", box_plot),
    Scenario::draw("error_bars", error_bars),
    Scenario::draw("heatmap_ramp", heatmap_ramp),
];

/// Values that are not negative.
const POSITIVE: [f32; 7] = [3.0, 7.3, 5.25, 12.1, 0.0, 15.7, 9.9];

/// Values on both sides of zero.
const MIXED: [f32; 7] = [-4.5, 7.3, -11.2, 12.1, 0.0, -0.1, 5.9];

/// A bar chart of `values` over the whole frame.
fn bars(
    fb: &mut FrameBuffer,
    values: [f32; 7],
    orientation: BarOrientation,
    width: BarWidth,
) -> bool {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let mut x = 0.0;
    for y in black_box(values) {
        if data.push(Point2D::new(x, y)).is_err() {
            return false;
        }
        x += 1.0;
    }
    let Ok(chart) = BarChart::builder()
        .orientation(black_box(orientation))
        .bar_width(black_box(width))
        .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
        .build()
    else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn bar_vertical_auto(fb: &mut FrameBuffer) -> bool {
    bars(fb, POSITIVE, BarOrientation::Vertical, BarWidth::Auto)
}

#[inline(never)]
fn bar_horizontal_auto(fb: &mut FrameBuffer) -> bool {
    bars(fb, POSITIVE, BarOrientation::Horizontal, BarWidth::Auto)
}

#[inline(never)]
fn bar_vertical_percent(fb: &mut FrameBuffer) -> bool {
    let width = BarWidth::Percentage(0.7);
    bars(fb, POSITIVE, BarOrientation::Vertical, width)
}

#[inline(never)]
fn bar_horizontal_percent(fb: &mut FrameBuffer) -> bool {
    let width = BarWidth::Percentage(0.55);
    bars(fb, POSITIVE, BarOrientation::Horizontal, width)
}

#[inline(never)]
fn bar_vertical_negative(fb: &mut FrameBuffer) -> bool {
    bars(fb, MIXED, BarOrientation::Vertical, BarWidth::Auto)
}

#[inline(never)]
fn bar_horizontal_negative(fb: &mut FrameBuffer) -> bool {
    let width = BarWidth::Percentage(0.8);
    bars(fb, MIXED, BarOrientation::Horizontal, width)
}

/// A stacked bar chart of three layers over the whole frame.
fn stacked(fb: &mut FrameBuffer, width: StackedBarWidth) -> bool {
    const LAYERS: [([f32; 5], Rgb565); 3] = [
        ([4.0, 6.5, 3.3, 8.1, 5.0], Rgb565::BLUE),
        ([2.7, 1.0, 5.9, 2.2, 7.4], Rgb565::RED),
        ([1.2, 3.8, 0.0, 4.6, 2.5], Rgb565::GREEN),
    ];
    let mut data = StackedData::<Point2D, 256>::new();
    for (values, color) in black_box(LAYERS) {
        let mut layer = StaticDataSeries::<Point2D, 256>::new();
        let mut x = 0.0;
        for y in values {
            if layer.push(Point2D::new(x, y)).is_err() {
                return false;
            }
            x += 1.0;
        }
        if data.add_layer(layer, "layer", color).is_err() {
            return false;
        }
    }
    let Ok(chart) = AnimatedStackedBarChart::<Rgb565>::builder()
        .bar_width(black_box(width))
        .spacing(black_box(3))
        .build()
    else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn stacked_bar_auto(fb: &mut FrameBuffer) -> bool {
    stacked(fb, StackedBarWidth::Auto)
}

/// A percentage here is a share of the whole draw area, not of a bar's slot.
#[inline(never)]
fn stacked_bar_percent(fb: &mut FrameBuffer) -> bool {
    stacked(fb, StackedBarWidth::Percentage(0.13))
}

/// Three boxes: from five numbers, from sorted and from unsorted samples.
#[inline(never)]
fn box_plot(fb: &mut FrameBuffer) -> bool {
    let [min, q1, median, q3, max] = black_box([1.5, 3.2, 4.8, 7.1, 9.6]);
    let sorted = black_box([0.5, 2.0, 2.4, 3.9, 5.5, 6.0, 11.3, 12.0]);
    let mut samples = black_box([8.2, 2.9, 14.0, 5.1, 6.6, 3.7, 10.4]);
    let mut data = BoxPlotData::<3>::new();
    for stats in [
        BoxPlotStats::new(min, q1, median, q3, max),
        BoxPlotStats::from_sorted(&sorted),
        BoxPlotStats::from_samples(&mut samples),
    ] {
        let Ok(stats) = stats else {
            return false;
        };
        if data.push(stats).is_err() {
            return false;
        }
    }
    let Ok(chart) = BoxPlotChart::<Rgb565>::builder()
        .box_color(Rgb565::CSS_STEEL_BLUE)
        .median_color(Rgb565::YELLOW)
        .whisker_color(Rgb565::WHITE)
        .build()
    else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, viewport, fb).is_ok()
}

/// Symmetric and asymmetric y errors, some with x errors, over automatic bounds.
#[inline(never)]
fn error_bars(fb: &mut FrameBuffer) -> bool {
    // x, y, error below, error above, x error (0 for none)
    const POINTS: [[f32; 5]; 5] = [
        [0.0, 2.0, 0.7, 0.7, 0.0],
        [1.3, 5.5, 1.9, 0.4, 0.3],
        [2.1, 3.1, 1.1, 1.1, 0.0],
        [3.7, 8.4, 0.6, 2.3, 0.55],
        [5.0, 6.2, 1.4, 1.4, 0.2],
    ];
    let mut data = ErrorBarData::<5>::new();
    for [x, y, below, above, dx] in black_box(POINTS) {
        let mut error = ErrorValue::asymmetric(below, above);
        if dx > 0.0 {
            error = error.with_x(dx);
        }
        if data
            .push(ErrorPoint::new(Point2D::new(x, y), error))
            .is_err()
        {
            return false;
        }
    }
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::RED)
        .cap_width(black_box(5))
        .build();
    let viewport = black_box(fb.bounding_box());
    renderer.draw(&data, viewport, fb).is_ok()
}

/// A 6x4 grid through a ramp of four colours, over the range of the data.
#[inline(never)]
fn heatmap_ramp(fb: &mut FrameBuffer) -> bool {
    const CELLS: [[f32; 6]; 4] = [
        [0.0, 1.5, 3.1, 4.4, 6.2, 7.0],
        [2.3, 3.3, 5.0, 6.7, 8.1, 9.4],
        [-1.2, 0.4, 2.8, 7.7, 10.0, 11.6],
        [12.5, 9.9, 7.2, 5.8, 2.0, -3.0],
    ];
    let data = HeatmapData::from_rows(black_box(CELLS));
    let colors = [Rgb565::BLUE, Rgb565::GREEN, Rgb565::YELLOW, Rgb565::RED];
    let Ok(ramp) = ColorRamp::<Rgb565, 4>::from_colors(&black_box(colors)) else {
        return false;
    };
    let Ok(chart) = HeatmapChart::<Rgb565, 4>::builder()
        .ramp(ramp)
        .cell_gap(black_box(1))
        .build()
    else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, viewport, fb).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    #[test]
    fn names() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "bar_vertical_auto",
                "bar_horizontal_auto",
                "bar_vertical_percent",
                "bar_horizontal_percent",
                "bar_vertical_negative",
                "bar_horizontal_negative",
                "stacked_bar_auto",
                "stacked_bar_percent",
                "box_plot",
                "error_bars",
                "heatmap_ramp",
            ]
        );
    }

    #[test]
    fn every_frame_has_lit_pixels_and_differs() {
        let mut sums = Vec::new();
        for s in SCENARIOS {
            let Body::Draw(f) = s.body else {
                panic!("{} does not draw", s.name);
            };
            let mut fb = FrameBuffer::new();
            assert!(f(&mut fb), "{} failed", s.name);
            assert!(fb.lit() > 0, "{} drew nothing", s.name);
            assert!(!sums.contains(&fb.sum()), "{} repeats a frame", s.name);
            sums.push(fb.sum());
        }
    }
}

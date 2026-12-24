//! Line, smoothed line, curve and stacked line scenarios.

use crate::{FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::Dimensions,
    pixelcolor::{Rgb565, RgbColor},
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("line_plain", line_plain),
    Scenario::draw("line_markers_fill", line_markers_fill),
    Scenario::draw("line_negative_uneven", line_negative_uneven),
    Scenario::draw("line_smoothed", line_smoothed),
    Scenario::draw("curve_linear", curve_linear),
    Scenario::draw("curve_cubic_spline", curve_cubic_spline),
    Scenario::draw("curve_catmull_rom", curve_catmull_rom),
    Scenario::draw("curve_bezier", curve_bezier),
    Scenario::draw("stacked_lines", stacked_lines),
];

/// Y values at x = 0, 1, 2, ...
const VALUES: [f32; 12] = [
    3.0, 7.5, 5.25, 12.0, 9.5, 15.75, 11.0, 18.5, 14.25, 8.0, 10.5, 4.75,
];

/// Points with negative coordinates, fractions and uneven steps in x.
const UNEVEN: [(f32, f32); 9] = [
    (-7.3, -4.2),
    (-6.1, 2.7),
    (-3.45, -8.9),
    (-2.9, -1.15),
    (0.35, 6.6),
    (1.0, 5.1),
    (4.7, -3.33),
    (9.2, 9.85),
    (10.05, 0.4),
];

/// Points for the curves: few and far apart, so that the interpolation types
/// give visibly different shapes.
const CURVE: [(f32, f32); 7] = [
    (0.0, 2.2),
    (1.3, 13.7),
    (2.1, 4.9),
    (4.8, 17.3),
    (5.5, 16.1),
    (7.9, 1.4),
    (10.0, 11.6),
];

/// The layers of the stacked chart, bottom first.
const LAYERS: [[f32; 7]; 3] = [
    [4.0, 6.5, 5.2, 9.1, 7.7, 11.3, 8.4],
    [2.5, 1.75, 6.3, 3.9, 8.2, 2.1, 5.6],
    [1.2, 4.4, 2.8, 7.05, 1.9, 5.5, 3.3],
];

fn series(points: impl IntoIterator<Item = (f32, f32)>) -> Option<StaticDataSeries<Point2D, 256>> {
    let mut data = StaticDataSeries::new();
    for (x, y) in points {
        data.push(Point2D::new(x, y)).ok()?;
    }
    Some(data)
}

fn values() -> Option<StaticDataSeries<Point2D, 256>> {
    let mut x = 0.0;
    series(black_box(VALUES).map(|y| {
        let point = (x, y);
        x += 1.0;
        point
    }))
}

fn markers(shape: MarkerShape) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape,
        size: 5,
        color: Rgb565::RED,
        visible: true,
    }
}

/// Draws `chart` over the whole frame with the chart's own configuration.
fn draw_line(
    chart: &LineChart<Rgb565>,
    data: &StaticDataSeries<Point2D, 256>,
    fb: &mut FrameBuffer,
) -> bool {
    let viewport = black_box(fb.bounding_box());
    chart.draw(data, chart.config(), viewport, fb).is_ok()
}

/// A line chart with default settings.
#[inline(never)]
fn line_plain(fb: &mut FrameBuffer) -> bool {
    let Some(data) = values() else {
        return false;
    };
    let Ok(chart) = LineChart::builder().line_color(Rgb565::GREEN).build() else {
        return false;
    };
    draw_line(&chart, &data, fb)
}

/// A filled area under a line with a marker at every point.
#[inline(never)]
fn line_markers_fill(fb: &mut FrameBuffer) -> bool {
    let Some(data) = values() else {
        return false;
    };
    let Ok(chart) = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .fill_area(Rgb565::BLUE)
        .with_markers(markers(MarkerShape::Circle))
        .build()
    else {
        return false;
    };
    draw_line(&chart, &data, fb)
}

/// Negative values and uneven steps in x, with diamond markers.
#[inline(never)]
fn line_negative_uneven(fb: &mut FrameBuffer) -> bool {
    let Some(data) = series(black_box(UNEVEN)) else {
        return false;
    };
    let Ok(chart) = LineChart::builder()
        .line_color(Rgb565::YELLOW)
        .with_markers(markers(MarkerShape::Diamond))
        .build()
    else {
        return false;
    };
    draw_line(&chart, &data, fb)
}

/// A smoothed line chart (`draw_smoothed` in the library) with a filled area.
#[inline(never)]
fn line_smoothed(fb: &mut FrameBuffer) -> bool {
    let Some(data) = series(black_box(UNEVEN)) else {
        return false;
    };
    let Ok(chart) = LineChart::builder()
        .line_color(Rgb565::CYAN)
        .fill_area(Rgb565::BLUE)
        .smooth(true)
        .smooth_subdivisions(black_box(7))
        .build()
    else {
        return false;
    };
    draw_line(&chart, &data, fb)
}

/// A curve chart through [`CURVE`] with square markers at the data points.
fn curve(fb: &mut FrameBuffer, interpolation: InterpolationType) -> bool {
    let Some(data) = series(black_box(CURVE)) else {
        return false;
    };
    let Ok(chart) = CurveChart::builder()
        .line_color(Rgb565::MAGENTA)
        .interpolation_type(black_box(interpolation))
        .subdivisions(black_box(9))
        .tension(black_box(0.7))
        .with_markers(markers(MarkerShape::Square))
        .build()
    else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn curve_linear(fb: &mut FrameBuffer) -> bool {
    curve(fb, InterpolationType::Linear)
}

#[inline(never)]
fn curve_cubic_spline(fb: &mut FrameBuffer) -> bool {
    curve(fb, InterpolationType::CubicSpline)
}

#[inline(never)]
fn curve_catmull_rom(fb: &mut FrameBuffer) -> bool {
    curve(fb, InterpolationType::CatmullRom)
}

#[inline(never)]
fn curve_bezier(fb: &mut FrameBuffer) -> bool {
    curve(fb, InterpolationType::Bezier)
}

/// Three stacked areas. `StackedData` holds 256 points per layer, so this
/// scenario needs far more stack than the others.
#[inline(never)]
fn stacked_lines(fb: &mut FrameBuffer) -> bool {
    let mut data = StackedData::<Point2D, 256>::new();
    let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
    for (layer, color) in black_box(LAYERS).iter().zip(colors) {
        let mut x = 0.0;
        let Some(points) = series(layer.map(|y| {
            let point = (x, y);
            x += 1.0;
            point
        })) else {
            return false;
        };
        if data.add_layer(points, "layer", color).is_err() {
            return false;
        }
    }
    let Ok(chart) = AnimatedStackedLineChart::<Rgb565>::builder().build() else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;
    use std::vec::Vec;

    #[test]
    fn names() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "line_plain",
                "line_markers_fill",
                "line_negative_uneven",
                "line_smoothed",
                "curve_linear",
                "curve_cubic_spline",
                "curve_catmull_rom",
                "curve_bezier",
                "stacked_lines",
            ]
        );
    }

    /// Equal frames would mean that a setting, such as the interpolation type,
    /// did not take effect.
    #[test]
    fn every_scenario_draws_its_own_picture() {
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

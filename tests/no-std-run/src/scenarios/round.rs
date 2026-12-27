//! Pie, donut, gauge and scatter scenarios.
//!
//! Pies and gauges place their edges, arcs and needles with the maths
//! backend's sine and cosine, and scatter size mapping uses its square root
//! and logarithm, so the frames differ between backends. They must not differ
//! between the host and a target that use the same backend.
//!
//! The gauges keep the library's default tick style, but the library draws no
//! tick marks (`src/chart/gauge.rs`, `GaugeChartStyle::tick_style`).

use crate::{FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::Dimensions,
    pixelcolor::{Rgb565, RgbColor},
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("pie_3", pie_3),
    Scenario::draw("pie_7", pie_7),
    Scenario::draw("pie_start_37", pie_start_37),
    Scenario::draw("pie_start_225", pie_start_225),
    Scenario::draw("donut_7", donut_7),
    Scenario::draw("donut_percent", donut_percent),
    Scenario::draw("gauge_semi_low", gauge_semi_low),
    Scenario::draw("gauge_semi_mid", gauge_semi_mid),
    Scenario::draw("gauge_semi_full", gauge_semi_full),
    Scenario::draw("gauge_quarters_low", gauge_quarters_low),
    Scenario::draw("gauge_quarters_mid", gauge_quarters_mid),
    Scenario::draw("gauge_quarters_full", gauge_quarters_full),
    Scenario::draw("gauge_circle", gauge_circle),
    Scenario::draw("gauge_custom", gauge_custom),
    Scenario::draw("scatter_circle", scatter_circle),
    Scenario::draw("scatter_square", scatter_square),
    Scenario::draw("scatter_diamond", scatter_diamond),
    Scenario::draw("scatter_triangle", scatter_triangle),
    Scenario::draw("scatter_cross", scatter_cross),
    Scenario::draw("scatter_x", scatter_x),
    Scenario::draw("scatter_star", scatter_star),
    Scenario::draw("scatter_size_linear", scatter_size_linear),
    Scenario::draw("scatter_size_sqrt", scatter_size_sqrt),
    Scenario::draw("scatter_size_log", scatter_size_log),
];

/// Three uneven slices.
const SLICES_3: [f32; 3] = [50.0, 31.0, 7.5];

/// Seven uneven slices, one of them thin.
const SLICES_7: [f32; 7] = [23.0, 4.0, 17.5, 1.25, 30.0, 9.0, 12.75];

/// One colour per slice, so that no two neighbours are alike.
const SLICE_COLORS: [Rgb565; 7] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::YELLOW,
    Rgb565::MAGENTA,
    Rgb565::CYAN,
    Rgb565::WHITE,
];

/// Outer radius of the pies, donuts and gauges.
const RADIUS: u32 = 28;

/// Scatter points: uneven steps in x and y, both ends of the y range included.
const POINTS: [(f32, f32); 10] = [
    (0.0, 2.0),
    (1.5, 9.0),
    (2.0, 4.5),
    (3.75, 14.0),
    (5.0, 7.25),
    (6.5, 18.0),
    (7.0, 11.5),
    (8.25, 3.0),
    (10.0, 16.5),
    (11.0, 8.0),
];

/// The values at x = 0, 1, 2, ...
fn series(values: &[f32]) -> Option<StaticDataSeries<Point2D, 256>> {
    let mut data = StaticDataSeries::new();
    let mut x = 0.0;
    for &y in values {
        data.push(Point2D::new(x, y)).ok()?;
        x += 1.0;
    }
    Some(data)
}

/// A pie builder with the radius and colours every pie here uses.
fn pie_builder() -> PieChartBuilder<Rgb565> {
    PieChart::builder()
        .radius(black_box(RADIUS))
        .colors(&black_box(SLICE_COLORS))
}

/// Builds the pie and draws `values` over the whole frame.
fn pie(fb: &mut FrameBuffer, values: &[f32], builder: PieChartBuilder<Rgb565>) -> bool {
    let Some(data) = series(values) else {
        return false;
    };
    let Ok(chart) = builder.build() else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn pie_3(fb: &mut FrameBuffer) -> bool {
    pie(fb, &black_box(SLICES_3), pie_builder())
}

#[inline(never)]
fn pie_7(fb: &mut FrameBuffer) -> bool {
    pie(fb, &black_box(SLICES_7), pie_builder())
}

#[inline(never)]
fn pie_start_37(fb: &mut FrameBuffer) -> bool {
    let builder = pie_builder().start_angle(black_box(37.0));
    pie(fb, &black_box(SLICES_3), builder)
}

#[inline(never)]
fn pie_start_225(fb: &mut FrameBuffer) -> bool {
    let builder = pie_builder().start_angle(black_box(225.5));
    pie(fb, &black_box(SLICES_7), builder)
}

/// A hole given in pixels, filled with a black background.
#[inline(never)]
fn donut_7(fb: &mut FrameBuffer) -> bool {
    let builder = pie_builder()
        .donut(black_box(13))
        .background_color(black_box(Rgb565::BLACK));
    pie(fb, &black_box(SLICES_7), builder)
}

/// A hole given as a percentage, with the default (white) hole colour.
#[inline(never)]
fn donut_percent(fb: &mut FrameBuffer) -> bool {
    let builder = pie_builder()
        .donut_percentage(black_box(70))
        .start_angle(black_box(-71.0));
    pie(fb, &black_box(SLICES_3), builder)
}

/// A gauge from 0 to 100 with its three default threshold zones.
fn gauge_builder(gauge_type: GaugeType, shape: NeedleShape) -> GaugeChartBuilder<Rgb565> {
    GaugeChart::builder()
        .gauge_type(black_box(gauge_type))
        .value_range(black_box(0.0), black_box(100.0))
        .radius(black_box(RADIUS))
        .needle_style(
            black_box(shape),
            black_box(Rgb565::WHITE),
            black_box(0.8),
            black_box(2),
        )
}

/// Builds the gauge and draws it with the needle at `value`.
fn gauge(fb: &mut FrameBuffer, value: f32, builder: GaugeChartBuilder<Rgb565>) -> bool {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    if data.push(Point2D::new(0.0, black_box(value))).is_err() {
        return false;
    }
    let Ok(chart) = builder.build() else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn gauge_semi_low(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::Semicircle, NeedleShape::Line);
    gauge(fb, 8.0, builder)
}

#[inline(never)]
fn gauge_semi_mid(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::Semicircle, NeedleShape::Arrow);
    gauge(fb, 50.0, builder)
}

#[inline(never)]
fn gauge_semi_full(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::Semicircle, NeedleShape::Pointer);
    gauge(fb, 100.0, builder)
}

#[inline(never)]
fn gauge_quarters_low(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::ThreeQuarter, NeedleShape::Arrow);
    gauge(fb, 0.0, builder)
}

#[inline(never)]
fn gauge_quarters_mid(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::ThreeQuarter, NeedleShape::Line);
    gauge(fb, 57.0, builder)
}

#[inline(never)]
fn gauge_quarters_full(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::ThreeQuarter, NeedleShape::Arrow);
    gauge(fb, 100.0, builder)
}

#[inline(never)]
fn gauge_circle(fb: &mut FrameBuffer) -> bool {
    let builder = gauge_builder(GaugeType::FullCircle, NeedleShape::Pointer);
    gauge(fb, 83.0, builder)
}

/// Custom angles off the axes, with zones of its own instead of the defaults.
#[inline(never)]
fn gauge_custom(fb: &mut FrameBuffer) -> bool {
    let gauge_type = GaugeType::Custom {
        start_angle: 157.0,
        end_angle: 383.0,
    };
    let builder = gauge_builder(gauge_type, NeedleShape::Arrow)
        .clear_threshold_zones()
        .add_threshold_zone(black_box(10.0), black_box(45.0), Rgb565::CYAN)
        .add_threshold_zone(black_box(60.0), black_box(95.0), Rgb565::MAGENTA);
    gauge(fb, 29.0, builder)
}

/// A scatter builder with the point colour every scatter chart here uses.
fn scatter_builder(shape: PointShape, size: u32) -> ScatterChartBuilder<Rgb565> {
    ScatterChart::builder()
        .point_shape(black_box(shape))
        .point_size(black_box(size))
        .point_color(black_box(Rgb565::YELLOW))
}

/// Builds the scatter chart and draws [`POINTS`] over the whole frame.
fn scatter(fb: &mut FrameBuffer, builder: ScatterChartBuilder<Rgb565>) -> bool {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in black_box(POINTS) {
        if data.push(Point2D::new(x, y)).is_err() {
            return false;
        }
    }
    let Ok(chart) = builder.build() else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn scatter_circle(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::Circle, 7))
}

#[inline(never)]
fn scatter_square(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::Square, 6))
}

#[inline(never)]
fn scatter_diamond(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::Diamond, 9))
}

#[inline(never)]
fn scatter_triangle(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::Triangle, 9))
}

#[inline(never)]
fn scatter_cross(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::Cross, 8))
}

#[inline(never)]
fn scatter_x(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::X, 8))
}

#[inline(never)]
fn scatter_star(fb: &mut FrameBuffer) -> bool {
    scatter(fb, scatter_builder(PointShape::Star, 11))
}

/// Circles whose size grows with y.
fn scatter_sized(fb: &mut FrameBuffer, scaling: SizeScaling) -> bool {
    let mapping = SizeMapping {
        min_size: black_box(2),
        max_size: black_box(14),
        scaling: black_box(scaling),
    };
    let builder = scatter_builder(PointShape::Circle, 6).with_size_mapping(mapping);
    scatter(fb, builder)
}

#[inline(never)]
fn scatter_size_linear(fb: &mut FrameBuffer) -> bool {
    scatter_sized(fb, SizeScaling::Linear)
}

#[inline(never)]
fn scatter_size_sqrt(fb: &mut FrameBuffer) -> bool {
    scatter_sized(fb, SizeScaling::SquareRoot)
}

#[inline(never)]
fn scatter_size_log(fb: &mut FrameBuffer) -> bool {
    scatter_sized(fb, SizeScaling::Logarithmic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    /// The frame of every scenario, in the order of [`SCENARIOS`].
    fn frames() -> impl Iterator<Item = (&'static str, bool, FrameBuffer)> {
        SCENARIOS.iter().map(|s| {
            let Body::Draw(f) = s.body else {
                panic!("{} does not draw", s.name);
            };
            let mut fb = FrameBuffer::new();
            let ok = f(&mut fb);
            (s.name, ok, fb)
        })
    }

    #[test]
    fn names_say_the_chart_type() {
        for s in SCENARIOS {
            assert!(
                ["pie_", "donut_", "gauge_", "scatter_"]
                    .iter()
                    .any(|prefix| s.name.starts_with(prefix)),
                "{}",
                s.name
            );
        }
        let count = |prefix| {
            SCENARIOS
                .iter()
                .filter(|s| s.name.starts_with(prefix))
                .count()
        };
        assert_eq!(
            [
                count("pie_"),
                count("donut_"),
                count("gauge_"),
                count("scatter_")
            ],
            [4, 2, 8, 10]
        );
    }

    #[test]
    fn every_scenario_succeeds_and_lights_pixels() {
        for (name, ok, fb) in frames() {
            assert!(ok, "{name} failed");
            assert!(fb.lit() > 0, "{name} drew nothing");
        }
    }

    /// Two equal frames would mean that a shape, angle, value or scaling had
    /// no effect.
    #[test]
    fn every_frame_is_different() {
        let mut seen = std::collections::BTreeMap::new();
        for (name, _, fb) in frames() {
            if let Some(other) = seen.insert(fb.sum(), name) {
                panic!("{name} draws the same frame as {other}");
            }
        }
    }
}

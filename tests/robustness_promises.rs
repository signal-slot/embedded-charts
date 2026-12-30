//! Promises of `docs/ROBUSTNESS.md` that no other test would miss.
//!
//! Each test names the section and the promise it holds. The random tests of the
//! `robustness_<module>.rs` files show that a call does not panic; these show
//! what the call does instead.

mod robustness_support;

use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeMap;

// Not every set of features uses it.
#[allow(dead_code)]
const VIEWPORT: Rectangle = Rectangle::new(Point::new(20, 10), Size::new(121, 81));

/// Keeps the colour of every pixel, wherever it is.
#[derive(Default, Clone, PartialEq, Debug)]
struct Canvas(BTreeMap<(i32, i32), Rgb565>);

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(1000, 1000)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0
            .extend(pixels.into_iter().map(|Pixel(p, c)| ((p.x, p.y), c)));
        Ok(())
    }
}

// Not every set of features uses all of them.
#[allow(dead_code)]
impl Canvas {
    /// First and last column with a pixel.
    fn columns(&self) -> Option<(i32, i32)> {
        let columns = || self.0.keys().map(|&(x, _)| x);
        Some((columns().min()?, columns().max()?))
    }

    /// First and last row with a pixel.
    fn rows(&self) -> Option<(i32, i32)> {
        let rows = || self.0.keys().map(|&(_, y)| y);
        Some((rows().min()?, rows().max()?))
    }

    fn count(&self, color: Rgb565) -> usize {
        self.0.values().filter(|&&c| c == color).count()
    }
}

/// Draws on a [`Canvas`], which takes every pixel, and on a display that clips
/// rectangles like a driver. Both must give the same result. Returns it with the
/// picture on the canvas.
// Not every set of features uses it.
#[allow(unused_macros)]
macro_rules! draw {
    (|$target:ident| $draw:expr) => {{
        let mut canvas = Canvas::default();
        let taken = {
            let $target = &mut canvas;
            $draw
        };
        let screen = Rectangle::new(Point::zero(), Size::new(320, 240));
        let mut display = crate::robustness_support::ClippingTarget::new(screen);
        let clipped = {
            let $target = &mut display;
            $draw
        };
        assert_eq!(format!("{taken:?}"), format!("{clipped:?}"));
        (taken, canvas)
    }};
}

// Not every set of features uses it.
#[allow(dead_code)]
fn series<const N: usize>(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, N> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

#[allow(dead_code)]
fn config() -> embedded_charts::chart::traits::ChartConfig<Rgb565> {
    embedded_charts::chart::traits::ChartConfig {
        margins: embedded_charts::chart::traits::Margins::all(5),
        ..Default::default()
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        BarChart, BarOrientation, BarWidth,
    };

    /// Bar chart, `Fixed(0)`: `Ok`, and no bar.
    #[test]
    fn fixed_width_zero_draws_no_bar() {
        for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
            let chart = BarChart::builder()
                .orientation(orientation)
                .bar_width(BarWidth::Fixed(0))
                .build()
                .unwrap();
            let data = series(&[(0.0, 1.0), (1.0, 3.0)]);
            let (result, canvas) = draw!(|t| chart.draw(&data, &config(), VIEWPORT, t));
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(canvas, Canvas::default());
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    };

    fn picture(start_angle: f32, values: &[(f32, f32)]) -> Canvas {
        let chart = PieChart::builder()
            .center(Point::new(80, 50))
            .radius(30)
            .colors(&[Rgb565::RED, Rgb565::BLUE])
            .start_angle(start_angle)
            .build()
            .unwrap();
        let (result, canvas) = draw!(|t| chart.draw(&series(values), &config(), VIEWPORT, t));
        assert!(result.is_ok(), "{result:?}");
        canvas
    }

    /// Pie, `start_angle`: whole turns make no difference. A few pixels along
    /// the edges between the slices may round the other way.
    #[test]
    fn whole_turns_of_the_start_angle_are_ignored() {
        let values = [(0.0, 1.0), (1.0, 2.0)];
        let expected = picture(30.0, &values);
        for turned in [390.0, 750.0, -330.0] {
            let drawn = picture(turned, &values);
            assert!(drawn.0.keys().eq(expected.0.keys()));
            let other = expected.0.iter().filter(|(at, c)| drawn.0[at] != **c);
            let other = other.count();
            assert!(other * 100 <= expected.0.len(), "{turned}: {other} pixels");
        }
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{traits::Chart, ColorMapping, ColorMappingStrategy, ScatterChart};

    /// Scatter, I8: nothing.
    #[test]
    fn zero_size_viewport_stays_empty() {
        let chart = ScatterChart::builder().build().unwrap();
        let data = series(&[(0.0, 1.0), (1.0, 3.0), (2.0, 2.0)]);
        for size in [Size::zero(), Size::new(0, 50), Size::new(50, 0)] {
            let viewport = Rectangle::new(Point::new(20, 10), size);
            let (result, canvas) = draw!(|t| chart.draw(&data, &config(), viewport, t));
            assert!(result.is_ok(), "{size:?}: {result:?}");
            assert_eq!(canvas, Canvas::default(), "{size:?}");
        }
    }

    /// Scatter, colour mapping: the lowest and the highest value take the ends
    /// of the palette, and equal values take one colour of it.
    #[test]
    fn values_take_colours_of_the_palette() {
        let picture = |low, high| {
            let mapping = ColorMapping {
                colors: [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]
                    .into_iter()
                    .collect(),
                strategy: ColorMappingStrategy::ValueBased,
            };
            let chart = ScatterChart::builder()
                .point_size(3)
                .with_color_mapping(mapping)
                .build()
                .unwrap();
            let data = series(&[(0.0, low), (1.0, high)]);
            let (result, canvas) = draw!(|t| chart.draw(&data, &config(), VIEWPORT, t));
            assert!(result.is_ok(), "{result:?}");
            let ends = (canvas.0.values().next(), canvas.0.values().next_back());
            (ends.0.copied(), ends.1.copied())
        };
        assert_eq!(picture(0.0, 2.0), (Some(Rgb565::RED), Some(Rgb565::BLUE)));
        let (left, right) = picture(7.0, 7.0);
        assert_eq!(left, right);
        assert!([Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE].contains(&left.unwrap()));
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{traits::Chart, GaugeChart, NeedleShape};

    /// Gauge, I13: for `NaN` the needle is left out or shows the minimum.
    #[test]
    fn a_nan_value_shows_no_needle_or_the_minimum() {
        let chart = GaugeChart::builder()
            .radius(30)
            .needle_style(NeedleShape::Line, Rgb565::MAGENTA, 0.9, 1)
            .build()
            .unwrap();
        let picture = |value| {
            let data = series(&[(0.0, value)]);
            let (result, canvas) = draw!(|t| chart.draw(&data, &config(), VIEWPORT, t));
            assert!(result.is_ok(), "{result:?}");
            canvas
        };
        let (nan, minimum) = (picture(f32::NAN), picture(0.0));
        assert!(minimum.count(Rgb565::MAGENTA) > 0);
        assert!(nan.count(Rgb565::MAGENTA) == 0 || nan == minimum);
    }
}

#[cfg(all(feature = "animations", feature = "stacked-bars"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{
        traits::AnimatedChart, AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
    };

    /// Stacked charts, `draw_animated`: a progress above 100 is 100.
    #[test]
    fn progress_above_100_draws_the_finished_chart() {
        let mut data = StackedData::<Point2D, 256>::new();
        let layer = series(&[(0.0, 1.0), (1.0, 3.0), (2.0, 2.0)]);
        data.add_layer(layer, "a", Rgb565::RED).unwrap();
        let bars = AnimatedStackedBarChart::<Rgb565>::builder()
            .build()
            .unwrap();
        let lines = AnimatedStackedLineChart::<Rgb565>::builder()
            .build()
            .unwrap();
        let picture = |progress| {
            let config = config();
            let bars = draw!(|t| bars.draw_animated(&data, &config, VIEWPORT, t, progress));
            let lines = draw!(|t| lines.draw_animated(&data, &config, VIEWPORT, t, progress));
            assert!(bars.0.is_ok() && lines.0.is_ok());
            (bars.1, lines.1)
        };
        let finished = picture(100);
        assert!(finished.0.count(Rgb565::RED) > 0 && finished.1.count(Rgb565::RED) > 0);
        assert_eq!(picture(255), finished);
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::ColorRamp;

    fn ramp() -> ColorRamp<Rgb565, 2> {
        ColorRamp::from_colors(&[Rgb565::RED, Rgb565::BLUE]).unwrap()
    }

    /// Heatmap, ramp lookup: `NaN` counts as 0, the rest is clamped.
    #[test]
    fn lookup_outside_the_ramp_takes_its_ends() {
        for t in [f32::NAN, f32::NEG_INFINITY, -1.0] {
            assert_eq!(ramp().color_at(t), Some(Rgb565::RED), "{t}");
        }
        for t in [2.0, f32::INFINITY] {
            assert_eq!(ramp().color_at(t), Some(Rgb565::BLUE), "{t}");
        }
    }
}

#[cfg(feature = "box-plot")]
mod boxplot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    fn data() -> BoxPlotData<1> {
        let mut data = BoxPlotData::new();
        data.push(BoxPlotStats::new(0.0, 2.0, 5.0, 8.0, 10.0).unwrap())
            .unwrap();
        data
    }

    /// Box plot, box width 0: clamped to one pixel, so the box stays visible.
    #[test]
    fn a_box_of_width_zero_is_one_pixel_wide() {
        let chart = BoxPlotChart::<Rgb565>::builder()
            .box_color(Rgb565::MAGENTA)
            .median_color(Rgb565::MAGENTA)
            .box_width_px(0)
            .build()
            .unwrap();
        let (result, mut canvas) = draw!(|t| chart.draw(&data(), VIEWPORT, t));
        assert!(result.is_ok(), "{result:?}");
        canvas.0.retain(|_, c| *c == Rgb565::MAGENTA);
        let (left, right) = canvas.columns().expect("a box");
        assert_eq!(left, right);
        let (top, bottom) = canvas.rows().unwrap();
        assert!(bottom - top > 20, "rows {top}..={bottom}");
    }
}

#[cfg(feature = "interaction")]
mod interaction {
    use super::*;
    use embedded_charts::data::DataBounds;
    use embedded_charts::interaction::{find_nearest_point, DataViewport};

    /// Interaction, `find_nearest_point`: the square of a distance across the
    /// whole `i32` plane does not wrap around into the search radius.
    #[test]
    fn a_point_across_the_i32_plane_is_out_of_reach() {
        let bounds = DataBounds::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let points = [Point2D::new(0.0, 1.0)];
        let screen = Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(100, 100));
        let find = |at, radius| {
            find_nearest_point(
                &[&points[..]],
                &DataViewport::new(bounds),
                screen,
                at,
                radius,
            )
        };
        assert!(find(screen.top_left, 0).is_some());
        assert!(find(Point::new(i32::MAX, i32::MAX), u32::MAX).is_none());
    }
}

mod axes {
    use super::*;
    use embedded_charts::axes::{
        builder::LinearAxisBuilder,
        range::{calculate_nice_range, RangeCalculationConfig},
        scale::{AxisScale, AxisScaleType, CustomScale, ScaleConfig, ScaleTransform},
        AxisOrientation, AxisPosition,
    };
    use embedded_charts::error::ChartError;

    /// Axes, `LinearAxisBuilder::build` without a range: an error, whichever
    /// end is missing.
    #[test]
    fn an_axis_needs_both_ends_of_its_range() {
        let new = || {
            LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
        };
        for builder in [new(), new().min(0.0), new().max(1.0)] {
            let error = builder.build().err();
            assert!(matches!(error, Some(ChartError::InvalidConfiguration)));
        }
        assert!(new().min(0.0).max(1.0).build().is_ok());
    }

    /// Axes, `calculate_nice_range` with `min > max`: the range is turned round.
    #[test]
    fn a_reversed_range_is_turned_round() {
        let range = calculate_nice_range(5.0, -3.0, RangeCalculationConfig::default());
        assert_eq!(range, (-3.0, 5.0));
    }

    /// Axes, logarithmic scale: `min == max` is `InvalidRange`.
    #[test]
    fn a_logarithmic_scale_needs_a_range() {
        for kind in [AxisScaleType::Log10, AxisScaleType::LogE] {
            let scale = AxisScale::new(kind, ScaleConfig::new(10.0, 10.0));
            assert!(matches!(scale.err(), Some(ChartError::InvalidRange)));
        }
    }

    /// Axes, `CustomScale`: what the closures return passes through.
    #[test]
    fn a_custom_scale_passes_nan_and_infinity_through() {
        let config = ScaleConfig::new(0.0, 1.0);
        let scale = CustomScale::new(config, |_| Ok(f32::NAN), |_| Ok(f32::INFINITY));
        assert!(scale.transform(0.5).unwrap().is_nan());
        assert_eq!(scale.inverse(0.5).unwrap(), f32::INFINITY);
    }
}

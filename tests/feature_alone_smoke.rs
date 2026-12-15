//! Smoke test: each chart feature, enabled alone, builds and draws a chart.
//!
//! Every module is gated on exactly one chart feature and builds the smallest
//! chart of that type through its public builder, draws it with a few
//! heapless/static data points onto a small `MockDisplay`, and asserts that at
//! least one pixel was drawn. There are no pixel-exact baselines here; those
//! live in the `*_baseline.rs` tests.
//!
//! Run one feature on its own with
//! `cargo test --no-default-features --features <feature> --test feature_alone_smoke`.
//! Data values are small so that the integer-only backends do not overflow.
//!
//! Notes:
//! - `custom` has no draw path (`CustomChart` is only a builder placeholder),
//!   so its test checks that the builder builds.
//! - `donut` alone enables no code (the donut builder lives in the `pie`
//!   module), so its test is gated on `donut` plus `pie`.
//! - `stacked-bars` / `stacked-lines` only enable the `stacked` module through
//!   `stacked-charts` until the module gate is fixed, so those two tests are
//!   gated on the feature plus `stacked-charts`.

#![allow(dead_code, unused_imports)]

use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

/// A 64x64 display that tolerates overdraw and drawing outside its bounds.
fn display() -> MockDisplay<Rgb565> {
    let mut d = MockDisplay::<Rgb565>::new();
    d.set_allow_overdraw(true);
    d.set_allow_out_of_bounds_drawing(true);
    d
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::new(0, 0), Size::new(64, 64))
}

/// Number of pixels that were drawn on the display.
fn drawn(d: &MockDisplay<Rgb565>) -> usize {
    d.affected_area()
        .points()
        .filter(|p| d.get_pixel(*p).is_some())
        .count()
}

#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "donut",
    feature = "scatter"
))]
fn series(
) -> embedded_charts::data::series::StaticDataSeries<embedded_charts::data::point::Point2D, 256> {
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
    let mut s = StaticDataSeries::new();
    for (x, y) in [(0.0, 10.0), (1.0, 20.0), (2.0, 15.0), (3.0, 25.0)] {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{
        line::LineChart,
        traits::{Chart, ChartBuilder},
    };

    #[test]
    fn draws() {
        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::BLUE)
            .build()
            .unwrap();
        let mut d = display();
        chart
            .draw(&series(), chart.config(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{
        bar::BarChart,
        traits::{Chart, ChartBuilder},
    };

    #[test]
    fn draws() {
        let chart = BarChart::<Rgb565>::builder()
            .colors(&[Rgb565::BLUE, Rgb565::RED])
            .build()
            .unwrap();
        let mut d = display();
        chart
            .draw(&series(), chart.config(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{
        pie::PieChart,
        traits::{Chart, ChartBuilder},
    };

    #[test]
    fn draws() {
        let chart = PieChart::<Rgb565>::builder()
            .center(Point::new(32, 32))
            .radius(10)
            .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
            .build()
            .unwrap();
        let mut d = display();
        chart
            .draw(&series(), chart.config(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(all(feature = "donut", feature = "pie"))]
mod donut {
    use super::*;
    use embedded_charts::chart::{
        pie::PieChart,
        traits::{Chart, ChartBuilder},
    };

    #[test]
    fn draws() {
        let chart = PieChart::<Rgb565>::builder()
            .center(Point::new(32, 32))
            .radius(12)
            .donut(5)
            .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
            .build()
            .unwrap();
        let mut d = display();
        chart
            .draw(&series(), chart.config(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        scatter::{PointShape, ScatterChart},
        traits::{Chart, ChartBuilder},
    };

    #[test]
    fn draws() {
        let chart = ScatterChart::<Rgb565>::builder()
            .point_shape(PointShape::Circle)
            .point_size(3)
            .point_color(Rgb565::CYAN)
            .build()
            .unwrap();
        let mut d = display();
        chart
            .draw(&series(), chart.config(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{
        gauge::{GaugeChart, GaugeType},
        traits::{Chart, ChartBuilder},
    };
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    // The gauge exponentiation overflows under integer-math when it is the
    // active backend (see plan #717 gauge-integer-scale).
    #[test]
    #[cfg_attr(
        all(
            feature = "integer-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ),
        ignore = "gauge overflows under integer-math"
    )]
    fn draws() {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::Semicircle)
            .value_range(0.0, 100.0)
            .radius(20)
            .build()
            .unwrap();
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, 50.0)).unwrap();
        let mut d = display();
        chart
            .draw(&data, chart.config(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "custom")]
mod custom {
    use super::*;
    use embedded_charts::chart::custom::CustomChart;

    /// `CustomChart` has no draw path; building it is the smallest entry point.
    #[test]
    fn builds() {
        assert!(CustomChart::<Rgb565>::builder().build().is_ok());
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};

    #[test]
    fn draws() {
        let chart = HeatmapChart::<Rgb565, 4>::builder()
            .ramp(
                ColorRamp::from_colors(&[Rgb565::BLACK, Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE])
                    .unwrap(),
            )
            .value_range(0.0, 12.0)
            .build()
            .unwrap();
        let data = HeatmapData::<3, 2>::from_rows([[0.0, 6.0, 12.0], [9.0, 3.0, 7.0]]);
        let mut d = display();
        chart.draw(&data, viewport(), &mut d).unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    #[test]
    fn draws() {
        let chart = BoxPlotChart::<Rgb565>::builder()
            .box_color(Rgb565::BLUE)
            .median_color(Rgb565::RED)
            .whisker_color(Rgb565::GREEN)
            .build()
            .unwrap();
        let mut data = BoxPlotData::<4>::new();
        data.push(BoxPlotStats::new(1.0, 3.0, 5.0, 7.0, 9.0).unwrap())
            .unwrap();
        data.push(BoxPlotStats::new(2.0, 4.0, 5.0, 6.0, 8.0).unwrap())
            .unwrap();
        let mut d = display();
        chart.draw(&data, viewport(), &mut d).unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::error_bar::{
        ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
    };
    use embedded_charts::data::{bounds::DataBounds, point::Point2D};

    #[test]
    fn draws() {
        let renderer = ErrorBarRenderer::<Rgb565>::builder()
            .color(Rgb565::RED)
            .bounds(DataBounds::new(0.0, 4.0, 0.0, 10.0).unwrap())
            .build();
        let mut data = ErrorBarData::<4>::new();
        for (x, y) in [(1.0, 4.0), (2.0, 6.0), (3.0, 5.0)] {
            data.push(ErrorPoint::new(
                Point2D::new(x, y),
                ErrorValue::symmetric(1.0),
            ))
            .unwrap();
        }
        let mut d = display();
        renderer.draw(&data, viewport(), &mut d).unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(feature = "interaction")]
mod interaction {
    use super::*;
    use embedded_charts::data::{bounds::DataBounds, point::Point2D};
    use embedded_charts::interaction::{
        draw_highlight, find_nearest_point, DataViewport, HighlightStyle,
    };

    /// Hit-test a point, then draw its highlight marker.
    #[test]
    fn hit_test_and_highlight() {
        let points = [
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 5.0),
            Point2D::new(10.0, 10.0),
        ];
        let series: [&[Point2D]; 1] = [&points];
        let viewport_data = DataViewport::new(DataBounds::new(0.0, 10.0, 0.0, 10.0).unwrap());
        let screen = viewport();
        let at = viewport_data.data_to_screen(points[1], screen);
        let hit = find_nearest_point(&series, &viewport_data, screen, at, 4).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (0, 1));

        let mut d = display();
        draw_highlight(&hit, &HighlightStyle::crosshair(Rgb565::RED, 3), &mut d).unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(all(feature = "stacked-bars", feature = "stacked-charts"))]
mod stacked_bars {
    use super::*;
    use embedded_charts::chart::{
        stacked::{AnimatedStackedBarChart, StackedData},
        traits::{Chart, ChartConfig},
    };
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    #[test]
    fn draws() {
        let chart = AnimatedStackedBarChart::<Rgb565>::builder()
            .build()
            .unwrap();
        let mut data = StackedData::<Point2D, 256>::new();
        for (color, base) in [(Rgb565::BLUE, 5.0), (Rgb565::RED, 3.0)] {
            let mut layer = StaticDataSeries::<Point2D, 256>::new();
            for x in 0..3 {
                layer.push(Point2D::new(x as f32, base + x as f32)).unwrap();
            }
            data.add_layer(layer, "L", color).unwrap();
        }
        let mut d = display();
        chart
            .draw(&data, &ChartConfig::default(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

#[cfg(all(feature = "stacked-lines", feature = "stacked-charts"))]
mod stacked_lines {
    use super::*;
    use embedded_charts::chart::{
        stacked::{AnimatedStackedLineChart, StackedData},
        traits::{Chart, ChartConfig},
    };
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    #[test]
    fn draws() {
        let chart = AnimatedStackedLineChart::<Rgb565>::builder()
            .build()
            .unwrap();
        let mut data = StackedData::<Point2D, 256>::new();
        for (color, base) in [(Rgb565::BLUE, 5.0), (Rgb565::RED, 3.0)] {
            let mut layer = StaticDataSeries::<Point2D, 256>::new();
            for x in 0..3 {
                layer.push(Point2D::new(x as f32, base + x as f32)).unwrap();
            }
            data.add_layer(layer, "L", color).unwrap();
        }
        let mut d = display();
        chart
            .draw(&data, &ChartConfig::default(), viewport(), &mut d)
            .unwrap();
        assert!(drawn(&d) > 0);
    }
}

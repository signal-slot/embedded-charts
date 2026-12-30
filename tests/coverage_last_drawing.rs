//! `Default` of charts, chart builders and legend renderers that no other test
//! ran: the same value as `new()` gives, and it draws.

use embedded_charts::legend::{
    DefaultLegend, DefaultLegendRenderer, Legend, LegendEntryType, LegendPosition, LegendRenderer,
    StandardLegend, StandardLegendRenderer,
};
use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*};

/// What `draw` puts on a 64 x 64 display; it must put something there.
fn picture(draw: impl FnOnce(&mut MockDisplay<Rgb565>)) -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    draw(&mut display);
    assert_ne!(display, MockDisplay::new(), "nothing was drawn");
    display
}

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

#[test]
fn the_default_legend_renderer_draws_what_the_new_one_draws() {
    use embedded_charts::embedded_graphics::primitives::Rectangle;

    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
    legend.add_entry("ab", bar()).unwrap();
    let area = Rectangle::new(Point::zero(), Size::new(64, 64));
    let draw = |renderer: DefaultLegendRenderer<Rgb565>| {
        picture(|d| renderer.render(&legend, area, d).unwrap())
    };
    assert_eq!(
        draw(DefaultLegendRenderer::default()),
        draw(DefaultLegendRenderer::new())
    );
}

#[test]
fn the_default_standard_legend_renderer_draws_what_the_new_one_draws() {
    use embedded_charts::embedded_graphics::primitives::Rectangle;
    use embedded_charts::legend::types::StandardLegendEntry;

    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Top);
    legend
        .add_entry(StandardLegendEntry::new("ab", bar()).unwrap())
        .unwrap();
    let area = Rectangle::new(Point::zero(), Size::new(64, 64));
    let draw = |renderer: StandardLegendRenderer<Rgb565>| {
        picture(|d| renderer.render(&legend, area, d).unwrap())
    };
    assert_eq!(
        draw(StandardLegendRenderer::default()),
        draw(StandardLegendRenderer::new())
    );
}

// With `line` alone nothing in here runs: its test needs `animations`.
#[cfg(any(
    all(feature = "line", feature = "animations"),
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge"
))]
mod charts {
    use super::picture;
    // Some builders have their own `build`; then this is unused.
    #[allow(unused_imports)]
    use embedded_charts::chart::traits::ChartBuilder;
    use embedded_charts::chart::traits::{Chart, ChartConfig};
    use embedded_charts::data::{Point2D, StaticDataSeries};
    use embedded_graphics::{
        mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
    };

    fn draw<C>(chart: &C) -> MockDisplay<Rgb565>
    where
        C: Chart<Rgb565, Config = ChartConfig<Rgb565>>,
        C::Data: Default + AddPoint,
    {
        let mut data = C::Data::default();
        for (x, y) in [(0.0, 2.0), (1.0, 8.0), (2.0, 5.0)] {
            data.add(Point2D::new(x, y));
        }
        let area = Rectangle::new(Point::zero(), Size::new(64, 64));
        picture(|d| chart.draw(&data, &ChartConfig::default(), area, d).unwrap())
    }

    /// Adding a point, for a series of any capacity; a full one keeps what it has
    /// (a gauge takes a single value).
    trait AddPoint {
        fn add(&mut self, point: Point2D);
    }

    impl<const N: usize> AddPoint for StaticDataSeries<Point2D, N> {
        fn add(&mut self, point: Point2D) {
            let _ = self.push(point);
        }
    }

    /// `default()` of the chart or builder is what `new()` gives.
    macro_rules! assert_new {
        ($ty:ident) => {{
            let default = $ty::<Rgb565>::default();
            assert_eq!(
                format!("{default:?}"),
                format!("{:?}", $ty::<Rgb565>::new())
            );
            default
        }};
    }

    #[cfg(feature = "bar")]
    #[test]
    fn a_default_bar_chart_builder_builds_the_new_chart() {
        use embedded_charts::chart::{BarChart, BarChartBuilder};

        let built = assert_new!(BarChartBuilder).build().unwrap();
        assert_eq!(draw(&built), draw(&BarChart::new()));
    }

    #[cfg(all(feature = "bar", feature = "animations"))]
    #[test]
    fn default_animated_bar_chart_and_builder() {
        use embedded_charts::chart::{AnimatedBarChart, AnimatedBarChartBuilder};

        let chart = assert_new!(AnimatedBarChart);
        let built = assert_new!(AnimatedBarChartBuilder).build().unwrap();
        assert_eq!(draw(&built), draw(&chart));
    }

    #[cfg(all(feature = "line", feature = "animations"))]
    #[test]
    fn default_animated_line_chart_and_builder() {
        use embedded_charts::chart::{AnimatedLineChart, AnimatedLineChartBuilder};

        let chart = assert_new!(AnimatedLineChart);
        let built = assert_new!(AnimatedLineChartBuilder).build().unwrap();
        assert_eq!(draw(&built), draw(&chart));
    }

    /// `new` only stores the centre and the radius, so `default` has no
    /// documented values: these are the builder's.
    #[cfg(feature = "pie")]
    #[test]
    fn a_default_pie_chart_has_the_builders_centre_and_radius() {
        use embedded_charts::chart::{PieChart, PieChartBuilder};

        let chart = PieChart::<Rgb565>::default();
        assert_eq!((chart.center(), chart.radius()), (Point::new(50, 50), 40));
        let built = assert_new!(PieChartBuilder).build().unwrap();
        assert_eq!(format!("{chart:?}"), format!("{built:?}"));
        assert_eq!(draw(&chart), draw(&built));
    }

    #[cfg(feature = "scatter")]
    #[test]
    fn default_scatter_chart_and_builder() {
        use embedded_charts::chart::{ScatterChart, ScatterChartBuilder};

        let chart = assert_new!(ScatterChart);
        let built = assert_new!(ScatterChartBuilder).build().unwrap();
        assert_eq!(draw(&built), draw(&chart));
    }

    #[cfg(feature = "gauge")]
    #[test]
    fn default_gauge_chart_and_builder() {
        use embedded_charts::chart::{GaugeChart, GaugeChartBuilder};

        let chart = assert_new!(GaugeChart);
        let built = assert_new!(GaugeChartBuilder).build().unwrap();
        assert_eq!(draw(&built), draw(&chart));
    }

    #[cfg(all(feature = "stacked-bars", feature = "animations"))]
    #[test]
    fn default_animated_stacked_bar_chart_and_builder() {
        use embedded_charts::chart::{AnimatedStackedBarChart, AnimatedStackedBarChartBuilder};

        let chart = assert_new!(AnimatedStackedBarChart);
        let built = assert_new!(AnimatedStackedBarChartBuilder).build().unwrap();
        assert_eq!(draw_stacked(&built), draw_stacked(&chart));
    }

    #[cfg(all(feature = "stacked-lines", feature = "animations"))]
    #[test]
    fn default_animated_stacked_line_chart_and_builder() {
        use embedded_charts::chart::{AnimatedStackedLineChart, AnimatedStackedLineChartBuilder};

        let chart = assert_new!(AnimatedStackedLineChart);
        let built = assert_new!(AnimatedStackedLineChartBuilder)
            .build()
            .unwrap();
        assert_eq!(draw_stacked(&built), draw_stacked(&chart));
    }

    #[cfg(all(
        any(feature = "stacked-bars", feature = "stacked-lines"),
        feature = "animations"
    ))]
    fn draw_stacked<C>(chart: &C) -> MockDisplay<Rgb565>
    where
        C: Chart<
            Rgb565,
            Config = ChartConfig<Rgb565>,
            Data = embedded_charts::chart::StackedData<Point2D, 256>,
        >,
    {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in [(0.0, 2.0), (1.0, 8.0), (2.0, 5.0)] {
            series.add(Point2D::new(x, y));
        }
        let mut data = C::Data::new();
        data.add_layer(series, "a", Rgb565::RED).unwrap();
        let area = Rectangle::new(Point::zero(), Size::new(64, 64));
        picture(|d| chart.draw(&data, &ChartConfig::default(), area, d).unwrap())
    }
}

/// The builder is all there is to run: `CustomChart` draws nothing.
#[cfg(feature = "custom")]
#[test]
fn a_default_custom_chart_builder_builds() {
    use embedded_charts::chart::CustomChartBuilder;

    assert!(CustomChartBuilder::<Rgb565>::default().build().is_ok());
}

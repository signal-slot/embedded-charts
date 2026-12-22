//! Chart setters and getters agree.
//!
//! A setter is given a value that is not the default, the getter must return
//! it, and where the value shows in the picture, the picture must change and
//! equal that of a chart built with the same value through the builder. No
//! picture is pinned: all comparisons are between two draws of the same build.

#![cfg(any(
    feature = "line",
    feature = "pie",
    feature = "scatter",
    feature = "box-plot",
    feature = "heatmap",
    feature = "error-bars"
))]

#[cfg(any(feature = "line", feature = "pie", feature = "scatter"))]
use embedded_graphics::pixelcolor::WebColors;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

/// The frame buffer, for every chart here that is drawn (not the heatmap,
/// which has no setters).
#[cfg(any(
    feature = "line",
    feature = "pie",
    feature = "scatter",
    feature = "box-plot",
    feature = "error-bars"
))]
mod fb {
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    const WIDTH: u32 = 128;
    const HEIGHT: u32 = 96;

    /// A colour no chart in this file draws, so untouched pixels stand out.
    const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

    #[derive(PartialEq)]
    pub struct Fb(Vec<Rgb565>);

    impl Fb {
        pub fn new() -> Self {
            Fb(vec![UNTOUCHED; (WIDTH * HEIGHT) as usize])
        }
    }

    impl OriginDimensions for Fb {
        fn size(&self) -> Size {
            Size::new(WIDTH, HEIGHT)
        }
    }

    impl DrawTarget for Fb {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            let screen = self.bounding_box();
            for Pixel(p, c) in pixels {
                if screen.contains(p) {
                    self.0[(p.y as u32 * WIDTH + p.x as u32) as usize] = c;
                }
            }
            Ok(())
        }
    }

    pub fn viewport() -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT))
    }

    pub fn render(draw: impl FnOnce(&mut Fb)) -> Fb {
        let mut fb = Fb::new();
        draw(&mut fb);
        assert!(fb != Fb::new(), "nothing drawn");
        fb
    }

    /// `after` must differ from `before` and equal `built`. `assert!` keeps a
    /// failure from printing whole frame buffers.
    #[cfg(any(feature = "line", feature = "pie", feature = "scatter"))]
    pub fn assert_picture(before: &Fb, after: &Fb, built: &Fb) {
        assert!(before != after, "the setter did not change the picture");
        assert!(after == built, "setter and builder draw differently");
    }
}

#[cfg(any(feature = "line", feature = "pie", feature = "scatter"))]
mod common {
    pub use super::fb::*;
    use super::*;
    use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    pub type Series = StaticDataSeries<Point2D, 256>;

    pub fn series_of(points: &[(f32, f32)]) -> Series {
        let mut s = StaticDataSeries::new();
        for &(x, y) in points {
            s.push(Point2D::new(x, y)).unwrap();
        }
        s
    }

    #[cfg(any(feature = "line", feature = "scatter"))]
    pub fn series() -> Series {
        series_of(&[(0.0, 2.0), (1.0, 8.0), (2.0, 4.0), (3.0, 9.0), (4.0, 5.0)])
    }

    /// The picture of `chart` drawn with `config`.
    pub fn picture<T>(chart: &T, config: &ChartConfig<Rgb565>, data: &Series) -> Fb
    where
        T: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
    {
        render(|fb| chart.draw(data, config, viewport(), fb).unwrap())
    }

    pub fn margins() -> Margins {
        Margins::new(12, 14, 16, 18)
    }

    /// Title, background and margins that all differ from the default.
    pub fn config() -> ChartConfig<Rgb565> {
        ChartConfig {
            title: Some(heapless::String::try_from("set").unwrap()),
            background_color: Some(Rgb565::WHITE),
            margins: margins(),
            show_grid: true,
            grid_color: Some(Rgb565::CSS_GRAY),
        }
    }

    pub fn assert_config(actual: &ChartConfig<Rgb565>, expected: &ChartConfig<Rgb565>) {
        assert_eq!(actual.title, expected.title);
        assert_eq!(actual.background_color, expected.background_color);
        assert_eq!(actual.margins, expected.margins);
        assert_eq!(actual.show_grid, expected.show_grid);
        assert_eq!(actual.grid_color, expected.grid_color);
    }
}

#[cfg(any(feature = "line", feature = "scatter"))]
mod decorations {
    use super::*;
    #[cfg(feature = "scatter")]
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{GridBuilder, GridSpacing, GridSystem};

    pub fn grid() -> GridSystem<Rgb565> {
        GridBuilder::new()
            .horizontal_linear(GridSpacing::Pixels(11))
            .vertical_linear(GridSpacing::Pixels(13))
            .build()
    }

    /// Wider than the data, so that the points move when it is set.
    #[cfg(feature = "scatter")]
    pub fn x_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(-2.0, 8.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    }

    #[cfg(feature = "scatter")]
    pub fn y_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 20.0, AxisOrientation::Vertical, AxisPosition::Left)
    }
}

#[cfg(feature = "line")]
mod line {
    use super::common::*;
    use super::decorations::grid;
    use super::*;
    use embedded_charts::chart::traits::ChartBuilder;
    use embedded_charts::chart::{LineChart, LineChartStyle, MarkerShape, MarkerStyle};

    pub fn marker() -> MarkerStyle<Rgb565> {
        MarkerStyle {
            shape: MarkerShape::Diamond,
            size: 7,
            color: Rgb565::YELLOW,
            visible: true,
        }
    }

    pub fn style() -> LineChartStyle<Rgb565> {
        LineChartStyle {
            line_color: Rgb565::GREEN,
            line_width: 3,
            fill_area: true,
            fill_color: Some(Rgb565::CSS_GRAY),
            markers: Some(marker()),
            ..Default::default()
        }
    }

    pub fn assert_style(actual: &LineChartStyle<Rgb565>) {
        let expected = style();
        assert_eq!(actual.line_color, expected.line_color);
        assert_eq!(actual.line_width, expected.line_width);
        assert_eq!(actual.fill_area, expected.fill_area);
        assert_eq!(actual.fill_color, expected.fill_color);
        let m = actual.markers.expect("markers lost");
        assert_eq!(m.shape, marker().shape);
        assert_eq!(m.size, marker().size);
        assert_eq!(m.color, marker().color);
        assert_eq!(m.visible, marker().visible);
        assert_eq!(actual.smooth, expected.smooth);
        assert_eq!(actual.smooth_subdivisions, expected.smooth_subdivisions);
    }

    #[test]
    fn set_style_and_style() {
        let mut chart = LineChart::<Rgb565>::new();
        let before = picture(&chart, chart.config(), &series());
        chart.set_style(style());
        assert_style(chart.style());
        let built = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(3)
            .fill_area(Rgb565::CSS_GRAY)
            .with_markers(marker())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );
    }

    #[test]
    fn set_config_and_config() {
        let mut chart = LineChart::<Rgb565>::new();
        let before = picture(&chart, chart.config(), &series());
        chart.set_config(config());
        assert_config(chart.config(), &config());
        let built = LineChart::<Rgb565>::builder()
            .with_title("set")
            .background_color(Rgb565::WHITE)
            .margins(margins())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );
    }

    #[test]
    fn set_grid_and_grid() {
        let mut chart = LineChart::<Rgb565>::new();
        assert!(chart.grid().is_none());
        let before = picture(&chart, chart.config(), &series());
        chart.set_grid(Some(grid()));
        let stored = chart.grid().expect("grid not stored");
        assert_eq!(format!("{stored:?}"), format!("{:?}", grid()));
        let built = LineChart::<Rgb565>::builder()
            .with_grid(grid())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );

        chart.set_grid(None);
        assert!(chart.grid().is_none());
        assert!(picture(&chart, chart.config(), &series()) == before);
    }

    #[cfg(feature = "animations")]
    mod animated {
        use super::*;
        use embedded_charts::chart::AnimatedLineChart;

        fn other_data() -> Series {
            series_of(&[(0.0, 9.0), (2.0, 1.0), (4.0, 7.0)])
        }

        #[test]
        fn set_animated_data_and_animated_data() {
            let mut chart = AnimatedLineChart::<Rgb565>::new();
            assert!(chart.animated_data().is_none());
            let before = picture(&chart, chart.config(), &series());

            chart.set_animated_data(Some(other_data()));
            let stored = chart.animated_data().expect("data not stored");
            assert_eq!(stored.as_slice(), other_data().as_slice());
            // The stored data is drawn in place of the data passed to `draw`.
            // No builder takes it: compare with a line chart given it.
            let built = LineChart::<Rgb565>::builder().build().unwrap();
            assert_picture(
                &before,
                &picture(&chart, chart.config(), &series()),
                &picture(&built, built.config(), &other_data()),
            );

            chart.set_animated_data(None);
            assert!(chart.animated_data().is_none());
            assert!(picture(&chart, chart.config(), &series()) == before);
        }

        #[test]
        fn base_chart_shows_what_was_set_on_the_animated_chart() {
            let mut chart = AnimatedLineChart::<Rgb565>::new();
            chart.set_style(style());
            chart.set_config(config());
            chart.set_grid(Some(grid()));
            assert_style(chart.base_chart().style());
            assert_config(chart.base_chart().config(), &config());
            assert!(chart.base_chart().grid().is_some());
        }

        #[test]
        fn base_chart_mut_changes_the_animated_chart() {
            let mut chart = AnimatedLineChart::<Rgb565>::new();
            let before = picture(&chart, chart.config(), &series());
            chart.base_chart_mut().set_style(style());
            assert_style(chart.style());
            assert_style(chart.base_chart().style());
            let built = AnimatedLineChart::builder()
                .line_color(Rgb565::GREEN)
                .line_width(3)
                .fill_area(Rgb565::CSS_GRAY)
                .with_markers(marker())
                .build()
                .unwrap();
            assert_picture(
                &before,
                &picture(&chart, chart.config(), &series()),
                &picture(&built, built.config(), &series()),
            );
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::common::*;
    use super::*;
    use embedded_charts::chart::traits::ChartBuilder;
    use embedded_charts::chart::PieChart;
    use embedded_graphics::prelude::*;

    fn data() -> Series {
        series_of(&[(0.0, 1.0), (1.0, 2.0), (2.0, 3.0)])
    }

    #[test]
    fn set_config() {
        let mut chart = PieChart::<Rgb565>::new(Point::new(64, 48), 30);
        let before = picture(&chart, chart.config(), &data());
        chart.set_config(config());
        assert_config(chart.config(), &config());
        // The builder has no margins; the pie chart does not use them.
        let built = PieChart::<Rgb565>::builder()
            .center(Point::new(64, 48))
            .radius(30)
            .with_title("set")
            .background_color(Rgb565::WHITE)
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &data()),
            &picture(&built, built.config(), &data()),
        );
    }

    /// The centre is stored only: `draw` centres the pie in the viewport.
    #[test]
    fn set_center_is_read_back_and_does_not_move_the_pie() {
        let mut chart = PieChart::<Rgb565>::new(Point::new(64, 48), 30);
        let before = picture(&chart, chart.config(), &data());
        chart.set_center(Point::new(11, -7));
        assert_eq!(chart.center(), Point::new(11, -7));
        assert_eq!(chart.radius(), 30);
        let built = PieChart::<Rgb565>::builder()
            .center(Point::new(11, -7))
            .radius(30)
            .build()
            .unwrap();
        assert_eq!(built.center(), chart.center());
        let after = picture(&chart, chart.config(), &data());
        assert!(after == before, "the centre moved the pie");
        assert!(after == picture(&built, built.config(), &data()));
    }

    #[test]
    fn set_radius() {
        let mut chart = PieChart::<Rgb565>::new(Point::new(64, 48), 30);
        let before = picture(&chart, chart.config(), &data());
        chart.set_radius(17);
        assert_eq!(chart.radius(), 17);
        assert_eq!(chart.center(), Point::new(64, 48));
        let built = PieChart::<Rgb565>::builder()
            .center(Point::new(64, 48))
            .radius(17)
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &data()),
            &picture(&built, built.config(), &data()),
        );
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::common::*;
    use super::decorations::{grid, x_axis, y_axis};
    use super::*;
    use embedded_charts::axes::Axis;
    use embedded_charts::chart::{AxisChart, ScatterChart};

    #[test]
    fn set_config() {
        let mut chart = ScatterChart::<Rgb565>::new();
        let before = picture(&chart, chart.config(), &series());
        chart.set_config(config());
        assert_config(chart.config(), &config());
        let built = ScatterChart::<Rgb565>::builder()
            .with_title("set")
            .background_color(Rgb565::WHITE)
            .margins(margins())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );
    }

    #[test]
    fn set_grid_and_grid() {
        let mut chart = ScatterChart::<Rgb565>::new();
        assert!(chart.grid().is_none());
        let before = picture(&chart, chart.config(), &series());
        chart.set_grid(Some(grid()));
        let stored = chart.grid().expect("grid not stored");
        assert_eq!(format!("{stored:?}"), format!("{:?}", grid()));
        let built = ScatterChart::<Rgb565>::builder()
            .with_grid(grid())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );

        chart.set_grid(None);
        assert!(chart.grid().is_none());
        assert!(picture(&chart, chart.config(), &series()) == before);
    }

    #[test]
    fn set_x_axis_and_x_axis() {
        let mut chart = ScatterChart::<Rgb565>::new();
        assert!(chart.x_axis().is_err());
        let before = picture(&chart, chart.config(), &series());
        chart.set_x_axis(x_axis());
        let stored = chart.x_axis().expect("x axis not stored");
        assert_eq!((stored.min(), stored.max()), (-2.0, 8.0));
        assert!(chart.y_axis().is_err());
        let built = ScatterChart::<Rgb565>::builder()
            .with_x_axis(x_axis())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );
    }

    #[test]
    fn set_y_axis_and_y_axis() {
        let mut chart = ScatterChart::<Rgb565>::new();
        assert!(chart.y_axis().is_err());
        let before = picture(&chart, chart.config(), &series());
        chart.set_y_axis(y_axis());
        let stored = chart.y_axis().expect("y axis not stored");
        assert_eq!((stored.min(), stored.max()), (0.0, 20.0));
        assert!(chart.x_axis().is_err());
        let built = ScatterChart::<Rgb565>::builder()
            .with_y_axis(y_axis())
            .build()
            .unwrap();
        assert_picture(
            &before,
            &picture(&chart, chart.config(), &series()),
            &picture(&built, built.config(), &series()),
        );
    }
}

#[cfg(feature = "box-plot")]
mod boxplot {
    use super::fb::*;
    use super::*;
    use embedded_charts::chart::traits::Margins;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats, BoxWidth};
    use embedded_charts::error::ChartError;

    fn stats(base: f32) -> BoxPlotStats {
        BoxPlotStats::new(base, base + 1.0, base + 2.0, base + 3.0, base + 4.0).unwrap()
    }

    #[test]
    fn style() {
        let chart = BoxPlotChart::<Rgb565>::builder()
            .box_color(Rgb565::GREEN)
            .median_color(Rgb565::YELLOW)
            .whisker_color(Rgb565::MAGENTA)
            .box_width_px(9)
            .cap_width(11)
            .spacing(7)
            .build()
            .unwrap();
        let style = chart.style();
        assert_eq!(style.box_color, Rgb565::GREEN);
        assert_eq!(style.median_color, Rgb565::YELLOW);
        assert_eq!(style.whisker_color, Rgb565::MAGENTA);
        assert_eq!(style.box_width, BoxWidth::Fixed(9));
        assert_eq!(style.cap_width, 11);
        assert_eq!(style.spacing, 7);
    }

    #[test]
    fn value_range() {
        assert_eq!(BoxPlotChart::<Rgb565>::new().value_range(), None);
        let chart = BoxPlotChart::<Rgb565>::builder()
            .value_range(-3.0, 17.0)
            .margins(Margins::all(4))
            .build()
            .unwrap();
        assert_eq!(chart.value_range(), Some((-3.0, 17.0)));
    }

    #[test]
    fn data_get() {
        let mut data = BoxPlotData::<3>::new();
        assert_eq!(data.get(0), None);
        data.push(stats(1.0)).unwrap();
        data.push(stats(5.0)).unwrap();
        assert_eq!(data.get(0), Some(&stats(1.0)));
        assert_eq!(data.get(1), Some(&stats(5.0)));
        assert_eq!(data.get(2), None);
        assert_eq!(data.get(usize::MAX), None);
    }

    #[test]
    fn data_clear() {
        let chart = BoxPlotChart::<Rgb565>::new();
        let draw = |data: &BoxPlotData<2>| render(|fb| chart.draw(data, viewport(), fb).unwrap());
        let mut data = BoxPlotData::<2>::new();
        data.push(stats(1.0)).unwrap();
        data.push(stats(5.0)).unwrap();
        let before = draw(&data);

        data.clear();
        assert_eq!(data.len(), 0);
        assert!(data.is_empty());
        assert_eq!(data.get(0), None);
        let mut fb = Fb::new();
        assert_eq!(
            chart.draw(&data, viewport(), &mut fb),
            Err(ChartError::InsufficientData)
        );

        // The full capacity is free again, and nothing old is drawn.
        data.push(stats(3.0)).unwrap();
        let mut fresh = BoxPlotData::<2>::new();
        fresh.push(stats(3.0)).unwrap();
        let after = draw(&data);
        assert!(after != before);
        assert!(after == draw(&fresh));
        data.push(stats(9.0)).unwrap();
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::traits::Margins;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    fn ramp() -> ColorRamp<Rgb565, 4> {
        ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED]).unwrap()
    }

    #[test]
    fn ramp_is_the_one_given() {
        let chart = HeatmapChart::<Rgb565, 4>::builder()
            .ramp(ramp())
            .build()
            .unwrap();
        assert_eq!(chart.ramp().stops(), ramp().stops());
    }

    #[test]
    fn value_range() {
        let auto = HeatmapChart::<Rgb565, 4>::builder()
            .ramp(ramp())
            .build()
            .unwrap();
        assert_eq!(auto.value_range(), None);
        let fixed = HeatmapChart::<Rgb565, 4>::builder()
            .ramp(ramp())
            .value_range(-3.0, 17.0)
            .build()
            .unwrap();
        assert_eq!(fixed.value_range(), Some((-3.0, 17.0)));
    }

    #[test]
    fn style() {
        let chart = HeatmapChart::<Rgb565, 4>::builder()
            .ramp(ramp())
            .cell_gap(2)
            .cell_border(Rgb565::WHITE, 3)
            .background(Rgb565::YELLOW)
            .margins(Margins::new(1, 2, 3, 4))
            .build()
            .unwrap();
        let style = chart.style();
        assert_eq!(style.cell_gap, 2);
        assert_eq!(style.border, Some((Rgb565::WHITE, 3)));
        assert_eq!(style.background, Some(Rgb565::YELLOW));
        assert_eq!(style.margins, Margins::new(1, 2, 3, 4));
    }

    #[test]
    fn data_cols_and_rows() {
        let new = HeatmapData::<3, 2>::new();
        assert_eq!((new.cols(), new.rows()), (3, 2));
        let from_rows = HeatmapData::from_rows([[0.0; 5]; 4]);
        assert_eq!((from_rows.cols(), from_rows.rows()), (5, 4));
        let empty = HeatmapData::<0, 7>::new();
        assert_eq!((empty.cols(), empty.rows()), (0, 7));
    }
}

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::fb::*;
    use super::*;
    use embedded_charts::chart::traits::Margins;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::point::Point2D;

    fn picture(renderer: &ErrorBarRenderer<Rgb565>) -> Fb {
        let mut data = ErrorBarData::<2>::new();
        for (x, y) in [(1.0, 3.0), (2.0, 6.0)] {
            let error = ErrorValue::symmetric(1.0).with_x(0.2);
            data.push(ErrorPoint::new(Point2D::new(x, y), error))
                .unwrap();
        }
        render(|fb| renderer.draw(&data, viewport(), fb).unwrap())
    }

    #[test]
    fn new_has_the_documented_defaults() {
        let new = ErrorBarRenderer::<Rgb565>::new();
        assert_eq!(new.style().color, Rgb565::RED);
        assert_eq!(new.style().line_width, 1);
        assert_eq!(new.style().cap_width, 5);
        // The margins have no getter: compare the pictures.
        let built = ErrorBarRenderer::<Rgb565>::builder()
            .color(Rgb565::RED)
            .line_width(1)
            .cap_width(5)
            .margins(Margins::all(10))
            .build();
        assert!(picture(&new) == picture(&built));
    }

    #[test]
    fn style() {
        let renderer = ErrorBarRenderer::<Rgb565>::builder()
            .color(Rgb565::GREEN)
            .line_width(3)
            .cap_width(9)
            .build();
        assert_eq!(renderer.style().color, Rgb565::GREEN);
        assert_eq!(renderer.style().line_width, 3);
        assert_eq!(renderer.style().cap_width, 9);
        assert!(picture(&renderer) != picture(&ErrorBarRenderer::new()));
    }
}

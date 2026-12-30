//! Gaps a mutation survey found in the tests of the error bar and box plot
//! drawing code. No maths backend is involved, so these hold for all of them.

#![cfg(any(feature = "error-bars", feature = "box-plot"))]

use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Records the rectangles filled, as they are passed, on a display at `area`.
struct Fills<C> {
    area: Rectangle,
    fills: Vec<(Rectangle, C)>,
}

impl<C> Fills<C> {
    fn on(area: Rectangle) -> Self {
        Self {
            area,
            fills: Vec::new(),
        }
    }
}

impl<C> Dimensions for Fills<C> {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl<C: PixelColor> DrawTarget for Fills<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(&mut self, _: I) -> Result<(), Self::Error> {
        panic!("only rectangles are filled");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Self::Error> {
        self.fills.push((*area, color));
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::{rect, Fills, Rectangle};
    use embedded_charts::chart::traits::Margins;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::{DataBounds, Point2D};
    use embedded_graphics::pixelcolor::BinaryColor;

    fn renderer(cap: u32, margins: Margins) -> ErrorBarRenderer<BinaryColor> {
        ErrorBarRenderer::builder()
            .color(BinaryColor::On)
            .cap_width(cap)
            .margins(margins)
            .build()
    }

    fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> DataBounds<f32, f32> {
        DataBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }

    /// The rectangles of one point on a display at `display`.
    fn draw(
        renderer: &ErrorBarRenderer<BinaryColor>,
        (x, y): (f32, f32),
        error: ErrorValue,
        viewport: Rectangle,
        bounds: DataBounds<f32, f32>,
        display: Rectangle,
    ) -> Vec<Rectangle> {
        let mut data = ErrorBarData::<1>::new();
        data.push(ErrorPoint::new(Point2D::new(x, y), error))
            .unwrap();
        let mut target = Fills::on(display);
        renderer
            .draw_with_bounds(&data, viewport, &bounds, &mut target)
            .unwrap();
        target.fills.into_iter().map(|f| f.0).collect()
    }

    /// A range is narrow for its values, and drawn relative to its lower bound,
    /// only if 1024 times its width is less than the lower bound. Otherwise the
    /// value and its extent are added in `f32`. An extent of three quarters of
    /// an `f32` step shows which: added to the value it rounds up to a whole
    /// step.
    #[test]
    fn a_range_is_narrow_from_above_1024_times_its_width() {
        // Columns per unit of the range.
        const SCALE: f32 = 65536.0;
        let renderer = renderer(1, Margins::all(0));
        // Lower bound, the `f32` step there, and the steps the end is drawn at.
        for (min, step, drawn) in [
            (768.0, 2.0_f32.powi(-14), 1.0),
            (1024.0, 2.0_f32.powi(-13), 1.0),
            (1536.0, 2.0_f32.powi(-13), 0.75),
        ] {
            let error = ErrorValue::symmetric(0.0).with_x_asymmetric(0.0, 0.75 * step);
            let viewport = rect(0, 0, SCALE as u32 + 1, 11);
            let fills = draw(
                &renderer,
                (min, 0.0),
                error,
                viewport,
                bounds(min, min + 1.0, 0.0, 1.0),
                viewport,
            );
            let end = (drawn * step * SCALE) as i32;
            assert_eq!(fills[3], rect(0, 10, end as u32 + 1, 1), "{min}");
            assert_eq!(fills[5], rect(end, 10, 1, 1), "{min}");
        }
    }

    /// The value, the extent and the lower bound are all `f32::MAX`, so the end
    /// lies one and a half ranges above the bottom: in the top margin.
    #[test]
    fn three_operands_of_f32_max_keep_the_whisker_to_scale() {
        let margins = Margins {
            top: 200,
            right: 0,
            bottom: 0,
            left: 0,
        };
        // A plot of 201 rows, from row 200 to row 400.
        let viewport = rect(0, 0, 11, 401);
        let fills = draw(
            &renderer(1, margins),
            (0.0, f32::MAX),
            ErrorValue::asymmetric(0.0, f32::MAX),
            viewport,
            bounds(0.0, 1.0, -f32::MAX, f32::MAX),
            viewport,
        );
        let whisker = rect(0, 100, 1, 101);
        let caps = [rect(0, 100, 1, 1), rect(0, 200, 1, 1)];
        assert_eq!(fills, [whisker, caps[0], caps[1]]);
    }

    /// `f32` rounds the length of a plot of more than 2^24 columns, which must
    /// not move the upper bound past the last column.
    #[test]
    fn the_upper_bound_is_on_the_last_column_of_a_very_long_plot() {
        let width = (1 << 24) + 4;
        let point = renderer(0, Margins::all(0)).to_screen(
            1.0,
            0.0,
            rect(0, 0, width, 11),
            &bounds(0.0, 1.0, 0.0, 1.0),
        );
        assert_eq!(point.x, width as i32 - 1);
    }

    #[test]
    fn a_value_beyond_the_bounds_of_a_very_long_plot_is_beyond_the_plot() {
        let width = 1 << 25;
        let point = renderer(0, Margins::all(0)).to_screen(
            2.0,
            0.0,
            rect(0, 0, width, 11),
            &bounds(0.0, 1.0, 0.0, 1.0),
        );
        assert_eq!(point.x, 2 * width as i32);
    }

    /// embedded-graphics cannot add a side of 2^31 pixels to a corner: such a
    /// whisker ends where the display does.
    #[test]
    fn an_x_whisker_of_2_to_the_31_columns_is_cut_to_the_display() {
        let display = rect(0, 0, 40, 30);
        let fills = draw(
            &renderer(0, Margins::all(0)),
            (0.0, 0.0),
            ErrorValue::symmetric(0.0).with_x(f32::INFINITY),
            rect(-2, 0, 1 << 31, 11),
            bounds(0.0, 1.0, -1.0, 1.0),
            display,
        );
        // The y whisker of no length, then the x whisker.
        assert_eq!(fills, [rect(-2, 5, 1, 1), rect(0, 5, 40, 1)]);
    }

    #[test]
    fn a_y_whisker_of_2_to_the_31_rows_is_cut_to_the_display() {
        let display = rect(0, 0, 40, 30);
        let fills = draw(
            &renderer(0, Margins::all(0)),
            (0.0, 1.0),
            ErrorValue::symmetric(f32::INFINITY),
            rect(0, -2, 21, 1 << 31),
            bounds(-1.0, 1.0, 0.0, 1.0),
            display,
        );
        assert_eq!(fills, [rect(10, 0, 1, 30)]);
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::{rect, Fills, Rectangle};
    use embedded_charts::chart::{
        BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, Margins,
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

    const BOX: Rgb565 = Rgb565::BLUE;
    const MEDIAN: Rgb565 = Rgb565::RED;
    const WHISKER: Rgb565 = Rgb565::GREEN;
    const BACKGROUND: Rgb565 = Rgb565::WHITE;

    /// Statistics in any order, as the public fields allow.
    fn stats(min: f32, q1: f32, median: f32, q3: f32, max: f32) -> BoxPlotStats {
        let mut s = BoxPlotStats::new(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        (s.min, s.q1, s.median, s.q3, s.max) = (min, q1, median, q3, max);
        s
    }

    fn draw(
        builder: BoxPlotChartBuilder<Rgb565>,
        stats: BoxPlotStats,
        viewport: Rectangle,
        display: Rectangle,
    ) -> Vec<(Rectangle, Rgb565)> {
        let chart = builder
            .box_color(BOX)
            .median_color(MEDIAN)
            .whisker_color(WHISKER)
            .build()
            .unwrap();
        let mut data = BoxPlotData::<1>::new();
        data.push(stats).unwrap();
        let mut target = Fills::on(display);
        chart.draw(&data, viewport, &mut target).unwrap();
        target.fills
    }

    fn without_margins() -> BoxPlotChartBuilder<Rgb565> {
        BoxPlotChart::builder().margins(Margins::all(0))
    }

    /// All minima and maxima are 5, so the range is 5 to 6: the median of 5.5
    /// is half way up and `q3` is at the top.
    #[test]
    fn an_automatic_range_of_one_value_is_one_unit_high() {
        let viewport = rect(0, 0, 11, 101);
        let fills = draw(
            without_margins(),
            stats(5.0, 5.0, 5.5, 6.0, 5.0),
            viewport,
            viewport,
        );
        assert!(fills.contains(&(rect(2, 0, 7, 101), BOX)), "{fills:?}");
        assert!(fills.contains(&(rect(2, 50, 7, 1), MEDIAN)), "{fills:?}");
    }

    /// With both quartiles above the range there is no box for the median to
    /// hide, so a median on the top row is drawn.
    #[test]
    fn a_median_on_the_top_row_is_drawn_without_a_box() {
        let viewport = rect(0, 0, 11, 101);
        let fills = draw(
            without_margins().value_range(0.0, 10.0),
            stats(0.0, 20.0, 10.0, 20.0, 20.0),
            viewport,
            viewport,
        );
        assert!(fills.contains(&(rect(2, 0, 7, 1), MEDIAN)), "{fills:?}");
        assert!(fills.iter().all(|f| f.1 != BOX), "{fills:?}");
    }

    /// `f32` rounds 2^24 + 1 rows down, which must not let a value above the
    /// range lie higher than the top of the range does.
    #[test]
    fn a_value_above_a_fixed_range_is_on_the_row_of_its_top() {
        let viewport = rect(0, 0, 11, (1 << 24) + 2);
        let box_of = |q3| {
            let builder = without_margins().value_range(0.0, 1.0);
            let fills = draw(builder, stats(0.0, 0.0, 0.0, q3, q3), viewport, viewport);
            fills.into_iter().find(|f| f.1 == BOX).unwrap().0
        };
        assert_eq!(box_of(2.0), box_of(1.0));
    }

    /// A side of `i32::MAX` pixels can still be added to a corner, so such a
    /// rectangle is passed on whole.
    #[test]
    fn a_background_with_sides_of_i32_max_is_not_cut() {
        let viewport = rect(-100, -50, i32::MAX as u32, i32::MAX as u32);
        let fills = draw(
            BoxPlotChart::builder().background_color(BACKGROUND),
            stats(0.0, 1.0, 2.0, 3.0, 4.0),
            viewport,
            rect(0, 0, 40, 30),
        );
        assert_eq!(fills[0], (viewport, BACKGROUND));
    }

    /// A longer side starts where the display does, in each axis by itself.
    #[test]
    fn a_longer_background_starts_at_the_corner_of_the_display() {
        let fills = draw(
            BoxPlotChart::builder().background_color(BACKGROUND),
            stats(0.0, 1.0, 2.0, 3.0, 4.0),
            rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
            rect(11, 5, 40, 30),
        );
        let max = i32::MAX as u32;
        assert_eq!(fills[0], (rect(11, 5, max - 11, max - 5), BACKGROUND));
    }
}

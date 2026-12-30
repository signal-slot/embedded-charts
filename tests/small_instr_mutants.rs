//! Gaps a mutation check found in the tests of the once-per-draw value ranges of
//! error bars and box plots. No maths backend is involved, so these hold for all
//! of them.

#![cfg(any(feature = "error-bars", feature = "box-plot"))]

use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Records the rectangles filled on a display of the given size.
struct Fills<C> {
    size: Size,
    fills: Vec<(Rectangle, C)>,
}

impl<C> Fills<C> {
    fn new(width: u32, height: u32) -> Self {
        Self {
            size: Size::new(width, height),
            fills: Vec::new(),
        }
    }
}

impl<C> OriginDimensions for Fills<C> {
    fn size(&self) -> Size {
        self.size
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

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::{Fills, Rectangle};
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue, Margins};
    use embedded_charts::data::{DataBounds, Point2D};
    use embedded_graphics::{pixelcolor::BinaryColor, prelude::*};

    /// The y and the x whisker of the point (5, 5) with extents of 1, in a
    /// square of `side` pixels, over `0..max` on both axes.
    fn draw(renderer: &ErrorBarRenderer<BinaryColor>, side: u32, max: f32) -> Vec<Rectangle> {
        let mut data = ErrorBarData::<1>::new();
        let error = ErrorValue::symmetric(1.0).with_x(1.0);
        data.push(ErrorPoint::new(Point2D::new(5.0, 5.0), error))
            .unwrap();
        let bounds = DataBounds {
            min_x: 0.0,
            max_x: max,
            min_y: 0.0,
            max_y: max,
        };
        let mut target = Fills::new(side, side);
        let viewport = target.bounding_box();
        renderer
            .draw_with_bounds(&data, viewport, &bounds, &mut target)
            .unwrap();
        target.fills.into_iter().map(|f| f.0).collect()
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(width, height))
    }

    #[test]
    fn a_renderer_drawn_again_uses_the_new_bounds_and_viewport() {
        let renderer = ErrorBarRenderer::builder()
            .color(BinaryColor::On)
            .cap_width(0)
            .margins(Margins::all(0))
            .build();
        assert_eq!(
            draw(&renderer, 101, 10.0),
            [rect(50, 40, 1, 21), rect(40, 50, 21, 1)]
        );
        assert_eq!(
            draw(&renderer, 101, 20.0),
            [rect(25, 70, 1, 11), rect(20, 75, 11, 1)]
        );
        assert_eq!(
            draw(&renderer, 201, 20.0),
            [rect(50, 140, 1, 21), rect(40, 150, 21, 1)]
        );
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::{Fills, Rectangle};
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats, Margins};
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

    const BOX: Rgb565 = Rgb565::BLUE;
    const MEDIAN: Rgb565 = Rgb565::RED;
    const WHISKER: Rgb565 = Rgb565::GREEN;

    /// Statistics in any order, as the public fields allow.
    fn stats(min: f32, q1: f32, median: f32, q3: f32, max: f32) -> BoxPlotStats {
        let mut s = BoxPlotStats::new(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        (s.min, s.q1, s.median, s.q3, s.max) = (min, q1, median, q3, max);
        s
    }

    /// A chart without margins, with the automatic range.
    fn chart() -> BoxPlotChart<Rgb565> {
        BoxPlotChart::builder()
            .margins(Margins::all(0))
            .box_color(BOX)
            .median_color(MEDIAN)
            .whisker_color(WHISKER)
            .build()
            .unwrap()
    }

    /// Draws into `rows` rows of 22 columns.
    fn draw_on(
        chart: &BoxPlotChart<Rgb565>,
        rows: u32,
        categories: &[BoxPlotStats],
    ) -> Vec<(Rectangle, Rgb565)> {
        let mut data = BoxPlotData::<2>::new();
        for s in categories {
            data.push(*s).unwrap();
        }
        let mut target = Fills::new(22, rows);
        let viewport = target.bounding_box();
        chart.draw(&data, viewport, &mut target).unwrap();
        target.fills
    }

    /// Draws into 61 rows.
    fn draw(categories: &[BoxPlotStats]) -> Vec<(Rectangle, Rgb565)> {
        draw_on(&chart(), 61, categories)
    }

    /// The rows of the median lines, from left to right.
    fn median_rows(fills: &[(Rectangle, Rgb565)]) -> Vec<i32> {
        fills
            .iter()
            .filter(|f| f.1 == MEDIAN)
            .map(|f| f.0.top_left.y)
            .collect()
    }

    /// The quartiles of unordered statistics can lie beyond `min` and `max`. They
    /// are not part of the range: here it is 2 to 8, with 5 half way up.
    #[test]
    fn quartiles_do_not_widen_the_automatic_range() {
        let fills = draw(&[stats(2.0, 0.0, 5.0, 10.0, 8.0)]);
        assert_eq!(median_rows(&fills), [30], "{fills:?}");
    }

    /// The range starts at the lowest `min`, also below which a `max` lies: here it
    /// is 4 to 10, with 7 half way up.
    #[test]
    fn a_max_below_every_min_does_not_lower_the_automatic_range() {
        let fills = draw(&[
            stats(8.0, 8.0, 7.0, 8.0, 2.0),
            stats(4.0, 4.0, 7.0, 10.0, 10.0),
        ]);
        assert_eq!(median_rows(&fills), [30, 30], "{fills:?}");
    }

    /// The range ends at the highest `max`, also above which a `min` lies: here it
    /// is 0 to 4, with 2 half way up.
    #[test]
    fn a_min_above_every_max_does_not_raise_the_automatic_range() {
        let fills = draw(&[
            stats(8.0, 1.0, 2.0, 3.0, 2.0),
            stats(0.0, 0.0, 2.0, 4.0, 4.0),
        ]);
        assert_eq!(median_rows(&fills), [30, 30], "{fills:?}");
    }

    /// A range of three of the smallest `f32` steps cannot be halved exactly, so
    /// only a range wider than `f32::MAX` may be.
    #[test]
    fn a_subnormal_range_is_not_halved() {
        let step = f32::from_bits(1);
        let fills = draw(&[stats(0.0, 0.0, step, 3.0 * step, 3.0 * step)]);
        // One third of the way up 60 rows.
        assert_eq!(median_rows(&fills), [40], "{fills:?}");
    }

    /// Adding 1 to 1e20 leaves it as it is, so the range of this single value stays
    /// empty. It is still drawn on the last row.
    #[test]
    fn one_value_too_large_to_add_one_to_is_on_the_last_row() {
        let v = 1.0e20;
        let fills = draw(&[stats(v, v, v, v, v)]);
        assert!(fills.iter().any(|f| f.1 == BOX), "{fills:?}");
        assert!(fills.iter().all(|f| f.0.top_left.y == 60), "{fills:?}");
    }

    #[test]
    fn a_chart_drawn_again_uses_the_new_data_and_height() {
        let chart = chart();
        let first = draw_on(&chart, 61, &[stats(0.0, 0.0, 5.0, 10.0, 10.0)]);
        assert_eq!(median_rows(&first), [30], "{first:?}");
        // A quarter of the way up from 10 to 30.
        let data = [stats(10.0, 10.0, 15.0, 30.0, 30.0)];
        let second = draw_on(&chart, 61, &data);
        assert_eq!(median_rows(&second), [45], "{second:?}");
        let third = draw_on(&chart, 31, &data);
        assert_eq!(median_rows(&third), [22], "{third:?}");
    }
}

//! Assertions for wrong results that no other test notices, found by
//! mutation testing of `chart/traits.rs`, `chart/axis_line.rs` and
//! `data/point.rs`.

use embedded_charts::data::{IntPoint, Point2D};

/// `(f32, f32)::from(Point2D)` hands back `(x, y)`.
#[test]
fn point2d_converts_into_its_coordinates() {
    let pair: (f32, f32) = Point2D::new(3.0, -4.0).into();
    assert_eq!(pair, (3.0, -4.0));
}

/// `(i32, i32)::from(IntPoint)` hands back `(x, y)`.
#[test]
fn int_point_converts_into_its_coordinates() {
    let pair: (i32, i32) = IntPoint::new(-7, 9).into();
    assert_eq!(pair, (-7, 9));
}

/// Linear interpolation, `t` = 0.0 for `self` and 1.0 for `other`.
#[cfg(feature = "animations")]
#[test]
fn timestamped_point_interpolates_linearly() {
    use embedded_charts::data::{Interpolatable, TimestampedPoint};

    let from = TimestampedPoint::new(10.0, 100.0);
    let to = TimestampedPoint::new(30.0, 500.0);

    assert_eq!(from.interpolate(&to, 0.0), from);
    // A quarter of the way: 10 + 20 / 4 and 100 + 400 / 4.
    assert_eq!(
        from.interpolate(&to, 0.25),
        TimestampedPoint::new(15.0, 200.0)
    );
    assert_eq!(from.interpolate(&to, 1.0), to);
}

/// The provided `set_smooth_interpolation` hands the flag to the animator.
#[cfg(feature = "animations")]
mod streaming {
    use embedded_charts::animation::{Progress, StreamingAnimator};
    use embedded_charts::chart::{Chart, StreamingChart};
    use embedded_charts::data::{Point2D, StaticDataSeries};
    use embedded_charts::error::ChartResult;
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    /// A chart that keeps every provided method of `StreamingChart`.
    struct Probe(StreamingAnimator<Point2D>);

    impl Chart<Rgb565> for Probe {
        type Data = StaticDataSeries<Point2D, 4>;
        type Config = ();

        fn draw<D>(&self, _: &Self::Data, _: &(), _: Rectangle, _: &mut D) -> ChartResult<()>
        where
            D: DrawTarget<Color = Rgb565>,
        {
            Ok(())
        }
    }

    impl StreamingChart<Rgb565> for Probe {
        type DataPoint = Point2D;

        fn streaming_animator(&mut self) -> &mut StreamingAnimator<Point2D> {
            &mut self.0
        }

        fn draw_streaming<D>(&self, _: &(), _: Rectangle, _: &mut D, _: Progress) -> ChartResult<()>
        where
            D: DrawTarget<Color = Rgb565>,
        {
            Ok(())
        }

        fn is_smooth_interpolation_enabled(&self) -> bool {
            self.0.is_smooth_interpolation_enabled()
        }
    }

    #[test]
    fn set_smooth_interpolation_reaches_the_animator() {
        let mut chart = Probe(StreamingAnimator::new());
        assert!(chart.is_smooth_interpolation_enabled());
        chart.set_smooth_interpolation(false);
        assert!(!chart.is_smooth_interpolation_enabled());
        chart.set_smooth_interpolation(true);
        assert!(chart.is_smooth_interpolation_enabled());
    }
}

/// A solid grid line far wider than the display covers every row of the
/// columns it spans, as a styled `Line` of that width would.
mod huge_grid_line {
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
    use embedded_charts::style::LineStyle;
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    /// An 8 by 8 display that records which pixels were painted.
    struct Screen([[bool; 8]; 8]);

    impl OriginDimensions for Screen {
        fn size(&self) -> Size {
            Size::new(8, 8)
        }
    }

    impl DrawTarget for Screen {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, _) in pixels {
                if self.bounding_box().contains(p) {
                    self.0[p.y as usize][p.x as usize] = true;
                }
            }
            Ok(())
        }

        // Clip first: the default would walk the whole huge rectangle.
        fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
            for p in area.intersection(&self.bounding_box()).points() {
                self.0[p.y as usize][p.x as usize] = true;
            }
            Ok(())
        }
    }

    #[test]
    fn covers_the_whole_height() {
        let mut screen = Screen([[false; 8]; 8]);
        DefaultGridRenderer
            .draw_major_line(
                Point::new(1, 4),
                Point::new(5, 4),
                &LineStyle::solid(Rgb565::WHITE).width(u32::MAX),
                &mut screen,
            )
            .unwrap();

        for (y, row) in screen.0.iter().enumerate() {
            let expected = [false, true, true, true, true, true, false, false];
            assert_eq!(*row, expected, "row {y}");
        }
    }
}

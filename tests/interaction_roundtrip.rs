//! `DataViewport::data_to_screen` names the pixel `LineChart` draws, for
//! arbitrary finite values on every math backend.

#![cfg(feature = "interaction")]

#[cfg(feature = "line")]
mod line_chart_pixels {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::chart::traits::{Chart, ChartBuilder, Margins};
    use embedded_charts::chart::{LineChart, MarkerShape, MarkerStyle};
    use embedded_charts::data::{FloatBounds, Point2D, StaticDataSeries};
    use embedded_charts::interaction::DataViewport;
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    const LINE: Rgb565 = Rgb565::BLUE;
    const MARKER: Rgb565 = Rgb565::RED;

    /// Records where marker pixels land, anywhere in `i32` space.
    #[derive(Default)]
    struct Markers(Vec<(i32, i32)>);

    impl Dimensions for Markers {
        fn bounding_box(&self) -> Rectangle {
            Rectangle::new(
                Point::new(-(1 << 21), -(1 << 21)),
                Size::new(1 << 22, 1 << 22),
            )
        }
    }

    impl DrawTarget for Markers {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            let marked = pixels.into_iter().filter(|p| p.1 == MARKER);
            self.0.extend(marked.map(|p| (p.0.x, p.0.y)));
            Ok(())
        }

        // The background-free chart fills only strokes and markers; skipping
        // the others keeps long lines cheap.
        fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
            if color == MARKER {
                self.draw_iter(area.points().map(|p| Pixel(p, color)))?;
            }
            Ok(())
        }
    }

    /// The pixels of the one-pixel markers of a plain line chart over `points`,
    /// sorted, with the given axis ranges or else the data bounds.
    fn drawn(
        points: &[Point2D],
        x_range: Option<(f32, f32)>,
        y_range: Option<(f32, f32)>,
        margins: Margins,
        viewport: Rectangle,
    ) -> Vec<(i32, i32)> {
        let mut builder = LineChart::builder()
            .line_color(LINE)
            .line_width(1)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 1,
                color: MARKER,
                visible: true,
            })
            .margins(margins);
        // The axes set the ranges only: nothing of them may cover a marker.
        let axis = |(min, max), orientation, position| {
            LinearAxis::new(min, max, orientation, position)
                .show_line(false)
                .show_ticks(false)
                .show_labels(false)
        };
        if let Some(range) = x_range {
            builder = builder.with_x_axis(axis(
                range,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ));
        }
        if let Some(range) = y_range {
            builder =
                builder.with_y_axis(axis(range, AxisOrientation::Vertical, AxisPosition::Left));
        }
        let chart = builder.build().unwrap();
        let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for &point in points {
            series.push(point).unwrap();
        }
        let mut target = Markers::default();
        chart
            .draw(&series, chart.config(), viewport, &mut target)
            .unwrap();
        target.0.sort_unstable();
        target.0.dedup();
        target.0
    }

    /// Where `data_to_screen` puts `points` for the window `x` by `y`, sorted.
    fn named(points: &[Point2D], x: (f32, f32), y: (f32, f32), plot: Rectangle) -> Vec<(i32, i32)> {
        let viewport = DataViewport::new(FloatBounds {
            min_x: x.0,
            max_x: x.1,
            min_y: y.0,
            max_y: y.1,
        });
        let mut pixels: Vec<_> = points
            .iter()
            .map(|&p| viewport.data_to_screen(p, plot))
            .map(|p| (p.x, p.y))
            .collect();
        pixels.sort_unstable();
        pixels.dedup();
        pixels
    }

    /// xorshift64*: the same cases on every run and backend.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn below(&mut self, n: u64) -> u64 {
            (self.next() >> 16) % n
        }

        /// In `0.0..1.0`.
        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }

        /// Any finite `f32`, every exponent as likely as any other.
        fn finite(&mut self) -> f32 {
            loop {
                let v = f32::from_bits(self.next() as u32);
                if v.is_finite() {
                    return v;
                }
            }
        }

        /// Either sign, a magnitude of `10^lo..10^hi`.
        fn magnitude(&mut self, lo: i32, hi: i32) -> f32 {
            let decade = 10f64.powi(lo + self.below((hi - lo) as u64) as i32);
            let sign = if self.below(2) == 0 { 1.0 } else { -1.0 };
            (sign * decade * (1.0 + 9.0 * self.unit())) as f32
        }
    }

    const KINDS: u64 = 7;

    /// `min <= max` of one axis.
    fn range(rng: &mut Rng, kind: u64) -> (f32, f32) {
        let (a, b) = match kind {
            // Anything, including ranges wider than `f32::MAX`.
            0 => (rng.finite(), rng.finite()),
            // Large values.
            1 => (rng.magnitude(5, 38), rng.magnitude(5, 38)),
            // A large offset with a small span, down to a few `f32` steps.
            2 => {
                let base = rng.magnitude(4, 10);
                (base, base + rng.magnitude(-3, 3).abs())
            }
            3 => {
                let base = rng.magnitude(4, 10);
                let steps = 1 + rng.below(16) as u32;
                (base, f32::from_bits(base.to_bits() + steps))
            }
            // Tiny spans, into the subnormals.
            4 => (rng.magnitude(-44, -3), rng.magnitude(-44, -3)),
            // Negative values.
            5 => (-rng.magnitude(-2, 6).abs(), -rng.magnitude(-2, 6).abs()),
            // An empty range.
            _ => {
                let v = rng.finite();
                (v, v)
            }
        };
        if a <= b {
            (a, b)
        } else {
            (b, a)
        }
    }

    /// A value of `min..=max`: an end, on or beside the edge of one of the
    /// `span` pixel steps, or anywhere between.
    fn inside(rng: &mut Rng, (min, max): (f32, f32), span: u32) -> f32 {
        let lerp = |t: f64| (f64::from(min) + t * (f64::from(max) - f64::from(min))) as f32;
        let v = match rng.below(8) {
            0 => min,
            1 => max,
            2..=4 => {
                let edge = lerp(rng.below(u64::from(span) + 1) as f64 / f64::from(span.max(1)));
                match rng.below(3) {
                    0 => f32::from_bits(edge.to_bits().saturating_sub(1)),
                    1 => f32::from_bits(edge.to_bits() + 1),
                    _ => edge,
                }
            }
            _ => lerp(rng.unit()),
        };
        // Also turns the NaN next to `f32::MAX` or zero into an end.
        if v >= min && v <= max {
            v
        } else {
            min
        }
    }

    /// Chart viewports and margins, including a negative and a far origin and
    /// plot areas one pixel wide or high.
    fn layouts() -> [(Rectangle, Margins); 8] {
        let rect = |x, y, w, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
        [
            (rect(0, 0, 57, 41), Margins::all(0)),
            (rect(3, 2, 320, 240), Margins::all(10)),
            (rect(-400, -300, 800, 480), Margins::new(1, 33, 17, 5)),
            (rect(11, 13, 128, 96), Margins::new(6, 15, 9, 12)),
            (rect(1_000_000, -1_000_000, 101, 101), Margins::all(3)),
            (rect(0, 0, 2048, 1536), Margins::new(0, 1, 2, 3)),
            (rect(5, 5, 21, 30), Margins::new(2, 10, 2, 10)),
            (rect(5, 5, 30, 21), Margins::new(10, 2, 10, 2)),
        ]
    }

    /// The window is the data bounds or the axis ranges, per axis, and every
    /// point is inside it.
    #[test]
    fn data_to_screen_is_where_line_chart_draws() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut checked = 0;
        let mut wrong = Vec::new();
        for (viewport, margins) in layouts() {
            let plot = margins.apply_to(viewport);
            let spans = (plot.size.width - 1, plot.size.height - 1);
            for case in 0..1400u64 {
                // Every pair of kinds, with each choice of axis ranges.
                let mut x = range(&mut rng, case % KINDS);
                let mut y = range(&mut rng, case / KINDS % KINDS);
                let axes = case / (KINDS * KINDS) % 4;
                // Some windows with both axis ranges are ones a zoom left behind.
                if case % 4 == 3 && axes == 3 {
                    let mut zoomed = DataViewport::new(FloatBounds {
                        min_x: x.0,
                        max_x: x.1,
                        min_y: y.0,
                        max_y: y.1,
                    });
                    let anchor = Point2D::new(inside(&mut rng, x, 1), inside(&mut rng, y, 1));
                    zoomed.zoom(1.0 + 20.0 * rng.unit() as f32, anchor);
                    let v = zoomed.visible();
                    x = (v.min_x, v.max_x);
                    y = (v.min_y, v.max_y);
                }
                let mut probe =
                    || Point2D::new(inside(&mut rng, x, spans.0), inside(&mut rng, y, spans.1));
                // Without an axis range the data must span the window.
                let points = [
                    Point2D::new(x.0, y.0),
                    probe(),
                    probe(),
                    probe(),
                    Point2D::new(x.1, y.1),
                ];
                let got = drawn(
                    &points,
                    (axes & 1 != 0).then_some(x),
                    (axes & 2 != 0).then_some(y),
                    margins,
                    viewport,
                );
                let want = named(&points, x, y, plot);
                checked += points.len();
                if got != want {
                    wrong.push(format!(
                        "plot {plot:?}, axes {axes}, {points:?}: drawn {got:?}, named {want:?}"
                    ));
                }
            }
        }
        assert!(checked >= 50_000, "{checked}");
        assert!(
            wrong.is_empty(),
            "{} cases differ, first: {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(5)]
        );
    }

    /// Draw one point against the window `0..100` by `0..100` on a 101x101
    /// plot, one pixel per unit, and compare.
    fn assert_outside_point_agrees(point: Point2D) {
        let viewport = Rectangle::new(Point::zero(), Size::new(101, 101));
        let window = (0.0, 100.0);
        assert_eq!(
            drawn(
                &[point],
                Some(window),
                Some(window),
                Margins::all(0),
                viewport
            ),
            named(&[point], window, window, viewport),
            "{point:?}"
        );
    }

    #[test]
    #[ignore = "1 px: left of or below the window the line chart truncates the pixel offset toward \
                zero where data_to_screen floors it, so it draws one column right or one row up"]
    fn data_to_screen_is_where_line_chart_draws_left_of_and_below_the_window() {
        assert_outside_point_agrees(Point2D::new(-0.5, 50.0));
        assert_outside_point_agrees(Point2D::new(50.0, -0.5));
    }

    #[test]
    #[ignore = "unbounded: the line chart clamps a point to within 65536 px of the plot, \
                data_to_screen saturates only at the i32 limits"]
    fn data_to_screen_is_where_line_chart_draws_far_outside_the_window() {
        assert_outside_point_agrees(Point2D::new(1.0e6, 50.0));
        assert_outside_point_agrees(Point2D::new(50.0, 1.0e6));
    }
}

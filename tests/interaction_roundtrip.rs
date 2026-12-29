//! `DataViewport::screen_to_data` maps a pixel back to the same pixel,
//! `zoom_at_screen` keeps the data under the pointer on its pixel, and
//! `data_to_screen` names the pixel `LineChart` draws.

#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> FloatBounds {
    FloatBounds::new(min_x, max_x, min_y, max_y).unwrap()
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn plots() -> [Rectangle; 6] {
    [
        rect(7, 9, 131, 97),
        rect(0, 0, 2, 2),
        rect(0, 0, 17, 9),
        rect(10, 20, 101, 101),
        rect(-40, -30, 320, 240),
        rect(3, 5, 799, 479),
    ]
}

fn full_bounds() -> [FloatBounds; 6] {
    [
        bounds(0.0, 100.0, -50.0, 75.0),
        bounds(-1.0, 1.0, -1.0, 1.0),
        bounds(0.1, 0.7, -0.3, 1234.5),
        bounds(-1.0e-3, 2.0e-3, -3.0e9, 7.0e9),
        bounds(1000.0, 1001.0, -1001.0, -1000.0),
        // Coarse `f32` spacing (1/16), still finer than one pixel.
        bounds(1.0e6, 1.0e6 + 1024.0, -1.0e6 - 1024.0, -1.0e6),
    ]
}

const FACTORS: [f32; 7] = [1.0, 1.13, 1.7, 2.0, 3.33, 6.07, 17.9];

/// The pixels of `plot` for which `data_to_screen(screen_to_data(p)) != p`,
/// counted along the columns and rows.
fn mismatches(viewport: &DataViewport, plot: Rectangle) -> u32 {
    let mut bad = 0;
    let (left, top) = (plot.top_left.x, plot.top_left.y);
    let (w, h) = (plot.size.width as i32, plot.size.height as i32);
    // The axes are independent: the diagonal covers every column and row.
    for i in 0..w.max(h) {
        let p = Point::new(left + i.min(w - 1), top + i.min(h - 1));
        let back = viewport.data_to_screen(viewport.screen_to_data(p, plot), plot);
        bad += u32::from(back.x != p.x && i < w) + u32::from(back.y != p.y && i < h);
    }
    bad
}

#[test]
fn every_pixel_round_trips() {
    let mut bad = 0;
    for plot in plots() {
        for full in full_bounds() {
            for factor in FACTORS {
                let mut viewport = DataViewport::new(full);
                let at = plot.top_left + Point::new(1, 1);
                viewport.zoom_at_screen(factor, at, plot);
                bad += mismatches(&viewport, plot);
                // And a window away from the corner.
                viewport.pan(
                    (full.max_x - full.min_x) * 0.137,
                    (full.max_y - full.min_y) * -0.291,
                );
                bad += mismatches(&viewport, plot);
            }
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn whole_plot_area_round_trips() {
    let plot = rect(7, 9, 131, 97);
    let mut bad = 0;
    for factor in FACTORS {
        let mut viewport = DataViewport::new(bounds(0.0, 100.0, -50.0, 75.0));
        viewport.zoom_at_screen(factor, Point::new(50, 40), plot);
        for p in plot.points() {
            let back = viewport.data_to_screen(viewport.screen_to_data(p, plot), plot);
            bad += u32::from(back != p);
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn too_coarse_for_every_pixel_stays_within_the_f32_spacing() {
    // `f32` values are 8 apart here; the 101 columns are 0.64 apart.
    let viewport = DataViewport::new(bounds(1.0e8, 1.0e8 + 64.0, 0.0, 1.0));
    let plot = rect(0, 0, 101, 11);
    for x in 0..101 {
        let d = viewport.screen_to_data(Point::new(x, 0), plot);
        assert!(d.x >= 1.0e8 && d.x <= 1.0e8 + 64.0);
        let back = viewport.data_to_screen(d, plot);
        assert!((back.x - x).abs() <= 13, "{x} -> {}", back.x);
    }
}

/// Whether zooming `before` by `factor` around the pointer at the fraction
/// `f` of the window stays inside `min..max` without being shifted.
fn fits(before: (f32, f32), f: f64, factor: f32, full: (f32, f32)) -> bool {
    let w = f64::from(before.1) - f64::from(before.0);
    let anchor = f64::from(before.0) + f * w;
    let new_w = w / f64::from(factor);
    let min = anchor - f * new_w;
    new_w <= f64::from(full.1) - f64::from(full.0)
        && min >= f64::from(full.0)
        && min + new_w <= f64::from(full.1)
}

#[test]
fn zoom_at_screen_keeps_the_data_under_the_pointer() {
    let mut checked = 0;
    let mut bad = 0;
    for plot in plots() {
        for full in full_bounds() {
            let mut start = DataViewport::new(full);
            start.zoom(
                2.7,
                Point2D::new(
                    full.min_x + (full.max_x - full.min_x) * 0.41,
                    full.min_y + (full.max_y - full.min_y) * 0.63,
                ),
            );
            let span = plot.size - Size::new(1, 1);
            for i in 0..=16 {
                let at = plot.top_left
                    + Point::new((span.width * i / 16) as i32, (span.height * i / 16) as i32);
                let d = start.screen_to_data(at, plot);
                let fx = f64::from(at.x - plot.top_left.x) / f64::from(span.width);
                let fy = 1.0 - f64::from(at.y - plot.top_left.y) / f64::from(span.height);
                for factor in [0.8, 1.13, 1.5, 2.0, 6.07] {
                    let v = start.visible();
                    let mut zoomed = start;
                    zoomed.zoom_at_screen(factor, at, plot);
                    let back = zoomed.data_to_screen(d, plot);
                    if fits((v.min_x, v.max_x), fx, factor, (full.min_x, full.max_x)) {
                        checked += 1;
                        bad += u32::from(back.x != at.x);
                    }
                    if fits((v.min_y, v.max_y), fy, factor, (full.min_y, full.max_y)) {
                        checked += 1;
                        bad += u32::from(back.y != at.y);
                    }
                }
            }
        }
    }
    assert!(checked > 4000, "{checked}");
    assert_eq!(bad, 0, "of {checked}");
}

#[test]
fn repeated_zoom_in_and_out_at_one_point_does_not_drift() {
    let plot = rect(7, 9, 131, 97);
    for factor in [1.13, 2.0, 3.33, 6.07] {
        let mut viewport = DataViewport::new(bounds(0.0, 100.0, -50.0, 75.0));
        viewport.zoom(4.0, Point2D::new(43.0, 11.0));
        let start = viewport.visible();
        for at in [
            Point::new(8, 10),
            Point::new(61, 47),
            Point::new(137, 105),
            Point::new(99, 33),
        ] {
            let d = viewport.screen_to_data(at, plot);
            for _ in 0..200 {
                viewport.zoom_at_screen(factor, at, plot);
                assert_eq!(viewport.data_to_screen(d, plot), at);
                viewport.zoom_at_screen(1.0 / factor, at, plot);
                assert_eq!(viewport.data_to_screen(d, plot), at);
            }
            let v = viewport.visible();
            // 200 round trips move no edge by more than 1/20 pixel.
            for (now, then, pixel) in [
                (v.min_x, start.min_x, 25.0 / 130.0),
                (v.max_x, start.max_x, 25.0 / 130.0),
                (v.min_y, start.min_y, 31.25 / 96.0),
                (v.max_y, start.max_y, 31.25 / 96.0),
            ] {
                let moved: f32 = now - then;
                assert!(
                    moved < pixel / 20.0 && moved > -pixel / 20.0,
                    "{factor} {at:?}: {v:?} from {start:?}"
                );
            }
        }
    }
}

/// `data_to_screen` against the pixels `LineChart` really draws: one-pixel
/// markers on a chart whose data spans the visible window.
///
/// The values are quarters over a 128-unit window, which every math backend
/// except `integer-math` holds exactly.
#[cfg(feature = "line")]
#[test]
fn data_to_screen_is_where_line_chart_draws() {
    use embedded_charts::chart::{ChartBuilder, LineChart};
    use embedded_charts::data::series::StaticDataSeries;
    use embedded_charts::prelude::*;
    use embedded_graphics::mock_display::MockDisplay;
    use embedded_graphics::pixelcolor::Rgb565;

    let marker = MarkerStyle {
        shape: MarkerShape::Square,
        size: 1,
        color: Rgb565::RED,
        visible: true,
    };
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .with_markers(marker)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    // 57x41 pixels: neither span divides the window evenly.
    let plot = rect(3, 2, 57, 41);
    let viewport = DataViewport::new(bounds(0.0, 128.0, 0.0, 128.0));

    // `integer-math` holds whole numbers only, and the chart truncates the
    // normalised position itself: compare the window's corners there.
    let exact = !cfg!(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ));
    let inner: &[(f32, f32)] = if exact {
        &[(32.0, 96.0), (64.0, 64.0), (96.0, 32.0)]
    } else {
        &[]
    };

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    data.push(Point2D::new(0.0, 0.0)).unwrap();
    for &(x, y) in inner {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data.push(Point2D::new(128.0, 128.0)).unwrap();

    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    chart
        .draw(&data, chart.config(), plot, &mut display)
        .unwrap();

    let drawn = display
        .bounding_box()
        .points()
        .filter(|&p| display.get_pixel(p) == Some(Rgb565::RED))
        .count();
    assert_eq!(drawn, data.len());
    for point in data.iter() {
        let p = viewport.data_to_screen(point, plot);
        assert_eq!(
            display.get_pixel(p),
            Some(Rgb565::RED),
            "{point:?} at {p:?}"
        );
    }
}

/// Windows where `f32` is coarser than a pixel of a 101x101 plot, and one
/// where it is not.
const COARSE: [(f32, f32); 4] = [(1.0e7, 64.0), (1.0e8, 64.0), (1.0e8, 640.0), (1000.0, 64.0)];

/// Assert that `zoom_at_screen(factor, ..)` leaves `viewport` alone wherever
/// the pointer is, on every column and row of a 101x101 plot.
fn assert_unchanged(viewport: DataViewport, factor: f32) {
    let plot = rect(0, 0, 101, 101);
    for i in 0..101 {
        for at in [Point::new(i, 50), Point::new(50, i), Point::new(i, i)] {
            let mut zoomed = viewport;
            zoomed.zoom_at_screen(factor, at, plot);
            assert_eq!(zoomed, viewport, "factor {factor} at {at:?}");
        }
    }
}

#[test]
fn ignored_factors_leave_a_coarse_window_unchanged() {
    for (base, width) in COARSE {
        let full = bounds(base, base + width, base, base + width);
        let mut zoomed = DataViewport::new(full);
        zoomed.zoom(2.0, Point2D::new(base + width * 0.5, base + width * 0.5));
        for viewport in [DataViewport::new(full), zoomed] {
            for factor in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
                assert_unchanged(viewport, factor);
            }
        }
    }
}

#[test]
fn zooming_past_a_limit_leaves_a_coarse_window_unchanged() {
    let plot = rect(0, 0, 101, 101);
    for (base, width) in COARSE {
        let full = bounds(base, base + width, base, base + width);

        let mut at_max = DataViewport::new(full).with_zoom_limits(1.0, 2.0);
        at_max.zoom_at_screen(2.0, Point::new(50, 50), plot);
        assert_eq!(at_max.zoom_level(), 2.0, "{base} {width}");
        assert_unchanged(at_max, 2.0);

        let at_min = DataViewport::new(full).with_zoom_limits(2.0, 8.0);
        assert_eq!(at_min.zoom_level(), 2.0, "{base} {width}");
        assert_unchanged(at_min, 0.5);

        assert_unchanged(DataViewport::new(full), 0.5);
        assert_unchanged(DataViewport::new(full), 1.0);
    }
}

/// `data_to_screen` names the pixel `LineChart` draws, for arbitrary finite
/// values on every math backend.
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

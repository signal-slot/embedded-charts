//! Results that need more than `f32`'s 24 bits.
//!
//! Four places of the library compute in `f64` (or in integers) on purpose:
//! the clipping of diagonal axis and grid lines, the distances of patterned
//! grid lines, the clipping of scatter connections, and
//! `Viewport::visible_data_bounds`. The inputs here are chosen so that plain
//! `f32` arithmetic gives a visibly different result.
//!
//! No picture of the library is stored. A drawn pixel is compared with the true
//! line, computed in the test in `i128` or `f64`; the data bounds are compared
//! with fractions of `i128`. All lines are one pixel wide.

use embedded_charts::axes::linear::DefaultAxisRenderer;
use embedded_charts::axes::traits::AxisRenderer;
use embedded_charts::grid::traits::{DefaultGridRenderer, GridRenderer};
use embedded_charts::layout::Viewport;
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LINE: Rgb565 = Rgb565::GREEN;

/// A target at the origin that notes which pixels got the colour [`LINE`].
struct Fb {
    size: Size,
    lit: Vec<bool>,
}

impl Fb {
    fn new(width: u32, height: u32) -> Self {
        Self {
            size: Size::new(width, height),
            lit: vec![false; (width * height) as usize],
        }
    }

    fn at(&self, x: i32, y: i32) -> bool {
        self.lit[(y as u32 * self.size.width + x as u32) as usize]
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let area = self.bounding_box();
        for Pixel(p, color) in pixels {
            if color == LINE && area.contains(p) {
                self.lit[(p.y as u32 * self.size.width + p.x as u32) as usize] = true;
            }
        }
        Ok(())
    }
}

fn line_style(pattern: LinePattern) -> LineStyle<Rgb565> {
    LineStyle::solid(LINE).width(1).pattern(pattern)
}

/// Side of the square target of the line tests.
const N: i32 = 100;

/// Checks that `fb` shows the true line and nothing else.
///
/// The line is followed along its longer axis (`along_x`: x, else y), which it
/// covers in `span`. `across` is its exact coordinate on the other axis.
///
/// A right picture may be off by 2.5 px across: the two coordinates of a
/// clipped or scaled end are rounded to whole pixels (less than 1 px each, and
/// the slope is at most 1), and the line drawing rounds once more (0.5 px).
fn assert_shows_line(
    fb: &Fb,
    along_x: bool,
    span: (f64, f64),
    across: impl Fn(i32) -> f64,
    name: &str,
) {
    let mut required = 0;
    for a in 0..N {
        let exact = across(a);
        let mut found = false;
        for b in 0..N {
            if if along_x { fb.at(a, b) } else { fb.at(b, a) } {
                found = true;
                assert!(
                    (f64::from(b) - exact).abs() <= 2.5,
                    "{name}: pixel {b} at {a}, but the line is at {exact}"
                );
                assert!(
                    f64::from(a) >= span.0 - 2.0 && f64::from(a) <= span.1 + 2.0,
                    "{name}: pixel at {a}, but the line covers {span:?}"
                );
            }
        }
        // Clearly on the target and clearly between the ends of the line. The
        // first and the last `a` count too: a line that goes on past the edge
        // is cut exactly there.
        let inside = |v: f64, lo: f64, hi: f64| v >= lo + 3.0 && v <= hi - 3.0;
        if inside(exact, 0.0, f64::from(N - 1)) && inside(f64::from(a), span.0, span.1) {
            required += 1;
            assert!(found, "{name}: nothing at {a}, but the line is at {exact}");
        }
    }
    assert!(required >= 30, "{name}: only {required} pixels to check");
}

/// Diagonal lines that cross the target, with one or both ends far off it.
const DIAGONALS: [(Point, Point); 6] = [
    // From corner to corner of the coordinate range.
    (
        Point::new(i32::MIN, i32::MIN + 37),
        Point::new(i32::MAX, i32::MAX),
    ),
    (
        Point::new(-2_000_000_011, -1_000_000_007),
        Point::new(2_000_000_099, 1_000_000_103),
    ),
    // Steep and falling.
    (
        Point::new(-700_000_001, 1_900_000_003),
        Point::new(700_000_081, -1_899_999_903),
    ),
    // Unequal parts on the two sides of the target.
    (
        Point::new(-1_999_999_999, 1_333_333_373),
        Point::new(300_000_001, -199_999_961),
    ),
    // One end on the target.
    (Point::new(-1_234_567_891, -987_654_321), Point::new(80, 70)),
    // Ends a little beyond 2^24, the last whole number before f32 has gaps.
    (
        Point::new(-50_000_003, -33_333_335),
        Point::new(20_000_017, 13_333_345),
    ),
];

#[test]
fn diagonal_axis_and_grid_lines_with_far_ends_lie_on_the_true_line() {
    for (p, q) in DIAGONALS {
        for (start, end) in [(p, q), (q, p)] {
            // Exact: the products of two i32 differences fit i128, and only the
            // quotient, a small number near the target, is rounded to f64.
            let along_x = start.x.abs_diff(end.x) >= start.y.abs_diff(end.y);
            let [(a0, b0), (a1, b1)] = [start, end].map(|p| {
                let (a, b) = if along_x { (p.x, p.y) } else { (p.y, p.x) };
                (i128::from(a), i128::from(b))
            });
            let across = |a: i32| {
                let numerator = b0 * (a1 - a0) + (i128::from(a) - a0) * (b1 - b0);
                numerator as f64 / (a1 - a0) as f64
            };
            let span = (a0.min(a1) as f64, a0.max(a1) as f64);

            let style = line_style(LinePattern::Solid);
            let mut axis = Fb::new(N as u32, N as u32);
            let renderer = DefaultAxisRenderer::<Rgb565>::new();
            AxisRenderer::draw_axis_line(&renderer, start, end, &style, &mut axis).unwrap();
            let name = format!("axis line {start} to {end}");
            assert_shows_line(&axis, along_x, span, across, &name);

            let mut grid = Fb::new(N as u32, N as u32);
            GridRenderer::draw_grid_line(&DefaultGridRenderer, start, end, &style, &mut grid)
                .unwrap();
            let name = format!("grid line {start} to {end}");
            assert_shows_line(&grid, along_x, span, across, &name);
        }
    }
}

/// A dashed line whose start is `before` pixels in front of a `width` pixels
/// long, one pixel high target. It is 2^27 pixels long: the square root of a
/// power of four is exact with every maths backend, so the pattern has its
/// nominal size on all of them.
fn far_dashes(before: i32, width: u32, vertical: bool) -> Vec<bool> {
    const LENGTH: i32 = 1 << 27;
    let (start, end) = (-before, LENGTH - before);
    let (mut fb, start, end) = if vertical {
        (Fb::new(1, width), Point::new(0, start), Point::new(0, end))
    } else {
        (Fb::new(width, 1), Point::new(start, 0), Point::new(end, 0))
    };
    GridRenderer::draw_grid_line(
        &DefaultGridRenderer,
        start,
        end,
        &line_style(LinePattern::Dashed),
        &mut fb,
    )
    .unwrap();
    fb.lit
}

/// The dashes seen are those counted from the start of the line, however far
/// away it is, and none is left out at the end of the target.
///
/// The target begins between 2^26 and 2^27 pixels after the start. The library
/// places the ends of a dash as `f32`, which holds only multiples of 8 there,
/// so a dash may be drawn up to 4 px off. That is not checked. Two things hold
/// all the same:
///
/// - A dash that begins at a multiple of 24 is exact: dashes are 8 long with
///   gaps of 4, so both its ends are multiples of 8.
/// - What is drawn on a pixel does not depend on how far the target goes on
///   behind it. So a short target shows the first part of a long one. Which
///   dashes can reach the target follows from the distance of its last pixel;
///   rounded to a multiple of 8, that loses a dash which begins just before it.
#[test]
fn dashes_far_from_the_start_keep_their_phase_and_reach_the_end_of_the_target() {
    const LONG: usize = 160;
    for vertical in [false, true] {
        // 48 starts: every position of the pattern against the multiples of 16.
        for before in (1 << 26) + 1_000..(1 << 26) + 1_048 {
            let long = far_dashes(before, LONG as u32, vertical);
            let mut exact_dashes = 0;
            for (x, &lit) in long.iter().enumerate() {
                // The end of the dash belongs to it, as the end of a line does;
                // it is left out here because that is no matter of the phase.
                if (i64::from(before) + x as i64) % 24 < 8 {
                    exact_dashes += 1;
                    assert!(lit, "start {before} px before, no dash at {x}");
                }
            }
            assert!(exact_dashes >= 48);
            assert!(long.contains(&false), "start {before} px before: no gap");

            for width in 1..=48 {
                let short = far_dashes(before, width as u32, vertical);
                assert_eq!(
                    short,
                    long[..width],
                    "start {before} px before, {width} px of target, vertical: {vertical}"
                );
            }
        }
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::chart::traits::{Chart, Margins};
    use embedded_charts::chart::{ConnectionStyle, ScatterChart};
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    type Range = (f32, f32);

    /// Only the connection line from `a` to `b`: markers of size 0, invisible
    /// axes, no margins.
    fn draw(x_range: Range, y_range: Range, a: Range, b: Range) -> Fb {
        let axis = |(min, max), orientation, position| {
            LinearAxis::new(min, max, orientation, position)
                .show_line(false)
                .show_ticks(false)
                .show_labels(false)
                .show_grid(false)
        };
        let chart = ScatterChart::<Rgb565>::builder()
            .point_size(0)
            .with_connections(ConnectionStyle {
                color: LINE,
                width: 1,
                pattern: embedded_charts::chart::LinePattern::Solid,
            })
            .with_x_axis(axis(
                x_range,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(axis(y_range, AxisOrientation::Vertical, AxisPosition::Left))
            .build()
            .unwrap();
        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for (x, y) in [a, b] {
            data.push(Point2D::new(x, y)).unwrap();
        }
        let mut config = chart.config().clone();
        config.margins = Margins::all(0);
        config.background_color = None;
        let mut fb = Fb::new(N as u32, N as u32);
        let viewport = fb.bounding_box();
        chart.draw(&data, &config, viewport, &mut fb).unwrap();
        fb
    }

    /// The ends are finite, but their difference is above `f32::MAX` (3.4e38).
    /// The axis ranges are not wider than `f32::MAX`.
    #[test]
    fn connections_between_points_too_far_apart_for_f32_lie_on_the_true_line() {
        let cases: [(&str, Range, Range, Range, Range); 4] = [
            (
                "x difference",
                (-1.0e38, 1.5e38),
                (-1.0, 1.0),
                (-3.0e38, -2.0),
                (3.2e38, 1.5),
            ),
            (
                "y difference",
                (0.0, 100.0),
                (-1.2e38, 1.0e38),
                (-10.0, 3.3e38),
                (120.0, -3.0e38),
            ),
            (
                "both differences",
                (-1.6e38, 1.4e38),
                (-1.5e38, 1.5e38),
                (-3.0e38, -2.0e38),
                (3.0e38, 2.4e38),
            ),
            (
                "one end inside",
                (-1.6e38, 1.4e38),
                (-1.5e38, 1.5e38),
                (-1.0e38, -1.0e38),
                (3.4e38, 1.8e38),
            ),
        ];
        for (name, x_range, y_range, a, b) in cases {
            let overflows = |a: f32, b: f32| !(b - a).is_finite();
            assert!(overflows(a.0, b.0) || overflows(a.1, b.1), "{name}");

            // Pixel position of a data point, in f64: the ends of a range are
            // the first and the last pixel, and y points up.
            let scale = |v: f32, (lo, hi): Range| {
                let (v, lo, hi) = (f64::from(v), f64::from(lo), f64::from(hi));
                (v - lo) / (hi - lo) * f64::from(N - 1)
            };
            let place = |p: Range| (scale(p.0, x_range), f64::from(N - 1) - scale(p.1, y_range));
            let (p, q) = (place(a), place(b));
            let along_x = (q.0 - p.0).abs() >= (q.1 - p.1).abs();
            let [(a0, b0), (a1, b1)] = [p, q].map(|p| if along_x { p } else { (p.1, p.0) });
            let across = |v: i32| b0 + (f64::from(v) - a0) / (a1 - a0) * (b1 - b0);
            let span = (a0.min(a1), a0.max(a1));

            for (from, to) in [(a, b), (b, a)] {
                let fb = draw(x_range, y_range, from, to);
                assert_shows_line(&fb, along_x, span, across, name);
            }
        }
    }
}

/// One axis of a view: data start and size, area size, zoom as the fraction
/// `zoom.0 / zoom.1` (exact in `f32`), and offset.
struct View {
    data_start: i32,
    data_size: u32,
    area_size: u32,
    zoom: (u32, u32),
    offset: i32,
}

impl View {
    /// Start and size of the visible part, by the definition in the
    /// documentation: the whole data coordinates `d` (from the start of the
    /// data) that are placed on the area, `0 <= d * zoom * area / data +
    /// offset < area`. Solved for `d` both limits are fractions of integers,
    /// and the first `d` not below a limit is that fraction rounded up.
    fn exact(&self) -> (i32, u32) {
        let size = i128::from(self.data_size);
        let first_at = |pixel: i128| {
            let numerator = pixel * size * i128::from(self.zoom.1);
            let denominator = i128::from(self.zoom.0) * i128::from(self.area_size);
            // Rounded up.
            let d = -(-numerator).div_euclid(denominator);
            d.clamp(0, size)
        };
        let offset = i128::from(self.offset);
        let (start, end) = (
            first_at(-offset),
            first_at(i128::from(self.area_size) - offset),
        );
        assert!(start < end, "the view shows no data");
        (
            i32::try_from(i128::from(self.data_start) + start).unwrap(),
            u32::try_from(end - start).unwrap(),
        )
    }
}

#[test]
fn visible_data_bounds_of_wide_data_are_exact() {
    let view = |data_start, data_size, area_size, zoom, offset| View {
        data_start,
        data_size,
        area_size,
        zoom,
        offset,
    };
    let views = [
        // The whole i32 range, a third of it, and a small window in it.
        view(i32::MIN, u32::MAX, 320, (3, 1), 0),
        view(i32::MIN, u32::MAX, 320, (3, 1), -451),
        view(i32::MIN, u32::MAX, 320, (1 << 20, 1), -123_456_789),
        // Window of a few data units in a range just over 2^24.
        view(-5, 20_000_003, 240, (100_000, 1), -13_333_333),
        view(-1_000_000_007, 2_000_000_011, 317, (3, 2), -101),
        view(1_000_000, 1_000_000_007, 128, (5, 4), 33),
        // Fewer than 2^24 data units, but the product with the offset is not.
        view(0, 9_999_991, 480, (7, 1), -1_999),
    ];
    for (i, view) in views.iter().enumerate() {
        // The same view on both axes.
        let mut viewport = Viewport::new(Rectangle::new(
            Point::new(10, 20),
            Size::new_equal(view.area_size),
        ))
        .with_offset(Point::new_equal(view.offset));
        viewport.zoom = view.zoom.0 as f32 / view.zoom.1 as f32; // `with_zoom` limits it

        let visible = viewport.visible_data_bounds(Rectangle::new(
            Point::new_equal(view.data_start),
            Size::new_equal(view.data_size),
        ));
        let expected = view.exact();
        let x = (visible.top_left.x, visible.size.width);
        let y = (visible.top_left.y, visible.size.height);
        assert_eq!(x, expected, "x, view {i}");
        assert_eq!(y, expected, "y, view {i}");
    }
}
